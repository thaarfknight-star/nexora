/**
 * NEXORA 2.0 — Core Architecture Types
 * Shared contracts for Dynamic Island states, Workspace views, NEXORA Studio
 * navigation, modular Widgets, Profiles, and Adaptive Behavior Rules.
 */

export type IslandMode =
  | "compact"
  | "expanded"
  | "media"
  | "system"
  | "focus"
  | "notification"
  | "custom";

export type WorkspaceView =
  | "overview"
  | "widgets"
  | "media"
  | "controls"
  | "activity"
  | "visualizer"
  | "lyrics";

export type StudioSection =
  | "dashboard"
  | "appearance"
  | "layout"
  | "widgets"
  | "behavior"
  | "integrations"
  | "profiles"
  | "performance"
  | "updates"
  | "extensions"
  | "visualizer_lyrics"
  | "about";

export type WidgetCategory =
  | "system"
  | "media"
  | "productivity"
  | "controls"
  | "engines";

export type WidgetSize = "sm" | "md" | "lg";

export interface WidgetDefinition {
  id: string;
  name: { en: string; fa: string };
  description: { en: string; fa: string };
  category: WidgetCategory;
  version: string;
  supportedModes: readonly ("compact" | "expanded")[];
  defaultSize: WidgetSize;
  defaultRefreshMs: number;
  requiresCapability?: "gpu" | "battery" | "media" | "subtitles" | "dubbing";
}

export interface WidgetInstance {
  widgetId: string;
  enabled: boolean;
  size: WidgetSize;
  order: number;
  showInCompact: boolean;
  showInExpanded: boolean;
  refreshMs?: number;
}

export interface AdaptiveRule {
  id: string;
  name: string;
  enabled: boolean;
  condition:
    | { type: "process_running"; processNames: string[] }
    | { type: "media_playing"; sourceFilter?: string }
    | { type: "fullscreen_active" };
  action: {
    profileId: string;
    islandMode: IslandMode;
    suppressNotifications?: boolean;
  };
}

export interface NexoraProfile {
  id: string;
  name: string;
  description: string;
  islandMode: IslandMode;
  compactWidgets: WidgetInstance[];
  expandedWidgets: WidgetInstance[];
  isDefault?: boolean;
}
