//! Phase 1 Benchmark CLI (`nexora_bench`).
//!
//! Usage:
//!   cargo run -p nexora-pipeline --bin nexora_bench -- --generate-sample-wav sample.wav
//!   cargo run -p nexora-pipeline --bin nexora_bench -- --wav sample.wav
//!   cargo run -p nexora-pipeline --bin nexora_bench -- --eval-set crates/nexora-pipeline/benchmarks/en_100_test_set.jsonl

use nexora_pipeline::{
    compute_stats, load_eval_set, load_wav_16k_mono, run_audio_pipeline, write_sample_wav,
    EnergyVadStub, MockMtEngine, MockSttEngine, MockTtsEngine, MtEngine, DEFAULT_CHANNEL_CAPACITY,
};
use std::env;
use std::path::PathBuf;
use std::process;
use std::time::Instant;

fn print_usage() {
    eprintln!(
        "nexora_bench — Phase 1 offline pipeline benchmark CLI\n\
         \n\
         OPTIONS:\n\
           --wav <path.wav>                  Run WAV through VAD -> STT -> MT -> TTS and print per-stage latency\n\
           --generate-sample-wav <path.wav>  Generate a 16 kHz mono synthetic test WAV (5 utterances)\n\
           --eval-set <path.jsonl>           Benchmark MT stage over the 100-sentence English test set\n\
           --help                            Show this help message"
    );
}

fn print_machine_banner() {
    let cores = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(1);
    println!(
        "=== Test Machine ===\nOS: {} | Arch: {} | Logical CPU cores: {}\n",
        env::consts::OS,
        env::consts::ARCH,
        cores
    );
}

fn run_wav_mode(path: PathBuf) -> Result<(), String> {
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

    let summary = run_audio_pipeline(
        &samples,
        EnergyVadStub::new(0.03, 10),
        MockSttEngine,
        MockMtEngine,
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
        println!("      FA: {} (audio: {} samples)", item.text_fa, item.tts_samples);
    }

    println!("\n=== Summary ===");
    println!(
        "Sentences in: {} | out: {} | dropped: {}",
        summary.sentences_in, summary.sentences_out, summary.dropped_sentences
    );
    println!(
        "VAD           p50={:.2}ms  p95={:.2}ms  max={:.2}ms",
        summary.vad.p50_ms, summary.vad.p95_ms, summary.vad.max_ms
    );
    println!(
        "STT           p50={:.2}ms  p95={:.2}ms  max={:.2}ms",
        summary.stt.p50_ms, summary.stt.p95_ms, summary.stt.max_ms
    );
    println!(
        "MT            p50={:.2}ms  p95={:.2}ms  max={:.2}ms",
        summary.mt.p50_ms, summary.mt.p95_ms, summary.mt.max_ms
    );
    println!(
        "TTS           p50={:.2}ms  p95={:.2}ms  max={:.2}ms",
        summary.tts.p50_ms, summary.tts.p95_ms, summary.tts.max_ms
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

fn run_eval_mode(path: PathBuf) -> Result<(), String> {
    print_machine_banner();
    let items = load_eval_set(&path)?;
    let mut mt = MockMtEngine;
    let mut latencies = Vec::with_capacity(items.len());

    println!(
        "Loaded {} sentences from {} (engine: {})\n",
        items.len(),
        path.display(),
        mt.name()
    );

    for item in &items {
        let t0 = Instant::now();
        let fa = mt.translate_en_to_fa(&item.en)?;
        let ms = t0.elapsed().as_secs_f64() * 1000.0;
        latencies.push(ms);
        if item.id <= 5 {
            println!("[#{:03} | {}] ({:.3} ms)", item.id, item.category, ms);
            println!("  EN: {}", item.en);
            println!("  FA: {}", fa);
        }
    }

    let st = compute_stats(&latencies);
    println!(
        "\n=== Eval Set Latency ({} sentences) ===\np50={:.3}ms | p95={:.3}ms | max={:.3}ms",
        st.count, st.p50_ms, st.p95_ms, st.max_ms
    );
    Ok(())
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.is_empty() || args.iter().any(|a| a == "--help" || a == "-h") {
        print_usage();
        return;
    }

    let res = match args[0].as_str() {
        "--wav" => {
            if args.len() < 2 {
                Err("Missing path after --wav".to_string())
            } else {
                run_wav_mode(PathBuf::from(&args[1]))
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
                run_eval_mode(PathBuf::from(&args[1]))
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
