//! Humanized behaviour model.
//!
//! Quark does not generate real input (that is Meridian's job); it defines *how
//! human* the acting should be. The automation layer draws seeded samples from
//! these ranges to make keystrokes, mouse motion and pauses natural.
//!
//! Fixed delays (e.g. 50 ms per key) are a bot signal; human timing is variable
//! and roughly log-normal.

use rand::Rng;
use serde::{Deserialize, Serialize};

/// Inclusive [min, max] range (ms or a domain unit).
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Range {
    pub min: u32,
    pub max: u32,
}

impl Range {
    pub const fn new(min: u32, max: u32) -> Self {
        Self { min, max }
    }

    /// Draws a sample from the range (constant if min == max).
    pub fn sample<R: Rng + ?Sized>(&self, rng: &mut R) -> u32 {
        if self.max <= self.min {
            self.min
        } else {
            rng.gen_range(self.min..=self.max)
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Behavior {
    /// Words-per-minute (typing speed) range.
    pub typing_wpm: Range,
    /// Extra jitter between consecutive keystrokes (ms).
    pub key_jitter_ms: Range,
    /// Mouse speed (pixels/second).
    pub mouse_speed_px_s: Range,
    /// Overshoot ratio (0.0 = never, 0.2 = overshoots up to 20% then corrects).
    pub mouse_overshoot: f64,
    /// Single scroll step (pixels).
    pub scroll_step_px: Range,
    /// Pause before an action (ms) — "thinking" time.
    pub dwell_ms: Range,
    /// Reaction delay after a stimulus (ms).
    pub reaction_ms: Range,
    /// Per-character probability of a typo (wrong adjacent key, then corrected).
    #[serde(default = "default_typo_rate")]
    pub typo_rate: f64,
}

fn default_typo_rate() -> f64 {
    0.03
}

impl Behavior {
    /// A typical, unhurried human.
    pub fn human() -> Self {
        Self {
            typing_wpm: Range::new(45, 95),
            key_jitter_ms: Range::new(12, 140),
            mouse_speed_px_s: Range::new(600, 1600),
            mouse_overshoot: 0.12,
            scroll_step_px: Range::new(80, 260),
            dwell_ms: Range::new(120, 900),
            reaction_ms: Range::new(180, 520),
            typo_rate: 0.03,
        }
    }

    /// Fast but still human (an experienced user).
    pub fn fast_human() -> Self {
        Self {
            typing_wpm: Range::new(90, 150),
            key_jitter_ms: Range::new(6, 60),
            mouse_speed_px_s: Range::new(1200, 2600),
            mouse_overshoot: 0.06,
            scroll_step_px: Range::new(120, 360),
            dwell_ms: Range::new(60, 380),
            reaction_ms: Range::new(90, 260),
            typo_rate: 0.02,
        }
    }

    /// Mean inter-key delay (ms) for one character, from speed + jitter.
    pub fn key_delay_ms<R: Rng + ?Sized>(&self, rng: &mut R) -> u32 {
        let wpm = self.typing_wpm.sample(rng).max(1);
        // 1 word ~= 5 characters -> ms per character.
        let base = 60_000 / (wpm * 5);
        base + self.key_jitter_ms.sample(rng)
    }
}

impl Default for Behavior {
    fn default() -> Self {
        Self::human()
    }
}
