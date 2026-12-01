import { invoke } from "@tauri-apps/api/core";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import {
  computeLineProgress,
  findActiveLineIndex,
  interpolatePositionMs,
  type LyricLine,
} from "./positionClock";

export interface LyricsMediaInput {
  playing: boolean;
  title: string;
  artist: string;
  album: string;
  cover_art: string;
  duration_ms?: number;
  position_ms?: number;
  last_updated_unix_ms?: number;
  playback_rate?: number;
  can_seek?: boolean;
  is_spotify?: boolean;
  player_name?: string;
}

export interface LyricsFetchResult {
  track_key: string;
  status:
    | "idle"
    | "loading"
    | "synced"
    | "plain"
    | "instrumental"
    | "not_found"
    | "consent_required"
    | "cancelled"
    | "error";
  source: string;
  from_cache: boolean;
  lines: LyricLine[];
  plain_lyrics: string | null;
  has_word_timing: boolean;
  track_offset_ms: number;
  error: string | null;
}

export interface LyricsConfigInput {
  enabled: boolean;
  consent: boolean;
  sources: string[];
  globalOffsetMs: number;
  onlySpotify: boolean;
  durationToleranceMs: number;
}

const IDLE_RESULT: LyricsFetchResult = {
  track_key: "",
  status: "idle",
  source: "none",
  from_cache: false,
  lines: [],
  plain_lyrics: null,
  has_word_timing: false,
  track_offset_ms: 0,
  error: null,
};

export function useLyricsEngine(
  media: LyricsMediaInput | null,
  cfg: LyricsConfigInput,
  visible: boolean,
) {
  const [result, setResult] = useState<LyricsFetchResult>(IDLE_RESULT);
  const [positionMs, setPositionMs] = useState(0);
  const [trackOffsetMs, setTrackOffsetMs] = useState(0);
  const [hiddenTrackKey, setHiddenTrackKey] = useState<string>("");
  const lastFetchedSigRef = useRef<string>("");

  const hasValidTrack = Boolean(
    media &&
      media.title &&
      media.title !== "No active media" &&
      (!cfg.onlySpotify || media.is_spotify),
  );

  const trackSig = hasValidTrack && media
    ? `${media.artist}|||${media.title}|||${media.album}|||${Math.round((media.duration_ms ?? 0) / 2000)}`
    : "";

  // Fetch lyrics whenever track signature or consent/enabled changes
  useEffect(() => {
    if (!cfg.enabled || !hasValidTrack || !media) {
      lastFetchedSigRef.current = "";
      setResult(IDLE_RESULT);
      return;
    }

    const fetchSig = `${trackSig}|${cfg.consent}|${cfg.sources.join(",")}`;
    if (fetchSig === lastFetchedSigRef.current) return;
    lastFetchedSigRef.current = fetchSig;

    let cancelled = false;
    setResult((prev) => ({ ...prev, status: "loading" }));

    invoke<LyricsFetchResult>("fetch_lyrics", {
      request: {
        title: media.title,
        artist: media.artist,
        album: media.album,
        duration_ms: media.duration_ms ?? 0,
        consent_given: cfg.consent,
        allow_network: cfg.consent,
        sources: cfg.sources,
        duration_tolerance_sec: (cfg.durationToleranceMs || 2000) / 1000,
      },
    })
      .then((res) => {
        if (cancelled || res.status === "cancelled") return;
        setResult(res);
        setTrackOffsetMs(res.track_offset_ms ?? 0);
      })
      .catch((err) => {
        if (cancelled) return;
        setResult({
          ...IDLE_RESULT,
          status: "error",
          error: String(err),
        });
      });

    return () => {
      cancelled = true;
    };
  }, [cfg.enabled, cfg.consent, cfg.sources, cfg.durationToleranceMs, hasValidTrack, media, trackSig]);

  // Smooth position clock interpolation (runs ONLY while visible & playing/synced)
  useEffect(() => {
    if (!visible || !cfg.enabled || !hasValidTrack || !media) return;

    const update = () => {
      const pos = interpolatePositionMs(
        {
          playing: media.playing,
          positionMs: media.position_ms ?? 0,
          durationMs: media.duration_ms ?? 0,
          lastUpdatedUnixMs: media.last_updated_unix_ms ?? Date.now(),
          playbackRate: media.playback_rate ?? 1,
        },
        Date.now(),
        cfg.globalOffsetMs,
        trackOffsetMs,
      );
      setPositionMs(pos);
    };

    update();
    if (!media.playing || result.status !== "synced") return;
    const timer = window.setInterval(update, 80);
    return () => window.clearInterval(timer);
  }, [
    visible,
    cfg.enabled,
    cfg.globalOffsetMs,
    hasValidTrack,
    media,
    result.status,
    trackOffsetMs,
  ]);

  const activeIndex = useMemo(
    () => (result.status === "synced" ? findActiveLineIndex(result.lines, positionMs) : -1),
    [result.status, result.lines, positionMs],
  );

  const lineProgress = useMemo(
    () => (result.status === "synced" ? computeLineProgress(result.lines, activeIndex, positionMs) : 0),
    [result.status, result.lines, activeIndex, positionMs],
  );

  const adjustTrackOffset = useCallback(
    (deltaMs: number) => {
      const next = Math.max(-2000, Math.min(2000, trackOffsetMs + deltaMs));
      setTrackOffsetMs(next);
      if (result.track_key) {
        invoke("set_track_lyrics_offset", {
          trackKey: result.track_key,
          offsetMs: next,
        }).catch(() => {});
      }
    },
    [trackOffsetMs, result.track_key],
  );

  const hideForCurrentSong = useCallback(() => {
    if (result.track_key) setHiddenTrackKey(result.track_key);
  }, [result.track_key]);

  const seekToMs = useCallback(async (ms: number) => {
    try {
      await invoke<boolean>("media_seek", { positionMs: Math.max(0, Math.round(ms)) });
    } catch {
      // Ignore if active player does not support seek
    }
  }, []);

  const currentLine = activeIndex >= 0 ? result.lines[activeIndex] ?? null : null;
  const nextLine =
    activeIndex + 1 < result.lines.length ? result.lines[activeIndex + 1] ?? null : null;

  return {
    result,
    positionMs,
    activeIndex,
    lineProgress,
    currentLine,
    nextLine,
    trackOffsetMs,
    hiddenForSong: Boolean(result.track_key && hiddenTrackKey === result.track_key),
    adjustTrackOffset,
    hideForCurrentSong,
    seekToMs,
  };
}
