export type VisualizerSceneId =
  | "bars"
  | "radial"
  | "ribbon"
  | "particles"
  | "aurora"
  | "mini";

export type VisualizerColorSource = "album" | "theme" | "custom";

export interface VisualizerPalette {
  primary: [number, number, number];
  secondary: [number, number, number];
  accent: [number, number, number];
}

export interface VisualizerFrame {
  version: number;
  bandCount: number;
  rms: number;
  bass: number;
  mid: number;
  treble: number;
  centroid: number;
  beatStrength: number;
  isBeat: boolean;
  bpm: number;
  bpmConfidence: number;
  stereoBalance: number;
  isSilent: boolean;
  autoGain: number;
  sampleRateKhz: number;
  bands: Float32Array;
  peaks: Float32Array;
  waveform: Float32Array;
}

export const FRAME_HEADER_LEN = 16;
export const WAVEFORM_SAMPLES = 256;

export function createEmptyFrame(bandCount = 48): VisualizerFrame {
  return {
    version: 1,
    bandCount,
    rms: 0,
    bass: 0,
    mid: 0,
    treble: 0,
    centroid: 0,
    beatStrength: 0,
    isBeat: false,
    bpm: 0,
    bpmConfidence: 0,
    stereoBalance: 0,
    isSilent: true,
    autoGain: 1,
    sampleRateKhz: 48,
    bands: new Float32Array(bandCount),
    peaks: new Float32Array(bandCount),
    waveform: new Float32Array(WAVEFORM_SAMPLES),
  };
}

/** Decode the versioned `Vec<f32>` payload from the Rust Tauri Channel into a reusable frame. */
export function decodeFrameInto(raw: number[], target: VisualizerFrame): VisualizerFrame {
  if (!raw || raw.length < FRAME_HEADER_LEN) return target;
  const bandCount = Math.max(1, Math.round(raw[1] || 48));
  if (target.bands.length !== bandCount) {
    target.bands = new Float32Array(bandCount);
    target.peaks = new Float32Array(bandCount);
  }
  target.version = raw[0] ?? 1;
  target.bandCount = bandCount;
  target.rms = raw[2] ?? 0;
  target.bass = raw[3] ?? 0;
  target.mid = raw[4] ?? 0;
  target.treble = raw[5] ?? 0;
  target.centroid = raw[6] ?? 0;
  target.beatStrength = raw[7] ?? 0;
  target.isBeat = (raw[8] ?? 0) > 0.5;
  target.bpm = raw[9] ?? 0;
  target.bpmConfidence = raw[10] ?? 0;
  target.stereoBalance = raw[11] ?? 0;
  target.isSilent = (raw[12] ?? 1) > 0.5;
  target.autoGain = raw[13] ?? 1;
  target.sampleRateKhz = raw[14] ?? 48;

  const bandsStart = FRAME_HEADER_LEN;
  const peaksStart = bandsStart + bandCount;
  const waveStart = peaksStart + bandCount;

  for (let i = 0; i < bandCount; i++) {
    target.bands[i] = raw[bandsStart + i] ?? 0;
    target.peaks[i] = raw[peaksStart + i] ?? 0;
  }
  for (let i = 0; i < WAVEFORM_SAMPLES; i++) {
    target.waveform[i] = raw[waveStart + i] ?? 0;
  }
  return target;
}

export const SCENE_META: readonly {
  id: VisualizerSceneId;
  label: { en: string; fa: string };
}[] = [
  { id: "bars", label: { en: "Mirrored Bars", fa: "میله‌های آینه‌ای" } },
  { id: "radial", label: { en: "Radial Ring", fa: "حلقه شعاعی" } },
  { id: "ribbon", label: { en: "Nexora Ribbon", fa: "روبان نکسورا" } },
  { id: "particles", label: { en: "Bass Particles", fa: "ذرات بیس" } },
  { id: "aurora", label: { en: "Aurora Fluid", fa: "شفق سیال" } },
  { id: "mini", label: { en: "Minimal Bars", fa: "میله‌های مینی" } },
];
