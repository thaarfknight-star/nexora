//! Real-time system audio capture (shared WASAPI loopback hub),
//! FFT/DSP feature extraction, and typed Tauri Channel streaming for
//! the NEXORA Visualizer engine.

pub mod capture;
pub mod dsp;
pub mod stream;

/// Stop all active visualizer streams and the shared loopback capture
/// cleanly during application shutdown.
pub fn shutdown() {
    stream::stop_stream();
    capture::shutdown_hub();
}
