<div align="center">

<img src="docs/assets/banner.png" alt="Quark Browser" width="820">

<p>
<a href="https://github.com/hacimertgokhan/quarkbrowser/actions/workflows/ci.yml"><img alt="CI" src="https://github.com/hacimertgokhan/quarkbrowser/actions/workflows/ci.yml/badge.svg"></a>
<a href="https://github.com/hacimertgokhan/quarkbrowser/releases/latest"><img alt="Release" src="https://img.shields.io/github/v/release/hacimertgokhan/quarkbrowser?color=5f7a47"></a>
<a href="LICENSE"><img alt="License: MIT" src="https://img.shields.io/badge/license-MIT-blue.svg"></a>
<img alt="Engine: Rust" src="https://img.shields.io/badge/engine-Rust-b7410e.svg">
<img alt="unsafe: forbidden" src="https://img.shields.io/badge/unsafe-forbidden-success.svg">
<img alt="status: alpha" src="https://img.shields.io/badge/status-alpha-d29922.svg">
</p>

**A high-performance, low-footprint anti-detect browser framework — written in Rust.**

Consistent, configurable fingerprints sites can't tell from a real device · timezone matched to the exit IP ·
humanized mouse, keyboard **and** touch · durable sessions that stay logged in as one device · fake camera/mic ·
proxy/VPN with leak detection · **verify real traffic actually happened** · drive it all with
[Meridian](https://github.com/hacimertgokhan/meridian).

[Install](#install) · [Quick start](#quick-start) · [Features](#features) · [Benchmarks](benchmarks/) · [Library](#use-it-from-code) · [CLI](#cli-reference) · [Docs](docs/README.md) · [Roadmap](docs/roadmap.md)

<br>

<img src="docs/assets/motion.gif" alt="Humanized mouse path from Quark's motion engine" width="600">

<sub>A real path from Quark's motion engine — Bézier bow, variable speed, overshoot-and-correct. Made with <code>quark motion</code>.</sub>

</div>

---

> ### ⚗️ Alpha — built in the open
> Quark is in **active, early development**. The Tier 1 runtime layer below works today and every feature here is
> covered by tests (80+ unit/integration plus live checks against real Chrome). The project is young: APIs may shift,
> the deeper **Tier 0** engine/core layer is **planned, not built yet** (the `patches/` and `build/` dirs are
> scaffolding — see the [roadmap](docs/roadmap.md)), and the
> [benchmarks](benchmarks/) are a framework to fill, not a finished leaderboard. Feedback, issues and PRs are very
> welcome.

## Why Quark

Modern fingerprinting doesn't look at one value — it looks for **contradictions**. A browser that claims to be
mobile but has no touch points, carries a Windows user-agent but reports an Apple GPU, announces the Istanbul
timezone while leaving through a German IP, or quietly says `HeadlessChrome` is flagged instantly, no matter how
clever its canvas noise is.

Quark treats a browser identity as **one coherent model** — navigator, screen, WebGL/WebGPU, hardware, fonts,
plugins, timezone, locale, geolocation and proxy — and refuses to let the pieces contradict each other. The identity
is pure, memory-safe Rust: fast, reproducible from a seed, and serialisable to a single JSON profile you can store,
share and version.

## Just open it

Quark is also a **standalone browser you can double-click**. Grab the archive for your OS from the
[**latest release**](https://github.com/hacimertgokhan/quarkbrowser/releases/latest), unpack it, and open it:

- **Windows** — double-click `quark.exe` (or `Launch Quark Browser.bat`)
- **macOS** — double-click `Launch Quark Browser.command`
- **Linux** — run `./quark` or `Launch Quark Browser.sh`

Want it as a proper app in your menu / Launchpad? Run **`quark install`** (and `quark uninstall` to remove). The
one-line installer below does this for you and **verifies the release's SHA-256 checksum** before installing.

No browser installed? **Quark downloads one for you** (a pinned Chrome-for-Testing into `~/.quark-browsers`, one time)
and opens. You land on a **Quark dashboard tab** — a green control center with identity (OS / device / country / seed),
WebRTC and IP-stack toggles, one-click **leak** and **traffic-verify** checks, and toast notifications for every action.
Sites open in normal browser tabs with the browser's native chrome — tabs, address bar, resizing and fullscreen all
behave normally, so the page is never covered by an overlay. Everything in English, no terminal required.

Prefer the command line? `quark` (no arguments) opens the same app; every subcommand below is still there.

## Install

### Direct download (prebuilt binaries)

One line — downloads the right binary from the latest release and installs `quark`:

```bash
curl -fsSL https://raw.githubusercontent.com/hacimertgokhan/quarkbrowser/main/install.sh | sh
```

Or grab an archive yourself from the [**latest release**](https://github.com/hacimertgokhan/quarkbrowser/releases/latest):
Linux (`x86_64`), macOS (`aarch64` / `x86_64`), Windows (`x86_64`). Unpack and put `quark` on your `PATH`.

### With Cargo

```bash
cargo install --git https://github.com/hacimertgokhan/quarkbrowser quark-cli
```

### From source

```bash
git clone https://github.com/hacimertgokhan/quarkbrowser && cd quarkbrowser
cargo build --release    # binary at target/release/quark
```

> Quark drives a Chromium-family engine. It uses one you already have (Chrome, Chromium, Brave, Edge) and, if none is
> found, **downloads a pinned Chrome-for-Testing** into `~/.quark-browsers` on first run (override with
> `$QUARK_BROWSERS_DIR`). Run `quark doctor` to check. It doesn't *ship* an engine — see the
> [Tier 0 roadmap](docs/roadmap.md) for the patched-engine build.

## Quick start

```bash
quark doctor                                              # is a browser installed?
quark generate --os windows --device desktop --country US --seed 42 -o my.json
quark show my.json                                        # human summary
quark validate my.json                                    # consistency gate (exits non-zero on error)
quark checkup my.json                                     # leak audit (WebRTC / dual-stack / timezone-IP)

quark launch --profile my.json --url https://abrahamjuliot.github.io/creepjs/   # headful by default
quark launch --profile my.json --persist work --session work.json --url https://mail.google.com  # stay logged in
quark session work.json --profile my.json                 # inspect the saved login + device match
quark leak-check --profile my.json                        # read the REAL public IPv4/IPv6
quark bridge  --profile my.json                           # print a CDP endpoint for Meridian
```

> **Run headful.** A visible window is far less detectable than headless; headless is a giveaway. Quark is headful by
> default and warns if you ask for `--headless` (keep that for screenshots/CI).

## See it lie

The screenshot below was taken **on a Linux host** by `quark screenshot`. The page reads whatever the browser reports —
and Quark has it convinced it's a German Windows desktop with an NVIDIA RTX 3060, with `navigator.webdriver` neutralised
and `HeadlessChrome` hidden:

<div align="center">
<img src="docs/assets/fingerprint-windows-de.png" alt="Quark presenting a Windows/German fingerprint on a Linux host" width="720">
</div>

Same page, same machine, as a Turkish Android phone and a US Mac — one tool, three consistent identities:

<div align="center">
<img src="docs/assets/fingerprint-android-tr.png" alt="Android/Turkish fingerprint" width="290">
&nbsp;&nbsp;
<img src="docs/assets/fingerprint-macos-us.png" alt="macOS/US fingerprint" width="290">
</div>

<sub>Every image here was generated by Quark itself (<code>quark screenshot</code>, <code>quark motion</code>) — nothing is mocked up.</sub>

## Features

#### Standalone app with a dashboard
`quark app` (the default with no arguments) opens a hardened browser and a **green Quark dashboard tab** — identity
switcher, WebRTC / IP-stack toggles, one-click leak / traffic-verify, and toast notifications — all served by a tiny
local control server. Browsing uses the real browser chrome (tabs, address bar, resize, fullscreen); nothing is injected
over the page. Interactive desktop sessions get a responsive viewport, while mobile profiles keep their emulated one.
The release binary opens it on double-click. No browser installed? Quark downloads one automatically.

#### Fingerprint — one coherent, seeded identity
Drives `navigator` + `userAgentData` (Client Hints), screen/DPR, WebGL `UNMASKED_*`, the **WebGPU adapter**, hardware,
fonts, `plugins`/`mimeTypes`, Battery, `connection`, `mediaDevices`, speech voices and `screen.orientation` — all from
one seed, so an identity stays **stable across sessions** or rotates deterministically. Desktop / mobile / tablet across
Windows, macOS, Linux, Android, iOS.

#### Consistency checker — the anti-detect core
Rejects profiles that contradict themselves: CPU/memory vs `navigator`, UA vs platform, GPU vs OS, language vs geo, and
**timezone vs the proxy exit IP**. `quark validate` fails CI on any error.

#### Leak detection — static **and** live
`quark checkup` audits a profile for WebRTC leaks, the **dual-stack IPv4/IPv6** trap, and timezone/IP mismatches.
`quark leak-check` launches the browser and reads the *actual* public IPv4 and IPv6 it exits from.

#### Proxy / VPN — paste a URL, done
`Proxy::parse` takes what a provider gives you — `scheme://user:pass@host:port`, bare `host:port`, IPv6 (bracketed or
bare), percent-encoded credentials — across http / https / socks5, IPv4 **and** IPv6 (literals auto-bracketed). Set an
expected exit country and the timezone/IP rule is enforced. One command checks a proxy end to end:

```bash
quark proxy socks5://user:pass@1.2.3.4:1080 --expected-country DE
#   exit IPv4 : 203.0.113.9   exit IPv6 : (none)
#   expected tz : Europe/Berlin (DE)   result : proxy carried traffic
```

WebRTC local-IP leak protection is on by default; `--ip-version v4|v6` pins the stack to avoid the dual-stack leak.

#### Humanized behaviour — mouse, keyboard **and** touch
A motion engine produces realistic mouse paths (Bézier + overshoot + tremor), scrolling, clicks and dwell timings; a
**typing engine** that makes adjacent-key typos, backspaces and retypes with thinking pauses; and a **touch engine** for
mobile/iOS — tap, double-tap, long-press, and eased, slightly-curved **swipe/fling** with momentum and a natural lift.
All emitted as concrete event sequences for an automation layer to replay.

#### Fake camera & microphone — undetectable
When a site asks for the camera or mic, Quark presents a **synthesized device** (permission auto-granted) so
`getUserMedia` just works — no real hardware touched. Feed it a clip (`--fake-video clip.y4m`) or let Quark generate a
lifelike one (`--make-camera cam.y4m`). Crucially, the track labels are **sanitised**: a site sees `Integrated Camera` /
`Microphone (Realtek(R) Audio)`, never Chromium's give-away `Fake Default Audio Input` or the backing file path.

#### Did it *actually* work? — traffic & playback verification
"Opened the page" ≠ "the page loaded". `quark verify` reads the browser's own Performance timeline to confirm a **real
TLS handshake**, HTTP status, negotiated protocol (h2/h3) and the **bytes** that actually came down — and, for media,
that a `<video>` genuinely **advanced its playback clock** (the far side accepted and is streaming). So you can assert a
YouTube video really played or a blog article really loaded, not just that you navigated.

```bash
quark verify https://example.com/
#   protocol/TLS : h3 / yes    handshake : yes (connect 40ms, TLS 40ms, TTFB 43ms)
#   bytes : doc 634 B, 1 sub-resources = 1679 B    real traffic : yes
```

#### Durable sessions — stay logged in, as one device
Captures and restores cookies **losslessly** — Secure / HttpOnly / SameSite, the `__Secure-`/`__Host-` prefix rules and
CHIPS partition keys all intact — so a Google (or any) login survives a full restart. It understands the login-anchor
cookies (`SID`, `__Secure-1PSID`, the rotating `__Secure-1PSIDTS` refresh token, …) and re-saves the rotating ones every
run. Each profile seed carries a **stable device identity**, and sessions are stamped with it: reuse the same seed and
the site sees **one device across restarts**, not a new one to re-challenge.

<div align="center">
<img src="docs/assets/session-persistence.png" alt="A Google login restored after a full browser restart, under the same device identity" width="760">
</div>

<sub>Real output: a login saved in run #1 is restored in run #2 with the same device digest — verified live against Chrome 158 in <code>tests/session.rs</code>.</sub>

#### Launch hardening & de-Googling
Strips automation signals (`AutomationControlled`, `navigator.webdriver`, `HeadlessChrome`) and silences Chrome's
background Google integrations (variations, UMA, Safe-Browsing reporting, translate, optimization guide, domain
reliability, crash reporting, …).

#### Network policy & runtime controls
Bandwidth throttling, per-domain rate limiting, resource-type blocking, offline mode — plus live controls on a running
browser (navigate, evaluate, cookies get/set/clear, geolocation, URL blocking, screenshots).

#### Automation-ready — built to be driven by Meridian
Quark is the **stealth browser**; [**Meridian**](https://github.com/hacimertgokhan/meridian) is the **hands**. Launch a
hardened, consistent identity and hand its CDP endpoint to Meridian for **screen-native, DOM-free** driving — Meridian
acts on what's on screen with real input, and Quark feeds it the humanized mouse/keyboard/touch sequences above so the
motion is indistinguishable from a person. See [Meridian integration](docs/meridian.md).

```bash
quark bridge --profile my.json           # prints a CDP endpoint (JSON) for Meridian to attach to
```

```ts
// examples/meridian-quark.ts — Quark launches the identity, Meridian drives it.
import { Meridian } from "meridian";
const endpoint = JSON.parse(execSync("quark bridge --profile my.json").toString());
const agent = await Meridian.attach(endpoint.webSocketDebuggerUrl);
await agent.goto("https://example.com");
await agent.humanClick("text=Sign in");   // replayed with Quark's humanized motion
```

## Use it from code

```rust
use quark_core::{ProfileBuilder, Os, DeviceKind, WebRtcPolicy, IpVersion};
use quark_core::behavior::Behavior;
use quark_launch::{LaunchedBrowser, LaunchOptions};

// Build a consistent identity — WebRTC and IP-stack are one line each.
let profile = ProfileBuilder::new(Os::Windows, DeviceKind::Desktop)
    .country("DE")
    .webrtc(WebRtcPolicy::DisableNonProxiedUdp)
    .ip_version(IpVersion::V4)                  // avoid the dual-stack leak
    .behavior(Behavior::fast_human())
    .build();

// Launch headful and drive it.
let mut b = LaunchedBrowser::launch(&profile, &LaunchOptions::default())?;
b.navigate("https://example.com")?;
let ips = b.detect_public_ips()?;               // live leak check
# Ok::<(), Box<dyn std::error::Error>>(())
```

```rust
// Stay logged in across restarts — one durable, same-device profile.
use quark_core::generate;
use quark_core::device::{DeviceKind, Os};
use quark_core::geo::Geo;
use quark_launch::{LaunchedBrowser, LaunchOptions};
use std::path::Path;

let profile = generate::profile("work", Os::Windows, DeviceKind::Desktop, Geo::frankfurt(), 42);
let opts = LaunchOptions::persistent("work");         // stable user-data dir, kept between runs
let jar = Path::new("work.json");

let mut b = LaunchedBrowser::launch(&profile, &opts)?;
b.load_session(jar)?;                                 // restore the login (if any)
b.navigate("https://mail.google.com")?;
// ... use the browser ...
b.save_session(jar)?;                                 // persist rotated cookies, stamped with this device
# Ok::<(), Box<dyn std::error::Error>>(())
```

```rust
// Humanized input, ready for an automation layer to replay.
use quark_core::{behavior::Behavior, motion::{self, Point}, typing};
let b = Behavior::human();
let path   = motion::mouse_path_seeded(Point::new(0.0,0.0), Point::new(640.0,360.0), &b, 7);
let typed  = typing::type_text_seeded("hello world", &b, 7);   // includes typos + corrections
```

## CLI reference

| Command | What it does |
|---|---|
| `quark app` | Open the standalone browser with its dashboard (the default with no arguments) |
| `quark install` / `uninstall` | Register / remove Quark as a desktop app (menu entry, icon) |
| `quark doctor` | Check platform + find a Chromium-family browser |
| `quark generate` | Generate a consistent profile (`--os --device --country --seed --webrtc --ip-version`) |
| `quark validate <p>` | Consistency gate (non-zero exit on error) |
| `quark checkup <p>` | Static leak audit (WebRTC / dual-stack / timezone-IP) |
| `quark show <p>` | Human-readable summary |
| `quark launch` | Launch a hardened, headful browser (`--persist <name>`, `--session <file>`, `--proxy <url>`, `--fake-media`, `--make-camera <f>`) |
| `quark verify <url>` | Launch and prove **real traffic** (TLS/status/bytes); `--playback <sel>` checks a video actually plays |
| `quark proxy <url>` | Check a proxy end to end: real exit IPv4/IPv6, dual-stack warning, expected timezone |
| `quark session <jar>` | Inspect a saved session (cookies, Google login, device stamp; `--profile` checks the device match) |
| `quark leak-check` | Launch headless and report the real public IPv4/IPv6 |
| `quark bridge` | Launch and print a CDP endpoint (JSON) for Meridian |
| `quark screenshot <url>` | Capture a PNG through a profile |
| `quark motion` | Print a humanized mouse path (JSON) |
| `quark gesture` | Print a humanized touch gesture (JSON) — tap/swipe/fling/long-press (mobile/iOS) |
| `quark type <text>` | Print a humanized keystroke sequence with typos (JSON) |
| `quark completions <shell>` | Shell completions (bash/zsh/fish/powershell/elvish) |

## Workspace

| Crate | Responsibility |
|---|---|
| [`quark-core`](crates/quark-core) | Fingerprint model, generation, **consistency**, geo, **proxy** (URL parse), behaviour, **motion**/**typing**/**touch**, network, **leak audit**, **durable sessions** (cookie jar + device identity), **media** (fake camera/mic), **traffic verification**, `ProfileBuilder`, stealth-script generation. No I/O. |
| [`quark-cdp`](crates/quark-cdp) | Minimal synchronous Chrome DevTools Protocol client. |
| [`quark-launch`](crates/quark-launch) | Browser discovery, hardened + de-Googled launch, CDP overrides, runtime controls. |
| [`quark-cli`](crates/quark-cli) | The `quark` binary — all subcommands **and the standalone app shell** (dashboard + local control server). |

All crates are `#![forbid(unsafe_code)]`. See [architecture](docs/architecture.md) for the honest two-tier design
(runtime injection now, engine patching scaffolded under [`patches/`](patches) and [`build/`](build)).

## Tested, end to end

- **84 unit + integration tests** across every crate — generation determinism, the consistency checker catching real
  contradictions, leak auditing, IPv6 bracketing, humanized typing & touch gestures, lossless cookie round-trips
  (Secure/`__Secure-` prefix preserved), device-identity stability, proxy-URL parsing, fake-media flags, the Y4M writer,
  traffic-trace verdicts, the app's HTTP request parsing and identity mapping, browser-download platform logic, builder,
  arg building (including responsive vs. mobile viewport), CDP discovery.
- **Live tests against real Chrome 158** — assert from inside the page that `webdriver` is `false`, platform is `Win32`,
  cores/UA/WebGL are spoofed; that a **Google login survives a restart** under the same device identity; that a
  **fake camera really plays** a generated clip while its track label stays believable (no `Fake …`, no file path).
- **An A/B test** (vanilla browser vs Quark) proves the fingerprint genuinely changes (Linux→Win32, 32→12 cores,
  different WebGL vendor) and that `HeadlessChrome` is hidden.
- **Benchmarks** (`cargo bench`) — every hot path is sub-millisecond:

  | Operation | Time |
  |---|---|
  | Generate a full identity | ~0.46 µs |
  | Validate consistency | ~0.06 µs |
  | Render the stealth script | ~3.3 µs |
  | Generate a humanized mouse path | ~2.9 µs |

```bash
cargo test                                                   # unit + integration
QUARK_TEST_BROWSER=/path/to/chrome cargo test -p quark-launch --test e2e      # live
QUARK_TEST_BROWSER=/path/to/chrome cargo test -p quark-launch --test ab       # A/B
QUARK_TEST_BROWSER=/path/to/chrome cargo test -p quark-launch --test session  # login survives restart
QUARK_TEST_BROWSER=/path/to/chrome cargo test -p quark-launch --test media    # fake camera really plays
cargo bench -p quark-core
```

## How it compares

Quark lives alongside [Camoufox](https://github.com/daijro/camoufox) and BotBrowser. Where each one works:

- **Tier 1 — runtime (what Quark ships today).** Launch hardening + injection neutralise the common and mid-tier tells
  (`webdriver`, `HeadlessChrome`, zero `outerWidth`, empty plugins, permission/notification contradictions, GPU↔OS
  mismatches, timezone↔IP) and keep every signal internally consistent.
- **Tier 0 — engine/core (Quark's roadmap, not shipped).** The deepest layer, where the few tells no page-side JS can
  touch live (CDP presence, some timing oracles). **Camoufox and BotBrowser work here today; Quark does not — yet.** Its
  `patches/` and `build/` directories are scaffolding, and closing this gap is the plan — see the
  [roadmap](docs/roadmap.md).

So, plainly: today Quark is a **Tier 1** tool. It is **alpha** — young, moving fast, and not yet engine-level. The
[`benchmarks/`](benchmarks/) folder has a neutral probe ([`detect.js`](benchmarks/detect.js)) and a scorer
([`scorecard.mjs`](benchmarks/scorecard.mjs)) you run against each browser to generate a real, reproducible comparison —
we publish the method, not invented numbers.

## Responsible use

Quark is a privacy and anti-detection research framework, in the spirit of
[Camoufox](https://github.com/daijro/camoufox) and BotBrowser. Use it **only** on systems, sites and accounts you are
authorised to operate, in line with the terms and laws that apply to you. Do not use it for fraud, unauthorised access,
or to harm others. See [`SECURITY.md`](SECURITY.md).

## Contributing

Contributions welcome — see [`CONTRIBUTING.md`](CONTRIBUTING.md) and the [Code of Conduct](CODE_OF_CONDUCT.md).
A new fingerprint surface must come with a consistency rule and a test.

## License

[MIT](LICENSE) © 2026 Hacı Mert Gökhan and the Quark Browser contributors.
