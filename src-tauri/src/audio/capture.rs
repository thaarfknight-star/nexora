//! Shared Windows WASAPI loopback audio capture hub.
//!
//! Design goals:
//! - Single shared loopback capture session feeding multiple consumers
//!   (Visualizer, and optionally Live Translation / Dubbing) so Nexora
//!   never opens duplicate captures of the same audio endpoint.
//! - Prefers Windows 10 2004+ process-exclusion loopback
//!   (`AudioClient::new_application_loopback_client(current_pid, false)`)
//!   so Nexora's own audio output never feeds back into the visualizer.
//!   Falls back automatically to default render endpoint loopback.
//! - Resilient against device switches, unplugged headphones, exclusive
//!   mode errors, and sample rate changes: reconnects cleanly with
//!   exponential backoff and never panics or blocks the UI thread.
//! - Silence detection reports an `idle` state when audio stays below
//!   the noise floor, keeping CPU usage near 0% when nothing is playing.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{mpsc, Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

/// Interleaved stereo `f32` PCM chunk broadcast to all active consumers.
#[derive(Debug, Clone)]
pub struct AudioChunk {
    /// Interleaved stereo samples `[L0, R0, L1, R1, ...]`.
    pub samples: Arc<Vec<f32>>,
    /// Sample rate in Hz (e.g. 48_000 or 44_100).
    pub sample_rate: u32,
    /// Number of channels (always normalized to 2 for consumers).
    pub channels: u16,
    /// True when the chunk's RMS is below the silence floor.
    pub is_silent: bool,
}

/// Snapshot of the capture hub's runtime status.
#[derive(Debug, Clone, serde::Serialize)]
pub struct CaptureStatus {
    pub running: bool,
    pub mode: String,
    pub sample_rate: u32,
    pub consumers: usize,
    pub silent: bool,
    pub last_error: Option<String>,
}

struct HubState {
    next_id: u64,
    subscribers: HashMap<u64, mpsc::SyncSender<AudioChunk>>,
    worker_running: bool,
    mode: String,
    sample_rate: u32,
    silent: bool,
    last_error: Option<String>,
}

struct AudioCaptureHub {
    state: Mutex<HubState>,
    stop_flag: Arc<AtomicBool>,
    generation: AtomicU64,
}

static HUB: OnceLock<AudioCaptureHub> = OnceLock::new();

fn hub() -> &'static AudioCaptureHub {
    HUB.get_or_init(|| AudioCaptureHub {
        state: Mutex::new(HubState {
            next_id: 1,
            subscribers: HashMap::new(),
            worker_running: false,
            mode: "idle".to_string(),
            sample_rate: 48_000,
            silent: true,
            last_error: None,
        }),
        stop_flag: Arc::new(AtomicBool::new(false)),
        generation: AtomicU64::new(0),
    })
}

/// Subscription handle; unsubscribes automatically on drop.
pub struct CaptureSubscription {
    id: u64,
    pub rx: mpsc::Receiver<AudioChunk>,
}

impl Drop for CaptureSubscription {
    fn drop(&mut self) {
        unsubscribe(self.id);
    }
}

/// Subscribe to the shared system loopback stream. Starts the background
/// WASAPI capture thread on the first subscriber.
pub fn subscribe() -> CaptureSubscription {
    let (tx, rx) = mpsc::sync_channel(8);
    let h = hub();
    let id = {
        let mut st = h.state.lock().unwrap_or_else(|e| e.into_inner());
        let id = st.next_id;
        st.next_id = st.next_id.wrapping_add(1).max(1);
        st.subscribers.insert(id, tx);
        if !st.worker_running {
            st.worker_running = true;
            h.stop_flag.store(false, Ordering::SeqCst);
            let gen = h.generation.fetch_add(1, Ordering::SeqCst) + 1;
            let stop = Arc::clone(&h.stop_flag);
            std::thread::Builder::new()
                .name("nexora-audio-capture".into())
                .spawn(move || capture_worker(stop, gen))
                .ok();
        }
        id
    };
    CaptureSubscription { id, rx }
}

fn unsubscribe(id: u64) {
    let h = hub();
    let mut st = h.state.lock().unwrap_or_else(|e| e.into_inner());
    st.subscribers.remove(&id);
    if st.subscribers.is_empty() {
        h.stop_flag.store(true, Ordering::SeqCst);
        st.worker_running = false;
        st.mode = "idle".to_string();
        st.silent = true;
    }
}

/// Force-stop the capture hub (called on app exit).
pub fn shutdown_hub() {
    let h = hub();
    h.stop_flag.store(true, Ordering::SeqCst);
    let mut st = h.state.lock().unwrap_or_else(|e| e.into_inner());
    st.subscribers.clear();
    st.worker_running = false;
    st.mode = "idle".to_string();
}

/// Current status of the shared loopback capture hub.
pub fn status() -> CaptureStatus {
    let st = hub().state.lock().unwrap_or_else(|e| e.into_inner());
    CaptureStatus {
        running: st.worker_running,
        mode: st.mode.clone(),
        sample_rate: st.sample_rate,
        consumers: st.subscribers.len(),
        silent: st.silent,
        last_error: st.last_error.clone(),
    }
}

fn broadcast_chunk(chunk: AudioChunk) {
    let h = hub();
    let mut st = h.state.lock().unwrap_or_else(|e| e.into_inner());
    st.sample_rate = chunk.sample_rate;
    st.silent = chunk.is_silent;
    st.subscribers
        .retain(|_, tx| match tx.try_send(chunk.clone()) {
            Ok(()) => true,
            // Consumer is temporarily behind — drop frame without disconnecting.
            Err(mpsc::TrySendError::Full(_)) => true,
            Err(mpsc::TrySendError::Disconnected(_)) => false,
        });
    if st.subscribers.is_empty() {
        h.stop_flag.store(true, Ordering::SeqCst);
        st.worker_running = false;
    }
}

fn set_status(mode: &str, sample_rate: u32, last_error: Option<String>) {
    let mut st = hub().state.lock().unwrap_or_else(|e| e.into_inner());
    st.mode = mode.to_string();
    st.sample_rate = sample_rate;
    st.last_error = last_error;
}

/// Compute RMS of interleaved stereo samples and check silence threshold.
pub fn chunk_is_silent(samples: &[f32]) -> bool {
    if samples.is_empty() {
        return true;
    }
    let sum_sq: f64 = samples.iter().map(|&s| (s as f64) * (s as f64)).sum();
    let rms = (sum_sq / samples.len() as f64).sqrt();
    rms < 1e-4
}

/// Convert raw WASAPI bytes (f32 or i16, 1..N channels) into interleaved stereo `f32`.
pub fn decode_pcm_to_stereo_f32(
    raw: &[u8],
    channels: u16,
    bits_per_sample: u16,
    is_float: bool,
    out: &mut Vec<f32>,
) {
    out.clear();
    let ch = channels.max(1) as usize;
    if is_float && bits_per_sample == 32 {
        let frame_bytes = ch * 4;
        let frames = raw.len() / frame_bytes;
        out.reserve(frames * 2);
        for f in 0..frames {
            let base = f * frame_bytes;
            let l = f32::from_le_bytes([raw[base], raw[base + 1], raw[base + 2], raw[base + 3]]);
            let r = if ch >= 2 {
                f32::from_le_bytes([raw[base + 4], raw[base + 5], raw[base + 6], raw[base + 7]])
            } else {
                l
            };
            out.push(if l.is_finite() {
                l.clamp(-1.0, 1.0)
            } else {
                0.0
            });
            out.push(if r.is_finite() {
                r.clamp(-1.0, 1.0)
            } else {
                0.0
            });
        }
    } else if bits_per_sample == 16 {
        let frame_bytes = ch * 2;
        let frames = raw.len() / frame_bytes;
        out.reserve(frames * 2);
        for f in 0..frames {
            let base = f * frame_bytes;
            let l = i16::from_le_bytes([raw[base], raw[base + 1]]) as f32 / 32768.0;
            let r = if ch >= 2 {
                i16::from_le_bytes([raw[base + 2], raw[base + 3]]) as f32 / 32768.0
            } else {
                l
            };
            out.push(l);
            out.push(r);
        }
    }
}

#[cfg(target_os = "windows")]
fn capture_worker(stop: Arc<AtomicBool>, gen: u64) {
    use wasapi::initialize_mta;

    let _ = initialize_mta();
    let mut backoff_ms = 250u64;

    while !stop.load(Ordering::Relaxed) && hub().generation.load(Ordering::Relaxed) == gen {
        match run_wasapi_session(&stop, gen) {
            Ok(()) => {
                backoff_ms = 250;
            }
            Err(err) => {
                tracing::warn!(target: "nexora::audio", error = %err, "WASAPI loopback session ended; retrying");
                crate::diagnostics::log("audio", &format!("loopback session retry: {err}"));
                set_status("reconnecting", 48_000, Some(err));
                let sleep_until = Instant::now() + Duration::from_millis(backoff_ms);
                while Instant::now() < sleep_until && !stop.load(Ordering::Relaxed) {
                    std::thread::sleep(Duration::from_millis(50));
                }
                backoff_ms = (backoff_ms * 2).min(4_000);
            }
        }
    }

    let mut st = hub().state.lock().unwrap_or_else(|e| e.into_inner());
    if hub().generation.load(Ordering::Relaxed) == gen {
        st.worker_running = false;
        st.mode = "idle".to_string();
    }
}

#[cfg(target_os = "windows")]
fn run_wasapi_session(stop: &Arc<AtomicBool>, gen: u64) -> Result<(), String> {
    use std::collections::VecDeque;
    use wasapi::{AudioClient, Direction, SampleType, StreamMode, WaveFormat};

    // 1. Prefer Windows 10 2004+ process-exclusion loopback (exclude Nexora's own PID tree)
    //    so Nexora's own audio can never feed back into the visualizer.
    let desired_format = WaveFormat::new(32, 32, SampleType::Float, 48_000, 2, None);

    let (audio_client, active_mode, sample_rate, channels, bits, is_float) =
        match AudioClient::new_application_loopback_client(std::process::id(), false) {
            Ok(mut client) => {
                let mode = StreamMode::EventsShared {
                    autoconvert: true,
                    buffer_duration_hns: 0,
                };
                match client.initialize_client(&desired_format, Direction::Capture, mode, None) {
                    Ok(()) => (
                        client,
                        "process-exclusion-loopback",
                        48_000u32,
                        2u16,
                        32u16,
                        true,
                    ),
                    Err(e) => {
                        tracing::info!(
                            target: "nexora::audio",
                            error = %e,
                            "Process-exclusion loopback init failed; falling back to default render endpoint"
                        );
                        open_default_render_loopback(&desired_format)?
                    }
                }
            }
            Err(e) => {
                tracing::info!(
                    target: "nexora::audio",
                    error = %e,
                    "Process-exclusion loopback unavailable; falling back to default render endpoint"
                );
                open_default_render_loopback(&desired_format)?
            }
        };

    let h_event = audio_client
        .set_get_eventhandle()
        .map_err(|e| format!("Failed to bind WASAPI event handle: {e}"))?;
    let capture_client = audio_client
        .get_audiocaptureclient()
        .map_err(|e| format!("Failed to get AudioCaptureClient: {e}"))?;
    audio_client
        .start_stream()
        .map_err(|e| format!("Failed to start WASAPI loopback stream: {e}"))?;

    set_status(active_mode, sample_rate, None);
    tracing::info!(
        target: "nexora::audio",
        mode = active_mode,
        sample_rate = sample_rate,
        channels = channels,
        "WASAPI loopback stream active"
    );

    let mut raw_buf: VecDeque<u8> = VecDeque::with_capacity(32_768);
    let mut pcm_scratch: Vec<f32> = Vec::with_capacity(4_096);
    let mut last_packet = Instant::now();
    let mut last_device_check = Instant::now();
    let initial_default_id = current_default_render_id();

    while !stop.load(Ordering::Relaxed) && hub().generation.load(Ordering::Relaxed) == gen {
        let _ = h_event.wait_for_event(25);

        // Periodically check whether Windows default render device changed (e.g. headphones plugged in)
        if active_mode == "endpoint-loopback"
            && last_device_check.elapsed() >= Duration::from_secs(2)
        {
            last_device_check = Instant::now();
            if current_default_render_id() != initial_default_id {
                let _ = audio_client.stop_stream();
                return Err("Default audio output device changed".to_string());
            }
        }

        let mut got_packet = false;
        loop {
            match capture_client.get_next_packet_size() {
                Ok(Some(frames)) if frames > 0 => {
                    raw_buf.clear();
                    if let Err(e) = capture_client.read_from_device_to_deque(&mut raw_buf) {
                        let _ = audio_client.stop_stream();
                        return Err(format!("WASAPI read error: {e}"));
                    }
                    if !raw_buf.is_empty() {
                        let contiguous: Vec<u8> = raw_buf.drain(..).collect();
                        decode_pcm_to_stereo_f32(
                            &contiguous,
                            channels,
                            bits,
                            is_float,
                            &mut pcm_scratch,
                        );
                        if !pcm_scratch.is_empty() {
                            let silent = chunk_is_silent(&pcm_scratch);
                            last_packet = Instant::now();
                            got_packet = true;
                            broadcast_chunk(AudioChunk {
                                samples: Arc::new(pcm_scratch.clone()),
                                sample_rate,
                                channels: 2,
                                is_silent: silent,
                            });
                        }
                    }
                }
                Ok(_) => break,
                Err(e) => {
                    let _ = audio_client.stop_stream();
                    return Err(format!("WASAPI packet query error: {e}"));
                }
            }
        }

        if !got_packet && last_packet.elapsed() >= Duration::from_millis(200) {
            last_packet = Instant::now();
            broadcast_chunk(AudioChunk {
                samples: Arc::new(vec![0.0f32; 512]),
                sample_rate,
                channels: 2,
                is_silent: true,
            });
        }
    }

    let _ = audio_client.stop_stream();
    Ok(())
}

#[cfg(target_os = "windows")]
fn open_default_render_loopback(
    desired_format: &wasapi::WaveFormat,
) -> Result<(wasapi::AudioClient, &'static str, u32, u16, u16, bool), String> {
    use wasapi::{DeviceEnumerator, Direction, StreamMode};
    let enumerator =
        DeviceEnumerator::new().map_err(|e| format!("DeviceEnumerator init failed: {e}"))?;
    let device = enumerator
        .get_default_device(Direction::Render)
        .map_err(|e| format!("No default render audio device: {e}"))?;
    let mut client = device
        .get_iaudioclient()
        .map_err(|e| format!("Failed to open AudioClient on default render device: {e}"))?;
    let (_def_time, min_time) = client.get_device_period().unwrap_or((100_000, 100_000));
    let mode = StreamMode::EventsShared {
        autoconvert: true,
        buffer_duration_hns: min_time,
    };
    client
        .initialize_client(desired_format, Direction::Capture, mode, None)
        .map_err(|e| format!("Failed to initialize endpoint loopback stream: {e}"))?;
    Ok((client, "endpoint-loopback", 48_000, 2, 32, true))
}

#[cfg(target_os = "windows")]
fn current_default_render_id() -> Option<String> {
    use wasapi::{DeviceEnumerator, Direction};
    DeviceEnumerator::new()
        .ok()?
        .get_default_device(Direction::Render)
        .ok()?
        .get_id()
        .ok()
}

#[cfg(not(target_os = "windows"))]
fn capture_worker(stop: Arc<AtomicBool>, gen: u64) {
    set_status("stub-non-windows", 48_000, None);
    while !stop.load(Ordering::Relaxed) && hub().generation.load(Ordering::Relaxed) == gen {
        broadcast_chunk(AudioChunk {
            samples: Arc::new(vec![0.0f32; 1024]),
            sample_rate: 48_000,
            channels: 2,
            is_silent: true,
        });
        std::thread::sleep(Duration::from_millis(33));
    }
    let mut st = hub().state.lock().unwrap_or_else(|e| e.into_inner());
    if hub().generation.load(Ordering::Relaxed) == gen {
        st.worker_running = false;
        st.mode = "idle".to_string();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_stereo_f32_and_clamps_non_finite() {
        let mut raw = Vec::new();
        for v in [0.5f32, -0.5f32, f32::NAN, 2.5f32] {
            raw.extend_from_slice(&v.to_le_bytes());
        }
        let mut out = Vec::new();
        decode_pcm_to_stereo_f32(&raw, 2, 32, true, &mut out);
        assert_eq!(out.len(), 4);
        assert!((out[0] - 0.5).abs() < 1e-6);
        assert!((out[1] + 0.5).abs() < 1e-6);
        assert_eq!(out[2], 0.0);
        assert_eq!(out[3], 1.0);
    }

    #[test]
    fn silence_detector_distinguishes_quiet_and_active() {
        assert!(chunk_is_silent(&[0.0; 128]));
        assert!(chunk_is_silent(&[1e-6; 128]));
        assert!(!chunk_is_silent(&[0.1; 128]));
    }
}
