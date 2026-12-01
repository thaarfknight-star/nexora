import { memo } from "react";
import type { LyricLine } from "./positionClock";

export interface LyricStripProps {
  visible: boolean;
  status: string;
  currentLine: LyricLine | null;
  nextLine: LyricLine | null;
  positionMs: number;
  lineProgress: number;
  hasWordTiming: boolean;
  fontSizePx: number;
  trackOffsetMs: number;
  language: "en" | "fa";
  onAdjustOffset: (deltaMs: number) => void;
  onHideForSong: () => void;
}

/**
 * Slim glass Lyric Strip attached just below the compact bar.
 * Non-interactive (`pointer-events: none`) across its body so it never steals
 * clicks outside the island; only the tiny right-side hover control pill accepts clicks.
 */
export const LyricStrip = memo(function LyricStrip({
  visible,
  status,
  currentLine,
  nextLine,
  positionMs,
  lineProgress,
  hasWordTiming,
  fontSizePx,
  trackOffsetMs,
  language,
  onAdjustOffset,
  onHideForSong,
}: LyricStripProps) {
  const isFa = language === "fa";

  const showContent =
    visible &&
    (status === "synced" || status === "plain" || status === "instrumental") &&
    (status !== "synced" || (currentLine && !currentLine.is_spacer));

  if (!showContent) return null;

  const mainText =
    status === "instrumental"
      ? isFa
        ? "♪ بی‌کلام (Instrumental)"
        : "♪ Instrumental"
      : status === "plain"
        ? isFa
          ? "متن بدون زمان‌بندی (در تب Lyrics ببینید)"
          : "Not synced — open Lyrics tab to read"
        : currentLine?.text ?? "";

  const isLong = mainText.length > 52;
  const computedSize = Math.max(11, isLong ? fontSizePx - 2 : fontSizePx);

  return (
    <div className="nx-lyric-strip-wrap" aria-live="polite">
      <div className="nx-lyric-strip">
        <div className="nx-lyric-strip-text" dir="auto" style={{ fontSize: `${computedSize}px` }}>
          {status === "synced" && hasWordTiming && currentLine?.words?.length ? (
            <span className="nx-lyric-current nx-lyric-karaoke" key={currentLine.time_ms}>
              {currentLine.words.map((w, idx) => {
                const spoken = positionMs >= w.time_ms;
                return (
                  <span
                    key={`${w.time_ms}-${idx}`}
                    className={spoken ? "nx-karaoke-word active" : "nx-karaoke-word"}
                  >
                    {w.text}
                  </span>
                );
              })}
            </span>
          ) : (
            <span
              className="nx-lyric-current"
              key={`${status}-${currentLine?.time_ms ?? 0}`}
              style={{
                backgroundSize: status === "synced" ? `${Math.round(lineProgress * 100)}% 100%` : undefined,
              }}
            >
              {mainText}
            </span>
          )}

          {status === "synced" && nextLine && !nextLine.is_spacer && (
            <span className="nx-lyric-next" dir="auto">
              {nextLine.text}
            </span>
          )}
        </div>

        {/* Tiny interactive hover control area: offset -/+ and hide-for-this-song */}
        <div className="nx-lyric-strip-actions" title={isFa ? "تنظیم آفست / مخفی کردن" : "Adjust offset / hide"}>
          <button
            type="button"
            className="nx-lyric-mini-btn"
            onClick={(e) => {
              e.stopPropagation();
              onAdjustOffset(-50);
            }}
            title="-50ms"
          >
            −
          </button>
          <span className="nx-lyric-offset-val">
            {trackOffsetMs >= 0 ? `+${trackOffsetMs}` : trackOffsetMs}ms
          </span>
          <button
            type="button"
            className="nx-lyric-mini-btn"
            onClick={(e) => {
              e.stopPropagation();
              onAdjustOffset(50);
            }}
            title="+50ms"
          >
            +
          </button>
          <button
            type="button"
            className="nx-lyric-mini-btn"
            onClick={(e) => {
              e.stopPropagation();
              onHideForSong();
            }}
            title={isFa ? "مخفی برای این آهنگ" : "Hide for this song"}
          >
            ✕
          </button>
        </div>
      </div>
    </div>
  );
});
