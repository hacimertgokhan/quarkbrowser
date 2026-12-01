# Contributing to Quark Browser

Thanks for your interest — contributions are welcome.

## Ground rules

- Be respectful; see the [Code of Conduct](CODE_OF_CONDUCT.md).
- Quark is a privacy/anti-detection **research** framework. Contributions must not be aimed at
  fraud, unauthorised access, or targeting individuals. See [SECURITY.md](SECURITY.md).
- All source code, comments and messages are written in **English**.

## Development

```bash
cargo build
cargo test            # unit + integration tests (no browser needed)
cargo clippy --all-targets -- -D warnings
cargo fmt --all
```

### End-to-end tests (optional, needs a real browser)

```bash
QUARK_TEST_BROWSER=/path/to/chrome cargo test -p quark-launch --test e2e -- --nocapture
```

A standalone Chrome-for-Testing build works well:

```bash
npx @puppeteer/browsers install chrome@stable --path ~/.quark-browsers
```

### Benchmarks

```bash
cargo bench -p quark-core
```

## Project layout

| Crate | What goes here |
|---|---|
| `quark-core` | Fingerprint model, generation, consistency, geo, proxy, behaviour, motion, network, leak audit, stealth-script generation. **No I/O.** |
| `quark-cdp` | The CDP client. |
| `quark-launch` | Browser discovery, launch flags, CDP overrides, runtime controls. |
| `quark-cli` | The `quark` binary. |

## Pull requests

1. Fork and create a feature branch.
2. Keep PRs focused; describe the behaviour change.
3. Add or update tests. New fingerprint surfaces **must** come with a consistency rule and a test.
4. `cargo test`, `cargo clippy` and `cargo fmt` must pass.
5. Update `CHANGELOG.md` under "Unreleased".

## Adding a fingerprint surface

A new surface is only useful if it stays consistent. When you add one:

1. Model it in `quark-core::fingerprint` (or a focused module).
2. Generate it coherently in `quark-core::generate`.
3. Add a rule in `quark-core::consistency` so a contradiction is caught.
4. Emit it in `quark-core::spoof` (and/or as a CDP override in `quark-launch`).
5. Test the happy path **and** a deliberately broken one.
