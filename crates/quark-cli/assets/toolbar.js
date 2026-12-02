// Quark integrated toolbar — injected into every page in `quark app` mode.
// A slim browser chrome rendered in a closed shadow root (isolated from the
// page) that talks to the local Quark control server. Visual language: the
// Zeslee layout with the ikas palette and the ikas logo mark / icon style.
(() => {
  "use strict";
  const QBASE = "__QUARK_BASE__"; // replaced with http://127.0.0.1:<port> at inject time
  try { if (location.origin === QBASE) return; } catch (e) {}
  if (window.__quarkToolbar) return;
  window.__quarkToolbar = true;

  // The ikas mark (angular "k"), reused as the Quark brand glyph.
  const MARK = 'M21.8913 9.40464H11.1187C11.0821 9.40464 11.0469 9.39014 11.021 9.36432C10.995 9.3385 10.9804 9.30346 10.9804 9.26691V1.18496C10.9804 0.752555 10.4383 0.556688 10.1607 0.889038L-0.286989 13.3951C-0.343343 13.4626 -0.379245 13.5448 -0.390492 13.632C-0.401739 13.7191 -0.387866 13.8077 -0.350497 13.8872C-0.313128 13.9668 -0.253809 14.0341 -0.179483 14.0813C-0.105157 14.1285 -0.0188985 14.1536 0.0691963 14.1536H10.8423C10.8789 14.1537 10.9141 14.1682 10.94 14.1941C10.9658 14.22 10.9804 14.255 10.9804 14.2916V22.3735C10.9804 22.8062 11.5227 23.0021 11.8003 22.6697L22.248 10.1637C22.3045 10.0961 22.3406 10.0138 22.3519 9.92656C22.3632 9.83927 22.3493 9.75058 22.3119 9.67089C22.2744 9.5912 22.215 9.52382 22.1405 9.47666C22.066 9.4295 21.9795 9.40452 21.8913 9.40464Z';

  // --- tiny icon set (ikas-style: thin, rounded, 24px grid) ------------------
  const I = {
    back: '<path d="M15 18l-6-6 6-6"/>',
    fwd: '<path d="M9 6l6 6-6 6"/>',
    reload: '<path d="M21 12a9 9 0 1 1-2.64-6.36"/><path d="M21 3v6h-6"/>',
    home: '<path d="M3 11l9-8 9 8"/><path d="M5 10v10h14V10"/>',
    gear: '<circle cx="12" cy="12" r="3"/><path d="M19.4 15a1.6 1.6 0 0 0 .3 1.8l.1.1a2 2 0 1 1-2.8 2.8l-.1-.1a1.6 1.6 0 0 0-1.8-.3 1.6 1.6 0 0 0-1 1.5V21a2 2 0 1 1-4 0v-.1a1.6 1.6 0 0 0-1-1.5 1.6 1.6 0 0 0-1.8.3l-.1.1a2 2 0 1 1-2.8-2.8l.1-.1a1.6 1.6 0 0 0 .3-1.8 1.6 1.6 0 0 0-1.5-1H3a2 2 0 1 1 0-4h.1a1.6 1.6 0 0 0 1.5-1 1.6 1.6 0 0 0-.3-1.8l-.1-.1a2 2 0 1 1 2.8-2.8l.1.1a1.6 1.6 0 0 0 1.8.3H9a1.6 1.6 0 0 0 1-1.5V3a2 2 0 1 1 4 0v.1a1.6 1.6 0 0 0 1 1.5 1.6 1.6 0 0 0 1.8-.3l.1-.1a2 2 0 1 1 2.8 2.8l-.1.1a1.6 1.6 0 0 0-.3 1.8V9a1.6 1.6 0 0 0 1.5 1H21a2 2 0 1 1 0 4h-.1a1.6 1.6 0 0 0-1.5 1z"/>',
    lock: '<rect x="4" y="11" width="16" height="9" rx="2"/><path d="M8 11V8a4 4 0 0 1 8 0v3"/>',
    search: '<circle cx="11" cy="11" r="7"/><path d="M20 20l-3.5-3.5"/>',
    shield: '<path d="M12 3l7 3v5c0 4.5-3 8-7 10-4-2-7-5.5-7-10V6z"/>',
    user: '<circle cx="12" cy="8" r="4"/><path d="M4 21a8 8 0 0 1 16 0"/>',
    close: '<path d="M18 6L6 18M6 6l12 12"/>',
    check: '<path d="M20 6L9 17l-5-5"/>',
    bolt: '<path d="M13 2L3 14h7l-1 8 10-12h-7z"/>',
    eye: '<path d="M2 12s3.5-7 10-7 10 7 10 7-3.5 7-10 7-10-7-10-7z"/><circle cx="12" cy="12" r="3"/>',
    save: '<path d="M19 21H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h11l5 5v11a2 2 0 0 1-2 2z"/><path d="M17 21v-8H7v8M7 3v5h8"/>',
  };
  const svg = (p, s = 18) => `<svg viewBox="0 0 24 24" width="${s}" height="${s}" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round">${p}</svg>`;
  const markSvg = (s = 15) => `<svg viewBox="-1 0 24 24" width="${s}" height="${s}" fill="currentColor" aria-hidden="true"><path d="${MARK}"/></svg>`;

  const host = document.createElement("div");
  host.id = "__quark_tb";
  host.style.cssText = "all:initial;position:fixed;top:0;left:0;right:0;z-index:2147483647;";
  const root = host.attachShadow({ mode: "closed" });
  root.innerHTML = `
    <style>
      :host { all: initial; }
      *, *::before, *::after { box-sizing: border-box; font-family: "Inter", ui-sans-serif, system-ui, -apple-system, "Segoe UI", Roboto, Helvetica, Arial, sans-serif; }
      .bar { display:flex; align-items:center; gap:7px; height:50px; padding:0 12px;
             background:rgba(248,250,252,.92); backdrop-filter:saturate(1.4) blur(14px);
             border-bottom:1px solid #e3e8ef; color:#364152; font-size:13px;
             box-shadow:0 1px 0 rgba(18,25,38,.02); }
      .brand { width:30px; height:30px; border-radius:8px; flex:0 0 auto;
               background:#3034ff; display:grid; place-items:center; color:#fff;
               box-shadow:0 6px 14px -6px rgba(48,52,255,.8); }
      .brand svg { width:15px; height:15px; display:block; }
      .sep { width:1px; height:22px; background:#e3e8ef; margin:0 3px; flex:0 0 auto; }
      .ic { display:grid; place-items:center; width:32px; height:32px; border-radius:9px; cursor:pointer;
            color:#4b5565; background:transparent; border:0; transition:.13s ease; flex:0 0 auto; }
      .ic:hover { background:#eef2f6; color:#121926; }
      .ic:active { transform:scale(.92); }
      .omni { flex:1 1 auto; display:flex; align-items:center; gap:8px; height:36px; min-width:120px;
              background:#fff; border:1px solid #cdd5df; border-radius:10px; padding:0 14px; color:#697586;
              transition:.14s ease; }
      .omni:focus-within { border-color:#3034ff; box-shadow:0 0 0 3px rgba(48,52,255,.16); }
      .omni svg { flex:0 0 auto; color:#697586; }
      .omni input { flex:1; height:100%; border:0; outline:0; background:transparent; color:#121926;
                    font-size:13.5px; font-family:inherit; }
      .omni input::placeholder { color:#808082; }
      .chip { display:inline-flex; align-items:center; gap:6px; height:30px; padding:0 11px; border-radius:999px;
              border:1px solid #e3e8ef; background:#fff; color:#364152; font-size:12px; font-weight:500;
              white-space:nowrap; cursor:default; flex:0 0 auto; }
      .chip svg { color:#3034ff; }
      .chip.ip svg { color:#3034ff; }
      .chip.ip.warn { border-color:#f3d6a2; background:#fdf6e9; color:#8a5a10; } .chip.ip.warn svg { color:#c98414; }
      @media (max-width:760px){ .chip.id { display:none; } }
      @media (max-width:620px){ .chip.ip { display:none; } }
      /* drawer */
      .scrim { position:fixed; inset:50px 0 0 0; background:rgba(18,25,38,.28); opacity:0; pointer-events:none; transition:opacity .18s; }
      .scrim.open { opacity:1; pointer-events:auto; }
      .drawer { position:fixed; top:50px; right:0; bottom:0; width:390px; max-width:94vw; overflow:auto;
                background:#fff; border-left:1px solid #e3e8ef; transform:translateX(102%);
                transition:transform .24s cubic-bezier(.3,.8,.3,1); color:#364152;
                box-shadow:-24px 0 60px -30px rgba(18,25,38,.35); }
      .drawer.open { transform:none; }
      .dhead { display:flex; align-items:center; justify-content:space-between; padding:18px 20px 8px; }
      .dhead b { font-size:15px; color:#121926; letter-spacing:-.2px; } .dhead .ic { width:30px; height:30px; }
      .sec { padding:8px 20px; }
      .sec h4 { display:flex; align-items:center; gap:8px; font-size:11px; text-transform:uppercase; letter-spacing:.6px;
                color:#697586; margin:16px 0 4px; font-weight:700; }
      .sec h4 svg { color:#3034ff; }
      .hint { color:#808082; font-size:11.5px; margin:2px 0 10px; line-height:1.5; }
      label { display:block; font-size:12px; font-weight:600; color:#4b5565; margin:10px 0 5px; }
      label .mut { font-weight:400; color:#808082; }
      select, .fld { width:100%; height:38px; border-radius:10px; border:1px solid #cdd5df; background:#f8fafc;
              color:#121926; padding:0 11px; font-size:13.5px; font-family:inherit; transition:.14s ease; }
      select:focus, .fld:focus { outline:0; border-color:#3034ff; background:#fff; box-shadow:0 0 0 3px rgba(48,52,255,.16); }
      .two { display:grid; grid-template-columns:1fr 1fr; gap:9px; }
      .btn { display:inline-flex; align-items:center; justify-content:center; gap:7px; height:40px; padding:0 14px;
             border-radius:10px; border:1px solid #cdd5df; background:#fff; color:#121926; font-size:13px;
             font-weight:600; font-family:inherit; cursor:pointer; transition:.13s ease; }
      .btn svg { color:#3034ff; }
      .btn:hover { background:#f8fafc; border-color:#808082; } .btn:active { transform:scale(.985); }
      .btn.primary { background:#3034ff; border-color:transparent; color:#fff;
                     box-shadow:0 8px 18px -12px rgba(48,52,255,.9); }
      .btn.primary svg { color:#fff; } .btn.primary:hover { background:#2c30de; }
      .btn.wide { width:100%; }
      .grid2 { display:grid; grid-template-columns:1fr 1fr; gap:9px; margin-top:10px; }
      .out { margin:14px 20px 22px; background:#121926; border:1px solid #0b0f17; border-radius:12px; padding:14px 15px;
             font-family:ui-monospace, "SF Mono", "JetBrains Mono", Menlo, Consolas, monospace; font-size:12px;
             color:#cfd8e3; white-space:pre-wrap; line-height:1.6; min-height:22px; }
      .out .ok { color:#5ee0ab; } .out .bad { color:#ff9b95; } .out .mut { color:#7d8a9c; }
    </style>
    <div class="bar">
      <div class="brand" title="Quark">${markSvg(15)}</div>
      <button class="ic" id="back" title="Back">${svg(I.back)}</button>
      <button class="ic" id="fwd" title="Forward">${svg(I.fwd)}</button>
      <button class="ic" id="reload" title="Reload">${svg(I.reload)}</button>
      <div class="omni">${svg(I.search, 15)}<input id="url" placeholder="Search Google or enter a URL" spellcheck="false" autocomplete="off" /></div>
      <span class="chip id" id="idchip" title="Current identity">${svg(I.user, 14)}<span id="idlbl">identity</span></span>
      <span class="chip ip" id="ipchip" title="Exit IP">${svg(I.shield, 14)}<span id="iplbl">exit —</span></span>
      <div class="sep"></div>
      <button class="ic" id="home" title="Dashboard">${svg(I.home)}</button>
      <button class="ic" id="gear" title="Settings">${svg(I.gear)}</button>
    </div>
    <div class="scrim" id="scrim"></div>
    <aside class="drawer" id="drawer">
      <div class="dhead"><b>Quark settings</b><button class="ic" id="xclose" title="Close">${svg(I.close, 18)}</button></div>

      <div class="sec">
        <h4>${svg(I.user, 14)} Identity</h4>
        <div class="hint">Who the browser claims to be. Everything stays consistent — change it and sites see a different, believable device.</div>
        <div class="two">
          <div><label>Operating system</label>
            <select id="os"><option value="windows">Windows</option><option value="macos">macOS</option><option value="linux">Linux</option><option value="android">Android</option><option value="ios">iOS</option></select></div>
          <div><label>Device</label>
            <select id="device"><option value="desktop">Desktop</option><option value="mobile">Mobile</option><option value="tablet">Tablet</option></select></div>
        </div>
        <div class="two">
          <div><label>Country</label><input class="fld" id="country" value="US" spellcheck="false" /></div>
          <div><label>Seed <span class="mut">(same = same)</span></label><input class="fld" id="seed" placeholder="random" spellcheck="false" /></div>
        </div>
        <div class="grid2">
          <button class="btn primary" id="apply">${svg(I.check, 16)} Apply</button>
          <button class="btn" id="newid">${svg(I.bolt, 16)} New random</button>
        </div>
      </div>

      <div class="sec">
        <h4>${svg(I.shield, 14)} Network &amp; privacy</h4>
        <div class="hint">Keep your real IP from leaking. WebRTC can expose it; pinning the IP version avoids a dual-stack mismatch.</div>
        <label>WebRTC</label>
        <select id="webrtc"><option value="disable-non-proxied-udp">Protected — no local-IP leak (recommended)</option>
          <option value="default">Default (can leak)</option><option value="disable-all">Fully disabled</option></select>
        <label>IP version</label>
        <select id="ipv"><option value="dual">Dual stack (IPv4 + IPv6)</option><option value="v4">Force IPv4</option><option value="v6">Force IPv6</option></select>
      </div>

      <div class="sec">
        <h4>${svg(I.eye, 14)} Checks</h4>
        <div class="hint">Confirm reality: is your exit IP what you expect, and did this page truly load over a real TLS connection?</div>
        <div class="grid2">
          <button class="btn" id="leak">${svg(I.shield, 16)} Leak check</button>
          <button class="btn" id="verify">${svg(I.check, 16)} Verify traffic</button>
        </div>
      </div>

      <div class="sec">
        <h4>${svg(I.save, 14)} Session</h4>
        <div class="hint">Save your logins (cookies) and restore them later — stay signed in across restarts.</div>
        <div class="grid2">
          <button class="btn" id="savesess">${svg(I.save, 16)} Save</button>
          <button class="btn" id="loadsess">${svg(I.reload, 16)} Load</button>
        </div>
      </div>

      <div class="out" id="out"><span class="mut">Ready. Open a site, switch identity, or run a check.</span></div>
    </aside>`;

  const $ = (id) => root.getElementById(id);
  const api = async (path, body) => {
    const r = await fetch(QBASE + path, { method: body ? "POST" : "GET",
      headers: { "content-type": "application/json" }, body: body ? JSON.stringify(body) : undefined });
    return r.json();
  };
  const say = (html) => { $("out").innerHTML = html; };

  const navigate = (raw) => {
    let u = (raw || "").trim(); if (!u) return;
    if (!/^[a-z]+:\/\//i.test(u)) u = (u.includes(".") && !u.includes(" ")) ? "https://" + u : "https://www.google.com/search?q=" + encodeURIComponent(u);
    location.href = u;
  };
  const openDrawer = (open) => { $("drawer").classList.toggle("open", open); $("scrim").classList.toggle("open", open); };

  $("url").addEventListener("keydown", (e) => { if (e.key === "Enter") navigate($("url").value); });
  $("back").onclick = () => history.back();
  $("fwd").onclick = () => history.forward();
  $("reload").onclick = () => location.reload();
  $("home").onclick = () => (location.href = QBASE + "/");
  $("gear").onclick = () => openDrawer(!$("drawer").classList.contains("open"));
  $("xclose").onclick = () => openDrawer(false);
  $("scrim").onclick = () => openDrawer(false);

  $("apply").onclick = async () => {
    say('<span class="mut">Applying identity…</span>');
    const r = await api("/api/identity", { os: $("os").value, device: $("device").value, country: $("country").value,
      seed: $("seed").value ? Number($("seed").value) : null, webrtc: $("webrtc").value, ipVersion: $("ipv").value });
    say(r.ok ? `<span class="ok">✓ Applied.</span> ${esc(r.summary || "")}\n<span class="mut">Reload the page to see it.</span>` : `<span class="bad">✕ ${esc(r.error)}</span>`);
    refresh();
  };
  $("newid").onclick = () => { $("seed").value = Math.floor(Math.random() * 1e6); $("apply").click(); };
  $("verify").onclick = async () => { say('<span class="mut">Verifying this page…</span>'); const r = await api("/api/verify");
    say(r.ok ? trace(r) : `<span class="bad">✕ ${esc(r.error)}</span>`); };
  $("leak").onclick = async () => { say('<span class="mut">Reading exit IPs…</span>'); const r = await api("/api/leak"); say(leak(r)); };
  $("savesess").onclick = async () => { const r = await api("/api/session", { action: "save" });
    say(r.ok ? `<span class="ok">✓ Saved ${r.count} cookie(s).</span>` : `<span class="bad">✕ ${esc(r.error)}</span>`); };
  $("loadsess").onclick = async () => { const r = await api("/api/session", { action: "load" });
    say(r.ok ? `<span class="ok">✓ Restored ${r.count} cookie(s).</span>` : `<span class="bad">✕ ${esc(r.error)}</span>`); };

  const esc = (s) => String(s == null ? "" : s).replace(/[<&>]/g, (c) => ({ "<": "&lt;", "&": "&amp;", ">": "&gt;" }[c]));
  const trace = (r) => {
    const v = r.verified ? '<span class="ok">real traffic ✓</span>' : '<span class="bad">no real traffic ✕</span>';
    return `${v}\nstatus ${r.status || '<span class="mut">(opaque)</span>'} · ${esc(r.protocol) || "?"} · TLS ${r.tls ? "yes" : "no"}\nhandshake ${r.handshakeOk ? "yes" : "NO"} · TTFB ${Math.round(r.ttfbMs)} ms\nbytes ${r.transferSize} doc + ${r.resourceBytes} sub (${r.resourceCount} files)`;
  };
  const leak = (r) => {
    if (!r.ok) return `<span class="bad">✕ ${esc(r.error)}</span>`;
    const dual = r.dualStack ? '\n<span class="bad">⚠ dual-stack — pin the IP version</span>' : '\n<span class="ok">✓ single exit</span>';
    return `IPv4  ${esc(r.ipv4) || '<span class="mut">(none)</span>'}\nIPv6  ${esc(r.ipv6) || '<span class="mut">(none)</span>'}${dual}`;
  };

  async function refresh() {
    try {
      const s = await api("/api/state");
      $("idlbl").textContent = s.identity || "identity";
      $("iplbl").textContent = s.ipv4 || s.ipv6 ? "exit " + (s.ipv4 || s.ipv6) : "exit —";
      $("ipchip").classList.toggle("warn", !!s.dualStack);
      if (s.settings) { $("os").value = s.settings.os; $("device").value = s.settings.device;
        $("country").value = s.settings.country; $("webrtc").value = s.settings.webrtc; $("ipv").value = s.settings.ipVersion; }
    } catch (e) {}
  }

  const mount = () => {
    (document.body || document.documentElement).appendChild(host);
    try { document.documentElement.style.scrollPaddingTop = "50px"; } catch (e) {}
    $("url").value = location.href.startsWith(QBASE) ? "" : location.href;
    refresh();
  };
  if (document.body) mount(); else document.addEventListener("DOMContentLoaded", mount);
})();
