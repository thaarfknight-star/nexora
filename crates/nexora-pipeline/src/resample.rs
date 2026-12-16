//! Anti-aliased windowed-sinc audio resampler to 16 kHz mono PCM f32.

use std::f64::consts::PI;

/// Downmix interleaved multi-channel f32 audio to mono.
pub fn downmix_to_mono(interleaved: &[f32], channels: usize) -> Vec<f32> {
    if channels <= 1 || interleaved.is_empty() {
        return interleaved.to_vec();
    }
    let inv = 1.0 / channels as f32;
    interleaved
        .chunks(channels)
        .map(|frame| frame.iter().sum::<f32>() * inv)
        .collect()
}

/// Resample mono f32 audio from `src_rate` to `dst_rate` using a Hann-windowed
/// sinc low-pass filter to prevent aliasing when downsampling (e.g. 48 kHz -> 16 kHz).
pub fn resample_sinc(input: &[f32], src_rate: u32, dst_rate: u32) -> Vec<f32> {
    if input.is_empty() || src_rate == 0 || src_rate == dst_rate {
        return input.to_vec();
    }
    let ratio = dst_rate as f64 / src_rate as f64;
    let out_len = ((input.len() as f64) * ratio).round().max(1.0) as usize;
    let cutoff = ratio.min(1.0) * 0.92;
    let half_taps: isize = 12;
    let mut out = Vec::with_capacity(out_len);

    for i in 0..out_len {
        let center = (i as f64) / ratio;
        let center_idx = center.floor() as isize;
        let mut acc = 0.0f64;
        let mut w_sum = 0.0f64;

        for k in (center_idx - half_taps)..=(center_idx + half_taps) {
            if k < 0 || (k as usize) >= input.len() {
                continue;
            }
            let x = center - (k as f64);
            let sinc = if x.abs() < 1e-9 {
                1.0
            } else {
                let px = PI * cutoff * x;
                px.sin() / px
            };
            let norm = (x / (half_taps as f64)).clamp(-1.0, 1.0);
            let window = 0.5 * (1.0 + (PI * norm).cos());
            let w = sinc * window;
            acc += (input[k as usize] as f64) * w;
            w_sum += w;
        }
        let sample = if w_sum.abs() > 1e-12 {
            acc / w_sum
        } else {
            0.0
        };
        out.push(sample.clamp(-1.0, 1.0) as f32);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sinc_resampler_preserves_dc_and_length() {
        let input = vec![0.4f32; 48_000];
        let out = resample_sinc(&input, 48_000, 16_000);
        assert_eq!(out.len(), 16_000);
        for &s in &out[64..out.len() - 64] {
            assert!((s - 0.4).abs() < 1e-3, "DC drift: {s}");
        }
    }

    #[test]
    fn sinc_resampler_attenuates_aliasing_above_nyquist() {
        // 12 kHz sine at 48 kHz is above 16 kHz Nyquist (8 kHz) and must be attenuated.
        let n = 4800;
        let input: Vec<f32> = (0..n)
            .map(|i| (2.0 * std::f32::consts::PI * 12_000.0 * (i as f32 / 48_000.0)).sin())
            .collect();
        let out = resample_sinc(&input, 48_000, 16_000);
        let rms = (out[64..out.len() - 64].iter().map(|s| s * s).sum::<f32>()
            / (out.len() - 128) as f32)
            .sqrt();
        assert!(
            rms < 0.08,
            "Expected strong anti-aliasing attenuation, got rms={rms}"
        );
    }

    #[test]
    fn downmix_averages_stereo() {
        let stereo = vec![1.0f32, -1.0, 0.5, 0.5];
        let mono = downmix_to_mono(&stereo, 2);
        assert_eq!(mono, vec![0.0, 0.5]);
    }
}
