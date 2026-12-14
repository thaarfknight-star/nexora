//! Word Error Rate (WER) evaluation utilities for Phase 3 STT benchmarking.

use serde::{Deserialize, Serialize};
use std::fs::File;
use std::io::{BufRead, BufReader};
use std::path::Path;

/// One entry in a WER benchmark manifest (`{"wav": "...", "ref_en": "..."}`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WerManifestItem {
    pub wav: String,
    pub ref_en: String,
}

/// Per-clip WER breakdown.
#[derive(Debug, Clone, Serialize)]
pub struct WerClipScore {
    pub wav: String,
    pub ref_words: usize,
    pub edits: usize,
    pub wer: f64,
    pub hyp_en: String,
    pub latency_ms: f64,
}

/// Normalize English text for fair WER comparison (lowercase, strip punctuation).
pub fn normalize_for_wer(text: &str) -> Vec<String> {
    text.split_whitespace()
        .map(|w| {
            w.chars()
                .filter(|c| c.is_alphanumeric() || *c == '\'')
                .collect::<String>()
                .to_ascii_lowercase()
        })
        .filter(|w| !w.is_empty())
        .collect()
}

/// Compute Levenshtein edit distance at the word level and return `(edits, ref_len, wer)`.
pub fn word_error_rate(reference: &str, hypothesis: &str) -> (usize, usize, f64) {
    let r = normalize_for_wer(reference);
    let h = normalize_for_wer(hypothesis);
    if r.is_empty() {
        return (h.len(), 0, if h.is_empty() { 0.0 } else { 1.0 });
    }
    let m = r.len();
    let n = h.len();
    let mut prev: Vec<usize> = (0..=n).collect();
    let mut curr = vec![0usize; n + 1];

    for i in 1..=m {
        curr[0] = i;
        for j in 1..=n {
            let cost = usize::from(r[i - 1] != h[j - 1]);
            curr[j] = (prev[j] + 1)
                .min(curr[j - 1] + 1)
                .min(prev[j - 1] + cost);
        }
        std::mem::swap(&mut prev, &mut curr);
    }

    let edits = prev[n];
    let wer = edits as f64 / m as f64;
    (edits, m, wer)
}

/// Load a JSONL WER manifest.
pub fn load_wer_manifest(path: &Path) -> Result<Vec<WerManifestItem>, String> {
    let file = File::open(path)
        .map_err(|e| format!("Failed to open WER manifest {}: {e}", path.display()))?;
    let reader = BufReader::new(file);
    let mut out = Vec::new();
    for (idx, line) in reader.lines().enumerate() {
        let line = line.map_err(|e| format!("Read error at line {}: {e}", idx + 1))?;
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let item: WerManifestItem = serde_json::from_str(trimmed)
            .map_err(|e| format!("JSON parse error at line {}: {e}", idx + 1))?;
        out.push(item);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wer_exact_and_one_substitution() {
        let (e0, n0, w0) = word_error_rate("Push B site now!", "push b site now");
        assert_eq!((e0, n0), (0, 4));
        assert!((w0 - 0.0).abs() < f64::EPSILON);

        let (e1, n1, w1) = word_error_rate("Push B site now", "Push A site now");
        assert_eq!((e1, n1), (1, 4));
        assert!((w1 - 0.25).abs() < 1e-6);
    }
}
