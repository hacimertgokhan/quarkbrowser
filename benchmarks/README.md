# Benchmarks

> **Alpha.** Quark is in early development. These are the axes we measure on and
> the harness to measure them; the comparison table is filled by *running* the
> harness on each browser, not from vendor claims. Numbers you generate locally
> are the source of truth — please open a PR with your results.

Quark is compared against the tools in its space:

- **Camoufox** — a Firefox-based anti-detect browser (github.com/daijro/camoufox)
- **BotBrowser** — a patched-Chromium anti-detect browser
- **Puppeteer + stealth** — the common baseline
- **Vanilla Chrome (headful)** — the ceiling to blend into
- **Headless Chrome** — the thing that gets flagged

## What we measure

### 1. Detection evasion (correctness — the point of the tool)
A browser is flagged on **contradictions**, so we score *signals*, not a single
number. [`detect.js`](detect.js) dumps every signal a detector inspects; a run
is "clean" when none of the red flags trip and the identity surface is
internally consistent.

| Signal | Flagged when |
|---|---|
| `navigator.webdriver` | `true` |
| `window.chrome` / `.runtime` | missing on a Chrome UA |
| user-agent | contains `HeadlessChrome` |
| `outerWidth` / `outerHeight` | `0` (headless) |
| `navigator.plugins` | empty on desktop Chrome |
| `pdfViewerEnabled` | `false` on Chrome |
| permissions vs `Notification.permission` | `prompt` while `denied` |
| `Function.prototype.toString` | overridden fns not `[native code]` |
| WebGL `UNMASKED_*` vs OS | GPU/OS mismatch |
| timezone / locale | contradicts the exit IP |

Public detection pages to run against:
[CreepJS](https://abrahamjuliot.github.io/creepjs/),
[bot.sannysoft.com](https://bot.sannysoft.com/),
[fingerprint-scan](https://fingerprint.com/products/bot-detection/),
[pixelscan](https://pixelscan.net/).

### 2. Performance (the "high-performance, low-footprint" claim)
- **Cold start** — time from launch to first usable CDP command.
- **RSS** — resident memory of the control process (not the engine).
- **Core hot paths** — generation, consistency, stealth-script render, motion.
  These are real, measured with `criterion` (`cargo bench -p quark-core`):

  | Operation | Time |
  |---|---|
  | Generate a full identity | ~0.46 µs |
  | Validate consistency | ~0.06 µs |
  | Render the stealth script | ~3.3 µs |
  | Generate a humanized mouse path | ~2.9 µs |

### 3. Humanization (does it move like a person?)
- Mouse paths: curvature, variable speed, overshoot-and-correct (not linear).
- Typing: adjacent-key typos + backspaces, variable rhythm (not constant WPM).
- Touch (mobile/iOS): tap contact time, eased/curved swipes, momentum flicks.

## How to run

```bash
# 1. Launch each browser with a CDP endpoint and run the probe in a page.
quark bridge --profile a-windows-de.json        # Quark's endpoint for a driver
# (for Camoufox/BotBrowser/Chrome, launch each with --remote-debugging-port)

# 2. Evaluate benchmarks/detect.js in a page on each and save the JSON:
#    results/quark.json, results/camoufox.json, results/botbrowser.json, ...

# 3. Score and diff them:
node benchmarks/scorecard.mjs results/*.json
```

## Comparison matrix (fill by running)

Legend: ✅ clean · ⚠️ partial · ❌ flagged · — not yet measured

| Signal / axis | Quark (alpha) | Camoufox | BotBrowser | Puppeteer-stealth | Headless Chrome |
|---|---|---|---|---|---|
| `navigator.webdriver` hidden | ✅ | — | — | ⚠️ | ❌ |
| `HeadlessChrome` hidden | ✅ | — | — | ⚠️ | ❌ |
| `outerWidth/Height` non-zero | ✅ | — | — | ❌ | ❌ |
| plugins / pdfViewerEnabled | ✅ | — | — | ⚠️ | ❌ |
| permissions ↔ Notification | ✅ | — | — | ⚠️ | ❌ |
| WebGL ↔ OS consistent | ✅ | — | — | ⚠️ | — |
| timezone ↔ exit IP enforced | ✅ | — | — | ❌ | ❌ |
| canvas / audio noise | ✅ | — | — | ⚠️ | ❌ |
| engine/core tells (Tier 0) | ❌ not yet (roadmap) | engine-patched | engine-patched | ❌ | ❌ |
| memory footprint | — | — | — | — | — |
| cold start | — | — | — | — | — |

> **Honest status.** Today Quark is a **Tier 1** tool — runtime injection + launch
> hardening — and it clears the common and mid-tier tells. **Tier 0**, the
> engine/core layer where the last tells no page-side JS can touch live (CDP
> presence, some timing oracles), is **not done**: Camoufox and BotBrowser work
> at that layer today, Quark does not — yet. The [`../build`](../build) pipeline
> and [`../patches`](../patches) are the start of that work (see the
> [roadmap](../docs/roadmap.md)); until a patched engine actually builds, this row
> stays ❌ for Quark. That's why it's **alpha**.
