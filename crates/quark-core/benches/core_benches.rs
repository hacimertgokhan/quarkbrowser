//! Benchmarks for the hot paths of `quark-core`.
//!
//! Run with: `cargo bench -p quark-core`
//! These establish that generating a full identity, validating it, and rendering
//! the stealth script are all sub-millisecond — Quark's low-footprint promise.

use criterion::{black_box, criterion_group, criterion_main, Criterion};
use quark_core::behavior::Behavior;
use quark_core::consistency;
use quark_core::device::{DeviceKind, Os};
use quark_core::geo::Geo;
use quark_core::motion::{self, Point};
use quark_core::{generate, spoof};
use rand::rngs::StdRng;
use rand::SeedableRng;

fn bench_generate(c: &mut Criterion) {
    c.bench_function("generate_profile_desktop", |b| {
        b.iter(|| {
            generate::profile(
                "bench",
                black_box(Os::Windows),
                black_box(DeviceKind::Desktop),
                Geo::new_york(),
                black_box(42),
            )
        })
    });
}

fn bench_consistency(c: &mut Criterion) {
    let p = generate::profile("bench", Os::Android, DeviceKind::Mobile, Geo::istanbul(), 7);
    c.bench_function("check_profile", |b| {
        b.iter(|| consistency::check_profile(black_box(&p)))
    });
}

fn bench_spoof(c: &mut Criterion) {
    let geo = Geo::new_york();
    let fp = generate::fingerprint(Os::Windows, DeviceKind::Desktop, &geo, 42);
    c.bench_function("spoof_render", |b| {
        b.iter(|| spoof::render(black_box(&fp), black_box(&geo)))
    });
}

fn bench_motion(c: &mut Criterion) {
    let behavior = Behavior::human();
    let mut rng = StdRng::seed_from_u64(1);
    c.bench_function("mouse_path", |b| {
        b.iter(|| {
            motion::mouse_path(
                black_box(Point::new(0.0, 0.0)),
                black_box(Point::new(900.0, 600.0)),
                &behavior,
                &mut rng,
            )
        })
    });
}

criterion_group!(
    benches,
    bench_generate,
    bench_consistency,
    bench_spoof,
    bench_motion
);
criterion_main!(benches);
