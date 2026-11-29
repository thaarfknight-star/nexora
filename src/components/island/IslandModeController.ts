import type { AdaptiveRule, IslandMode } from "../../types/nexora2";
import {
  DEFAULT_ADAPTIVE_RULES,
  evaluateAdaptiveRules,
} from "../../adaptive/rulesEngine";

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
  matchedRuleId?: string;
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
 * Pure 7-state Dynamic Island resolver backed by the Adaptive Rules Engine.
 * Priority order:
 * 1. Expanded Workspace (`expanded`)
 * 2. Active Notification Toast (`notification`) unless suppressed in Focus mode
 * 3. Manual user mode selection (`compact` / `media` / `system` / `focus` / `custom`)
 * 4. Enabled Adaptive Rules (`process_running` > `fullscreen_active` > `media_playing`)
 * 5. Default minimal Compact state (`compact`)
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
  rules?: readonly AdaptiveRule[];
}): IslandModeResolution {
  if (input.visible === "expanded") {
    return { mode: "expanded", isAuto: false, reason: "Workspace" };
  }

  const ruleMatch = evaluateAdaptiveRules(
    input.rules ?? DEFAULT_ADAPTIVE_RULES,
    {
      foreground: input.foreground,
      mediaPlaying: input.mediaPlaying,
      mediaSource: input.mediaSource,
      fullscreenBehavior: input.fullscreenBehavior,
    },
  );

  const suppressToast =
    (input.preference === "focus" && input.focusSuppressNotifications) ||
    (input.preference === "auto" &&
      Boolean(ruleMatch?.suppressNotifications) &&
      input.focusSuppressNotifications);

  if (input.hasActiveToast && !suppressToast) {
    return { mode: "notification", isAuto: true, reason: "Notification" };
  }

  // Rule 04: Manual user choice always overrides automatic rules
  if (input.preference !== "auto") {
    return {
      mode: input.preference,
      isAuto: false,
      reason: `Manual · ${input.preference}`,
    };
  }

  if (ruleMatch) {
    return {
      mode: ruleMatch.mode,
      isAuto: true,
      reason: ruleMatch.reason,
      matchedRuleId: ruleMatch.ruleId,
    };
  }

  return { mode: "compact", isAuto: true, reason: "Compact" };
}
