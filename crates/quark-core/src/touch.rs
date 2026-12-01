//! Humanized touch gestures for mobile / iOS automation.
//!
//! A finger is not a mouse. Touch screens have no hover, scrolling is a
//! **flick** with momentum rather than a wheel tick, a tap holds contact for a
//! beat, and a real swipe curves slightly and never travels at a constant speed.
//! A bot that fires instant, pixel-straight `touchstart`/`touchend` pairs at a
//! fixed cadence is obvious on a phone profile.
//!
//! This module produces replayable touch sequences (mapping onto CDP
//! `Input.dispatchTouchEvent`) with iOS-flavoured timing: short tap contact,
//! ~550 ms long-press, and eased, slightly-curved swipes/flicks with a natural
//! lift. It pairs with [`crate::behavior`] (reaction/dwell ranges) and, like
//! [`crate::motion`], touches no OS input — only points and delays.

use rand::Rng;
use serde::{Deserialize, Serialize};

use crate::behavior::Behavior;
use crate::motion::Point;

/// The phase of a single touch sample.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum TouchPhase {
    /// Finger down (`touchstart`).
    Start,
    /// Finger moving (`touchmove`).
    Move,
    /// Finger up (`touchend`).
    End,
}

/// One sampled finger position with the delay since the previous sample.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TouchStep {
    pub phase: TouchPhase,
    pub x: f64,
    pub y: f64,
    /// Milliseconds to wait before this sample.
    pub dt_ms: u32,
}

impl TouchStep {
    fn new(phase: TouchPhase, p: Point, dt_ms: u32) -> Self {
        Self {
            phase,
            x: p.x,
            y: p.y,
            dt_ms,
        }
    }
}

/// A single tap: finger down, a short human contact, finger up. iOS taps hold
/// contact for roughly 60–130 ms.
pub fn tap<R: Rng + ?Sized>(at: Point, behavior: &Behavior, rng: &mut R) -> Vec<TouchStep> {
    let react = behavior.reaction_ms.sample(rng).min(400);
    let contact = rng.gen_range(60..=130);
    // Fingers are not points: the lift lands a hair off the press.
    let lift = Point::new(at.x + jitter(rng, 1.4), at.y + jitter(rng, 1.4));
    vec![
        TouchStep::new(TouchPhase::Start, at, react),
        TouchStep::new(TouchPhase::End, lift, contact),
    ]
}

/// Two quick taps (double-tap / zoom). The gap between taps is short (iOS
/// recognises a double-tap within ~300 ms).
pub fn double_tap<R: Rng + ?Sized>(
    at: Point,
    behavior: &Behavior,
    rng: &mut R,
) -> Vec<TouchStep> {
    let mut out = tap(at, behavior, rng);
    let gap = rng.gen_range(90..=220);
    let mut second = tap(at, behavior, rng);
    if let Some(first) = second.first_mut() {
        first.dt_ms = gap; // override the reaction delay with the inter-tap gap
    }
    out.append(&mut second);
    out
}

/// A long press (context menu / selection): contact held ~450–700 ms with a
/// touch of micro-tremor so it isn't a frozen point.
pub fn long_press<R: Rng + ?Sized>(
    at: Point,
    behavior: &Behavior,
    rng: &mut R,
) -> Vec<TouchStep> {
    let react = behavior.reaction_ms.sample(rng).min(400);
    let hold: u32 = rng.gen_range(450..=700);
    // A couple of tremor samples during the hold.
    let mid1: u32 = rng.gen_range(120..=200);
    let mid2: u32 = rng.gen_range(120..=200);
    vec![
        TouchStep::new(TouchPhase::Start, at, react),
        TouchStep::new(
            TouchPhase::Move,
            Point::new(at.x + jitter(rng, 0.8), at.y + jitter(rng, 0.8)),
            mid1,
        ),
        TouchStep::new(
            TouchPhase::Move,
            Point::new(at.x + jitter(rng, 0.8), at.y + jitter(rng, 0.8)),
            mid2,
        ),
        TouchStep::new(
            TouchPhase::End,
            at,
            hold.saturating_sub(mid1 + mid2).max(60),
        ),
    ]
}

/// A swipe from `from` to `to`: an eased, slightly-curved drag. `fling` makes it
/// a fast momentum flick (front-loaded speed, quick lift) rather than a measured
/// drag.
pub fn swipe<R: Rng + ?Sized>(
    from: Point,
    to: Point,
    fling: bool,
    behavior: &Behavior,
    rng: &mut R,
) -> Vec<TouchStep> {
    let dist = ((to.x - from.x).powi(2) + (to.y - from.y).powi(2)).sqrt().max(1.0);
    // Flicks are fast (~900 px/s feel), drags slower.
    let steps = (dist / 24.0).clamp(6.0, 26.0) as u32;
    let total_ms = if fling {
        rng.gen_range(90..=180)
    } else {
        (dist / 0.9) as u32 + behavior.reaction_ms.sample(rng)
    };

    // A single perpendicular bow so the path curves naturally.
    let (dx, dy) = (to.x - from.x, to.y - from.y);
    let (nx, ny) = (-dy / dist, dx / dist);
    let bow = jitter(rng, (dist * 0.06).clamp(2.0, 22.0));

    let mut out = Vec::with_capacity(steps as usize + 2);
    let react = behavior.reaction_ms.sample(rng).min(350);
    out.push(TouchStep::new(TouchPhase::Start, from, react));

    let mut prev_t = 0.0;
    for i in 1..=steps {
        let t = i as f64 / steps as f64;
        // Ease: flick is front-loaded (decelerating), drag is ease-in-out.
        let e = if fling {
            1.0 - (1.0 - t).powi(2)
        } else {
            0.5 - 0.5 * (std::f64::consts::PI * t).cos()
        };
        let base = Point::new(from.x + dx * e, from.y + dy * e);
        let curve = (std::f64::consts::PI * e).sin() * bow;
        let p = Point::new(
            base.x + nx * curve + jitter(rng, 0.7),
            base.y + ny * curve + jitter(rng, 0.7),
        );
        let dt = ((e - prev_t) * total_ms as f64).round().max(1.0) as u32;
        prev_t = e;
        out.push(TouchStep::new(TouchPhase::Move, p, dt));
    }
    // The lift: a flick lifts almost instantly, a drag settles.
    let lift_dt = if fling { rng.gen_range(8..=20) } else { rng.gen_range(20..=60) };
    out.push(TouchStep::new(TouchPhase::End, to, lift_dt));
    out
}

/// Seeded convenience wrappers (reproducible without handling an RNG).
pub fn tap_seeded(at: Point, behavior: &Behavior, seed: u64) -> Vec<TouchStep> {
    tap(at, behavior, &mut seeded(seed))
}
pub fn swipe_seeded(from: Point, to: Point, fling: bool, behavior: &Behavior, seed: u64) -> Vec<TouchStep> {
    swipe(from, to, fling, behavior, &mut seeded(seed))
}
pub fn long_press_seeded(at: Point, behavior: &Behavior, seed: u64) -> Vec<TouchStep> {
    long_press(at, behavior, &mut seeded(seed))
}
pub fn double_tap_seeded(at: Point, behavior: &Behavior, seed: u64) -> Vec<TouchStep> {
    double_tap(at, behavior, &mut seeded(seed))
}

fn seeded(seed: u64) -> rand::rngs::StdRng {
    use rand::SeedableRng;
    rand::rngs::StdRng::seed_from_u64(seed)
}

fn jitter<R: Rng + ?Sized>(rng: &mut R, amp: f64) -> f64 {
    if amp <= 1e-6 {
        return 0.0;
    }
    rng.gen_range(-amp..amp)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::rngs::StdRng;
    use rand::SeedableRng;

    #[test]
    fn tap_is_down_then_up() {
        let mut rng = StdRng::seed_from_u64(1);
        let t = tap(Point::new(100.0, 200.0), &Behavior::human(), &mut rng);
        assert_eq!(t.len(), 2);
        assert_eq!(t[0].phase, TouchPhase::Start);
        assert_eq!(t[1].phase, TouchPhase::End);
    }

    #[test]
    fn long_press_holds_longer_than_a_tap() {
        let mut rng = StdRng::seed_from_u64(2);
        let b = Behavior::human();
        let tap_ms: u32 = tap(Point::new(0.0, 0.0), &b, &mut rng).iter().map(|s| s.dt_ms).sum();
        let lp_ms: u32 = long_press(Point::new(0.0, 0.0), &b, &mut rng).iter().map(|s| s.dt_ms).sum();
        assert!(lp_ms > tap_ms + 300, "long press {lp_ms} vs tap {tap_ms}");
    }

    #[test]
    fn swipe_starts_at_from_ends_at_to() {
        let from = Point::new(50.0, 600.0);
        let to = Point::new(50.0, 150.0);
        let s = swipe(from, to, false, &Behavior::human(), &mut StdRng::seed_from_u64(3));
        assert_eq!(s.first().unwrap().phase, TouchPhase::Start);
        assert_eq!(s.last().unwrap().phase, TouchPhase::End);
        assert_eq!((s.first().unwrap().x, s.first().unwrap().y), (from.x, from.y));
        assert_eq!((s.last().unwrap().x, s.last().unwrap().y), (to.x, to.y));
        // Intermediate samples are touchmove.
        assert!(s[1..s.len() - 1].iter().all(|st| st.phase == TouchPhase::Move));
    }

    #[test]
    fn fling_is_faster_than_a_drag() {
        let from = Point::new(200.0, 700.0);
        let to = Point::new(200.0, 100.0);
        let b = Behavior::human();
        let fling_ms: u32 = swipe(from, to, true, &b, &mut StdRng::seed_from_u64(4))
            .iter().map(|s| s.dt_ms).sum();
        let drag_ms: u32 = swipe(from, to, false, &b, &mut StdRng::seed_from_u64(4))
            .iter().map(|s| s.dt_ms).sum();
        assert!(fling_ms < drag_ms, "fling {fling_ms} should beat drag {drag_ms}");
    }

    #[test]
    fn swipe_curves_off_the_straight_line() {
        // A vertical swipe should bow horizontally at least once.
        let from = Point::new(100.0, 700.0);
        let to = Point::new(100.0, 100.0);
        let s = swipe(from, to, false, &Behavior::human(), &mut StdRng::seed_from_u64(7));
        let max_dx = s.iter().map(|st| (st.x - 100.0).abs()).fold(0.0, f64::max);
        assert!(max_dx > 0.5, "expected curvature, got {max_dx}");
    }

    #[test]
    fn double_tap_has_two_taps() {
        let s = double_tap(Point::new(10.0, 10.0), &Behavior::human(), &mut StdRng::seed_from_u64(5));
        let starts = s.iter().filter(|st| st.phase == TouchPhase::Start).count();
        let ends = s.iter().filter(|st| st.phase == TouchPhase::End).count();
        assert_eq!((starts, ends), (2, 2));
    }

    #[test]
    fn seeded_is_reproducible() {
        let p = Point::new(5.0, 9.0);
        let a = tap_seeded(p, &Behavior::human(), 42);
        let b = tap_seeded(p, &Behavior::human(), 42);
        assert_eq!(a, b);
    }
}
