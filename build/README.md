# build/ — Tier 2 engine build tooling (scaffold)

Tooling to produce a patched Chromium build (Quark's **Tier 2**). This is intentionally **not** run
on a contributor's laptop — a Chromium checkout is tens of gigabytes and the compile takes hours. It
belongs in CI, producing release artifacts.

> **Status: scaffold.** The steps below are the intended pipeline; scripts are not implemented yet.

## Intended pipeline

```
build/
  fetch.sh      # install depot_tools, fetch a pinned Chromium revision
  apply.sh      # apply patches/series onto the source tree
  config.gn     # GN args for a small, release, de-Googled build
  build.sh      # gn gen + autoninja the `quark` target
  package.sh    # strip + package per-platform artifacts
```

1. **Fetch** a pinned Chromium milestone with `depot_tools` (never vendored into this repo).
2. **Apply** `patches/series` onto `src/`.
3. **Configure** with `config.gn` (release, symbol-stripped, proprietary codecs off, Google APIs
   disabled).
4. **Build** the patched target.
5. **Package** per-platform binaries.

## Why it's gated behind CI

- The checkout and build are far too large for routine local work.
- Reproducibility matters: a pinned revision + a fixed patch series + fixed GN args.
- Tier 1 remains fully usable without ever touching this directory.

Everything here is ignored by git except this README and (later) the scripts — see the repo
[`.gitignore`](../.gitignore).
