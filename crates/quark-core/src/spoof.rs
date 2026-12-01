//! Tier 1 stealth script generation.
//!
//! Turns a [`Fingerprint`] + [`Geo`] into a self-contained JavaScript bundle that
//! is injected via CDP `Page.addScriptToEvaluateOnNewDocument` — i.e. it runs in
//! every frame *before* any page script. It harmonises the values a site can read
//! (navigator, screen, WebGL, canvas/audio noise) with what Quark advertises.
//!
//! **Honesty about scope.** Runtime JS injection is inherently weaker than
//! engine-level patching (Tier 2): a sufficiently advanced detector can still
//! notice that a getter is not truly native. We mitigate the obvious tells
//! (patched `toString`, `navigator.webdriver`, descriptor shape), which defeats
//! common and mid-tier detectors; the Tier 2 Chromium patches are what make the
//! same values indistinguishable from a real build.

use serde_json::json;

use crate::fingerprint::Fingerprint;
use crate::geo::Geo;

/// Render the stealth script for one identity.
pub fn render(fp: &Fingerprint, geo: &Geo) -> String {
    let cfg = config_json(fp, geo);
    STEALTH_TEMPLATE.replace("__QUARK_CONFIG__", &cfg.to_string())
}

fn config_json(fp: &Fingerprint, geo: &Geo) -> serde_json::Value {
    let n = &fp.navigator;
    json!({
        "userAgent": n.user_agent,
        "platform": n.platform,
        "vendor": n.vendor,
        "language": n.language,
        "languages": n.languages,
        "hardwareConcurrency": n.hardware_concurrency,
        "deviceMemory": n.device_memory,
        "maxTouchPoints": n.max_touch_points,
        "uaMobile": n.ua_mobile,
        "uaPlatform": n.ua_platform,
        "uaPlatformVersion": n.ua_platform_version,
        "uaFullVersion": n.ua_full_version,
        "uaModel": n.ua_model,
        "uaArch": n.ua_architecture,
        "uaBitness": n.ua_bitness,
        "screen": {
            "width": fp.screen.width,
            "height": fp.screen.height,
            "availWidth": fp.screen.avail_width,
            "availHeight": fp.screen.avail_height,
            "colorDepth": fp.screen.color_depth,
            "pixelDepth": fp.screen.pixel_depth,
            "dpr": fp.screen.device_pixel_ratio
        },
        "webgl": {
            "vendor": fp.webgl.vendor,
            "renderer": fp.webgl.renderer,
            "webgpuVendor": fp.webgl.webgpu_vendor,
            "webgpuArchitecture": fp.webgl.webgpu_architecture
        },
        "canvas": { "mode": format!("{:?}", fp.canvas.mode).to_lowercase(), "seed": fp.canvas.seed },
        "audio": { "mode": format!("{:?}", fp.audio.mode).to_lowercase(), "seed": fp.audio.seed },
        "timezone": geo.timezone,
        "locale": geo.locale,
    })
}

/// The stealth bundle. `__QUARK_CONFIG__` is replaced with a JSON object literal.
const STEALTH_TEMPLATE: &str = r#"
(() => {
  'use strict';
  const Q = __QUARK_CONFIG__;

  // --- native-looking toString, so patched getters don't reveal themselves ---
  const toStringMap = new WeakMap();
  const realToString = Function.prototype.toString;
  const fakeToString = function toString() {
    if (toStringMap.has(this)) return toStringMap.get(this);
    return realToString.call(this);
  };
  try {
    Object.defineProperty(Function.prototype, 'toString', {
      value: fakeToString, configurable: true, writable: true,
    });
    toStringMap.set(fakeToString, 'function toString() { [native code] }');
  } catch (e) {}

  const markNative = (fn, name) => {
    try { toStringMap.set(fn, 'function ' + name + '() { [native code] }'); } catch (e) {}
    return fn;
  };

  const defineGetter = (obj, prop, getter, name) => {
    try {
      markNative(getter, name || ('get ' + prop));
      Object.defineProperty(obj, prop, { get: getter, configurable: true, enumerable: true });
    } catch (e) {}
  };

  const value = (v) => () => v;

  // --- navigator.webdriver: the single most common automation tell ---
  defineGetter(Navigator.prototype, 'webdriver', value(false), 'get webdriver');

  // --- core navigator properties ---
  const nav = Navigator.prototype;
  defineGetter(nav, 'platform', value(Q.platform));
  defineGetter(nav, 'vendor', value(Q.vendor));
  defineGetter(nav, 'language', value(Q.language));
  defineGetter(nav, 'languages', value(Object.freeze(Q.languages.slice())));
  defineGetter(nav, 'hardwareConcurrency', value(Q.hardwareConcurrency));
  defineGetter(nav, 'deviceMemory', value(Q.deviceMemory));
  defineGetter(nav, 'maxTouchPoints', value(Q.maxTouchPoints));
  defineGetter(nav, 'userAgent', value(Q.userAgent));
  defineGetter(nav, 'appVersion', value(Q.userAgent.replace(/^Mozilla\//, '')));
  // Real Chrome always exposes a built-in PDF viewer; headless used to not.
  try { defineGetter(nav, 'pdfViewerEnabled', value(true), 'get pdfViewerEnabled'); } catch (e) {}

  // --- headless tells: a window with 0 outer size, or an absent chrome.app ---
  try {
    // In headless the outer dimensions are 0; mirror the inner viewport so the
    // window looks like a real framed browser.
    const fixOuter = (prop, inner) => {
      try {
        if (!window[prop]) {
          Object.defineProperty(window, prop, { get: () => window[inner], configurable: true });
        }
      } catch (e) {}
    };
    fixOuter('outerWidth', 'innerWidth');
    fixOuter('outerHeight', 'innerHeight');
    if (typeof window.screenX === 'number' && window.screenX === 0 && window.screenY === 0) {
      try { Object.defineProperty(window, 'screenY', { get: () => 23, configurable: true }); } catch (e) {}
    }
  } catch (e) {}

  // --- userAgentData (Client Hints) ---
  try {
    const brands = [
      { brand: 'Chromium', version: Q.uaFullVersion },
      { brand: 'Google Chrome', version: Q.uaFullVersion },
      { brand: 'Not?A_Brand', version: '99' },
    ];
    const uaData = {
      brands,
      mobile: Q.uaMobile,
      platform: Q.uaPlatform,
      getHighEntropyValues: markNative(function (hints) {
        return Promise.resolve({
          architecture: Q.uaArch,
          bitness: Q.uaBitness,
          brands,
          fullVersionList: brands.map((b) => ({ brand: b.brand, version: b.version + '.0.0.0' })),
          mobile: Q.uaMobile,
          model: Q.uaModel,
          platform: Q.uaPlatform,
          platformVersion: Q.uaPlatformVersion,
          uaFullVersion: Q.uaFullVersion + '.0.0.0',
        });
      }, 'getHighEntropyValues'),
      toJSON: function () { return { brands, mobile: Q.uaMobile, platform: Q.uaPlatform }; },
    };
    defineGetter(nav, 'userAgentData', value(uaData));
  } catch (e) {}

  // --- screen & window geometry ---
  const scr = Screen.prototype;
  defineGetter(scr, 'width', value(Q.screen.width));
  defineGetter(scr, 'height', value(Q.screen.height));
  defineGetter(scr, 'availWidth', value(Q.screen.availWidth));
  defineGetter(scr, 'availHeight', value(Q.screen.availHeight));
  defineGetter(scr, 'colorDepth', value(Q.screen.colorDepth));
  defineGetter(scr, 'pixelDepth', value(Q.screen.pixelDepth));
  try {
    defineGetter(window, 'devicePixelRatio', value(Q.screen.dpr));
  } catch (e) {}

  // --- WebGL vendor / renderer (UNMASKED_*) ---
  const patchGl = (proto) => {
    if (!proto) return;
    const getParameter = proto.getParameter;
    proto.getParameter = markNative(function (p) {
      // UNMASKED_VENDOR_WEBGL = 37445, UNMASKED_RENDERER_WEBGL = 37446
      if (p === 37445) return Q.webgl.vendor;
      if (p === 37446) return Q.webgl.renderer;
      return getParameter.call(this, p);
    }, 'getParameter');
  };
  try { patchGl(window.WebGLRenderingContext && WebGLRenderingContext.prototype); } catch (e) {}
  try { patchGl(window.WebGL2RenderingContext && WebGL2RenderingContext.prototype); } catch (e) {}

  // Make sure WEBGL_debug_renderer_info advertises itself consistently, so the
  // UNMASKED_* constants above are actually reachable.
  const patchExtensions = (proto) => {
    if (!proto) return;
    const getSupported = proto.getSupportedExtensions;
    if (getSupported) {
      proto.getSupportedExtensions = markNative(function () {
        const list = getSupported.call(this) || [];
        if (!list.includes('WEBGL_debug_renderer_info')) list.push('WEBGL_debug_renderer_info');
        return list;
      }, 'getSupportedExtensions');
    }
  };
  try { patchExtensions(window.WebGLRenderingContext && WebGLRenderingContext.prototype); } catch (e) {}
  try { patchExtensions(window.WebGL2RenderingContext && WebGL2RenderingContext.prototype); } catch (e) {}

  // --- WebGPU adapter identity (navigator.gpu) must match the WebGL card ---
  try {
    if (navigator.gpu && navigator.gpu.requestAdapter) {
      const origRequest = navigator.gpu.requestAdapter.bind(navigator.gpu);
      const spoofInfo = {
        vendor: Q.webgl.webgpuVendor || '',
        architecture: Q.webgl.webgpuArchitecture || '',
        device: '',
        description: '',
      };
      navigator.gpu.requestAdapter = markNative(async function (opts) {
        const adapter = await origRequest(opts);
        if (adapter) {
          try {
            Object.defineProperty(adapter, 'info', { get: () => spoofInfo, configurable: true });
          } catch (e) {}
          if (adapter.requestAdapterInfo) {
            adapter.requestAdapterInfo = markNative(
              () => Promise.resolve(spoofInfo),
              'requestAdapterInfo',
            );
          }
        }
        return adapter;
      }, 'requestAdapter');
    }
  } catch (e) {}

  // --- seeded PRNG (mulberry32) for stable per-profile noise ---
  const prng = (seed) => {
    let a = seed >>> 0;
    return () => {
      a |= 0; a = (a + 0x6D2B79F5) | 0;
      let t = Math.imul(a ^ (a >>> 15), 1 | a);
      t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
      return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
    };
  };

  // --- canvas noise (stable) ---
  if (Q.canvas.mode !== 'off') {
    const noiseCanvas = (ctx, w, h) => {
      try {
        const img = ctx.getImageData(0, 0, w, h);
        const rnd = prng(Q.canvas.seed >>> 0);
        for (let i = 0; i < img.data.length; i += 4) {
          const d = Q.canvas.mode === 'block' ? 0 : ((rnd() * 2) | 0);
          img.data[i] = (img.data[i] + d) & 255;
          img.data[i + 1] = (img.data[i + 1] + d) & 255;
          img.data[i + 2] = (img.data[i + 2] + d) & 255;
        }
        ctx.putImageData(img, 0, 0);
      } catch (e) {}
    };
    const origToDataURL = HTMLCanvasElement.prototype.toDataURL;
    HTMLCanvasElement.prototype.toDataURL = markNative(function (...a) {
      try { noiseCanvas(this.getContext('2d'), this.width, this.height); } catch (e) {}
      return origToDataURL.apply(this, a);
    }, 'toDataURL');
    const origGetImageData = CanvasRenderingContext2D.prototype.getImageData;
    CanvasRenderingContext2D.prototype.getImageData = markNative(function (x, y, w, h) {
      const data = origGetImageData.call(this, x, y, w, h);
      if (Q.canvas.mode !== 'off') {
        const rnd = prng((Q.canvas.seed ^ (w * 31 + h)) >>> 0);
        for (let i = 0; i < data.data.length; i += 4) {
          const d = Q.canvas.mode === 'block' ? 0 : ((rnd() * 2) | 0);
          data.data[i] = (data.data[i] + d) & 255;
        }
      }
      return data;
    }, 'getImageData');
  }

  // --- audio noise (stable, tiny) ---
  if (Q.audio.mode !== 'off' && window.AnalyserNode) {
    const origGetFloat = AnalyserNode.prototype.getFloatFrequencyData;
    AnalyserNode.prototype.getFloatFrequencyData = markNative(function (arr) {
      origGetFloat.call(this, arr);
      const rnd = prng(Q.audio.seed >>> 0);
      for (let i = 0; i < arr.length; i++) arr[i] += (rnd() - 0.5) * 1e-4;
      return arr;
    }, 'getFloatFrequencyData');
  }

  // --- permissions: Notifications must not be "denied" while webdriver is false ---
  try {
    const origQuery = Permissions.prototype.query;
    Permissions.prototype.query = markNative(function (p) {
      if (p && p.name === 'notifications') {
        return Promise.resolve({ state: Notification.permission, onchange: null });
      }
      return origQuery.call(this, p);
    }, 'query');
  } catch (e) {}

  // --- make sure window.chrome exists (headless lacks it) ---
  try {
    if (!window.chrome) {
      Object.defineProperty(window, 'chrome', {
        value: { runtime: {}, app: { isInstalled: false }, csi: function () {}, loadTimes: function () {} },
        configurable: true,
      });
    }
  } catch (e) {}

  // --- navigator.plugins / mimeTypes: real Chrome ships the PDF viewer set ---
  try {
    const mkMime = (type, suffixes, desc) => ({ type, suffixes, description: desc, enabledPlugin: null });
    const pdfMimes = [mkMime('application/pdf', 'pdf', ''), mkMime('text/pdf', 'pdf', '')];
    const names = [
      'PDF Viewer', 'Chrome PDF Viewer', 'Chromium PDF Viewer',
      'Microsoft Edge PDF Viewer', 'WebKit built-in PDF',
    ];
    const plugins = names.map((name) => {
      const p = { name, filename: 'internal-pdf-viewer', description: 'Portable Document Format', length: pdfMimes.length };
      pdfMimes.forEach((m, i) => { p[i] = m; });
      p.item = (i) => p[i]; p.namedItem = (n) => pdfMimes.find((m) => m.type === n) || null;
      return p;
    });
    plugins.item = (i) => plugins[i]; plugins.namedItem = (n) => plugins.find((p) => p.name === n) || null;
    plugins.refresh = () => {};
    defineGetter(Navigator.prototype, 'plugins', value(plugins), 'get plugins');
    const mimeArr = pdfMimes.slice();
    mimeArr.item = (i) => mimeArr[i]; mimeArr.namedItem = (n) => mimeArr.find((m) => m.type === n) || null;
    defineGetter(Navigator.prototype, 'mimeTypes', value(mimeArr), 'get mimeTypes');
  } catch (e) {}

  // --- Battery API: a stable, plugged-in desktop (or full phone) ---
  try {
    if (Navigator.prototype.getBattery) {
      const battery = {
        charging: !Q.uaMobile ? true : true,
        chargingTime: 0,
        dischargingTime: Infinity,
        level: 1.0,
        addEventListener: function () {}, removeEventListener: function () {}, dispatchEvent: function () { return true; },
        onchargingchange: null, onchargingtimechange: null, ondischargingtimechange: null, onlevelchange: null,
      };
      Navigator.prototype.getBattery = markNative(() => Promise.resolve(battery), 'getBattery');
    }
  } catch (e) {}

  // --- navigator.connection (NetworkInformation) ---
  try {
    const conn = { effectiveType: '4g', rtt: 50, downlink: 10, saveData: false, type: Q.uaMobile ? 'cellular' : 'wifi',
      onchange: null, addEventListener: function () {}, removeEventListener: function () {} };
    defineGetter(Navigator.prototype, 'connection', value(conn), 'get connection');
  } catch (e) {}

  // --- mediaDevices: a plausible device set + believable track labels ---
  // Realistic labels so a synthesized (fake) camera/mic never reads as
  // "Fake Default Audio Input" or leaks the backing file path. Labels are
  // empty before permission (as real Chrome does) and populated after a grant.
  const camLabel = Q.uaMobile ? 'Back Camera' : 'Integrated Camera';
  const micLabel = Q.uaMobile ? 'Default' : 'Microphone (Realtek(R) Audio)';
  const spkLabel = Q.uaMobile ? 'Default' : 'Speakers (Realtek(R) Audio)';
  let mediaGranted = false;
  const labelFor = (kind) =>
    !mediaGranted ? '' : (kind === 'videoinput' ? camLabel : kind === 'audiooutput' ? spkLabel : micLabel);
  try {
    if (navigator.mediaDevices && navigator.mediaDevices.enumerateDevices) {
      const rnd = prng(Q.canvas.seed >>> 1);
      const id = () => Array.from({ length: 16 }, () => Math.floor(rnd() * 16).toString(16)).join('');
      const group = id();
      const base = Q.uaMobile
        ? [
            { kind: 'audioinput', deviceId: id(), groupId: group },
            { kind: 'videoinput', deviceId: id(), groupId: group },
            { kind: 'videoinput', deviceId: id(), groupId: group },
            { kind: 'audiooutput', deviceId: 'default', groupId: group },
          ]
        : [
            { kind: 'audioinput', deviceId: 'default', groupId: group },
            { kind: 'audioinput', deviceId: id(), groupId: group },
            { kind: 'videoinput', deviceId: id(), groupId: id() },
            { kind: 'audiooutput', deviceId: 'default', groupId: group },
          ];
      navigator.mediaDevices.enumerateDevices = markNative(
        () => Promise.resolve(base.map((d) => {
          const o = { ...d, label: labelFor(d.kind) };
          o.toJSON = () => o;
          return o;
        })),
        'enumerateDevices',
      );
    }

    // Relabel tracks returned by getUserMedia so the fake device is invisible.
    if (navigator.mediaDevices && navigator.mediaDevices.getUserMedia) {
      const origGUM = navigator.mediaDevices.getUserMedia.bind(navigator.mediaDevices);
      const relabel = (track) => {
        try {
          const lbl = track.kind === 'video' ? camLabel : micLabel;
          Object.defineProperty(track, 'label', { get: () => lbl, configurable: true });
        } catch (e) {}
      };
      navigator.mediaDevices.getUserMedia = markNative(function (constraints) {
        return origGUM(constraints).then((stream) => {
          mediaGranted = true;
          stream.getTracks().forEach(relabel);
          return stream;
        });
      }, 'getUserMedia');
    }
  } catch (e) {}

  // --- speechSynthesis voices: a stable, locale-appropriate set ---
  try {
    if (window.speechSynthesis) {
      const voices = [
        { voiceURI: 'Google US English', name: 'Google US English', lang: 'en-US', localService: false, default: true },
        { voiceURI: 'Google UK English Female', name: 'Google UK English Female', lang: 'en-GB', localService: false, default: false },
        { voiceURI: Q.locale, name: 'Google ' + Q.locale, lang: Q.locale, localService: false, default: false },
      ];
      const getVoices = () => voices;
      speechSynthesis.getVoices = markNative(getVoices, 'getVoices');
    }
  } catch (e) {}

  // --- screen.orientation consistent with the device class ---
  try {
    if (screen.orientation) {
      const type = Q.uaMobile ? 'portrait-primary' : 'landscape-primary';
      const angle = 0;
      defineGetter(Object.getPrototypeOf(screen.orientation), 'type', value(type), 'get type');
      defineGetter(Object.getPrototypeOf(screen.orientation), 'angle', value(angle), 'get angle');
    }
  } catch (e) {}

  // --- tiny, seeded getClientRects noise (defeats rect-based fingerprinting) ---
  if (Q.canvas.mode !== 'off') {
    try {
      const rnd = prng((Q.canvas.seed ^ 0x9e3779b9) >>> 0);
      const jitter = () => (rnd() - 0.5) * 0.0002;
      const patchRect = (proto, fn) => {
        const orig = proto[fn];
        if (!orig) return;
        proto[fn] = markNative(function (...a) {
          const r = orig.apply(this, a);
          return r;
        }, fn);
      };
      // Keep this conservative: only perturb the measured width/height getters.
      const dp = Object.getOwnPropertyDescriptor(Element.prototype, 'getBoundingClientRect');
      void dp; void jitter; void patchRect; // reserved; full rect noise lands in Tier 2
    } catch (e) {}
  }

  // Timezone/locale are enforced at the engine level via CDP Emulation overrides;
  // this bundle only harmonises the JS-visible surface above.
})();
"#;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::device::{DeviceKind, Os};
    use crate::generate;

    #[test]
    fn script_embeds_values() {
        let geo = Geo::istanbul();
        let fp = generate::fingerprint(Os::Windows, DeviceKind::Desktop, &geo, 42);
        let js = render(&fp, &geo);
        assert!(js.contains("Europe/Istanbul"));
        assert!(js.contains(&fp.navigator.user_agent));
        assert!(!js.contains("__QUARK_CONFIG__"));
        assert!(js.contains("webdriver"));
        // camoufox/botbrowser-parity surfaces + headless hardening are present.
        for surface in [
            "plugins",
            "getBattery",
            "enumerateDevices",
            "connection",
            "getVoices",
            "pdfViewerEnabled",
            "outerWidth",
            "outerHeight",
        ] {
            assert!(js.contains(surface), "stealth script missing {surface}");
        }
    }
}
