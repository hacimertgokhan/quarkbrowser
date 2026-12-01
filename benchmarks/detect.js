// Quark detection probe — collects the signals bot-detectors look at into one
// JSON object. Run it in any browser (paste into the console, inject via CDP, or
// serve it) to get a comparable signal dump. Pair with `scorecard.mjs` to score.
//
// It reads only; it changes nothing. The same probe runs against Quark,
// Camoufox, BotBrowser, vanilla Chrome and headless Chrome so results line up.
(() => {
  const safe = (fn, d = null) => { try { return fn(); } catch (e) { return d; } };

  const glInfo = () => safe(() => {
    const c = document.createElement("canvas");
    const gl = c.getContext("webgl") || c.getContext("experimental-webgl");
    const ext = gl.getExtension("WEBGL_debug_renderer_info");
    return {
      vendor: gl.getParameter(ext.UNMASKED_VENDOR_WEBGL),
      renderer: gl.getParameter(ext.UNMASKED_RENDERER_WEBGL),
    };
  }, {});

  const canvasHash = () => safe(() => {
    const c = document.createElement("canvas");
    c.width = 220; c.height = 30;
    const ctx = c.getContext("2d");
    ctx.textBaseline = "top";
    ctx.font = "14px 'Arial'";
    ctx.fillStyle = "#f60"; ctx.fillRect(0, 0, 100, 20);
    ctx.fillStyle = "#069"; ctx.fillText("Quark ☢ fingerprint", 2, 2);
    const data = c.toDataURL();
    let h = 0; for (let i = 0; i < data.length; i++) { h = (h * 31 + data.charCodeAt(i)) | 0; }
    return (h >>> 0).toString(16);
  });

  const perms = async () => safe(async () => {
    const q = await navigator.permissions.query({ name: "notifications" });
    return { permissionsState: q.state, notificationPermission: Notification.permission };
  }, {});

  return (async () => ({
    // The red flags.
    webdriver: navigator.webdriver,
    hasChrome: !!window.chrome,
    hasChromeRuntime: safe(() => !!(window.chrome && window.chrome.runtime)),
    uaHasHeadless: /headless/i.test(navigator.userAgent),
    outerWidth: window.outerWidth,
    outerHeight: window.outerHeight,
    pluginsLength: navigator.plugins.length,
    mimeTypesLength: navigator.mimeTypes.length,
    pdfViewerEnabled: navigator.pdfViewerEnabled,
    languages: navigator.languages,
    // Identity surface.
    userAgent: navigator.userAgent,
    platform: navigator.platform,
    vendor: navigator.vendor,
    hardwareConcurrency: navigator.hardwareConcurrency,
    deviceMemory: navigator.deviceMemory,
    maxTouchPoints: navigator.maxTouchPoints,
    uaData: safe(() => navigator.userAgentData && {
      mobile: navigator.userAgentData.mobile,
      platform: navigator.userAgentData.platform,
      brands: navigator.userAgentData.brands,
    }),
    timezone: safe(() => Intl.DateTimeFormat().resolvedOptions().timeZone),
    locale: safe(() => Intl.DateTimeFormat().resolvedOptions().locale),
    screen: { w: screen.width, h: screen.height, dpr: window.devicePixelRatio, depth: screen.colorDepth },
    webgl: glInfo(),
    canvasHash: canvasHash(),
    ...(await perms()),
    // toString tamper check: an overridden native must still look native.
    functionToStringNative: safe(() =>
      Function.prototype.toString.call(navigator.permissions.query).includes("[native code]")),
  }))();
})();
