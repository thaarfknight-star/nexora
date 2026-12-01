//! Real-time FFT & audio feature extraction DSP engine (`rustfft`).
//!
//! Pipeline per hop (512 samples @ 48 kHz -> ~93.75 hops/s):
//! - Interleaved stereo `f32` -> mono mix + L/R energy balance
//! - 2048-sample ring buffer + precomputed Hann window
//! - `rustfft` 2048-pt FFT using pre-allocated scratch buffers (zero hot-loop allocs)
//! - Log-spaced frequency bands (24 / 48 / 96), optional A-weighting
//! - Attack/decay exponential smoothing + peak hold with smooth falloff
//! - Auto-gain with noise floor (prevents boosting background hiss)
//! - Features: RMS, bass/mid/treble energy, spectral centroid, spectral-flux
//!   beat detection with adaptive threshold, BPM estimator with confidence,
//!   256-sample waveform snapshot, stereo balance, and silence state.
//!
//! Binary/typed frame layout (`Vec<f32>` over Tauri Channel):
//!   [0]  HEADER_VERSION (1.0)
//!   [1]  band_count (24.0 | 48.0 | 96.0)
//!   [2]  rms (0..1)
//!   [3]  bass (0..1)
//!   [4]  mid (0..1)
//!   [5]  treble (0..1)
//!   [6]  spectral_centroid (0..1)
//!   [7]  beat_strength (0..1)
//!   [8]  is_beat (0.0 | 1.0)
//!   [9]  bpm (60..200, or 0 if unknown)
//!   [10] bpm_confidence (0..1)
//!   [11] stereo_balance (-1..+1)
//!   [12] is_silent (0.0 | 1.0)
//!   [13] auto_gain (current gain multiplier)
//!   [14] sample_rate_khz (e.g. 48.0)
//!   [15] reserved (0.0)
//!   [16 .. 16+N]           band energies (0..1)
//!   [16+N .. 16+2N]        band peak-hold values (0..1)
//!   [16+2N .. 16+2N+256]   waveform snapshot (-1..+1)

use rustfft::num_complex::Complex;
use rustfft::{Fft, FftPlanner};
use serde::{Deserialize, Serialize};
use std::f32::consts::PI;
use std::sync::Arc;

pub const FFT_SIZE: usize = 2048;
pub const HOP_SIZE: usize = 512;
pub const WAVEFORM_SAMPLES: usize = 256;
pub const FRAME_HEADER_LEN: usize = 16;
pub const FRAME_VERSION: f32 = 1.0;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct DspConfig {
    /// Number of log-spaced output bands: 24, 48, or 96.
    pub band_count: usize,
    /// Apply IEC 61672 A-weighting curve to emphasize perceptual loudness.
    pub a_weighting: bool,
    /// User sensitivity multiplier (0.25..3.0).
    pub sensitivity: f32,
    /// Smoothing factor (0.0..0.95) controlling decay time.
    pub smoothing: f32,
    /// Sample rate in Hz.
    pub sample_rate: u32,
}

impl Default for DspConfig {
    fn default() -> Self {
        Self {
            band_count: 48,
            a_weighting: true,
            sensitivity: 1.0,
            smoothing: 0.72,
            sample_rate: 48_000,
        }
    }
}

impl DspConfig {
    pub fn normalized(mut self) -> Self {
        self.band_count = match self.band_count {
            0..=32 => 24,
            33..=72 => 48,
            _ => 96,
        };
        self.sensitivity = self.sensitivity.clamp(0.25, 3.0);
        self.smoothing = self.smoothing.clamp(0.0, 0.95);
        if self.sample_rate < 8_000 {
            self.sample_rate = 48_000;
        }
        self
    }
}

/// Precomputed bin range and A-weight gain for one logarithmic frequency band.
#[derive(Debug, Clone)]
struct BandSpec {
    bin_start: usize,
    bin_end: usize,
    weight: f32,
}

pub struct DspProcessor {
    cfg: DspConfig,
    fft: Arc<dyn Fft<f32>>,
    window: Vec<f32>,
    ring_mono: Vec<f32>,
    ring_pos: usize,
    hop_accum: usize,
    fft_buf: Vec<Complex<f32>>,
    fft_scratch: Vec<Complex<f32>>,
    mags: Vec<f32>,
    prev_mags: Vec<f32>,
    band_specs: Vec<BandSpec>,
    bands: Vec<f32>,
    peaks: Vec<f32>,
    peak_hold_ticks: Vec<u8>,
    waveform: Vec<f32>,
    // Feature trackers
    left_energy_acc: f64,
    right_energy_acc: f64,
    stereo_samples_acc: usize,
    stereo_balance: f32,
    auto_gain: f32,
    flux_history: [f32; 43],
    flux_idx: usize,
    beat_cooldown: u32,
    hop_counter: u64,
    beat_hops: [u64; 16],
    beat_count: usize,
    bpm: f32,
    bpm_confidence: f32,
    silent_hops: u32,
    // Latest computed scalars
    rms: f32,
    bass: f32,
    mid: f32,
    treble: f32,
    centroid: f32,
    beat_strength: f32,
    is_beat: bool,
    is_silent: bool,
}

impl DspProcessor {
    pub fn new(cfg: DspConfig) -> Self {
        let cfg = cfg.normalized();
        let mut planner = FftPlanner::<f32>::new();
        let fft = planner.plan_fft_forward(FFT_SIZE);
        let scratch_len = fft.get_inplace_scratch_len();
        let window: Vec<f32> = (0..FFT_SIZE)
            .map(|i| 0.5 * (1.0 - (2.0 * PI * i as f32 / (FFT_SIZE - 1) as f32).cos()))
            .collect();
        let band_specs = build_log_bands(cfg.band_count, cfg.sample_rate, cfg.a_weighting);
        let n = cfg.band_count;

        Self {
            cfg,
            fft,
            window,
            ring_mono: vec![0.0; FFT_SIZE],
            ring_pos: 0,
            hop_accum: 0,
            fft_buf: vec![Complex::new(0.0, 0.0); FFT_SIZE],
            fft_scratch: vec![Complex::new(0.0, 0.0); scratch_len],
            mags: vec![0.0; FFT_SIZE / 2],
            prev_mags: vec![0.0; FFT_SIZE / 2],
            band_specs,
            bands: vec![0.0; n],
            peaks: vec![0.0; n],
            peak_hold_ticks: vec![0; n],
            waveform: vec![0.0; WAVEFORM_SAMPLES],
            left_energy_acc: 0.0,
            right_energy_acc: 0.0,
            stereo_samples_acc: 0,
            stereo_balance: 0.0,
            auto_gain: 1.0,
            flux_history: [0.0; 43],
            flux_idx: 0,
            beat_cooldown: 0,
            hop_counter: 0,
            beat_hops: [0; 16],
            beat_count: 0,
            bpm: 0.0,
            bpm_confidence: 0.0,
            silent_hops: 0,
            rms: 0.0,
            bass: 0.0,
            mid: 0.0,
            treble: 0.0,
            centroid: 0.0,
            beat_strength: 0.0,
            is_beat: false,
            is_silent: true,
        }
    }

    pub fn update_config(&mut self, cfg: DspConfig) {
        let cfg = cfg.normalized();
        let rebuild_bands = cfg.band_count != self.cfg.band_count
            || cfg.sample_rate != self.cfg.sample_rate
            || cfg.a_weighting != self.cfg.a_weighting;
        self.cfg = cfg;
        if rebuild_bands {
            let n = self.cfg.band_count;
            self.band_specs = build_log_bands(n, self.cfg.sample_rate, self.cfg.a_weighting);
            self.bands.resize(n, 0.0);
            self.peaks.resize(n, 0.0);
            self.peak_hold_ticks.resize(n, 0);
        }
    }

    pub fn band_count(&self) -> usize {
        self.cfg.band_count
    }

    /// Push interleaved stereo `f32` samples `[L0, R0, L1, R1, ...]`.
    /// Returns `true` if at least one new FFT hop was analyzed.
    pub fn push_stereo(&mut self, interleaved: &[f32]) -> bool {
        let mut analyzed = false;
        let frames = interleaved.len() / 2;
        for f in 0..frames {
            let l = interleaved[f * 2];
            let r = interleaved[f * 2 + 1];
            let l = if l.is_finite() { l } else { 0.0 };
            let r = if r.is_finite() { r } else { 0.0 };
            let mono = 0.5 * (l + r);

            self.ring_mono[self.ring_pos] = mono;
            self.ring_pos = (self.ring_pos + 1) % FFT_SIZE;
            self.left_energy_acc += (l as f64) * (l as f64);
            self.right_energy_acc += (r as f64) * (r as f64);
            self.stereo_samples_acc += 1;
            self.hop_accum += 1;

            if self.hop_accum >= HOP_SIZE {
                self.hop_accum = 0;
                self.analyze_hop();
                analyzed = true;
            }
        }
        analyzed
    }

    /// Run one 2048-point Hann-windowed FFT hop without any heap allocation.
    fn analyze_hop(&mut self) {
        self.hop_counter += 1;

        // 1. Copy ring buffer in chronological order + compute RMS + waveform snapshot
        let mut sum_sq = 0.0f64;
        let step = FFT_SIZE / WAVEFORM_SAMPLES;
        for i in 0..FFT_SIZE {
            let s = self.ring_mono[(self.ring_pos + i) % FFT_SIZE];
            sum_sq += (s as f64) * (s as f64);
            self.fft_buf[i] = Complex::new(s * self.window[i], 0.0);
            if i % step == 0 {
                let wi = i / step;
                if wi < WAVEFORM_SAMPLES {
                    self.waveform[wi] = s.clamp(-1.0, 1.0);
                }
            }
        }
        let raw_rms = (sum_sq / FFT_SIZE as f64).sqrt() as f32;

        // Stereo balance (-1 = full left, +1 = full right)
        if self.stereo_samples_acc > 0 {
            let l_rms = (self.left_energy_acc / self.stereo_samples_acc as f64).sqrt() as f32;
            let r_rms = (self.right_energy_acc / self.stereo_samples_acc as f64).sqrt() as f32;
            let denom = l_rms + r_rms + 1e-6;
            let target_bal = ((r_rms - l_rms) / denom).clamp(-1.0, 1.0);
            self.stereo_balance = self.stereo_balance * 0.75 + target_bal * 0.25;
            self.left_energy_acc = 0.0;
            self.right_energy_acc = 0.0;
            self.stereo_samples_acc = 0;
        }

        // Silence detection with noise floor
        const NOISE_FLOOR: f32 = 2.5e-4;
        if raw_rms < NOISE_FLOOR {
            self.silent_hops = self.silent_hops.saturating_add(1);
        } else {
            self.silent_hops = 0;
        }
        // ~150ms of consecutive silence marks frame silent (frontend handles 3s fade-out)
        self.is_silent = self.silent_hops >= 14;

        // 2. In-place FFT (zero allocations)
        self.fft
            .process_with_scratch(&mut self.fft_buf, &mut self.fft_scratch);

        // 3. Magnitudes, spectral centroid, and positive spectral flux
        let half = FFT_SIZE / 2;
        let norm = 2.0 / FFT_SIZE as f32;
        let mut mag_sum = 0.0f32;
        let mut weighted_bin_sum = 0.0f32;
        let mut flux = 0.0f32;

        for k in 1..half {
            let re = self.fft_buf[k].re;
            let im = self.fft_buf[k].im;
            let m = (re * re + im * im).sqrt() * norm;
            let m = if m.is_finite() { m } else { 0.0 };
            let diff = m - self.prev_mags[k];
            if diff > 0.0 {
                flux += diff;
            }
            self.prev_mags[k] = m;
            self.mags[k] = m;
            mag_sum += m;
            weighted_bin_sum += (k as f32) * m;
        }

        self.centroid = if mag_sum > 1e-6 {
            ((weighted_bin_sum / mag_sum) / (half as f32)).clamp(0.0, 1.0)
        } else {
            0.0
        };

        // 4. Auto-gain with noise floor (never amplifies silence)
        if raw_rms > NOISE_FLOOR {
            let target_gain = (0.18 / raw_rms.max(0.015)).clamp(0.4, 4.5);
            let alpha = if target_gain < self.auto_gain {
                0.18
            } else {
                0.025
            };
            self.auto_gain += (target_gain - self.auto_gain) * alpha;
        } else {
            self.auto_gain += (1.0 - self.auto_gain) * 0.04;
        }
        let gain = self.auto_gain * self.cfg.sensitivity;

        // 5. Log-spaced bands + attack/decay smoothing + peak hold
        let decay = self.cfg.smoothing;
        let attack = (1.0 - decay).max(0.35);

        for (i, spec) in self.band_specs.iter().enumerate() {
            let mut energy = 0.0f32;
            let mut count = 0usize;
            for k in spec.bin_start..=spec.bin_end.min(half - 1) {
                energy += self.mags[k] * self.mags[k];
                count += 1;
            }
            let band_rms = if count > 0 {
                (energy / count as f32).sqrt()
            } else {
                0.0
            };
            // Perceptual log compression -> [0, 1]
            let scaled = band_rms * spec.weight * gain * 6.5;
            let target = ((1.0 + scaled * 9.0).ln() / (1.0 + 9.0f32).ln()).clamp(0.0, 1.0);

            let prev = self.bands[i];
            let next = if target > prev {
                prev + (target - prev) * attack
            } else {
                prev * decay + target * (1.0 - decay)
            };
            self.bands[i] = if next.is_finite() {
                next.clamp(0.0, 1.0)
            } else {
                0.0
            };

            // Peak hold with 12-hop hold then smooth falloff
            if self.bands[i] >= self.peaks[i] {
                self.peaks[i] = self.bands[i];
                self.peak_hold_ticks[i] = 12;
            } else if self.peak_hold_ticks[i] > 0 {
                self.peak_hold_ticks[i] -= 1;
            } else {
                self.peaks[i] = (self.peaks[i] - 0.022).max(self.bands[i]);
            }
        }

        // 6. Bass / Mid / Treble summary energies
        let bin_hz = self.cfg.sample_rate as f32 / FFT_SIZE as f32;
        let raw_bass = band_range_rms(&self.mags, 20.0, 250.0, bin_hz) * gain * 4.5;
        let raw_mid = band_range_rms(&self.mags, 250.0, 2500.0, bin_hz) * gain * 6.0;
        let raw_treble = band_range_rms(&self.mags, 2500.0, 16000.0, bin_hz) * gain * 8.5;

        let smooth_scalar = |prev: f32, raw: f32| -> f32 {
            let t = raw.clamp(0.0, 1.0);
            if t > prev {
                prev + (t - prev) * 0.45
            } else {
                prev * 0.8 + t * 0.2
            }
        };
        self.rms = smooth_scalar(self.rms, raw_rms * gain * 2.2);
        self.bass = smooth_scalar(self.bass, raw_bass);
        self.mid = smooth_scalar(self.mid, raw_mid);
        self.treble = smooth_scalar(self.treble, raw_treble);

        // 7. Adaptive spectral-flux beat detection + BPM estimation
        self.flux_history[self.flux_idx] = flux;
        self.flux_idx = (self.flux_idx + 1) % self.flux_history.len();
        let mean_flux: f32 = self.flux_history.iter().sum::<f32>() / self.flux_history.len() as f32;
        let threshold = (mean_flux * 1.55).max(0.015);

        if self.beat_cooldown > 0 {
            self.beat_cooldown -= 1;
        }
        let detected = !self.is_silent && flux > threshold && self.beat_cooldown == 0;
        if detected {
            self.is_beat = true;
            self.beat_strength = ((flux - threshold) / (threshold + 1e-5)).clamp(0.25, 1.0);
            // ~220ms minimum inter-beat interval (caps false double-triggers > ~270 BPM)
            self.beat_cooldown = ((self.cfg.sample_rate as f32 * 0.22) / HOP_SIZE as f32) as u32;
            self.record_beat_for_bpm();
        } else {
            self.is_beat = false;
            self.beat_strength = (self.beat_strength * 0.82).max(0.0);
        }
    }

    fn record_beat_for_bpm(&mut self) {
        let idx = self.beat_count % self.beat_hops.len();
        self.beat_hops[idx] = self.hop_counter;
        self.beat_count += 1;

        let valid = self.beat_count.min(self.beat_hops.len());
        if valid < 4 {
            return;
        }
        // Collect consecutive intervals in chronological order
        let mut intervals_sec = [0.0f32; 16];
        let mut count = 0usize;
        let hops_per_sec = self.cfg.sample_rate as f32 / HOP_SIZE as f32;
        let start = self.beat_count.saturating_sub(valid);
        for k in 1..valid {
            let h_prev = self.beat_hops[(start + k - 1) % self.beat_hops.len()];
            let h_curr = self.beat_hops[(start + k) % self.beat_hops.len()];
            if h_curr > h_prev {
                let dt = (h_curr - h_prev) as f32 / hops_per_sec;
                if (0.28..=1.25).contains(&dt) {
                    intervals_sec[count] = dt;
                    count += 1;
                }
            }
        }
        if count < 3 {
            return;
        }
        intervals_sec[..count].sort_by(|a, b| a.total_cmp(b));
        let median_dt = intervals_sec[count / 2];
        let mut bpm = 60.0 / median_dt;
        while bpm < 70.0 {
            bpm *= 2.0;
        }
        while bpm > 180.0 {
            bpm *= 0.5;
        }
        // Confidence from inverse relative spread around median
        let mad: f32 = intervals_sec[..count]
            .iter()
            .map(|&v| (v - median_dt).abs())
            .sum::<f32>()
            / count as f32;
        let conf = (1.0 - (mad / (median_dt + 1e-5)) * 3.0).clamp(0.0, 1.0);
        self.bpm = if self.bpm > 0.0 {
            self.bpm * 0.7 + bpm * 0.3
        } else {
            bpm
        };
        self.bpm_confidence = conf;
    }

    /// Pack the latest frame into a reusable `Vec<f32>` buffer (zero allocation once sized).
    pub fn write_frame(&self, out: &mut Vec<f32>) {
        let n = self.cfg.band_count;
        let total = FRAME_HEADER_LEN + n * 2 + WAVEFORM_SAMPLES;
        out.clear();
        if out.capacity() < total {
            out.reserve(total - out.capacity());
        }
        out.push(FRAME_VERSION);
        out.push(n as f32);
        out.push(self.rms);
        out.push(self.bass);
        out.push(self.mid);
        out.push(self.treble);
        out.push(self.centroid);
        out.push(self.beat_strength);
        out.push(if self.is_beat { 1.0 } else { 0.0 });
        out.push(self.bpm);
        out.push(self.bpm_confidence);
        out.push(self.stereo_balance);
        out.push(if self.is_silent { 1.0 } else { 0.0 });
        out.push(self.auto_gain);
        out.push(self.cfg.sample_rate as f32 / 1000.0);
        out.push(0.0);

        out.extend_from_slice(&self.bands);
        out.extend_from_slice(&self.peaks);
        out.extend_from_slice(&self.waveform);
    }
}

fn band_range_rms(mags: &[f32], f_lo: f32, f_hi: f32, bin_hz: f32) -> f32 {
    let b0 = ((f_lo / bin_hz).floor() as usize).clamp(1, mags.len() - 1);
    let b1 = ((f_hi / bin_hz).ceil() as usize).clamp(b0, mags.len() - 1);
    let mut sum = 0.0f32;
    let count = (b1 - b0 + 1) as f32;
    for &m in &mags[b0..=b1] {
        sum += m * m;
    }
    (sum / count).sqrt()
}

/// IEC 61672 A-weighting linear gain normalized to 1.0 at 1000 Hz.
pub fn a_weighting_gain(freq_hz: f32) -> f32 {
    let f2 = freq_hz * freq_hz;
    let num = 12194.0f32.powi(2) * f2 * f2;
    let d1 = f2 + 20.6f32.powi(2);
    let d2 = ((f2 + 107.7f32.powi(2)) * (f2 + 737.9f32.powi(2))).sqrt();
    let d3 = f2 + 12194.0f32.powi(2);
    let ra = num / (d1 * d2 * d3 + 1e-12);
    // Normalize relative to R_A(1000 Hz) ~= 0.7943
    (ra / 0.7943).clamp(0.15, 1.35)
}

fn build_log_bands(band_count: usize, sample_rate: u32, a_weighting: bool) -> Vec<BandSpec> {
    let f_min = 24.0f32;
    let f_max = (sample_rate as f32 * 0.44).min(18_000.0);
    let bin_hz = sample_rate as f32 / FFT_SIZE as f32;
    let max_bin = FFT_SIZE / 2 - 1;
    let ratio = (f_max / f_min).powf(1.0 / band_count as f32);

    let mut specs = Vec::with_capacity(band_count);
    for i in 0..band_count {
        let f0 = f_min * ratio.powi(i as i32);
        let f1 = f_min * ratio.powi((i + 1) as i32);
        let f_mid = (f0 * f1).sqrt();
        let bin_start = ((f0 / bin_hz).floor() as usize).clamp(1, max_bin);
        let bin_end = ((f1 / bin_hz).ceil() as usize).clamp(bin_start, max_bin);
        let weight = if a_weighting {
            a_weighting_gain(f_mid)
        } else {
            1.0
        };
        specs.push(BandSpec {
            bin_start,
            bin_end,
            weight,
        });
    }
    specs
}

#[cfg(test)]
mod tests {
    use super::*;

    fn synth_sine_stereo(freq_hz: f32, sample_rate: u32, frames: usize, amp: f32) -> Vec<f32> {
        let mut out = Vec::with_capacity(frames * 2);
        for i in 0..frames {
            let s = amp * (2.0 * PI * freq_hz * i as f32 / sample_rate as f32).sin();
            out.push(s);
            out.push(s);
        }
        out
    }

    #[test]
    fn silence_produces_no_nan_and_marks_silent() {
        let mut dsp = DspProcessor::new(DspConfig::default());
        let zeros = vec![0.0f32; 48_000]; // 0.5 s stereo
        assert!(dsp.push_stereo(&zeros));
        let mut frame = Vec::new();
        dsp.write_frame(&mut frame);
        assert_eq!(frame.len(), FRAME_HEADER_LEN + 48 * 2 + WAVEFORM_SAMPLES);
        assert!(frame.iter().all(|v| v.is_finite()));
        assert_eq!(frame[12], 1.0, "expected is_silent == 1.0");
        assert!(frame[2] < 1e-4, "expected near-zero RMS");
    }

    #[test]
    fn sine_wave_activates_expected_frequency_region() {
        let mut dsp = DspProcessor::new(DspConfig {
            band_count: 48,
            a_weighting: false,
            sensitivity: 1.0,
            smoothing: 0.3,
            sample_rate: 48_000,
        });
        // 100 Hz bass sine
        let bass_sig = synth_sine_stereo(100.0, 48_000, 8192, 0.5);
        dsp.push_stereo(&bass_sig);
        let mut frame = Vec::new();
        dsp.write_frame(&mut frame);
        assert!(frame.iter().all(|v| v.is_finite()));
        let bass = frame[3];
        let treble = frame[5];
        assert!(
            bass > treble * 3.0,
            "expected bass ({bass}) >> treble ({treble})"
        );

        // 5000 Hz treble sine
        let mut dsp_hi = DspProcessor::new(DspConfig {
            band_count: 48,
            a_weighting: false,
            sensitivity: 1.0,
            smoothing: 0.3,
            sample_rate: 48_000,
        });
        let hi_sig = synth_sine_stereo(5000.0, 48_000, 8192, 0.5);
        dsp_hi.push_stereo(&hi_sig);
        dsp_hi.write_frame(&mut frame);
        assert!(frame[5] > frame[3] * 2.0, "expected treble >> bass");
    }

    #[test]
    fn pulsed_beats_trigger_beat_detector_and_bpm() {
        let sr = 48_000u32;
        let mut dsp = DspProcessor::new(DspConfig {
            band_count: 24,
            a_weighting: true,
            sensitivity: 1.0,
            smoothing: 0.5,
            sample_rate: sr,
        });
        // 120 BPM = 1 beat every 0.5s = 24_000 frames; synthesize 4 seconds
        let mut beats_seen = 0usize;
        let mut frame = Vec::new();
        for pulse in 0..8 {
            let mut seg = vec![0.0f32; 24_000 * 2];
            for i in 0..2_400 {
                let env = (-5.0 * i as f32 / 2400.0).exp();
                let s = 0.7 * env * (2.0 * PI * 80.0 * i as f32 / sr as f32).sin();
                seg[i * 2] = s;
                seg[i * 2 + 1] = s;
            }
            for chunk in seg.chunks(1024) {
                if dsp.push_stereo(chunk) {
                    dsp.write_frame(&mut frame);
                    if frame[8] > 0.5 && pulse > 0 {
                        beats_seen += 1;
                    }
                }
            }
        }
        assert!(
            beats_seen >= 4,
            "expected >=4 beats detected, got {beats_seen}"
        );
        assert!(frame.iter().all(|v| v.is_finite()));
    }
}
