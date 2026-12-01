import { memo, useState, type ReactNode } from "react";
import type { WidgetInstance, WorkspaceView } from "../../types/nexora2";
import { NxBadge, NxButton, NxCard, NxMeter } from "../ui/NexoraUI";
import { ModularWidgetGrid, type WidgetRuntimeData } from "../../widgets/WidgetRenderer";
import { WIDGET_REGISTRY } from "../../widgets/registry";
import type { ForegroundContext } from "../island/IslandModeController";

export interface WorkspaceAppItem {
  id: number;
  title: string;
  active: boolean;
  minimized: boolean;
  in_tray?: boolean;
}

export interface WorkspaceNotifItem {
  id: string;
  title: string;
  body: string;
  kind: string;
  created_at?: number | string;
}

export interface NexoraWorkspaceProps {
  language: "en" | "fa";
  initialView?: WorkspaceView;
  modeReason: string;
  widgetInstances: WidgetInstance[];
  widgetData: WidgetRuntimeData;
  onReorderWidgets: (fromId: string, toId: string) => void;
  onUpdateWidgetInstance: (widgetId: string, patch: Partial<WidgetInstance>) => void;
  onResetWidgets: () => void;
  openApps: WorkspaceAppItem[];
  onActivateApp: (id: number) => void;
  notifications: WorkspaceNotifItem[];
  unreadCount: number;
  onDismissNotification: (id: string) => void;
  onClearNotifications: () => void;
  foregroundCtx: ForegroundContext | null;
  keepOpen: boolean;
  onToggleKeepOpen: () => void;
  onOpenStudio: () => void;
  onCycleTheme: () => void;
  themeName: string;
  visualizerSlot?: ReactNode;
  lyricsSlot?: ReactNode;
}

const WORKSPACE_NAV: readonly {
  id: WorkspaceView;
  label: { en: string; fa: string };
}[] = [
  { id: "overview", label: { en: "Overview", fa: "نمای کلی" } },
  { id: "widgets", label: { en: "Widgets", fa: "ویجت‌ها" } },
  { id: "media", label: { en: "Media", fa: "رسانه" } },
  { id: "controls", label: { en: "Controls", fa: "کنترل‌ها" } },
  { id: "visualizer", label: { en: "Visualizer", fa: "ویژوالایزر" } },
  { id: "lyrics", label: { en: "Lyrics", fa: "لیریکس" } },
  { id: "activity", label: { en: "Activity", fa: "فعالیت‌ها" } },
];

export const NexoraWorkspace = memo(function NexoraWorkspace({
  language,
  initialView = "overview",
  modeReason,
  widgetInstances,
  widgetData,
  onReorderWidgets,
  onUpdateWidgetInstance,
  onResetWidgets,
  openApps,
  onActivateApp,
  notifications,
  unreadCount,
  onDismissNotification,
  onClearNotifications,
  foregroundCtx,
  keepOpen,
  onToggleKeepOpen,
  onOpenStudio,
  onCycleTheme,
  themeName,
  visualizerSlot,
  lyricsSlot,
}: NexoraWorkspaceProps) {
  const [view, setView] = useState<WorkspaceView>(initialView);
  const fa = language === "fa";
  const hiddenWidgets = widgetInstances.filter((w) => !w.enabled);

  return (
    <div className="nx-workspace nx-anim-fade-up">
      <nav className="nx-ws-nav" role="tablist" aria-label="NEXORA Workspace">
        {WORKSPACE_NAV.map((item) => (
          <button
            key={item.id}
            type="button"
            role="tab"
            aria-selected={view === item.id}
            className={`nx-ws-nav-btn${view === item.id ? " active" : ""}`}
            onClick={() => setView(item.id)}
          >
            <span>{item.label[language]}</span>
            {item.id === "activity" && unreadCount > 0 && (
              <span className="nx-ws-dot">{unreadCount > 9 ? "9+" : unreadCount}</span>
            )}
          </button>
        ))}
      </nav>

      <div className="nx-ws-body">
        {view === "overview" && (
          <div className="nx-ws-grid">
            <NxCard
              className="nx-ws-card nx-ws-span-2"
              title={fa ? "وضعیت سیستم" : "System Overview"}
              badge={<NxBadge tone="accent">{modeReason}</NxBadge>}
            >
              <div className="nx-widget-stack">
                <NxMeter
                  label="CPU"
                  value={widgetData.cpuPercent ?? 0}
                  color="#38bdf8"
                  valueText={
                    widgetData.cpuPercent != null
                      ? `${Math.round(widgetData.cpuPercent)}%`
                      : "—"
                  }
                />
                <NxMeter
                  label="RAM"
                  value={widgetData.ramPercent ?? 0}
                  color="#a78bfa"
                  valueText={
                    widgetData.ramPercent != null
                      ? `${Math.round(widgetData.ramPercent)}%`
                      : "—"
                  }
                />
                <NxMeter
                  label="GPU"
                  value={widgetData.gpuPercent ?? 0}
                  color="#34d399"
                  valueText={
                    widgetData.gpuPercent != null
                      ? `${Math.round(widgetData.gpuPercent)}%`
                      : "—"
                  }
                />
              </div>
              <div className="nx-ws-meta-row">
                <span>↑ {widgetData.netUpText}</span>
                <span>↓ {widgetData.netDownText}</span>
                {widgetData.gpuTempC != null && <span>{widgetData.gpuTempC}°C</span>}
                {widgetData.gpuMemUsedMb != null && widgetData.gpuMemTotalMb != null && (
                  <span>
                    VRAM {widgetData.gpuMemUsedMb}/{widgetData.gpuMemTotalMb} MB
                  </span>
                )}
                {widgetData.batteryPercent != null && (
                  <span>
                    {widgetData.batteryCharging ? "⚡" : ""}
                    {widgetData.batteryPercent}%
                  </span>
                )}
              </div>
            </NxCard>

            <NxCard
              className="nx-ws-card"
              title={fa ? "در حال پخش" : "Current Media"}
            >
              {widgetData.media ? (
                <div className="nx-ws-mini-media">
                  {widgetData.media.cover_art && (
                    <img
                      src={widgetData.media.cover_art}
                      alt=""
                      className="nx-media-art"
                    />
                  )}
                  <div className="nx-media-text" style={{ flex: 1 }}>
                    <div className="nx-media-title">{widgetData.media.title}</div>
                    <div className="nx-media-artist">
                      {widgetData.media.artist || widgetData.media.source_app}
                    </div>
                  </div>
                  <NxButton
                    variant="primary"
                    onClick={() =>
                      widgetData.onMediaCommand(
                        widgetData.media?.playing ? "media_pause" : "media_play",
                      )
                    }
                  >
                    {widgetData.media.playing ? "⏸" : "▶"}
                  </NxButton>
                </div>
              ) : (
                <div className="nx-card-subtitle">
                  {fa ? "رسانه‌ای فعال نیست" : "No active media session"}
                </div>
              )}
            </NxCard>

            <NxCard
              className="nx-ws-card"
              title={fa ? "برنامه‌های فعال" : "Active Apps"}
              badge={<NxBadge>{openApps.length}</NxBadge>}
            >
              {openApps.length === 0 ? (
                <div className="nx-card-subtitle">
                  {fa ? "پنجره بازی یافت نشد" : "No open windows detected"}
                </div>
              ) : (
                <div className="nx-ws-app-chips">
                  {openApps.slice(0, 6).map((app) => (
                    <button
                      key={app.id}
                      type="button"
                      className={`nx-ws-app-chip${app.active ? " active" : ""}`}
                      onClick={() => onActivateApp(app.id)}
                      title={app.title}
                    >
                      {app.title}
                    </button>
                  ))}
                </div>
              )}
            </NxCard>
          </div>
        )}

        {view === "widgets" && (
          <div className="nx-ws-stack">
            <ModularWidgetGrid
              instances={widgetInstances}
              data={widgetData}
              onReorder={onReorderWidgets}
              onUpdateInstance={onUpdateWidgetInstance}
            />
            {hiddenWidgets.length > 0 && (
              <div className="nx-ws-add-bar">
                <span className="nx-card-subtitle">
                  {fa ? "افزودن ویجت:" : "Add widget:"}
                </span>
                <div className="nx-ws-add-pills">
                  {hiddenWidgets.map((inst) => {
                    const def = WIDGET_REGISTRY.find((d) => d.id === inst.widgetId);
                    if (!def) return null;
                    return (
                      <button
                        key={inst.widgetId}
                        type="button"
                        className="nx-mode-pill"
                        onClick={() =>
                          onUpdateWidgetInstance(inst.widgetId, {
                            enabled: true,
                            showInExpanded: true,
                          })
                        }
                      >
                        + {def.name[language]}
                      </button>
                    );
                  })}
                  <button
                    type="button"
                    className="nx-mode-pill"
                    onClick={onResetWidgets}
                  >
                    {fa ? "بازنشانی" : "Reset"}
                  </button>
                </div>
              </div>
            )}
          </div>
        )}

        {view === "media" && (
          <NxCard
            className="nx-ws-card nx-ws-media-hero"
            title={fa ? "مدیریت پخش رسانه" : "Media Session"}
            badge={
              widgetData.media ? (
                <NxBadge tone={widgetData.media.playing ? "success" : "neutral"}>
                  {widgetData.media.source_app || (fa ? "ویندوز" : "Windows")}
                </NxBadge>
              ) : undefined
            }
          >
            {widgetData.media ? (
              <div className="nx-ws-media-full">
                {widgetData.media.cover_art && (
                  <img
                    src={widgetData.media.cover_art}
                    alt=""
                    className="nx-ws-media-cover-lg"
                  />
                )}
                <div className="nx-ws-media-details">
                  <div className="nx-ws-media-title-lg">
                    {widgetData.media.title || (fa ? "در حال پخش" : "Now Playing")}
                  </div>
                  <div className="nx-card-subtitle">
                    {widgetData.media.artist || widgetData.media.source_app}
                  </div>
                  <div className="nx-ws-transport">
                    <NxButton
                      variant="secondary"
                      onClick={() => widgetData.onMediaCommand("media_previous")}
                    >
                      ⏮ {fa ? "قبلی" : "Prev"}
                    </NxButton>
                    <NxButton
                      variant="primary"
                      onClick={() =>
                        widgetData.onMediaCommand(
                          widgetData.media?.playing ? "media_pause" : "media_play",
                        )
                      }
                    >
                      {widgetData.media.playing
                        ? fa
                          ? "⏸ توقف"
                          : "⏸ Pause"
                        : fa
                          ? "▶ پخش"
                          : "▶ Play"}
                    </NxButton>
                    <NxButton
                      variant="secondary"
                      onClick={() => widgetData.onMediaCommand("media_next")}
                    >
                      {fa ? "بعدی ⏭" : "Next ⏭"}
                    </NxButton>
                    <NxButton
                      variant="ghost"
                      onClick={() => widgetData.onMediaCommand("media_stop")}
                    >
                      ⏹
                    </NxButton>
                  </div>
                </div>
              </div>
            ) : (
              <div className="nx-card-subtitle">
                {fa
                  ? "پخش‌کننده‌ای در حال اجرا نیست. اسپاتیفای یا ویدیویی در مرورگر پخش کنید."
                  : "No active Windows media session detected. Play Spotify, YouTube, or a compatible player."}
              </div>
            )}
          </NxCard>
        )}

        {view === "controls" && (
          <div className="nx-ws-grid">
            <NxCard
              className="nx-ws-card"
              title={fa ? "موتور زیرنویس زنده" : "Live Subtitles"}
              badge={
                <NxBadge tone={widgetData.liveSubActive ? "success" : "neutral"}>
                  {widgetData.liveSubActive ? (fa ? "فعال" : "On") : fa ? "خاموش" : "Off"}
                </NxBadge>
              }
            >
              <NxButton
                variant={widgetData.liveSubActive ? "secondary" : "primary"}
                onClick={widgetData.onToggleSubtitles}
                style={{ width: "100%" }}
              >
                {widgetData.liveSubActive
                  ? fa
                    ? "توقف زیرنویس"
                    : "Stop Subtitles"
                  : fa
                    ? "شروع زیرنویس"
                    : "Start Subtitles"}
              </NxButton>
            </NxCard>

            <NxCard
              className="nx-ws-card"
              title={fa ? "موتور دوبله زنده" : "Live Dubbing"}
              badge={
                <NxBadge tone={widgetData.liveDubActive ? "success" : "neutral"}>
                  {widgetData.liveDubActive ? (fa ? "فعال" : "On") : fa ? "خاموش" : "Off"}
                </NxBadge>
              }
            >
              <NxButton
                variant={widgetData.liveDubActive ? "secondary" : "primary"}
                onClick={widgetData.onToggleDubbing}
                style={{ width: "100%" }}
              >
                {widgetData.liveDubActive
                  ? fa
                    ? "توقف دوبله"
                    : "Stop Dubbing"
                  : fa
                    ? "شروع دوبله فارسی"
                    : "Start Dubbing"}
              </NxButton>
            </NxCard>

            <NxCard
              className="nx-ws-card nx-ws-span-2"
              title={fa ? "اقدامات سریع" : "Quick Actions"}
            >
              <div className="nx-ws-actions-row">
                <NxButton variant="secondary" onClick={onToggleKeepOpen}>
                  {keepOpen
                    ? fa
                      ? "پین شده ✓"
                      : "Pinned ✓"
                    : fa
                      ? "پین کردن آیلند"
                      : "Pin Island"}
                </NxButton>
                <NxButton variant="secondary" onClick={onCycleTheme}>
                  {fa ? `تم: ${themeName}` : `Theme: ${themeName}`}
                </NxButton>
                <NxButton variant="primary" onClick={onOpenStudio}>
                  {fa ? "باز کردن NEXORA Studio" : "Open NEXORA Studio"}
                </NxButton>
              </div>
            </NxCard>
          </div>
        )}

        {view === "visualizer" && visualizerSlot}
        {view === "lyrics" && lyricsSlot}
        {view === "activity" && (
          <div className="nx-ws-stack">
            {foregroundCtx?.process_name && (
              <div className="nx-ws-fg-banner">
                <span>
                  {fa ? "پنجره فعال:" : "Active app:"}{" "}
                  <strong>{foregroundCtx.process_name}</strong>
                </span>
                {foregroundCtx.is_fullscreen && (
                  <NxBadge tone="warning">
                    {fa ? "تمام‌صفحه" : "Fullscreen"}
                  </NxBadge>
                )}
              </div>
            )}
            <div className="nx-ws-activity-head">
              <span className="nx-card-subtitle">
                {fa
                  ? `اعلان‌ها (${notifications.length})`
                  : `Notifications (${notifications.length})`}
              </span>
              {notifications.length > 0 && (
                <NxButton variant="ghost" onClick={onClearNotifications}>
                  {fa ? "پاک کردن همه" : "Clear all"}
                </NxButton>
              )}
            </div>
            {notifications.length === 0 ? (
              <NxCard className="nx-ws-card">
                <div className="nx-card-subtitle">
                  {fa ? "اعلان جدیدی وجود ندارد." : "No recent notifications."}
                </div>
              </NxCard>
            ) : (
              <div className="nx-ws-notif-list">
                {notifications.map((n) => (
                  <div key={n.id} className="nx-ws-notif-row">
                    <div className="nx-media-text" style={{ flex: 1 }}>
                      <div className="nx-media-title">{n.title}</div>
                      {n.body && <div className="nx-media-artist">{n.body}</div>}
                    </div>
                    <button
                      type="button"
                      className="nx-widget-tool-btn"
                      onClick={() => onDismissNotification(n.id)}
                      aria-label="Dismiss"
                    >
                      ✕
                    </button>
                  </div>
                ))}
              </div>
            )}
          </div>
        )}
      </div>
    </div>
  );
});
