import { memo, useEffect, useRef } from "react";
import { visualizerEngine, type VisualizerDspOptions } from "./engine";
import {
  DEFAULT_NEXORA_PALETTE,
  extractPaletteFromCoverArt,
  lerpPalette,
  paletteFromHex,
} from "./palette";
import { ParticleFieldState, renderScene2D } from "./scenes";
import { AuroraWebGL2Renderer } from "./shaders/aurora";
import type { VisualizerColorSource, VisualizerPalette, VisualizerSceneId } from "./types";

export interface VisualizerCanvasProps {
  scene: VisualizerSceneId;
  width: number;
  height: number;
  active: boolean;
  targetFps: number;
  mirror: boolean;
  reduceFlashing: boolean;
  colorSource: VisualizerColorSource;
  customColor: string;
  themeAccentHex?: string;
  coverArt?: string;
  dspConfig: VisualizerDspOptions;
  className?: string;
  /** Optional synthetic preview mode (for Settings scene thumbnails without audio). */
  previewOnly?: boolean;
}

export const VisualizerCanvas = memo(function VisualizerCanvas({
  scene,
  width,
  height,
  active,
  targetFps,
  mirror,
  reduceFlashing,
  colorSource,
  customColor,
  themeAccentHex = "#713BFF",
  coverArt,
  dspConfig,
  className,
  previewOnly = false,
}: VisualizerCanvasProps) {
  const canvas2dRef = useRef<HTMLCanvasElement | null>(null);
  const canvasGlRef = useRef<HTMLCanvasElement | null>(null);
  const glRendererRef = useRef<AuroraWebGL2Renderer | null>(null);
  const particlesRef = useRef(new ParticleFieldState());
  const currentPalRef = useRef<VisualizerPalette>(DEFAULT_NEXORA_PALETTE);
  const targetPalRef = useRef<VisualizerPalette>(DEFAULT_NEXORA_PALETTE);
  const prevSceneRef = useRef<VisualizerSceneId>(scene);
  const crossFadeRef = useRef<number>(1);

  // Track scene switches for smooth 220ms cross-fade
  useEffect(() => {
    if (prevSceneRef.current !== scene) {
      crossFadeRef.current = 0;
    }
  }, [scene]);

  // Update target color palette smoothly from album art / theme / custom
  useEffect(() => {
    let cancelled = false;
    if (colorSource === "custom") {
      targetPalRef.current = paletteFromHex(customColor);
    } else if (colorSource === "theme" || !coverArt) {
      targetPalRef.current = paletteFromHex(themeAccentHex);
    } else {
      extractPaletteFromCoverArt(coverArt).then((pal) => {
        if (!cancelled) {
          targetPalRef.current = pal ?? paletteFromHex(themeAccentHex);
        }
      });
    }
    return () => {
      cancelled = true;
    };
  }, [colorSource, customColor, themeAccentHex, coverArt]);

  // Sync Rust Channel stream when not in previewOnly mode
  useEffect(() => {
    if (previewOnly) return;
    const unsub = visualizerEngine.subscribe(() => {
      // Frame updates are read inside rAF loop below
    });
    visualizerEngine.syncState(active, targetFps, dspConfig, reduceFlashing);
    return () => {
      unsub();
    };
  }, [previewOnly, active, targetFps, dspConfig, reduceFlashing]);

  // Initialize / dispose WebGL2 renderer when Aurora scene is active
  useEffect(() => {
    if (scene === "aurora" && !previewOnly && canvasGlRef.current) {
      const r = new AuroraWebGL2Renderer(canvasGlRef.current);
      glRendererRef.current = r.available ? r : null;
      return () => {
        r.dispose();
        glRendererRef.current = null;
      };
    }
    return undefined;
  }, [scene, previewOnly]);

  // Main render loop — completely paused when `!active` (0% GPU)
  useEffect(() => {
    if (!active) return;
    let rafId = 0;
    let lastDraw = 0;
    const reduceMotion =
      typeof window !== "undefined" &&
      window.matchMedia?.("(prefers-reduced-motion: reduce)").matches;
    const minInterval = 1000 / Math.max(1, targetFps);
    const startTs = performance.now();

    const draw = (now: number) => {
      rafId = requestAnimationFrame(draw);
      if (now - lastDraw < minInterval - 1) return;
      lastDraw = now;

      const timeSec = (now - startTs) / 1000;
      currentPalRef.current = lerpPalette(currentPalRef.current, targetPalRef.current, 0.08);
      if (crossFadeRef.current < 1) {
        crossFadeRef.current = Math.min(1, crossFadeRef.current + 0.14);
        if (crossFadeRef.current >= 1) {
          prevSceneRef.current = scene;
        }
      }

      const frame = visualizerEngine.getLatestFrame();
      // In previewOnly mode, synthesize gentle bars for live Settings thumbnails
      if (previewOnly) {
        frame.isSilent = false;
        frame.bass = 0.45 + 0.25 * Math.sin(timeSec * 3.1);
        frame.mid = 0.35 + 0.2 * Math.cos(timeSec * 2.4);
        frame.treble = 0.25 + 0.15 * Math.sin(timeSec * 4.5);
        for (let i = 0; i < frame.bands.length; i++) {
          const v =
            0.22 +
            0.48 *
              Math.abs(Math.sin(timeSec * 2.6 + i * 0.28)) *
              Math.exp(-i / (frame.bands.length * 0.9));
          frame.bands[i] = v;
          frame.peaks[i] = Math.min(1, v + 0.08);
        }
        for (let i = 0; i < frame.waveform.length; i++) {
          frame.waveform[i] = Math.sin(timeSec * 4 + i * 0.12) * 0.45;
        }
      }

      const idleBlend = frame.isSilent && !previewOnly ? 0.85 : 0;
      const beatFlash = frame.isBeat ? (reduceFlashing ? 0.35 : 0.75) : 0;

      // WebGL2 path for Aurora
      if (scene === "aurora" && !previewOnly && glRendererRef.current?.available) {
        const glCanvas = canvasGlRef.current;
        if (glCanvas) {
          glRendererRef.current.render(
            glCanvas.width,
            glCanvas.height,
            timeSec,
            frame.bass,
            frame.mid,
            frame.treble,
            beatFlash,
            Math.max(frame.rms, 0.12),
            currentPalRef.current.primary,
            currentPalRef.current.secondary,
            currentPalRef.current.accent,
          );
        }
        return;
      }

      const canvas = canvas2dRef.current;
      const ctx = canvas?.getContext("2d");
      if (!canvas || !ctx) return;

      if (scene !== "particles") {
        ctx.clearRect(0, 0, width, height);
      }

      const opts = {
        width,
        height,
        timeSec,
        mirror,
        reduceMotion,
        beatFlash,
        idleBlend,
        palette: currentPalRef.current,
      };

      if (crossFadeRef.current < 1 && prevSceneRef.current !== scene) {
        renderScene2D(
          ctx,
          prevSceneRef.current,
          frame,
          { ...opts, alpha: 1 - crossFadeRef.current },
          particlesRef.current,
        );
        renderScene2D(
          ctx,
          scene,
          frame,
          { ...opts, alpha: crossFadeRef.current },
          particlesRef.current,
        );
      } else {
        renderScene2D(ctx, scene, frame, opts, particlesRef.current);
      }
    };

    rafId = requestAnimationFrame(draw);
    return () => cancelAnimationFrame(rafId);
  }, [active, targetFps, scene, width, height, mirror, reduceFlashing, previewOnly]);

  const useWebGL = scene === "aurora" && !previewOnly;

  return (
    <div
      className={className}
      style={{
        position: "relative",
        width,
        height,
        overflow: "hidden",
        borderRadius: scene === "mini" ? 4 : 14,
        pointerEvents: "none",
      }}
    >
      {useWebGL ? (
        <canvas
          ref={canvasGlRef}
          width={width}
          height={height}
          style={{ width, height, display: "block" }}
        />
      ) : (
        <canvas
          ref={canvas2dRef}
          width={width}
          height={height}
          style={{ width, height, display: "block" }}
        />
      )}
    </div>
  );
});
