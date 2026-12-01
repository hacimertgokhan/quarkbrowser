# patches/ — Tier 0 engine patches (scaffold)

This directory is where Quark's **Tier 0** lives: patches against the Chromium C++ source that
produce fingerprint values *at the engine level*, leaving no runtime JavaScript trace for a detector
to find. See [`docs/architecture.md`](../docs/architecture.md) for why this tier exists.

> **Status: scaffold.** No patches are checked in yet. Tier 1 (runtime injection via `quark-launch`)
> is what ships today. This directory defines the structure so Tier 0 can be added without
> re-architecting anything — the fingerprint model in `quark-core` already feeds both tiers.

## Layout (planned)

```
patches/
  series            # ordered list of patches to apply (quilt-style)
  navigator/        # navigator.* and Client Hints at the Blink level
  webgl/            # UNMASKED_* and ANGLE strings in the GPU process
  canvas/           # deterministic, seeded canvas/audio perturbation
  timezone-locale/  # ICU timezone/locale without JS overrides
  automation/       # remove the remaining automation tells
```

## Principle

Every patch must be driven by the **same `Profile`** a Tier 1 user already writes. A patch reads a
value Quark computes (via a generated header, a config blob, or command-line switches the patched
build understands) — it never hard-codes a fingerprint. Nothing a user configured for Tier 1 is
thrown away at Tier 0.

See [`../build/README.md`](../build/README.md) for how these would be fetched, applied and compiled.
