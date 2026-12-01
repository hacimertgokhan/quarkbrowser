//! Humanized typing: real keystroke sequences with mistakes and corrections.
//!
//! A bot types perfect text at a constant rate. A human varies the rhythm, hits
//! the wrong (adjacent) key now and then, notices, backspaces, and retypes — and
//! pauses to think between words. This module turns a target string into a
//! [`KeyStroke`] sequence an automation layer (e.g. Meridian) replays with real
//! key events. Applying the sequence (honouring backspaces) reproduces the exact
//! target text, so the *result* is correct while the *process* looks human.

use rand::seq::SliceRandom;
use rand::Rng;
use serde::{Deserialize, Serialize};

use crate::behavior::Behavior;

/// A single key action. `key` is either the literal character (as a string) or
/// the special name `"Backspace"`.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct KeyStroke {
    pub key: String,
    /// Milliseconds to wait before this key.
    pub dt_ms: u32,
}

impl KeyStroke {
    pub const BACKSPACE: &'static str = "Backspace";

    fn ch(c: char, dt_ms: u32) -> Self {
        Self {
            key: c.to_string(),
            dt_ms,
        }
    }
    fn backspace(dt_ms: u32) -> Self {
        Self {
            key: Self::BACKSPACE.to_string(),
            dt_ms,
        }
    }
}

const ROWS: [&str; 3] = ["qwertyuiop", "asdfghjkl", "zxcvbnm"];

/// Plausible mistaken keys for `c` (same-row left/right neighbours on QWERTY).
fn neighbors(c: char) -> Vec<char> {
    let lc = c.to_ascii_lowercase();
    for row in ROWS {
        if let Some(i) = row.find(lc) {
            let b = row.as_bytes();
            let mut v = Vec::new();
            if i > 0 {
                v.push(b[i - 1] as char);
            }
            if i + 1 < row.len() {
                v.push(b[i + 1] as char);
            }
            return v;
        }
    }
    Vec::new()
}

/// Produce a humanized keystroke sequence for `text`.
pub fn type_text<R: Rng + ?Sized>(text: &str, behavior: &Behavior, rng: &mut R) -> Vec<KeyStroke> {
    let mut out = Vec::new();
    for ch in text.chars() {
        let delay = behavior.key_delay_ms(rng);

        // Occasionally hit a wrong adjacent key, notice, and correct it.
        if ch.is_alphabetic() && rng.gen::<f64>() < behavior.typo_rate {
            let neigh = neighbors(ch);
            if let Some(&wrong_lc) = neigh.choose(rng) {
                let wrong = if ch.is_uppercase() {
                    wrong_lc.to_ascii_uppercase()
                } else {
                    wrong_lc
                };
                out.push(KeyStroke::ch(wrong, delay));
                // a beat to "notice" the mistake, then backspace, then the real key
                out.push(KeyStroke::backspace(rng.gen_range(160..460)));
                out.push(KeyStroke::ch(ch, behavior.key_delay_ms(rng)));
                continue;
            }
        }

        // A longer "thinking" pause now and then after a space.
        let extra = if ch == ' ' && rng.gen::<f64>() < 0.12 {
            behavior.dwell_ms.sample(rng)
        } else {
            0
        };
        out.push(KeyStroke::ch(ch, delay + extra));
    }
    out
}

/// Seeded convenience wrapper (reproducible without handling an RNG).
pub fn type_text_seeded(text: &str, behavior: &Behavior, seed: u64) -> Vec<KeyStroke> {
    use rand::SeedableRng;
    let mut rng = rand::rngs::StdRng::seed_from_u64(seed);
    type_text(text, behavior, &mut rng)
}

/// Apply a keystroke sequence (honouring backspaces) to get the resulting text.
/// Used in tests to prove the humanized process still yields the target string.
pub fn apply(strokes: &[KeyStroke]) -> String {
    let mut s = String::new();
    for k in strokes {
        if k.key == KeyStroke::BACKSPACE {
            s.pop();
        } else {
            s.push_str(&k.key);
        }
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::rngs::StdRng;
    use rand::SeedableRng;

    #[test]
    fn result_matches_target_despite_typos() {
        let b = Behavior::human();
        for seed in 0..50u64 {
            let mut rng = StdRng::seed_from_u64(seed);
            let text = "the quick brown fox jumps over the lazy dog";
            let strokes = type_text(text, &b, &mut rng);
            assert_eq!(apply(&strokes), text, "seed {seed}");
        }
    }

    #[test]
    fn high_typo_rate_produces_backspaces() {
        let mut b = Behavior::human();
        b.typo_rate = 0.9;
        let mut rng = StdRng::seed_from_u64(1);
        let strokes = type_text("hello world", &b, &mut rng);
        assert!(strokes.iter().any(|k| k.key == KeyStroke::BACKSPACE));
        assert_eq!(apply(&strokes), "hello world");
    }

    #[test]
    fn zero_typo_rate_is_clean() {
        let mut b = Behavior::human();
        b.typo_rate = 0.0;
        let mut rng = StdRng::seed_from_u64(2);
        let strokes = type_text("abc", &b, &mut rng);
        assert_eq!(strokes.len(), 3);
        assert!(!strokes.iter().any(|k| k.key == KeyStroke::BACKSPACE));
    }
}
