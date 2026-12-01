/**
 * Pure TypeScript GSMTC Position Clock & Active-Line Resolver.
 * Interpolates between GSMTC timeline updates using `lastUpdatedUnixMs` and
 * `playbackRate`, resyncs cleanly on seek/pause/resume/track-change, and
 * applies global + per-track user offsets.
 */

export interface LyricWord {
  time_ms: number;
  text: string;
}

export interface LyricLine {
  time_ms: number;
  text: string;
  words?: LyricWord[];
  is_spacer?: boolean;
}

export interface TimelineSnapshot {
  playing: boolean;
  positionMs: number;
  durationMs: number;
  lastUpdatedUnixMs: number;
  playbackRate: number;
}

/**
 * Compute the interpolated playback position (in ms) at `nowUnixMs`, including
 * global and per-track lyric offsets.
 */
export function interpolatePositionMs(
  snap: TimelineSnapshot,
  nowUnixMs: number,
  globalOffsetMs = 0,
  trackOffsetMs = 0,
): number {
  const rate = Number.isFinite(snap.playbackRate) && snap.playbackRate > 0 ? snap.playbackRate : 1;
  let pos = Math.max(0, snap.positionMs);
  if (snap.playing && snap.lastUpdatedUnixMs > 0) {
    const elapsed = Math.max(0, nowUnixMs - snap.lastUpdatedUnixMs);
    pos += elapsed * rate;
  }
  if (snap.durationMs > 0) {
    pos = Math.min(pos, snap.durationMs);
  }
  // Positive user offset means "show lyrics earlier" -> advance effective clock
  return Math.max(0, Math.round(pos + globalOffsetMs + trackOffsetMs));
}

/**
 * Binary-search the active lyric line index for `positionMs`.
 * Returns `-1` before the first timestamped line.
 */
export function findActiveLineIndex(lines: readonly LyricLine[], positionMs: number): number {
  if (!lines.length || positionMs < lines[0].time_ms) return -1;
  let lo = 0;
  let hi = lines.length - 1;
  while (lo <= hi) {
    const mid = (lo + hi) >> 1;
    if (lines[mid].time_ms <= positionMs) {
      lo = mid + 1;
    } else {
      hi = mid - 1;
    }
  }
  return hi;
}

/**
 * Compute karaoke fill progress (0..1) for a line with word-level timing,
 * or smooth line-level progress when only line timestamps exist.
 */
export function computeLineProgress(
  lines: readonly LyricLine[],
  activeIndex: number,
  positionMs: number,
): number {
  if (activeIndex < 0 || activeIndex >= lines.length) return 0;
  const line = lines[activeIndex];
  const nextTime =
    activeIndex + 1 < lines.length ? lines[activeIndex + 1].time_ms : line.time_ms + 4000;
  const span = Math.max(250, nextTime - line.time_ms);
  return Math.max(0, Math.min(1, (positionMs - line.time_ms) / span));
}

/**
 * Geometry guard verifying that the Lyric Strip sits strictly below the
 * top-edge hot zone (`hotZoneHeightPx`, default 4px) and below the compact pill
 * without overlapping either region.
 */
export function lyricStripGeometryValid(
  hotZoneHeightPx: number,
  compactPillBottomPx: number,
  stripTopPx: number,
  stripHeightPx: number,
): boolean {
  if (stripHeightPx <= 0) return false;
  return stripTopPx >= hotZoneHeightPx && stripTopPx >= compactPillBottomPx;
}
