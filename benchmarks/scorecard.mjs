#!/usr/bin/env node
// Score detect.js dumps and print a side-by-side table.
//   node benchmarks/scorecard.mjs results/quark.json results/camoufox.json ...
// Each file is the JSON that benchmarks/detect.js returns for one browser.
import { readFileSync } from "node:fs";
import { basename } from "node:path";

// A check returns true when the browser PASSES (i.e. is NOT flagged).
const CHECKS = [
  ["webdriver hidden",        (d) => d.webdriver === false || d.webdriver == null],
  ["chrome object present",   (d) => d.hasChrome === true && d.hasChromeRuntime === true],
  ["UA not headless",         (d) => d.uaHasHeadless === false],
  ["outerWidth non-zero",     (d) => Number(d.outerWidth) > 0 && Number(d.outerHeight) > 0],
  ["plugins present",         (d) => Number(d.pluginsLength) >= 1],
  ["pdfViewerEnabled",        (d) => d.pdfViewerEnabled === true],
  ["permissions consistent",  (d) => !(d.notificationPermission === "denied" && d.permissionsState === "prompt")],
  ["toString native",         (d) => d.functionToStringNative === true],
  ["WebGL vendor present",    (d) => !!(d.webgl && d.webgl.vendor)],
  ["timezone present",        (d) => !!d.timezone],
];

const files = process.argv.slice(2);
if (files.length === 0) {
  console.error("usage: node scorecard.mjs <result1.json> [result2.json ...]");
  process.exit(1);
}

const browsers = files.map((f) => ({
  name: basename(f).replace(/\.json$/, ""),
  data: JSON.parse(readFileSync(f, "utf8")),
}));

const pad = (s, n) => String(s).padEnd(n);
const w = Math.max(22, ...CHECKS.map(([n]) => n.length + 2));
const col = Math.max(10, ...browsers.map((b) => b.name.length + 2));

let header = pad("check", w);
for (const b of browsers) header += pad(b.name, col);
console.log(header);
console.log("-".repeat(header.length));

const totals = browsers.map(() => 0);
for (const [name, fn] of CHECKS) {
  let row = pad(name, w);
  browsers.forEach((b, i) => {
    let ok = false;
    try { ok = !!fn(b.data); } catch { ok = false; }
    if (ok) totals[i]++;
    row += pad(ok ? "PASS" : "flag", col);
  });
  console.log(row);
}
console.log("-".repeat(header.length));
let score = pad(`score / ${CHECKS.length}`, w);
browsers.forEach((b, i) => { score += pad(`${totals[i]}/${CHECKS.length}`, col); });
console.log(score);
