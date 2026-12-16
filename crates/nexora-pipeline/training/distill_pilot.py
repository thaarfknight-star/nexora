#!/usr/bin/env python3
"""Phase 2 MT Distillation & Evaluation Pilot for NEXORA.

Verified permissive models (all Apache-2.0, commercial-safe — NO NLLB):
- Teacher: google/madlad400-3b-mt (Apache-2.0) — offline training-time teacher only
- Permissive fine-tune alternative: google/mt5-small (Apache-2.0) or Qwen/Qwen2.5-0.5B-Instruct (Apache-2.0)

Verified permissive English/bilingual seed datasets:
- Helsinki-NLP/tatoeba_mt (CC-BY-2.0) — clean short conversational sentences

Workflow (run on Google Colab T4 or local GPU):
1. Score Teacher (MADLAD-400 3B) on `en_100_test_set.jsonl` -> `teacher_madlad400.jsonl`
2. Distill a filtered conversational pilot dataset (e.g., 50k pairs) with strict Persian quality filters
3. Train a compact RoPE + GQA + SwiGLU Encoder-Decoder student (~28M params -> ~30 MB INT8 .nxmt v3)
   optimized for low-end 4-core CPUs while gaming, and export `nexora-mt-pilot.nxmt`
4. Evaluate the exported `.nxmt` in Rust via:
   `cargo run --release -p nexora-pipeline --bin nexora_bench -- --eval-set crates/nexora-pipeline/benchmarks/en_100_test_set.jsonl --nxmt nexora-mt-pilot.nxmt --out pilot.jsonl`
"""

import argparse
import hashlib
import json
import os
import re
import struct
import time
from pathlib import Path
from typing import List, Tuple

PERSIAN_CHAR_RE = re.compile(r"[\u0600-\u06FF]")


def is_clean_en_fa_pair(en: str, fa: str) -> bool:
    """Strict distillation quality filter: rejects untranslated, truncated, or looping outputs."""
    en_s = en.strip()
    fa_s = fa.strip()
    if len(en_s) < 3 or len(fa_s) < 2 or len(en_s) > 260 or len(fa_s) > 320:
        return False
    # Reject length ratio outliers
    ratio = len(fa_s) / max(len(en_s), 1)
    if ratio < 0.35 or ratio > 2.6:
        return False
    # Require >= 65% Persian/Arabic script letters among alphabetic chars
    alpha_chars = [c for c in fa_s if c.isalpha()]
    if not alpha_chars:
        return False
    fa_chars = sum(1 for c in alpha_chars if PERSIAN_CHAR_RE.match(c))
    if fa_chars / len(alpha_chars) < 0.65:
        return False
    # Reject degenerate repetition loops (same token 4+ times in a row)
    words = fa_s.split()
    if len(words) >= 6:
        for i in range(len(words) - 3):
            if words[i] == words[i + 1] == words[i + 2] == words[i + 3]:
                return False
    return True


def score_teacher_madlad400(eval_jsonl: Path, out_jsonl: Path, model_id: str = "google/madlad400-3b-mt"):
    """Run google/madlad400-3b-mt (Apache-2.0) on the 100-sentence benchmark set."""
    import torch
    from transformers import AutoModelForSeq2SeqLM, AutoTokenizer

    device = "cuda" if torch.cuda.is_available() else "cpu"
    dtype = torch.float16 if device == "cuda" else torch.float32
    print(f"[Teacher] Loading {model_id} on {device} ({dtype})...")
    t_load = time.perf_counter()
    tok = AutoTokenizer.from_pretrained(model_id)
    model = AutoModelForSeq2SeqLM.from_pretrained(model_id, torch_dtype=dtype).to(device)
    model.eval()
    print(f"[Teacher] Loaded in {time.perf_counter() - t_load:.1f}s")

    rows = [json.loads(l) for l in eval_jsonl.read_text(encoding="utf-8").splitlines() if l.strip()]
    out_rows = []
    latencies = []

    with torch.no_grad():
        for r in rows:
            prompt = f"<2fa> {r['en']}"
            t0 = time.perf_counter()
            inputs = tok(prompt, return_tensors="pt", truncation=True, max_length=128).to(device)
            gen = model.generate(**inputs, max_new_tokens=96, num_beams=3)
            fa = tok.decode(gen[0], skip_special_tokens=True).strip()
            ms = (time.perf_counter() - t0) * 1000.0
            latencies.append(ms)
            out_rows.append({
                "id": r["id"],
                "category": r["category"],
                "en": r["en"],
                "fa": fa,
                "latency_ms": round(ms, 2),
                "engine": model_id,
            })

    out_jsonl.parent.mkdir(parents=True, exist_ok=True)
    with out_jsonl.open("w", encoding="utf-8") as f:
        for row in out_rows:
            f.write(json.dumps(row, ensure_ascii=False) + "\n")

    latencies.sort()
    p50 = latencies[int(0.50 * (len(latencies) - 1))]
    p95 = latencies[int(0.95 * (len(latencies) - 1))]
    print(f"[Teacher] Saved {len(out_rows)} rows -> {out_jsonl} (p50={p50:.1f}ms, p95={p95:.1f}ms)")


def build_distilled_pilot_data(
    out_pairs_jsonl: Path,
    max_samples: int = 50_000,
    batch_size: int = 32,
    model_id: str = "google/madlad400-3b-mt",
):
    """Distill clean conversational en->fa pairs using MADLAD-400 (Apache-2.0) + Tatoeba (CC-BY-2.0)."""
    import torch
    from datasets import load_dataset
    from transformers import AutoModelForSeq2SeqLM, AutoTokenizer

    device = "cuda" if torch.cuda.is_available() else "cpu"
    dtype = torch.float16 if device == "cuda" else torch.float32
    print(f"[Distill] Loading Tatoeba (CC-BY-2.0) English source sentences (target={max_samples})...")
    ds = load_dataset("tatoeba", lang1="en", lang2="fa", split="train", trust_remote_code=True)
    en_pool: List[str] = []
    seen = set()
    for row in ds:
        en = row["translation"]["en"].strip()
        if 4 <= len(en) <= 180 and en not in seen:
            seen.add(en)
            en_pool.append(en)
        if len(en_pool) >= max_samples:
            break

    print(f"[Distill] Translating {len(en_pool)} sentences with {model_id} (batch={batch_size})...")
    tok = AutoTokenizer.from_pretrained(model_id)
    model = AutoModelForSeq2SeqLM.from_pretrained(model_id, torch_dtype=dtype).to(device)
    model.eval()

    kept = 0
    dropped = 0
    out_pairs_jsonl.parent.mkdir(parents=True, exist_ok=True)
    with out_pairs_jsonl.open("w", encoding="utf-8") as fout, torch.no_grad():
        for i in range(0, len(en_pool), batch_size):
            batch_en = en_pool[i : i + batch_size]
            prompts = [f"<2fa> {s}" for s in batch_en]
            enc = tok(prompts, return_tensors="pt", padding=True, truncation=True, max_length=128).to(device)
            gen = model.generate(**enc, max_new_tokens=96, num_beams=2)
            decoded = tok.batch_decode(gen, skip_special_tokens=True)
            for en_s, fa_s in zip(batch_en, decoded):
                if is_clean_en_fa_pair(en_s, fa_s):
                    fout.write(json.dumps({"en": en_s, "fa": fa_s.strip()}, ensure_ascii=False) + "\n")
                    kept += 1
                else:
                    dropped += 1
            if (i // batch_size) % 25 == 0:
                print(f"[Distill] progress {min(i + batch_size, len(en_pool))}/{len(en_pool)} | kept={kept} dropped={dropped}")

    print(f"[Distill] Done -> {out_pairs_jsonl} (kept={kept}, dropped={dropped})")


def export_nxmt_v3(state_dict: dict, cfg: dict, tok_json_str: str, out_path: Path):
    """Export a PyTorch Nexora-MT student to `.nxmt` v3 (row-wise INT8 + f16 norms) for nexora_mt.rs."""
    import numpy as np

    tensors_meta = []
    payload_chunks = []
    offset = 0
    for name, tensor in state_dict.items():
        arr = tensor.detach().cpu().float().numpy()
        if arr.ndim == 2:
            row_max = np.max(np.abs(arr), axis=1, keepdims=True)
            scales = np.maximum(row_max / 127.0, 1e-8).astype(np.float32)
            q = np.clip(np.round(arr / scales), -127, 127).astype(np.int8)
            raw = scales.reshape(-1).tobytes() + q.tobytes()
            dtype = "i8_row"
        else:
            raw = arr.astype(np.float16).tobytes()
            dtype = "f16"
        tensors_meta.append({
            "name": name,
            "shape": list(arr.shape),
            "dtype": dtype,
            "scale": 1.0,
            "offset": offset,
            "nbytes": len(raw),
        })
        payload_chunks.append(raw)
        offset += len(raw)

    header_bytes = json.dumps(
        {"cfg": cfg, "tokenizer_json": tok_json_str, "tensors": tensors_meta},
        ensure_ascii=False,
    ).encode("utf-8")

    out_path.parent.mkdir(parents=True, exist_ok=True)
    with out_path.open("wb") as f:
        f.write(b"NXMT")
        f.write(struct.pack("<II", 3, len(header_bytes)))
        f.write(header_bytes)
        for chunk in payload_chunks:
            f.write(chunk)

    sha = hashlib.sha256(out_path.read_bytes()).hexdigest()
    mb = out_path.stat().st_size / (1024 * 1024)
    print(f"[Export] {out_path} ({mb:.2f} MB) | SHA-256: {sha}")


def main():
    ap = argparse.ArgumentParser(description="NEXORA Phase 2 MT Teacher & Pilot Distillation")
    sub = ap.add_subparsers(dest="cmd", required=True)

    p_tea = sub.add_parser("score-teacher", help="Score MADLAD-400 3B on en_100_test_set.jsonl")
    p_tea.add_argument("--eval-set", type=Path, required=True)
    p_tea.add_argument("--out", type=Path, required=True)
    p_tea.add_argument("--model", default="google/madlad400-3b-mt")

    p_dis = sub.add_parser("distill-data", help="Generate filtered pilot en->fa pairs via MADLAD-400")
    p_dis.add_argument("--out", type=Path, required=True)
    p_dis.add_argument("--max-samples", type=int, default=50_000)
    p_dis.add_argument("--batch-size", type=int, default=32)

    p_flt = sub.add_parser("test-filter", help="Run self-check on the EN->FA quality filter")

    args = ap.parse_args()
    if args.cmd == "score-teacher":
        score_teacher_madlad400(args.eval_set, args.out, args.model)
    elif args.cmd == "distill-data":
        build_distilled_pilot_data(args.out, args.max_samples, args.batch_size)
    elif args.cmd == "test-filter":
        assert is_clean_en_fa_pair("Push B site now!", "الان به سایت B حمله کن!")
        assert not is_clean_en_fa_pair("Push B site now!", "Push B site now!")
        assert not is_clean_en_fa_pair("Hello", "سلام سلام سلام سلام سلام سلام")
        print("Filter self-check passed!")


if __name__ == "__main__":
    main()
