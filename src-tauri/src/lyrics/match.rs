//! Track title / artist normalization, query generation, and candidate scoring
//! for matching Spotify & GSMTC metadata against LRCLIB / Musixmatch results.

use unicode_normalization::UnicodeNormalization;

#[derive(Debug, Clone)]
pub struct CandidateTrack {
    pub track_name: String,
    pub artist_name: String,
    pub album_name: String,
    pub duration_sec: Option<f64>,
    pub has_synced: bool,
    pub has_plain: bool,
    pub instrumental: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NormalizedQuery {
    pub title: String,
    pub artist: String,
    pub album: String,
}

/// Strip Spotify / streaming edition suffixes like `- Remastered 2011`,
/// `(feat. X)`, `[Live]`, `(Deluxe Edition)`, `(Radio Edit)`, etc.
pub fn clean_track_title(raw: &str) -> String {
    let s: String = raw.nfkc().collect();
    let mut out = s.trim().to_string();

    // 1. Strip parenthetical / bracketed noise segments
    out = strip_bracketed_noise(&out, '(', ')');
    out = strip_bracketed_noise(&out, '[', ']');

    // 2. Strip trailing dash/pipe edition suffixes (" - Remastered 2011", " - Single Version", etc.)
    for sep in [" - ", " — ", " – ", " | "] {
        if let Some((head, tail)) = out.split_once(sep) {
            if is_edition_noise(tail) && !head.trim().is_empty() {
                out = head.trim().to_string();
            }
        }
    }

    collapse_spaces(&out)
}

/// Normalize artist string: strip primary/featured artist separators when needed.
pub fn clean_artist_name(raw: &str) -> String {
    let s: String = raw.nfkc().collect();
    let mut out = strip_bracketed_noise(s.trim(), '(', ')');
    out = strip_bracketed_noise(&out, '[', ']');
    collapse_spaces(&out)
}

/// Return just the primary (first) artist for fallback search queries.
pub fn primary_artist(raw: &str) -> String {
    let cleaned = clean_artist_name(raw);
    for sep in [
        ", ",
        " feat. ",
        " ft. ",
        " featuring ",
        " & ",
        " x ",
        " / ",
        "; ",
    ] {
        if let Some((first, _)) = split_once_case_insensitive(&cleaned, sep) {
            if !first.trim().is_empty() {
                return first.trim().to_string();
            }
        }
    }
    cleaned
}

/// Canonical comparison key: NFKC, lowercase, punctuation stripped, spaces collapsed.
pub fn normalize_for_compare(raw: &str) -> String {
    let nfkc: String = raw.nfkc().collect();
    let mut out = String::with_capacity(nfkc.len());
    let mut last_space = true;
    for ch in nfkc.chars() {
        if ch.is_alphanumeric() {
            for lc in ch.to_lowercase() {
                out.push(lc);
            }
            last_space = false;
        } else if !last_space {
            out.push(' ');
            last_space = true;
        }
    }
    out.trim().to_string()
}

/// Canonical cache key for a track (duration bucketed to nearest 2 seconds).
pub fn cache_key(artist: &str, title: &str, duration_ms: u64) -> String {
    let a = normalize_for_compare(&primary_artist(artist));
    let t = normalize_for_compare(&clean_track_title(title));
    let dur_bucket = (duration_ms / 2_000) * 2;
    format!("{a}|{t}|{dur_bucket}")
}

/// Build ordered candidate queries from most specific to cleanest fallback.
pub fn build_candidate_queries(title: &str, artist: &str, album: &str) -> Vec<NormalizedQuery> {
    let mut queries = Vec::new();
    let raw_t = collapse_spaces(&title.nfkc().collect::<String>());
    let raw_a = collapse_spaces(&artist.nfkc().collect::<String>());
    let raw_al = collapse_spaces(&album.nfkc().collect::<String>());

    let clean_t = clean_track_title(&raw_t);
    let clean_a = clean_artist_name(&raw_a);
    let prim_a = primary_artist(&raw_a);

    let mut push_unique = |t: String, a: String, al: String| {
        if t.is_empty() {
            return;
        }
        let q = NormalizedQuery {
            title: t,
            artist: a,
            album: al,
        };
        if !queries.contains(&q) {
            queries.push(q);
        }
    };

    // 1. Exact cleaned title + cleaned artist + album
    push_unique(clean_t.clone(), clean_a.clone(), raw_al.clone());
    // 2. Original title + original artist + album (if different)
    push_unique(raw_t, raw_a, raw_al);
    // 3. Cleaned title + primary artist (no album)
    push_unique(clean_t, prim_a, String::new());

    queries
}

/// Score a candidate against the playing track. Returns `None` if rejected
/// (duration outside tolerance or normalized title mismatch).
pub fn score_candidate(
    playing_title: &str,
    playing_artist: &str,
    playing_album: &str,
    playing_duration_sec: Option<f64>,
    duration_tolerance_sec: f64,
    cand: &CandidateTrack,
) -> Option<f64> {
    // 1. Duration gate (when both durations are known)
    let mut duration_bonus = 0.0;
    if let (Some(p_dur), Some(c_dur)) = (playing_duration_sec, cand.duration_sec) {
        if p_dur > 5.0 && c_dur > 5.0 {
            let diff = (p_dur - c_dur).abs();
            if diff > duration_tolerance_sec {
                return None;
            }
            duration_bonus = (1.0 - diff / duration_tolerance_sec.max(0.5)) * 25.0;
        }
    }

    // 2. Normalized title match gate
    let p_title = normalize_for_compare(&clean_track_title(playing_title));
    let c_title = normalize_for_compare(&clean_track_title(&cand.track_name));
    if p_title.is_empty() || c_title.is_empty() {
        return None;
    }
    let title_score = if p_title == c_title {
        50.0
    } else if c_title.contains(&p_title) || p_title.contains(&c_title) {
        let ratio =
            (p_title.len().min(c_title.len()) as f64) / (p_title.len().max(c_title.len()) as f64);
        if ratio < 0.72 {
            return None;
        }
        38.0 * ratio
    } else {
        return None;
    };

    // 3. Artist match bonus
    let p_artist = normalize_for_compare(&primary_artist(playing_artist));
    let c_artist = normalize_for_compare(&primary_artist(&cand.artist_name));
    let artist_score = if !p_artist.is_empty() && p_artist == c_artist {
        30.0
    } else if !p_artist.is_empty() && (c_artist.contains(&p_artist) || p_artist.contains(&c_artist))
    {
        20.0
    } else {
        0.0
    };

    // 4. Album match bonus
    let p_album = normalize_for_compare(playing_album);
    let c_album = normalize_for_compare(&cand.album_name);
    let album_score = if !p_album.is_empty() && p_album == c_album {
        10.0
    } else {
        0.0
    };

    // 5. Prefer synced lyrics > instrumental > plain
    let quality_score = if cand.has_synced {
        40.0
    } else if cand.instrumental {
        25.0
    } else if cand.has_plain {
        15.0
    } else {
        return None;
    };

    Some(title_score + artist_score + album_score + duration_bonus + quality_score)
}

fn strip_bracketed_noise(s: &str, open: char, close: char) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(o_idx) = rest.find(open) {
        out.push_str(&rest[..o_idx]);
        let after = &rest[o_idx + open.len_utf8()..];
        let Some(c_idx) = after.find(close) else {
            out.push_str(&rest[o_idx..]);
            rest = "";
            break;
        };
        let inside = &after[..c_idx];
        if !is_edition_noise(inside) {
            out.push(open);
            out.push_str(inside);
            out.push(close);
        }
        rest = &after[c_idx + close.len_utf8()..];
    }
    out.push_str(rest);
    out
}

fn is_edition_noise(segment: &str) -> bool {
    let l = segment.trim().to_ascii_lowercase();
    const KEYWORDS: &[&str] = &[
        "remaster",
        "feat.",
        "feat ",
        "ft.",
        "ft ",
        "featuring",
        "with ",
        "live",
        "deluxe",
        "expanded",
        "anniversary",
        "radio edit",
        "single version",
        "album version",
        "bonus track",
        "explicit",
        "clean",
        "mono",
        "stereo",
        "acoustic",
        "official",
        "audio",
        "video",
        "lyric",
    ];
    KEYWORDS.iter().any(|kw| l.contains(kw))
}

fn split_once_case_insensitive<'a>(haystack: &'a str, needle: &str) -> Option<(&'a str, &'a str)> {
    let h_low = haystack.to_ascii_lowercase();
    let n_low = needle.to_ascii_lowercase();
    let idx = h_low.find(&n_low)?;
    Some((&haystack[..idx], &haystack[idx + needle.len()..]))
}

fn collapse_spaces(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cleans_realistic_spotify_titles() {
        assert_eq!(
            clean_track_title("Bohemian Rhapsody - Remastered 2011"),
            "Bohemian Rhapsody"
        );
        assert_eq!(
            clean_track_title("Blinding Lights (feat. Rosalía) [Live]"),
            "Blinding Lights"
        );
        assert_eq!(
            clean_track_title("Hotel California (2013 Remaster) - Deluxe Edition"),
            "Hotel California"
        );
    }

    #[test]
    fn rejects_duration_mismatch_and_prefers_synced() {
        let synced = CandidateTrack {
            track_name: "Bohemian Rhapsody".into(),
            artist_name: "Queen".into(),
            album_name: "A Night at the Opera".into(),
            duration_sec: Some(354.5),
            has_synced: true,
            has_plain: true,
            instrumental: false,
        };
        let plain = CandidateTrack {
            has_synced: false,
            ..synced.clone()
        };
        let wrong_dur = CandidateTrack {
            duration_sec: Some(362.0),
            ..synced.clone()
        };

        let s1 = score_candidate(
            "Bohemian Rhapsody - Remastered 2011",
            "Queen",
            "A Night at the Opera",
            Some(355.0),
            2.0,
            &synced,
        );
        let s2 = score_candidate(
            "Bohemian Rhapsody - Remastered 2011",
            "Queen",
            "A Night at the Opera",
            Some(355.0),
            2.0,
            &plain,
        );
        let s3 = score_candidate(
            "Bohemian Rhapsody - Remastered 2011",
            "Queen",
            "A Night at the Opera",
            Some(355.0),
            2.0,
            &wrong_dur,
        );

        assert!(s1.unwrap() > s2.unwrap());
        assert!(s3.is_none());
    }
}
