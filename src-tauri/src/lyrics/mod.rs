//! Lyrics engine orchestrator: combines local LRU cache, track normalization/scoring,
//! LRCLIB / optional Musixmatch clients, LRC parsing, stale-request cancellation,
//! and secure Musixmatch API key storage.

pub mod cache;
pub mod client;
pub mod lrc;
#[path = "match.rs"]
pub mod matcher;

use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};

use serde::{Deserialize, Serialize};

use cache::CachedLyrics;
use lrc::{parse_lrc, LyricLine};

static FETCH_GEN: AtomicU64 = AtomicU64::new(1);

#[derive(Debug, Clone, Deserialize)]
pub struct LyricsFetchRequest {
    pub title: String,
    pub artist: String,
    #[serde(default)]
    pub album: String,
    #[serde(default)]
    pub duration_ms: u64,
    #[serde(default)]
    pub consent_given: bool,
    #[serde(default)]
    pub allow_network: bool,
    #[serde(default = "default_sources")]
    pub sources: Vec<String>,
    #[serde(default = "default_tolerance")]
    pub duration_tolerance_sec: f64,
}

fn default_sources() -> Vec<String> {
    vec!["lrclib".to_string()]
}

fn default_tolerance() -> f64 {
    2.0
}

#[derive(Debug, Clone, Serialize)]
pub struct LyricsResponse {
    pub track_key: String,
    pub status: String, // "synced" | "plain" | "instrumental" | "not_found" | "consent_required" | "cancelled" | "error"
    pub source: String,
    pub from_cache: bool,
    pub lines: Vec<LyricLine>,
    pub plain_lyrics: Option<String>,
    pub has_word_timing: bool,
    pub track_offset_ms: i32,
    pub error: Option<String>,
}

pub fn init_cache_dir(dir: &Path) {
    cache::init_dir(dir);
}

/// Fetch lyrics for a track. Always checks local offline cache first; makes zero
/// network requests when `consent_given == false` or `allow_network == false`.
pub fn fetch_for_track(req: LyricsFetchRequest) -> LyricsResponse {
    let my_gen = FETCH_GEN.fetch_add(1, Ordering::SeqCst).wrapping_add(1);
    let key = matcher::cache_key(&req.artist, &req.title, req.duration_ms);
    let saved_offset = cache::get_track_offset(&key).unwrap_or(0);

    // 1. Offline cache lookup (always allowed when feature is enabled)
    if let Some(hit) = cache::get(&key) {
        tracing::info!(
            target: "nexora::lyrics",
            track_key = %key,
            status = %hit.status,
            source = %hit.source,
            "Lyrics cache hit"
        );
        return LyricsResponse {
            track_key: key,
            status: hit.status,
            source: hit.source,
            from_cache: true,
            lines: hit.lines,
            plain_lyrics: hit.plain_lyrics,
            has_word_timing: hit.has_word_timing,
            track_offset_ms: saved_offset,
            error: None,
        };
    }

    // 2. Strict privacy consent gate: zero network requests without explicit consent
    if !req.consent_given || !req.allow_network {
        return LyricsResponse {
            track_key: key,
            status: if !req.consent_given {
                "consent_required".to_string()
            } else {
                "not_found".to_string()
            },
            source: "none".to_string(),
            from_cache: false,
            lines: vec![],
            plain_lyrics: None,
            has_word_timing: false,
            track_offset_ms: saved_offset,
            error: None,
        };
    }

    let duration_sec = if req.duration_ms > 5_000 {
        Some(req.duration_ms as f64 / 1000.0)
    } else {
        None
    };
    let tol = req.duration_tolerance_sec.clamp(0.5, 10.0);

    let sources = if req.sources.is_empty() {
        default_sources()
    } else {
        req.sources
    };

    let mut last_err: Option<String> = None;
    for src in &sources {
        if FETCH_GEN.load(Ordering::Relaxed) != my_gen {
            return LyricsResponse {
                track_key: key,
                status: "cancelled".to_string(),
                source: "none".to_string(),
                from_cache: false,
                lines: vec![],
                plain_lyrics: None,
                has_word_timing: false,
                track_offset_ms: saved_offset,
                error: None,
            };
        }

        let res = match src.as_str() {
            "lrclib" => client::fetch_lrclib(
                &req.title,
                &req.artist,
                &req.album,
                duration_sec,
                tol,
                &FETCH_GEN,
                my_gen,
            ),
            "musixmatch" => match load_musixmatch_api_key() {
                Some(api_key) if !api_key.is_empty() => {
                    client::fetch_musixmatch(&req.title, &req.artist, &api_key, &FETCH_GEN, my_gen)
                }
                _ => Ok(None),
            },
            _ => Ok(None),
        };

        match res {
            Ok(Some(raw)) => {
                let cached = build_cached_entry(raw);
                tracing::info!(
                    target: "nexora::lyrics",
                    track_key = %key,
                    status = %cached.status,
                    source = %cached.source,
                    lines = cached.lines.len(),
                    "Lyrics matched and cached"
                );
                cache::put(key.clone(), cached.clone());
                return LyricsResponse {
                    track_key: key,
                    status: cached.status,
                    source: cached.source,
                    from_cache: false,
                    lines: cached.lines,
                    plain_lyrics: cached.plain_lyrics,
                    has_word_timing: cached.has_word_timing,
                    track_offset_ms: saved_offset,
                    error: None,
                };
            }
            Ok(None) => {}
            Err(e) if e == "cancelled" => {
                return LyricsResponse {
                    track_key: key,
                    status: "cancelled".to_string(),
                    source: "none".to_string(),
                    from_cache: false,
                    lines: vec![],
                    plain_lyrics: None,
                    has_word_timing: false,
                    track_offset_ms: saved_offset,
                    error: None,
                };
            }
            Err(e) => {
                tracing::warn!(target: "nexora::lyrics", source = %src, error = %e, "Lyrics fetch failed");
                last_err = Some(e);
            }
        }
    }

    // Store 24h negative cache only if no transient network error occurred
    if last_err.is_none() {
        cache::put(
            key.clone(),
            CachedLyrics {
                status: "not_found".to_string(),
                source: "none".to_string(),
                lines: vec![],
                plain_lyrics: None,
                has_word_timing: false,
                fetched_at_unix: 0,
                last_accessed_unix: 0,
            },
        );
    }

    LyricsResponse {
        track_key: key,
        status: if last_err.is_some() {
            "error".to_string()
        } else {
            "not_found".to_string()
        },
        source: "none".to_string(),
        from_cache: false,
        lines: vec![],
        plain_lyrics: None,
        has_word_timing: false,
        track_offset_ms: saved_offset,
        error: last_err,
    }
}

fn build_cached_entry(raw: client::FetchedLyricsRaw) -> CachedLyrics {
    if raw.instrumental {
        return CachedLyrics {
            status: "instrumental".to_string(),
            source: raw.source,
            lines: vec![],
            plain_lyrics: None,
            has_word_timing: false,
            fetched_at_unix: 0,
            last_accessed_unix: 0,
        };
    }

    if let Some(synced) = raw.synced_lyrics.as_deref() {
        let parsed = parse_lrc(synced);
        if !parsed.lines.is_empty() {
            return CachedLyrics {
                status: "synced".to_string(),
                source: raw.source,
                lines: parsed.lines,
                plain_lyrics: raw.plain_lyrics,
                has_word_timing: parsed.has_word_timing,
                fetched_at_unix: 0,
                last_accessed_unix: 0,
            };
        }
    }

    if let Some(plain) = raw.plain_lyrics.filter(|s| !s.trim().is_empty()) {
        return CachedLyrics {
            status: "plain".to_string(),
            source: raw.source,
            lines: vec![],
            plain_lyrics: Some(plain),
            has_word_timing: false,
            fetched_at_unix: 0,
            last_accessed_unix: 0,
        };
    }

    CachedLyrics {
        status: "not_found".to_string(),
        source: raw.source,
        lines: vec![],
        plain_lyrics: None,
        has_word_timing: false,
        fetched_at_unix: 0,
        last_accessed_unix: 0,
    }
}

// --- Optional Musixmatch API key storage (Windows Credential Manager) ---

#[cfg(target_os = "windows")]
const KEYRING_SERVICE: &str = "Nexora.Lyrics";
#[cfg(target_os = "windows")]
const KEYRING_USER: &str = "musixmatch_api_key";

#[cfg(target_os = "windows")]
pub fn set_musixmatch_api_key(key: &str) -> Result<(), String> {
    let entry =
        keyring::Entry::new(KEYRING_SERVICE, KEYRING_USER).map_err(|e| format!("keyring: {e}"))?;
    entry
        .set_password(key.trim())
        .map_err(|e| format!("save key: {e}"))
}

#[cfg(not(target_os = "windows"))]
pub fn set_musixmatch_api_key(_key: &str) -> Result<(), String> {
    Ok(())
}

#[cfg(target_os = "windows")]
pub fn delete_musixmatch_api_key() -> Result<(), String> {
    let entry =
        keyring::Entry::new(KEYRING_SERVICE, KEYRING_USER).map_err(|e| format!("keyring: {e}"))?;
    match entry.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        Err(e) => Err(format!("delete key: {e}")),
    }
}

#[cfg(not(target_os = "windows"))]
pub fn delete_musixmatch_api_key() -> Result<(), String> {
    Ok(())
}

#[cfg(target_os = "windows")]
pub fn load_musixmatch_api_key() -> Option<String> {
    let entry = keyring::Entry::new(KEYRING_SERVICE, KEYRING_USER).ok()?;
    entry.get_password().ok().filter(|s| !s.trim().is_empty())
}

#[cfg(not(target_os = "windows"))]
pub fn load_musixmatch_api_key() -> Option<String> {
    None
}

pub fn has_musixmatch_api_key() -> bool {
    load_musixmatch_api_key().is_some()
}
