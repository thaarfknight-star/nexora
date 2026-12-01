/**
 * Shared frontend Visualizer Engine:
 * - Connects to Rust's typed binary `Channel<Vec<f32>>` via `start_visualizer_stream`
 * - Enforces adaptive FPS (30 compact / 60 expanded / 0 hidden or fullscreen)
 * - Caps beat-flash frequency under 3 Hz when `reduceFlashing` is ON
 * - Tracks 3-second silence timeout -> fades smoothly to calm idle then stops GPU work
 */

import { Channel, invoke } from "@tauri-apps/api/core";
import { createEmptyFrame, decodeFrameInto, type VisualizerFrame } from "./types";

export interface VisualizerDspOptions {
  band_count: number;
  a_weighting: boolean;
  sensitivity: number;
  smoothing: number;
  sample_rate: number;
}

type FrameListener = (frame: VisualizerFrame, beatFlash: number, silentSecs: number) => void;

class NexoraVisualizerEngine {
  private frame: VisualizerFrame = createEmptyFrame(48);
  private listeners = new Set<FrameListener>();
  private streaming = false;
  private currentFps = 0;
  private lastFlashAtMs = 0;
  private beatFlash = 0;
  private silentSinceMs: number | null = Date.now();
  private lastConfigKey = "";

  subscribe(listener: FrameListener): () => void {
    this.listeners.add(listener);
    return () => {
      this.listeners.delete(listener);
      if (this.listeners.size === 0) {
        this.stop();
      }
    };
  }

  getLatestFrame(): VisualizerFrame {
    return this.frame;
  }

  async syncState(
    active: boolean,
    targetFps: number,
    config: VisualizerDspOptions,
    reduceFlashing: boolean,
  ) {
    const fps = active ? Math.max(0, Math.min(60, Math.round(targetFps))) : 0;
    const cfgKey = `${config.band_count}|${config.a_weighting}|${config.sensitivity.toFixed(2)}|${config.smoothing.toFixed(2)}`;

    if (fps === 0 || this.listeners.size === 0) {
      if (this.streaming) {
        this.stop();
      }
      return;
    }

    if (!this.streaming) {
      this.streaming = true;
      this.currentFps = fps;
      this.lastConfigKey = cfgKey;
      const channel = new Channel<number[]>();
      channel.onmessage = (payload) => {
        decodeFrameInto(payload, this.frame);
        const now = performance.now();
        if (this.frame.isSilent) {
          if (this.silentSinceMs === null) this.silentSinceMs = now;
        } else {
          this.silentSinceMs = null;
        }
        const silentSecs = this.silentSinceMs === null ? 0 : (now - this.silentSinceMs) / 1000;

        // Photosensitivity guard: cap beat flashes strictly under 3 Hz (>= 360 ms apart)
        const minFlashGapMs = reduceFlashing ? 380 : 180;
        if (this.frame.isBeat && now - this.lastFlashAtMs >= minFlashGapMs) {
          this.lastFlashAtMs = now;
          this.beatFlash = reduceFlashing
            ? Math.min(0.45, this.frame.beatStrength * 0.5)
            : Math.min(1.0, this.frame.beatStrength);
        } else {
          this.beatFlash *= 0.84;
          if (this.beatFlash < 0.01) this.beatFlash = 0;
        }

        for (const fn of this.listeners) {
          fn(this.frame, this.beatFlash, silentSecs);
        }
      };
      try {
        await invoke("start_visualizer_stream", {
          channel,
          config,
          targetFps: fps,
        });
      } catch {
        this.streaming = false;
      }
      return;
    }

    if (fps !== this.currentFps) {
      this.currentFps = fps;
      invoke("set_visualizer_fps", { targetFps: fps }).catch(() => {});
    }
    if (cfgKey !== this.lastConfigKey) {
      this.lastConfigKey = cfgKey;
      invoke("update_visualizer_config", { config }).catch(() => {});
    }
  }

  stop() {
    if (!this.streaming) return;
    this.streaming = false;
    this.currentFps = 0;
    invoke("stop_visualizer_stream").catch(() => {});
  }
}

export const visualizerEngine = new NexoraVisualizerEngine();
