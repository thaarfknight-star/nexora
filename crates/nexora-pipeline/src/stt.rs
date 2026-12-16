//! Streaming STT commit policy (LocalAgreement-2) and in-process Whisper engine.
//!
//! - `LocalAgreementPolicy`: Commits a word prefix only once `n` consecutive streaming
//!   hypotheses agree on it (`n = 2` by default), eliminating partial-text flicker.
//! - `WhisperInProcessStt` (enabled with `--features stt-whisper`, using `whisper-rs 0.16.0`,
//!   Unlicense): loads `ggml-base.en.bin` or `ggml-small.en.bin` (`ggerganov/whisper.cpp`, MIT)
//!   once into RAM — zero HTTP server, zero `-ac 256`, zero child process per request.

/// Streaming prefix-commitment policy (Machacek et al., LocalAgreement-n).
#[derive(Debug, Clone)]
pub struct LocalAgreementPolicy {
    agreement_n: usize,
    committed_words: Vec<String>,
    recent_hypotheses: Vec<Vec<String>>,
}

impl LocalAgreementPolicy {
    pub fn new(agreement_n: usize) -> Self {
        Self {
            agreement_n: agreement_n.max(2),
            committed_words: Vec::new(),
            recent_hypotheses: Vec::new(),
        }
    }

    fn normalize_token(tok: &str) -> String {
        tok.trim_matches(|c: char| !c.is_alphanumeric() && c != '\'')
            .to_ascii_lowercase()
    }

    /// Push a new partial transcription hypothesis.
    /// Returns newly committed words (if any) that are now stable and immutable.
    pub fn push_hypothesis(&mut self, hypothesis: &str) -> Vec<String> {
        let words: Vec<String> = hypothesis
            .split_whitespace()
            .map(ToString::to_string)
            .collect();
        self.recent_hypotheses.push(words);
        if self.recent_hypotheses.len() > self.agreement_n {
            self.recent_hypotheses.remove(0);
        }
        if self.recent_hypotheses.len() < self.agreement_n {
            return Vec::new();
        }

        let min_len = self
            .recent_hypotheses
            .iter()
            .map(Vec::len)
            .min()
            .unwrap_or(0);

        let mut common = 0usize;
        for i in 0..min_len {
            let first = Self::normalize_token(&self.recent_hypotheses[0][i]);
            if !first.is_empty()
                && self.recent_hypotheses[1..]
                    .iter()
                    .all(|h| Self::normalize_token(&h[i]) == first)
            {
                common = i + 1;
            } else {
                break;
            }
        }

        if common > self.committed_words.len() {
            let latest = self.recent_hypotheses.last().unwrap();
            let newly_committed = latest[self.committed_words.len()..common].to_vec();
            self.committed_words.extend(newly_committed.iter().cloned());
            newly_committed
        } else {
            Vec::new()
        }
    }

    /// Commit any remaining uncommitted tail words at utterance end and reset state.
    pub fn flush(&mut self) -> Vec<String> {
        let tail = self
            .recent_hypotheses
            .last()
            .map(|latest| {
                if latest.len() > self.committed_words.len() {
                    latest[self.committed_words.len()..].to_vec()
                } else {
                    Vec::new()
                }
            })
            .unwrap_or_default();
        self.committed_words.clear();
        self.recent_hypotheses.clear();
        tail
    }

    pub fn committed_text(&self) -> String {
        self.committed_words.join(" ")
    }
}

#[cfg(feature = "stt-whisper")]
pub mod whisper {
    use super::*;
    use crate::{SpeechSegment, SttEngine};
    use std::path::Path;
    use whisper_rs::{FullParams, SamplingStrategy, WhisperContext, WhisperContextParameters};

    /// In-process `whisper.cpp` STT engine (`whisper-rs 0.16.0`, Unlicense).
    /// Loads model weights once and reuses a single `WhisperState` on the STT thread.
    pub struct WhisperInProcessStt {
        ctx: WhisperContext,
        threads: i32,
    }

    impl WhisperInProcessStt {
        pub fn from_file(model_path: &Path, threads: usize) -> Result<Self, String> {
            let path_str = model_path
                .to_str()
                .ok_or_else(|| "Invalid UTF-8 whisper model path".to_string())?;
            let ctx =
                WhisperContext::new_with_params(path_str, WhisperContextParameters::default())
                    .map_err(|e| {
                        format!(
                            "Failed to load whisper model {}: {e:?}",
                            model_path.display()
                        )
                    })?;
            Ok(Self {
                ctx,
                threads: threads.clamp(1, 8) as i32,
            })
        }
    }

    impl SttEngine for WhisperInProcessStt {
        fn name(&self) -> &'static str {
            "whisper-cpp-in-process"
        }

        fn transcribe(&mut self, segment: &SpeechSegment) -> Result<String, String> {
            let mut state = self
                .ctx
                .create_state()
                .map_err(|e| format!("whisper create_state failed: {e:?}"))?;
            let mut params = FullParams::new(SamplingStrategy::Greedy { best_of: 1 });
            params.set_n_threads(self.threads);
            params.set_language(Some("en"));
            params.set_translate(false);
            params.set_print_special(false);
            params.set_print_progress(false);
            params.set_print_realtime(false);
            params.set_print_timestamps(false);
            params.set_suppress_blank(true);
            params.set_no_context(true);

            state
                .full(params, &segment.samples)
                .map_err(|e| format!("whisper full() failed: {e:?}"))?;

            let n_segs = state.full_n_segments();
            let mut out = String::new();
            for i in 0..n_segs {
                if let Some(seg) = state.get_segment(i) {
                    if let Ok(txt) = seg.to_str_lossy() {
                        let t = txt.trim();
                        if !t.is_empty() {
                            if !out.is_empty() {
                                out.push(' ');
                            }
                            out.push_str(t);
                        }
                    }
                }
            }
            Ok(out)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_agreement_2_commits_stable_prefix_without_flicker() {
        let mut la = LocalAgreementPolicy::new(2);
        // First hypothesis: cannot commit yet
        assert!(la.push_hypothesis("He is one shot").is_empty());
        // Second hypothesis agrees on "He is one shot" and adds "behind the"
        assert_eq!(
            la.push_hypothesis("He is one shot behind the"),
            vec!["He", "is", "one", "shot"]
        );
        // Third hypothesis stabilizes "behind the" and corrects last word
        assert_eq!(
            la.push_hypothesis("He is one shot behind the crate!"),
            vec!["behind", "the"]
        );
        // Flush emits only the final uncommitted tail
        assert_eq!(la.flush(), vec!["crate!"]);
    }
}
