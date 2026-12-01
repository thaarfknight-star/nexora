//! Legal, stable lyrics network clients:
//! - Primary: LRCLIB (`https://lrclib.net/api/get` + `/api/search`)
//! - Optional secondary: Musixmatch (`https://api.musixmatch.com/ws/1.1/...`),
//!   ONLY when the user explicitly supplies their own API key in Settings.
//!
//! No website scraping, no private Spotify endpoints, no cookies or tokens.
//! Only artist, title, album, and duration are transmitted.

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use reqwest::blocking::Client;
use serde::Deserialize;

use super::matcher::{build_candidate_queries, score_candidate, CandidateTrack};

const USER_AGENT: &str = concat!(
    "Nexora/",
    env!("CARGO_PKG_VERSION"),
    " (https://github.com/thaarfknight-star/nexora)"
);

#[derive(Debug, Clone)]
pub struct FetchedLyricsRaw {
    pub source: String,
    pub synced_lyrics: Option<String>,
    pub plain_lyrics: Option<String>,
    pub instrumental: bool,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct LrclibItem {
    #[serde(default)]
    track_name: String,
    #[serde(default)]
    artist_name: String,
    #[serde(default)]
    album_name: String,
    duration: Option<f64>,
    #[serde(default)]
    instrumental: bool,
    synced_lyrics: Option<String>,
    plain_lyrics: Option<String>,
}

fn build_client() -> Result<Client, String> {
    Client::builder()
        .user_agent(USER_AGENT)
        .timeout(Duration::from_secs(7))
        .connect_timeout(Duration::from_secs(4))
        .build()
        .map_err(|e| format!("HTTP client build failed: {e}"))
}

fn get_with_retry(
    client: &Client,
    url: &str,
    params: &[(&str, String)],
    gen_counter: &AtomicU64,
    my_gen: u64,
) -> Result<Option<String>, String> {
    let mut backoff_ms = 300u64;
    for attempt in 0..3 {
        if gen_counter.load(Ordering::Relaxed) != my_gen {
            return Err("cancelled".to_string());
        }
        let resp = client.get(url).query(params).send();
        match resp {
            Ok(r) => {
                let code = r.status().as_u16();
                if code == 200 {
                    return r.text().map(Some).map_err(|e| format!("read body: {e}"));
                }
                if code == 404 {
                    return Ok(None);
                }
                if (code == 429 || code >= 500) && attempt < 2 {
                    std::thread::sleep(Duration::from_millis(backoff_ms));
                    backoff_ms *= 2;
                    continue;
                }
                return Err(format!("HTTP {code}"));
            }
            Err(e) => {
                if attempt < 2 {
                    std::thread::sleep(Duration::from_millis(backoff_ms));
                    backoff_ms *= 2;
                    continue;
                }
                return Err(format!("network error: {e}"));
            }
        }
    }
    Ok(None)
}

/// Query LRCLIB `/api/get` first, then `/api/search` with candidate scoring.
pub fn fetch_lrclib(
    title: &str,
    artist: &str,
    album: &str,
    duration_sec: Option<f64>,
    duration_tolerance_sec: f64,
    gen_counter: &AtomicU64,
    my_gen: u64,
) -> Result<Option<FetchedLyricsRaw>, String> {
    let client = build_client()?;
    let queries = build_candidate_queries(title, artist, album);

    // 1. Direct /api/get on primary cleaned query when duration is available
    if let (Some(q0), Some(dur)) = (queries.first(), duration_sec) {
        if dur > 5.0 && !q0.artist.is_empty() {
            let mut params = vec![
                ("artist_name", q0.artist.clone()),
                ("track_name", q0.title.clone()),
                ("duration", format!("{}", dur.round() as i64)),
            ];
            if !q0.album.is_empty() {
                params.push(("album_name", q0.album.clone()));
            }
            if let Some(body) = get_with_retry(
                &client,
                "https://lrclib.net/api/get",
                &params,
                gen_counter,
                my_gen,
            )? {
                if let Ok(item) = serde_json::from_str::<LrclibItem>(&body) {
                    if item.instrumental
                        || item
                            .synced_lyrics
                            .as_deref()
                            .is_some_and(|s| !s.trim().is_empty())
                        || item
                            .plain_lyrics
                            .as_deref()
                            .is_some_and(|s| !s.trim().is_empty())
                    {
                        return Ok(Some(FetchedLyricsRaw {
                            source: "LRCLIB".to_string(),
                            synced_lyrics: item.synced_lyrics,
                            plain_lyrics: item.plain_lyrics,
                            instrumental: item.instrumental,
                        }));
                    }
                }
            }
        }
    }

    // 2. Fallback /api/search across candidate queries and pick highest-scored match
    let mut best: Option<(f64, LrclibItem)> = None;
    for q in queries {
        if gen_counter.load(Ordering::Relaxed) != my_gen {
            return Err("cancelled".to_string());
        }
        let mut params = vec![("track_name", q.title.clone())];
        if !q.artist.is_empty() {
            params.push(("artist_name", q.artist.clone()));
        }
        if let Some(body) = get_with_retry(
            &client,
            "https://lrclib.net/api/search",
            &params,
            gen_counter,
            my_gen,
        )? {
            if let Ok(items) = serde_json::from_str::<Vec<LrclibItem>>(&body) {
                for item in items {
                    let cand = CandidateTrack {
                        track_name: item.track_name.clone(),
                        artist_name: item.artist_name.clone(),
                        album_name: item.album_name.clone(),
                        duration_sec: item.duration,
                        has_synced: item
                            .synced_lyrics
                            .as_deref()
                            .is_some_and(|s| !s.trim().is_empty()),
                        has_plain: item
                            .plain_lyrics
                            .as_deref()
                            .is_some_and(|s| !s.trim().is_empty()),
                        instrumental: item.instrumental,
                    };
                    if let Some(sc) = score_candidate(
                        title,
                        artist,
                        album,
                        duration_sec,
                        duration_tolerance_sec,
                        &cand,
                    ) {
                        if best.as_ref().is_none_or(|(b_sc, _)| sc > *b_sc) {
                            best = Some((sc, item));
                        }
                    }
                }
            }
        }
        // Stop early once we have a high-confidence synced match
        if best
            .as_ref()
            .is_some_and(|(sc, item)| *sc >= 115.0 && item.synced_lyrics.is_some())
        {
            break;
        }
    }

    Ok(best.map(|(_, item)| FetchedLyricsRaw {
        source: "LRCLIB".to_string(),
        synced_lyrics: item.synced_lyrics,
        plain_lyrics: item.plain_lyrics,
        instrumental: item.instrumental,
    }))
}

/// Optional Musixmatch fallback using the user's own API key (plain lyrics via matcher.lyrics.get).
pub fn fetch_musixmatch(
    title: &str,
    artist: &str,
    api_key: &str,
    gen_counter: &AtomicU64,
    my_gen: u64,
) -> Result<Option<FetchedLyricsRaw>, String> {
    if api_key.trim().is_empty() {
        return Ok(None);
    }
    let client = build_client()?;
    let params = vec![
        ("q_track", title.to_string()),
        ("q_artist", artist.to_string()),
        ("apikey", api_key.trim().to_string()),
    ];
    let Some(body) = get_with_retry(
        &client,
        "https://api.musixmatch.com/ws/1.1/matcher.lyrics.get",
        &params,
        gen_counter,
        my_gen,
    )?
    else {
        return Ok(None);
    };
    let val: serde_json::Value =
        serde_json::from_str(&body).map_err(|e| format!("musixmatch parse: {e}"))?;
    let status = val["message"]["header"]["status_code"]
        .as_i64()
        .unwrap_or(0);
    if status != 200 {
        return Ok(None);
    }
    let lyrics_body = val["message"]["body"]["lyrics"]["lyrics_body"]
        .as_str()
        .unwrap_or("")
        .trim()
        .to_string();
    let instrumental = val["message"]["body"]["lyrics"]["instrumental"].as_i64() == Some(1);
    if instrumental {
        return Ok(Some(FetchedLyricsRaw {
            source: "Musixmatch".to_string(),
            synced_lyrics: None,
            plain_lyrics: None,
            instrumental: true,
        }));
    }
    if lyrics_body.is_empty() {
        return Ok(None);
    }
    Ok(Some(FetchedLyricsRaw {
        source: "Musixmatch".to_string(),
        synced_lyrics: None,
        plain_lyrics: Some(lyrics_body),
        instrumental: false,
    }))
}
