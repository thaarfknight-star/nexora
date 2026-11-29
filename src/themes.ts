/**
 * NEXORA 2.0 — Reusable Theme Definitions
 *
 * 6 curated themes: Liquid Glass, Midnight, Graphite, Pure Black, Aurora, Minimal.
 * Legacy v0.1/v0.2 theme IDs (e.g. "neon-glass", "obsidian", "sunset", "forest")
 * map cleanly via `themeOrDefault` so existing user settings never break.
 */
export type ThemeId =
  | "liquid-glass"
  | "midnight"
  | "graphite"
  | "pure-black"
  | "aurora"
  | "minimal";

export interface ThemeDefinition {
  id: ThemeId;
  name: string;
  /** Representative color shown in the theme picker swatch. */
  swatch: string;
  /** Whether the theme uses a light surface palette. */
  mode: "dark" | "light" | "glass";
}

export const DEFAULT_THEME_ID: ThemeId = "midnight";

export const THEMES: readonly ThemeDefinition[] = [
  {
    id: "liquid-glass",
    name: "Liquid Glass",
    swatch: "#e0f2fe",
    mode: "glass",
  },
  {
    id: "midnight",
    name: "Midnight",
    swatch: "#713bff",
    mode: "dark",
  },
  {
    id: "graphite",
    name: "Graphite",
    swatch: "#17181e",
    mode: "dark",
  },
  {
    id: "pure-black",
    name: "Pure Black",
    swatch: "#000000",
    mode: "dark",
  },
  {
    id: "aurora",
    name: "Aurora",
    swatch: "#2dd4bf",
    mode: "dark",
  },
  {
    id: "minimal",
    name: "Minimal",
    swatch: "#f4f5f9",
    mode: "light",
  },
];

const LEGACY_THEME_ALIASES: Record<string, ThemeId> = {
  "neon-glass": "midnight",
  obsidian: "graphite",
  sunset: "midnight",
  forest: "aurora",
};

export function isValidThemeId(value: string): value is ThemeId {
  return THEMES.some((theme) => theme.id === value);
}

export function themeOrDefault(
  value: string | null | undefined,
): ThemeId {
  if (!value) return DEFAULT_THEME_ID;
  if (isValidThemeId(value)) return value;
  return LEGACY_THEME_ALIASES[value] ?? DEFAULT_THEME_ID;
}

export function themeById(id: ThemeId): ThemeDefinition {
  return THEMES.find((theme) => theme.id === id) ?? THEMES[0];
}
