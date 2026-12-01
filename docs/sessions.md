# Durable sessions

The point of a durable session is simple: **log in once, stay logged in** — even
after the browser is fully closed and relaunched — without the site deciding
you're a brand-new device and challenging you (SMS code, "verify it's you",
or an outright sign-out).

Two things have to be true for that to work, and Quark handles both.

## 1. The cookies have to come back *exactly*

A login lives in cookies. Chromium exposes a lot of per-cookie state over CDP,
and a site will reject a cookie that comes back subtly wrong:

- A `__Secure-` or `__Host-` prefixed cookie is **invalid** unless it is marked
  `Secure`. Drop that flag on save/restore and the cookie is silently discarded.
- `SameSite`, `HttpOnly`, `Domain`, `Path` and the CHIPS **partition key** all
  change which requests a cookie is attached to. Lose one and the login breaks in
  non-obvious ways.
- Google's session is anchored by a small set of cookies — `SID`, `HSID`,
  `SSID`, `APISID`, `SAPISID`, and the first/third-party `__Secure-*PSID` family —
  plus **rotating refresh tokens** (`__Secure-1PSIDTS`, `__Secure-3PSIDTS`) that
  change on nearly every request. If you snapshot a jar once and keep re-applying
  the stale refresh token, you get logged out.

`quark-core::session::CookieJar` models every one of those attributes and
round-trips them losslessly. On save it **merges** over the existing jar, so the
freshest rotating tokens win; `__Secure-`/`__Host-` cookies are re-marked
`Secure` automatically so a round-trip can never invalidate them.

```rust
use quark_launch::{LaunchedBrowser, LaunchOptions};
use std::path::Path;

let opts = LaunchOptions::persistent("work");   // stable, reused profile dir
let jar  = Path::new("work.json");

let mut b = LaunchedBrowser::launch(&profile, &opts)?;
b.load_session(jar)?;                            // restore before navigating
b.navigate("https://mail.google.com")?;
// ... work ...
b.save_session(jar)?;                            // persist the rotated tokens
```

From the CLI:

```bash
quark launch --profile work.json --persist work --session work.json --url https://mail.google.com
quark session work.json --profile work.json      # inspect: login status + device match
```

`quark session` reports the cookie counts, whether a **live Google login** is
present, the device stamp, and — given `--profile` — whether the jar was captured
under the same device identity.

## 2. You have to look like *the same device*

Persisting cookies is only half the job. Modern sign-in risk engines also
fingerprint the **device**: user-agent, platform, CPU/RAM, screen geometry and
DPR, GPU strings, timezone and locale. If those shift between runs, the site sees
a new machine using an old cookie — exactly the pattern that triggers a
re-challenge.

Quark derives a **device digest** (`session::device_digest`) from precisely those
durable fields. Because a profile is generated from a seed, the digest is stable:

```
same seed  ->  same device digest  ->  one device across restarts
```

Every saved session is **stamped** with the digest of the profile that created
it. When you restore a jar, Quark compares stamps:

| `device_matches` | meaning |
|---|---|
| `Some(true)`  | same identity — safe to reuse |
| `Some(false)` | captured under a *different* seed; reusing it risks a new-device challenge |
| `None`        | the jar has no stamp to compare |

A mismatch is surfaced as a launch warning rather than silently ignored.

### Practical rules

- **Pin the seed** for an identity you want to keep. `generate::profile(name, os,
  device, geo, SEED)` with a fixed `SEED` reproduces the same device every time.
- **Use `--persist <name>`** (or `LaunchOptions::persistent`). It reuses one
  on-disk user-data directory, so Chromium keeps its own cookie store, local
  storage and IndexedDB — belt and braces alongside the portable jar.
- **Keep timezone and locale matched to your exit IP** (see
  [fingerprinting](fingerprinting.md)); a timezone that contradicts the IP is both
  a consistency failure *and* a device-anomaly signal.

## What is deliberately *not* done

Quark will not fabricate or forge a session you do not have — it only persists and
restores cookies a real login produced in your own browser, under your own
control. See [`SECURITY.md`](../SECURITY.md) and the Responsible-use note in the
README.
