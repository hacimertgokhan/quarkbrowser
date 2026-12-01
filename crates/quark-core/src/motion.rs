//! Humanized motion generation: mouse paths, scrolling, clicks and dwell.
//!
//! [`crate::behavior`] says *how human* to act; this module turns that into the
//! concrete, replayable event sequences an automation layer (e.g. Meridian) feeds
//! to real input. Nothing here touches the OS — it only produces points and
//! timings — so it stays cross-platform and unit-testable.
//!
//! Human pointer motion is not a straight line at constant speed. We model it as
//! a cubic Bézier curve with jittered control points, an ease-in-out speed
//! profile, a small chance of overshoot-and-correct, and sub-pixel micro-tremor.

use rand::Rng;
use serde::{Deserialize, Serialize};

use crate::behavior::Behavior;

/// A 2D point (device-independent pixels).
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

impl Point {
    pub fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }
    fn dist(&self, o: &Point) -> f64 {
        ((self.x - o.x).powi(2) + (self.y - o.y).powi(2)).sqrt()
    }
    fn lerp(&self, o: &Point, t: f64) -> Point {
        Point::new(self.x + (o.x - self.x) * t, self.y + (o.y - self.y) * t)
    }
}

/// One sampled point along a path, with the delay since the previous one.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MouseStep {
    pub x: f64,
    pub y: f64,
    /// Milliseconds to wait before moving to this point.
    pub dt_ms: u32,
}

/// One scroll tick.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ScrollStep {
    /// Vertical delta in pixels (positive = down).
    pub dy: i32,
    pub dt_ms: u32,
}

/// Timing for a single click.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ClickTiming {
    /// Pause after arriving at the target, before pressing.
    pub pre_press_ms: u32,
    /// How long the button stays held.
    pub hold_ms: u32,
}

/// Ease-in-out (smoothstep-ish) in [0,1].
fn ease(t: f64) -> f64 {
    // cosine ease: slow start, fast middle, slow end.
    0.5 - 0.5 * (std::f64::consts::PI * t).cos()
}

fn cubic_bezier(p0: Point, p1: Point, p2: Point, p3: Point, t: f64) -> Point {
    let a = p0.lerp(&p1, t);
    let b = p1.lerp(&p2, t);
    let c = p2.lerp(&p3, t);
    let d = a.lerp(&b, t);
    let e = b.lerp(&c, t);
    d.lerp(&e, t)
}

/// Generate a human-like mouse path from `from` to `to`.
///
/// The number of samples scales with distance and the behaviour's mouse speed;
/// control points are offset perpendicular to the travel direction so the path
/// bows naturally, and with probability `mouse_overshoot` the path first passes
/// the target and corrects back.
pub fn mouse_path<R: Rng + ?Sized>(
    from: Point,
    to: Point,
    behavior: &Behavior,
    rng: &mut R,
) -> Vec<MouseStep> {
    let distance = from.dist(&to).max(1.0);
    let speed = behavior.mouse_speed_px_s.sample(rng).max(1) as f64; // px/s
    let total_ms = (distance / speed * 1000.0).clamp(40.0, 4000.0);
    let samples = (distance / 8.0).clamp(12.0, 120.0) as usize;

    // Perpendicular bow: control points offset from the straight line.
    let dx = to.x - from.x;
    let dy = to.y - from.y;
    let (nx, ny) = (-dy / distance, dx / distance); // unit normal
    let bow = rng.gen_range(-0.22..0.22) * distance;
    let c1 = {
        let base = from.lerp(&to, 0.3);
        Point::new(base.x + nx * bow * 0.6, base.y + ny * bow * 0.6)
    };
    let c2 = {
        let base = from.lerp(&to, 0.7);
        Point::new(base.x + nx * bow, base.y + ny * bow)
    };

    // Optional overshoot target just past `to`.
    let overshoot = rng.gen::<f64>() < behavior.mouse_overshoot;
    let aim = if overshoot {
        let k = 1.0 + rng.gen_range(0.04..0.14);
        Point::new(from.x + dx * k, from.y + dy * k)
    } else {
        to
    };

    let mut steps = Vec::with_capacity(samples + 6);
    let mut prev = from;
    for i in 1..=samples {
        let t = ease(i as f64 / samples as f64);
        let mut p = cubic_bezier(from, c1, c2, aim, t);
        // Sub-pixel tremor, larger mid-flight (skip when it collapses to zero
        // at the endpoints, which would be an empty sampling range).
        let tremor = 0.6 * (1.0 - (2.0 * t - 1.0).abs());
        if tremor > 1e-6 {
            p.x += rng.gen_range(-tremor..tremor);
            p.y += rng.gen_range(-tremor..tremor);
        }
        let seg = prev.dist(&p);
        let dt = (total_ms * (seg / distance)).round() as u32;
        steps.push(MouseStep {
            x: p.x,
            y: p.y,
            dt_ms: dt.max(1),
        });
        prev = p;
    }

    // Correction back to the real target after an overshoot.
    if overshoot {
        let correct_samples = rng.gen_range(3..6);
        let start = prev;
        for i in 1..=correct_samples {
            let t = ease(i as f64 / correct_samples as f64);
            let p = start.lerp(&to, t);
            steps.push(MouseStep {
                x: p.x,
                y: p.y,
                dt_ms: rng.gen_range(10..28),
            });
        }
    }
    steps
}

/// Convenience: a seeded mouse path (reproducible without handling an RNG).
pub fn mouse_path_seeded(from: Point, to: Point, behavior: &Behavior, seed: u64) -> Vec<MouseStep> {
    use rand::SeedableRng;
    let mut rng = rand::rngs::StdRng::seed_from_u64(seed);
    mouse_path(from, to, behavior, &mut rng)
}

/// Break a scroll of `total_px` (positive = down) into human-like ticks with
/// easing and occasional reading pauses.
pub fn scroll_sequence<R: Rng + ?Sized>(
    total_px: i32,
    behavior: &Behavior,
    rng: &mut R,
) -> Vec<ScrollStep> {
    let mut out = Vec::new();
    let dir = if total_px >= 0 { 1 } else { -1 };
    let mut remaining = total_px.unsigned_abs();
    while remaining > 0 {
        let step = behavior.scroll_step_px.sample(rng).min(remaining);
        // Most ticks are quick; every so often the "reader" pauses.
        let pause = if rng.gen::<f64>() < 0.15 {
            behavior.dwell_ms.sample(rng)
        } else {
            rng.gen_range(30..120)
        };
        out.push(ScrollStep {
            dy: dir * step as i32,
            dt_ms: pause,
        });
        remaining -= step;
    }
    out
}

/// Timing for a single click (pre-press dwell + hold).
pub fn click<R: Rng + ?Sized>(behavior: &Behavior, rng: &mut R) -> ClickTiming {
    ClickTiming {
        pre_press_ms: behavior.reaction_ms.sample(rng),
        hold_ms: rng.gen_range(40..130),
    }
}

/// A "viewing"/reading dwell, e.g. before interacting with new content.
pub fn dwell<R: Rng + ?Sized>(behavior: &Behavior, rng: &mut R) -> u32 {
    behavior.dwell_ms.sample(rng)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::rngs::StdRng;
    use rand::SeedableRng;

    #[test]
    fn path_starts_near_source_and_ends_at_target() {
        let b = Behavior::human();
        let mut rng = StdRng::seed_from_u64(7);
        let from = Point::new(10.0, 10.0);
        let to = Point::new(400.0, 300.0);
        let path = mouse_path(from, to, &b, &mut rng);
        assert!(path.len() >= 12);
        let last = path.last().unwrap();
        assert!((last.x - to.x).abs() < 2.0 && (last.y - to.y).abs() < 2.0);
    }

    #[test]
    fn scroll_covers_total() {
        let b = Behavior::human();
        let mut rng = StdRng::seed_from_u64(1);
        let seq = scroll_sequence(1000, &b, &mut rng);
        let sum: i32 = seq.iter().map(|s| s.dy).sum();
        assert_eq!(sum, 1000);
    }
}
