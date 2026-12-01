# build/ — build the Tier 0 patched engine (locally)

[`build.sh`](build.sh) fetches Chromium, drops in Quark's engine module, applies
[`../patches`](../patches), and compiles a patched browser. **Run it on a real
machine** — this is a full Chromium build.

## Requirements

- **~100 GB free disk**, **16 GB+ RAM** (32 GB recommended), a fast multi-core CPU
- Linux or macOS; `git`, `python3`, `curl`
- Patience on the first build (hours); incremental builds are minutes

> It will not build in a small container, and **not on free CI runners** (~14 GB
> disk). That infrastructure limit — not the design — is why Tier 0 ships as
> source you build, not as a prebuilt binary (yet).

## Steps

```bash
# Pick the Chromium milestone your patches target (match the Chrome-for-Testing
# version Quark otherwise uses, so Tier 0 and Tier 1 behave identically):
export QUARK_CHROMIUM_MILESTONE=131.0.6778.86      # example — set yours

build/build.sh fetch      # one-time: depot_tools + Chromium source (big download)
build/build.sh sync       # checkout + gclient sync the pinned milestone
build/build.sh patch      # install //quark module + apply patches (refuses stale ones)
build/build.sh compile    # gn gen + autoninja (the long part)
build/build.sh package    # tar the result into ../dist
# or: build/build.sh all
```

## Running the patched engine

Point Quark at your build and give it a profile; the engine reads it directly:

```bash
quark generate --os windows --country DE -o de.json
QUARK_PROFILE="$PWD/de.json" ./.chromium/src/out/Quark/chrome
# or drive it with Quark: quark launch --executable <path-to-built-chrome> --profile de.json
```

`$QUARK_PROFILE` is the only wiring: one build, any profile, no JS trace.

## Honesty

This is **alpha** and **unverified until you build it**. The patches are a
reviewed starting point pinned to a milestone; expect to rebase them as Chromium
moves. See [`../patches/README.md`](../patches/README.md) and the
[roadmap](../docs/roadmap.md).
