import type { VisualizerFrame, VisualizerPalette, VisualizerSceneId } from "../types";

export interface SceneRenderOptions {
  width: number;
  height: number;
  timeSec: number;
  mirror: boolean;
  reduceMotion: boolean;
  beatFlash: number; // already photosensitivity-capped (< 3 Hz)
  idleBlend: number; // 0 = live audio, 1 = calm idle
  palette: VisualizerPalette;
  alpha?: number;
}

interface Particle {
  x: number;
  y: number;
  vx: number;
  vy: number;
  life: number;
  maxLife: number;
  size: number;
  depth: number;
  hueMix: number;
}

export class ParticleFieldState {
  particles: Particle[] = [];

  step(frame: VisualizerFrame, opts: SceneRenderOptions) {
    const { width, height, reduceMotion, beatFlash } = opts;
    const spawnCount = reduceMotion
      ? frame.bass > 0.45
        ? 1
        : 0
      : Math.min(8, Math.floor(frame.bass * 6 + beatFlash * 6));

    for (let i = 0; i < spawnCount && this.particles.length < 110; i++) {
      const angle = Math.random() * Math.PI * 2;
      const speed = (0.6 + Math.random() * 2.4) * (0.6 + frame.bass * 1.8) * (reduceMotion ? 0.5 : 1);
      this.particles.push({
        x: width * (0.35 + Math.random() * 0.3),
        y: height * (0.35 + Math.random() * 0.3),
        vx: Math.cos(angle) * speed,
        vy: Math.sin(angle) * speed,
        life: 0,
        maxLife: 28 + Math.random() * 34,
        size: 1.8 + Math.random() * 3.4,
        depth: 0.4 + Math.random() * 0.6,
        hueMix: Math.random(),
      });
    }

    for (let i = this.particles.length - 1; i >= 0; i--) {
      const p = this.particles[i];
      p.x += p.vx * p.depth;
      p.y += p.vy * p.depth;
      p.vx *= 0.97;
      p.vy *= 0.97;
      p.life += 1;
      if (p.life >= p.maxLife) {
        this.particles.splice(i, 1);
      }
    }
  }
}

function rgbStr(c: [number, number, number], a = 1): string {
  return `rgba(${Math.round(c[0])}, ${Math.round(c[1])}, ${Math.round(c[2])}, ${a})`;
}

export function renderScene2D(
  ctx: CanvasRenderingContext2D,
  scene: VisualizerSceneId,
  frame: VisualizerFrame,
  opts: SceneRenderOptions,
  particles: ParticleFieldState,
) {
  const { width, height, timeSec, mirror, reduceMotion, beatFlash, idleBlend, palette } = opts;
  const ampScale = (reduceMotion ? 0.62 : 1.0) * (1 - idleBlend * 0.78);
  const alpha = opts.alpha ?? 1;

  ctx.save();
  ctx.globalAlpha = alpha;

  switch (scene) {
    case "bars": {
      const n = frame.bandCount;
      const count = mirror ? Math.max(12, Math.floor(n / 2)) : n;
      const totalBars = mirror ? count * 2 : count;
      const gap = totalBars > 64 ? 1.5 : 3;
      const barW = Math.max(2, (width - 24 - gap * (totalBars - 1)) / totalBars);
      const startX = (width - (totalBars * barW + (totalBars - 1) * gap)) / 2;
      const baseY = height - 14;
      const maxH = height - 30;

      const grad = ctx.createLinearGradient(0, baseY - maxH, 0, baseY);
      grad.addColorStop(0, rgbStr(palette.accent, 0.96));
      grad.addColorStop(0.52, rgbStr(palette.secondary, 0.92));
      grad.addColorStop(1, rgbStr(palette.primary, 0.85));

      ctx.shadowColor = rgbStr(palette.primary, 0.48);
      ctx.shadowBlur = reduceMotion ? 4 : 10 + beatFlash * 6;

      for (let i = 0; i < totalBars; i++) {
        const bandIdx = mirror
          ? i < count
            ? count - 1 - i
            : i - count
          : i;
        const idleWave = 0.06 + 0.04 * Math.sin(timeSec * 1.8 + bandIdx * 0.35);
        const val = Math.max(idleWave, (frame.bands[bandIdx] ?? 0) * ampScale);
        const pk = Math.max(val, (frame.peaks[bandIdx] ?? 0) * ampScale);
        const h = Math.max(4, val * maxH);
        const x = startX + i * (barW + gap);
        const r = Math.min(barW / 2, 4);

        ctx.fillStyle = grad;
        ctx.beginPath();
        ctx.roundRect(x, baseY - h, barW, h, [r, r, 2, 2]);
        ctx.fill();

        // Crisp peak cap
        const peakY = baseY - Math.max(4, pk * maxH) - 3;
        ctx.fillStyle = rgbStr(palette.accent, 0.92);
        ctx.fillRect(x, peakY, barW, 2);
      }
      break;
    }

    case "radial": {
      const cx = width / 2;
      const cy = height / 2;
      const baseR = Math.min(width, height) * 0.27 + frame.bass * (reduceMotion ? 5 : 13);
      const n = Math.min(frame.bandCount, 64);

      // Soft bass halo
      const halo = ctx.createRadialGradient(cx, cy, baseR * 0.4, cx, cy, baseR * 1.65);
      halo.addColorStop(0, rgbStr(palette.primary, 0.22 + beatFlash * 0.14));
      halo.addColorStop(1, "rgba(0,0,0,0)");
      ctx.fillStyle = halo;
      ctx.beginPath();
      ctx.arc(cx, cy, baseR * 1.65, 0, Math.PI * 2);
      ctx.fill();

      ctx.lineWidth = Math.max(2, (Math.PI * 2 * baseR) / n - 2.4);
      ctx.lineCap = "round";

      for (let i = 0; i < n; i++) {
        const angle = (i / n) * Math.PI * 2 - Math.PI / 2;
        const idle = 0.08 + 0.05 * Math.sin(timeSec * 2 + i * 0.4);
        const mag = Math.max(idle, (frame.bands[i] ?? 0) * ampScale);
        const len = mag * Math.min(width, height) * 0.22;
        const x0 = cx + Math.cos(angle) * baseR;
        const y0 = cy + Math.sin(angle) * baseR;
        const x1 = cx + Math.cos(angle) * (baseR + len);
        const y1 = cy + Math.sin(angle) * (baseR + len);
        const mix = i / n;
        ctx.strokeStyle = mix < 0.5 ? rgbStr(palette.primary, 0.92) : rgbStr(palette.accent, 0.92);
        ctx.beginPath();
        ctx.moveTo(x0, y0);
        ctx.lineTo(x1, y1);
        ctx.stroke();
      }
      break;
    }

    case "ribbon": {
      // Flowing glossy waveform ribbon echoing the Nexora ribbon-N silhouette
      const wf = frame.waveform;
      const layers = 3;
      for (let l = 0; l < layers; l++) {
        const phase = timeSec * (1.2 + l * 0.45);
        const yBase = height * (0.5 + (l - 1) * 0.08);
        const grad = ctx.createLinearGradient(0, 0, width, 0);
        grad.addColorStop(0, rgbStr(palette.primary, 0.9 - l * 0.22));
        grad.addColorStop(0.5, rgbStr(palette.secondary, 0.95 - l * 0.2));
        grad.addColorStop(1, rgbStr(palette.accent, 0.9 - l * 0.22));

        ctx.strokeStyle = grad;
        ctx.lineWidth = 4.5 - l * 1.1;
        ctx.shadowColor = rgbStr(palette.secondary, 0.55);
        ctx.shadowBlur = reduceMotion ? 4 : 12;
        ctx.beginPath();
        for (let i = 0; i < wf.length; i += 2) {
          const nx = i / (wf.length - 1);
          const x = 16 + nx * (width - 32);
          // Subtle ribbon-N envelope curve + live audio waveform
          const nCurve = Math.sin(nx * Math.PI * 2 + phase * 0.4) * (height * 0.14);
          const sample = (wf[i] ?? 0) * ampScale * (height * 0.34);
          const y = yBase + nCurve * (0.45 + frame.mid * 0.65) + sample * (1 - l * 0.25);
          if (i === 0) ctx.moveTo(x, y);
          else ctx.lineTo(x, y);
        }
        ctx.stroke();
      }
      break;
    }

    case "particles": {
      particles.step(frame, opts);
      // Soft trail backdrop
      ctx.fillStyle = "rgba(9, 10, 15, 0.24)";
      ctx.fillRect(0, 0, width, height);

      for (const p of particles.particles) {
        const t = 1 - p.life / p.maxLife;
        const col =
          p.hueMix < 0.35
            ? palette.primary
            : p.hueMix < 0.72
              ? palette.secondary
              : palette.accent;
        ctx.fillStyle = rgbStr(col, t * 0.92);
        ctx.shadowColor = rgbStr(col, 0.65);
        ctx.shadowBlur = reduceMotion ? 2 : 8;
        ctx.beginPath();
        ctx.arc(p.x, p.y, p.size * p.depth * (0.6 + t * 0.6), 0, Math.PI * 2);
        ctx.fill();
      }
      break;
    }

    case "aurora": {
      // Graceful Canvas2D fallback when Aurora WebGL2 is rendered inside a preview thumbnail
      const g = ctx.createLinearGradient(0, 0, width, height);
      g.addColorStop(0, rgbStr(palette.primary, 0.55 + frame.bass * 0.35));
      g.addColorStop(0.5, rgbStr(palette.secondary, 0.45 + frame.mid * 0.35));
      g.addColorStop(1, rgbStr(palette.accent, 0.5 + frame.treble * 0.35));
      ctx.fillStyle = g;
      ctx.fillRect(0, 0, width, height);
      break;
    }

    case "mini": {
      // Minimal 5-bar compact visualizer next to track info
      const bars = 5;
      const gap = 2;
      const barW = Math.max(2, (width - gap * (bars - 1)) / bars);
      for (let i = 0; i < bars; i++) {
        const bandIdx = Math.min(
          frame.bandCount - 1,
          Math.floor(((i + 0.5) / bars) * frame.bandCount * 0.65),
        );
        const idle = 0.18 + 0.08 * Math.sin(timeSec * 2.2 + i * 0.9);
        const v = Math.max(idle, (frame.bands[bandIdx] ?? 0) * ampScale);
        const h = Math.max(3, Math.min(height - 2, v * height));
        const x = i * (barW + gap);
        const y = (height - h) / 2;
        ctx.fillStyle = i % 2 === 0 ? rgbStr(palette.secondary, 0.95) : rgbStr(palette.accent, 0.92);
        ctx.beginPath();
        ctx.roundRect(x, y, barW, h, 2);
        ctx.fill();
      }
      break;
    }
  }

  ctx.restore();
}
