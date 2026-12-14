//! Core traits, bounded FIFO pipeline runner, and benchmark utilities for NEXORA.
//!
//! - Phase 1: Stage traits (`VadEngine`, `SttEngine`, `MtEngine`, `TtsEngine`),
//!   bounded zero-drop FIFO threading, WAV loading, latency telemetry, and 100-sentence EN set.
//! - Phase 2: In-process `RealNexoraMt` over `src-tauri/src/nexora_mt.rs`, adaptive
//!   `HardwareProfile` (`Low` / `Balanced` / `High`), RSS tracking, and MT comparison report.
//! - Phase 3: Anti-aliased windowed-sinc 16 kHz resampler (`resample`), `AdaptiveSpectralVad`
//!   + optional `SileroVadOnnx` (`vad`), `LocalAgreementPolicy` + optional `WhisperInProcessStt`
//!   (`stt`), punctuation/pause/clause-boundary `SentenceSegmenter` (`segmenter`), and `wer`.

#[path = "../../../src-tauri/src/nexora_mt.rs"]
pub mod nexora_mt;

#[path = "../../../src-tauri/src/persian_g2p.rs"]
pub mod persian_g2p;

pub mod model_store;
pub mod resample;
pub mod segmenter;
pub mod shared_pipeline;
pub mod stt;
pub mod subtitles;
pub mod tts;
pub mod vad;
pub mod wer;

use crate::segmenter::{SegmenterConfig, SentenceSegmenter};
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
    Low,
    Balanced,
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

/// Snapshot of the host test machine and recommended hardware profile.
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

/// Output emitted by STT + Segmenter for a finalized English sentence.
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

/// Voice Activity Detection stage.
pub trait VadEngine: Send + 'static {
    fn push_chunk(&mut self, chunk: &AudioChunk) -> Option<SpeechSegment>;
    fn flush(&mut self) -> Option<SpeechSegment>;
}

/// Speech-to-Text stage.
pub trait SttEngine: Send + 'static {
    fn name(&self) -> &'static str;
    fn transcribe(&mut self, segment: &SpeechSegment) -> Result<String, String>;
}

/// Offline Machine Translation stage (zero network calls).
pub trait MtEngine: Send + 'static {
    fn name(&self) -> &'static str;
    fn translate_en_to_fa(&mut self, text_en: &str) -> Result<String, String>;
}

/// Offline Text-to-Speech stage.
pub trait TtsEngine: Send + 'static {
    fn name(&self) -> &'static str;
    fn synthesize_fa(&mut self, text_fa: &str) -> Result<(u32, Vec<f32>), String>;
}

/// In-process offline `Nexora-MT` engine loaded once from a `.nxmt` file.
pub struct RealNexoraMt {
    engine: nexora_mt::NexoraMtEngine,
    max_new_tokens: usize,
    model_size_mb: f64,
    load_time_ms: f64,
}

impl RealNexoraMt {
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

/// Load a WAV file, downmix to mono f32 in `[-1.0, 1.0]`, and anti-aliased resample to 16 kHz.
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

    let mono = resample::downmix_to_mono(&raw, channels);
    Ok(resample::resample_sinc(
        &mono,
        spec.sample_rate,
        TARGET_SAMPLE_RATE,
    ))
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

/// Run the full multi-threaded bounded-FIFO pipeline over 16 kHz mono audio:
/// VAD -> STT -> SentenceSegmenter -> MT -> TTS.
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

    let stt_handle = thread::spawn(move || -> Result<usize, String> {
        let mut segmenter = SentenceSegmenter::new(SegmenterConfig::default());
        let mut emitted_sentences = 0usize;
        let mut next_sent_id = 1u64;
        let mut last_end_ms = 0u64;
        let mut last_vad_ms = 0.0f64;
        let mut last_stt_ms = 0.0f64;

        for seg in seg_rx {
            let t0 = Instant::now();
            let raw_en = stt.transcribe(&seg)?;
            let stt_ms = t0.elapsed().as_secs_f64() * 1000.0;
            let pause_ms = seg.start_ms.saturating_sub(last_end_ms).max(450);
            last_end_ms = seg.end_ms;
            last_vad_ms = seg.vad_latency_ms;
            last_stt_ms = stt_ms;

            for text_en in segmenter.push_text(&raw_en, pause_ms) {
                let id = next_sent_id;
                next_sent_id += 1;
                emitted_sentences += 1;
                stt_tx
                    .send(FinalizedSentence {
                        id,
                        start_ms: seg.start_ms,
                        end_ms: seg.end_ms,
                        text_en,
                        vad_latency_ms: seg.vad_latency_ms,
                        stt_latency_ms: stt_ms,
                    })
                    .map_err(|e| format!("STT->MT channel closed: {e}"))?;
            }
        }
        if let Some(tail) = segmenter.flush() {
            let id = next_sent_id;
            emitted_sentences += 1;
            stt_tx
                .send(FinalizedSentence {
                    id,
                    start_ms: last_end_ms,
                    end_ms: last_end_ms,
                    text_en: tail,
                    vad_latency_ms: last_vad_ms,
                    stt_latency_ms: last_stt_ms,
                })
                .map_err(|e| format!("STT flush send failed: {e}"))?;
        }
        Ok(emitted_sentences)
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
    for (seq, win) in samples_16k.chunks(chunk_size).enumerate() {
        let start_ms = (seq as u64 * chunk_size as u64 * 1000) / TARGET_SAMPLE_RATE as u64;
        let chunk = AudioChunk {
            seq: seq as u64,
            start_ms,
            samples: win.to_vec(),
        };
        if let Some(seg) = vad.push_chunk(&chunk) {
            seg_tx
                .send(seg)
                .map_err(|e| format!("VAD->STT channel closed: {e}"))?;
        }
    }
    if let Some(seg) = vad.flush() {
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

    let sentences_in = stt_handle.join().map_err(|_| "STT thread panicked")??;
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

/// Output row written by MT evaluation runs.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MtEvalRow {
    pub id: u32,
    pub category: String,
    pub en: String,
    pub fa: String,
    pub latency_ms: f64,
    pub engine: String,
}

pub fn load_eval_set(path: &Path) -> Result<Vec<EvalSentence>, String> {
    let file =
        File::open(path).map_err(|e| format!("Failed to open eval set {}: {e}", path.display()))?;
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
    writeln!(
        f,
        "# Phase 2 MT Comparison Report (100-Sentence Eval Set)\n"
    )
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
// Deterministic test/benchmark stubs (used when optional ML models aren't passed)
// ---------------------------------------------------------------------------

pub struct MockSttEngine;

impl SttEngine for MockSttEngine {
    fn name(&self) -> &'static str {
        "mock-stt"
    }

    fn transcribe(&mut self, segment: &SpeechSegment) -> Result<String, String> {
        let dur_ms = segment.end_ms.saturating_sub(segment.start_ms);
        Ok(format!(
            "Stub utterance number {} lasting {} ms.",
            segment.id, dur_ms
        ))
    }
}

pub struct MockMtEngine;

impl MtEngine for MockMtEngine {
    fn name(&self) -> &'static str {
        "mock-mt"
    }

    fn translate_en_to_fa(&mut self, text_en: &str) -> Result<String, String> {
        Ok(format!("[stub fa] {text_en}"))
    }
}

pub struct MockTtsEngine;

impl TtsEngine for MockTtsEngine {
    fn name(&self) -> &'static str {
        "mock-tts"
    }

    fn synthesize_fa(&mut self, text_fa: &str) -> Result<(u32, Vec<f32>), String> {
        let samples = (text_fa.chars().count().max(1) * 441).min(22_050 * 4);
        Ok((22_050, vec![0.0f32; samples]))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vad::{AdaptiveSpectralVad, VadConfig};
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
        for _ in 0..20 {
            audio.extend(std::iter::repeat(0.25f32).take(6_400)); // 400 ms speech
            audio.extend(std::iter::repeat(0.0f32).take(8_000)); // 500 ms silence
        }
        let summary = run_audio_pipeline(
            &audio,
            AdaptiveSpectralVad::new(VadConfig::default()),
            MockSttEngine,
            MockMtEngine,
            SlowTtsStub,
            2,
        )
        .expect("pipeline should succeed");

        assert_eq!(summary.sentences_in, 20);
        assert_eq!(summary.sentences_out, 20);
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
    }

    #[test]
    fn eval_set_has_100_unique_balanced_sentences() {
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("benchmarks")
            .join("en_100_test_set.jsonl");
        let items = load_eval_set(&path).expect("100-sentence eval set must load");
        assert_eq!(items.len(), 100);
        let mut ids = HashSet::new();
        let mut counts: HashMap<String, usize> = HashMap::new();
        for item in &items {
            assert!(ids.insert(item.id));
            *counts.entry(item.category.clone()).or_insert(0) += 1;
        }
        assert_eq!(counts.get("games").copied(), Some(25));
        assert_eq!(counts.get("streams").copied(), Some(25));
        assert_eq!(counts.get("tech").copied(), Some(25));
        assert_eq!(counts.get("slang").copied(), Some(25));
    }
}
