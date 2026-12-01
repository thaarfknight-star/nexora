# NEXORA Real-Time Audio Visualizer Engine

NEXORA 2.1 introduces a low-overhead, real-time audio visualizer built with a shared Rust WASAPI loopback hub, a zero-allocation `rustfft` DSP pipeline, typed binary Tauri Channels, and a WebGL2 / Canvas2D frontend with 6 themed scenes.

## Architecture

| Layer | Module | Responsibility |
| --- | --- | --- |
| Audio Capture | `src-tauri/src/audio/capture.rs` | Single shared WASAPI loopback hub (`AudioCaptureHub`) feeding multiple consumers without opening duplicate endpoint captures. Prefers Windows 10 2004+ process-exclusion loopback (excluding Nexora's own PID tree) and falls back to default render endpoint loopback with automatic reconnect on device change. |
| DSP Engine | `src-tauri/src/audio/dsp.rs` | 2048-point Hann-windowed `rustfft` (hop 512), 24/48/96 log-spaced bands, IEC 61672 A-weighting, attack/decay smoothing, peak hold, auto-gain with noise floor, RMS/bass/mid/treble, spectral centroid, adaptive spectral-flux beat detection, BPM estimation with confidence, 256-sample waveform snapshot, and stereo balance. |
| Streamer | `src-tauri/src/audio/stream.rs` | Streams versioned `Vec<f32>` binary payloads over `tauri::ipc::Channel<Vec<f32>>` at adaptive FPS (`0` hidden, `30` compact, `60` expanded). Unsubscribes completely from WASAPI when idle/hidden. |
| Frontend Renderer | `src/visualizer/{engine.ts, palette.ts, scenes/*, shaders/*}` | 6 smooth cross-fading scenes, k-means album-art palette extraction, WebGL2 GLSL 300 es Aurora fluid shader with triangular noise dither, and `< 3 Hz` photosensitivity flash limiter. |

## Six Built-In Scenes

1. **Mirrored Bars (`bars`)** — Rounded, mirrored spectrum bars with glow and peak caps.
2. **Radial Ring (`radial`)** — Bass-pulsing circular frequency ring framing the track's album art.
3. **Nexora Ribbon (`ribbon`)** — Multi-layer glossy waveform ribbon echoing the Nexora ribbon-N logo.
4. **Bass Particles (`particles`)** — Depth-layered bass-driven particle bursts with motion trails.
5. **Aurora Fluid (`aurora`)** — WebGL2 GLSL 300 es fluid shader modulated by mid/treble energy with chromatic edge and dither.
6. **Minimal Mini Bars (`mini`)** — 5 compact bars rendered beside the track info in the compact bar.

## Performance & Safety Budgets

- **Hidden / Fullscreen / Silent**: Stream stops and unsubscribes from WASAPI (`~0%` CPU/GPU).
- **Compact Mode**: Capped at `30 FPS` (`< 2%` CPU, `< 3%` GPU target).
- **Expanded Mode**: Adaptive `30` or `60 FPS` cap (`< 4%` CPU target).
- **Photosensitivity & Motion**: `Reduce Flashing` is **ON by default** (strictly caps beat flashes under `3 Hz`), and `prefers-reduced-motion` softens amplitude and disables flashes.
- **Diagnostics**: Structured `tracing` events write to `<app_data_dir>/nexora-runtime.log` alongside the existing crash/panic hook.
