# Meridian integration

[Meridian](https://github.com/hacimertgokhan/meridian) is a screen-native browser automation
framework — it drives real browsers through OCR and real mouse/keyboard input, with **no DOM and
no WebDriver**. That pairs naturally with Quark:

> **Quark** makes the browser *look* like a real device and a real user's machine.
> **Meridian** makes it *act* like a real person — moving the real mouse, typing real keys.

Together they close both halves of the detection problem: a consistent, hardened fingerprint
*and* human input that leaves no automation protocol trace.

## How they connect

Quark launches a hardened, de-Googled browser and exposes a CDP endpoint. Meridian attaches to
it two ways:

1. **Screen-native driving** — Meridian locks onto the OS window and uses OCR + `SendInput` to
   click, type and scroll like a human. This is where Quark's [motion engine](fingerprinting.md)
   and `behavior` model feed realistic timings.
2. **CDP side-channel** — the same endpoint is used for cookies and session transfer
   (`Storage.getCookies` / `setCookies`), exactly as in Meridian's existing `cdp.ts`/`browser.ts`.

```
quark bridge --profile p.json
   │  spawns a hardened browser, applies all overrides
   ▼
{ "wsEndpoint": "ws://127.0.0.1:PORT/devtools/browser/…", "host": "127.0.0.1",
  "port": PORT, "pid": 12345, "userDataDir": "…" }
   │
   ├── Meridian.window({ process: 'chrome', … })  →  screen-native clicks/typing (OCR + SendInput)
   └── Cdp.connect(wsEndpoint)                     →  cookies / session transfer
```

## Minimal flow

```bash
# 1. Quark launches the hardened browser and prints its endpoint.
quark bridge --profile p.json
```

```ts
// 2. Meridian attaches and drives it. (See examples/meridian-quark.ts.)
import { spawn } from 'node:child_process';
import { Meridian } from 'meridian';
import { Cdp } from 'meridian/dist/cdp.js';

const endpoint = await launchQuark('p.json');        // parse the JSON line above
await using meridian = await Meridian.launch();
const win = await meridian.window({ process: 'chrome' });   // lock onto the OS window
await win.click('Sign in');                                 // OCR + real input
const cdp = await Cdp.connect(endpoint.wsEndpoint);         // cookies via CDP
```

A complete, commented example is in [`examples/meridian-quark.ts`](../examples/meridian-quark.ts).

## Platform note

Meridian's engine is **Windows-only** today (it uses `SendInput` and `Windows.Media.Ocr`), so the
*screen-native* half runs on Windows. Quark itself is cross-platform, and the **CDP side-channel**
works anywhere. On Linux/macOS you can still use Quark + CDP automation while the OCR driving
lands on Windows.

## Why not just use CDP for everything?

Because CDP input (`Input.dispatchMouseEvent`, `Input.insertText`) is synthetic and increasingly
fingerprinted — `isTrusted`, event cadence, and the DevTools attachment itself are tells. Meridian
uses the *real* OS input path, which is why Quark exposes a window to drive rather than only a
protocol to script.
