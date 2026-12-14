//! **Nexora-Voice v1** — Offline Persian Live Dubbing Engine.
//!
//! Captures either **Full System Audio** (excluding Nexora's own process tree
//! via `PROCESS_LOOPBACK_MODE_EXCLUDE_TARGET_PROCESS_TREE` so dubbed output never
//! loops back) or a **Specific Window / Application** (`INCLUDE_TARGET_PROCESS_TREE`),
//! transcribes English speech via Whisper, translates to Persian via the active
//! Nexora translation provider (offline `Nexora-MT v4`, Gemini, Google Cloud, or
//! Google Free), synthesizes natural Persian speech with Piper ONNX neural voices
//! (`fa_IR-amir-medium` / `fa_IR-gyro-medium`), and smoothly ducks original audio
//! volume using Windows `ISimpleAudioVolume` while playing the dubbed voice.

use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter};

const CAPTURE_SAMPLE_RATE: usize = 16_000;
const MIN_DUB_PCM_BYTES: usize = 16_000; // 0.5 s at 16 kHz mono 16-bit
const MAX_DUB_PCM_BYTES: usize = 16_000 * 2 * 5; // 5 s phrase cap for responsive dubbing
const SILENCE_FINALIZE_MS: u64 = 520;
const MAX_TTS_QUEUE: usize = 2;

/// Official Piper Windows x64 release archive (`2023.11.14-2`, 22,477,236 bytes).
pub const PIPER_ARCHIVE_URL: &str =
    "https://github.com/rhasspy/piper/releases/download/2023.11.14-2/piper_windows_amd64.zip";
pub const PIPER_ARCHIVE_SHA256: &str =
    "f3c58906402b24f3a96d92145f58acba6d86c9b5db896d207f78dc80811efcea";

#[derive(Debug, Clone, Copy)]
pub struct NexoraVoiceSpec {
    pub id: &'static str,
    pub label: &'static str,
    pub onnx_filename: &'static str,
    pub json_filename: &'static str,
    pub onnx_url: &'static str,
    pub json_url: &'static str,
    pub onnx_sha256: &'static str,
    pub approx_mb: u32,
}

pub const PERSIAN_VOICES: &[NexoraVoiceSpec] = &[
    NexoraVoiceSpec {
        id: "fa_IR-amir-medium",
        label: "Amir (Persian Natural, 22 kHz)",
        onnx_filename: "fa_IR-amir-medium.onnx",
        json_filename: "fa_IR-amir-medium.onnx.json",
        onnx_url: "https://huggingface.co/rhasspy/piper-voices/resolve/main/fa/fa_IR/amir/medium/fa_IR-amir-medium.onnx?download=true",
        json_url: "https://huggingface.co/rhasspy/piper-voices/resolve/main/fa/fa_IR/amir/medium/fa_IR-amir-medium.onnx.json?download=true",
        onnx_sha256: "e8c2f4c8381bec787bec81cedf6d0b32ddeb5eaeb136cc1c554014614eefe443",
        approx_mb: 60,
    },
    NexoraVoiceSpec {
        id: "fa_IR-gyro-medium",
        label: "Gyro (Persian Expressive, 22 kHz)",
        onnx_filename: "fa_IR-gyro-medium.onnx",
        json_filename: "fa_IR-gyro-medium.onnx.json",
        onnx_url: "https://huggingface.co/rhasspy/piper-voices/resolve/main/fa/fa_IR/gyro/medium/fa_IR-gyro-medium.onnx?download=true",
        json_url: "https://huggingface.co/rhasspy/piper-voices/resolve/main/fa/fa_IR/gyro/medium/fa_IR-gyro-medium.onnx.json?download=true",
        onnx_sha256: "37dfae43c82ee38ca9e6aac4ffef76a74d6b282ccbc397b27761f35d355c99ba",
        approx_mb: 60,
    },
];

pub fn voice_spec(id: &str) -> &'static NexoraVoiceSpec {
    PERSIAN_VOICES
        .iter()
        .find(|v| v.id.eq_ignore_ascii_case(id.trim()))
        .unwrap_or(&PERSIAN_VOICES[0])
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpeakerGender {
    Male,
    Female,
    Unknown,
}

impl SpeakerGender {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Male => "male",
            Self::Female => "female",
            Self::Unknown => "unknown",
        }
    }
}

/// Music-resilient offline Male/Female speaker gender detector on 16 kHz mono 16-bit PCM.
pub fn detect_speaker_gender(pcm_bytes: &[u8], prev: SpeakerGender) -> SpeakerGender {
    let n_samples = pcm_bytes.len() / 2;
    if n_samples < 640 {
        return prev;
    }

    let mut x = Vec::with_capacity(n_samples);
    let mut hp_prev_in = 0.0f32;
    let mut hp_prev_out = 0.0f32;
    let mut lp_prev_out = 0.0f32;
    let hp_alpha = 0.958f32; // ~110 Hz high-pass at 16 kHz
    let lp_alpha = 0.57f32; // ~3.4 kHz low-pass at 16 kHz

    for chunk in pcm_bytes.as_chunks::<2>().0 {
        let s = i16::from_le_bytes([chunk[0], chunk[1]]) as f32 / 32768.0;
        let hp = hp_alpha * (hp_prev_out + s - hp_prev_in);
        hp_prev_in = s;
        hp_prev_out = hp;
        let lp = lp_prev_out + lp_alpha * (hp - lp_prev_out);
        lp_prev_out = lp;
        x.push(lp);
    }

    let sr = CAPTURE_SAMPLE_RATE as f32;
    let frame_len = 480usize;
    let hop = 240usize;
    let min_lag = 50usize;
    let max_lag = 200usize;
    let yin_thresh = 0.28f32;

    let mut f0_votes: Vec<f32> = Vec::new();
    let mut start = 0usize;
    let mut diff = vec![0.0f32; max_lag + 1];
    let mut cmndf = vec![0.0f32; max_lag + 1];

    while start + frame_len + max_lag <= x.len() {
        let frame = &x[start..start + frame_len];
        let energy: f32 = frame.iter().map(|v| v * v).sum::<f32>() / frame_len as f32;
        if energy.sqrt() < 0.012 {
            start += hop;
            continue;
        }

        diff[0] = 0.0;
        cmndf[0] = 1.0;
        let mut running_sum = 0.0f32;
        for tau in 1..=max_lag {
            let mut sum = 0.0f32;
            for j in 0..frame_len {
                let d = x[start + j] - x[start + j + tau];
                sum += d * d;
            }
            diff[tau] = sum;
            running_sum += sum;
            cmndf[tau] = if running_sum > 1e-9 {
                sum * (tau as f32) / running_sum
            } else {
                1.0
            };
        }

        let mut best_tau = 0usize;
        let mut best_val = 1.0f32;
        for tau in min_lag..max_lag {
            if cmndf[tau] < yin_thresh
                && cmndf[tau] <= cmndf[tau - 1]
                && cmndf[tau] <= cmndf[tau + 1]
            {
                best_tau = tau;
                best_val = cmndf[tau];
                break;
            }
            if cmndf[tau] < best_val {
                best_val = cmndf[tau];
                best_tau = tau;
            }
        }

        if best_tau >= min_lag && best_val < yin_thresh {
            f0_votes.push(sr / (best_tau as f32));
        }
        start += hop;
    }

    if f0_votes.len() < 3 {
        return prev;
    }
    f0_votes.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let median_f0 = f0_votes[f0_votes.len() / 2];

    if median_f0 >= 166.0 {
        SpeakerGender::Female
    } else if median_f0 <= 156.0 {
        SpeakerGender::Male
    } else if prev != SpeakerGender::Unknown {
        prev
    } else if median_f0 >= 161.0 {
        SpeakerGender::Female
    } else {
        SpeakerGender::Male
    }
}

/// Parsed PCM WAV payload ready for WASAPI playback or DSP processing.
#[derive(Debug, Clone)]
struct ParsedPcmWav {
    sample_rate: u32,
    channels: u16,
    bits_per_sample: u16,
    pcm: Vec<u8>,
}

/// Parses a standard PCM WAV file by scanning RIFF subchunks (`fmt ` and `data`).
fn parse_pcm_wav(bytes: &[u8]) -> Result<ParsedPcmWav, String> {
    if bytes.len() < 44 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
        return Err("Invalid PCM WAV header".to_string());
    }
    let mut sample_rate: Option<u32> = None;
    let mut channels: Option<u16> = None;
    let mut bits_per_sample: Option<u16> = None;
    let mut pcm: Option<Vec<u8>> = None;

    let mut pos = 12usize;
    while pos + 8 <= bytes.len() {
        let tag = &bytes[pos..pos + 4];
        let size = u32::from_le_bytes([
            bytes[pos + 4],
            bytes[pos + 5],
            bytes[pos + 6],
            bytes[pos + 7],
        ]) as usize;
        let data_start = pos + 8;
        let data_end = data_start.saturating_add(size).min(bytes.len());
        if tag == b"fmt " && data_end >= data_start + 16 {
            let audio_fmt = u16::from_le_bytes([bytes[data_start], bytes[data_start + 1]]);
            if audio_fmt != 1 {
                return Err(format!(
                    "Unsupported WAV audio format {audio_fmt} (expected PCM)"
                ));
            }
            channels = Some(u16::from_le_bytes([
                bytes[data_start + 2],
                bytes[data_start + 3],
            ]));
            sample_rate = Some(u32::from_le_bytes([
                bytes[data_start + 4],
                bytes[data_start + 5],
                bytes[data_start + 6],
                bytes[data_start + 7],
            ]));
            bits_per_sample = Some(u16::from_le_bytes([
                bytes[data_start + 14],
                bytes[data_start + 15],
            ]));
        } else if tag == b"data" {
            pcm = Some(bytes[data_start..data_end].to_vec());
        }
        // RIFF chunks are word-aligned (padded to even byte count).
        let step = size + (size & 1);
        pos = data_start.saturating_add(step);
    }

    let sample_rate = sample_rate.ok_or_else(|| "WAV missing fmt chunk".to_string())?;
    let channels = channels.ok_or_else(|| "WAV missing channel count".to_string())?;
    let bits_per_sample = bits_per_sample.ok_or_else(|| "WAV missing bit depth".to_string())?;
    let pcm = pcm.ok_or_else(|| "WAV missing data chunk".to_string())?;
    if sample_rate == 0 || channels == 0 || bits_per_sample == 0 {
        return Err("Invalid WAV stream parameters".to_string());
    }
    Ok(ParsedPcmWav {
        sample_rate,
        channels,
        bits_per_sample,
        pcm,
    })
}

/// Resamples 16-bit mono PCM in-place by `factor` while preserving the original
/// standard WAV sample rate (e.g. 22050 Hz) so Windows audio playback never fails
/// on non-standard header sample rates like 26460 Hz.
pub fn scale_wav_header_pitch(wav_path: &Path, factor: f32) -> Result<(), String> {
    let clamped = factor.clamp(0.65, 1.50);
    if (clamped - 1.0).abs() < 0.01 {
        return Ok(());
    }
    let bytes = fs::read(wav_path).map_err(|e| format!("Failed reading WAV: {e}"))?;
    let wav = parse_pcm_wav(&bytes)?;
    if wav.channels != 1 || wav.bits_per_sample != 16 {
        return Ok(());
    }
    let src_samples: Vec<f32> = wav
        .pcm
        .as_chunks::<2>()
        .0
        .iter()
        .map(|c| i16::from_le_bytes(*c) as f32)
        .collect();
    if src_samples.len() < 2 {
        return Ok(());
    }
    let out_len = ((src_samples.len() as f32) / clamped).round().max(1.0) as usize;
    let mut out_pcm = Vec::with_capacity(out_len * 2);
    for i in 0..out_len {
        let src_pos = (i as f32) * clamped;
        let idx = (src_pos as usize).min(src_samples.len() - 1);
        let next = (idx + 1).min(src_samples.len() - 1);
        let frac = (src_pos - idx as f32).clamp(0.0, 1.0);
        let val = src_samples[idx] + (src_samples[next] - src_samples[idx]) * frac;
        let q = val.round().clamp(i16::MIN as f32, i16::MAX as f32) as i16;
        out_pcm.extend_from_slice(&q.to_le_bytes());
    }
    write_pcm16_wav(wav_path, &out_pcm, wav.sample_rate)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VoiceCloneProfile {
    pub slot: String,
    pub target_f0_hz: f32,
    pub warmth_gain: f32,
    pub brightness_gain: f32,
    pub target_rms: f32,
}

fn clones_dir(app: &AppHandle) -> PathBuf {
    voice_dir(app).join("clones")
}

fn clone_profile_path(app: &AppHandle, slot: &str) -> PathBuf {
    let clean = if slot.eq_ignore_ascii_case("female") {
        "female"
    } else {
        "male"
    };
    clones_dir(app).join(format!("{clean}_profile.json"))
}

fn load_clone_profile(app: &AppHandle, slot: &str) -> Option<VoiceCloneProfile> {
    let raw = fs::read_to_string(clone_profile_path(app, slot)).ok()?;
    serde_json::from_str(&raw).ok()
}

/// Estimates median fundamental frequency (`F0`, Hz) on voiced frames using YIN.
pub fn estimate_median_f0_hz(pcm_bytes: &[u8]) -> Option<f32> {
    let n_samples = pcm_bytes.len() / 2;
    if n_samples < 640 {
        return None;
    }
    let mut x = Vec::with_capacity(n_samples);
    let mut hp_prev_in = 0.0f32;
    let mut hp_prev_out = 0.0f32;
    for chunk in pcm_bytes.as_chunks::<2>().0 {
        let s = i16::from_le_bytes(*chunk) as f32 / 32768.0;
        let hp = 0.958 * (hp_prev_out + s - hp_prev_in);
        hp_prev_in = s;
        hp_prev_out = hp;
        x.push(hp);
    }

    let sr = CAPTURE_SAMPLE_RATE as f32;
    let frame_len = 480usize;
    let hop = 240usize;
    let min_lag = 45usize;
    let max_lag = 210usize;
    let mut votes = Vec::new();
    let mut start = 0usize;
    let mut cmndf = vec![0.0f32; max_lag + 1];

    while start + frame_len + max_lag <= x.len() {
        let energy: f32 = x[start..start + frame_len]
            .iter()
            .map(|v| v * v)
            .sum::<f32>()
            / frame_len as f32;
        if energy.sqrt() < 0.012 {
            start += hop;
            continue;
        }
        cmndf[0] = 1.0;
        let mut rsum = 0.0f32;
        for tau in 1..=max_lag {
            let mut sum = 0.0f32;
            for j in 0..frame_len {
                let d = x[start + j] - x[start + j + tau];
                sum += d * d;
            }
            rsum += sum;
            cmndf[tau] = if rsum > 1e-9 {
                sum * (tau as f32) / rsum
            } else {
                1.0
            };
        }
        let mut best_tau = 0usize;
        let mut best_val = 1.0f32;
        for tau in min_lag..max_lag {
            if cmndf[tau] < 0.28 && cmndf[tau] <= cmndf[tau - 1] && cmndf[tau] <= cmndf[tau + 1] {
                best_tau = tau;
                best_val = cmndf[tau];
                break;
            }
            if cmndf[tau] < best_val {
                best_val = cmndf[tau];
                best_tau = tau;
            }
        }
        if best_tau >= min_lag && best_val < 0.28 {
            votes.push(sr / best_tau as f32);
        }
        start += hop;
    }
    if votes.len() < 3 {
        return None;
    }
    votes.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    Some(votes[votes.len() / 2])
}

/// Extracts an offline acoustic voice fingerprint (F0 pitch + warmth/brightness timbre + RMS).
pub fn extract_voice_profile(pcm_bytes: &[u8], slot: &str) -> Result<VoiceCloneProfile, String> {
    let clean_slot = if slot.eq_ignore_ascii_case("female") {
        "female"
    } else {
        "male"
    };
    if pcm_bytes.len() < 16_000 {
        return Err("Recording is too short — speak clearly for a few seconds.".to_string());
    }
    let default_f0 = if clean_slot == "female" { 205.0 } else { 120.0 };
    let target_f0_hz = estimate_median_f0_hz(pcm_bytes)
        .unwrap_or(default_f0)
        .clamp(80.0, 310.0);

    let mut low_e = 0.0f64;
    let mut high_e = 0.0f64;
    let mut total_e = 0.0f64;
    let mut lp = 0.0f32;
    let mut n = 0usize;
    for chunk in pcm_bytes.as_chunks::<2>().0 {
        let s = i16::from_le_bytes(*chunk) as f32 / 32768.0;
        lp += 0.16 * (s - lp);
        let hi = s - lp;
        low_e += (lp as f64) * (lp as f64);
        high_e += (hi as f64) * (hi as f64);
        total_e += (s as f64) * (s as f64);
        n += 1;
    }
    let rms = (total_e / n.max(1) as f64).sqrt() as f32;
    if rms < 0.006 {
        return Err("No clear speech detected in microphone recording.".to_string());
    }
    let ratio = ((low_e + 1e-9) / (high_e + 1e-9)).sqrt() as f32;
    let warmth_gain = (0.85 + (ratio * 0.25)).clamp(0.75, 1.35);
    let brightness_gain = (1.18 - (ratio * 0.18)).clamp(0.75, 1.35);

    Ok(VoiceCloneProfile {
        slot: clean_slot.to_string(),
        target_f0_hz,
        warmth_gain,
        brightness_gain,
        target_rms: rms.clamp(0.06, 0.22),
    })
}

/// Applies the cloned voice's warmth/brightness timbre EQ and loudness normalization.
pub fn apply_voice_clone_timbre(
    wav_path: &Path,
    profile: &VoiceCloneProfile,
) -> Result<(), String> {
    let bytes = fs::read(wav_path).map_err(|e| format!("Failed reading WAV: {e}"))?;
    if bytes.len() < 46 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
        return Err("Invalid PCM WAV file".to_string());
    }
    let mut samples: Vec<f32> = bytes[44..]
        .as_chunks::<2>()
        .0
        .iter()
        .map(|c| i16::from_le_bytes(*c) as f32 / 32768.0)
        .collect();
    if samples.is_empty() {
        return Ok(());
    }

    let mut lp = 0.0f32;
    let mut sum_sq = 0.0f64;
    for s in &mut samples {
        lp += 0.14 * (*s - lp);
        let hi = *s - lp;
        let shaped = lp * profile.warmth_gain + hi * profile.brightness_gain;
        *s = shaped;
        sum_sq += (shaped as f64) * (shaped as f64);
    }
    let cur_rms = (sum_sq / samples.len() as f64).sqrt() as f32;
    let norm_gain = if cur_rms > 0.005 {
        (profile.target_rms / cur_rms).clamp(0.65, 1.55)
    } else {
        1.0
    };

    let mut out_pcm = Vec::with_capacity(samples.len() * 2);
    for s in samples {
        let q = ((s * norm_gain).clamp(-0.98, 0.98) * 32767.0) as i16;
        out_pcm.extend_from_slice(&q.to_le_bytes());
    }
    let mut out_wav = bytes[..44].to_vec();
    out_wav.extend_from_slice(&out_pcm);
    let data_len = out_pcm.len() as u32;
    let riff_len = 36 + data_len;
    out_wav[4..8].copy_from_slice(&riff_len.to_le_bytes());
    out_wav[40..44].copy_from_slice(&data_len.to_le_bytes());
    fs::write(wav_path, out_wav).map_err(|e| format!("Failed writing cloned WAV: {e}"))
}

fn write_pcm16_wav(path: &Path, pcm: &[u8], sample_rate: u32) -> Result<(), String> {
    let data_len = pcm.len() as u32;
    let riff_len = 36 + data_len;
    let byte_rate = sample_rate * 2;
    let mut hdr = Vec::with_capacity(44 + pcm.len());
    hdr.extend_from_slice(b"RIFF");
    hdr.extend_from_slice(&riff_len.to_le_bytes());
    hdr.extend_from_slice(b"WAVEfmt ");
    hdr.extend_from_slice(&16u32.to_le_bytes());
    hdr.extend_from_slice(&1u16.to_le_bytes());
    hdr.extend_from_slice(&1u16.to_le_bytes());
    hdr.extend_from_slice(&sample_rate.to_le_bytes());
    hdr.extend_from_slice(&byte_rate.to_le_bytes());
    hdr.extend_from_slice(&2u16.to_le_bytes());
    hdr.extend_from_slice(&16u16.to_le_bytes());
    hdr.extend_from_slice(b"data");
    hdr.extend_from_slice(&data_len.to_le_bytes());
    hdr.extend_from_slice(pcm);
    fs::write(path, hdr).map_err(|e| format!("Failed writing WAV: {e}"))
}

#[cfg(windows)]
fn record_mic_pcm_blocking(duration_secs: u8) -> Result<Vec<u8>, String> {
    use wasapi::{initialize_mta, DeviceEnumerator, Direction, SampleType, StreamMode, WaveFormat};

    let _ = initialize_mta();
    let enumerator =
        DeviceEnumerator::new().map_err(|e| format!("WASAPI enumerator failed: {e}"))?;
    let device = enumerator
        .get_default_device(Direction::Capture)
        .map_err(|e| format!("No default microphone found: {e}"))?;
    let mut client = device
        .get_iaudioclient()
        .map_err(|e| format!("Failed opening microphone client: {e}"))?;
    let fmt = WaveFormat::new(16, 16, SampleType::Int, CAPTURE_SAMPLE_RATE, 1, None);
    let mode = StreamMode::EventsShared {
        autoconvert: true,
        buffer_duration_hns: 0,
    };
    client
        .initialize_client(&fmt, Direction::Capture, mode, None)
        .map_err(|e| format!("Failed initializing microphone stream: {e}"))?;
    let h_event = client
        .set_get_eventhandle()
        .map_err(|e| format!("Failed getting mic event handle: {e}"))?;
    let capture = client
        .get_audiocaptureclient()
        .map_err(|e| format!("Failed getting mic capture client: {e}"))?;
    client
        .start_stream()
        .map_err(|e| format!("Failed starting microphone recording: {e}"))?;

    let target_dur = Duration::from_secs(duration_secs.clamp(3, 12) as u64);
    let start = Instant::now();
    let mut out: Vec<u8> =
        Vec::with_capacity(CAPTURE_SAMPLE_RATE * 2 * (duration_secs as usize + 1));
    let mut pkt: VecDeque<u8> = VecDeque::with_capacity(8192);

    while start.elapsed() < target_dur {
        let _ = h_event.wait_for_event(50);
        loop {
            match capture.get_next_packet_size() {
                Ok(Some(frames)) if frames > 0 => {
                    pkt.clear();
                    if capture.read_from_device_to_deque(&mut pkt).is_err() {
                        break;
                    }
                    out.extend(pkt.drain(..));
                }
                _ => break,
            }
        }
    }
    let _ = client.stop_stream();
    Ok(out)
}

#[cfg(not(windows))]
fn record_mic_pcm_blocking(_duration_secs: u8) -> Result<Vec<u8>, String> {
    Err("Microphone voice cloning recording is only supported on Windows.".to_string())
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DubbingStatus {
    pub piper_installed: bool,
    pub voice_installed: bool,
    pub installed_voices: Vec<String>,
    pub ready: bool,
    pub downloading: bool,
    pub running: bool,
    pub voice_id: String,
    pub capture_mode: String,
    pub target_pid: Option<u32>,
    pub target_app_name: Option<String>,
    pub duck_percent: u8,
    pub speech_rate_pct: u16,
    pub auto_gender_voice: bool,
    pub female_voice_id: String,
    pub last_detected_gender: String,
    pub male_clone_f0_hz: Option<f32>,
    pub female_clone_f0_hz: Option<f32>,
    pub last_spoken_fa: String,
    pub last_error: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct DubbingProgressPayload {
    pub percent: u8,
    pub stage: String,
}

#[derive(Debug, Clone)]
struct DubbingPrefs {
    voice_id: String,
    capture_mode: String,
    target_pid: Option<u32>,
    target_app_name: Option<String>,
    duck_percent: u8,
    speech_rate_pct: u16,
    auto_gender_voice: bool,
    female_voice_id: String,
    last_detected_gender: String,
    last_spoken_fa: String,
    last_error: Option<String>,
}

impl Default for DubbingPrefs {
    fn default() -> Self {
        Self {
            voice_id: PERSIAN_VOICES[0].id.to_string(),
            capture_mode: "system".to_string(),
            target_pid: None,
            target_app_name: None,
            duck_percent: 25,
            speech_rate_pct: 105,
            auto_gender_voice: true,
            female_voice_id: "auto_female".to_string(),
            last_detected_gender: "unknown".to_string(),
            last_spoken_fa: String::new(),
            last_error: None,
        }
    }
}

static DUB_RUNNING: AtomicBool = AtomicBool::new(false);
static DUB_DOWNLOADING: AtomicBool = AtomicBool::new(false);
static DUB_PREFS: std::sync::LazyLock<Mutex<DubbingPrefs>> =
    std::sync::LazyLock::new(|| Mutex::new(DubbingPrefs::default()));

fn voice_dir(app: &AppHandle) -> PathBuf {
    crate::translator::engine_dir(app).join("voice")
}

fn find_piper_binary(dir: &Path) -> Option<PathBuf> {
    for rel in ["piper.exe", "piper/piper.exe", "piper", "piper/piper"] {
        let p = dir.join(rel);
        if p.is_file() {
            return Some(p);
        }
    }
    None
}

/// Resolves the requested voice ID to an installed Piper voice spec.
/// For voice clone slots (`clone_male` / `clone_female`) or when the requested
/// voice isn't installed, falls back to the first installed Persian voice.
fn resolve_installed_voice_spec(
    dir: &Path,
    requested_id: &str,
) -> Option<&'static NexoraVoiceSpec> {
    if !requested_id.eq_ignore_ascii_case("clone_male")
        && !requested_id.eq_ignore_ascii_case("clone_female")
    {
        let exact = voice_spec(requested_id);
        if dir.join(exact.onnx_filename).is_file() && dir.join(exact.json_filename).is_file() {
            return Some(exact);
        }
    }
    PERSIAN_VOICES
        .iter()
        .find(|v| dir.join(v.onnx_filename).is_file() && dir.join(v.json_filename).is_file())
}

/// Finds the active Whisper GGML model, falling back to any installed model in
/// `WHISPER_MODELS` if `preferred` isn't on disk yet.
fn find_installed_whisper_model(wdir: &Path, preferred: &str) -> Option<PathBuf> {
    let pref = wdir.join(preferred);
    if pref.is_file() {
        return Some(pref);
    }
    for m in crate::translator::WHISPER_MODELS {
        let cand = wdir.join(m.filename);
        if cand.is_file() {
            return Some(cand);
        }
    }
    None
}

fn set_dubbing_error(app: &AppHandle, err: String) {
    {
        let mut prefs = DUB_PREFS.lock().unwrap_or_else(|e| e.into_inner());
        prefs.last_error = Some(err);
    }
    emit_status_changed(app, &build_status(app));
}

fn build_status(app: &AppHandle) -> DubbingStatus {
    let dir = voice_dir(app);
    let prefs = DUB_PREFS.lock().unwrap_or_else(|e| e.into_inner()).clone();
    let spec = voice_spec(&prefs.voice_id);
    let piper_installed = find_piper_binary(&dir).is_some();
    let installed_voices: Vec<String> = PERSIAN_VOICES
        .iter()
        .filter(|v| dir.join(v.onnx_filename).is_file() && dir.join(v.json_filename).is_file())
        .map(|v| v.id.to_string())
        .collect();
    let voice_installed = installed_voices.iter().any(|id| id == spec.id);
    let any_voice_installed = !installed_voices.is_empty();
    let whisper_ready = {
        let t_dir = crate::translator::engine_dir(app);
        let settings = crate::settings::load(app);
        crate::translator::find_whisper_binary(&t_dir).is_some()
            && find_installed_whisper_model(&t_dir, &settings.whisper_model).is_some()
    };
    DubbingStatus {
        piper_installed,
        voice_installed,
        installed_voices,
        ready: piper_installed && any_voice_installed && whisper_ready,
        downloading: DUB_DOWNLOADING.load(Ordering::SeqCst),
        running: DUB_RUNNING.load(Ordering::SeqCst),
        voice_id: spec.id.to_string(),
        capture_mode: prefs.capture_mode,
        target_pid: prefs.target_pid,
        target_app_name: prefs.target_app_name,
        duck_percent: prefs.duck_percent,
        speech_rate_pct: prefs.speech_rate_pct,
        auto_gender_voice: prefs.auto_gender_voice,
        female_voice_id: prefs.female_voice_id,
        last_detected_gender: prefs.last_detected_gender,
        male_clone_f0_hz: load_clone_profile(app, "male").map(|p| p.target_f0_hz),
        female_clone_f0_hz: load_clone_profile(app, "female").map(|p| p.target_f0_hz),
        last_spoken_fa: prefs.last_spoken_fa,
        last_error: prefs.last_error,
    }
}

fn emit_status_changed(app: &AppHandle, st: &DubbingStatus) {
    let _ = app.emit("dubbing-status-changed", st);
}

/// Normalizes Persian text before Piper phonemization so Arabic variants and
/// noisy characters never degrade speech quality.
pub fn prepare_persian_tts_text(raw: &str) -> String {
    crate::persian_g2p::enhance_persian_for_tts(raw)
}

/// Converts UI speech rate percentage (70..=150) to Piper's `--length_scale`
/// (inverse of speed: 100% -> 1.0, 125% -> 0.8).
pub fn speech_rate_to_length_scale(speech_rate_pct: u16) -> f32 {
    let clamped = speech_rate_pct.clamp(70, 150) as f32;
    100.0 / clamped
}

/// Strips multi-codepoint keys (e.g. `"aɪ"`, `"eɪ"`, `"oʊ"`) from Piper's
/// `phoneme_id_map` in `.onnx.json`. The Windows `piper.exe` (2023.11.14-2)
/// binary expects single-codepoint keys (`char32_t`) and aborts with
/// `"aɪ" is not a single codepoint` on `fa_IR-amir-medium.onnx.json` unless
/// these unused English diphthong entries are removed.
pub fn sanitize_piper_voice_json(json_path: &Path) -> Result<usize, String> {
    let raw = fs::read_to_string(json_path)
        .map_err(|e| format!("Failed reading voice config {}: {e}", json_path.display()))?;
    let mut val: serde_json::Value =
        serde_json::from_str(&raw).map_err(|e| format!("Invalid voice config JSON: {e}"))?;
    let mut removed = 0usize;
    if let Some(map) = val
        .get_mut("phoneme_id_map")
        .and_then(|v| v.as_object_mut())
    {
        let bad_keys: Vec<String> = map
            .keys()
            .filter(|k| k.chars().count() > 1)
            .cloned()
            .collect();
        removed = bad_keys.len();
        for k in bad_keys {
            map.remove(&k);
        }
    }
    if removed > 0 {
        let updated = serde_json::to_string_pretty(&val)
            .map_err(|e| format!("Failed serializing sanitized voice config: {e}"))?;
        fs::write(json_path, updated)
            .map_err(|e| format!("Failed writing sanitized voice config: {e}"))?;
    }
    Ok(removed)
}

fn synthesize_piper_wav(
    piper_bin: &Path,
    onnx_path: &Path,
    json_path: &Path,
    text: &str,
    out_wav: &Path,
    speech_rate_pct: u16,
) -> Result<(), String> {
    let _ = sanitize_piper_voice_json(json_path);
    let clean = prepare_persian_tts_text(text);
    if clean.is_empty() {
        return Err("Empty Persian text".to_string());
    }
    let scale = format!("{:.3}", speech_rate_to_length_scale(speech_rate_pct));
    let mut cmd = Command::new(piper_bin);
    if let Some(piper_dir) = piper_bin.parent() {
        cmd.current_dir(piper_dir);
        let espeak_dir = piper_dir.join("espeak-ng-data");
        if espeak_dir.is_dir() {
            cmd.arg("--espeak_data").arg(espeak_dir);
        }
    }
    cmd.arg("--model")
        .arg(onnx_path)
        .arg("--config")
        .arg(json_path)
        .arg("--output_file")
        .arg(out_wav)
        .arg("--length_scale")
        .arg(&scale)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped());

    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }

    let mut child = cmd
        .spawn()
        .map_err(|e| format!("Failed launching Piper TTS: {e}"))?;
    if let Some(mut stdin) = child.stdin.take() {
        stdin
            .write_all(clean.as_bytes())
            .and_then(|_| stdin.write_all(b"\n"))
            .map_err(|e| format!("Failed writing text to Piper: {e}"))?;
    }
    let output = child
        .wait_with_output()
        .map_err(|e| format!("Piper wait failed: {e}"))?;
    if !output.status.success() {
        let err = String::from_utf8_lossy(&output.stderr);
        return Err(format!(
            "Piper exited with {}: {}",
            output.status,
            err.trim()
        ));
    }
    if !out_wav.is_file() {
        return Err("Piper did not produce output WAV".to_string());
    }
    Ok(())
}

#[cfg(windows)]
mod win_audio {
    use std::path::Path;
    use windows::core::{Interface, PCWSTR};
    use windows::Win32::Media::Audio::{
        eMultimedia, eRender, IAudioSessionControl2, IAudioSessionManager2, IMMDeviceEnumerator,
        ISimpleAudioVolume, MMDeviceEnumerator, PlaySoundW, SND_FILENAME, SND_NODEFAULT, SND_SYNC,
    };
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CLSCTX_ALL, COINIT_MULTITHREADED,
    };

    struct SavedSession {
        vol: ISimpleAudioVolume,
        prev_level: f32,
    }

    pub struct AudioDucker {
        saved: Vec<SavedSession>,
    }

    impl AudioDucker {
        pub fn engage(target_pid: Option<u32>, duck_percent: u8) -> Self {
            if duck_percent >= 100 {
                return Self { saved: Vec::new() };
            }
            let ratio = (duck_percent as f32 / 100.0).clamp(0.05, 1.0);
            let self_pid = std::process::id();
            let mut saved = Vec::new();

            unsafe {
                let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
                let Ok(enumr): Result<IMMDeviceEnumerator, _> =
                    CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)
                else {
                    return Self { saved };
                };
                let Ok(device) = enumr.GetDefaultAudioEndpoint(eRender, eMultimedia) else {
                    return Self { saved };
                };
                let Ok(mgr) = device.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None) else {
                    return Self { saved };
                };
                let Ok(sessions) = mgr.GetSessionEnumerator() else {
                    return Self { saved };
                };
                let count = sessions.GetCount().unwrap_or(0);
                for i in 0..count {
                    let Ok(ctrl) = sessions.GetSession(i) else {
                        continue;
                    };
                    let Ok(ctrl2) = ctrl.cast::<IAudioSessionControl2>() else {
                        continue;
                    };
                    let pid = ctrl2.GetProcessId().unwrap_or(0);
                    if pid == 0 || pid == self_pid {
                        continue;
                    }
                    if target_pid.is_some_and(|wanted| pid != wanted) {
                        continue;
                    }
                    let Ok(vol) = ctrl.cast::<ISimpleAudioVolume>() else {
                        continue;
                    };
                    if let Ok(prev_level) = vol.GetMasterVolume() {
                        let new_level = (prev_level * ratio).clamp(0.02, prev_level.max(0.02));
                        if vol.SetMasterVolume(new_level, std::ptr::null()).is_ok() {
                            saved.push(SavedSession { vol, prev_level });
                        }
                    }
                }
            }
            Self { saved }
        }

        pub fn restore(&mut self) {
            for s in self.saved.drain(..) {
                unsafe {
                    let _ = s.vol.SetMasterVolume(s.prev_level, std::ptr::null());
                }
            }
        }
    }

    impl Drop for AudioDucker {
        fn drop(&mut self) {
            self.restore();
        }
    }

    fn play_wav_wasapi(wav_path: &Path) -> Result<(), String> {
        use wasapi::{
            initialize_mta, DeviceEnumerator, Direction, SampleType, StreamMode, WaveFormat,
        };

        let bytes = std::fs::read(wav_path).map_err(|e| format!("Failed reading WAV: {e}"))?;
        let wav = super::parse_pcm_wav(&bytes)?;
        if wav.pcm.is_empty() {
            return Ok(());
        }

        let _ = initialize_mta();
        let enumerator =
            DeviceEnumerator::new().map_err(|e| format!("WASAPI enumerator error: {e}"))?;
        let device = enumerator
            .get_default_device(Direction::Render)
            .map_err(|e| format!("No default playback device: {e}"))?;
        let mut audio_client = device
            .get_iaudioclient()
            .map_err(|e| format!("Failed opening playback audio client: {e}"))?;

        let desired_format = WaveFormat::new(
            wav.bits_per_sample as usize,
            wav.bits_per_sample as usize,
            SampleType::Int,
            wav.sample_rate as usize,
            wav.channels as usize,
            None,
        );
        let (def_time, _min_time) = audio_client
            .get_device_period()
            .unwrap_or((100_000, 100_000));
        let mode = StreamMode::EventsShared {
            autoconvert: true,
            buffer_duration_hns: def_time,
        };
        audio_client
            .initialize_client(&desired_format, Direction::Render, mode, None)
            .map_err(|e| format!("Failed initializing WASAPI playback stream: {e}"))?;

        let h_event = audio_client
            .set_get_eventhandle()
            .map_err(|e| format!("Failed getting WASAPI playback event handle: {e}"))?;
        let render_client = audio_client
            .get_audiorenderclient()
            .map_err(|e| format!("Failed getting WASAPI render client: {e}"))?;

        let block_align = (wav.channels as usize) * ((wav.bits_per_sample as usize) / 8);
        if block_align == 0 {
            return Err("Invalid WAV block align".to_string());
        }
        let mut offset = 0usize;
        let total = (wav.pcm.len() / block_align) * block_align;

        let initial_frames = audio_client
            .get_available_space_in_frames()
            .map_err(|e| format!("WASAPI buffer query failed: {e}"))?
            as usize;
        if initial_frames > 0 {
            let chunk_bytes = initial_frames * block_align;
            let mut buf = vec![0u8; chunk_bytes];
            let copy_len = (total - offset).min(chunk_bytes);
            buf[..copy_len].copy_from_slice(&wav.pcm[offset..offset + copy_len]);
            offset += copy_len;
            render_client
                .write_to_device(&buf, None)
                .map_err(|e| format!("WASAPI initial write failed: {e}"))?;
        }

        audio_client
            .start_stream()
            .map_err(|e| format!("Failed starting WASAPI playback stream: {e}"))?;

        let mut trailing_flushes = 0u8;
        while trailing_flushes < 2 {
            if h_event.wait_for_event(1000).is_err() {
                break;
            }
            let avail = audio_client.get_available_space_in_frames().unwrap_or(0) as usize;
            if avail == 0 {
                continue;
            }
            let chunk_bytes = avail * block_align;
            let mut buf = vec![0u8; chunk_bytes];
            if offset < total {
                let copy_len = (total - offset).min(chunk_bytes);
                buf[..copy_len].copy_from_slice(&wav.pcm[offset..offset + copy_len]);
                offset += copy_len;
            } else {
                trailing_flushes += 1;
            }
            if render_client.write_to_device(&buf, None).is_err() {
                break;
            }
        }

        let _ = audio_client.stop_stream();
        Ok(())
    }

    pub fn play_wav_blocking(wav_path: &Path) -> Result<(), String> {
        match play_wav_wasapi(wav_path) {
            Ok(()) => Ok(()),
            Err(wasapi_err) => {
                let mut wide: Vec<u16> = wav_path
                    .as_os_str()
                    .to_string_lossy()
                    .encode_utf16()
                    .collect();
                wide.push(0);
                let ok = unsafe {
                    PlaySoundW(
                        PCWSTR(wide.as_ptr()),
                        None,
                        SND_FILENAME | SND_SYNC | SND_NODEFAULT,
                    )
                };
                if ok.as_bool() {
                    Ok(())
                } else {
                    Err(format!(
                        "Audio playback failed (WASAPI: {wasapi_err}; PlaySoundW returned false)"
                    ))
                }
            }
        }
    }
}

#[cfg(not(windows))]
mod win_audio {
    use std::path::Path;
    pub struct AudioDucker;
    impl AudioDucker {
        pub fn engage(_target_pid: Option<u32>, _duck_percent: u8) -> Self {
            Self
        }
    }
    pub fn play_wav_blocking(_wav_path: &Path) -> Result<(), String> {
        Err("Live dubbing audio playback is only supported on Windows".to_string())
    }
}

#[cfg(windows)]
#[allow(clippy::too_many_arguments)]
fn run_dubbing_pipeline(
    app: AppHandle,
    whisper_dir: PathBuf,
    whisper_model_path: PathBuf,
    voice_onnx: PathBuf,
    voice_json: PathBuf,
    piper_bin: PathBuf,
    capture_mode: String,
    target_pid: Option<u32>,
    duck_percent: u8,
    speech_rate_pct: u16,
    auto_gender_voice: bool,
    female_voice_id: String,
    provider_id: crate::translate_provider::TranslateProviderId,
) -> Result<(), String> {
    use wasapi::{
        initialize_mta, AudioClient, DeviceEnumerator, Direction, SampleType, StreamMode,
        WaveFormat,
    };

    let _ = initialize_mta();
    let desired_format = WaveFormat::new(16, 16, SampleType::Int, CAPTURE_SAMPLE_RATE, 1, None);
    let audio_client = if capture_mode == "app" {
        let pid = target_pid.ok_or_else(|| "No target application selected".to_string())?;
        let mut client = AudioClient::new_application_loopback_client(pid, true)
            .map_err(|e| format!("Failed attaching loopback to PID {pid}: {e}"))?;
        let mode = StreamMode::EventsShared {
            autoconvert: true,
            buffer_duration_hns: 0,
        };
        client
            .initialize_client(&desired_format, Direction::Capture, mode, None)
            .map_err(|e| format!("Failed initializing app loopback: {e}"))?;
        client
    } else {
        // Prefer excluding Nexora's own process tree so dubbed Persian output never
        // loops back into Whisper; fall back to default render loopback on older Windows 10.
        let excl_res = AudioClient::new_application_loopback_client(std::process::id(), false)
            .and_then(|mut client| {
                let mode = StreamMode::EventsShared {
                    autoconvert: true,
                    buffer_duration_hns: 0,
                };
                client.initialize_client(&desired_format, Direction::Capture, mode, None)?;
                Ok(client)
            });
        match excl_res {
            Ok(client) => client,
            Err(_) => {
                let enumerator = DeviceEnumerator::new()
                    .map_err(|e| format!("Failed creating WASAPI enumerator: {e}"))?;
                let device = enumerator
                    .get_default_device(Direction::Render)
                    .map_err(|e| format!("Failed getting default render device: {e}"))?;
                let mut client = device
                    .get_iaudioclient()
                    .map_err(|e| format!("Failed opening render audio client: {e}"))?;
                let (_def_time, min_time) =
                    client.get_device_period().unwrap_or((100_000, 100_000));
                let mode = StreamMode::EventsShared {
                    autoconvert: true,
                    buffer_duration_hns: min_time,
                };
                client
                    .initialize_client(&desired_format, Direction::Capture, mode, None)
                    .map_err(|e| format!("Failed initializing fallback system loopback: {e}"))?;
                client
            }
        }
    };

    let h_event = audio_client
        .set_get_eventhandle()
        .map_err(|e| format!("Failed acquiring WASAPI event handle: {e}"))?;
    let capture_client = audio_client
        .get_audiocaptureclient()
        .map_err(|e| format!("Failed acquiring capture client: {e}"))?;
    audio_client
        .start_stream()
        .map_err(|e| format!("Failed starting WASAPI capture stream: {e}"))?;

    type PhraseSlot = Arc<(Mutex<(Option<Vec<u8>>, bool)>, Condvar)>;
    type TtsQueue = Arc<(Mutex<(VecDeque<(String, SpeakerGender)>, bool)>, Condvar)>;
    let phrase_slot: PhraseSlot = Arc::new((Mutex::new((None, false)), Condvar::new()));
    let tts_queue: TtsQueue = Arc::new((
        Mutex::new((VecDeque::with_capacity(MAX_TTS_QUEUE + 1), false)),
        Condvar::new(),
    ));

    // Thread 1: Playback + Audio Ducking worker
    let tts_rx = Arc::clone(&tts_queue);
    let app_tts = app.clone();
    let voice_dir_path = voice_dir(&app);
    let playback_handle = std::thread::spawn(move || {
        let (lock, cvar) = &*tts_rx;
        let mut slot_idx: usize = 0;
        loop {
            let text = {
                let mut guard = lock.lock().unwrap_or_else(|e| e.into_inner());
                while guard.0.is_empty() && !guard.1 && DUB_RUNNING.load(Ordering::SeqCst) {
                    guard = cvar.wait(guard).unwrap_or_else(|e| e.into_inner());
                }
                if guard.1 || !DUB_RUNNING.load(Ordering::SeqCst) {
                    break;
                }
                guard.0.pop_front()
            };
            let Some((fa_text, gender)) = text else {
                continue;
            };
            let wav_out = voice_dir_path.join(format!("_nexora_dub_out_{}.wav", slot_idx % 2));
            slot_idx = slot_idx.wrapping_add(1);
            let use_female_profile = auto_gender_voice && gender == SpeakerGender::Female;
            let clone_prof: Option<VoiceCloneProfile> =
                if use_female_profile && female_voice_id == "clone_female" {
                    load_clone_profile(&app_tts, "female")
                } else if !use_female_profile {
                    let prefs_vid = DUB_PREFS
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .voice_id
                        .clone();
                    if prefs_vid == "clone_male" {
                        load_clone_profile(&app_tts, "male")
                    } else {
                        None
                    }
                } else {
                    None
                };

            let (sel_onnx, sel_json, eff_rate, pitch_factor) = if let Some(ref prof) = clone_prof {
                let pf = (prof.target_f0_hz / 124.0).clamp(0.78, 1.38);
                let comp_rate = ((speech_rate_pct as f32) / pf).round().clamp(70.0, 150.0) as u16;
                (voice_onnx.clone(), voice_json.clone(), comp_rate, Some(pf))
            } else if use_female_profile {
                if female_voice_id != "auto_female" && female_voice_id != "clone_female" {
                    let fspec = voice_spec(&female_voice_id);
                    let fonnx = voice_dir_path.join(fspec.onnx_filename);
                    let fjson = voice_dir_path.join(fspec.json_filename);
                    if fonnx.is_file() && fjson.is_file() {
                        (fonnx, fjson, speech_rate_pct, None)
                    } else {
                        let slow_rate =
                            ((speech_rate_pct as f32) / 1.18).round().clamp(70.0, 150.0) as u16;
                        (
                            voice_onnx.clone(),
                            voice_json.clone(),
                            slow_rate,
                            Some(1.20),
                        )
                    }
                } else {
                    let slow_rate =
                        ((speech_rate_pct as f32) / 1.18).round().clamp(70.0, 150.0) as u16;
                    (
                        voice_onnx.clone(),
                        voice_json.clone(),
                        slow_rate,
                        Some(1.20),
                    )
                }
            } else {
                (
                    voice_onnx.clone(),
                    voice_json.clone(),
                    speech_rate_pct,
                    None,
                )
            };

            let synth_res = synthesize_piper_wav(
                &piper_bin, &sel_onnx, &sel_json, &fa_text, &wav_out, eff_rate,
            )
            .and_then(|()| {
                if let Some(pf) = pitch_factor {
                    scale_wav_header_pitch(&wav_out, pf)?;
                }
                if let Some(ref prof) = clone_prof {
                    apply_voice_clone_timbre(&wav_out, prof)?;
                }
                Ok(())
            });
            match synth_res {
                Ok(()) if DUB_RUNNING.load(Ordering::SeqCst) => {
                    {
                        let mut prefs = DUB_PREFS.lock().unwrap_or_else(|e| e.into_inner());
                        prefs.last_spoken_fa = fa_text.clone();
                        prefs.last_detected_gender = gender.as_str().to_string();
                        prefs.last_error = None;
                    }
                    emit_status_changed(&app_tts, &build_status(&app_tts));
                    let duck_pid = if capture_mode == "app" {
                        target_pid
                    } else {
                        None
                    };
                    let _ducker = win_audio::AudioDucker::engage(duck_pid, duck_percent);
                    if let Err(err) = win_audio::play_wav_blocking(&wav_out) {
                        let mut prefs = DUB_PREFS.lock().unwrap_or_else(|e| e.into_inner());
                        prefs.last_error = Some(err);
                        drop(prefs);
                        emit_status_changed(&app_tts, &build_status(&app_tts));
                    }
                }
                Ok(()) => {}
                Err(err) => {
                    let mut prefs = DUB_PREFS.lock().unwrap_or_else(|e| e.into_inner());
                    prefs.last_error = Some(err);
                    drop(prefs);
                    emit_status_changed(&app_tts, &build_status(&app_tts));
                }
            }
        }
    });

    // Thread 2: Whisper + Translation worker (phrase-level for natural dubbing prosody)
    let phrase_rx = Arc::clone(&phrase_slot);
    let tts_tx = Arc::clone(&tts_queue);
    let server_bin = crate::translator::find_whisper_server(&whisper_dir);
    let cli_bin = crate::translator::find_whisper_binary(&whisper_dir)
        .ok_or_else(|| "Whisper CLI binary missing".to_string())?;
    let wav_in = voice_dir(&app).join("_nexora_dub_in.wav");
    let app_stt = app.clone();
    let stt_handle = std::thread::spawn(move || {
        let threads = std::thread::available_parallelism()
            .map(|n| n.get().clamp(2, 6))
            .unwrap_or(4);
        let server = server_bin.as_deref().and_then(|sb| {
            crate::translator::ResidentWhisperServer::start(sb, &whisper_model_path, "en", threads)
        });
        let api_key = if provider_id.requires_api_key() {
            crate::translate_secrets::get_api_key(provider_id)
        } else {
            None
        };
        let local_model_path =
            whisper_dir.join(crate::translate_provider::LOCAL_TRANSLATE_MODEL_FILENAME);
        let mut rolling_ctx: VecDeque<String> = VecDeque::with_capacity(4);
        let mut last_gender = SpeakerGender::Male;

        let (lock, cvar) = &*phrase_rx;
        loop {
            let pcm_opt = {
                let mut guard = lock.lock().unwrap_or_else(|e| e.into_inner());
                while guard.0.is_none() && !guard.1 && DUB_RUNNING.load(Ordering::SeqCst) {
                    guard = cvar.wait(guard).unwrap_or_else(|e| e.into_inner());
                }
                if guard.1 || !DUB_RUNNING.load(Ordering::SeqCst) {
                    break;
                }
                guard.0.take()
            };
            let Some(pcm_bytes) = pcm_opt else {
                continue;
            };
            let detected_gender = if auto_gender_voice {
                let g = detect_speaker_gender(&pcm_bytes, last_gender);
                last_gender = g;
                g
            } else {
                SpeakerGender::Male
            };
            let text_opt = server
                .as_ref()
                .and_then(|srv| srv.transcribe_pcm(&pcm_bytes))
                .or_else(|| {
                    crate::translator::transcribe_cli_fallback(
                        &cli_bin,
                        &whisper_model_path,
                        &wav_in,
                        &pcm_bytes,
                        "en",
                        threads,
                    )
                });
            let Some(en_text) = text_opt else {
                continue;
            };
            let en_trim = en_text.trim();
            if en_trim.is_empty() {
                continue;
            }
            let fa_text = if provider_id == crate::translate_provider::TranslateProviderId::None {
                en_trim.to_string()
            } else {
                let ctx_vec: Vec<String> = rolling_ctx.iter().cloned().collect();
                let primary_res = crate::translator::translate_with_provider(
                    provider_id,
                    api_key.as_deref(),
                    Some(local_model_path.as_path()),
                    en_trim,
                    "en",
                    "fa",
                    &ctx_vec,
                );
                let final_res = match primary_res {
                    Ok(tr) if !tr.trim().is_empty() => Ok(tr),
                    Err(primary_err)
                        if provider_id
                            != crate::translate_provider::TranslateProviderId::GoogleFree =>
                    {
                        match crate::translator::translate_with_provider(
                            crate::translate_provider::TranslateProviderId::GoogleFree,
                            None,
                            None,
                            en_trim,
                            "en",
                            "fa",
                            &ctx_vec,
                        ) {
                            Ok(tr) if !tr.trim().is_empty() => Ok(tr),
                            _ => Err(primary_err),
                        }
                    }
                    other => other,
                };
                match final_res {
                    Ok(tr) if !tr.trim().is_empty() => {
                        if rolling_ctx.len() >= 3 {
                            rolling_ctx.pop_front();
                        }
                        rolling_ctx.push_back(en_trim.to_string());
                        tr
                    }
                    Err(err) => {
                        set_dubbing_error(&app_stt, format!("Translation failed: {err:?}"));
                        continue;
                    }
                    Ok(_) => continue,
                }
            };

            let (qlock, qcvar) = &*tts_tx;
            let mut qg = qlock.lock().unwrap_or_else(|e| e.into_inner());
            while qg.0.len() >= MAX_TTS_QUEUE {
                qg.0.pop_front();
            }
            qg.0.push_back((fa_text, detected_gender));
            qcvar.notify_one();
        }
    });

    // Producer loop: phrase-buffered capture with AdaptiveVadGate
    let mut rolling_pcm: VecDeque<u8> = VecDeque::with_capacity(MAX_DUB_PCM_BYTES + 16_384);
    let mut packet_buf: VecDeque<u8> = VecDeque::with_capacity(8_192);
    let mut vad = crate::translator::AdaptiveVadGate::new();
    let mut in_speech = false;
    let mut last_voice_at: Option<Instant> = None;

    while DUB_RUNNING.load(Ordering::SeqCst) {
        let _ = h_event.wait_for_event(30);
        loop {
            match capture_client.get_next_packet_size() {
                Ok(Some(frames)) if frames > 0 => {
                    packet_buf.clear();
                    if capture_client
                        .read_from_device_to_deque(&mut packet_buf)
                        .is_err()
                    {
                        break;
                    }
                    if packet_buf.is_empty() {
                        break;
                    }
                    let slice: Vec<u8> = packet_buf.drain(..).collect();
                    let voiced = vad.is_voiced(&slice);
                    let now = Instant::now();
                    if voiced {
                        in_speech = true;
                        last_voice_at = Some(now);
                        rolling_pcm.extend(slice);
                    } else if in_speech {
                        rolling_pcm.extend(slice);
                    }
                }
                _ => break,
            }
        }
        if !DUB_RUNNING.load(Ordering::SeqCst) {
            break;
        }
        if in_speech {
            let silence_ms = last_voice_at
                .map(|t| Instant::now().duration_since(t).as_millis() as u64)
                .unwrap_or(0);
            if silence_ms >= SILENCE_FINALIZE_MS || rolling_pcm.len() >= MAX_DUB_PCM_BYTES {
                if rolling_pcm.len() >= MIN_DUB_PCM_BYTES {
                    let pcm: Vec<u8> = rolling_pcm.iter().copied().collect();
                    if crate::translator::has_audible_speech(&pcm) {
                        let (plock, pcvar) = &*phrase_slot;
                        let mut pg = plock.lock().unwrap_or_else(|e| e.into_inner());
                        pg.0 = Some(pcm);
                        pcvar.notify_one();
                    }
                }
                rolling_pcm.clear();
                vad.reset();
                in_speech = false;
                last_voice_at = None;
            }
        }
    }

    {
        let (plock, pcvar) = &*phrase_slot;
        plock.lock().unwrap_or_else(|e| e.into_inner()).1 = true;
        pcvar.notify_all();
    }
    {
        let (qlock, qcvar) = &*tts_queue;
        qlock.lock().unwrap_or_else(|e| e.into_inner()).1 = true;
        qcvar.notify_all();
    }
    let _ = audio_client.stop_stream();
    let _ = stt_handle.join();
    let _ = playback_handle.join();
    Ok(())
}

#[tauri::command]
pub fn get_dubbing_status(app: AppHandle) -> DubbingStatus {
    build_status(&app)
}

#[tauri::command]
pub async fn download_dubbing_engine(
    window: tauri::Window,
    app: AppHandle,
    voice_id: Option<String>,
) -> Result<DubbingStatus, String> {
    if !crate::ipc::is_privileged_window(window.label()) {
        return Err("Unauthorized window".to_string());
    }
    if DUB_DOWNLOADING
        .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
        .is_err()
    {
        return Ok(build_status(&app));
    }

    let selected = voice_id.unwrap_or_else(|| {
        DUB_PREFS
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .voice_id
            .clone()
    });
    let spec = voice_spec(&selected);
    {
        let mut prefs = DUB_PREFS.lock().unwrap_or_else(|e| e.into_inner());
        prefs.voice_id = spec.id.to_string();
        prefs.last_error = None;
    }

    let app_clone = app.clone();
    let res = tauri::async_runtime::spawn_blocking(move || -> Result<(), String> {
        let dir = voice_dir(&app_clone);
        fs::create_dir_all(&dir).map_err(|e| format!("Failed creating voice dir: {e}"))?;

        let client = reqwest::blocking::Client::builder()
            .connect_timeout(Duration::from_secs(15))
            .timeout(Duration::from_secs(600))
            .user_agent("Nexora/0.2")
            .build()
            .map_err(|e| format!("HTTP client error: {e}"))?;

        if find_piper_binary(&dir).is_none() {
            let zip_part = dir.join("piper_windows_amd64.zip.part");
            let zip_path = dir.join("piper_windows_amd64.zip");
            crate::translator::download_file_streaming_event(
                &client,
                PIPER_ARCHIVE_URL,
                &zip_part,
                5,
                40,
                "Downloading Piper TTS engine (~22 MB)...",
                "dubbing-download-progress",
                &app_clone,
            )?;
            crate::translator::verify_file_sha256(&zip_part, PIPER_ARCHIVE_SHA256)?;
            fs::rename(&zip_part, &zip_path)
                .map_err(|e| format!("Failed finalizing Piper archive: {e}"))?;

            let file = fs::File::open(&zip_path)
                .map_err(|e| format!("Failed opening Piper archive: {e}"))?;
            let mut archive =
                zip::ZipArchive::new(file).map_err(|e| format!("Invalid Piper ZIP: {e}"))?;
            for i in 0..archive.len() {
                let mut entry = archive
                    .by_index(i)
                    .map_err(|e| format!("ZIP entry error: {e}"))?;
                let Some(rel) = entry.enclosed_name() else {
                    continue;
                };
                let dest = dir.join(rel);
                if entry.is_dir() {
                    let _ = fs::create_dir_all(&dest);
                } else {
                    if let Some(parent) = dest.parent() {
                        let _ = fs::create_dir_all(parent);
                    }
                    let mut out = fs::File::create(&dest)
                        .map_err(|e| format!("Failed extracting Piper file: {e}"))?;
                    std::io::copy(&mut entry, &mut out)
                        .map_err(|e| format!("Failed copying Piper file: {e}"))?;
                }
            }
            let _ = fs::remove_file(&zip_path);
        }

        let onnx_dest = dir.join(spec.onnx_filename);
        let json_dest = dir.join(spec.json_filename);
        if !onnx_dest.is_file() {
            let part = dir.join(format!("{}.part", spec.onnx_filename));
            crate::translator::download_file_streaming_event(
                &client,
                spec.onnx_url,
                &part,
                45,
                92,
                &format!(
                    "Downloading Persian voice {} (~{} MB)...",
                    spec.id, spec.approx_mb
                ),
                "dubbing-download-progress",
                &app_clone,
            )?;
            crate::translator::verify_file_sha256(&part, spec.onnx_sha256)?;
            fs::rename(&part, &onnx_dest)
                .map_err(|e| format!("Failed finalizing voice ONNX: {e}"))?;
        }
        if !json_dest.is_file() {
            let part = dir.join(format!("{}.part", spec.json_filename));
            crate::translator::download_file_streaming_event(
                &client,
                spec.json_url,
                &part,
                92,
                99,
                "Downloading voice config...",
                "dubbing-download-progress",
                &app_clone,
            )?;
            fs::rename(&part, &json_dest)
                .map_err(|e| format!("Failed finalizing voice config: {e}"))?;
        }
        let _ = sanitize_piper_voice_json(&json_dest);
        let _ = app_clone.emit(
            "dubbing-download-progress",
            DubbingProgressPayload {
                percent: 100,
                stage: "Nexora-Voice v1 ready".to_string(),
            },
        );
        Ok(())
    })
    .await
    .map_err(|e| e.to_string())?;

    DUB_DOWNLOADING.store(false, Ordering::SeqCst);
    {
        let mut prefs = DUB_PREFS.lock().unwrap_or_else(|e| e.into_inner());
        prefs.last_error = res.as_ref().err().cloned();
    }
    let st = build_status(&app);
    emit_status_changed(&app, &st);
    res?;
    Ok(st)
}

#[tauri::command]
pub fn remove_dubbing_engine(
    window: tauri::Window,
    app: AppHandle,
) -> Result<DubbingStatus, String> {
    if !crate::ipc::is_privileged_window(window.label()) {
        return Err("Unauthorized window".to_string());
    }
    DUB_RUNNING.store(false, Ordering::SeqCst);
    let dir = voice_dir(&app);
    if dir.exists() {
        let _ = fs::remove_dir_all(&dir);
    }
    let st = build_status(&app);
    emit_status_changed(&app, &st);
    Ok(st)
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub fn start_live_dubbing(
    window: tauri::Window,
    app: AppHandle,
    capture_mode: Option<String>,
    target_pid: Option<u32>,
    target_app_name: Option<String>,
    voice_id: Option<String>,
    duck_percent: Option<u8>,
    speech_rate_pct: Option<u16>,
    auto_gender_voice: Option<bool>,
    female_voice_id: Option<String>,
    translate_provider: Option<String>,
) -> Result<DubbingStatus, String> {
    if !crate::ipc::is_privileged_window(window.label()) {
        return Err("Unauthorized window".to_string());
    }
    if DUB_RUNNING
        .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
        .is_err()
    {
        return Ok(build_status(&app));
    }

    let mode = capture_mode
        .unwrap_or_else(|| "system".to_string())
        .to_ascii_lowercase();
    let req_vid = voice_id.as_deref().unwrap_or("fa_IR-amir-medium");
    let duck = duck_percent.unwrap_or(25).clamp(5, 100);
    let rate = speech_rate_pct.unwrap_or(105).clamp(70, 150);
    let auto_gender = auto_gender_voice.unwrap_or(true);
    let fem_voice = female_voice_id.unwrap_or_else(|| "auto_female".to_string());

    let vdir = voice_dir(&app);
    let Some(piper_bin) = find_piper_binary(&vdir) else {
        DUB_RUNNING.store(false, Ordering::SeqCst);
        let msg = "Nexora-Voice engine is not downloaded yet.".to_string();
        set_dubbing_error(&app, msg.clone());
        return Err(msg);
    };
    let Some(spec) = resolve_installed_voice_spec(&vdir, req_vid) else {
        DUB_RUNNING.store(false, Ordering::SeqCst);
        let msg = "Selected Persian voice model is not downloaded yet.".to_string();
        set_dubbing_error(&app, msg.clone());
        return Err(msg);
    };
    let voice_onnx = vdir.join(spec.onnx_filename);
    let voice_json = vdir.join(spec.json_filename);

    let wdir = crate::translator::engine_dir(&app);
    if crate::translator::find_whisper_binary(&wdir).is_none() {
        DUB_RUNNING.store(false, Ordering::SeqCst);
        let msg =
            "Whisper speech engine is required for live dubbing. Download it in Engines first."
                .to_string();
        set_dubbing_error(&app, msg.clone());
        return Err(msg);
    }
    let settings = crate::settings::load(&app);
    let Some(wmodel) = find_installed_whisper_model(&wdir, &settings.whisper_model) else {
        DUB_RUNNING.store(false, Ordering::SeqCst);
        let msg =
            "Whisper speech model is required for live dubbing. Download it in Engines first."
                .to_string();
        set_dubbing_error(&app, msg.clone());
        return Err(msg);
    };

    let prov_str = translate_provider.unwrap_or_else(|| settings.translate_provider.clone());
    let parsed_prov = crate::translate_provider::TranslateProviderId::parse_id(&prov_str);
    let local_mt = wdir.join(crate::translate_provider::LOCAL_TRANSLATE_MODEL_FILENAME);
    let prov_id = match parsed_prov {
        crate::translate_provider::TranslateProviderId::None => {
            if local_mt.is_file() {
                crate::translate_provider::TranslateProviderId::Local
            } else {
                crate::translate_provider::TranslateProviderId::GoogleFree
            }
        }
        crate::translate_provider::TranslateProviderId::Local if !local_mt.is_file() => {
            crate::translate_provider::TranslateProviderId::GoogleFree
        }
        other => other,
    };

    {
        let mut prefs = DUB_PREFS.lock().unwrap_or_else(|e| e.into_inner());
        prefs.voice_id = if voice_id.as_deref() == Some("clone_male") {
            "clone_male".to_string()
        } else {
            spec.id.to_string()
        };
        prefs.capture_mode = mode.clone();
        prefs.target_pid = target_pid;
        prefs.target_app_name = target_app_name;
        prefs.duck_percent = duck;
        prefs.speech_rate_pct = rate;
        prefs.auto_gender_voice = auto_gender;
        prefs.female_voice_id = fem_voice.clone();
        prefs.last_detected_gender = "unknown".to_string();
        prefs.last_error = None;
    }

    let app_clone = app.clone();
    std::thread::spawn(move || {
        #[cfg(windows)]
        let res = run_dubbing_pipeline(
            app_clone.clone(),
            wdir,
            wmodel,
            voice_onnx,
            voice_json,
            piper_bin,
            mode,
            target_pid,
            duck,
            rate,
            auto_gender,
            fem_voice,
            prov_id,
        );
        #[cfg(not(windows))]
        let res: Result<(), String> = {
            let _ = (
                wdir,
                wmodel,
                voice_onnx,
                voice_json,
                piper_bin,
                mode,
                target_pid,
                duck,
                rate,
                auto_gender,
                fem_voice,
                prov_id,
            );
            Err("Live dubbing is supported on Windows 10/11 only.".to_string())
        };

        DUB_RUNNING.store(false, Ordering::SeqCst);
        if let Err(err) = res {
            let mut prefs = DUB_PREFS.lock().unwrap_or_else(|e| e.into_inner());
            prefs.last_error = Some(err);
        }
        emit_status_changed(&app_clone, &build_status(&app_clone));
    });

    let st = build_status(&app);
    emit_status_changed(&app, &st);
    Ok(st)
}

#[tauri::command]
pub fn stop_live_dubbing(window: tauri::Window, app: AppHandle) -> Result<DubbingStatus, String> {
    if !crate::ipc::is_privileged_window(window.label()) {
        return Err("Unauthorized window".to_string());
    }
    DUB_RUNNING.store(false, Ordering::SeqCst);
    let st = build_status(&app);
    emit_status_changed(&app, &st);
    Ok(st)
}

#[tauri::command]
pub async fn test_dubbing_voice(
    window: tauri::Window,
    app: AppHandle,
    text: Option<String>,
    voice_id: Option<String>,
    speech_rate_pct: Option<u16>,
) -> Result<String, String> {
    if !crate::ipc::is_privileged_window(window.label()) {
        return Err("Unauthorized window".to_string());
    }
    let sample =
        text.unwrap_or_else(|| "سلام! موتور دوبله هوشمند نوکسورا آماده به کار است.".to_string());
    let req_vid = voice_id.as_deref().unwrap_or("fa_IR-amir-medium");
    let clone_prof = if req_vid == "clone_male" {
        load_clone_profile(&app, "male")
    } else if req_vid == "clone_female" {
        load_clone_profile(&app, "female")
    } else {
        None
    };
    let rate = speech_rate_pct.unwrap_or(105);
    let vdir = voice_dir(&app);
    let Some(piper_bin) = find_piper_binary(&vdir) else {
        let msg = "Nexora-Voice engine is not downloaded yet.".to_string();
        set_dubbing_error(&app, msg.clone());
        return Err(msg);
    };
    let Some(spec) = resolve_installed_voice_spec(&vdir, req_vid) else {
        let msg = "Selected Persian voice model is not downloaded yet.".to_string();
        set_dubbing_error(&app, msg.clone());
        return Err(msg);
    };
    let onnx = vdir.join(spec.onnx_filename);
    let json = vdir.join(spec.json_filename);
    let wav = vdir.join("_nexora_dub_test.wav");

    let res = tauri::async_runtime::spawn_blocking(move || -> Result<String, String> {
        let (eff_rate, pitch_opt) = if let Some(ref prof) = clone_prof {
            let pf = (prof.target_f0_hz / 124.0).clamp(0.78, 1.38);
            (
                ((rate as f32) / pf).round().clamp(70.0, 150.0) as u16,
                Some(pf),
            )
        } else {
            (rate, None)
        };
        synthesize_piper_wav(&piper_bin, &onnx, &json, &sample, &wav, eff_rate)?;
        if let Some(pf) = pitch_opt {
            scale_wav_header_pitch(&wav, pf)?;
        }
        if let Some(ref prof) = clone_prof {
            apply_voice_clone_timbre(&wav, prof)?;
        }
        win_audio::play_wav_blocking(&wav)?;
        Ok(prepare_persian_tts_text(&sample))
    })
    .await
    .map_err(|e| e.to_string())?;

    match &res {
        Ok(_) => {
            let mut prefs = DUB_PREFS.lock().unwrap_or_else(|e| e.into_inner());
            prefs.last_error = None;
            drop(prefs);
            emit_status_changed(&app, &build_status(&app));
        }
        Err(err) => {
            set_dubbing_error(&app, err.clone());
        }
    }
    res
}

#[tauri::command]
pub async fn record_voice_clone_sample(
    window: tauri::Window,
    app: AppHandle,
    slot: String,
    duration_secs: Option<u8>,
) -> Result<DubbingStatus, String> {
    if !crate::ipc::is_privileged_window(window.label()) {
        return Err("Unauthorized window".to_string());
    }
    let clean_slot = if slot.eq_ignore_ascii_case("female") {
        "female".to_string()
    } else {
        "male".to_string()
    };
    let secs = duration_secs.unwrap_or(6).clamp(3, 12);
    let cdir = clones_dir(&app);
    let ref_wav = cdir.join(format!("{clean_slot}_ref.wav"));
    let prof_path = clone_profile_path(&app, &clean_slot);
    let slot_bg = clean_slot.clone();

    let res = tauri::async_runtime::spawn_blocking(move || -> Result<VoiceCloneProfile, String> {
        fs::create_dir_all(&cdir).map_err(|e| format!("Failed creating clones dir: {e}"))?;
        let pcm = record_mic_pcm_blocking(secs)?;
        let profile = extract_voice_profile(&pcm, &slot_bg)?;
        write_pcm16_wav(&ref_wav, &pcm, CAPTURE_SAMPLE_RATE as u32)?;
        let json = serde_json::to_string_pretty(&profile)
            .map_err(|e| format!("Failed serializing voice clone profile: {e}"))?;
        fs::write(&prof_path, json).map_err(|e| format!("Failed saving voice profile: {e}"))?;
        Ok(profile)
    })
    .await
    .map_err(|e| e.to_string())?;

    if let Err(ref err) = res {
        let mut prefs = DUB_PREFS.lock().unwrap_or_else(|e| e.into_inner());
        prefs.last_error = Some(err.clone());
    } else {
        let mut prefs = DUB_PREFS.lock().unwrap_or_else(|e| e.into_inner());
        prefs.last_error = None;
    }
    res?;
    let st = build_status(&app);
    emit_status_changed(&app, &st);
    Ok(st)
}

#[tauri::command]
pub fn delete_voice_clone_sample(
    window: tauri::Window,
    app: AppHandle,
    slot: String,
) -> Result<DubbingStatus, String> {
    if !crate::ipc::is_privileged_window(window.label()) {
        return Err("Unauthorized window".to_string());
    }
    let clean_slot = if slot.eq_ignore_ascii_case("female") {
        "female"
    } else {
        "male"
    };
    let _ = fs::remove_file(clone_profile_path(&app, clean_slot));
    let _ = fs::remove_file(clones_dir(&app).join(format!("{clean_slot}_ref.wav")));
    let st = build_status(&app);
    emit_status_changed(&app, &st);
    Ok(st)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn persian_tts_text_normalizes_arabic_chars_and_adds_period() {
        let out = prepare_persian_tts_text("  سلام علي، حالت چطوره\u{200b}  ");
        assert_eq!(out, "سلام علی، حالت چطوره.");
    }

    #[test]
    fn speech_rate_maps_to_inverse_length_scale() {
        assert!((speech_rate_to_length_scale(100) - 1.0).abs() < 1e-4);
        assert!(speech_rate_to_length_scale(125) < 0.85);
        assert!(speech_rate_to_length_scale(50) <= 1.45);
    }

    #[test]
    fn voice_spec_falls_back_to_amir() {
        assert_eq!(voice_spec("fa_IR-gyro-medium").id, "fa_IR-gyro-medium");
        assert_eq!(voice_spec("unknown").id, "fa_IR-amir-medium");
    }

    #[test]
    fn sanitize_piper_voice_json_strips_multi_codepoint_keys() {
        let dir = std::env::temp_dir().join("nexora_piper_sanitize_test");
        let _ = fs::create_dir_all(&dir);
        let path = dir.join("test.onnx.json");
        fs::write(
            &path,
            r#"{"phoneme_id_map":{"a":[14],"aɪ":[161],"eɪ":[164],"ʃ":[39]}}"#,
        )
        .expect("write");
        let removed = sanitize_piper_voice_json(&path).expect("sanitize");
        assert_eq!(removed, 2);
        let after = fs::read_to_string(&path).expect("read");
        assert!(!after.contains("aɪ"));
        assert!(!after.contains("eɪ"));
        assert!(after.contains("ʃ"));
        let _ = fs::remove_dir_all(&dir);
    }

    fn synth_tone_pcm16(freq_hz: f32, bass_hz: Option<f32>, secs: f32) -> Vec<u8> {
        let n = (CAPTURE_SAMPLE_RATE as f32 * secs) as usize;
        let mut out = Vec::with_capacity(n * 2);
        for i in 0..n {
            let t = i as f32 / CAPTURE_SAMPLE_RATE as f32;
            let mut s = 0.45 * (2.0 * std::f32::consts::PI * freq_hz * t).sin()
                + 0.20 * (2.0 * std::f32::consts::PI * freq_hz * 2.0 * t).sin();
            if let Some(bhz) = bass_hz {
                s += 0.25 * (2.0 * std::f32::consts::PI * bhz * t).sin();
            }
            let q = (s.clamp(-0.98, 0.98) * 32767.0) as i16;
            out.extend_from_slice(&q.to_le_bytes());
        }
        out
    }

    #[test]
    fn detect_gender_identifies_male_even_with_bass_music() {
        let pcm = synth_tone_pcm16(120.0, Some(50.0), 0.6);
        assert_eq!(
            detect_speaker_gender(&pcm, SpeakerGender::Unknown),
            SpeakerGender::Male
        );
    }

    #[test]
    fn detect_gender_identifies_female_voice() {
        let pcm = synth_tone_pcm16(220.0, Some(55.0), 0.6);
        assert_eq!(
            detect_speaker_gender(&pcm, SpeakerGender::Male),
            SpeakerGender::Female
        );
    }

    #[test]
    fn detect_gender_silence_preserves_previous() {
        let pcm = vec![0u8; 16000];
        assert_eq!(
            detect_speaker_gender(&pcm, SpeakerGender::Female),
            SpeakerGender::Female
        );
    }

    #[test]
    fn extract_voice_profile_captures_pitch_and_timbre() {
        let male_pcm = synth_tone_pcm16(115.0, None, 1.2);
        let mp = extract_voice_profile(&male_pcm, "male").expect("male profile");
        assert_eq!(mp.slot, "male");
        assert!(mp.target_f0_hz > 100.0 && mp.target_f0_hz < 135.0);

        let female_pcm = synth_tone_pcm16(215.0, None, 1.2);
        let fp = extract_voice_profile(&female_pcm, "female").expect("female profile");
        assert_eq!(fp.slot, "female");
        assert!(fp.target_f0_hz > 195.0 && fp.target_f0_hz < 235.0);
    }

    #[test]
    fn scale_wav_header_pitch_preserves_standard_sample_rate() {
        let dir = std::env::temp_dir().join("nexora_wav_pitch_test");
        let _ = fs::create_dir_all(&dir);
        let path = dir.join("pitch.wav");
        let pcm = synth_tone_pcm16(120.0, None, 0.25);
        write_pcm16_wav(&path, &pcm, 22_050).expect("write wav");
        scale_wav_header_pitch(&path, 1.20).expect("pitch shift");
        let raw = fs::read(&path).expect("read wav");
        let parsed = parse_pcm_wav(&raw).expect("parse wav");
        assert_eq!(parsed.sample_rate, 22_050);
        assert_eq!(parsed.channels, 1);
        assert_eq!(parsed.bits_per_sample, 16);
        assert!(parsed.pcm.len() < pcm.len());
        let _ = fs::remove_dir_all(&dir);
    }
}
