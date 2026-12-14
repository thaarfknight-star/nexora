//! Phase 1-5 Benchmark CLI (`nexora_bench`).
//!
//! Usage:
//!   --generate-sample-wav <path.wav>
//!   --wav <path.wav> [--nxmt <model.nxmt>] [--whisper-model <ggml.bin>] [--silero-vad <silero_vad.onnx>]
//!   --eval-set <path.jsonl> [--nxmt <model.nxmt>] [--out <results.jsonl>]
//!   --compare <current.jsonl> <teacher.jsonl> <pilot.jsonl> --out <report.md>
//!   --wer-manifest <manifest.jsonl> [--whisper-model <ggml.bin>] [--silero-vad <silero_vad.onnx>]
//!   --soak-30m [--nxmt <model.nxmt>] [--whisper-model <ggml.bin>] [--silero-vad <silero_vad.onnx>]

use nexora_pipeline::shared_pipeline::{PcmSliceSource, SharedPipeline, SharedPipelineConfig};
use nexora_pipeline::subtitles::SubtitleOverlayState;
use nexora_pipeline::tts::{DubbingConfig, DubbingWorker, MockDuckingController, NullAudioSink};
use nexora_pipeline::vad::{AdaptiveSpectralVad, VadConfig};
use nexora_pipeline::wer::{load_wer_manifest, word_error_rate};
use nexora_pipeline::{
    compute_stats, current_process_rss_mb, load_eval_set, load_wav_16k_mono, nexora_mt,
    run_audio_pipeline, write_comparison_markdown, write_sample_wav, AudioChunk, MachineInfo,
    MockMtEngine, MockSttEngine, MockTtsEngine, MtEngine, MtEvalRow, RealNexoraMt, SttEngine,
    VadEngine, DEFAULT_CHANNEL_CAPACITY, TARGET_SAMPLE_RATE,
};
use std::env;
use std::fs::File;
use std::io::Write;
use std::path::PathBuf;
use std::process;
use std::thread;
use std::time::Instant;

fn print_usage() {
    eprintln!(
        "nexora_bench — Offline pipeline benchmark CLI (Phases 1-5)\n\
         \n\
         OPTIONS:\n\
           --wav <path.wav> [--nxmt <model.nxmt>] [--whisper-model <ggml.bin>] [--silero-vad <silero.onnx>]\n\
               Run WAV through VAD -> STT -> Segmenter -> MT -> TTS and print latency\n\
           --generate-sample-wav <path.wav>\n\
               Generate a 16 kHz mono synthetic test WAV (5 utterances)\n\
           --eval-set <path.jsonl> [--nxmt <model.nxmt>] [--out <results.jsonl>]\n\
               Benchmark MT engine over the 100-sentence English test set\n\
           --compare <current.jsonl> <teacher.jsonl> <pilot.jsonl> --out <report.md>\n\
               Generate side-by-side Markdown comparison table\n\
           --wer-manifest <manifest.jsonl> [--whisper-model <ggml.bin>] [--silero-vad <silero.onnx>]\n\
               Measure VAD + STT WER (%) and p50/p95 latency across labeled WAV clips\n\
           --soak-30m [--nxmt <model.nxmt>] [--whisper-model <ggml.bin>] [--silero-vad <silero.onnx>]\n\
               Run a 360-utterance simulated 30-minute soak test through SharedPipeline + Subtitles + DubbingWorker\n\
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

fn build_vad(silero_path: Option<&PathBuf>) -> Result<Box<dyn VadEngine>, String> {
    #[cfg(feature = "vad-silero")]
    if let Some(p) = silero_path {
        let v = nexora_pipeline::vad::silero::SileroVadOnnx::from_file(p, VadConfig::default())?;
        return Ok(Box::new(v));
    }
    #[cfg(not(feature = "vad-silero"))]
    if silero_path.is_some() {
        return Err("Rebuild with `--features vad-silero` to use --silero-vad".to_string());
    }
    Ok(Box::new(AdaptiveSpectralVad::new(VadConfig::default())))
}

fn build_stt(whisper_path: Option<&PathBuf>, threads: usize) -> Result<Box<dyn SttEngine>, String> {
    #[cfg(feature = "stt-whisper")]
    if let Some(p) = whisper_path {
        let s = nexora_pipeline::stt::whisper::WhisperInProcessStt::from_file(p, threads)?;
        return Ok(Box::new(s));
    }
    #[cfg(not(feature = "stt-whisper"))]
    if whisper_path.is_some() {
        let _ = threads;
        return Err("Rebuild with `--features stt-whisper` to use --whisper-model".to_string());
    }
    Ok(Box::new(MockSttEngine))
}

struct BoxedVad(Box<dyn VadEngine>);
impl VadEngine for BoxedVad {
    fn push_chunk(&mut self, chunk: &AudioChunk) -> Option<nexora_pipeline::SpeechSegment> {
        self.0.push_chunk(chunk)
    }
    fn flush(&mut self) -> Option<nexora_pipeline::SpeechSegment> {
        self.0.flush()
    }
}

struct BoxedStt(Box<dyn SttEngine>);
impl SttEngine for BoxedStt {
    fn name(&self) -> &'static str {
        self.0.name()
    }
    fn transcribe(&mut self, segment: &nexora_pipeline::SpeechSegment) -> Result<String, String> {
        self.0.transcribe(segment)
    }
}

struct BoxedMt(Box<dyn MtEngine>);
impl MtEngine for BoxedMt {
    fn name(&self) -> &'static str {
        self.0.name()
    }
    fn translate_en_to_fa(&mut self, en: &str) -> Result<String, String> {
        self.0.translate_en_to_fa(en)
    }
}

fn build_mt(nxmt_path: Option<&PathBuf>) -> Result<Box<dyn MtEngine>, String> {
    if let Some(model_p) = nxmt_path {
        let mt = RealNexoraMt::from_file(model_p, nexora_mt::DEFAULT_MAX_NEW_TOKENS)?;
        Ok(Box::new(mt))
    } else {
        Ok(Box::new(MockMtEngine))
    }
}

fn run_wav_mode(
    path: PathBuf,
    nxmt_path: Option<PathBuf>,
    whisper_path: Option<PathBuf>,
    silero_path: Option<PathBuf>,
) -> Result<(), String> {
    let info = print_machine_banner();
    let t_load = Instant::now();
    let samples = load_wav_16k_mono(&path)?;
    let load_ms = t_load.elapsed().as_secs_f64() * 1000.0;
    println!(
        "Loaded WAV: {} ({:.2} s @ 16 kHz mono, sinc resample: {:.2} ms)\n",
        path.display(),
        samples.len() as f64 / TARGET_SAMPLE_RATE as f64,
        load_ms
    );

    let vad = BoxedVad(build_vad(silero_path.as_ref())?);
    let stt = BoxedStt(build_stt(
        whisper_path.as_ref(),
        info.recommended_ml_threads,
    )?);
    let mt = BoxedMt(build_mt(nxmt_path.as_ref())?);

    let summary = run_audio_pipeline(
        &samples,
        vad,
        stt,
        mt,
        MockTtsEngine,
        DEFAULT_CHANNEL_CAPACITY,
    )?;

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
        println!("      FA: {}", item.text_fa);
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

fn run_soak_30m_mode(
    nxmt_path: Option<PathBuf>,
    whisper_path: Option<PathBuf>,
    silero_path: Option<PathBuf>,
) -> Result<(), String> {
    let info = print_machine_banner();
    let rss_start = current_process_rss_mb();

    // 360 utterances = 1 sentence every 5 seconds over a 30-minute gaming session.
    let utterances = 360usize;
    let mut audio = Vec::with_capacity(utterances * 14_400);
    for _ in 0..utterances {
        audio.extend(std::iter::repeat(0.25f32).take(6_400)); // 400 ms speech
        audio.extend(std::iter::repeat(0.0f32).take(8_000)); // 500 ms silence
    }

    let vad = BoxedVad(build_vad(silero_path.as_ref())?);
    let stt = BoxedStt(build_stt(
        whisper_path.as_ref(),
        info.recommended_ml_threads,
    )?);
    let mt = BoxedMt(build_mt(nxmt_path.as_ref())?);

    let t0 = Instant::now();
    let (pipeline, sub_rx, dub_rx) = SharedPipeline::start(
        PcmSliceSource::new(audio, 512),
        vad,
        stt,
        mt,
        SharedPipelineConfig::default(),
    );
    let dub_rx = dub_rx.expect("dubbing consumer enabled in soak test");

    let sub_thread = thread::spawn(move || {
        let mut overlay = SubtitleOverlayState::default();
        let mut latencies = Vec::with_capacity(utterances);
        let mut max_visible = 0usize;
        for ev in sub_rx {
            latencies.push(ev.total_latency_ms);
            let now_ms = ev.end_ms;
            let visible = overlay.push(ev, now_ms);
            max_visible = max_visible.max(visible.len());
        }
        (latencies, max_visible)
    });

    let dub_worker = DubbingWorker::start(
        dub_rx,
        MockTtsEngine,
        MockDuckingController::default(),
        NullAudioSink::default(),
        DubbingConfig::default(),
    );

    let metrics = pipeline.join()?;
    let (sub_latencies, max_visible) = sub_thread
        .join()
        .map_err(|_| "Subtitle consumer panicked".to_string())?;
    let dub_metrics = dub_worker.join()?;
    let wall_ms = t0.elapsed().as_secs_f64() * 1000.0;
    let rss_end = current_process_rss_mb();
    let st = compute_stats(&sub_latencies);

    println!("=== Phase 4+5 Shared Pipeline 30-Minute Simulated Soak ===");
    println!(
        "Utterances finalized: {} | Subtitles: {} (dropped: {}) | Dubbing: {} (dropped: {})",
        metrics.sentences_finalized,
        metrics.subtitles_delivered,
        metrics.dropped_subtitles,
        dub_metrics.jobs_completed,
        metrics.dropped_dubbing_jobs + dub_metrics.jobs_dropped
    );
    println!(
        "Subtitle End  p50={:.2}ms | p95={:.2}ms | max={:.2}ms (target <= 1500 ms)",
        st.p50_ms, st.p95_ms, st.max_ms
    );
    println!(
        "Dubbing Start p50={:.2}ms | p95={:.2}ms | max={:.2}ms (target <= 2500 ms)",
        dub_metrics.dubbing_start_latency.p50_ms,
        dub_metrics.dubbing_start_latency.p95_ms,
        dub_metrics.dubbing_start_latency.max_ms
    );
    println!(
        "Backlog max queue: {} | max speed applied: {:.2}x (cap <= 1.35x)",
        dub_metrics.max_queue_depth, dub_metrics.max_speed_applied
    );
    println!(
        "Overlay max visible lines: {} | Wall time: {:.1}ms | RSS: {:.1} MB -> {:.1} MB",
        max_visible, wall_ms, rss_start, rss_end
    );
    Ok(())
}

fn run_wer_mode(
    manifest_path: PathBuf,
    whisper_path: Option<PathBuf>,
    silero_path: Option<PathBuf>,
) -> Result<(), String> {
    let info = print_machine_banner();
    let manifest = load_wer_manifest(&manifest_path)?;
    let mut stt = build_stt(whisper_path.as_ref(), info.recommended_ml_threads)?;
    let mut total_edits = 0usize;
    let mut total_words = 0usize;
    let mut latencies = Vec::with_capacity(manifest.len());

    println!(
        "Running WER benchmark on {} clips (STT: {})\n",
        manifest.len(),
        stt.name()
    );

    for item in &manifest {
        let samples = load_wav_16k_mono(&PathBuf::from(&item.wav))?;
        let mut vad = build_vad(silero_path.as_ref())?;
        let mut hyp_parts = Vec::new();
        let t0 = Instant::now();
        for (seq, win) in samples.chunks(512).enumerate() {
            let chunk = AudioChunk {
                seq: seq as u64,
                start_ms: (seq as u64 * 512 * 1000) / TARGET_SAMPLE_RATE as u64,
                samples: win.to_vec(),
            };
            if let Some(seg) = vad.push_chunk(&chunk) {
                hyp_parts.push(stt.transcribe(&seg)?);
            }
        }
        if let Some(seg) = vad.flush() {
            hyp_parts.push(stt.transcribe(&seg)?);
        }
        let ms = t0.elapsed().as_secs_f64() * 1000.0;
        let hyp = hyp_parts.join(" ");
        let (edits, n_words, wer) = word_error_rate(&item.ref_en, &hyp);
        total_edits += edits;
        total_words += n_words;
        latencies.push(ms);
        println!(
            "[{}] WER={:.1}% ({}/{}) | {:.1}ms\n  REF: {}\n  HYP: {}",
            item.wav,
            wer * 100.0,
            edits,
            n_words,
            ms,
            item.ref_en,
            hyp
        );
    }

    let overall_wer = if total_words == 0 {
        0.0
    } else {
        (total_edits as f64 / total_words as f64) * 100.0
    };
    let st = compute_stats(&latencies);
    println!("\n=== Phase 3 WER & Latency Summary ===");
    println!(
        "Overall WER: {:.2}% ({} edits / {} ref words)",
        overall_wer, total_edits, total_words
    );
    println!(
        "VAD+STT Latency: p50={:.1}ms | p95={:.1}ms | max={:.1}ms",
        st.p50_ms, st.p95_ms, st.max_ms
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
        "Process RSS: before={:.1} MB | after_load={:.1} MB | after_eval={:.1} MB",
        rss_before_mb, rss_after_load_mb, rss_peak_mb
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
        run_eval_with_engine(mt, &items, out_path, rss_before, rss_after)
    } else {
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
    let whisper_path = find_flag(&args, "--whisper-model");
    let silero_path = find_flag(&args, "--silero-vad");
    let out_path = find_flag(&args, "--out");

    let res = match args[0].as_str() {
        "--wav" => {
            if args.len() < 2 {
                Err("Missing path after --wav".to_string())
            } else {
                run_wav_mode(
                    PathBuf::from(&args[1]),
                    nxmt_path,
                    whisper_path,
                    silero_path,
                )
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
                .map(|_| println!("Wrote MT comparison report to: {}", target.display()))
            }
        }
        "--wer-manifest" => {
            if args.len() < 2 {
                Err("Missing path after --wer-manifest".to_string())
            } else {
                run_wer_mode(PathBuf::from(&args[1]), whisper_path, silero_path)
            }
        }
        "--soak-30m" => run_soak_30m_mode(nxmt_path, whisper_path, silero_path),
        other => Err(format!("Unknown argument: {other}")),
    };

    if let Err(err) = res {
        eprintln!("Error: {err}");
        print_usage();
        process::exit(1);
    }
}
