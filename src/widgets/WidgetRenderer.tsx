import { memo, useEffect, useState } from "react";
import type { WidgetInstance } from "../types/nexora2";
import { NxBadge, NxButton, NxCard, NxMeter } from "../components/ui/NexoraUI";
import { cycleWidgetSize, widgetById } from "./registry";

const NOTES_STORAGE_KEY = "nexora-2-quick-notes";

export interface WidgetRuntimeData {
  language: "en" | "fa";
  cpuPercent: number | null;
  ramPercent: number | null;
  gpuPercent: number | null;
  gpuMemUsedMb: number | null;
  gpuMemTotalMb: number | null;
  gpuTempC: number | null;
  netUpText: string;
  netDownText: string;
  batteryPercent: number | null;
  batteryCharging: boolean | null;
  clockText: string;
  dateText: string;
  media: {
    playing: boolean;
    title: string;
    artist: string;
    source_app: string;
    cover_art?: string;
  } | null;
  liveSubActive: boolean;
  liveDubActive: boolean;
  onMediaCommand: (cmd: "media_previous" | "media_play" | "media_pause" | "media_next" | "media_stop") => void;
  onToggleSubtitles: () => void;
  onToggleDubbing: () => void;
}

const QuickNotesBody = memo(function QuickNotesBody({
  language,
}: {
  language: "en" | "fa";
}) {
  const [text, setText] = useState<string>(() => {
    try {
      return window.localStorage.getItem(NOTES_STORAGE_KEY) ?? "";
    } catch {
      return "";
    }
  });

  return (
    <textarea
      className="nx-widget-notes"
      rows={2}
      value={text}
      placeholder={
        language === "fa"
          ? "یادداشت سریع خود را اینجا بنویسید..."
          : "Jot down a quick note..."
      }
      onChange={(e) => {
        const next = e.target.value;
        setText(next);
        try {
          window.localStorage.setItem(NOTES_STORAGE_KEY, next);
        } catch {
          // ignore
        }
      }}
    />
  );
});

const FocusTimerBody = memo(function FocusTimerBody({
  language,
}: {
  language: "en" | "fa";
}) {
  const [secondsLeft, setSecondsLeft] = useState(25 * 60);
  const [running, setRunning] = useState(false);

  useEffect(() => {
    if (!running) return;
    const id = window.setInterval(() => {
      setSecondsLeft((s) => {
        if (s <= 1) {
          setRunning(false);
          return 0;
        }
        return s - 1;
      });
    }, 1000);
    return () => window.clearInterval(id);
  }, [running]);

  const mins = String(Math.floor(secondsLeft / 60)).padStart(2, "0");
  const secs = String(secondsLeft % 60).padStart(2, "0");

  return (
    <div className="nx-widget-timer">
      <span className="nx-widget-timer-val">
        {mins}:{secs}
      </span>
      <div className="nx-widget-timer-actions">
        <NxButton
          variant={running ? "secondary" : "primary"}
          onClick={() => setRunning((r) => !r)}
        >
          {running
            ? language === "fa"
              ? "توقف"
              : "Pause"
            : language === "fa"
              ? "شروع"
              : "Start"}
        </NxButton>
        <NxButton
          variant="ghost"
          onClick={() => {
            setRunning(false);
            setSecondsLeft(25 * 60);
          }}
        >
          {language === "fa" ? "ریست" : "Reset"}
        </NxButton>
      </div>
    </div>
  );
});

export const ModularWidgetGrid = memo(function ModularWidgetGrid({
  instances,
  data,
  onReorder,
  onUpdateInstance,
}: {
  instances: WidgetInstance[];
  data: WidgetRuntimeData;
  onReorder: (fromId: string, toId: string) => void;
  onUpdateInstance: (widgetId: string, patch: Partial<WidgetInstance>) => void;
}) {
  const [dragId, setDragId] = useState<string | null>(null);
  const [overId, setOverId] = useState<string | null>(null);

  const activeItems = instances.filter((w) => w.enabled && w.showInExpanded);

  return (
    <div className="nx-widget-grid">
      {activeItems.map((inst) => {
        const def = widgetById(inst.widgetId);
        if (!def) return null;
        const sizeClass =
          inst.size === "lg" ? " nx-widget-span-2" : "";

        return (
          <div
            key={inst.widgetId}
            draggable
            onDragStart={(e) => {
              setDragId(inst.widgetId);
              e.dataTransfer.effectAllowed = "move";
              e.dataTransfer.setData("text/plain", inst.widgetId);
            }}
            onDragOver={(e) => {
              e.preventDefault();
              if (overId !== inst.widgetId) setOverId(inst.widgetId);
            }}
            onDragLeave={() => {
              if (overId === inst.widgetId) setOverId(null);
            }}
            onDrop={(e) => {
              e.preventDefault();
              const src = dragId || e.dataTransfer.getData("text/plain");
              if (src && src !== inst.widgetId) {
                onReorder(src, inst.widgetId);
              }
              setDragId(null);
              setOverId(null);
            }}
            onDragEnd={() => {
              setDragId(null);
              setOverId(null);
            }}
            className={`nx-widget-slot${sizeClass}${
              overId === inst.widgetId ? " drag-over" : ""
            }`}
          >
            <NxCard
              interactive
              className="nx-widget-card"
              title={def.name[data.language]}
              badge={
                <div className="nx-widget-tools">
                  <button
                    type="button"
                    className="nx-widget-tool-btn"
                    title={data.language === "fa" ? "تغییر اندازه" : "Resize widget"}
                    onClick={() =>
                      onUpdateInstance(inst.widgetId, {
                        size: cycleWidgetSize(inst.size),
                      })
                    }
                  >
                    {inst.size.toUpperCase()}
                  </button>
                  <button
                    type="button"
                    className="nx-widget-tool-btn"
                    title={data.language === "fa" ? "مخفی کردن ویجت" : "Hide widget"}
                    onClick={() =>
                      onUpdateInstance(inst.widgetId, { enabled: false })
                    }
                  >
                    ✕
                  </button>
                </div>
              }
            >
              {inst.widgetId === "performance-overview" && (
                <div className="nx-widget-stack">
                  <NxMeter
                    label="CPU"
                    value={data.cpuPercent ?? 0}
                    color="#38bdf8"
                    valueText={
                      data.cpuPercent != null ? `${Math.round(data.cpuPercent)}%` : "—"
                    }
                  />
                  <NxMeter
                    label="RAM"
                    value={data.ramPercent ?? 0}
                    color="#a78bfa"
                    valueText={
                      data.ramPercent != null ? `${Math.round(data.ramPercent)}%` : "—"
                    }
                  />
                  <NxMeter
                    label="GPU"
                    value={data.gpuPercent ?? 0}
                    color="#34d399"
                    valueText={
                      data.gpuPercent != null ? `${Math.round(data.gpuPercent)}%` : "—"
                    }
                  />
                </div>
              )}

              {inst.widgetId === "cpu-monitor" && (
                <div className="nx-widget-big-val">
                  {data.cpuPercent != null ? `${Math.round(data.cpuPercent)}%` : "—"}
                </div>
              )}

              {inst.widgetId === "ram-monitor" && (
                <div className="nx-widget-big-val">
                  {data.ramPercent != null ? `${Math.round(data.ramPercent)}%` : "—"}
                </div>
              )}

              {inst.widgetId === "gpu-monitor" && (
                <div className="nx-widget-row-between">
                  <span className="nx-widget-big-val">
                    {data.gpuPercent != null ? `${Math.round(data.gpuPercent)}%` : "—"}
                  </span>
                  {data.gpuTempC != null && (
                    <NxBadge tone="accent">{data.gpuTempC}°C</NxBadge>
                  )}
                </div>
              )}

              {inst.widgetId === "gpu-memory" && (
                <div className="nx-widget-big-val" style={{ fontSize: 14 }}>
                  {data.gpuMemUsedMb != null && data.gpuMemTotalMb != null
                    ? `${data.gpuMemUsedMb} / ${data.gpuMemTotalMb} MB`
                    : "—"}
                </div>
              )}

              {inst.widgetId === "network-monitor" && (
                <div className="nx-widget-net">
                  <span>↑ {data.netUpText}</span>
                  <span>↓ {data.netDownText}</span>
                </div>
              )}

              {inst.widgetId === "battery-status" && (
                <div className="nx-widget-big-val" style={{ fontSize: 15 }}>
                  {data.batteryPercent != null
                    ? `${data.batteryPercent}% ${data.batteryCharging ? "⚡" : ""}`
                    : data.language === "fa"
                      ? "برق مستقیم"
                      : "AC / Desktop"}
                </div>
              )}

              {inst.widgetId === "media-now-playing" && (
                <div className="nx-widget-media">
                  {data.media ? (
                    <>
                      <div className="nx-widget-media-info">
                        {data.media.cover_art && (
                          <img
                            src={data.media.cover_art}
                            alt=""
                            className="nx-media-art"
                          />
                        )}
                        <div className="nx-media-text">
                          <div className="nx-media-title">{data.media.title}</div>
                          <div className="nx-media-artist">
                            {data.media.artist || data.media.source_app}
                          </div>
                        </div>
                      </div>
                      <div className="nx-media-controls">
                        <NxButton
                          variant="ghost"
                          onClick={() => data.onMediaCommand("media_previous")}
                        >
                          ⏮
                        </NxButton>
                        <NxButton
                          variant="primary"
                          onClick={() =>
                            data.onMediaCommand(
                              data.media?.playing ? "media_pause" : "media_play",
                            )
                          }
                        >
                          {data.media.playing ? "⏸" : "▶"}
                        </NxButton>
                        <NxButton
                          variant="ghost"
                          onClick={() => data.onMediaCommand("media_next")}
                        >
                          ⏭
                        </NxButton>
                      </div>
                    </>
                  ) : (
                    <span className="nx-card-subtitle">
                      {data.language === "fa"
                        ? "رسانه‌ای در حال پخش نیست"
                        : "Nothing playing right now"}
                    </span>
                  )}
                </div>
              )}

              {inst.widgetId === "clock" && (
                <div className="nx-widget-stack">
                  <div className="nx-widget-big-val">{data.clockText}</div>
                  <div className="nx-card-subtitle">{data.dateText}</div>
                </div>
              )}

              {inst.widgetId === "quick-notes" && (
                <QuickNotesBody language={data.language} />
              )}

              {inst.widgetId === "timer" && (
                <FocusTimerBody language={data.language} />
              )}

              {inst.widgetId === "live-subtitles" && (
                <div className="nx-widget-row-between">
                  <NxBadge tone={data.liveSubActive ? "success" : "neutral"}>
                    {data.liveSubActive
                      ? data.language === "fa"
                        ? "فعال"
                        : "Active"
                      : data.language === "fa"
                        ? "خاموش"
                        : "Idle"}
                  </NxBadge>
                  <NxButton
                    variant={data.liveSubActive ? "secondary" : "primary"}
                    onClick={data.onToggleSubtitles}
                  >
                    {data.liveSubActive
                      ? data.language === "fa"
                        ? "توقف"
                        : "Stop"
                      : data.language === "fa"
                        ? "شروع"
                        : "Start"}
                  </NxButton>
                </div>
              )}

              {inst.widgetId === "live-dubbing" && (
                <div className="nx-widget-row-between">
                  <NxBadge tone={data.liveDubActive ? "success" : "neutral"}>
                    {data.liveDubActive
                      ? data.language === "fa"
                        ? "در حال دوبله"
                        : "Live"
                      : data.language === "fa"
                        ? "خاموش"
                        : "Idle"}
                  </NxBadge>
                  <NxButton
                    variant={data.liveDubActive ? "secondary" : "primary"}
                    onClick={data.onToggleDubbing}
                  >
                    {data.liveDubActive
                      ? data.language === "fa"
                        ? "توقف"
                        : "Stop"
                      : data.language === "fa"
                        ? "شروع"
                        : "Start"}
                  </NxButton>
                </div>
              )}
            </NxCard>
          </div>
        );
      })}
    </div>
  );
});
