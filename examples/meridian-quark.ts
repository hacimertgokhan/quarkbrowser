/**
 * Quark + Meridian: launch a hardened, fingerprint-consistent browser with Quark,
 * then drive it screen-natively with Meridian (real mouse/keyboard, no DOM) and
 * use the CDP side-channel for cookies.
 *
 *   npm i meridian
 *   node --experimental-strip-types examples/meridian-quark.ts
 *
 * Prerequisites:
 *   - `quark` on PATH (cargo build --release; add target/release to PATH).
 *   - Meridian's engine available (Windows, for the screen-native half).
 *
 * See docs/meridian.md for the full picture.
 */
import { spawn } from 'node:child_process';
import { createInterface } from 'node:readline';

import { Meridian } from 'meridian';
import { Cdp } from 'meridian/dist/cdp.js'; // Meridian's minimal CDP client

interface QuarkEndpoint {
  wsEndpoint: string;
  host: string;
  port: number;
  pid: number;
  userDataDir: string;
}

/**
 * Launch Quark in bridge mode and read the single JSON line it prints: the CDP
 * endpoint of a browser already hardened with the given profile.
 */
function launchQuark(profilePath: string): Promise<{ endpoint: QuarkEndpoint; stop: () => void }> {
  return new Promise((resolve, reject) => {
    const child = spawn('quark', ['bridge', '--profile', profilePath], { stdio: ['pipe', 'pipe', 'inherit'] });
    const rl = createInterface({ input: child.stdout });
    const stop = () => {
      try { child.stdin.write('\n'); } catch {}
      child.kill();
    };
    rl.on('line', (line) => {
      try {
        const endpoint = JSON.parse(line) as QuarkEndpoint;
        if (endpoint.wsEndpoint) resolve({ endpoint, stop });
      } catch {
        /* not the JSON line yet */
      }
    });
    child.on('error', reject);
    child.on('exit', (code) => reject(new Error(`quark exited early (${code})`)));
  });
}

async function main() {
  const profile = process.argv[2] ?? 'profiles/desktop-windows-chrome.json';

  // 1. Quark launches the browser with a consistent fingerprint + hardening.
  const { endpoint, stop } = await launchQuark(profile);
  console.log('Quark endpoint:', endpoint.wsEndpoint);

  try {
    // 2a. CDP side-channel — e.g. seed or read cookies.
    const cdp = await Cdp.connect(endpoint.wsEndpoint);
    const { cookies } = await cdp.send<{ cookies: unknown[] }>('Network.getAllCookies');
    console.log(`current cookies: ${cookies.length}`);
    cdp.close();

    // 2b. Screen-native driving — Meridian locks onto the OS window and uses
    //     real input (OCR + SendInput). This is what leaves no automation trace.
    await using meridian = await Meridian.launch();
    const win = await meridian.window({ process: 'chrome' });
    await win.click('Sign in');     // found on screen by OCR, clicked with real input
    await win.type('hello world');  // real keystrokes, humanized timing
  } finally {
    stop();
  }
}

main().catch((err) => {
  console.error(err);
  process.exit(1);
});
