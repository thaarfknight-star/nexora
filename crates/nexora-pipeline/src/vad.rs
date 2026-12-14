//! Voice Activity Detection (VAD) engines for NEXORA Phase 3.
//!
//! - `AdaptiveSpectralVad`: Always-available pure-Rust VAD with adaptive noise floor,
//!   pre-speech ring padding, and speech/silence hysteresis (zero C dependencies).
//! - `SileroVadOnnx` (enabled with `--features vad-silero`, using `ort 2.0.0-rc.15`,
//!   MIT OR Apache-2.0): loads `silero_vad.onnx` (`snakers4/silero-vad`, MIT) once into
//!   memory and runs recurrent 512-sample (32 ms @ 16 kHz) inference in-process.

use crate::{AudioChunk, SpeechSegment, VadEngine, TARGET_SAMPLE_RATE};
use std::collections::VecDeque;
use std::time::Instant;

/// Configuration shared by VAD implementations.
#[derive(Debug, Clone)]
pub struct VadConfig {
    /// Probability or normalized energy threshold to enter speech.
    pub speech_threshold: f32,
    /// Lower threshold to exit speech (hysteresis prevents chattering).
    pub silence_threshold: f32,
    /// Minimum speech duration before a segment is emitted.
    pub min_speech_ms: u64,
    /// Trailing silence required to close a speech segment.
    pub min_silence_ms: u64,
    /// Pre-speech audio retained so initial consonants are never clipped.
    pub pre_pad_ms: u64,
}

impl Default for VadConfig {
    fn default() -> Self {
        Self {
            speech_threshold: 0.50,
            silence_threshold: 0.35,
            min_speech_ms: 250,
            min_silence_ms: 380,
            pre_pad_ms: 160,
        }
    }
}

/// Pure-Rust adaptive VAD with noise-floor tracking and pre-speech ring buffer.
pub struct AdaptiveSpectralVad {
    cfg: VadConfig,
    noise_floor: f32,
    in_speech: bool,
    speech_ms: u64,
    silence_ms: u64,
    start_ms: u64,
    end_ms: u64,
    next_id: u64,
    pre_pad: VecDeque<f32>,
    pre_pad_cap: usize,
    active_buf: Vec<f32>,
}

impl AdaptiveSpectralVad {
    pub fn new(cfg: VadConfig) -> Self {
        let pre_pad_cap = ((TARGET_SAMPLE_RATE as u64 * cfg.pre_pad_ms) / 1000) as usize;
        Self {
            cfg,
            noise_floor: 0.008,
            in_speech: false,
            speech_ms: 0,
            silence_ms: 0,
            start_ms: 0,
            end_ms: 0,
            next_id: 1,
            pre_pad: VecDeque::with_capacity(pre_pad_cap + 512),
            pre_pad_cap,
            active_buf: Vec::new(),
        }
    }

    fn speech_probability(&mut self, samples: &[f32]) -> f32 {
        if samples.is_empty() {
            return 0.0;
        }
        let rms = (samples.iter().map(|s| s * s).sum::<f32>() / samples.len() as f32).sqrt();
        // Track background noise slowly when below active threshold
        if !self.in_speech && rms < self.noise_floor * 2.5 {
            self.noise_floor = (0.95 * self.noise_floor + 0.05 * rms).max(0.003);
        }
        let snr = rms / self.noise_floor.max(0.003);
        // Map SNR [1.0 .. 5.0] smoothly into [0.0 .. 1.0]
        ((snr - 1.2) / 3.5).clamp(0.0, 1.0)
    }

    fn push_pre_pad(&mut self, samples: &[f32]) {
        for &s in samples {
            if self.pre_pad.len() >= self.pre_pad_cap {
                self.pre_pad.pop_front();
            }
            self.pre_pad.push_back(s);
        }
    }
}

impl VadEngine for AdaptiveSpectralVad {
    fn push_chunk(&mut self, chunk: &AudioChunk) -> Option<SpeechSegment> {
        let t0 = Instant::now();
        let chunk_ms = ((chunk.samples.len() as u64) * 1000) / TARGET_SAMPLE_RATE as u64;
        let prob = self.speech_probability(&chunk.samples);

        if !self.in_speech {
            if prob >= self.cfg.speech_threshold {
                self.in_speech = true;
                self.start_ms = chunk.start_ms.saturating_sub(self.cfg.pre_pad_ms);
                self.end_ms = chunk.start_ms + chunk_ms;
                self.speech_ms = chunk_ms;
                self.silence_ms = 0;
                self.active_buf.clear();
                self.active_buf.extend(self.pre_pad.iter().copied());
                self.active_buf.extend_from_slice(&chunk.samples);
                self.pre_pad.clear();
            } else {
                self.push_pre_pad(&chunk.samples);
            }
            return None;
        }

        self.active_buf.extend_from_slice(&chunk.samples);
        if prob >= self.cfg.silence_threshold {
            self.speech_ms += chunk_ms;
            self.silence_ms = 0;
            self.end_ms = chunk.start_ms + chunk_ms;
            None
        } else {
            self.silence_ms += chunk_ms;
            if self.silence_ms >= self.cfg.min_silence_ms {
                self.in_speech = false;
                let samples = std::mem::take(&mut self.active_buf);
                let dur_ok = self.speech_ms >= self.cfg.min_speech_ms;
                self.speech_ms = 0;
                self.silence_ms = 0;
                if dur_ok {
                    let id = self.next_id;
                    self.next_id += 1;
                    return Some(SpeechSegment {
                        id,
                        start_ms: self.start_ms,
                        end_ms: self.end_ms,
                        samples,
                        vad_latency_ms: t0.elapsed().as_secs_f64() * 1000.0,
                    });
                }
            }
            None
        }
    }

    fn flush(&mut self) -> Option<SpeechSegment> {
        if self.in_speech && self.speech_ms >= self.cfg.min_speech_ms && !self.active_buf.is_empty()
        {
            self.in_speech = false;
            let id = self.next_id;
            self.next_id += 1;
            let samples = std::mem::take(&mut self.active_buf);
            self.speech_ms = 0;
            self.silence_ms = 0;
            Some(SpeechSegment {
                id,
                start_ms: self.start_ms,
                end_ms: self.end_ms,
                samples,
                vad_latency_ms: 0.0,
            })
        } else {
            self.in_speech = false;
            self.active_buf.clear();
            None
        }
    }
}

#[cfg(feature = "vad-silero")]
pub mod silero {
    use super::*;
    use ort::session::{builder::GraphOptimizationLevel, Session};
    use ort::value::Tensor;
    use std::path::Path;

    /// In-process Silero VAD v5 (`snakers4/silero-vad`, MIT) running on `ort` (`2.0.0-rc.15`).
    /// Loaded once into memory; processes 512-sample (32 ms @ 16 kHz) chunks.
    pub struct SileroVadOnnx {
        session: Session,
        cfg: VadConfig,
        state: Vec<f32>,   // [2, 1, 128]
        context: Vec<f32>, // 64 samples
        in_speech: bool,
        speech_ms: u64,
        silence_ms: u64,
        start_ms: u64,
        end_ms: u64,
        next_id: u64,
        pre_pad: VecDeque<f32>,
        pre_pad_cap: usize,
        active_buf: Vec<f32>,
    }

    impl SileroVadOnnx {
        pub fn from_file(model_path: &Path, cfg: VadConfig) -> Result<Self, String> {
            let session = Session::builder()
                .map_err(|e| format!("ort Session::builder failed: {e}"))?
                .with_optimization_level(GraphOptimizationLevel::Level3)
                .map_err(|e| format!("ort opt level failed: {e}"))?
                .with_intra_threads(1)
                .map_err(|e| format!("ort threads failed: {e}"))?
                .commit_from_file(model_path)
                .map_err(|e| format!("Failed to load Silero VAD {}: {e}", model_path.display()))?;
            let pre_pad_cap = ((TARGET_SAMPLE_RATE as u64 * cfg.pre_pad_ms) / 1000) as usize;
            Ok(Self {
                session,
                cfg,
                state: vec![0.0f32; 2 * 128],
                context: vec![0.0f32; 64],
                in_speech: false,
                speech_ms: 0,
                silence_ms: 0,
                start_ms: 0,
                end_ms: 0,
                next_id: 1,
                pre_pad: VecDeque::with_capacity(pre_pad_cap + 512),
                pre_pad_cap,
                active_buf: Vec::new(),
            })
        }

        fn infer_prob(&mut self, samples_512: &[f32]) -> Result<f32, String> {
            let mut input_buf = Vec::with_capacity(64 + 512);
            input_buf.extend_from_slice(&self.context);
            if samples_512.len() >= 512 {
                input_buf.extend_from_slice(&samples_512[..512]);
            } else {
                input_buf.extend_from_slice(samples_512);
                input_buf.resize(64 + 512, 0.0);
            }
            self.context
                .copy_from_slice(&input_buf[input_buf.len() - 64..]);

            let input_t = Tensor::from_array(([1usize, input_buf.len()], input_buf))
                .map_err(|e| format!("input tensor err: {e}"))?;
            let state_t = Tensor::from_array(([2usize, 1, 128], self.state.clone()))
                .map_err(|e| format!("state tensor err: {e}"))?;
            let sr_t = Tensor::from_array(([1usize], vec![TARGET_SAMPLE_RATE as i64]))
                .map_err(|e| format!("sr tensor err: {e}"))?;

            let outputs = self
                .session
                .run(ort::inputs!["input" => input_t, "state" => state_t, "sr" => sr_t])
                .map_err(|e| format!("Silero VAD run failed: {e}"))?;

            let (_, prob_slice) = outputs["output"]
                .try_extract_tensor::<f32>()
                .map_err(|e| format!("extract output failed: {e}"))?;
            let (_, next_state) = outputs["stateN"]
                .try_extract_tensor::<f32>()
                .map_err(|e| format!("extract stateN failed: {e}"))?;
            self.state.copy_from_slice(next_state);
            Ok(prob_slice.first().copied().unwrap_or(0.0))
        }
    }

    impl VadEngine for SileroVadOnnx {
        fn push_chunk(&mut self, chunk: &AudioChunk) -> Option<SpeechSegment> {
            let t0 = Instant::now();
            let chunk_ms = ((chunk.samples.len() as u64) * 1000) / TARGET_SAMPLE_RATE as u64;
            let prob = self.infer_prob(&chunk.samples).unwrap_or(0.0);

            if !self.in_speech {
                if prob >= self.cfg.speech_threshold {
                    self.in_speech = true;
                    self.start_ms = chunk.start_ms.saturating_sub(self.cfg.pre_pad_ms);
                    self.end_ms = chunk.start_ms + chunk_ms;
                    self.speech_ms = chunk_ms;
                    self.silence_ms = 0;
                    self.active_buf.clear();
                    self.active_buf.extend(self.pre_pad.iter().copied());
                    self.active_buf.extend_from_slice(&chunk.samples);
                    self.pre_pad.clear();
                } else {
                    for &s in &chunk.samples {
                        if self.pre_pad.len() >= self.pre_pad_cap {
                            self.pre_pad.pop_front();
                        }
                        self.pre_pad.push_back(s);
                    }
                }
                return None;
            }

            self.active_buf.extend_from_slice(&chunk.samples);
            if prob >= self.cfg.silence_threshold {
                self.speech_ms += chunk_ms;
                self.silence_ms = 0;
                self.end_ms = chunk.start_ms + chunk_ms;
                None
            } else {
                self.silence_ms += chunk_ms;
                if self.silence_ms >= self.cfg.min_silence_ms {
                    self.in_speech = false;
                    let samples = std::mem::take(&mut self.active_buf);
                    let dur_ok = self.speech_ms >= self.cfg.min_speech_ms;
                    self.speech_ms = 0;
                    self.silence_ms = 0;
                    if dur_ok {
                        let id = self.next_id;
                        self.next_id += 1;
                        return Some(SpeechSegment {
                            id,
                            start_ms: self.start_ms,
                            end_ms: self.end_ms,
                            samples,
                            vad_latency_ms: t0.elapsed().as_secs_f64() * 1000.0,
                        });
                    }
                }
                None
            }
        }

        fn flush(&mut self) -> Option<SpeechSegment> {
            if self.in_speech
                && self.speech_ms >= self.cfg.min_speech_ms
                && !self.active_buf.is_empty()
            {
                self.in_speech = false;
                let id = self.next_id;
                self.next_id += 1;
                let samples = std::mem::take(&mut self.active_buf);
                self.speech_ms = 0;
                self.silence_ms = 0;
                Some(SpeechSegment {
                    id,
                    start_ms: self.start_ms,
                    end_ms: self.end_ms,
                    samples,
                    vad_latency_ms: 0.0,
                })
            } else {
                self.in_speech = false;
                self.active_buf.clear();
                None
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adaptive_vad_retains_pre_pad_and_emits_segment() {
        let mut vad = AdaptiveSpectralVad::new(VadConfig::default());
        let mut emitted = Vec::new();
        // 10 chunks silence, 20 chunks speech (640 ms), 20 chunks silence (640 ms)
        for i in 0..50u64 {
            let amp = if (10..30).contains(&i) {
                0.2f32
            } else {
                0.0f32
            };
            let chunk = AudioChunk {
                seq: i,
                start_ms: i * 32,
                samples: vec![amp; 512],
            };
            if let Some(seg) = vad.push_chunk(&chunk) {
                emitted.push(seg);
            }
        }
        assert_eq!(emitted.len(), 1);
        // Must include pre-padding before the 20 speech chunks
        assert!(emitted[0].samples.len() > 20 * 512);
    }
}
