//! Full LRC & Enhanced-LRC (ELRC) lyrics parser.
//!
//! Supports:
//! - Multiple timestamps per line (`[00:12.34][01:05.20]Chorus`)
//! - Global `[offset:±ms]` tag (positive = shift earlier, matching LRC spec)
//! - Centisecond (`[mm:ss.xx]`), millisecond (`[mm:ss.xxx]`), and colon (`[mm:ss:xx]`)
//! - Enhanced word-level karaoke timing tags (`<mm:ss.xx>word`)
//! - Empty timestamped lines preserved as instrumental/pause spacers
//! - Graceful handling of malformed lines and metadata headers (`[ar:]`, `[ti:]`, etc.)

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LyricWord {
    pub time_ms: u64,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LyricLine {
    pub time_ms: u64,
    pub text: String,
    #[serde(default)]
    pub words: Vec<LyricWord>,
    #[serde(default)]
    pub is_spacer: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ParsedLrc {
    pub lines: Vec<LyricLine>,
    pub offset_ms: i64,
    pub has_word_timing: bool,
}

/// Parse an LRC (or Enhanced LRC) document into sorted timestamped lines.
pub fn parse_lrc(input: &str) -> ParsedLrc {
    let mut offset_ms: i64 = 0;
    type RawLrcLine = (i64, String, Vec<(i64, String)>);
    let mut raw_lines: Vec<RawLrcLine> = Vec::new();
    let mut has_word_timing = false;

    for raw_line in input.lines() {
        let line = raw_line.trim().trim_start_matches('\u{feff}');
        if line.is_empty() {
            continue;
        }

        // Check global [offset:...] metadata tag
        if let Some(off) = parse_offset_tag(line) {
            offset_ms = off;
            continue;
        }

        // Extract one or more leading [mm:ss.xx] timestamps
        let (timestamps, rest) = extract_leading_timestamps(line);
        if timestamps.is_empty() {
            continue;
        }

        let (plain_text, words) = parse_enhanced_words(rest);
        if !words.is_empty() {
            has_word_timing = true;
        }

        for ts in timestamps {
            raw_lines.push((ts, plain_text.clone(), words.clone()));
        }
    }

    // Apply global [offset:] (LRC spec: positive offset shifts lyrics earlier -> subtract ms)
    let mut lines: Vec<LyricLine> = raw_lines
        .into_iter()
        .map(|(ts, text, raw_words)| {
            let adj_ts = (ts - offset_ms).max(0) as u64;
            let words: Vec<LyricWord> = raw_words
                .into_iter()
                .map(|(wt, wtext)| LyricWord {
                    time_ms: (wt - offset_ms).max(0) as u64,
                    text: wtext,
                })
                .collect();
            let is_spacer = text.trim().is_empty();
            LyricLine {
                time_ms: adj_ts,
                text: text.trim().to_string(),
                words,
                is_spacer,
            }
        })
        .collect();

    lines.sort_by_key(|l| l.time_ms);

    ParsedLrc {
        lines,
        offset_ms,
        has_word_timing,
    }
}

fn parse_offset_tag(line: &str) -> Option<i64> {
    if !(line.starts_with('[') && line.ends_with(']')) {
        return None;
    }
    let inner = &line[1..line.len() - 1];
    let (k, v) = inner.split_once(':')?;
    if k.trim().eq_ignore_ascii_case("offset") {
        v.trim().parse::<i64>().ok()
    } else {
        None
    }
}

fn extract_leading_timestamps(mut s: &str) -> (Vec<i64>, &str) {
    let mut out = Vec::new();
    while s.starts_with('[') {
        let Some(close) = s.find(']') else {
            break;
        };
        let tag = &s[1..close];
        if let Some(ms) = parse_timestamp_ms(tag) {
            out.push(ms);
            s = &s[close + 1..];
        } else {
            break;
        }
    }
    (out, s)
}

/// Parse `mm:ss`, `mm:ss.xx`, `mm:ss.xxx`, or `mm:ss:xx` into milliseconds.
pub fn parse_timestamp_ms(tag: &str) -> Option<i64> {
    let t = tag.trim();
    let (min_s, sec_part) = t.split_once(':')?;
    let mins: i64 = min_s.parse().ok()?;
    if !(0..=600).contains(&mins) {
        return None;
    }

    let (sec_s, frac_s) = if let Some(pair) = sec_part.split_once('.') {
        pair
    } else if let Some(pair) = sec_part.split_once(':') {
        pair
    } else {
        (sec_part, "")
    };

    let secs: i64 = sec_s.parse().ok()?;
    if !(0..60).contains(&secs) {
        return None;
    }

    let frac_ms: i64 = if frac_s.is_empty() {
        0
    } else {
        let digits: String = frac_s.chars().take_while(|c| c.is_ascii_digit()).collect();
        if digits.is_empty() {
            return None;
        }
        match digits.len() {
            1 => digits.parse::<i64>().ok()? * 100,
            2 => digits.parse::<i64>().ok()? * 10,
            _ => digits[..3].parse::<i64>().ok()?,
        }
    };

    Some(mins * 60_000 + secs * 1_000 + frac_ms)
}

/// Parse inline `<mm:ss.xx>word` karaoke tags if present, returning `(plain_text, words)`.
fn parse_enhanced_words(rest: &str) -> (String, Vec<(i64, String)>) {
    if !rest.contains('<') || !rest.contains('>') {
        return (rest.trim().to_string(), Vec::new());
    }

    let mut plain = String::with_capacity(rest.len());
    let mut words: Vec<(i64, String)> = Vec::new();
    let mut cursor = rest;
    let mut current_ts: Option<i64> = None;

    while let Some(open) = cursor.find('<') {
        let before = &cursor[..open];
        if !before.is_empty() {
            plain.push_str(before);
            if let Some(ts) = current_ts {
                words.push((ts, before.to_string()));
            }
        }
        let after_open = &cursor[open + 1..];
        let Some(close) = after_open.find('>') else {
            plain.push_str(&cursor[open..]);
            cursor = "";
            break;
        };
        let tag = &after_open[..close];
        if let Some(ms) = parse_timestamp_ms(tag) {
            current_ts = Some(ms);
        } else {
            // Not a timestamp tag; preserve literal text
            let lit = &cursor[open..open + 1 + close + 1];
            plain.push_str(lit);
            if let Some(ts) = current_ts {
                words.push((ts, lit.to_string()));
            }
        }
        cursor = &after_open[close + 1..];
    }

    if !cursor.is_empty() {
        plain.push_str(cursor);
        if let Some(ts) = current_ts {
            words.push((ts, cursor.to_string()));
        }
    }

    (plain.trim().to_string(), words)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_multi_timestamp_and_sorts() {
        let lrc = "\
[ar:Test Artist]
[ti:Test Song]
[00:10.50][01:02.00]Chorus line
[00:05.00]First verse
[00:08.00]
";
        let parsed = parse_lrc(lrc);
        assert_eq!(parsed.lines.len(), 4);
        assert_eq!(parsed.lines[0].time_ms, 5_000);
        assert_eq!(parsed.lines[0].text, "First verse");
        assert!(parsed.lines[1].is_spacer);
        assert_eq!(parsed.lines[2].time_ms, 10_500);
        assert_eq!(parsed.lines[3].time_ms, 62_000);
        assert_eq!(parsed.lines[3].text, "Chorus line");
    }

    #[test]
    fn applies_global_offset_tag() {
        let lrc = "\
[offset:500]
[00:02.00]Shifted earlier
[00:00.20]Clamped to zero
";
        let parsed = parse_lrc(lrc);
        assert_eq!(parsed.offset_ms, 500);
        assert_eq!(parsed.lines[0].time_ms, 0);
        assert_eq!(parsed.lines[1].time_ms, 1_500);
    }

    #[test]
    fn parses_enhanced_word_level_karaoke_tags() {
        let lrc = "[00:12.00]<00:12.00>Hello <00:12.45>world <00:13.100>tonight";
        let parsed = parse_lrc(lrc);
        assert!(parsed.has_word_timing);
        assert_eq!(parsed.lines.len(), 1);
        assert_eq!(parsed.lines[0].text, "Hello world tonight");
        assert_eq!(parsed.lines[0].words.len(), 3);
        assert_eq!(parsed.lines[0].words[1].time_ms, 12_450);
        assert_eq!(parsed.lines[0].words[2].time_ms, 13_100);
    }

    #[test]
    fn ignores_malformed_lines_without_panicking() {
        let lrc = "\
not a timestamp
[99:99.99]invalid seconds
[abc:def]garbage
[00:01.250]Valid millisecond line
[00:02:50]Valid colon centisecond
";
        let parsed = parse_lrc(lrc);
        assert_eq!(parsed.lines.len(), 2);
        assert_eq!(parsed.lines[0].time_ms, 1_250);
        assert_eq!(parsed.lines[1].time_ms, 2_500);
    }
}
