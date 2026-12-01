// Quark integrated toolbar — injected into every page in `quark app` mode.
// A slim, modern browser chrome rendered in a closed shadow root (isolated from
// the page) that talks to the local Quark control server.
(() => {
  "use strict";
  const QBASE = "__QUARK_BASE__"; // replaced with http://127.0.0.1:<port> at inject time
  try { if (location.origin === QBASE) return; } catch (e) {}
  if (window.__quarkToolbar) return;
  window.__quarkToolbar = true;

  // --- tiny icon set (inline, stroke-based) ---------------------------------
  const I = {
    back: '<path d="M15 18l-6-6 6-6"/>',
    fwd: '<path d="M9 6l6 6-6 6"/>',
    reload: '<path d="M21 12a9 9 0 1 1-2.64-6.36"/><path d="M21 3v6h-6"/>',
    home: '<path d="M3 11l9-8 9 8"/><path d="M5 10v10h14V10"/>',
    gear: '<circle cx="12" cy="12" r="3"/><path d="M19.4 15a1.6 1.6 0 0 0 .3 1.8l.1.1a2 2 0 1 1-2.8 2.8l-.1-.1a1.6 1.6 0 0 0-2.7 1.1V21a2 2 0 1 1-4 0v-.1A1.6 1.6 0 0 0 6.6 19l-.1.1a2 2 0 1 1-2.8-2.8l.1-.1A1.6 1.6 0 0 0 5 13.4H5a2 2 0 1 1 0-4h.1A1.6 1.6 0 0 0 6.6 6.7l-.1-.1a2 2 0 1 1 2.8-2.8l.1.1A1.6 1.6 0 0 0 12 4.9V5a2 2 0 1 1 4 0v.1a1.6 1.6 0 0 0 2.7 1.1l.1-.1a2 2 0 1 1 2.8 2.8l-.1.1a1.6 1.6 0 0 0-.3 1.8V9a1.6 1.6 0 0 0 1.5 1H24a2 2 0 1 1 0 4h-.1a1.6 1.6 0 0 0-1.5 1z"/>',
    lock: '<rect x="4" y="11" width="16" height="9" rx="2"/><path d="M8 11V8a4 4 0 0 1 8 0v3"/>',
    shield: '<path d="M12 3l7 3v5c0 4.5-3 8-7 10-4-2-7-5.5-7-10V6z"/>',
    user: '<circle cx="12" cy="8" r="4"/><path d="M4 21a8 8 0 0 1 16 0"/>',
    close: '<path d="M18 6L6 18M6 6l12 12"/>',
    check: '<path d="M20 6L9 17l-5-5"/>',
    bolt: '<path d="M13 2L3 14h7l-1 8 10-12h-7z"/>',
    eye: '<path d="M2 12s3.5-7 10-7 10 7 10 7-3.5 7-10 7-10-7-10-7z"/><circle cx="12" cy="12" r="3"/>',
    save: '<path d="M19 21H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h11l5 5v11a2 2 0 0 1-2 2z"/><path d="M17 21v-8H7v8M7 3v5h8"/>',
  };
  const svg = (p, s = 18) => `<svg viewBox="0 0 24 24" width="${s}" height="${s}" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">${p}</svg>`;

  const host = document.createElement("div");
  host.id = "__quark_tb";
  host.style.cssText = "all:initial;position:fixed;top:0;left:0;right:0;z-index:2147483647;";
  const root = host.attachShadow({ mode: "closed" });
  root.innerHTML = `
    <style>
      :host { all: initial; }
      *, *::before, *::after { box-sizing: border-box; font-family: ui-sans-serif, system-ui, -apple-system, "Segoe UI", Roboto, Helvetica, Arial, sans-serif; }
      .bar { display:flex; align-items:center; gap:8px; height:46px; padding:0 10px;
             background:rgba(13,17,23,.92); backdrop-filter:saturate(1.3) blur(8px);
             border-bottom:1px solid #1f2630; color:#e6edf3; font-size:13px; }
      .brand { width:26px; height:26px; border-radius:7px; flex:0 0 auto;
               background:linear-gradient(135deg,#6ea8fe,#7b61ff); display:grid; place-items:center;
               color:#0d1117; font-weight:800; font-size:14px; box-shadow:0 1px 6px rgba(123,97,255,.4); }
      .ic { display:grid; place-items:center; width:32px; height:32px; border-radius:9px; cursor:pointer;
            color:#9aa7b4; background:transparent; border:0; transition:all .12s ease; }
      .ic:hover { background:#1b222c; color:#e6edf3; }
      .ic:active { transform:scale(.92); }
      .omni { flex:1 1 auto; display:flex; align-items:center; gap:8px; height:34px; min-width:120px;
              background:#0b0f15; border:1px solid #273039; border-radius:999px; padding:0 14px; color:#8b949e; }
      .omni:focus-within { border-color:#7b61ff; box-shadow:0 0 0 3px rgba(123,97,255,.18); }
      .omni svg { flex:0 0 auto; color:#58c96b; }
      .omni input { flex:1; height:100%; border:0; outline:0; background:transparent; color:#e6edf3; font-size:13.5px; }
      .chip { display:inline-flex; align-items:center; gap:6px; height:30px; padding:0 11px; border-radius:999px;
              border:1px solid #273039; background:#0f141b; color:#aeb9c4; font-size:12px; white-space:nowrap; cursor:default; }
      .chip svg { color:#6ea8fe; } .chip.ip svg { color:#58c96b; } .chip.ip.warn svg { color:#d2a24a; }
      /* drawer */
      .scrim { position:fixed; inset:46px 0 0 0; background:rgba(0,0,0,.35); opacity:0; pointer-events:none; transition:opacity .18s; }
      .scrim.open { opacity:1; pointer-events:auto; }
      .drawer { position:fixed; top:46px; right:0; bottom:0; width:380px; max-width:94vw; overflow:auto;
                background:#0d1117; border-left:1px solid #1f2630; transform:translateX(102%); transition:transform .22s cubic-bezier(.3,.8,.3,1);
                color:#e6edf3; box-shadow:-20px 0 50px rgba(0,0,0,.4); }
      .drawer.open { transform:none; }
      .dhead { display:flex; align-items:center; justify-content:space-between; padding:16px 18px 6px; }
      .dhead b { font-size:15px; } .dhead .ic { width:30px; height:30px; }
      .sec { padding:10px 18px; }
      .sec h4 { display:flex; align-items:center; gap:8px; font-size:11px; text-transform:uppercase; letter-spacing:.6px;
                color:#7c8893; margin:14px 0 4px; }
      .sec h4 svg { color:#7b61ff; }
      .hint { color:#6e7a85; font-size:11.5px; margin:1px 0 10px; line-height:1.45; }
      label { display:block; font-size:12px; color:#9aa7b4; margin:9px 0 4px; }
      select, .fld { width:100%; height:36px; border-radius:10px; border:1px solid #273039; background:#0b0f15;
              color:#e6edf3; padding:0 11px; font-size:13.5px; }
      select:focus, .fld:focus { outline:0; border-color:#7b61ff; }
      .two { display:grid; grid-template-columns:1fr 1fr; gap:9px; }
      .btn { display:inline-flex; align-items:center; justify-content:center; gap:7px; height:38px; padding:0 14px;
             border-radius:10px; border:1px solid #273039; background:#151b23; color:#dbe3ea; font-size:13px;
             font-weight:500; cursor:pointer; transition:all .12s; }
      .btn:hover { background:#1c242e; } .btn:active { transform:scale(.98); }
      .btn.primary { background:linear-gradient(135deg,#6ea8fe,#7b61ff); border-color:transparent; color:#fff; font-weight:600; }
      .btn.primary:hover { filter:brightness(1.07); }
      .btn.wide { width:100%; }
      .grid2 { display:grid; grid-template-columns:1fr 1fr; gap:9px; margin-top:8px; }
      .out { margin:12px 18px 20px; background:#0b0f15; border:1px solid #1f2630; border-radius:12px; padding:13px 14px;
             font-family:ui-monospace,Menlo,Consolas,monospace; font-size:12px; color:#c9d1d9; white-space:pre-wrap; line-height:1.55; min-height:22px; }
      .out .ok { color:#58c96b; } .out .bad { color:#f06a5a; } .out .mut { color:#6e7a85; }
    </style>
    <div class="bar">
      <div class="brand">Q</div>
      <button class="ic" id="back" title="Back">${svg(I.back)}</button>
      <button class="ic" id="fwd" title="Forward">${svg(I.fwd)}</button>
      <button class="ic" id="reload" title="Reload">${svg(I.reload)}</button>
      <div class="omni">${svg(I.lock,15)}<input id="url" placeholder="Search Google or enter a URL" spellcheck="false" /></div>
      <span class="chip" id="idchip" title="Current identity">${svg(I.user,14)}<span id="idlbl">identity</span></span>
      <span class="chip ip" id="ipchip" title="Exit IP">${svg(I.shield,14)}<span id="iplbl">exit —</span></span>
      <button class="ic" id="home" title="Dashboard">${svg(I.home)}</button>
      <button class="ic" id="gear" title="Settings">${svg(I.gear)}</button>
    </div>
    <div class="scrim" id="scrim"></div>
    <aside class="drawer" id="drawer">
      <div class="dhead"><b>Quark settings</b><button class="ic" id="xclose" title="Close">${svg(I.close,18)}</button></div>

      <div class="sec">
        <h4>${svg(I.user,14)} Identity</h4>
        <div class="hint">Who the browser claims to be. Everything stays consistent — change it and sites see a different, believable device.</div>
        <div class="two">
          <div><label>Operating system</label>
            <select id="os"><option value="windows">Windows</option><option value="macos">macOS</option><option value="linux">Linux</option><option value="android">Android</option><option value="ios">iOS</option></select></div>
          <div><label>Device</label>
            <select id="device"><option value="desktop">Desktop</option><option value="mobile">Mobile</option><option value="tablet">Tablet</option></select></div>
        </div>
        <div class="two">
          <div><label>Country</label><input class="fld" id="country" value="US" /></div>
          <div><label>Seed <span class="mut">(same seed = same device)</span></label><input class="fld" id="seed" placeholder="random" /></div>
        </div>
        <div class="grid2">
          <button class="btn primary" id="apply">${svg(I.check,16)} Apply</button>
          <button class="btn" id="newid">${svg(I.bolt,16)} New random</button>
        </div>
      </div>

      <div class="sec">
        <h4>${svg(I.shield,14)} Network &amp; privacy</h4>
        <div class="hint">Keep your real IP from leaking. WebRTC can expose it; pinning the IP version avoids a dual-stack mismatch.</div>
        <label>WebRTC</label>
        <select id="webrtc"><option value="disable-non-proxied-udp">Protected — no local-IP leak (recommended)</option>
          <option value="default">Default (can leak)</option><option value="disable-all">Fully disabled</option></select>
        <label>IP version</label>
        <select id="ipv"><option value="dual">Dual stack (IPv4 + IPv6)</option><option value="v4">Force IPv4</option><option value="v6">Force IPv6</option></select>
      </div>

      <div class="sec">
        <h4>${svg(I.eye,14)} Checks</h4>
        <div class="hint">Confirm reality: is your exit IP what you expect, and did this page truly load over a real TLS connection?</div>
        <div class="grid2">
          <button class="btn" id="leak">${svg(I.shield,16)} Leak check</button>
          <button class="btn" id="verify">${svg(I.check,16)} Verify traffic</button>
        </div>
      </div>

      <div class="sec">
        <h4>${svg(I.save,14)} Session</h4>
        <div class="hint">Save your logins (cookies) and restore them later — stay signed in across restarts.</div>
        <div class="grid2">
          <button class="btn" id="savesess">${svg(I.save,16)} Save</button>
          <button class="btn" id="loadsess">${svg(I.reload,16)} Load</button>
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
    try { document.documentElement.style.scrollPaddingTop = "46px"; } catch (e) {}
    $("url").value = location.href.startsWith(QBASE) ? "" : location.href;
    refresh();
  };
  if (document.body) mount(); else document.addEventListener("DOMContentLoaded", mount);
})();
