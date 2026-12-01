# Roadmap

Quark ships in tiers (see [architecture.md](architecture.md)). Lower numbers mean *deeper*: **Tier 1** is the runtime
layer (injection + launch hardening), **Tier 0** is the engine/core layer — closest to the metal, like Ring 0 — where
the last tells no page-side JS can reach are handled. This is the direction, not a promise.

## 0.1 — Tier 1 foundation (current)

- [x] Consistent fingerprint model (navigator, Client Hints, screen, WebGL/WebGPU, hardware, fonts).
- [x] Seeded, reproducible, internally-consistent generation.
- [x] Consistency checker (CPU/mem, UA/platform, GPU/OS, language/geo, **timezone/IP**).
- [x] Geo model + timezone↔IP matching.
- [x] Proxy (http/https/socks5), IPv4 + IPv6 (literal bracketing).
- [x] Launch hardening & de-Googling; automation-signal stripping.
- [x] WebRTC leak policy; network throttling / rate limit / resource blocking.
- [x] Humanized behaviour + motion engine (mouse paths, scroll, click, dwell).
- [x] Leak auditing (static) + live IPv4/IPv6 detection.
- [x] Ergonomic `ProfileBuilder` + runtime controls (cookies, geo, offline, blocking).
- [x] CDP launcher + Meridian bridge endpoint.

## 0.2 — Tier 1 hardening

- [ ] **Proxy authentication** over CDP `Fetch.authRequired` (user/pass proxies).
- [ ] Per-domain rate limiting enforced at runtime (CDP `Fetch` interception).
- [ ] Resource-type blocking wired to `Fetch`/`Network` interception.
- [ ] Cookie/session import-export helpers in the CLI.
- [ ] A TypeScript SDK mirroring `ProfileBuilder` + the Meridian compose flow.
- [ ] Fingerprint presets pinned to real, current device/driver combinations.
- [ ] Optional IP→geo resolver to auto-fill `expectedGeo` from a proxy.

## 0.3+ — Tier 0 (patched engine)

- [ ] `patches/` — Chromium C++ source patches that produce the fingerprint values at the engine
      level (no runtime JS trace).
- [ ] `build/` — reproducible build (fetch Chromium + depot_tools, apply patches, compile) via CI.
- [ ] Rust components linked into the Chromium build where its GN/Rust toolchain allows.
- [ ] The same `Profile` model feeding engine patches — no config thrown away from Tier 1.

## Research / stretch

- [ ] Automated detector regression suite (CreepJS, BrowserLeaks, etc.) scored over time.
- [ ] Font-metrics and audio-fingerprint parity with real devices.
- [ ] Headful automation presets tuned per site family.
