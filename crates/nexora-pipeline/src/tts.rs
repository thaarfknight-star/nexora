//! Phase 5 In-Process Persian TTS, Smooth Backlog Control (<= 1.35x), Ducking & Playback.
//!
//! Eliminates:
//! - Spawning `piper.exe` per sentence (model now loads ONCE in-process via `sherpa-rs`).
//! - Dropping dubbed sentences when TTS queue > 2 (replaced with smooth speedup up to 1.35x).
//!
//! Architecture:
//!   `Receiver<DubbingJob>` -> `BacklogController` (1.0x..=1.35x)
//!     -> `persian_g2p::enhance_persian_for_tts`
//!     -> `TtsEngine` (loaded once in memory)
//!     -> `ola_time_stretch` (if engine didn't natively apply speed)
//!     -> `DuckingController` (smoothly attenuate other apps while speaking)
//!     -> `AudioSink` (WASAPI render or null sink for benchmarks)

use crate::persian_g2p::enhance_persian_for_tts;
use crate::shared_pipeline::DubbingJob;
use crate::{compute_stats, LatencyStats, TtsEngine};

/// Synthesized mono PCM audio buffer ready for playback.
#[derive(Debug, Clone)]
pub struct TtsAudio {
    pub sample_rate: u32,
    pub samples: Vec<f32>,
}
use crossbeam_channel::Receiver;
use serde::Serialize;
use std::f32::consts::PI;
use std::thread::{self, JoinHandle};
use std::time::Instant;

/// Hard ceiling for dubbing catch-up speed so Persian speech stays natural and intelligible.
pub const MAX_DUBBING_SPEED: f32 = 1.35;
pub const MIN_DUBBING_SPEED: f32 = 1.00;

/// Smoothly computes speech playback speed (`1.00x ..= 1.35x`) from pending queue depth.
/// Never drops sentences.
#[derive(Debug, Clone)]
pub struct BacklogController {
    current_speed: f32,
    smoothing_alpha: f32,
    max_speed: f32,
}

impl Default for BacklogController {
    fn default() -> Self {
        Self {
            current_speed: MIN_DUBBING_SPEED,
            smoothing_alpha: 0.35,
            max_speed: MAX_DUBBING_SPEED,
        }
    }
}

impl BacklogController {
    pub fn new(max_speed: f32, smoothing_alpha: f32) -> Self {
        Self {
            current_speed: MIN_DUBBING_SPEED,
            smoothing_alpha: smoothing_alpha.clamp(0.05, 1.0),
            max_speed: max_speed.clamp(MIN_DUBBING_SPEED, MAX_DUBBING_SPEED),
        }
    }

    /// Update and return the smoothed speech rate for the given pending queue depth.
    pub fn next_speed(&mut self, pending_jobs: usize) -> f32 {
        let target = match pending_jobs {
            0..=1 => 1.00,
            2 => 1.10,
            3 => 1.20,
            4 => 1.28,
            _ => self.max_speed,
        }
        .min(self.max_speed);

        self.current_speed += self.smoothing_alpha * (target - self.current_speed);
        self.current_speed = self.current_speed.clamp(MIN_DUBBING_SPEED, self.max_speed);
        self.current_speed
    }

    pub fn current_speed(&self) -> f32 {
        self.current_speed
    }
}

/// Pure-Rust Hann-windowed overlap-add (OLA) time-scale speedup (`1.0x ..= 1.35x`).
/// Keeps sample rate constant while smoothly shortening playback duration without clicks.
pub fn ola_time_stretch(samples: &[f32], speed: f32) -> Vec<f32> {
    let speed = speed.clamp(MIN_DUBBING_SPEED, MAX_DUBBING_SPEED);
    if samples.is_empty() || (speed - 1.0).abs() < 0.01 {
        return samples.to_vec();
    }

    let frame_len = 512usize;
    if samples.len() <= frame_len {
        let out_len = ((samples.len() as f32) / speed).max(1.0) as usize;
        return (0..out_len)
            .map(|i| {
                let src = (i as f32 * speed) as usize;
                samples[src.min(samples.len() - 1)]
            })
            .collect();
    }

    let synth_hop = frame_len / 2; // 50% overlap -> unity Hann window sum
    let analysis_hop = ((synth_hop as f32) * speed).round().max(1.0) as usize;
    let window: Vec<f32> = (0..frame_len)
        .map(|i| 0.5 * (1.0 - (2.0 * PI * i as f32 / frame_len as f32).cos()))
        .collect();

    let out_len = ((samples.len() as f32) / speed).ceil() as usize + frame_len;
    let mut out = vec![0.0f32; out_len];
    let mut norm = vec![0.0f32; out_len];

    let mut in_pos = 0usize;
    let mut out_pos = 0usize;
    while in_pos + frame_len <= samples.len() && out_pos + frame_len <= out_len {
        for i in 0..frame_len {
            let w = window[i];
            out[out_pos + i] += samples[in_pos + i] * w;
            norm[out_pos + i] += w;
        }
        in_pos += analysis_hop;
        out_pos += synth_hop;
    }

    let final_len = out_pos.min(out.len());
    let mut result = Vec::with_capacity(final_len);
    for i in 0..final_len {
        let s = if norm[i] > 1e-4 {
            out[i] / norm[i]
        } else {
            out[i]
        };
        result.push(s.clamp(-1.0, 1.0));
    }
    result
}

/// System/game audio ducking controller (attenuates other audio sessions while dubbing speaks).
pub trait DuckingController: Send + 'static {
    /// Attenuate non-Nexora audio sessions to `target_level` (`0.05..=1.0`).
    fn duck(&mut self, target_level: f32);
    /// Restore original session volumes once dubbing queue drains.
    fn restore(&mut self);
}

/// Deterministic no-op ducker that records duck/restore call counts (for tests & CLI benchmarks).
#[derive(Debug, Default, Clone)]
pub struct MockDuckingController {
    pub duck_calls: usize,
    pub restore_calls: usize,
    pub is_ducked: bool,
}

impl DuckingController for MockDuckingController {
    fn duck(&mut self, _target_level: f32) {
        if !self.is_ducked {
            self.is_ducked = true;
            self.duck_calls += 1;
        }
    }

    fn restore(&mut self) {
        if self.is_ducked {
            self.is_ducked = false;
            self.restore_calls += 1;
        }
    }
}

/// Playback sink for synthesized dubbing PCM audio.
pub trait AudioSink: Send + 'static {
    fn play(&mut self, audio: &TtsAudio) -> Result<(), String>;
}

/// Non-blocking null sink for deterministic CI and soak tests.
#[derive(Debug, Default)]
pub struct NullAudioSink {
    pub clips_played: u64,
    pub total_samples_played: u64,
}

impl AudioSink for NullAudioSink {
    fn play(&mut self, audio: &TtsAudio) -> Result<(), String> {
        self.clips_played += 1;
        self.total_samples_played += audio.samples.len() as u64;
        Ok(())
    }
}

/// Configuration for the Phase 5 dubbing worker thread.
#[derive(Debug, Clone)]
pub struct DubbingConfig {
    /// Target background volume multiplier while dubbed voice is speaking (e.g. `0.25` = 25%).
    pub duck_level: f32,
    /// Hard maximum catch-up speed (clamped to `<= 1.35`).
    pub max_speed: f32,
    /// Whether to apply `persian_g2p::enhance_persian_for_tts` before TTS synthesis.
    pub enable_g2p: bool,
}

impl Default for DubbingConfig {
    fn default() -> Self {
        Self {
            duck_level: 0.25,
            max_speed: MAX_DUBBING_SPEED,
            enable_g2p: true,
        }
    }
}

/// Summary metrics collected by [`DubbingWorker`] across a session.
#[derive(Debug, Clone, Serialize)]
pub struct DubbingMetrics {
    pub jobs_completed: u64,
    pub jobs_dropped: u64,
    pub max_queue_depth: usize,
    pub max_speed_applied: f32,
    pub tts_latency: LatencyStats,
    pub dubbing_start_latency: LatencyStats,
}

/// Dedicated TTS + ducking + playback worker consuming `Receiver<DubbingJob>`.
pub struct DubbingWorker {
    handle: JoinHandle<Result<DubbingMetrics, String>>,
}

impl DubbingWorker {
    pub fn start<T, D, P>(
        dub_rx: Receiver<DubbingJob>,
        mut tts: T,
        mut ducker: D,
        mut sink: P,
        cfg: DubbingConfig,
    ) -> Self
    where
        T: TtsEngine,
        D: DuckingController,
        P: AudioSink,
    {
        let handle = thread::spawn(move || -> Result<DubbingMetrics, String> {
            let mut backlog = BacklogController::new(cfg.max_speed, 0.35);
            let mut tts_latencies = Vec::new();
            let mut dub_start_latencies = Vec::new();
            let mut jobs_completed = 0u64;
            let mut max_queue_depth = 0usize;
            let mut max_speed_applied = MIN_DUBBING_SPEED;

            for job in dub_rx.iter() {
                let pending = dub_rx.len() + 1;
                max_queue_depth = max_queue_depth.max(pending);
                let speed = backlog.next_speed(pending);
                max_speed_applied = max_speed_applied.max(speed);

                let text_for_tts = if cfg.enable_g2p {
                    enhance_persian_for_tts(&job.text_fa)
                } else {
                    job.text_fa.clone()
                };

                let t0 = Instant::now();
                let (sample_rate, mut samples) = tts.synthesize_fa(&text_for_tts)?;
                if speed > 1.01 {
                    samples = ola_time_stretch(&samples, speed);
                }
                let audio = TtsAudio {
                    sample_rate,
                    samples,
                };
                let tts_ms = t0.elapsed().as_secs_f64() * 1000.0;
                tts_latencies.push(tts_ms);
                dub_start_latencies.push(job.subtitle_latency_ms + tts_ms);

                ducker.duck(cfg.duck_level);
                sink.play(&audio)?;
                if dub_rx.is_empty() {
                    ducker.restore();
                }

                jobs_completed += 1;
            }
            ducker.restore();

            Ok(DubbingMetrics {
                jobs_completed,
                jobs_dropped: 0,
                max_queue_depth,
                max_speed_applied,
                tts_latency: compute_stats(&tts_latencies),
                dubbing_start_latency: compute_stats(&dub_start_latencies),
            })
        });

        Self { handle }
    }

    pub fn join(self) -> Result<DubbingMetrics, String> {
        self.handle
            .join()
            .map_err(|_| "Dubbing worker thread panicked".to_string())?
    }
}

/// In-process Persian Piper VITS TTS via `sherpa-rs` (`0.6.8`, MIT) wrapping `sherpa-onnx` (`Apache-2.0`).
/// Loads the `.onnx` voice model ONCE in memory — zero per-sentence child process spawns.
#[cfg(feature = "tts-sherpa")]
pub mod piper_in_process {
    use super::*;
    use std::path::Path;

    pub struct PiperInProcessTts {
        tts: sherpa_rs::tts::VitsTts,
        speaker_id: i32,
        speed: f32,
    }

    impl PiperInProcessTts {
        pub fn from_files(
            model_onnx: &Path,
            tokens_txt: &Path,
            espeak_data_dir: &Path,
            threads: i32,
        ) -> Result<Self, String> {
            let cfg = sherpa_rs::tts::VitsTtsConfig {
                model: model_onnx.to_string_lossy().into_owned(),
                tokens: tokens_txt.to_string_lossy().into_owned(),
                data_dir: espeak_data_dir.to_string_lossy().into_owned(),
                onnx_config: sherpa_rs::OnnxConfig {
                    num_threads: threads.max(1),
                    ..Default::default()
                },
                ..Default::default()
            };
            let tts = sherpa_rs::tts::VitsTts::new(cfg);
            Ok(Self {
                tts,
                speaker_id: 0,
                speed: 1.0,
            })
        }

        pub fn set_speed(&mut self, speed: f32) {
            self.speed = speed.clamp(MIN_DUBBING_SPEED, MAX_DUBBING_SPEED);
        }
    }

    impl TtsEngine for PiperInProcessTts {
        fn name(&self) -> &'static str {
            "piper-in-process (sherpa-rs)"
        }

        fn synthesize_fa(&mut self, text_fa: &str) -> Result<(u32, Vec<f32>), String> {
            let audio = self
                .tts
                .create(text_fa, self.speaker_id, self.speed)
                .map_err(|e| format!("Piper in-process TTS failed: {e}"))?;
            Ok((audio.sample_rate, audio.samples))
        }
    }
}

/// Windows native WASAPI render playback sink (`wasapi 0.27`, MIT).
#[cfg(all(windows, feature = "wasapi-playback"))]
pub mod wasapi_playback {
    use super::*;
    use crate::resample::resample_sinc;

    pub struct WasapiRenderSink {
        audio_client: wasapi::AudioClient,
        render_client: wasapi::AudioRenderClient,
        h_event: wasapi::Handle,
        out_rate: u32,
        channels: usize,
        buffer_frames: usize,
    }

    impl WasapiRenderSink {
        pub fn open_default() -> Result<Self, String> {
            let _ = wasapi::initialize_mta();
            let device = wasapi::get_default_device(&wasapi::Direction::Render)
                .map_err(|e| format!("WASAPI default render device failed: {e}"))?;
            let mut audio_client = device
                .get_iaudioclient()
                .map_err(|e| format!("WASAPI get_iaudioclient failed: {e}"))?;
            let out_rate = 48_000u32;
            let channels = 2usize;
            let desired = wasapi::WaveFormat::new(
                32,
                32,
                &wasapi::SampleType::Float,
                out_rate,
                channels,
                None,
            );
            let mode = wasapi::StreamMode::EventsShared {
                autoconvert: true,
                buffer_duration_hns: 400_000,
            };
            audio_client
                .initialize_client(&desired, &wasapi::Direction::Render, &mode)
                .map_err(|e| format!("WASAPI render initialize_client failed: {e}"))?;
            let h_event = audio_client
                .set_get_eventhandle()
                .map_err(|e| format!("WASAPI render event handle failed: {e}"))?;
            let render_client = audio_client
                .get_audiorenderclient()
                .map_err(|e| format!("WASAPI get_audiorenderclient failed: {e}"))?;
            let buffer_frames = audio_client
                .get_bufferframecount()
                .map_err(|e| format!("WASAPI buffer frame count failed: {e}"))?
                as usize;
            audio_client
                .start_stream()
                .map_err(|e| format!("WASAPI render start_stream failed: {e}"))?;

            Ok(Self {
                audio_client,
                render_client,
                h_event,
                out_rate,
                channels,
                buffer_frames,
            })
        }
    }

    impl Drop for WasapiRenderSink {
        fn drop(&mut self) {
            let _ = self.audio_client.stop_stream();
        }
    }

    impl AudioSink for WasapiRenderSink {
        fn play(&mut self, audio: &TtsAudio) -> Result<(), String> {
            if audio.samples.is_empty() {
                return Ok(());
            }
            let mono_48k = resample_sinc(&audio.samples, audio.sample_rate, self.out_rate);
            let mut cursor = 0usize;
            while cursor < mono_48k.len() {
                let _ = self.h_event.wait_for_event(25);
                let padding = self
                    .audio_client
                    .get_current_padding()
                    .map_err(|e| format!("WASAPI padding failed: {e}"))?
                    as usize;
                let avail = self.buffer_frames.saturating_sub(padding);
                if avail == 0 {
                    continue;
                }
                let take = avail.min(mono_48k.len() - cursor);
                let mut bytes = Vec::with_capacity(take * self.channels * 4);
                for &s in &mono_48k[cursor..cursor + take] {
                    let b = s.clamp(-1.0, 1.0).to_le_bytes();
                    for _ in 0..self.channels {
                        bytes.extend_from_slice(&b);
                    }
                }
                self.render_client
                    .write_to_device(take, &bytes, None)
                    .map_err(|e| format!("WASAPI write_to_device failed: {e}"))?;
                cursor += take;
            }
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shared_pipeline::{PcmSliceSource, SharedPipeline, SharedPipelineConfig};
    use crate::vad::{AdaptiveSpectralVad, VadConfig};
    use crate::{MockMtEngine, MockSttEngine, MockTtsEngine};
    use std::sync::{Arc, Mutex};

    #[test]
    fn backlog_controller_ramps_smoothly_and_caps_at_1_35x() {
        let mut ctrl = BacklogController::default();
        assert!((ctrl.next_speed(1) - 1.0).abs() < 1e-5);

        let mut last = 1.0f32;
        for _ in 0..12 {
            let s = ctrl.next_speed(10);
            assert!(s >= last - 1e-6);
            assert!(s <= MAX_DUBBING_SPEED + 1e-6);
            last = s;
        }
        assert!(last > 1.30 && last <= MAX_DUBBING_SPEED);

        // Smoothly relaxes back toward 1.00x once queue drains
        for _ in 0..15 {
            last = ctrl.next_speed(0);
        }
        assert!(last < 1.03 && last >= MIN_DUBBING_SPEED);
    }

    #[test]
    fn ola_time_stretch_shortens_duration_without_nan() {
        let sr = 22_050usize;
        let input: Vec<f32> = (0..sr)
            .map(|i| (2.0 * PI * 440.0 * i as f32 / sr as f32).sin() * 0.5)
            .collect();
        let stretched = ola_time_stretch(&input, 1.35);
        let expected_approx = (sr as f32 / 1.35) as usize;
        assert!(
            stretched.len() > expected_approx - 1024 && stretched.len() < expected_approx + 1024,
            "unexpected stretched length: {}",
            stretched.len()
        );
        assert!(stretched.iter().all(|s| s.is_finite() && s.abs() <= 1.0));
    }

    struct SharedDucker(Arc<Mutex<MockDuckingController>>);
    impl DuckingController for SharedDucker {
        fn duck(&mut self, target_level: f32) {
            self.0.lock().unwrap().duck(target_level);
        }
        fn restore(&mut self) {
            self.0.lock().unwrap().restore();
        }
    }

    #[test]
    fn dubbing_worker_zero_drops_with_ducking_and_speedup() {
        let mut audio = Vec::with_capacity(60 * 14_400);
        for _ in 0..60 {
            audio.extend(std::iter::repeat(0.25f32).take(6_400));
            audio.extend(std::iter::repeat(0.0f32).take(8_000));
        }

        let (pipeline, sub_rx, dub_rx) = SharedPipeline::start(
            PcmSliceSource::new(audio, 512),
            AdaptiveSpectralVad::new(VadConfig::default()),
            MockSttEngine,
            MockMtEngine,
            SharedPipelineConfig {
                channel_capacity: 16,
                enable_dubbing_consumer: true,
                ..Default::default()
            },
        );
        let dub_rx = dub_rx.unwrap();

        let sub_handle = thread::spawn(move || sub_rx.iter().count());

        let ducker_state = Arc::new(Mutex::new(MockDuckingController::default()));
        let dub_worker = DubbingWorker::start(
            dub_rx,
            MockTtsEngine,
            SharedDucker(Arc::clone(&ducker_state)),
            NullAudioSink::default(),
            DubbingConfig::default(),
        );

        let pipe_metrics = pipeline.join().unwrap();
        let sub_count = sub_handle.join().unwrap();
        let dub_metrics = dub_worker.join().unwrap();
        let d = ducker_state.lock().unwrap();

        assert_eq!(sub_count, 60);
        assert_eq!(dub_metrics.jobs_completed, 60);
        assert_eq!(dub_metrics.jobs_dropped, 0);
        assert_eq!(pipe_metrics.dropped_dubbing_jobs, 0);
        assert!(dub_metrics.max_speed_applied <= MAX_DUBBING_SPEED);
        assert!(d.duck_calls >= 1);
        assert!(
            !d.is_ducked,
            "ducker must restore background volume on drain"
        );
    }
}
