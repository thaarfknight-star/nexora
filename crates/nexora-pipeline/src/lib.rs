//! Core traits, bounded FIFO pipeline runner, and benchmark utilities for NEXORA.
//!
//! - Phase 1: Stage traits (`VadEngine`, `SttEngine`, `MtEngine`, `TtsEngine`),
//!   bounded zero-drop FIFO threading, WAV loading/resampling, latency telemetry,
//!   and the 100-sentence English evaluation dataset loader.
//! - Phase 2: In-process `RealNexoraMt` adapter over `src-tauri/src/nexora_mt.rs`
//!   (`.nxmt` v1-v3, zero network calls), hardware profile auto-detection
//!   (`Low` / `Balanced` / `High` for all-systems usability), process RSS tracking,
//!   and side-by-side MT comparison report generation.

#[path = "../../../src-tauri/src/nexora_mt.rs"]
pub mod nexora_mt;

use crossbeam_channel::bounded;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs::File;
use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::thread;
use std::time::Instant;
use sysinfo::{Pid, ProcessesToUpdate, System};

/// Target sample rate for VAD and STT stages.
pub const TARGET_SAMPLE_RATE: u32 = 16_000;

/// Default bounded FIFO capacity between pipeline stages.
/// Backpressure blocks the upstream stage rather than dropping finalized sentences.
pub const DEFAULT_CHANNEL_CAPACITY: usize = 64;

/// Adaptive hardware profile so NEXORA runs smoothly on low-end laptops and gaming rigs alike.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum HardwareProfile {
    /// <= 4 logical cores or <= 8 GB RAM: keep thread budget minimal (2 threads) so games don't stutter.
    Low,
    /// 5-8 logical cores and > 8 GB RAM: balanced 3-4 worker threads.
    Balanced,
    /// > 8 logical cores and >= 16 GB RAM: full speed with 4-6 worker threads.
    High,
}

impl HardwareProfile {
    pub fn classify(logical_cores: usize, total_ram_mb: u64) -> Self {
        if logical_cores <= 4 || total_ram_mb <= 8_500 {
            Self::Low
        } else if logical_cores <= 8 || total_ram_mb < 15_500 {
            Self::Balanced
        } else {
            Self::High
        }
    }

    /// Recommended CPU thread budget for ML inference so foreground games keep headroom.
    pub fn recommended_ml_threads(self) -> usize {
        match self {
            Self::Low => 2,
            Self::Balanced => 3,
            Self::High => 4,
        }
    }
}

/// Snapshot of the host test machine and current process memory usage.
#[derive(Debug, Clone, Serialize)]
pub struct MachineInfo {
    pub os: String,
    pub arch: String,
    pub cpu_brand: String,
    pub logical_cores: usize,
    pub total_ram_mb: u64,
    pub profile: HardwareProfile,
    pub recommended_ml_threads: usize,
}

impl MachineInfo {
    pub fn detect() -> Self {
        let mut sys = System::new();
        sys.refresh_cpu_list(sysinfo::CpuRefreshKind::everything());
        sys.refresh_memory();
        let logical_cores = sys.cpus().len().max(1);
        let cpu_brand = sys
            .cpus()
            .first()
            .map(|c| c.brand().trim().to_string())
            .filter(|b| !b.is_empty())
            .unwrap_or_else(|| "Unknown CPU".to_string());
        let total_ram_mb = sys.total_memory() / (1024 * 1024);
        let profile = HardwareProfile::classify(logical_cores, total_ram_mb);
        Self {
            os: std::env::consts::OS.to_string(),
            arch: std::env::consts::ARCH.to_string(),
            cpu_brand,
            logical_cores,
            total_ram_mb,
            profile,
            recommended_ml_threads: profile.recommended_ml_threads(),
        }
    }
}

/// Returns current process resident memory (RSS) in megabytes.
pub fn current_process_rss_mb() -> f64 {
    let mut sys = System::new();
    let pid = Pid::from_u32(std::process::id());
    sys.refresh_processes(ProcessesToUpdate::Some(&[pid]), true);
    sys.process(pid)
        .map(|p| p.memory() as f64 / (1024.0 * 1024.0))
        .unwrap_or(0.0)
}

/// A mono 16 kHz PCM f32 audio chunk (typically 20-32 ms).
#[derive(Debug, Clone)]
pub struct AudioChunk {
    pub seq: u64,
    pub start_ms: u64,
    pub samples: Vec<f32>,
}

/// A VAD-delimited speech segment ready for STT.
#[derive(Debug, Clone)]
pub struct SpeechSegment {
    pub id: u64,
    pub start_ms: u64,
    pub end_ms: u64,
    pub samples: Vec<f32>,
    pub vad_latency_ms: f64,
}

/// Output emitted by an STT engine for a speech segment.
#[derive(Debug, Clone)]
pub struct FinalizedSentence {
    pub id: u64,
    pub start_ms: u64,
    pub end_ms: u64,
    pub text_en: String,
    pub vad_latency_ms: f64,
    pub stt_latency_ms: f64,
}

/// Output emitted by an MT engine.
#[derive(Debug, Clone)]
pub struct TranslatedSentence {
    pub id: u64,
    pub start_ms: u64,
    pub end_ms: u64,
    pub text_en: String,
    pub text_fa: String,
    pub vad_latency_ms: f64,
    pub stt_latency_ms: f64,
    pub mt_latency_ms: f64,
}

/// Output emitted by a TTS engine.
#[derive(Debug, Clone)]
pub struct SynthesizedAudio {
    pub id: u64,
    pub text_en: String,
    pub text_fa: String,
    pub sample_rate: u32,
    pub pcm_f32: Vec<f32>,
    pub vad_latency_ms: f64,
    pub stt_latency_ms: f64,
    pub mt_latency_ms: f64,
    pub tts_latency_ms: f64,
}

/// Voice Activity Detection stage (will host Silero VAD in Phase 3).
pub trait VadEngine: Send + 'static {
    /// Feed a 16 kHz mono chunk; returns `Some(samples)` when an utterance completes.
    fn push_chunk(&mut self, chunk: &AudioChunk) -> Option<SpeechSegment>;

    /// Flush any trailing active speech at end-of-stream.
    fn flush(&mut self) -> Option<SpeechSegment>;
}

/// Speech-to-Text stage (will host in-process whisper.cpp or sherpa-onnx in Phase 3).
pub trait SttEngine: Send + 'static {
    fn name(&self) -> &'static str;
    fn transcribe(&mut self, segment: &SpeechSegment) -> Result<String, String>;
}

/// Offline Machine Translation stage (real `RealNexoraMt` in Phase 2, zero network calls).
pub trait MtEngine: Send + 'static {
    fn name(&self) -> &'static str;
    fn translate_en_to_fa(&mut self, text_en: &str) -> Result<String, String>;
}

/// Offline Text-to-Speech stage (will host in-process Persian Piper + persian_g2p in Phase 5).
pub trait TtsEngine: Send + 'static {
    fn name(&self) -> &'static str;
    fn synthesize_fa(&mut self, text_fa: &str) -> Result<(u32, Vec<f32>), String>;
}

/// In-process offline `Nexora-MT` engine loaded once from a `.nxmt` file.
/// Never performs any network call or silent fallback.
pub struct RealNexoraMt {
    engine: nexora_mt::NexoraMtEngine,
    max_new_tokens: usize,
    model_size_mb: f64,
    load_time_ms: f64,
}

impl RealNexoraMt {
    /// Load a `.nxmt` v1-v3 model file once into RAM.
    pub fn from_file(path: &Path, max_new_tokens: usize) -> Result<Self, String> {
        let model_size_mb = std::fs::metadata(path)
            .map(|m| m.len() as f64 / (1024.0 * 1024.0))
            .unwrap_or(0.0);
        let t0 = Instant::now();
        let engine = nexora_mt::NexoraMtEngine::from_file(path)?;
        let load_time_ms = t0.elapsed().as_secs_f64() * 1000.0;
        Ok(Self {
            engine,
            max_new_tokens: max_new_tokens.max(1),
            model_size_mb,
            load_time_ms,
        })
    }

    pub fn model_size_mb(&self) -> f64 {
        self.model_size_mb
    }

    pub fn load_time_ms(&self) -> f64 {
        self.load_time_ms
    }
}

impl MtEngine for RealNexoraMt {
    fn name(&self) -> &'static str {
        "nexora-mt-nxmt-offline"
    }

    fn translate_en_to_fa(&mut self, text_en: &str) -> Result<String, String> {
        Ok(self.engine.translate(text_en, self.max_new_tokens))
    }
}

/// Per-sentence latency record for reporting.
#[derive(Debug, Clone, Serialize)]
pub struct SentenceReport {
    pub id: u64,
    pub text_en: String,
    pub text_fa: String,
    pub vad_ms: f64,
    pub stt_ms: f64,
    pub mt_ms: f64,
    pub tts_ms: f64,
    pub subtitle_total_ms: f64,
    pub dubbing_total_ms: f64,
    pub tts_samples: usize,
}

/// Aggregate latency statistics across a benchmark run.
#[derive(Debug, Clone, Serialize)]
pub struct LatencyStats {
    pub count: usize,
    pub p50_ms: f64,
    pub p95_ms: f64,
    pub max_ms: f64,
}

/// Full benchmark summary returned by `run_audio_pipeline`.
#[derive(Debug, Clone, Serialize)]
pub struct BenchmarkSummary {
    pub sentences_in: usize,
    pub sentences_out: usize,
    pub dropped_sentences: usize,
    pub vad: LatencyStats,
    pub stt: LatencyStats,
    pub mt: LatencyStats,
    pub tts: LatencyStats,
    pub subtitle_total: LatencyStats,
    pub dubbing_total: LatencyStats,
    pub items: Vec<SentenceReport>,
}

/// Compute p50, p95, and max over a slice of millisecond measurements.
pub fn compute_stats(values: &[f64]) -> LatencyStats {
    if values.is_empty() {
        return LatencyStats {
            count: 0,
            p50_ms: 0.0,
            p95_ms: 0.0,
            max_ms: 0.0,
        };
    }
    let mut sorted = values.to_vec();
    sorted.sort_by(|a, b| a.total_cmp(b));
    let n = sorted.len();
    let p50 = sorted[((n - 1) as f64 * 0.50).round() as usize];
    let p95 = sorted[((n - 1) as f64 * 0.95).round() as usize];
    let max = sorted[n - 1];
    LatencyStats {
        count: n,
        p50_ms: p50,
        p95_ms: p95,
        max_ms: max,
    }
}

/// Load a WAV file, downmix to mono f32 in `[-1.0, 1.0]`, and resample to 16 kHz.
pub fn load_wav_16k_mono(path: &Path) -> Result<Vec<f32>, String> {
    let mut reader = hound::WavReader::open(path)
        .map_err(|e| format!("Failed to open WAV {}: {e}", path.display()))?;
    let spec = reader.spec();
    let channels = spec.channels.max(1) as usize;

    let raw: Vec<f32> = match spec.sample_format {
        hound::SampleFormat::Float => reader
            .samples::<f32>()
            .collect::<Result<Vec<f32>, _>>()
            .map_err(|e| format!("WAV float decode error: {e}"))?,
        hound::SampleFormat::Int => {
            let max_val = (1i64 << (spec.bits_per_sample.saturating_sub(1))) as f32;
            reader
                .samples::<i32>()
                .map(|res| res.map(|s| s as f32 / max_val))
                .collect::<Result<Vec<f32>, _>>()
                .map_err(|e| format!("WAV int decode error: {e}"))?
        }
    };

    let mono: Vec<f32> = if channels == 1 {
        raw
    } else {
        raw.chunks(channels)
            .map(|frame| frame.iter().sum::<f32>() / frame.len() as f32)
            .collect()
    };

    Ok(resample_linear(&mono, spec.sample_rate, TARGET_SAMPLE_RATE))
}

/// Simple linear resampler for the Phase 1/2 benchmark CLI (Phase 3/4 uses `rubato`).
pub fn resample_linear(input: &[f32], src_rate: u32, dst_rate: u32) -> Vec<f32> {
    if input.is_empty() || src_rate == 0 || src_rate == dst_rate {
        return input.to_vec();
    }
    let ratio = dst_rate as f64 / src_rate as f64;
    let out_len = ((input.len() as f64) * ratio).round().max(1.0) as usize;
    let mut out = Vec::with_capacity(out_len);
    for i in 0..out_len {
        let src_pos = (i as f64) / ratio;
        let idx = src_pos.floor() as usize;
        let frac = (src_pos - idx as f64) as f32;
        let s0 = input[idx.min(input.len() - 1)];
        let s1 = input[(idx + 1).min(input.len() - 1)];
        out.push(s0 + (s1 - s0) * frac);
    }
    out
}

/// Write a synthetic 16 kHz mono WAV containing speech-like bursts separated by pauses.
pub fn write_sample_wav(path: &Path, num_utterances: usize) -> Result<(), String> {
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: TARGET_SAMPLE_RATE,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut writer = hound::WavWriter::create(path, spec)
        .map_err(|e| format!("Failed to create sample WAV {}: {e}", path.display()))?;

    let speech_samples = (TARGET_SAMPLE_RATE as f32 * 1.2) as usize;
    let silence_samples = (TARGET_SAMPLE_RATE as f32 * 0.5) as usize;

    for u in 0..num_utterances {
        let freq = 220.0 + (u as f32 * 35.0);
        for i in 0..speech_samples {
            let t = i as f32 / TARGET_SAMPLE_RATE as f32;
            let val = 0.25 * (2.0 * std::f32::consts::PI * freq * t).sin();
            writer
                .write_sample((val * i16::MAX as f32) as i16)
                .map_err(|e| format!("WAV write error: {e}"))?;
        }
        for _ in 0..silence_samples {
            writer
                .write_sample(0i16)
                .map_err(|e| format!("WAV write error: {e}"))?;
        }
    }
    writer
        .finalize()
        .map_err(|e| format!("WAV finalize error: {e}"))
}

/// Run the full multi-threaded bounded-FIFO pipeline over 16 kHz mono audio.
/// Guaranteed zero dropped finalized sentences: bounded channels apply backpressure.
pub fn run_audio_pipeline<V, S, M, T>(
    samples_16k: &[f32],
    mut vad: V,
    mut stt: S,
    mut mt: M,
    mut tts: T,
    channel_cap: usize,
) -> Result<BenchmarkSummary, String>
where
    V: VadEngine,
    S: SttEngine,
    M: MtEngine,
    T: TtsEngine,
{
    let cap = channel_cap.max(1);
    let (seg_tx, seg_rx) = bounded::<SpeechSegment>(cap);
    let (stt_tx, stt_rx) = bounded::<FinalizedSentence>(cap);
    let (mt_tx, mt_rx) = bounded::<TranslatedSentence>(cap);
    let (tts_tx, tts_rx) = bounded::<SynthesizedAudio>(cap);

    let stt_handle = thread::spawn(move || -> Result<(), String> {
        for seg in seg_rx {
            let t0 = Instant::now();
            let text_en = stt.transcribe(&seg)?;
            let stt_ms = t0.elapsed().as_secs_f64() * 1000.0;
            if !text_en.trim().is_empty() {
                stt_tx
                    .send(FinalizedSentence {
                        id: seg.id,
                        start_ms: seg.start_ms,
                        end_ms: seg.end_ms,
                        text_en,
                        vad_latency_ms: seg.vad_latency_ms,
                        stt_latency_ms: stt_ms,
                    })
                    .map_err(|e| format!("STT->MT channel closed: {e}"))?;
            }
        }
        Ok(())
    });

    let mt_handle = thread::spawn(move || -> Result<(), String> {
        for sent in stt_rx {
            let t0 = Instant::now();
            let text_fa = mt.translate_en_to_fa(&sent.text_en)?;
            let mt_ms = t0.elapsed().as_secs_f64() * 1000.0;
            mt_tx
                .send(TranslatedSentence {
                    id: sent.id,
                    start_ms: sent.start_ms,
                    end_ms: sent.end_ms,
                    text_en: sent.text_en,
                    text_fa,
                    vad_latency_ms: sent.vad_latency_ms,
                    stt_latency_ms: sent.stt_latency_ms,
                    mt_latency_ms: mt_ms,
                })
                .map_err(|e| format!("MT->TTS channel closed: {e}"))?;
        }
        Ok(())
    });

    let tts_handle = thread::spawn(move || -> Result<(), String> {
        for tr in mt_rx {
            let t0 = Instant::now();
            let (sample_rate, pcm_f32) = tts.synthesize_fa(&tr.text_fa)?;
            let tts_ms = t0.elapsed().as_secs_f64() * 1000.0;
            tts_tx
                .send(SynthesizedAudio {
                    id: tr.id,
                    text_en: tr.text_en,
                    text_fa: tr.text_fa,
                    sample_rate,
                    pcm_f32,
                    vad_latency_ms: tr.vad_latency_ms,
                    stt_latency_ms: tr.stt_latency_ms,
                    mt_latency_ms: tr.mt_latency_ms,
                    tts_latency_ms: tts_ms,
                })
                .map_err(|e| format!("TTS->sink channel closed: {e}"))?;
        }
        Ok(())
    });

    let chunk_size = 512usize;
    let mut sentences_in = 0usize;
    for (seq, win) in samples_16k.chunks(chunk_size).enumerate() {
        let start_ms = (seq as u64 * chunk_size as u64 * 1000) / TARGET_SAMPLE_RATE as u64;
        let chunk = AudioChunk {
            seq: seq as u64,
            start_ms,
            samples: win.to_vec(),
        };
        if let Some(seg) = vad.push_chunk(&chunk) {
            sentences_in += 1;
            seg_tx
                .send(seg)
                .map_err(|e| format!("VAD->STT channel closed: {e}"))?;
        }
    }
    if let Some(seg) = vad.flush() {
        sentences_in += 1;
        seg_tx
            .send(seg)
            .map_err(|e| format!("VAD flush send failed: {e}"))?;
    }
    drop(seg_tx);

    let mut items = Vec::new();
    let mut vad_v = Vec::new();
    let mut stt_v = Vec::new();
    let mut mt_v = Vec::new();
    let mut tts_v = Vec::new();
    let mut sub_v = Vec::new();
    let mut dub_v = Vec::new();

    for out in tts_rx {
        let subtitle_total_ms = out.vad_latency_ms + out.stt_latency_ms + out.mt_latency_ms;
        let dubbing_total_ms = subtitle_total_ms + out.tts_latency_ms;
        vad_v.push(out.vad_latency_ms);
        stt_v.push(out.stt_latency_ms);
        mt_v.push(out.mt_latency_ms);
        tts_v.push(out.tts_latency_ms);
        sub_v.push(subtitle_total_ms);
        dub_v.push(dubbing_total_ms);
        items.push(SentenceReport {
            id: out.id,
            text_en: out.text_en,
            text_fa: out.text_fa,
            vad_ms: out.vad_latency_ms,
            stt_ms: out.stt_latency_ms,
            mt_ms: out.mt_latency_ms,
            tts_ms: out.tts_latency_ms,
            subtitle_total_ms,
            dubbing_total_ms,
            tts_samples: out.pcm_f32.len(),
        });
    }

    stt_handle.join().map_err(|_| "STT thread panicked")??;
    mt_handle.join().map_err(|_| "MT thread panicked")??;
    tts_handle.join().map_err(|_| "TTS thread panicked")??;

    let sentences_out = items.len();
    Ok(BenchmarkSummary {
        sentences_in,
        sentences_out,
        dropped_sentences: sentences_in.saturating_sub(sentences_out),
        vad: compute_stats(&vad_v),
        stt: compute_stats(&stt_v),
        mt: compute_stats(&mt_v),
        tts: compute_stats(&tts_v),
        subtitle_total: compute_stats(&sub_v),
        dubbing_total: compute_stats(&dub_v),
        items,
    })
}

/// Evaluation sentence entry in `benchmarks/en_100_test_set.jsonl`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EvalSentence {
    pub id: u32,
    pub category: String,
    pub en: String,
}

/// Output row written by MT evaluation runs (`--eval-set ... --out ...`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MtEvalRow {
    pub id: u32,
    pub category: String,
    pub en: String,
    pub fa: String,
    pub latency_ms: f64,
    pub engine: String,
}

/// Load a JSONL evaluation set of English sentences.
pub fn load_eval_set(path: &Path) -> Result<Vec<EvalSentence>, String> {
    let file = File::open(path)
        .map_err(|e| format!("Failed to open eval set {}: {e}", path.display()))?;
    let reader = BufReader::new(file);
    let mut out = Vec::new();
    for (idx, line) in reader.lines().enumerate() {
        let line = line.map_err(|e| format!("Read error at line {}: {e}", idx + 1))?;
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let item: EvalSentence = serde_json::from_str(trimmed)
            .map_err(|e| format!("JSON parse error at line {}: {e}", idx + 1))?;
        out.push(item);
    }
    Ok(out)
}

/// Load MT evaluation rows from a JSONL file produced by `nexora_bench` or `distill_pilot.py`.
pub fn load_mt_eval_rows(path: &Path) -> Result<Vec<MtEvalRow>, String> {
    let file = File::open(path)
        .map_err(|e| format!("Failed to open MT results {}: {e}", path.display()))?;
    let reader = BufReader::new(file);
    let mut out = Vec::new();
    for (idx, line) in reader.lines().enumerate() {
        let line = line.map_err(|e| format!("Read error at line {}: {e}", idx + 1))?;
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let row: MtEvalRow = serde_json::from_str(trimmed)
            .map_err(|e| format!("JSON parse error at line {}: {e}", idx + 1))?;
        out.push(row);
    }
    Ok(out)
}

/// Write a side-by-side Markdown report comparing current Nexora-MT, Teacher, and Pilot outputs.
pub fn write_comparison_markdown(
    current_path: &Path,
    teacher_path: &Path,
    pilot_path: &Path,
    out_path: &Path,
) -> Result<(), String> {
    let cur = load_mt_eval_rows(current_path)?;
    let tea = load_mt_eval_rows(teacher_path)?;
    let pil = load_mt_eval_rows(pilot_path)?;

    let tea_map: HashMap<u32, &MtEvalRow> = tea.iter().map(|r| (r.id, r)).collect();
    let pil_map: HashMap<u32, &MtEvalRow> = pil.iter().map(|r| (r.id, r)).collect();

    let cur_stats = compute_stats(&cur.iter().map(|r| r.latency_ms).collect::<Vec<_>>());
    let tea_stats = compute_stats(&tea.iter().map(|r| r.latency_ms).collect::<Vec<_>>());
    let pil_stats = compute_stats(&pil.iter().map(|r| r.latency_ms).collect::<Vec<_>>());

    let mut f = File::create(out_path)
        .map_err(|e| format!("Failed to create {}: {e}", out_path.display()))?;
    writeln!(f, "# Phase 2 MT Comparison Report (100-Sentence Eval Set)\n")
        .map_err(|e| e.to_string())?;
    writeln!(f, "| Model | Sentences | p50 (ms) | p95 (ms) | max (ms) |")
        .map_err(|e| e.to_string())?;
    writeln!(f, "|---|---:|---:|---:|---:|").map_err(|e| e.to_string())?;
    writeln!(
        f,
        "| Current Nexora-MT | {} | {:.1} | {:.1} | {:.1} |",
        cur_stats.count, cur_stats.p50_ms, cur_stats.p95_ms, cur_stats.max_ms
    )
    .map_err(|e| e.to_string())?;
    writeln!(
        f,
        "| Teacher (MADLAD-400, Apache-2.0) | {} | {:.1} | {:.1} | {:.1} |",
        tea_stats.count, tea_stats.p50_ms, tea_stats.p95_ms, tea_stats.max_ms
    )
    .map_err(|e| e.to_string())?;
    writeln!(
        f,
        "| Distilled Pilot (Nexora-MT) | {} | {:.1} | {:.1} | {:.1} |\n",
        pil_stats.count, pil_stats.p50_ms, pil_stats.p95_ms, pil_stats.max_ms
    )
    .map_err(|e| e.to_string())?;

    writeln!(
        f,
        "| # | Cat | English | Current Nexora-MT | Teacher (MADLAD-400) | Distilled Pilot |"
    )
    .map_err(|e| e.to_string())?;
    writeln!(f, "|---:|---|---|---|---|---|").map_err(|e| e.to_string())?;

    let esc = |s: &str| s.replace('|', "\\|").replace('\n', " ");
    for r in &cur {
        let t_fa = tea_map.get(&r.id).map(|x| x.fa.as_str()).unwrap_or("-");
        let p_fa = pil_map.get(&r.id).map(|x| x.fa.as_str()).unwrap_or("-");
        writeln!(
            f,
            "| {} | {} | {} | {} | {} | {} |",
            r.id,
            esc(&r.category),
            esc(&r.en),
            esc(&r.fa),
            esc(t_fa),
            esc(p_fa)
        )
        .map_err(|e| e.to_string())?;
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Phase 1 deterministic stub engines (replaced by real ML engines in Phases 2-5)
// ---------------------------------------------------------------------------

/// Energy-based VAD stub for Phase 1/2 benchmark harness testing.
pub struct EnergyVadStub {
    rms_threshold: f32,
    silence_chunks_to_cut: usize,
    in_speech: bool,
    silent_chunks: usize,
    next_id: u64,
    start_ms: u64,
    end_ms: u64,
    buf: Vec<f32>,
}

impl EnergyVadStub {
    pub fn new(rms_threshold: f32, silence_chunks_to_cut: usize) -> Self {
        Self {
            rms_threshold,
            silence_chunks_to_cut: silence_chunks_to_cut.max(1),
            in_speech: false,
            silent_chunks: 0,
            next_id: 1,
            start_ms: 0,
            end_ms: 0,
            buf: Vec::new(),
        }
    }
}

impl VadEngine for EnergyVadStub {
    fn push_chunk(&mut self, chunk: &AudioChunk) -> Option<SpeechSegment> {
        let t0 = Instant::now();
        let energy: f32 = if chunk.samples.is_empty() {
            0.0
        } else {
            (chunk.samples.iter().map(|s| s * s).sum::<f32>() / chunk.samples.len() as f32).sqrt()
        };

        if energy >= self.rms_threshold {
            if !self.in_speech {
                self.in_speech = true;
                self.start_ms = chunk.start_ms;
            }
            self.silent_chunks = 0;
            self.end_ms = chunk.start_ms + 32;
            self.buf.extend_from_slice(&chunk.samples);
            None
        } else if self.in_speech {
            self.silent_chunks += 1;
            self.buf.extend_from_slice(&chunk.samples);
            if self.silent_chunks >= self.silence_chunks_to_cut {
                let id = self.next_id;
                self.next_id += 1;
                self.in_speech = false;
                self.silent_chunks = 0;
                let samples = std::mem::take(&mut self.buf);
                Some(SpeechSegment {
                    id,
                    start_ms: self.start_ms,
                    end_ms: self.end_ms,
                    samples,
                    vad_latency_ms: t0.elapsed().as_secs_f64() * 1000.0,
                })
            } else {
                None
            }
        } else {
            None
        }
    }

    fn flush(&mut self) -> Option<SpeechSegment> {
        if self.in_speech && !self.buf.is_empty() {
            let id = self.next_id;
            self.next_id += 1;
            self.in_speech = false;
            self.silent_chunks = 0;
            let samples = std::mem::take(&mut self.buf);
            Some(SpeechSegment {
                id,
                start_ms: self.start_ms,
                end_ms: self.end_ms,
                samples,
                vad_latency_ms: 0.0,
            })
        } else {
            None
        }
    }
}

/// Deterministic Phase 1 STT stub (replaced in Phase 3).
pub struct MockSttEngine;

impl SttEngine for MockSttEngine {
    fn name(&self) -> &'static str {
        "mock-stt-phase1"
    }

    fn transcribe(&mut self, segment: &SpeechSegment) -> Result<String, String> {
        let dur_ms = segment.end_ms.saturating_sub(segment.start_ms);
        Ok(format!(
            "[stub stt] segment #{} ({} ms, {} samples)",
            segment.id,
            dur_ms,
            segment.samples.len()
        ))
    }
}

/// Deterministic Phase 1 MT stub (when `--nxmt` is not supplied).
pub struct MockMtEngine;

impl MtEngine for MockMtEngine {
    fn name(&self) -> &'static str {
        "mock-mt-phase1"
    }

    fn translate_en_to_fa(&mut self, text_en: &str) -> Result<String, String> {
        Ok(format!("[stub fa] {text_en}"))
    }
}

/// Deterministic Phase 1 TTS stub (replaced by in-process Piper in Phase 5).
pub struct MockTtsEngine;

impl TtsEngine for MockTtsEngine {
    fn name(&self) -> &'static str {
        "mock-tts-phase1"
    }

    fn synthesize_fa(&mut self, text_fa: &str) -> Result<(u32, Vec<f32>), String> {
        let samples = (text_fa.chars().count().max(1) * 441).min(22_050 * 4);
        Ok((22_050, vec![0.0f32; samples]))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;
    use std::path::PathBuf;
    use std::time::Duration;

    struct SlowTtsStub;
    impl TtsEngine for SlowTtsStub {
        fn name(&self) -> &'static str {
            "slow-tts-stub"
        }
        fn synthesize_fa(&mut self, _text_fa: &str) -> Result<(u32, Vec<f32>), String> {
            thread::sleep(Duration::from_millis(2));
            Ok((22_050, vec![0.0; 256]))
        }
    }

    #[test]
    fn zero_drops_under_backpressure() {
        let mut audio = Vec::new();
        for _ in 0..30 {
            audio.extend(std::iter::repeat(0.25f32).take(1600));
            audio.extend(std::iter::repeat(0.0f32).take(4096));
        }
        let summary = run_audio_pipeline(
            &audio,
            EnergyVadStub::new(0.05, 4),
            MockSttEngine,
            MockMtEngine,
            SlowTtsStub,
            2,
        )
        .expect("pipeline should succeed");

        assert_eq!(summary.sentences_in, 30);
        assert_eq!(summary.sentences_out, 30);
        assert_eq!(summary.dropped_sentences, 0);
    }

    #[test]
    fn hardware_profile_scales_for_all_systems() {
        assert_eq!(HardwareProfile::classify(4, 8_192), HardwareProfile::Low);
        assert_eq!(
            HardwareProfile::classify(8, 16_384),
            HardwareProfile::Balanced
        );
        assert_eq!(HardwareProfile::classify(16, 32_768), HardwareProfile::High);
        assert_eq!(HardwareProfile::Low.recommended_ml_threads(), 2);
    }

    #[test]
    fn stats_percentiles_are_accurate() {
        let vals: Vec<f64> = (1..=100).map(|v| v as f64).collect();
        let st = compute_stats(&vals);
        assert_eq!(st.count, 100);
        assert!((st.p50_ms - 51.0).abs() <= 1.0);
        assert!((st.p95_ms - 95.0).abs() <= 1.0);
        assert!((st.max_ms - 100.0).abs() < f64::EPSILON);
    }

    #[test]
    fn linear_resampler_scales_length() {
        let input = vec![0.5f32; 48_000];
        let out = resample_linear(&input, 48_000, 16_000);
        assert_eq!(out.len(), 16_000);
    }

    #[test]
    fn eval_set_has_100_unique_balanced_sentences() {
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("benchmarks")
            .join("en_100_test_set.jsonl");
        let items = load_eval_set(&path).expect("100-sentence eval set must load");
        assert_eq!(items.len(), 100, "Expected exactly 100 sentences");

        let mut ids = HashSet::new();
        let mut texts = HashSet::new();
        let mut counts: HashMap<String, usize> = HashMap::new();
        for item in &items {
            assert!(ids.insert(item.id), "Duplicate id {}", item.id);
            assert!(
                !item.en.trim().is_empty(),
                "Empty sentence at id {}",
                item.id
            );
            assert!(
                texts.insert(item.en.clone()),
                "Duplicate sentence at id {}",
                item.id
            );
            *counts.entry(item.category.clone()).or_insert(0) += 1;
        }
        assert_eq!(counts.get("games").copied(), Some(25));
        assert_eq!(counts.get("streams").copied(), Some(25));
        assert_eq!(counts.get("tech").copied(), Some(25));
        assert_eq!(counts.get("slang").copied(), Some(25));
    }
}
