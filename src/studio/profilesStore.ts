import type { NexoraProfile } from "../types/nexora2";
import { DEFAULT_WIDGET_INSTANCES, saveWidgetLayout } from "../widgets/registry";

const PROFILES_KEY = "nexora-2-profiles-v1";
const ACTIVE_PROFILE_KEY = "nexora-2-active-profile-v1";

function cloneDefaults(
  enabledIds: readonly string[],
) {
  const set = new Set(enabledIds);
  return DEFAULT_WIDGET_INSTANCES.map((w, idx) => ({
    ...w,
    order: idx,
    enabled: set.has(w.widgetId),
  }));
}

export const DEFAULT_PROFILES: readonly NexoraProfile[] = [
  {
    id: "minimal",
    name: "Minimal",
    description: "Clean compact island with essential clock and performance glance.",
    islandMode: "compact",
    compactWidgets: cloneDefaults(["clock", "performance-overview"]),
    expandedWidgets: cloneDefaults(["performance-overview", "clock", "quick-notes"]),
    isDefault: true,
  },
  {
    id: "media",
    name: "Media",
    description: "Highlights Now Playing artwork, playback controls, and live subtitles/dubbing.",
    islandMode: "media",
    compactWidgets: cloneDefaults(["media-now-playing", "live-subtitles", "live-dubbing"]),
    expandedWidgets: cloneDefaults([
      "media-now-playing",
      "live-subtitles",
      "live-dubbing",
      "performance-overview",
    ]),
    isDefault: true,
  },
  {
    id: "gaming",
    name: "Gaming",
    description: "Distraction-free Focus mode with CPU, GPU, and temperature telemetry.",
    islandMode: "focus",
    compactWidgets: cloneDefaults(["cpu-monitor", "gpu-monitor"]),
    expandedWidgets: cloneDefaults([
      "performance-overview",
      "gpu-monitor",
      "gpu-memory",
      "network-monitor",
    ]),
    isDefault: true,
  },
  {
    id: "productivity",
    name: "Productivity",
    description: "Balanced workspace with Focus Timer, Quick Notes, system monitor, and engines.",
    islandMode: "custom",
    compactWidgets: cloneDefaults(["performance-overview", "clock", "live-subtitles"]),
    expandedWidgets: cloneDefaults([
      "performance-overview",
      "timer",
      "quick-notes",
      "network-monitor",
      "live-subtitles",
      "live-dubbing",
    ]),
    isDefault: true,
  },
];

export function loadProfiles(): NexoraProfile[] {
  try {
    const raw = window.localStorage.getItem(PROFILES_KEY);
    if (!raw) return DEFAULT_PROFILES.map((p) => ({ ...p }));
    const parsed = JSON.parse(raw) as NexoraProfile[];
    if (!Array.isArray(parsed) || parsed.length === 0) {
      return DEFAULT_PROFILES.map((p) => ({ ...p }));
    }
    return parsed.filter((p) => p && typeof p.id === "string" && typeof p.name === "string");
  } catch {
    return DEFAULT_PROFILES.map((p) => ({ ...p }));
  }
}

export function saveProfiles(profiles: NexoraProfile[]): void {
  try {
    window.localStorage.setItem(PROFILES_KEY, JSON.stringify(profiles));
  } catch {
    // ignore
  }
}

export function loadActiveProfileId(): string {
  try {
    return window.localStorage.getItem(ACTIVE_PROFILE_KEY) || "productivity";
  } catch {
    return "productivity";
  }
}

export function saveActiveProfileId(id: string): void {
  try {
    window.localStorage.setItem(ACTIVE_PROFILE_KEY, id);
  } catch {
    // ignore
  }
}

export function applyProfileLayout(profile: NexoraProfile): void {
  saveActiveProfileId(profile.id);
  if (profile.expandedWidgets?.length) {
    saveWidgetLayout(profile.expandedWidgets);
  }
}
