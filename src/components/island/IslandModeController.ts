import type { IslandMode } from "../../types/nexora2";

export type IslandModePreference =
  | "auto"
  | "compact"
  | "media"
  | "system"
  | "focus"
  | "custom";

export interface ForegroundContext {
  process_name: string;
  window_title: string;
  is_fullscreen: boolean;
  is_likely_game: boolean;
}

export interface IslandModeResolution {
  mode: IslandMode;
  isAuto: boolean;
  reason: string;
}

export const ISLAND_MODE_OPTIONS: readonly {
  id: IslandModePreference;
  label: { en: string; fa: string };
}[] = [
  { id: "auto", label: { en: "Auto", fa: "خودکار" } },
  { id: "compact", label: { en: "Compact", fa: "فشرده" } },
  { id: "media", label: { en: "Media", fa: "رسانه" } },
  { id: "system", label: { en: "System", fa: "سیستم" } },
  { id: "focus", label: { en: "Focus", fa: "تمرکز" } },
  { id: "custom", label: { en: "Custom", fa: "سفارشی" } },
];

/**
 * Pure 7-state Dynamic Island resolver.
 * Priority order:
 * 1. Expanded Workspace (`expanded`)
 * 2. Active Notification Toast (`notification`) unless suppressed in Focus mode
 * 3. Manual user mode selection (`compact` / `media` / `system` / `focus` / `custom`)
 * 4. Automatic Gaming / Focus detection (`focus`)
 * 5. Automatic Media playback detection (`media`)
 * 6. Default minimal Compact state (`compact`)
 */
export function resolveIslandMode(input: {
  visible: "hidden" | "compact" | "expanded";
  preference: IslandModePreference;
  mediaPlaying: boolean;
  mediaSource?: string;
  foreground: ForegroundContext | null;
  fullscreenBehavior: "focus" | "hide" | "keep";
  hasActiveToast: boolean;
  focusSuppressNotifications: boolean;
}): IslandModeResolution {
  if (input.visible === "expanded") {
    return { mode: "expanded", isAuto: false, reason: "Workspace" };
  }

  const autoFocusActive = Boolean(
    input.foreground &&
      (input.foreground.is_likely_game ||
        (input.foreground.is_fullscreen &&
          input.fullscreenBehavior === "focus")),
  );

  const inFocus =
    input.preference === "focus" ||
    (input.preference === "auto" && autoFocusActive);

  if (input.hasActiveToast && !(inFocus && input.focusSuppressNotifications)) {
    return { mode: "notification", isAuto: true, reason: "Notification" };
  }

  // Manual user choice always overrides automatic rules
  if (input.preference !== "auto") {
    return {
      mode: input.preference,
      isAuto: false,
      reason: `Manual · ${input.preference}`,
    };
  }

  if (autoFocusActive) {
    const app = input.foreground?.process_name || "Fullscreen";
    return { mode: "focus", isAuto: true, reason: `Auto · ${app}` };
  }

  if (input.mediaPlaying) {
    const src = input.mediaSource?.trim() || "Media";
    return { mode: "media", isAuto: true, reason: `Auto · ${src}` };
  }

  return { mode: "compact", isAuto: true, reason: "Compact" };
}
