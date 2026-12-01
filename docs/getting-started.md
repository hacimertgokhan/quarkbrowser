# Getting Started

## Prerequisites

- **Rust** 1.80+ (`rustup` recommended).
- A **Chromium-family browser** installed: Google Chrome, Chromium, Brave, or Microsoft Edge.
  Quark drives a browser you already have; it does not ship an engine.

## Build

```bash
git clone https://github.com/hacimertgokhan/quarkbrowser
cd quarkbrowser
cargo build --release
```

The binary is at `target/release/quark`.

## Check your environment

```bash
quark doctor
```

Prints your platform and the browser binary it found (or how to point at one with
`--executable`).

## Generate an identity

```bash
# A Windows desktop in the US, reproducible from a seed.
quark generate --os windows --device desktop --country US --seed 42 -o us-desktop.json

# A phone: Android mobile in the UK.
quark generate --os android --device mobile --country GB --seed 7 -o uk-phone.json
```

Omit `--seed` for a random one. Inspect and validate:

```bash
quark show us-desktop.json
quark validate us-desktop.json
```

`validate` exits non-zero if the profile has a consistency **error**, so it fits in CI.

## Launch

```bash
# Visible window (needed for screen automation).
quark launch --profile us-desktop.json --url https://abrahamjuliot.github.io/creepjs/

# Generate on the fly without a file:
quark launch --os macos --device desktop --country DE --url https://browserleaks.com
```

Useful flags: `--headless`, `--port <n>` (0 = auto), `--executable <path>`,
`--keep-user-data`.

## Add a proxy

Edit the profile's `proxy` block, and set `expectedGeo` so the consistency checker can enforce
the timezone/IP match:

```jsonc
{
  "proxy": {
    "scheme": "socks5",
    "host": "2001:db8::1",      // IPv6 is fine; it's auto-bracketed
    "port": 1080,
    "username": "user",
    "password": "pass",
    "expectedGeo": {
      "timezone": "Europe/Berlin",
      "locale": "de-DE",
      "languages": ["de-DE", "de", "en-US", "en"],
      "latitude": 50.11, "longitude": 8.68, "accuracy": 50.0,
      "country": "DE"
    }
  }
}
```

If the profile's `geo` is Istanbul but the proxy exits Germany, `quark validate` fails with an
IP/timezone contradiction — exactly the signal real detectors use.

> **Note on proxy authentication (Tier 1):** username/password proxies require CDP
> `Fetch.authRequired` handling, which is on the near-term roadmap. Unauthenticated and
> IP-allowlisted proxies work today.

## Drive it with Meridian

See [meridian.md](meridian.md).
