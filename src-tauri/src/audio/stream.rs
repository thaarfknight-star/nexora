//! Adaptive-FPS visualizer frame streamer over Tauri `Channel<Vec<f32>>`.
//!
//! Keeps idle CPU/GPU near 0%: when `active` is false or `target_fps == 0`,
//! the stream unsubscribes from the shared WASAPI loopback hub completely.
//! When active, a single background thread reads stereo chunks from the hub,
//! runs `DspProcessor`, and sends reusable typed `Vec<f32>` frames at the
//! configured FPS (30 compact / 60 expanded / 0 hidden).

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use serde::Serialize;
use tauri::ipc::Channel;

use super::capture::{self, CaptureStatus};
use super::dsp::{DspConfig, DspProcessor};

#[derive(Debug, Clone, Serialize)]
pub struct VisualizerRuntimeStatus {
    pub streaming: bool,
    pub target_fps: u32,
    pub capture: CaptureStatus,
    pub config: DspConfig,
}

struct StreamControl {
    running: AtomicBool,
    target_fps: AtomicU32,
    config: Mutex<DspConfig>,
    config_dirty: AtomicBool,
    generation: AtomicU32,
}

static CTRL: OnceLock<Arc<StreamControl>> = OnceLock::new();

fn ctrl() -> &'static Arc<StreamControl> {
    CTRL.get_or_init(|| {
        Arc::new(StreamControl {
            running: AtomicBool::new(false),
            target_fps: AtomicU32::new(30),
            config: Mutex::new(DspConfig::default()),
            config_dirty: AtomicBool::new(false),
            generation: AtomicU32::new(0),
        })
    })
}

/// Start (or restart) streaming typed visualizer frames to the given Tauri Channel.
pub fn start_stream(channel: Channel<Vec<f32>>, config: DspConfig, target_fps: u32) {
    let c = Arc::clone(ctrl());
    let clamped_fps = target_fps.clamp(0, 60);
    {
        let mut guard = c.config.lock().unwrap_or_else(|e| e.into_inner());
        *guard = config.normalized();
    }
    c.target_fps.store(clamped_fps, Ordering::SeqCst);
    c.config_dirty.store(false, Ordering::SeqCst);

    if clamped_fps == 0 {
        c.running.store(false, Ordering::SeqCst);
        c.generation.fetch_add(1, Ordering::SeqCst);
        return;
    }

    c.running.store(true, Ordering::SeqCst);
    let gen = c.generation.fetch_add(1, Ordering::SeqCst).wrapping_add(1);

    std::thread::Builder::new()
        .name("nexora-vis-stream".into())
        .spawn(move || stream_loop(c, channel, gen))
        .ok();
}

/// Update DSP parameters (band count, sensitivity, smoothing, A-weighting) live.
pub fn update_config(config: DspConfig) {
    let c = ctrl();
    let mut guard = c.config.lock().unwrap_or_else(|e| e.into_inner());
    *guard = config.normalized();
    c.config_dirty.store(true, Ordering::SeqCst);
}

/// Adjust target FPS dynamically (e.g. 30 compact, 60 expanded, 0 hidden).
pub fn set_target_fps(target_fps: u32) {
    let c = ctrl();
    let fps = target_fps.clamp(0, 60);
    c.target_fps.store(fps, Ordering::SeqCst);
    if fps == 0 {
        stop_stream();
    }
}

/// Stop streaming immediately and release the capture subscription.
pub fn stop_stream() {
    let c = ctrl();
    c.running.store(false, Ordering::SeqCst);
    c.generation.fetch_add(1, Ordering::SeqCst);
}

pub fn status() -> VisualizerRuntimeStatus {
    let c = ctrl();
    let cfg = c.config.lock().unwrap_or_else(|e| e.into_inner()).clone();
    VisualizerRuntimeStatus {
        streaming: c.running.load(Ordering::Relaxed),
        target_fps: c.target_fps.load(Ordering::Relaxed),
        capture: capture::status(),
        config: cfg,
    }
}

fn stream_loop(c: Arc<StreamControl>, channel: Channel<Vec<f32>>, gen: u32) {
    let sub = capture::subscribe();
    let initial_cfg = c.config.lock().unwrap_or_else(|e| e.into_inner()).clone();
    let mut dsp = DspProcessor::new(initial_cfg);
    let mut frame_buf: Vec<f32> = Vec::with_capacity(16 + 96 * 2 + 256);
    let mut last_send = Instant::now();

    tracing::info!(target: "nexora::audio", gen = gen, "Visualizer channel stream started");

    while c.running.load(Ordering::Relaxed) && c.generation.load(Ordering::Relaxed) == gen {
        let fps = c.target_fps.load(Ordering::Relaxed);
        if fps == 0 {
            break;
        }
        let interval = Duration::from_micros(1_000_000 / fps.max(1) as u64);

        if c.config_dirty.swap(false, Ordering::AcqRel) {
            let new_cfg = c.config.lock().unwrap_or_else(|e| e.into_inner()).clone();
            dsp.update_config(new_cfg);
        }

        match sub.rx.recv_timeout(Duration::from_millis(25)) {
            Ok(chunk) => {
                // Keep DSP sample rate aligned if device rate changed
                dsp.push_stereo(&chunk.samples);
                // Drain any queued chunks so latency never builds up
                while let Ok(extra) = sub.rx.try_recv() {
                    dsp.push_stereo(&extra.samples);
                }
            }
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
        }

        if last_send.elapsed() >= interval {
            last_send = Instant::now();
            dsp.write_frame(&mut frame_buf);
            // Send a clone of the pre-sized payload over the typed binary Channel
            if channel.send(frame_buf.clone()).is_err() {
                tracing::info!(target: "nexora::audio", "Visualizer channel closed by frontend");
                break;
            }
        }
    }

    if c.generation.load(Ordering::Relaxed) == gen {
        c.running.store(false, Ordering::SeqCst);
    }
    tracing::info!(target: "nexora::audio", gen = gen, "Visualizer channel stream stopped");
}
