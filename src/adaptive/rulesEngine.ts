import type { AdaptiveRule, IslandMode } from "../types/nexora2";
import type { ForegroundContext } from "../components/island/IslandModeController";

export const ADAPTIVE_RULES_STORAGE_KEY = "nexora-2-adaptive-rules-v1";

export const DEFAULT_ADAPTIVE_RULES: readonly AdaptiveRule[] = [
  {
    id: "rule-gaming",
    name: "Gaming Focus",
    enabled: true,
    condition: {
      type: "process_running",
      processNames: [
        "eldenring.exe",
        "valorant.exe",
        "cs2.exe",
        "dota2.exe",
        "cyberpunk2077.exe",
        "gta5.exe",
        "r5apex.exe",
        "javaw.exe",
      ],
    },
    action: {
      profileId: "gaming",
      islandMode: "focus",
      suppressNotifications: true,
    },
  },
  {
    id: "rule-fullscreen",
    name: "Fullscreen Focus",
    enabled: true,
    condition: {
      type: "fullscreen_active",
    },
    action: {
      profileId: "gaming",
      islandMode: "focus",
      suppressNotifications: true,
    },
  },
  {
    id: "rule-media",
    name: "Spotify & Media Playback",
    enabled: true,
    condition: {
      type: "media_playing",
      sourceFilter: "",
    },
    action: {
      profileId: "media",
      islandMode: "media",
      suppressNotifications: false,
    },
  },
];

export function loadAdaptiveRules(): AdaptiveRule[] {
  try {
    const raw = window.localStorage.getItem(ADAPTIVE_RULES_STORAGE_KEY);
    if (!raw) return DEFAULT_ADAPTIVE_RULES.map(cloneRule);
    const parsed = JSON.parse(raw) as AdaptiveRule[];
    if (!Array.isArray(parsed) || parsed.length === 0) {
      return DEFAULT_ADAPTIVE_RULES.map(cloneRule);
    }
    return parsed.filter((r) => r && typeof r.id === "string" && r.condition && r.action);
  } catch {
    return DEFAULT_ADAPTIVE_RULES.map(cloneRule);
  }
}

export function saveAdaptiveRules(rules: AdaptiveRule[]): void {
  try {
    window.localStorage.setItem(ADAPTIVE_RULES_STORAGE_KEY, JSON.stringify(rules));
  } catch {
    // ignore
  }
}

export function resetAdaptiveRules(): AdaptiveRule[] {
  const fresh = DEFAULT_ADAPTIVE_RULES.map(cloneRule);
  saveAdaptiveRules(fresh);
  return fresh;
}

function cloneRule(r: AdaptiveRule): AdaptiveRule {
  return {
    ...r,
    condition:
      r.condition.type === "process_running"
        ? { type: "process_running", processNames: [...r.condition.processNames] }
        : { ...r.condition },
    action: { ...r.action },
  };
}

export interface AdaptiveMatch {
  ruleId: string;
  ruleName: string;
  mode: IslandMode;
  profileId: string;
  suppressNotifications: boolean;
  reason: string;
}

/**
 * Deterministic priority evaluator for Adaptive Rules:
 * 1. Explicit `process_running` rules (highest priority, e.g., Gaming)
 * 2. `fullscreen_active` rules (respecting `fullscreenBehavior`)
 * 3. `media_playing` rules (e.g., Spotify / browser media)
 *
 * Returns `null` when no rule matches so Island falls back cleanly to Compact.
 */
export function evaluateAdaptiveRules(
  rules: readonly AdaptiveRule[],
  ctx: {
    foreground: ForegroundContext | null;
    mediaPlaying: boolean;
    mediaSource?: string;
    fullscreenBehavior: "focus" | "hide" | "keep";
  },
): AdaptiveMatch | null {
  const activeProc = ctx.foreground?.process_name?.toLowerCase() ?? "";
  const mediaSrc = (ctx.mediaSource ?? "").toLowerCase();

  const priority = (r: AdaptiveRule): number =>
    r.condition.type === "process_running"
      ? 0
      : r.condition.type === "fullscreen_active"
        ? 1
        : 2;

  const sorted = [...rules]
    .filter((r) => r.enabled)
    .sort((a, b) => priority(a) - priority(b));

  for (const rule of sorted) {
    if (rule.condition.type === "process_running") {
      const matched =
        Boolean(activeProc) &&
        (rule.condition.processNames.some(
          (p) => p.trim().toLowerCase() === activeProc,
        ) ||
          Boolean(ctx.foreground?.is_likely_game && rule.id === "rule-gaming"));
      if (matched) {
        return {
          ruleId: rule.id,
          ruleName: rule.name,
          mode: rule.action.islandMode,
          profileId: rule.action.profileId,
          suppressNotifications: Boolean(rule.action.suppressNotifications),
          reason: `Auto · ${rule.name} (${activeProc})`,
        };
      }
    } else if (rule.condition.type === "fullscreen_active") {
      if (ctx.foreground?.is_fullscreen && ctx.fullscreenBehavior === "focus") {
        return {
          ruleId: rule.id,
          ruleName: rule.name,
          mode: rule.action.islandMode,
          profileId: rule.action.profileId,
          suppressNotifications: Boolean(rule.action.suppressNotifications),
          reason: `Auto · ${rule.name}`,
        };
      }
    } else if (rule.condition.type === "media_playing") {
      if (ctx.mediaPlaying) {
        const filter = (rule.condition.sourceFilter ?? "").trim().toLowerCase();
        if (!filter || mediaSrc.includes(filter)) {
          return {
            ruleId: rule.id,
            ruleName: rule.name,
            mode: rule.action.islandMode,
            profileId: rule.action.profileId,
            suppressNotifications: Boolean(rule.action.suppressNotifications),
            reason: `Auto · ${ctx.mediaSource?.trim() || rule.name}`,
          };
        }
      }
    }
  }

  return null;
}
