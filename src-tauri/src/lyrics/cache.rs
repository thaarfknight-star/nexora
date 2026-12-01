//! Local offline LRU cache (~1000 tracks) + 24h negative cache + per-track offset store.
//!
//! Stored atomically in `<app_data_dir>/lyrics-cache.json`. Lyrics are cached strictly
//! for the local user's private display — never redistributed or exported.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use super::lrc::LyricLine;

const MAX_CACHE_ENTRIES: usize = 1000;
const NEGATIVE_TTL_SECS: u64 = 24 * 60 * 60;
const CACHE_FILE_NAME: &str = "lyrics-cache.json";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CachedLyrics {
    pub status: String, // "synced" | "plain" | "instrumental" | "not_found"
    pub source: String, // "LRCLIB" | "Musixmatch" | "none"
    pub lines: Vec<LyricLine>,
    pub plain_lyrics: Option<String>,
    pub has_word_timing: bool,
    pub fetched_at_unix: u64,
    pub last_accessed_unix: u64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct CacheFile {
    entries: HashMap<String, CachedLyrics>,
    track_offsets_ms: HashMap<String, i32>,
}

#[derive(Debug, Clone, Serialize)]
pub struct LyricsCacheStats {
    pub total_entries: usize,
    pub synced_entries: usize,
    pub negative_entries: usize,
    pub saved_offsets: usize,
}

struct CacheState {
    path: Option<PathBuf>,
    data: CacheFile,
    loaded: bool,
}

static CACHE: OnceLock<Mutex<CacheState>> = OnceLock::new();

fn state() -> &'static Mutex<CacheState> {
    CACHE.get_or_init(|| {
        Mutex::new(CacheState {
            path: None,
            data: CacheFile::default(),
            loaded: false,
        })
    })
}

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Point the cache at `<app_data_dir>/lyrics-cache.json` and load existing entries.
pub fn init_dir(dir: &Path) {
    let mut guard = state().lock().unwrap_or_else(|e| e.into_inner());
    let path = dir.join(CACHE_FILE_NAME);
    guard.path = Some(path.clone());
    if !guard.loaded {
        if let Ok(raw) = std::fs::read_to_string(&path) {
            if let Ok(parsed) = serde_json::from_str::<CacheFile>(&raw) {
                guard.data = parsed;
            }
        }
        guard.loaded = true;
    }
}

/// Look up a track in the local cache. Expired negative entries (>24h) return `None`.
pub fn get(key: &str) -> Option<CachedLyrics> {
    let mut guard = state().lock().unwrap_or_else(|e| e.into_inner());
    let now = now_unix();
    let entry = guard.data.entries.get_mut(key)?;
    if entry.status == "not_found" && now.saturating_sub(entry.fetched_at_unix) >= NEGATIVE_TTL_SECS
    {
        guard.data.entries.remove(key);
        persist_locked(&guard);
        return None;
    }
    entry.last_accessed_unix = now;
    Some(entry.clone())
}

/// Insert or update an entry, enforcing the ~1000-track LRU budget.
pub fn put(key: String, mut entry: CachedLyrics) {
    let mut guard = state().lock().unwrap_or_else(|e| e.into_inner());
    let now = now_unix();
    if entry.fetched_at_unix == 0 {
        entry.fetched_at_unix = now;
    }
    entry.last_accessed_unix = now;
    guard.data.entries.insert(key, entry);
    evict_lru_locked(&mut guard.data.entries, MAX_CACHE_ENTRIES);
    persist_locked(&guard);
}

pub fn get_track_offset(key: &str) -> Option<i32> {
    let guard = state().lock().unwrap_or_else(|e| e.into_inner());
    guard.data.track_offsets_ms.get(key).copied()
}

pub fn set_track_offset(key: String, offset_ms: i32) {
    let mut guard = state().lock().unwrap_or_else(|e| e.into_inner());
    let clamped = offset_ms.clamp(-2000, 2000);
    if clamped == 0 {
        guard.data.track_offsets_ms.remove(&key);
    } else {
        guard.data.track_offsets_ms.insert(key, clamped);
    }
    persist_locked(&guard);
}

pub fn clear() {
    let mut guard = state().lock().unwrap_or_else(|e| e.into_inner());
    guard.data.entries.clear();
    persist_locked(&guard);
}

pub fn stats() -> LyricsCacheStats {
    let guard = state().lock().unwrap_or_else(|e| e.into_inner());
    let total_entries = guard.data.entries.len();
    let synced_entries = guard
        .data
        .entries
        .values()
        .filter(|e| e.status == "synced")
        .count();
    let negative_entries = guard
        .data
        .entries
        .values()
        .filter(|e| e.status == "not_found")
        .count();
    LyricsCacheStats {
        total_entries,
        synced_entries,
        negative_entries,
        saved_offsets: guard.data.track_offsets_ms.len(),
    }
}

fn evict_lru_locked(map: &mut HashMap<String, CachedLyrics>, max_len: usize) {
    while map.len() > max_len {
        let oldest_key = map
            .iter()
            .min_by_key(|(_, v)| v.last_accessed_unix)
            .map(|(k, _)| k.clone());
        if let Some(k) = oldest_key {
            map.remove(&k);
        } else {
            break;
        }
    }
}

fn persist_locked(guard: &CacheState) {
    let Some(path) = &guard.path else {
        return;
    };
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(json) = serde_json::to_string(&guard.data) {
        let tmp = path.with_extension("json.tmp");
        if std::fs::write(&tmp, json).is_ok() {
            let _ = std::fs::rename(&tmp, path);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lru_eviction_keeps_most_recent() {
        let mut map = HashMap::new();
        for i in 0..5u64 {
            map.insert(
                format!("k{i}"),
                CachedLyrics {
                    status: "synced".into(),
                    source: "LRCLIB".into(),
                    lines: vec![],
                    plain_lyrics: None,
                    has_word_timing: false,
                    fetched_at_unix: i,
                    last_accessed_unix: i,
                },
            );
        }
        evict_lru_locked(&mut map, 3);
        assert_eq!(map.len(), 3);
        assert!(!map.contains_key("k0"));
        assert!(!map.contains_key("k1"));
        assert!(map.contains_key("k4"));
    }
}
