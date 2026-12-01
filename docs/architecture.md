# Architecture

```
                    ┌─────────────────────────────────────────────┐
                    │                 quark-core                   │
                    │  fingerprint · device · geo · proxy ·        │
                    │  behavior · motion · network · profile ·     │
                    │  generate · consistency · spoof              │
                    │              (pure Rust, no I/O)             │
                    └───────────────┬──────────────────────────────┘
                                    │ Profile + stealth script
                    ┌───────────────▼──────────────┐    ┌───────────────┐
                    │         quark-launch         │───▶│   quark-cdp   │
                    │  find browser · hardened args │    │  CDP client   │
                    │  de-Google · CDP overrides    │    └──────┬────────┘
                    └───────────────┬──────────────┘           │ CDP
                                    │ spawns                     ▼
                                    ▼                   Chromium-family browser
                             quark-cli (`quark`)        (Chrome/Chromium/Brave/Edge)
                                                               │ CDP endpoint
                                                               ▼
                                                    Meridian (screen-native driving)
```

## The two tiers (and why we're honest about them)

A browser can be made to *lie* about its fingerprint in two fundamentally different ways:

### Tier 1 — runtime injection (this release)

Override the JS-visible surface at runtime: launch flags set the UA / language / proxy / window
before navigation, and a stealth script injected via CDP
`Page.addScriptToEvaluateOnNewDocument` runs in every frame *before* page scripts to harmonise
`navigator`, `userAgentData`, `screen`, WebGL/WebGPU and canvas/audio.

- **Pros:** pure Rust, cross-platform, no multi-gigabyte build, works with a browser you already
  have.
- **Cons:** a sufficiently advanced detector can still notice a getter is not *truly* native
  (patched `toString`, descriptor shape, timing). We mitigate the obvious tells, which defeats
  common and mid-tier detectors — but runtime injection has a ceiling.

### Tier 0 — engine patching (roadmap, scaffolded)

Patch the Chromium C++ source so the values are produced by the engine itself, then compile a
`quark` build. There is no JS trace to find because nothing is patched at runtime — this is what
Camoufox (patched Firefox) and BotBrowser (patched Chromium) do, and it is the only way to be
indistinguishable from a stock build against top-tier detectors.

- **Pros:** true undetectability; the same identity values, with no runtime fingerprint.
- **Cons:** a large, slow build (fetch Chromium + depot_tools, apply patches, compile); delivered
  via CI, not on every developer's laptop.

The [`patches/`](../patches) and [`build/`](../build) directories scaffold Tier 0. **Crucially,
the fingerprint model in `quark-core` is shared by both tiers** — nothing you configure in Tier 1
is thrown away when Tier 0 arrives; the same `Profile` feeds the engine patches.

> A fully "Rust Chromium" does not exist and cannot be built in any realistic effort (Chromium is
> tens of millions of lines of C++). "Rust-based" here means Quark's **control plane, fingerprint
> engine, launcher, motion engine and consistency checker are pure, memory-safe Rust** — and the
> repository is architected to also carry the C++ engine patches that deliver true undetectability.

## Design principles

- **One coherent identity.** Every surface derives from a single `Profile`; the consistency
  checker is a first-class citizen, not an afterthought.
- **Reproducible.** A seed yields the same profile every time — stable identities, deterministic
  tests.
- **Memory-safe by construction.** `quark-core`, `quark-cdp` and `quark-launch` are
  `#![forbid(unsafe_code)]`.
- **Small and fast.** No async runtime in the control path; release builds are LTO'd and stripped.
- **Honest about limits.** Tier 1 is labelled as Tier 1 everywhere, in code and docs.
