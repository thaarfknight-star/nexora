import type { VisualizerPalette } from "./types";

export const DEFAULT_NEXORA_PALETTE: VisualizerPalette = {
  primary: [113, 59, 255],   // Electric Indigo #713BFF
  secondary: [167, 139, 250], // Soft Violet #A78BFA
  accent: [56, 189, 248],     // Sky Cyan #38BDF8
};

export function hexToRgb(hex: string): [number, number, number] {
  const clean = hex.replace("#", "").trim();
  if (clean.length === 3) {
    const r = parseInt(clean[0] + clean[0], 16);
    const g = parseInt(clean[1] + clean[1], 16);
    const b = parseInt(clean[2] + clean[2], 16);
    if (!Number.isNaN(r) && !Number.isNaN(g) && !Number.isNaN(b)) return [r, g, b];
  } else if (clean.length === 6) {
    const r = parseInt(clean.slice(0, 2), 16);
    const g = parseInt(clean.slice(2, 4), 16);
    const b = parseInt(clean.slice(4, 6), 16);
    if (!Number.isNaN(r) && !Number.isNaN(g) && !Number.isNaN(b)) return [r, g, b];
  }
  return DEFAULT_NEXORA_PALETTE.primary;
}

export function paletteFromHex(hex: string): VisualizerPalette {
  const [r, g, b] = hexToRgb(hex);
  const secondary: [number, number, number] = [
    Math.min(255, Math.round(r * 0.72 + 92)),
    Math.min(255, Math.round(g * 0.72 + 84)),
    Math.min(255, Math.round(b * 0.72 + 110)),
  ];
  const accent: [number, number, number] = [
    Math.min(255, Math.round(b * 0.65 + 45)),
    Math.min(255, Math.round(r * 0.45 + 140)),
    Math.min(255, Math.round(g * 0.5 + 185)),
  ];
  return { primary: [r, g, b], secondary, accent };
}

export function lerpPalette(
  current: VisualizerPalette,
  target: VisualizerPalette,
  t: number,
): VisualizerPalette {
  const mix = (a: number, b: number) => a + (b - a) * t;
  return {
    primary: [
      mix(current.primary[0], target.primary[0]),
      mix(current.primary[1], target.primary[1]),
      mix(current.primary[2], target.primary[2]),
    ],
    secondary: [
      mix(current.secondary[0], target.secondary[0]),
      mix(current.secondary[1], target.secondary[1]),
      mix(current.secondary[2], target.secondary[2]),
    ],
    accent: [
      mix(current.accent[0], target.accent[0]),
      mix(current.accent[1], target.accent[1]),
      mix(current.accent[2], target.accent[2]),
    ],
  };
}

/**
 * Lightweight 3-cluster k-means palette extraction from a cover-art data URI.
 * Downsamples to 24x24 offscreen canvas (<1 ms) and favors saturated, readable tones.
 */
export function extractPaletteFromCoverArt(dataUrl: string): Promise<VisualizerPalette | null> {
  if (!dataUrl || typeof document === "undefined") {
    return Promise.resolve(null);
  }
  return new Promise((resolve) => {
    const img = new Image();
    img.crossOrigin = "anonymous";
    img.onload = () => {
      try {
        const size = 24;
        const canvas = document.createElement("canvas");
        canvas.width = size;
        canvas.height = size;
        const ctx = canvas.getContext("2d", { willReadFrequently: true });
        if (!ctx) return resolve(null);
        ctx.drawImage(img, 0, 0, size, size);
        const { data } = ctx.getImageData(0, 0, size, size);

        const pixels: [number, number, number][] = [];
        for (let i = 0; i < data.length; i += 4) {
          const r = data[i];
          const g = data[i + 1];
          const b = data[i + 2];
          const lum = 0.2126 * r + 0.7152 * g + 0.0722 * b;
          if (lum > 24 && lum < 240) {
            pixels.push([r, g, b]);
          }
        }
        if (pixels.length < 6) return resolve(null);

        // 3-centroid k-means (6 iterations)
        const centroids: [number, number, number][] = [
          [...pixels[0]],
          [...pixels[Math.floor(pixels.length / 2)]],
          [...pixels[pixels.length - 1]],
        ];

        for (let iter = 0; iter < 6; iter++) {
          const sums = [
            [0, 0, 0, 0],
            [0, 0, 0, 0],
            [0, 0, 0, 0],
          ];
          for (const [r, g, b] of pixels) {
            let bestIdx = 0;
            let bestDist = Infinity;
            for (let c = 0; c < 3; c++) {
              const dr = r - centroids[c][0];
              const dg = g - centroids[c][1];
              const db = b - centroids[c][2];
              const d = dr * dr + dg * dg + db * db;
              if (d < bestDist) {
                bestDist = d;
                bestIdx = c;
              }
            }
            sums[bestIdx][0] += r;
            sums[bestIdx][1] += g;
            sums[bestIdx][2] += b;
            sums[bestIdx][3] += 1;
          }
          for (let c = 0; c < 3; c++) {
            if (sums[c][3] > 0) {
              centroids[c] = [
                Math.round(sums[c][0] / sums[c][3]),
                Math.round(sums[c][1] / sums[c][3]),
                Math.round(sums[c][2] / sums[c][3]),
              ];
            }
          }
        }

        // Sort centroids by vibrancy (saturation * luminance) so primary pops nicely
        const vibrancy = ([r, g, b]: [number, number, number]) => {
          const mx = Math.max(r, g, b);
          const mn = Math.min(r, g, b);
          return (mx - mn) * 1.4 + mx * 0.35;
        };
        centroids.sort((a, b) => vibrancy(b) - vibrancy(a));

        resolve({
          primary: centroids[0],
          secondary: centroids[1],
          accent: centroids[2],
        });
      } catch {
        resolve(null);
      }
    };
    img.onerror = () => resolve(null);
    img.src = dataUrl;
  });
}
