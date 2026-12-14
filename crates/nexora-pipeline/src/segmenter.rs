//! Punctuation-first, pause-aware, clause-boundary sentence segmenter.
//!
//! Priority order (never hard-cuts mid-sentence at 4.2s or 5s):
//! 1. Cut at terminal punctuation (`.`, `!`, `?`, `…`), ignoring abbreviations/decimals.
//! 2. Cut at a speech pause (`pause_ms >= pause_threshold_ms`) once `min_pause_words` exist.
//! 3. Force a cut ONLY above `max_words` or `max_chars`, choosing the nearest clause
//!    boundary (`,`, `;`, `:`, `—`, or conjunctions like `and`, `but`, `so`, `because`).

/// Tunable bounds for the real-time sentence segmenter.
#[derive(Debug, Clone)]
pub struct SegmenterConfig {
    pub pause_threshold_ms: u64,
    pub min_pause_words: usize,
    pub max_words: usize,
    pub max_chars: usize,
}

impl Default for SegmenterConfig {
    fn default() -> Self {
        Self {
            pause_threshold_ms: 450,
            min_pause_words: 3,
            max_words: 22,
            max_chars: 140,
        }
    }
}

const ABBREVIATIONS: &[&str] = &[
    "mr.", "mrs.", "ms.", "dr.", "prof.", "st.", "vs.", "etc.", "e.g.", "i.e.", "u.s.", "v1.",
    "v2.", "v3.", "v4.",
];

const CLAUSE_CONJUNCTIONS: &[&str] = &[
    "and", "but", "so", "because", "then", "while", "which", "that", "although", "however",
    "unless", "before", "after",
];

pub struct SentenceSegmenter {
    cfg: SegmenterConfig,
    buffer: String,
}

impl SentenceSegmenter {
    pub fn new(cfg: SegmenterConfig) -> Self {
        Self {
            cfg,
            buffer: String::new(),
        }
    }

    /// Push newly committed English text and observed trailing silence (`pause_ms`).
    /// Returns zero or more finalized sentences ready for MT.
    pub fn push_text(&mut self, incoming: &str, pause_ms: u64) -> Vec<String> {
        let trimmed = incoming.trim();
        if !trimmed.is_empty() {
            if !self.buffer.is_empty() {
                self.buffer.push(' ');
            }
            self.buffer.push_str(trimmed);
        }

        let mut emitted = Vec::new();

        // 1. Cut at terminal punctuation first
        while let Some(cut_idx) = Self::find_terminal_punctuation(&self.buffer) {
            let head = self.buffer[..cut_idx].trim().to_string();
            let tail = self.buffer[cut_idx..].trim_start().to_string();
            self.buffer = tail;
            if !head.is_empty() {
                emitted.push(head);
            }
        }

        // 2. Cut at a natural pause if enough words accumulated
        let word_count = self.buffer.split_whitespace().count();
        if pause_ms >= self.cfg.pause_threshold_ms && word_count >= self.cfg.min_pause_words {
            let sentence = std::mem::take(&mut self.buffer).trim().to_string();
            if !sentence.is_empty() {
                emitted.push(sentence);
            }
            return emitted;
        }

        // 3. Force cut at a clause boundary ONLY when exceeding max length
        while self.exceeds_max() {
            let cut_idx = self.find_clause_boundary();
            let head = self.buffer[..cut_idx].trim().to_string();
            let tail = self.buffer[cut_idx..].trim_start().to_string();
            self.buffer = tail;
            if !head.is_empty() {
                emitted.push(head);
            } else {
                break;
            }
        }

        emitted
    }

    /// Flush any remaining buffered text at end-of-stream.
    pub fn flush(&mut self) -> Option<String> {
        let s = std::mem::take(&mut self.buffer).trim().to_string();
        if s.is_empty() {
            None
        } else {
            Some(s)
        }
    }

    fn exceeds_max(&self) -> bool {
        self.buffer.split_whitespace().count() > self.cfg.max_words
            || self.buffer.chars().count() > self.cfg.max_chars
    }

    fn find_terminal_punctuation(text: &str) -> Option<usize> {
        let bytes = text.as_bytes();
        for (idx, ch) in text.char_indices() {
            if !matches!(ch, '.' | '!' | '?' | '…') {
                continue;
            }
            let end = idx + ch.len_utf8();
            // Must be at end of string or followed by whitespace/quote
            let next_ok = end == bytes.len()
                || text[end..]
                    .chars()
                    .next()
                    .map(|c| c.is_whitespace() || matches!(c, '"' | '\'' | ')'))
                    .unwrap_or(true);
            if !next_ok {
                // Decimal or version number like 3.14 or v2.4
                continue;
            }
            if ch == '.' {
                let word = text[..end]
                    .split_whitespace()
                    .last()
                    .unwrap_or("")
                    .to_ascii_lowercase();
                if ABBREVIATIONS.contains(&word.as_str()) {
                    continue;
                }
            }
            return Some(end);
        }
        None
    }

    fn find_clause_boundary(&self) -> usize {
        // Search backwards from a safe target window for comma/semicolon/colon/em-dash
        let mut best_punct: Option<usize> = None;
        let mut best_conj: Option<usize> = None;

        let mut words_seen = 0usize;
        let mut in_word = false;
        let mut word_start = 0usize;

        for (idx, ch) in self.buffer.char_indices() {
            if matches!(ch, ',' | ';' | ':' | '—') && words_seen >= 6 && words_seen <= self.cfg.max_words {
                best_punct = Some(idx + ch.len_utf8());
            }
            if ch.is_whitespace() {
                if in_word {
                    let w = self.buffer[word_start..idx].to_ascii_lowercase();
                    if words_seen >= 8
                        && words_seen <= self.cfg.max_words
                        && CLAUSE_CONJUNCTIONS.contains(&w.as_str())
                    {
                        best_conj = Some(word_start);
                    }
                    in_word = false;
                }
            } else if !in_word {
                in_word = true;
                word_start = idx;
                words_seen += 1;
            }
        }

        if let Some(p) = best_punct {
            return p;
        }
        if let Some(c) = best_conj {
            return c;
        }

        // Fallback: split at max_words whitespace boundary
        let mut count = 0usize;
        for (idx, ch) in self.buffer.char_indices() {
            if ch.is_whitespace() {
                count += 1;
                if count >= self.cfg.max_words {
                    return idx;
                }
            }
        }
        self.buffer.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cuts_on_terminal_punctuation_but_preserves_abbreviations_and_decimals() {
        let mut seg = SentenceSegmenter::new(SegmenterConfig::default());
        let out = seg.push_text("Dr. Smith released version 2.4 today! Are you ready?", 0);
        assert_eq!(
            out,
            vec![
                "Dr. Smith released version 2.4 today!",
                "Are you ready?"
            ]
        );
        assert_eq!(seg.flush(), None);
    }

    #[test]
    fn cuts_on_pause_when_no_punctuation() {
        let mut seg = SentenceSegmenter::new(SegmenterConfig::default());
        assert!(seg.push_text("he is one shot behind crate", 100).is_empty());
        let out = seg.push_text("", 500);
        assert_eq!(out, vec!["he is one shot behind crate"]);
    }

    #[test]
    fn forces_cut_at_clause_boundary_above_max_words() {
        let mut seg = SentenceSegmenter::new(SegmenterConfig {
            max_words: 10,
            max_chars: 200,
            ..Default::default()
        });
        let long = "we tried to push the site early, but their sniper was holding the exact angle from spawn";
        let out = seg.push_text(long, 0);
        assert_eq!(out.len(), 1);
        assert!(
            out[0].ends_with(','),
            "Expected clause-boundary cut at comma, got: {}",
            out[0]
        );
        assert!(seg.flush().unwrap().starts_with("but their sniper"));
    }
}
