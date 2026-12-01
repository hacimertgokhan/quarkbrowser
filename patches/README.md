# patches/ — Tier 0 (engine) source patches

**Status: foundation, not a finished engine.** These are the real starting
materials for Quark's Tier 0 — the engine/core layer where the last tells no
page-side JS can touch live. They are **built locally** (see
[`../build`](../build)); nothing here is compiled by the Rust CI, and nothing in
Quark's shipped Tier 1 depends on it.

## The idea

One patched Chromium build serves **every** profile. At startup the engine reads
the JSON profile named by `$QUARK_PROFILE` (the same `Profile` quark-core
generates) and returns those values from *inside* the browser, so there is no
runtime JavaScript trace for a detector to find — the difference between Tier 1
(inject JS) and Tier 0 (be the engine).

## What's here

- **`quark/quark_profile.h` · `quark/quark_profile.cc`** — the engine-side
  profile reader (uses Chromium `//base`). Copied to `//quark` by the build.
- **`quark/BUILD.gn`** — builds it as `//quark:quark_profile`.
- **`0001-navigator-platform.patch`** — a worked example: `navigator.platform`
  served from the profile. It shows the pattern every other surface follows.

## Adding a surface (the pattern)

Each fingerprint surface is a few lines:

1. `#include "quark/quark_profile.h"` in the Chromium file that produces the value.
2. Early in the getter: `const auto& p = quark::QuarkProfile::Get(); if (p.Active() && ...) return <profile value>;`
3. Add `"//quark:quark_profile"` to that target's `deps` in its `BUILD.gn`.

High-value surfaces to patch next: `userAgent`, `hardwareConcurrency`,
`deviceMemory`, `languages`, and the WebGL `UNMASKED_VENDOR_WEBGL` /
`UNMASKED_RENDERER_WEBGL` strings (in the GPU/ANGLE layer).

## Important, honest caveats

- **Patches are milestone-pinned.** Blink/Chromium file paths and the lines
  around each hook drift between versions. `build/build.sh patch` runs
  `git apply --check` first and **refuses with a clear message** if a patch's
  context no longer matches — so a stale patch never silently produces a broken
  browser. Rebasing a patch to your `QUARK_CHROMIUM_MILESTONE` is expected work.
- **Untested until built.** A patched Chromium can only be verified by building
  it, which needs real hardware (see [`../build`](../build)). Treat these as a
  reviewed starting point, not a guarantee.
