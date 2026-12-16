//! Subtitle overlay state manager for NEXORA Phase 4.
//!
//! Keeps up to `max_visible_lines` (default 2) bilingual EN/FA subtitles on screen
//! with reading-time-aware hold durations so fast gaming dialogue stays legible.

use crate::shared_pipeline::SubtitleEvent;
use serde::Serialize;
use std::collections::VecDeque;

/// A single active subtitle line ready for the overlay UI.
#[derive(Debug, Clone, Serialize)]
pub struct ActiveSubtitleLine {
    pub id: u64,
    pub text_en: String,
    pub text_fa: String,
    pub shown_at_ms: u64,
    pub expires_at_ms: u64,
    pub latency_ms: f64,
}

/// Manages visible bilingual subtitle lines and reading-time expiration.
pub struct SubtitleOverlayState {
    max_visible_lines: usize,
    min_hold_ms: u64,
    max_hold_ms: u64,
    ms_per_char: u64,
    lines: VecDeque<ActiveSubtitleLine>,
}

impl Default for SubtitleOverlayState {
    fn default() -> Self {
        Self {
            max_visible_lines: 2,
            min_hold_ms: 2_200,
            max_hold_ms: 6_500,
            ms_per_char: 65,
            lines: VecDeque::with_capacity(4),
        }
    }
}

impl SubtitleOverlayState {
    /// Push a finalized `SubtitleEvent` at `now_ms`, computing its readable hold window.
    pub fn push(&mut self, ev: SubtitleEvent, now_ms: u64) -> Vec<ActiveSubtitleLine> {
        let chars = ev.text_fa.chars().count().max(ev.text_en.chars().count()) as u64;
        let hold_ms = (chars * self.ms_per_char).clamp(self.min_hold_ms, self.max_hold_ms);

        if self.lines.len() >= self.max_visible_lines {
            self.lines.pop_front();
        }
        self.lines.push_back(ActiveSubtitleLine {
            id: ev.id,
            text_en: ev.text_en,
            text_fa: ev.text_fa,
            shown_at_ms: now_ms,
            expires_at_ms: now_ms.saturating_add(hold_ms),
            latency_ms: ev.total_latency_ms,
        });
        self.visible_at(now_ms)
    }

    /// Prune expired lines and return currently visible lines at `now_ms`.
    pub fn visible_at(&mut self, now_ms: u64) -> Vec<ActiveSubtitleLine> {
        while let Some(front) = self.lines.front() {
            if front.expires_at_ms <= now_ms {
                self.lines.pop_front();
            } else {
                break;
            }
        }
        self.lines.iter().cloned().collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_event(id: u64, fa: &str) -> SubtitleEvent {
        SubtitleEvent {
            id,
            start_ms: 0,
            end_ms: 1000,
            text_en: "Push B site now!".to_string(),
            text_fa: fa.to_string(),
            vad_ms: 1.0,
            stt_ms: 180.0,
            mt_ms: 45.0,
            total_latency_ms: 226.0,
        }
    }

    #[test]
    fn overlay_keeps_two_lines_and_expires_after_reading_hold() {
        let mut overlay = SubtitleOverlayState::default();
        let v1 = overlay.push(sample_event(1, "الان برو سایت B!"), 1000);
        assert_eq!(v1.len(), 1);
        let v2 = overlay.push(sample_event(2, "اسنایپر وسطه."), 1500);
        assert_eq!(v2.len(), 2);
        let v3 = overlay.push(sample_event(3, "عقب‌نشینی کن."), 2000);
        assert_eq!(v3.len(), 2);
        assert_eq!(v3[0].id, 2);
        assert_eq!(v3[1].id, 3);
        // After max hold window, overlay clears cleanly
        assert!(overlay.visible_at(12_000).is_empty());
    }
}
