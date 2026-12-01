// Quark integrated toolbar — injected into every page in `quark app` mode.
// Renders a slim browser chrome in a shadow root (so the page can't style or
// easily detect it) and talks to the local Quark control server.
(() => {
  "use strict";
  const QBASE = "__QUARK_BASE__"; // replaced with http://127.0.0.1:<port> at inject time
  // Never mount on the Quark dashboard itself.
  try {
    if (location.origin === QBASE) return;
  } catch (e) {}
  if (window.__quarkToolbar) return;
  window.__quarkToolbar = true;

  const host = document.createElement("div");
  host.id = "__quark_tb";
  host.style.cssText = "all:initial;position:fixed;top:0;left:0;right:0;z-index:2147483647;";
  const root = host.attachShadow({ mode: "closed" });
  root.innerHTML = `
    <style>
      :host { all: initial; }
      * { box-sizing: border-box; font-family: ui-sans-serif, system-ui, -apple-system, Segoe UI, Roboto, sans-serif; }
      .bar { display:flex; align-items:center; gap:8px; height:44px; padding:0 10px;
             background:#0d1117; border-bottom:1px solid #222a35; color:#e6edf3; font-size:13px; }
      .logo { width:22px; height:22px; border-radius:6px; background:linear-gradient(135deg,#6ea8fe,#7b61ff);
              display:grid; place-items:center; color:#0d1117; font-weight:800; font-size:13px; flex:0 0 auto; }
      button { cursor:pointer; background:#161b22; color:#c9d1d9; border:1px solid #30363d; border-radius:8px;
               height:30px; padding:0 10px; font-size:13px; }
      button:hover { background:#1c2330; }
      .nav button { width:32px; padding:0; }
      input.url { flex:1 1 auto; height:30px; border-radius:8px; border:1px solid #30363d; background:#0b0f15;
                  color:#e6edf3; padding:0 12px; font-size:13px; min-width:120px; }
      .chip { display:inline-flex; align-items:center; gap:6px; height:26px; padding:0 10px; border-radius:999px;
              border:1px solid #30363d; background:#0f141b; color:#8b949e; font-size:12px; white-space:nowrap; }
      .dot { width:8px; height:8px; border-radius:50%; background:#3fb950; }
      .dot.warn { background:#d29922; } .dot.bad { background:#f85149; }
      .spacer { flex:1 1 auto; }
      .drawer { position:fixed; top:44px; right:0; width:360px; max-width:92vw; bottom:0; overflow:auto;
                background:#0d1117; border-left:1px solid #222a35; color:#e6edf3; padding:16px; display:none; }
      .drawer.open { display:block; }
      h3 { font-size:12px; text-transform:uppercase; letter-spacing:.5px; color:#8b949e; margin:18px 0 8px; }
      h3:first-child { margin-top:0; }
      label { display:block; font-size:12px; color:#8b949e; margin:8px 0 3px; }
      select, .drawer input { width:100%; height:32px; border-radius:8px; border:1px solid #30363d;
              background:#0b0f15; color:#e6edf3; padding:0 10px; font-size:13px; }
      .row2 { display:grid; grid-template-columns:1fr 1fr; gap:8px; }
      .actions { display:flex; flex-wrap:wrap; gap:8px; margin-top:10px; }
      .primary { background:#7b61ff; border-color:#7b61ff; color:#fff; font-weight:600; }
      .out { margin-top:12px; background:#0b0f15; border:1px solid #222a35; border-radius:8px; padding:10px;
             font-family:ui-monospace,Menlo,Consolas,monospace; font-size:12px; color:#c9d1d9; white-space:pre-wrap;
             min-height:20px; }
      .ok { color:#3fb950; } .bad { color:#f85149; }
    </style>
    <div class="bar">
      <div class="logo">Q</div>
      <div class="nav" style="display:flex;gap:6px">
        <button id="back" title="Back">‹</button>
        <button id="fwd" title="Forward">›</button>
        <button id="reload" title="Reload">⟳</button>
      </div>
      <input class="url" id="url" placeholder="Search or enter address" />
      <button id="go" class="primary">Go</button>
      <span class="chip" id="idchip"><span class="dot"></span><span id="idlbl">identity</span></span>
      <span class="chip" id="ipchip"><span class="dot" id="ipdot"></span><span id="iplbl">exit —</span></span>
      <button id="panel" title="Dashboard">Panel</button>
      <button id="gear" title="Settings">⚙</button>
    </div>
    <div class="drawer" id="drawer">
      <h3>Identity</h3>
      <div class="row2">
        <div><label>OS</label>
          <select id="os"><option>windows</option><option>macos</option><option>linux</option><option>android</option><option>ios</option></select></div>
        <div><label>Device</label>
          <select id="device"><option>desktop</option><option>mobile</option><option>tablet</option></select></div>
      </div>
      <div class="row2">
        <div><label>Country</label><input id="country" value="US" /></div>
        <div><label>Seed</label><input id="seed" placeholder="random" /></div>
      </div>
      <div class="actions"><button id="apply" class="primary">Apply identity</button>
        <button id="newid">New random</button></div>
      <h3>Network</h3>
      <label>WebRTC</label>
      <select id="webrtc"><option value="disable-non-proxied-udp">Disable non-proxied UDP (safe)</option>
        <option value="default">Default (leaky)</option><option value="disable-all">Disable all</option></select>
      <label>IP version</label>
      <select id="ipv"><option value="dual">Dual</option><option value="v4">Force IPv4</option><option value="v6">Force IPv6</option></select>
      <h3>Checks</h3>
      <div class="actions">
        <button id="verify">Verify traffic</button>
        <button id="leak">Leak check</button>
        <button id="exitip">Exit IP</button>
      </div>
      <h3>Session</h3>
      <div class="actions"><button id="savesess">Save session</button><button id="loadsess">Load session</button></div>
      <div class="out" id="out">Ready.</div>
    </div>`;

  const $ = (id) => root.getElementById(id);
  const api = async (path, body) => {
    const r = await fetch(QBASE + path, {
      method: body ? "POST" : "GET",
      headers: { "content-type": "application/json" },
      body: body ? JSON.stringify(body) : undefined,
    });
    return r.json();
  };
  const say = (msg, cls) => { const o = $("out"); o.textContent = msg; o.className = "out " + (cls || ""); };

  const navigate = (raw) => {
    let u = (raw || "").trim();
    if (!u) return;
    if (!/^[a-z]+:\/\//i.test(u)) u = u.includes(".") && !u.includes(" ") ? "https://" + u : "https://www.google.com/search?q=" + encodeURIComponent(u);
    location.href = u;
  };

  $("go").onclick = () => navigate($("url").value);
  $("url").addEventListener("keydown", (e) => { if (e.key === "Enter") navigate($("url").value); });
  $("back").onclick = () => history.back();
  $("fwd").onclick = () => history.forward();
  $("reload").onclick = () => location.reload();
  $("panel").onclick = () => { location.href = QBASE + "/"; };
  $("gear").onclick = () => $("drawer").classList.toggle("open");

  $("apply").onclick = async () => {
    say("Applying identity…");
    const r = await api("/api/identity", {
      os: $("os").value, device: $("device").value, country: $("country").value,
      seed: $("seed").value ? Number($("seed").value) : null,
      webrtc: $("webrtc").value, ipVersion: $("ipv").value,
    });
    say(r.ok ? "Applied. Reload the page to see it.\n" + (r.summary || "") : "Error: " + (r.error || "?"), r.ok ? "ok" : "bad");
    refresh();
  };
  $("newid").onclick = () => { $("seed").value = Math.floor(Math.random() * 1e6); $("apply").click(); };
  $("verify").onclick = async () => { say("Verifying current page…"); const r = await api("/api/verify");
    say(r.ok ? fmtTrace(r) : "Error: " + (r.error || "?"), r.verified ? "ok" : "bad"); };
  $("leak").onclick = async () => { say("Checking exit IPs…"); const r = await api("/api/leak");
    say(fmtLeak(r), r.dualStack ? "bad" : "ok"); };
  $("exitip").onclick = async () => { say("Reading exit IP…"); const r = await api("/api/leak"); say(fmtLeak(r)); };
  $("savesess").onclick = async () => { const r = await api("/api/session", { action: "save" }); say(r.ok ? "Saved " + r.count + " cookie(s)." : "Error: " + r.error, r.ok ? "ok" : "bad"); };
  $("loadsess").onclick = async () => { const r = await api("/api/session", { action: "load" }); say(r.ok ? "Loaded " + r.count + " cookie(s)." : "Error: " + r.error, r.ok ? "ok" : "bad"); };

  const fmtTrace = (r) =>
    `status ${r.status || "(opaque)"} · ${r.protocol || "?"} · TLS ${r.tls ? "yes" : "no"}\n` +
    `handshake ${r.handshakeOk ? "yes" : "NO"} · TTFB ${Math.round(r.ttfbMs)}ms\n` +
    `bytes ${r.transferSize} doc + ${r.resourceBytes} sub (${r.resourceCount})\n` +
    `real traffic: ${r.verified ? "YES" : "NO"}`;
  const fmtLeak = (r) =>
    `IPv4 ${r.ipv4 || "(none)"}\nIPv6 ${r.ipv6 || "(none)"}` + (r.dualStack ? "\n⚠ dual-stack — pin IP version" : "");

  async function refresh() {
    try {
      const s = await api("/api/state");
      $("idlbl").textContent = s.identity || "identity";
      $("iplbl").textContent = "exit " + (s.ipv4 || s.ipv6 || "—");
      $("ipdot").className = "dot" + (s.dualStack ? " warn" : "");
      if (s.settings) {
        $("os").value = s.settings.os; $("device").value = s.settings.device;
        $("country").value = s.settings.country; $("webrtc").value = s.settings.webrtc;
        $("ipv").value = s.settings.ipVersion;
      }
    } catch (e) {}
  }

  const mount = () => {
    (document.body || document.documentElement).appendChild(host);
    // Nudge the page down so the bar doesn't cover fixed headers.
    try { document.documentElement.style.scrollPaddingTop = "44px"; } catch (e) {}
    $("url").value = location.href.startsWith(QBASE) ? "" : location.href;
    refresh();
  };
  if (document.body) mount();
  else document.addEventListener("DOMContentLoaded", mount);
})();
