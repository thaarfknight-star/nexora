//! Phase 1 & Phase 2 Benchmark CLI (`nexora_bench`).
//!
//! Usage:
//!   cargo run -p nexora-pipeline --bin nexora_bench -- --generate-sample-wav sample.wav
//!   cargo run -p nexora-pipeline --bin nexora_bench -- --wav sample.wav [--nxmt model.nxmt]
//!   cargo run -p nexora-pipeline --bin nexora_bench -- --eval-set crates/nexora-pipeline/benchmarks/en_100_test_set.jsonl [--nxmt model.nxmt] [--out results.jsonl]
//!   cargo run -p nexora-pipeline --bin nexora_bench -- --compare current.jsonl teacher.jsonl pilot.jsonl --out mt_comparison.md

use nexora_pipeline::{
    compute_stats, current_process_rss_mb, load_eval_set, load_wav_16k_mono, nexora_mt,
    run_audio_pipeline, write_comparison_markdown, write_sample_wav, EnergyVadStub, MachineInfo,
    MockMtEngine, MockSttEngine, MockTtsEngine, MtEngine, MtEvalRow, RealNexoraMt,
    DEFAULT_CHANNEL_CAPACITY,
};
use std::env;
use std::fs::File;
use std::io::Write;
use std::path::PathBuf;
use std::process;
use std::time::Instant;

fn print_usage() {
    eprintln!(
        "nexora_bench — Offline pipeline & MT benchmark CLI (Phase 1 + Phase 2)\n\
         \n\
         OPTIONS:\n\
           --wav <path.wav> [--nxmt <model.nxmt>]\n\
               Run WAV through VAD -> STT -> MT -> TTS and print per-stage latency\n\
           --generate-sample-wav <path.wav>\n\
               Generate a 16 kHz mono synthetic test WAV (5 utterances)\n\
           --eval-set <path.jsonl> [--nxmt <model.nxmt>] [--out <results.jsonl>]\n\
               Benchmark MT engine over the 100-sentence English test set (latency, RAM, samples)\n\
           --compare <current.jsonl> <teacher.jsonl> <pilot.jsonl> --out <report.md>\n\
               Generate side-by-side Markdown quality & latency comparison table\n\
           --help\n\
               Show this help message"
    );
}

fn print_machine_banner() -> MachineInfo {
    let info = MachineInfo::detect();
    println!(
        "=== Test Machine ===\nOS: {} ({}) | CPU: {} ({} logical cores) | RAM: {} MB\nAdaptive Profile: {:?} (recommended ML threads: {})\n",
        info.os,
        info.arch,
        info.cpu_brand,
        info.logical_cores,
        info.total_ram_mb,
        info.profile,
        info.recommended_ml_threads
    );
    info
}

fn find_flag(args: &[String], flag: &str) -> Option<PathBuf> {
    args.windows(2)
        .find(|w| w[0] == flag)
        .map(|w| PathBuf::from(&w[1]))
}

fn run_wav_mode(path: PathBuf, nxmt_path: Option<PathBuf>) -> Result<(), String> {
    print_machine_banner();
    let t_load = Instant::now();
    let samples = load_wav_16k_mono(&path)?;
    let load_ms = t_load.elapsed().as_secs_f64() * 1000.0;
    let audio_sec = samples.len() as f64 / 16_000.0;
    println!(
        "Loaded WAV: {} ({:.2} s @ 16 kHz mono, load+resample: {:.2} ms)\n",
        path.display(),
        audio_sec,
        load_ms
    );

    let summary = if let Some(model_p) = nxmt_path {
        let rss_before = current_process_rss_mb();
        let mt = RealNexoraMt::from_file(&model_p, nexora_mt::DEFAULT_MAX_NEW_TOKENS)?;
        let rss_after = current_process_rss_mb();
        println!(
            "Loaded Nexora-MT: {} ({:.2} MB file, load: {:.1} ms, RSS: {:.1} -> {:.1} MB)\n",
            model_p.display(),
            mt.model_size_mb(),
            mt.load_time_ms(),
            rss_before,
            rss_after
        );
        run_audio_pipeline(
            &samples,
            EnergyVadStub::new(0.03, 10),
            MockSttEngine,
            mt,
            MockTtsEngine,
            DEFAULT_CHANNEL_CAPACITY,
        )?
    } else {
        run_audio_pipeline(
            &samples,
            EnergyVadStub::new(0.03, 10),
            MockSttEngine,
            MockMtEngine,
            MockTtsEngine,
            DEFAULT_CHANNEL_CAPACITY,
        )?
    };

    for item in &summary.items {
        println!(
            "[#{:02}] VAD={:.2}ms | STT={:.2}ms | MT={:.2}ms | TTS={:.2}ms | Sub={:.2}ms | Dub={:.2}ms",
            item.id,
            item.vad_ms,
            item.stt_ms,
            item.mt_ms,
            item.tts_ms,
            item.subtitle_total_ms,
            item.dubbing_total_ms
        );
        println!("      EN: {}", item.text_en);
        println!("      FA: {} (audio: {} samples)", item.text_fa, item.tts_samples);
    }

    println!("\n=== Summary ===");
    println!(
        "Sentences in: {} | out: {} | dropped: {}",
        summary.sentences_in, summary.sentences_out, summary.dropped_sentences
    );
    println!(
        "Subtitle End  p50={:.2}ms  p95={:.2}ms  (target <= 1500 ms)",
        summary.subtitle_total.p50_ms, summary.subtitle_total.p95_ms
    );
    println!(
        "Dubbing Start p50={:.2}ms  p95={:.2}ms  (target <= 2500 ms)",
        summary.dubbing_total.p50_ms, summary.dubbing_total.p95_ms
    );
    Ok(())
}

fn run_eval_with_engine<M: MtEngine>(
    mut mt: M,
    items: &[nexora_pipeline::EvalSentence],
    out_path: Option<PathBuf>,
    rss_before_mb: f64,
    rss_after_load_mb: f64,
) -> Result<(), String> {
    let mut latencies = Vec::with_capacity(items.len());
    let mut rows = Vec::with_capacity(items.len());

    // Sample IDs across all 4 categories (3 per category) for quick terminal inspection
    let sample_ids = [1u32, 8, 15, 26, 30, 44, 51, 56, 71, 76, 80, 91];

    for item in items {
        let t0 = Instant::now();
        let fa = mt.translate_en_to_fa(&item.en)?;
        let ms = t0.elapsed().as_secs_f64() * 1000.0;
        latencies.push(ms);
        if sample_ids.contains(&item.id) {
            println!("[#{:03} | {:7}] ({:.1} ms)", item.id, item.category, ms);
            println!("  EN: {}", item.en);
            println!("  FA: {}", fa);
        }
        rows.push(MtEvalRow {
            id: item.id,
            category: item.category.clone(),
            en: item.en.clone(),
            fa,
            latency_ms: ms,
            engine: mt.name().to_string(),
        });
    }

    let rss_peak_mb = current_process_rss_mb();
    let st = compute_stats(&latencies);
    println!("\n=== MT Eval Summary ({}) ===", mt.name());
    println!(
        "Sentences: {} | p50={:.1}ms | p95={:.1}ms | max={:.1}ms",
        st.count, st.p50_ms, st.p95_ms, st.max_ms
    );
    println!(
        "Process RSS: before={:.1} MB | after_load={:.1} MB | after_eval={:.1} MB (delta={:.1} MB)",
        rss_before_mb,
        rss_after_load_mb,
        rss_peak_mb,
        (rss_peak_mb - rss_before_mb).max(0.0)
    );

    if let Some(out_p) = out_path {
        let mut f = File::create(&out_p)
            .map_err(|e| format!("Failed to create {}: {e}", out_p.display()))?;
        for r in &rows {
            let line = serde_json::to_string(r).map_err(|e| e.to_string())?;
            writeln!(f, "{line}").map_err(|e| e.to_string())?;
        }
        println!("Saved full JSONL results to: {}", out_p.display());
    }
    Ok(())
}

fn run_eval_mode(
    eval_path: PathBuf,
    nxmt_path: Option<PathBuf>,
    out_path: Option<PathBuf>,
) -> Result<(), String> {
    print_machine_banner();
    let items = load_eval_set(&eval_path)?;
    let rss_before = current_process_rss_mb();

    if let Some(model_p) = nxmt_path {
        let mt = RealNexoraMt::from_file(&model_p, nexora_mt::DEFAULT_MAX_NEW_TOKENS)?;
        let rss_after = current_process_rss_mb();
        println!(
            "Loaded {} ({:.2} MB on disk, cold load: {:.1} ms)\n",
            model_p.display(),
            mt.model_size_mb(),
            mt.load_time_ms()
        );
        run_eval_with_engine(mt, &items, out_path, rss_before, rss_after)
    } else {
        println!("No --nxmt model supplied; running Phase 1 stub engine.\n");
        let rss_after = current_process_rss_mb();
        run_eval_with_engine(MockMtEngine, &items, out_path, rss_before, rss_after)
    }
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.is_empty() || args.iter().any(|a| a == "--help" || a == "-h") {
        print_usage();
        return;
    }

    let nxmt_path = find_flag(&args, "--nxmt");
    let out_path = find_flag(&args, "--out");

    let res = match args[0].as_str() {
        "--wav" => {
            if args.len() < 2 {
                Err("Missing path after --wav".to_string())
            } else {
                run_wav_mode(PathBuf::from(&args[1]), nxmt_path)
            }
        }
        "--generate-sample-wav" => {
            if args.len() < 2 {
                Err("Missing path after --generate-sample-wav".to_string())
            } else {
                let p = PathBuf::from(&args[1]);
                write_sample_wav(&p, 5).map(|_| println!("Generated sample WAV: {}", p.display()))
            }
        }
        "--eval-set" => {
            if args.len() < 2 {
                Err("Missing path after --eval-set".to_string())
            } else {
                run_eval_mode(PathBuf::from(&args[1]), nxmt_path, out_path)
            }
        }
        "--compare" => {
            if args.len() < 4 {
                Err("Usage: --compare <current.jsonl> <teacher.jsonl> <pilot.jsonl> --out <report.md>".to_string())
            } else {
                let target = out_path.unwrap_or_else(|| PathBuf::from("mt_comparison.md"));
                write_comparison_markdown(
                    &PathBuf::from(&args[1]),
                    &PathBuf::from(&args[2]),
                    &PathBuf::from(&args[3]),
                    &target,
                )
                .map(|_| println!("Wrote side-by-side MT comparison report to: {}", target.display()))
            }
        }
        other => Err(format!("Unknown argument: {other}")),
    };

    if let Err(err) = res {
        eprintln!("Error: {err}");
        print_usage();
        process::exit(1);
    }
}
