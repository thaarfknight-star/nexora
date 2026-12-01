import { memo, useEffect, useRef } from "react";
import type { LyricsFetchResult, LyricsMediaInput } from "./useLyricsEngine";

export interface LyricsPanelProps {
  language: "en" | "fa";
  media: LyricsMediaInput | null;
  lyrics: LyricsFetchResult;
  activeIndex: number;
  positionMs: number;
  fontSizePx: number;
  trackOffsetMs: number;
  consentGiven: boolean;
  onGrantConsent: () => void;
  onAdjustOffset: (deltaMs: number) => void;
  onSeekToMs: (ms: number) => void;
}

export const LyricsPanel = memo(function LyricsPanel({
  language,
  media,
  lyrics,
  activeIndex,
  positionMs,
  fontSizePx,
  trackOffsetMs,
  consentGiven,
  onGrantConsent,
  onAdjustOffset,
  onSeekToMs,
}: LyricsPanelProps) {
  const isFa = language === "fa";
  const activeLineRef = useRef<HTMLButtonElement | null>(null);
  const plainScrollRef = useRef<HTMLDivElement | null>(null);

  // Keep active synced line centered cleanly inside the scroll container
  useEffect(() => {
    if (activeLineRef.current) {
      activeLineRef.current.scrollIntoView({
        behavior: "smooth",
        block: "center",
      });
    }
  }, [activeIndex]);

  // Gentle auto-scroll for plain unsynced lyrics when playing
  useEffect(() => {
    if (lyrics.status !== "plain" || !media?.playing || !plainScrollRef.current) return;
    const el = plainScrollRef.current;
    const dur = media.duration_ms || 180_000;
    const frac = Math.max(0, Math.min(1, positionMs / dur));
    el.scrollTop = frac * Math.max(0, el.scrollHeight - el.clientHeight);
  }, [lyrics.status, media?.playing, media?.duration_ms, positionMs]);

  const canSeek = Boolean(media?.can_seek);

  return (
    <div className="nx-lyrics-panel">
      {/* Blurred album-art ambient backdrop */}
      {media?.cover_art && (
        <div
          className="nx-lyrics-backdrop"
          style={{ backgroundImage: `url(${media.cover_art})` }}
          aria-hidden="true"
        />
      )}

      {/* Top header: track info, player badge, offset controls, attribution */}
      <div className="nx-lyrics-header">
        <div className="nx-lyrics-track-meta">
          <div className="nx-lyrics-track-title" dir="auto">
            {media?.title && media.title !== "No active media"
              ? media.title
              : isFa
                ? "آهنگی در حال پخش نیست"
                : "No track playing"}
          </div>
          <div className="nx-lyrics-track-sub" dir="auto">
            {media?.artist || ""}
            {media?.player_name ? ` • ${media.player_name}` : ""}
            {lyrics.source && lyrics.source !== "none" ? ` • ${lyrics.source}` : ""}
            {lyrics.from_cache ? (isFa ? " (آفلاین)" : " (cached)") : ""}
          </div>
        </div>

        <div className="nx-lyrics-offset-controls">
          <button type="button" className="nx-lyric-mini-btn" onClick={() => onAdjustOffset(-50)}>
            −50
          </button>
          <span className="nx-lyric-offset-val">
            {trackOffsetMs >= 0 ? `+${trackOffsetMs}` : trackOffsetMs}ms
          </span>
          <button type="button" className="nx-lyric-mini-btn" onClick={() => onAdjustOffset(50)}>
            +50
          </button>
        </div>
      </div>

      {/* Body states */}
      {!consentGiven || lyrics.status === "consent_required" ? (
        <div className="nx-lyrics-empty-state" dir={isFa ? "rtl" : "ltr"}>
          <div className="nx-lyrics-consent-title">
            {isFa ? "اجازه دریافت متن آهنگ (حریم خصوصی)" : "Enable Lyrics Lookup (Privacy Notice)"}
          </div>
          <p className="nx-lyrics-consent-desc">
            {isFa
              ? "نکسورا برای پیدا کردن متن آهنگ فقط نام خواننده، عنوان آهنگ، آلبوم و مدت‌زمان را به LRCLIB می‌فرستد و روی سیستم خودتان کش می‌کند. هیچ لاگین اسپاتیفای یا تله‌متری وجود ندارد."
              : "Nexora sends only artist, title, album, and duration to LRCLIB and caches results locally on your PC. No Spotify login, no cookies, and zero telemetry."}
          </p>
          <button type="button" className="nx-btn nx-btn-primary" onClick={onGrantConsent}>
            {isFa ? "موافقم، لیریکس را فعال کن" : "Allow & Enable Lyrics"}
          </button>
        </div>
      ) : lyrics.status === "loading" ? (
        <div className="nx-lyrics-empty-state">
          {isFa ? "در حال جستجوی متن هماهنگ..." : "Searching synced lyrics..."}
        </div>
      ) : lyrics.status === "instrumental" ? (
        <div className="nx-lyrics-empty-state">
          {isFa ? "♪ این قطعه بی‌کلام (Instrumental) است" : "♪ Instrumental track"}
        </div>
      ) : lyrics.status === "synced" && lyrics.lines.length > 0 ? (
        <div className="nx-lyrics-scroll">
          {lyrics.lines.map((line, idx) => {
            if (line.is_spacer) {
              return <div key={`sp-${idx}-${line.time_ms}`} className="nx-lyrics-spacer" />;
            }
            const isActive = idx === activeIndex;
            const isPast = idx < activeIndex;
            return (
              <button
                key={`${idx}-${line.time_ms}`}
                ref={isActive ? activeLineRef : null}
                type="button"
                disabled={!canSeek}
                onClick={() => canSeek && onSeekToMs(line.time_ms)}
                className={`nx-lyrics-line ${isActive ? "active" : isPast ? "past" : "upcoming"}`}
                style={{ fontSize: `${isActive ? fontSizePx + 2 : fontSizePx}px` }}
                dir="auto"
                title={canSeek ? (isFa ? "کلیک برای پرش به این لحظه" : "Click to seek") : undefined}
              >
                {isActive && lyrics.has_word_timing && line.words?.length
                  ? line.words.map((w, wi) => (
                      <span
                        key={`${w.time_ms}-${wi}`}
                        className={positionMs >= w.time_ms ? "nx-karaoke-word active" : "nx-karaoke-word"}
                      >
                        {w.text}
                      </span>
                    ))
                  : line.text}
              </button>
            );
          })}
        </div>
      ) : lyrics.status === "plain" && lyrics.plain_lyrics ? (
        <div className="nx-lyrics-plain-wrap">
          <div className="nx-lyrics-unsynced-pill">
            {isFa ? "متن بدون زمان‌بندی (اسکرول خودکار آرام)" : "Not synced — gentle auto-scroll"}
          </div>
          <div
            ref={plainScrollRef}
            className="nx-lyrics-scroll nx-lyrics-plain"
            style={{ fontSize: `${fontSizePx}px` }}
            dir="auto"
          >
            {lyrics.plain_lyrics}
          </div>
        </div>
      ) : (
        <div className="nx-lyrics-empty-state">
          {lyrics.status === "error"
            ? isFa
              ? `خطا در دریافت لیریکس: ${lyrics.error ?? ""}`
              : `Lyrics lookup failed: ${lyrics.error ?? ""}`
            : isFa
              ? "متن هماهنگی برای این آهنگ پیدا نشد."
              : "No lyrics found for this track."}
        </div>
      )}
    </div>
  );
});
