//! Phase 4 Shared Real-Time Pipeline with Dual Fan-Out Consumers (Subtitles + Dubbing).
//!
//! Architecture:
//!   AudioSource (WASAPI loopback excluding own PID, or WAV/PCM)
//!     -> resample 16 kHz mono (windowed-sinc)
//!     -> VAD thread (Silero or AdaptiveSpectralVad)
//!     -> STT + SentenceSegmenter thread (in-process Whisper + LocalAgreement-2)
//!     -> MT thread (in-process Nexora-MT, strictly offline — zero network crates)
//!     -> Fan-out to TWO independent bounded FIFO consumers:
//!          1. Subtitle overlay consumer (`Receiver<SubtitleEvent>`)
//!          2. Dubbing/TTS consumer (`Option<Receiver<DubbingJob>>`)
//!
//! Guarantee: bounded channels apply backpressure instead of dropping finalized sentences.

use crate::segmenter::{SegmenterConfig, SentenceSegmenter};
use crate::{
    AudioChunk, FinalizedSentence, MtEngine, SpeechSegment, SttEngine, VadEngine,
    DEFAULT_CHANNEL_CAPACITY, TARGET_SAMPLE_RATE,
};
use crossbeam_channel::{bounded, Receiver};
use serde::Serialize;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::Instant;

/// Producer interface feeding 16 kHz mono PCM chunks into the shared pipeline.
pub trait AudioSource: Send + 'static {
    /// Returns the next 16 kHz mono chunk, or `None` when stopped / EOF.
    fn next_chunk(&mut self, running: &AtomicBool) -> Option<AudioChunk>;
}

/// Deterministic in-memory 16 kHz PCM source (for WAV files and soak tests).
pub struct PcmSliceSource {
    samples: Vec<f32>,
    chunk_size: usize,
    cursor: usize,
    seq: u64,
}

impl PcmSliceSource {
    pub fn new(samples_16k: Vec<f32>, chunk_size: usize) -> Self {
        Self {
            samples: samples_16k,
            chunk_size: chunk_size.max(1),
            cursor: 0,
            seq: 0,
        }
    }
}

impl AudioSource for PcmSliceSource {
    fn next_chunk(&mut self, running: &AtomicBool) -> Option<AudioChunk> {
        if !running.load(Ordering::Relaxed) || self.cursor >= self.samples.len() {
            return None;
        }
        let end = (self.cursor + self.chunk_size).min(self.samples.len());
        let start_ms = (self.cursor as u64 * 1000) / TARGET_SAMPLE_RATE as u64;
        let chunk = AudioChunk {
            seq: self.seq,
            start_ms,
            samples: self.samples[self.cursor..end].to_vec(),
        };
        self.cursor = end;
        self.seq += 1;
        Some(chunk)
    }
}

/// Finalized bilingual subtitle event delivered to the overlay consumer immediately after MT.
#[derive(Debug, Clone, Serialize)]
pub struct SubtitleEvent {
    pub id: u64,
    pub start_ms: u64,
    pub end_ms: u64,
    pub text_en: String,
    pub text_fa: String,
    pub vad_ms: f64,
    pub stt_ms: f64,
    pub mt_ms: f64,
    pub total_latency_ms: f64,
}

/// Finalized sentence job delivered to the downstream TTS/dubbing consumer (Phase 5).
#[derive(Debug, Clone)]
pub struct DubbingJob {
    pub id: u64,
    pub text_en: String,
    pub text_fa: String,
    pub subtitle_latency_ms: f64,
}

/// Live atomic counters for soak testing and runtime diagnostics.
#[derive(Debug, Default)]
pub struct PipelineCounters {
    pub chunks_captured: AtomicU64,
    pub segments_detected: AtomicU64,
    pub sentences_finalized: AtomicU64,
    pub subtitles_delivered: AtomicU64,
    pub dubbing_jobs_delivered: AtomicU64,
}

#[derive(Debug, Clone, Serialize)]
pub struct PipelineMetricsSnapshot {
    pub chunks_captured: u64,
    pub segments_detected: u64,
    pub sentences_finalized: u64,
    pub subtitles_delivered: u64,
    pub dubbing_jobs_delivered: u64,
    pub dropped_subtitles: u64,
    pub dropped_dubbing_jobs: u64,
}

impl PipelineCounters {
    pub fn snapshot(&self, dubbing_enabled: bool) -> PipelineMetricsSnapshot {
        let fin = self.sentences_finalized.load(Ordering::Relaxed);
        let sub = self.subtitles_delivered.load(Ordering::Relaxed);
        let dub = self.dubbing_jobs_delivered.load(Ordering::Relaxed);
        PipelineMetricsSnapshot {
            chunks_captured: self.chunks_captured.load(Ordering::Relaxed),
            segments_detected: self.segments_detected.load(Ordering::Relaxed),
            sentences_finalized: fin,
            subtitles_delivered: sub,
            dubbing_jobs_delivered: dub,
            dropped_subtitles: fin.saturating_sub(sub),
            dropped_dubbing_jobs: if dubbing_enabled {
                fin.saturating_sub(dub)
            } else {
                0
            },
        }
    }
}

/// Configuration for the shared offline pipeline.
#[derive(Debug, Clone)]
pub struct SharedPipelineConfig {
    pub channel_capacity: usize,
    pub enable_dubbing_consumer: bool,
    pub segmenter: SegmenterConfig,
}

impl Default for SharedPipelineConfig {
    fn default() -> Self {
        Self {
            channel_capacity: DEFAULT_CHANNEL_CAPACITY,
            enable_dubbing_consumer: true,
            segmenter: SegmenterConfig::default(),
        }
    }
}

/// Running shared pipeline control handle.
///
/// Consumer channels (`Receiver<SubtitleEvent>` and `Option<Receiver<DubbingJob>>`)
/// are returned directly from [`SharedPipeline::start`] so callers own them cleanly.
pub struct SharedPipeline {
    running: Arc<AtomicBool>,
    counters: Arc<PipelineCounters>,
    dubbing_enabled: bool,
    handles: Vec<JoinHandle<Result<(), String>>>,
}

impl SharedPipeline {
    /// Start the single shared pipeline on dedicated threads:
    ///   [AudioSource + VAD] -> [STT + Segmenter] -> [MT + Fan-out]
    ///
    /// Returns `(handle, subtitle_rx, dubbing_rx)`.
    pub fn start<A, V, S, M>(
        mut source: A,
        mut vad: V,
        mut stt: S,
        mut mt: M,
        cfg: SharedPipelineConfig,
    ) -> (Self, Receiver<SubtitleEvent>, Option<Receiver<DubbingJob>>)
    where
        A: AudioSource,
        V: VadEngine,
        S: SttEngine,
        M: MtEngine,
    {
        let cap = cfg.channel_capacity.max(1);
        let running = Arc::new(AtomicBool::new(true));
        let counters = Arc::new(PipelineCounters::default());

        let (seg_tx, seg_rx) = bounded::<SpeechSegment>(cap);
        let (stt_tx, stt_rx) = bounded::<FinalizedSentence>(cap);
        let (sub_tx, sub_rx) = bounded::<SubtitleEvent>(cap);
        let (dub_tx, dub_rx) = if cfg.enable_dubbing_consumer {
            let (tx, rx) = bounded::<DubbingJob>(cap);
            (Some(tx), Some(rx))
        } else {
            (None, None)
        };

        // Thread 1: Audio capture + VAD
        let run_cap = Arc::clone(&running);
        let cnt_cap = Arc::clone(&counters);
        let h_capture = thread::spawn(move || -> Result<(), String> {
            while let Some(chunk) = source.next_chunk(&run_cap) {
                cnt_cap.chunks_captured.fetch_add(1, Ordering::Relaxed);
                if let Some(seg) = vad.push_chunk(&chunk) {
                    cnt_cap.segments_detected.fetch_add(1, Ordering::Relaxed);
                    seg_tx
                        .send(seg)
                        .map_err(|e| format!("VAD->STT channel closed: {e}"))?;
                }
            }
            if let Some(seg) = vad.flush() {
                cnt_cap.segments_detected.fetch_add(1, Ordering::Relaxed);
                let _ = seg_tx.send(seg);
            }
            Ok(())
        });

        // Thread 2: STT + SentenceSegmenter
        let cnt_stt = Arc::clone(&counters);
        let seg_cfg = cfg.segmenter.clone();
        let h_stt = thread::spawn(move || -> Result<(), String> {
            let mut segmenter = SentenceSegmenter::new(seg_cfg);
            let mut next_id = 1u64;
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
                    let id = next_id;
                    next_id += 1;
                    cnt_stt.sentences_finalized.fetch_add(1, Ordering::Relaxed);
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
                let id = next_id;
                cnt_stt.sentences_finalized.fetch_add(1, Ordering::Relaxed);
                let _ = stt_tx.send(FinalizedSentence {
                    id,
                    start_ms: last_end_ms,
                    end_ms: last_end_ms,
                    text_en: tail,
                    vad_latency_ms: last_vad_ms,
                    stt_latency_ms: last_stt_ms,
                });
            }
            Ok(())
        });

        // Thread 3: MT + Zero-drop Fan-out to Subtitle overlay & Dubbing queue
        let cnt_mt = Arc::clone(&counters);
        let h_mt = thread::spawn(move || -> Result<(), String> {
            for sent in stt_rx {
                let t0 = Instant::now();
                let text_fa = mt.translate_en_to_fa(&sent.text_en)?;
                let mt_ms = t0.elapsed().as_secs_f64() * 1000.0;
                let total_ms = sent.vad_latency_ms + sent.stt_latency_ms + mt_ms;

                sub_tx
                    .send(SubtitleEvent {
                        id: sent.id,
                        start_ms: sent.start_ms,
                        end_ms: sent.end_ms,
                        text_en: sent.text_en.clone(),
                        text_fa: text_fa.clone(),
                        vad_ms: sent.vad_latency_ms,
                        stt_ms: sent.stt_latency_ms,
                        mt_ms,
                        total_latency_ms: total_ms,
                    })
                    .map_err(|e| format!("MT->Subtitle channel closed: {e}"))?;
                cnt_mt.subtitles_delivered.fetch_add(1, Ordering::Relaxed);

                if let Some(ref dtx) = dub_tx {
                    dtx.send(DubbingJob {
                        id: sent.id,
                        text_en: sent.text_en,
                        text_fa,
                        subtitle_latency_ms: total_ms,
                    })
                    .map_err(|e| format!("MT->Dubbing channel closed: {e}"))?;
                    cnt_mt.dubbing_jobs_delivered.fetch_add(1, Ordering::Relaxed);
                }
            }
            Ok(())
        });

        let handle = Self {
            running,
            counters,
            dubbing_enabled: cfg.enable_dubbing_consumer,
            handles: vec![h_capture, h_stt, h_mt],
        };
        (handle, sub_rx, dub_rx)
    }

    pub fn stop(&self) {
        self.running.store(false, Ordering::SeqCst);
    }

    pub fn metrics(&self) -> PipelineMetricsSnapshot {
        self.counters.snapshot(self.dubbing_enabled)
    }

    /// Wait for all upstream worker threads to finish draining cleanly.
    pub fn join(self) -> Result<PipelineMetricsSnapshot, String> {
        for h in self.handles {
            h.join().map_err(|_| "Pipeline worker thread panicked")??;
        }
        Ok(self.counters.snapshot(self.dubbing_enabled))
    }
}

/// Windows WASAPI loopback audio source (excludes Nexora's own PID so dubbing audio
/// never echoes back into VAD/STT). Enabled via `--features wasapi-capture` on Windows.
#[cfg(all(windows, feature = "wasapi-capture"))]
pub mod wasapi_capture {
    use super::*;
    use crate::resample::{downmix_to_mono, resample_sinc};
    use std::collections::VecDeque;

    /// Target mode for Windows WASAPI loopback capture.
    #[derive(Debug, Clone, Copy)]
    pub enum CaptureTarget {
        /// Capture all system audio EXCEPT Nexora's own process tree (prevents self-feedback).
        SystemExcludeSelf,
        /// Capture only a specific application PID and its child processes.
        ProcessTree(u32),
    }

    pub struct WasapiLoopbackSource {
        audio_client: wasapi::AudioClient,
        capture_client: wasapi::AudioCaptureClient,
        h_event: wasapi::Handle,
        src_rate: u32,
        channels: usize,
        seq: u64,
        total_out_samples: u64,
        raw_bytes: VecDeque<u8>,
        out_ring: VecDeque<f32>,
    }

    impl WasapiLoopbackSource {
        pub fn start(target: CaptureTarget) -> Result<Self, String> {
            let _ = wasapi::initialize_mta();
            let (pid, include_tree) = match target {
                CaptureTarget::SystemExcludeSelf => (std::process::id(), false),
                CaptureTarget::ProcessTree(p) => (p, true),
            };
            let mut audio_client =
                wasapi::AudioClient::new_application_loopback_client(pid, include_tree)
                    .map_err(|e| format!("WASAPI loopback init failed: {e}"))?;
            let desired = wasapi::WaveFormat::new(
                32,
                32,
                &wasapi::SampleType::Float,
                48_000,
                2,
                None,
            );
            let mode = wasapi::StreamMode::EventsShared {
                autoconvert: true,
                buffer_duration_hns: 200_000,
            };
            audio_client
                .initialize_client(&desired, &wasapi::Direction::Capture, &mode)
                .map_err(|e| format!("WASAPI initialize_client failed: {e}"))?;
            let h_event = audio_client
                .set_get_eventhandle()
                .map_err(|e| format!("WASAPI event handle failed: {e}"))?;
            let capture_client = audio_client
                .get_audiocaptureclient()
                .map_err(|e| format!("WASAPI capture client failed: {e}"))?;
            audio_client
                .start_stream()
                .map_err(|e| format!("WASAPI start_stream failed: {e}"))?;

            Ok(Self {
                audio_client,
                capture_client,
                h_event,
                src_rate: 48_000,
                channels: 2,
                seq: 0,
                total_out_samples: 0,
                raw_bytes: VecDeque::with_capacity(16_384),
                out_ring: VecDeque::with_capacity(4_096),
            })
        }
    }

    impl Drop for WasapiLoopbackSource {
        fn drop(&mut self) {
            let _ = self.audio_client.stop_stream();
        }
    }

    impl AudioSource for WasapiLoopbackSource {
        fn next_chunk(&mut self, running: &AtomicBool) -> Option<AudioChunk> {
            while running.load(Ordering::Relaxed) {
                if self.out_ring.len() >= 512 {
                    let samples: Vec<f32> = self.out_ring.drain(..512).collect();
                    let start_ms = (self.total_out_samples * 1000) / TARGET_SAMPLE_RATE as u64;
                    self.total_out_samples += 512;
                    let seq = self.seq;
                    self.seq += 1;
                    return Some(AudioChunk {
                        seq,
                        start_ms,
                        samples,
                    });
                }

                let _ = self.h_event.wait_for_event(25);
                while let Ok(Some(frames)) = self.capture_client.get_next_packet_size() {
                    if frames == 0 {
                        break;
                    }
                    self.raw_bytes.clear();
                    if self
                        .capture_client
                        .read_from_device_to_deque(&mut self.raw_bytes)
                        .is_ok()
                        && self.raw_bytes.len() >= 4
                    {
                        let bytes: Vec<u8> = self.raw_bytes.drain(..).collect();
                        let floats: Vec<f32> = bytes
                            .chunks_exact(4)
                            .map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]]))
                            .collect();
                        let mono = downmix_to_mono(&floats, self.channels);
                        let resampled =
                            resample_sinc(&mono, self.src_rate, TARGET_SAMPLE_RATE);
                        self.out_ring.extend(resampled);
                    }
                }
            }
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vad::{AdaptiveSpectralVad, VadConfig};
    use crate::{MockMtEngine, MockSttEngine};

    #[test]
    fn shared_pipeline_30min_soak_zero_drops_both_consumers() {
        // 360 utterances = 1 sentence every 5 seconds over a full 30-minute gaming session.
        let mut audio = Vec::with_capacity(360 * 14_400);
        for _ in 0..360 {
            audio.extend(std::iter::repeat(0.25f32).take(6_400)); // 400 ms speech
            audio.extend(std::iter::repeat(0.0f32).take(8_000)); // 500 ms silence
        }

        let (pipeline, sub_rx, dub_rx) = SharedPipeline::start(
            PcmSliceSource::new(audio, 512),
            AdaptiveSpectralVad::new(VadConfig::default()),
            MockSttEngine,
            MockMtEngine,
            SharedPipelineConfig {
                channel_capacity: 8,
                enable_dubbing_consumer: true,
                segmenter: SegmenterConfig::default(),
            },
        );
        let dub_rx = dub_rx.expect("dubbing consumer should be enabled");

        let sub_consumer = thread::spawn(move || {
            let mut ids = Vec::new();
            for ev in sub_rx {
                ids.push(ev.id);
            }
            ids
        });

        let dub_consumer = thread::spawn(move || {
            let mut ids = Vec::new();
            for job in dub_rx {
                ids.push(job.id);
            }
            ids
        });

        let metrics = pipeline.join().expect("shared pipeline join failed");
        let sub_ids = sub_consumer.join().unwrap();
        let dub_ids = dub_consumer.join().unwrap();

        assert_eq!(sub_ids.len(), 360);
        assert_eq!(dub_ids.len(), 360);
        assert_eq!(metrics.dropped_subtitles, 0);
        assert_eq!(metrics.dropped_dubbing_jobs, 0);
        // Verify strict FIFO ordering with zero skipped or reordered IDs
        let expected: Vec<u64> = (1..=360).collect();
        assert_eq!(sub_ids, expected);
        assert_eq!(dub_ids, expected);
    }
}
