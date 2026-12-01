# Quark Browser documentation

- [Getting Started](getting-started.md) — install, generate a profile, launch.
- [Architecture](architecture.md) — the two-tier design and why it's honest.
- [Fingerprinting](fingerprinting.md) — the identity model, consistency rules, and what each surface does.
- [Durable sessions](sessions.md) — stay logged in across restarts as one device (cookies + device identity).
- [Meridian integration](meridian.md) — driving a Quark instance with screen-native automation.
- [Roadmap](roadmap.md) — what's next, including the Tier 2 patched engine.

## One-paragraph mental model

A **Profile** is a complete browser identity: a **fingerprint** (navigator, screen, WebGL/WebGPU,
hardware, fonts, canvas/audio noise), a **geo** (timezone, locale, coordinates, country), an
optional **proxy** (with its expected geography), a **behaviour** model, a **network** policy, and
**launch-security** switches. Profiles are generated from a seed so they are reproducible and
internally consistent; the [consistency checker](fingerprinting.md#consistency) rejects any
profile whose pieces contradict each other. `quark-launch` turns a profile into a running,
hardened, de-Googled browser with all overrides applied over CDP.
