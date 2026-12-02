//! `quark` — the Quark Browser command-line interface.

mod app;
mod install;

use std::path::PathBuf;

use anyhow::{Context, Result};
use clap::{Parser, Subcommand, ValueEnum};
use quark_core::consistency::{self, Severity};
use quark_core::device::{DeviceKind, Os};
use quark_core::geo::Geo;
use quark_core::leak::{self, LeakSeverity};
use quark_core::network::{IpVersion, WebRtcPolicy};
use quark_core::{generate, Profile};
use quark_launch::{LaunchOptions, LaunchedBrowser};

#[derive(Parser)]
#[command(
    name = "quark",
    version,
    about = "Quark Browser — a high-performance, low-footprint anti-detect browser framework",
    long_about = None
)]
struct Cli {
    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Subcommand)]
enum Command {
    /// Open the standalone Quark browser with its dashboard (default).
    App(AppArgs),
    /// Register Quark as a desktop application (menu entry / app bundle).
    Install,
    /// Remove the desktop application registration.
    Uninstall,
    /// Check the environment (browser binary, platform).
    Doctor,
    /// Generate a consistent profile and print it (or write it to a file).
    Generate(GenerateArgs),
    /// Validate a profile file for internal consistency.
    Validate { profile: PathBuf },
    /// Audit a profile for network leak risks (WebRTC, dual-stack, timezone/IP).
    Checkup { profile: PathBuf },
    /// Print a short human summary of a profile.
    Show { profile: PathBuf },
    /// Launch a hardened browser for a profile (or a freshly generated one).
    Launch(LaunchArgs),
    /// Launch headless and report the real public IPv4/IPv6 (dual-stack leak check).
    LeakCheck(LaunchArgs),
    /// Launch and print a machine-readable CDP endpoint for Meridian to drive.
    Bridge(LaunchArgs),
    /// Capture a PNG screenshot of a URL through a Quark profile.
    Screenshot(ScreenshotArgs),
    /// Print a humanized mouse path (JSON) from the motion engine.
    Motion(MotionArgs),
    /// Print a humanized keystroke sequence (JSON) with typos and corrections.
    Type(TypeArgs),
    /// Print a humanized touch gesture (JSON) — tap/swipe/fling/long-press (mobile/iOS).
    Gesture(GestureArgs),
    /// Launch, load a URL, and verify real traffic happened (TLS/status/bytes; optional playback).
    Verify(VerifyArgs),
    /// Check a proxy end to end: real exit IPv4/IPv6, timezone match, leak audit.
    Proxy(ProxyArgs),
    /// Inspect a saved session jar (cookie counts, Google login, device stamp).
    Session {
        /// Path to a session jar written by `quark launch --session`.
        jar: PathBuf,
        /// Optionally check the jar's device stamp against a profile's identity.
        #[arg(long)]
        profile: Option<PathBuf>,
    },
    /// Generate shell completions (bash, zsh, fish, powershell, elvish).
    Completions {
        #[arg(value_enum)]
        shell: clap_complete::Shell,
    },
}

#[derive(clap::Args)]
struct TypeArgs {
    /// The text to "type".
    text: String,
    #[arg(long, default_value_t = 1)]
    seed: u64,
    /// Per-character typo probability (0.0–1.0).
    #[arg(long)]
    typo_rate: Option<f64>,
    /// Use the faster "experienced user" profile.
    #[arg(long)]
    fast: bool,
}

#[derive(clap::Args)]
struct ScreenshotArgs {
    /// URL to capture.
    url: String,
    /// Output PNG path.
    #[arg(long, short, default_value = "screenshot.png")]
    out: PathBuf,
    #[arg(long)]
    profile: Option<PathBuf>,
    #[arg(long, value_enum, default_value_t = OsArg::Windows)]
    os: OsArg,
    #[arg(long, value_enum, default_value_t = DeviceArg::Desktop)]
    device: DeviceArg,
    #[arg(long, default_value = "US")]
    country: String,
    #[arg(long)]
    seed: Option<u64>,
    #[arg(long)]
    executable: Option<PathBuf>,
    #[arg(long)]
    no_sandbox: bool,
}

#[derive(clap::Args)]
struct MotionArgs {
    /// Start point "x,y".
    #[arg(long, default_value = "0,0")]
    from: String,
    /// End point "x,y".
    #[arg(long, default_value = "800,500")]
    to: String,
    #[arg(long, default_value_t = 1)]
    seed: u64,
}

#[derive(clap::Args)]
struct GestureArgs {
    /// Gesture kind.
    #[arg(long, value_enum, default_value_t = GestureKind::Swipe)]
    kind: GestureKind,
    /// Point / start "x,y".
    #[arg(long, default_value = "180,620")]
    from: String,
    /// End "x,y" (for swipe/fling).
    #[arg(long, default_value = "180,180")]
    to: String,
    #[arg(long, default_value_t = 1)]
    seed: u64,
}

#[derive(Copy, Clone, ValueEnum)]
enum GestureKind {
    Tap,
    DoubleTap,
    LongPress,
    Swipe,
    Fling,
}

#[derive(clap::Args)]
struct ProxyArgs {
    /// Proxy URL: `scheme://[user:pass@]host:port` (http/https/socks5).
    url: String,
    /// The country the proxy should exit from (e.g. DE) for the timezone check.
    #[arg(long, value_name = "CC")]
    expected_country: Option<String>,
    /// OS/device/country for the throwaway probe profile.
    #[arg(long, value_enum, default_value_t = OsArg::Windows)]
    os: OsArg,
    #[arg(long, value_enum, default_value_t = DeviceArg::Desktop)]
    device: DeviceArg,
    #[arg(long, default_value = "US")]
    country: String,
    #[arg(long)]
    executable: Option<PathBuf>,
    #[arg(long)]
    no_sandbox: bool,
    /// Run headless (fine for a quick check).
    #[arg(long)]
    headless: bool,
    #[arg(long)]
    json: bool,
}

#[derive(clap::Args)]
struct VerifyArgs {
    #[command(flatten)]
    launch: LaunchArgs,
    /// Seconds to let the page settle before reading the timeline.
    #[arg(long, default_value_t = 4)]
    settle: u64,
    /// Also verify a media element really plays (CSS selector, e.g. "video").
    #[arg(long, value_name = "SELECTOR")]
    playback: Option<String>,
    /// Emit the full trace as JSON instead of a human summary.
    #[arg(long)]
    json: bool,
}

#[derive(clap::Args)]
struct GenerateArgs {
    /// Profile name.
    #[arg(long, default_value = "quark-01")]
    name: String,
    #[arg(long, value_enum, default_value_t = OsArg::Windows)]
    os: OsArg,
    #[arg(long, value_enum, default_value_t = DeviceArg::Desktop)]
    device: DeviceArg,
    /// ISO country code for timezone/locale (TR, US, DE, GB).
    #[arg(long, default_value = "US")]
    country: String,
    /// Seed for reproducibility; omit for a random one.
    #[arg(long)]
    seed: Option<u64>,
    /// WebRTC policy.
    #[arg(long, value_enum)]
    webrtc: Option<WebRtcArg>,
    /// Preferred IP stack (avoids the dual-stack leak).
    #[arg(long, value_enum)]
    ip_version: Option<IpVerArg>,
    /// Route through a proxy: `scheme://[user:pass@]host:port` (http/https/socks5).
    #[arg(long, value_name = "URL")]
    proxy: Option<String>,
    /// The country the proxy exits from (e.g. DE) — enables the timezone/IP rule.
    #[arg(long, value_name = "CC")]
    expected_country: Option<String>,
    /// Write to this file instead of stdout.
    #[arg(long, short)]
    out: Option<PathBuf>,
}

#[derive(clap::Args)]
struct LaunchArgs {
    /// Use an existing profile file.
    #[arg(long)]
    profile: Option<PathBuf>,
    /// Otherwise generate: OS.
    #[arg(long, value_enum, default_value_t = OsArg::Windows)]
    os: OsArg,
    #[arg(long, value_enum, default_value_t = DeviceArg::Desktop)]
    device: DeviceArg,
    #[arg(long, default_value = "US")]
    country: String,
    #[arg(long)]
    seed: Option<u64>,
    /// WebRTC policy.
    #[arg(long, value_enum)]
    webrtc: Option<WebRtcArg>,
    /// Preferred IP stack.
    #[arg(long, value_enum)]
    ip_version: Option<IpVerArg>,
    /// Start URL.
    #[arg(long)]
    url: Option<String>,
    /// Explicit browser binary.
    #[arg(long)]
    executable: Option<PathBuf>,
    /// Remote debugging port (0 = auto).
    #[arg(long, default_value_t = 0)]
    port: u16,
    /// Run headless (no visible window).
    #[arg(long)]
    headless: bool,
    /// Keep the user-data directory after exit.
    #[arg(long)]
    keep_user_data: bool,
    /// Reuse a durable, named profile directory (keeps cookies/logins between
    /// runs). Implies --keep-user-data.
    #[arg(long, value_name = "NAME")]
    persist: Option<String>,
    /// Restore cookies from this jar on launch and save them back on exit —
    /// keeps you signed in (e.g. Google) across restarts.
    #[arg(long, value_name = "FILE")]
    session: Option<PathBuf>,
    /// Pass --no-sandbox (needed in some containers/CI).
    #[arg(long)]
    no_sandbox: bool,
    /// Route through a proxy: `scheme://[user:pass@]host:port` (http/https/socks5).
    #[arg(long, value_name = "URL")]
    proxy: Option<String>,
    /// The country the proxy exits from (e.g. DE) — enables the timezone/IP rule.
    #[arg(long, value_name = "CC")]
    expected_country: Option<String>,
    /// Present a fake camera + microphone (auto-granted) so getUserMedia works.
    #[arg(long)]
    fake_media: bool,
    /// Feed this clip into the fake camera (.y4m/.mjpeg). Implies --fake-media.
    #[arg(long, value_name = "FILE")]
    fake_video: Option<PathBuf>,
    /// Feed this 16-bit PCM .wav into the fake microphone. Implies --fake-media.
    #[arg(long, value_name = "FILE")]
    fake_audio: Option<PathBuf>,
    /// Generate a lifelike test clip for the fake camera at this path and use it.
    #[arg(long, value_name = "FILE")]
    make_camera: Option<PathBuf>,
    /// Extra raw browser flag, repeatable (e.g. --browser-arg=--disable-gpu).
    #[arg(long = "browser-arg")]
    browser_arg: Vec<String>,
}

impl Default for AppArgs {
    fn default() -> Self {
        Self {
            os: "windows".into(),
            device: "desktop".into(),
            country: "US".into(),
            seed: None,
            executable: None,
            no_sandbox: false,
            headless: false,
            fake_media: false,
            session: PathBuf::from("quark-session.json"),
        }
    }
}

#[derive(clap::Args)]
struct AppArgs {
    /// Initial identity OS.
    #[arg(long, default_value = "windows")]
    os: String,
    /// Initial device kind.
    #[arg(long, default_value = "desktop")]
    device: String,
    /// Initial country (timezone/locale).
    #[arg(long, default_value = "US")]
    country: String,
    /// Fixed seed (omit for random).
    #[arg(long)]
    seed: Option<u64>,
    /// Explicit browser binary (otherwise found or auto-downloaded).
    #[arg(long)]
    executable: Option<PathBuf>,
    /// Pass --no-sandbox (containers/CI).
    #[arg(long)]
    no_sandbox: bool,
    /// Run headless (normally the app is a visible window).
    #[arg(long)]
    headless: bool,
    /// Start with a fake camera + microphone available.
    #[arg(long)]
    fake_media: bool,
    /// Where to store the session (cookies) jar.
    #[arg(long, default_value = "quark-session.json")]
    session: PathBuf,
}

#[derive(Copy, Clone, ValueEnum)]
enum OsArg {
    Windows,
    Macos,
    Linux,
    Android,
    Ios,
}

#[derive(Copy, Clone, ValueEnum)]
enum DeviceArg {
    Desktop,
    Mobile,
    Tablet,
}

#[derive(Copy, Clone, ValueEnum)]
enum WebRtcArg {
    Default,
    DisableNonProxiedUdp,
    DisableAll,
}

#[derive(Copy, Clone, ValueEnum)]
enum IpVerArg {
    Dual,
    V4,
    V6,
}

impl From<WebRtcArg> for WebRtcPolicy {
    fn from(v: WebRtcArg) -> Self {
        match v {
            WebRtcArg::Default => WebRtcPolicy::Default,
            WebRtcArg::DisableNonProxiedUdp => WebRtcPolicy::DisableNonProxiedUdp,
            WebRtcArg::DisableAll => WebRtcPolicy::DisableAll,
        }
    }
}

impl From<IpVerArg> for IpVersion {
    fn from(v: IpVerArg) -> Self {
        match v {
            IpVerArg::Dual => IpVersion::Dual,
            IpVerArg::V4 => IpVersion::V4,
            IpVerArg::V6 => IpVersion::V6,
        }
    }
}

impl From<OsArg> for Os {
    fn from(v: OsArg) -> Self {
        match v {
            OsArg::Windows => Os::Windows,
            OsArg::Macos => Os::MacOs,
            OsArg::Linux => Os::Linux,
            OsArg::Android => Os::Android,
            OsArg::Ios => Os::Ios,
        }
    }
}

impl From<DeviceArg> for DeviceKind {
    fn from(v: DeviceArg) -> Self {
        match v {
            DeviceArg::Desktop => DeviceKind::Desktop,
            DeviceArg::Mobile => DeviceKind::Mobile,
            DeviceArg::Tablet => DeviceKind::Tablet,
        }
    }
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    let command = cli
        .command
        .unwrap_or_else(|| Command::App(AppArgs::default()));
    match command {
        Command::App(a) => cmd_app(a),
        Command::Install => install::install(),
        Command::Uninstall => install::uninstall(),
        Command::Doctor => doctor(),
        Command::Generate(a) => cmd_generate(a),
        Command::Validate { profile } => cmd_validate(profile),
        Command::Checkup { profile } => cmd_checkup(profile),
        Command::Show { profile } => cmd_show(profile),
        Command::Launch(a) => cmd_launch(a, false),
        Command::LeakCheck(a) => cmd_leak_check(a),
        Command::Bridge(a) => cmd_launch(a, true),
        Command::Screenshot(a) => cmd_screenshot(a),
        Command::Motion(a) => cmd_motion(a),
        Command::Type(a) => cmd_type(a),
        Command::Gesture(a) => cmd_gesture(a),
        Command::Verify(a) => cmd_verify(a),
        Command::Proxy(a) => cmd_proxy(a),
        Command::Session { jar, profile } => cmd_session(jar, profile),
        Command::Completions { shell } => {
            use clap::CommandFactory;
            clap_complete::generate(shell, &mut Cli::command(), "quark", &mut std::io::stdout());
            Ok(())
        }
    }
}

fn cmd_session(jar_path: PathBuf, profile_path: Option<PathBuf>) -> Result<()> {
    use quark_core::session::{device_digest, CookieJar};

    let jar = CookieJar::load(&jar_path)
        .with_context(|| format!("loading session jar {}", jar_path.display()))?;
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0);

    let total = jar.len();
    let expired = jar.cookies.iter().filter(|c| c.is_expired(now)).count();
    let session_only = jar.cookies.iter().filter(|c| c.session).count();
    let auth = jar.google_auth();

    println!("Session jar: {}", jar_path.display());
    println!("  cookies        : {total} ({expired} expired, {session_only} session-only)");
    if let Some(ts) = jar.saved_at {
        let age = ((now - ts).max(0.0) / 3600.0) as u64;
        println!("  last saved     : {age} hour(s) ago");
    }
    println!(
        "  device stamp   : {}",
        jar.device.as_deref().unwrap_or("(none)")
    );
    println!(
        "  Google login   : {} ({} anchor cookie(s))",
        if jar.holds_google_login() {
            "LIVE"
        } else {
            "not detected"
        },
        auth.len()
    );
    if !auth.is_empty() {
        let names: Vec<&str> = auth.iter().map(|c| c.name.as_str()).collect();
        println!("  google cookies : {}", names.join(", "));
    }

    if let Some(pp) = profile_path {
        let profile = Profile::load(&pp).with_context(|| format!("loading {}", pp.display()))?;
        let current = device_digest(&profile);
        match jar.device_matches(&current) {
            Some(true) => println!("  device match   : OK — same identity as {}", pp.display()),
            Some(false) => println!(
                "  device match   : MISMATCH — jar is {}, profile is {current}. \
                 Reusing it risks the site seeing a new device.",
                jar.device.as_deref().unwrap_or("?")
            ),
            None => println!("  device match   : jar has no stamp to compare"),
        }
    }
    Ok(())
}

fn cmd_type(a: TypeArgs) -> Result<()> {
    use quark_core::behavior::Behavior;
    use quark_core::typing;
    let mut behavior = if a.fast {
        Behavior::fast_human()
    } else {
        Behavior::human()
    };
    if let Some(r) = a.typo_rate {
        behavior.typo_rate = r;
    }
    let strokes = typing::type_text_seeded(&a.text, &behavior, a.seed);
    println!("{}", serde_json::to_string(&strokes)?);
    Ok(())
}

fn parse_point(s: &str) -> Result<quark_core::motion::Point> {
    let (x, y) = s.split_once(',').context("point must be 'x,y'")?;
    Ok(quark_core::motion::Point::new(
        x.trim().parse()?,
        y.trim().parse()?,
    ))
}

fn cmd_motion(a: MotionArgs) -> Result<()> {
    use quark_core::behavior::Behavior;
    use quark_core::motion;
    let path = motion::mouse_path_seeded(
        parse_point(&a.from)?,
        parse_point(&a.to)?,
        &Behavior::human(),
        a.seed,
    );
    println!("{}", serde_json::to_string(&path)?);
    Ok(())
}

fn cmd_app(a: AppArgs) -> Result<()> {
    app::run(app::AppOptions {
        os: a.os,
        device: a.device,
        country: a.country,
        seed: a.seed,
        executable: a.executable,
        no_sandbox: a.no_sandbox,
        headless: a.headless,
        fake_media: a.fake_media,
        session_path: a.session,
        extra_args: Vec::new(),
    })
}

fn cmd_gesture(a: GestureArgs) -> Result<()> {
    use quark_core::behavior::Behavior;
    use quark_core::touch;
    let b = Behavior::human();
    let from = parse_point(&a.from)?;
    let steps = match a.kind {
        GestureKind::Tap => touch::tap_seeded(from, &b, a.seed),
        GestureKind::DoubleTap => touch::double_tap_seeded(from, &b, a.seed),
        GestureKind::LongPress => touch::long_press_seeded(from, &b, a.seed),
        GestureKind::Swipe => touch::swipe_seeded(from, parse_point(&a.to)?, false, &b, a.seed),
        GestureKind::Fling => touch::swipe_seeded(from, parse_point(&a.to)?, true, &b, a.seed),
    };
    println!("{}", serde_json::to_string(&steps)?);
    Ok(())
}

/// Translate the media CLI flags into the profile's media policy, generating a
/// test camera clip when asked.
fn apply_media(a: &LaunchArgs, profile: &mut Profile) -> Result<()> {
    use quark_core::media::{write_test_y4m, MediaPolicy};
    let want =
        a.fake_media || a.fake_video.is_some() || a.fake_audio.is_some() || a.make_camera.is_some();
    if !want {
        return Ok(());
    }
    let mut media = MediaPolicy::fake();
    if let Some(path) = &a.make_camera {
        write_test_y4m(path, 640, 480, 120, 30).context("generating test camera clip")?;
        eprintln!("fake camera: generated {}", path.display());
        media.video_file = Some(path.clone());
    }
    if let Some(v) = &a.fake_video {
        media.video_file = Some(v.clone());
    }
    if let Some(au) = &a.fake_audio {
        media.audio_file = Some(au.clone());
    }
    profile.media = media;
    Ok(())
}

/// Parse `--proxy`/`--expected-country` and attach the proxy to the profile,
/// wiring the expected geography so the timezone/IP consistency rule applies.
fn apply_proxy(
    raw: Option<&str>,
    expected_country: Option<&str>,
    profile: &mut Profile,
) -> Result<()> {
    let Some(url) = raw else { return Ok(()) };
    let mut proxy =
        quark_core::Proxy::parse(url).map_err(|e| anyhow::anyhow!("invalid --proxy: {e}"))?;
    // Expected geo: the named country, else assume the proxy matches the
    // profile's own geo (so at least the rule has something coherent to check).
    let geo = match expected_country {
        Some(cc) => resolve_geo(cc),
        None => profile.geo.clone(),
    };
    proxy.expected_geo = Some(geo);
    profile.proxy = Some(proxy);
    Ok(())
}

fn cmd_proxy(a: ProxyArgs) -> Result<()> {
    let proxy =
        quark_core::Proxy::parse(&a.url).map_err(|e| anyhow::anyhow!("invalid proxy: {e}"))?;

    // Build a probe profile whose geo matches the expected exit country, so the
    // timezone/IP rule has a concrete expectation to validate.
    let geo_country = a.expected_country.as_deref().unwrap_or(&a.country);
    let mut profile = build_profile(
        "quark-proxy-check",
        a.os,
        a.device,
        geo_country,
        Some(7),
        None,
        None,
    );
    let expected_geo = resolve_geo(geo_country);
    profile.proxy = Some(proxy.clone().with_expected_geo(expected_geo.clone()));
    profile.start_url = Some("about:blank".to_string());

    println!("Proxy: {}", proxy.server_arg());
    if proxy.requires_auth() {
        eprintln!(
            "note: this proxy needs auth (user set). Credentials are stored on the profile; \
             the current Tier-1 launcher does not answer the proxy auth challenge itself — \
             drive it through Meridian or an auth-handling layer for authenticated exits."
        );
    }

    let mut extra_args = Vec::new();
    if a.no_sandbox {
        extra_args.push("--no-sandbox".into());
    }
    let opts = LaunchOptions {
        executable: a.executable.clone(),
        headless: a.headless,
        extra_args,
        auto_download: true,
        ..Default::default()
    };

    let mut browser =
        LaunchedBrowser::launch(&profile, &opts).context("launching through proxy")?;
    let ips = browser.detect_public_ips();
    browser.kill();

    let report = ips.context("reading the exit IP (is the proxy reachable?)")?;

    if a.json {
        let out = serde_json::json!({
            "proxy": proxy.server_arg(),
            "ipv4": report.ipv4,
            "ipv6": report.ipv6,
            "dualStack": report.is_dual_stack(),
            "expectedTimezone": expected_geo.timezone,
        });
        println!("{}", serde_json::to_string_pretty(&out)?);
        return Ok(());
    }

    println!(
        "  exit IPv4     : {}",
        report.ipv4.as_deref().unwrap_or("(none)")
    );
    println!(
        "  exit IPv6     : {}",
        report.ipv6.as_deref().unwrap_or("(none)")
    );
    if report.is_dual_stack() {
        println!("  dual-stack    : YES — IPv4 and IPv6 differ; sites may see two exits.");
        println!("                  → pin --ip-version to v4 or v6 to avoid the leak.");
    }
    println!(
        "  expected tz   : {} ({})",
        expected_geo.timezone,
        geo_country.to_uppercase()
    );
    if report.ipv4.is_none() && report.ipv6.is_none() {
        println!("  result        : NO exit IP seen — the proxy did not carry traffic.");
        std::process::exit(1);
    }
    println!("  result        : proxy carried traffic (exit IP observed).");
    Ok(())
}

fn cmd_verify(a: VerifyArgs) -> Result<()> {
    let mut profile = match &a.launch.profile {
        Some(path) => Profile::load(path).with_context(|| format!("loading {}", path.display()))?,
        None => build_profile(
            "quark-verify",
            a.launch.os,
            a.launch.device,
            &a.launch.country,
            a.launch.seed,
            a.launch.webrtc,
            a.launch.ip_version,
        ),
    };
    let url = a
        .launch
        .url
        .clone()
        .unwrap_or_else(|| "https://example.com/".to_string());
    profile.start_url = Some(url.clone());
    apply_media(&a.launch, &mut profile)?;
    apply_proxy(
        a.launch.proxy.as_deref(),
        a.launch.expected_country.as_deref(),
        &mut profile,
    )?;

    let mut extra_args = a.launch.browser_arg.clone();
    if a.launch.no_sandbox {
        extra_args.push("--no-sandbox".into());
    }
    let opts = LaunchOptions {
        executable: a.launch.executable.clone(),
        headless: a.launch.headless,
        port: a.launch.port,
        keep_user_data: a.launch.keep_user_data,
        user_data_dir: None,
        responsive: false,
        extra_args,
        auto_download: true,
    };

    let mut browser = LaunchedBrowser::launch(&profile, &opts).context("launching browser")?;
    // ~10 polls/sec of document.readyState, capped by --settle seconds.
    browser.wait_until_loaded((a.settle.max(1) * 10) as u32);
    std::thread::sleep(std::time::Duration::from_millis(400));

    let trace = browser
        .traffic_trace()
        .context("reading the performance timeline")?;
    let playback = match &a.playback {
        Some(sel) => Some(
            browser
                .probe_playback(sel, 2500)
                .context("probing media playback")?,
        ),
        None => None,
    };
    browser.kill();

    if a.json {
        let out = serde_json::json!({ "traffic": trace, "playback": playback });
        println!("{}", serde_json::to_string_pretty(&out)?);
        return Ok(());
    }

    let yn = |b: bool| if b { "yes" } else { "NO" };
    println!("Verifying: {url}");
    println!(
        "  status        : {}",
        if trace.status == 0 {
            "(opaque)".into()
        } else {
            trace.status.to_string()
        }
    );
    println!(
        "  protocol/TLS  : {} / {}",
        if trace.protocol.is_empty() {
            "?"
        } else {
            &trace.protocol
        },
        yn(trace.tls)
    );
    println!(
        "  handshake     : {} (connect {:.0} ms, TLS {:.0} ms, TTFB {:.0} ms)",
        yn(trace.handshake_ok()),
        trace.connect_ms,
        trace.tls_ms,
        trace.ttfb_ms
    );
    println!(
        "  bytes         : doc {} B, {} sub-resources = {} B",
        trace.transfer_size, trace.resource_count, trace.resource_bytes
    );
    println!("  real traffic  : {}", yn(trace.verified()));
    if let Some(p) = &playback {
        if p.found {
            println!(
                "  playback      : {} (advanced {:.2}s, readyState {}, {}x, {})",
                yn(p.is_playing()),
                p.advanced,
                p.ready_state,
                p.video_width,
                if p.paused { "paused" } else { "playing" }
            );
        } else {
            println!(
                "  playback      : element '{}' not found",
                a.playback.as_deref().unwrap_or("")
            );
        }
    }

    let ok = trace.verified()
        && playback
            .as_ref()
            .map(|p| !p.found || p.is_playing())
            .unwrap_or(true);
    if !ok {
        std::process::exit(1);
    }
    Ok(())
}

fn cmd_screenshot(a: ScreenshotArgs) -> Result<()> {
    use base64::Engine;

    let profile = match &a.profile {
        Some(path) => Profile::load(path).with_context(|| format!("loading {}", path.display()))?,
        None => build_profile("screenshot", a.os, a.device, &a.country, a.seed, None, None),
    };
    let mut extra_args = Vec::new();
    if a.no_sandbox {
        extra_args.push("--no-sandbox".into());
    }
    let opts = LaunchOptions {
        executable: a.executable.clone(),
        headless: true,
        port: 0,
        keep_user_data: false,
        user_data_dir: None,
        responsive: false,
        extra_args,
        auto_download: true,
    };
    let mut browser = LaunchedBrowser::launch(&profile, &opts).context("launching browser")?;
    browser.navigate(&a.url).context("navigate")?;
    browser.wait_until_loaded(100);
    std::thread::sleep(std::time::Duration::from_millis(400));
    let b64 = browser.screenshot_content_base64().context("capture")?;
    browser.kill();

    let bytes = base64::engine::general_purpose::STANDARD
        .decode(b64.as_bytes())
        .context("decoding screenshot")?;
    std::fs::write(&a.out, &bytes).with_context(|| format!("writing {}", a.out.display()))?;
    eprintln!("wrote {} ({} bytes)", a.out.display(), bytes.len());
    Ok(())
}

fn resolve_geo(country: &str) -> Geo {
    Geo::by_country(country).unwrap_or_else(|| {
        eprintln!("warning: unknown country '{country}', falling back to US");
        Geo::new_york()
    })
}

fn random_seed() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0x9E3779B9)
}

#[allow(clippy::too_many_arguments)]
fn build_profile(
    name: &str,
    os: OsArg,
    device: DeviceArg,
    country: &str,
    seed: Option<u64>,
    webrtc: Option<WebRtcArg>,
    ip_version: Option<IpVerArg>,
) -> Profile {
    let seed = seed.unwrap_or_else(random_seed);
    let mut p = generate::profile(name, os.into(), device.into(), resolve_geo(country), seed);
    if let Some(w) = webrtc {
        p.network.webrtc = w.into();
    }
    if let Some(v) = ip_version {
        p.network.ip_version = v.into();
    }
    p
}

fn doctor() -> Result<()> {
    println!("Quark Browser — doctor\n");
    println!("  platform : {}", std::env::consts::OS);
    println!("  arch     : {}", std::env::consts::ARCH);
    match quark_launch::find_browser() {
        Some(p) => println!("  browser  : {}", p.display()),
        None => println!("  browser  : NOT FOUND (install Chrome/Chromium or pass --executable)"),
    }
    Ok(())
}

fn cmd_generate(a: GenerateArgs) -> Result<()> {
    let mut profile = build_profile(
        &a.name,
        a.os,
        a.device,
        &a.country,
        a.seed,
        a.webrtc,
        a.ip_version,
    );
    apply_proxy(
        a.proxy.as_deref(),
        a.expected_country.as_deref(),
        &mut profile,
    )?;
    report_issues(&profile);
    let json = profile.to_json()?;
    match a.out {
        Some(path) => {
            std::fs::write(&path, &json).with_context(|| format!("writing {}", path.display()))?;
            eprintln!("wrote {}", path.display());
        }
        None => println!("{json}"),
    }
    Ok(())
}

fn cmd_validate(path: PathBuf) -> Result<()> {
    let profile = Profile::load(&path).with_context(|| format!("loading {}", path.display()))?;
    let issues = consistency::check_profile(&profile);
    if issues.is_empty() {
        println!("OK — no consistency issues");
        return Ok(());
    }
    print_issue_list(&issues);
    if issues.iter().any(|i| i.severity == Severity::Error) {
        std::process::exit(1);
    }
    Ok(())
}

fn cmd_checkup(path: PathBuf) -> Result<()> {
    let p = Profile::load(&path).with_context(|| format!("loading {}", path.display()))?;
    println!("Checkup: {}\n", p.name);
    report_issues(&p);
    let risks = leak::audit(&p);
    if risks.is_empty() {
        println!("leaks: none detected");
    } else {
        println!("leaks: {} risk(s)", risks.len());
        report_leaks(&risks);
    }
    if risks.iter().any(|r| r.severity == LeakSeverity::High) {
        std::process::exit(1);
    }
    Ok(())
}

fn cmd_leak_check(a: LaunchArgs) -> Result<()> {
    let profile = match &a.profile {
        Some(path) => Profile::load(path).with_context(|| format!("loading {}", path.display()))?,
        None => build_profile(
            "leak-check",
            a.os,
            a.device,
            &a.country,
            a.seed,
            a.webrtc,
            a.ip_version,
        ),
    };

    // Static audit first — it needs no network.
    let risks = leak::audit(&profile);
    report_leaks(&risks);

    let mut extra_args = a.browser_arg.clone();
    if a.no_sandbox {
        extra_args.push("--no-sandbox".into());
    }
    let opts = LaunchOptions {
        executable: a.executable.clone(),
        headless: true,
        port: a.port,
        keep_user_data: false,
        user_data_dir: None,
        responsive: false,
        extra_args,
        auto_download: true,
    };

    let mut browser = LaunchedBrowser::launch(&profile, &opts).context("launching browser")?;
    // A normal https origin so the echo fetches behave.
    browser.navigate("https://example.com").ok();
    let report = browser.detect_public_ips();
    browser.kill();

    match report {
        Ok(r) => {
            println!("\nLive exit IPs:");
            println!("  IPv4 : {}", r.ipv4.as_deref().unwrap_or("(none)"));
            println!("  IPv6 : {}", r.ipv6.as_deref().unwrap_or("(none)"));
            if r.is_dual_stack() {
                println!(
                    "  ⚠ dual-stack: IPv4 and IPv6 both resolved — IPv4-only and IPv6-capable \n     sites may see different exits. Pin ipVersion and route all traffic via the proxy."
                );
            } else {
                println!("  ✓ single stack");
            }
        }
        Err(e) => eprintln!("leak check could not read IPs (no network?): {e}"),
    }
    Ok(())
}

fn cmd_show(path: PathBuf) -> Result<()> {
    let p = Profile::load(&path).with_context(|| format!("loading {}", path.display()))?;
    let n = &p.fingerprint.navigator;
    println!("Profile: {}", p.name);
    println!("  seed        : {}", p.seed);
    println!("  user-agent  : {}", n.user_agent);
    println!("  platform    : {}  (mobile: {})", n.platform, n.ua_mobile);
    println!(
        "  cores / mem : {} cores / {} GB",
        n.hardware_concurrency, n.device_memory
    );
    println!("  gpu         : {}", p.fingerprint.webgl.renderer);
    println!(
        "  screen      : {}x{} @ {}x",
        p.fingerprint.screen.width,
        p.fingerprint.screen.height,
        p.fingerprint.screen.device_pixel_ratio
    );
    println!(
        "  geo         : {} / {} / {}",
        p.geo.country, p.geo.timezone, p.geo.locale
    );
    match &p.proxy {
        Some(proxy) => println!("  proxy       : {}", proxy.server_arg()),
        None => println!("  proxy       : (none)"),
    }
    println!(
        "  webrtc      : {:?}  |  ip-version: {:?}",
        p.network.webrtc, p.network.ip_version
    );
    report_issues(&p);
    let risks = leak::audit(&p);
    if !risks.is_empty() {
        report_leaks(&risks);
    }
    Ok(())
}

fn report_leaks(risks: &[leak::LeakRisk]) {
    for r in risks {
        let tag = match r.severity {
            LeakSeverity::High => "HIGH",
            LeakSeverity::Medium => "MED ",
            LeakSeverity::Low => "LOW ",
        };
        eprintln!("  [{tag}] {}: {}", r.kind, r.message);
        eprintln!("         → {}", r.recommendation);
    }
}

fn cmd_launch(a: LaunchArgs, bridge: bool) -> Result<()> {
    let mut profile = match &a.profile {
        Some(path) => Profile::load(path).with_context(|| format!("loading {}", path.display()))?,
        None => build_profile(
            "quark-launch",
            a.os,
            a.device,
            &a.country,
            a.seed,
            a.webrtc,
            a.ip_version,
        ),
    };
    // With a session jar we start at about:blank, inject cookies, then navigate
    // manually — so the login is restored before the target page loads.
    let deferred_url = a.url.clone();
    if a.session.is_some() {
        profile.start_url = None;
    } else if let Some(url) = deferred_url.clone() {
        profile.start_url = Some(url);
    }

    apply_media(&a, &mut profile)?;
    apply_proxy(
        a.proxy.as_deref(),
        a.expected_country.as_deref(),
        &mut profile,
    )?;

    if !bridge {
        report_issues(&profile);
    }
    if a.headless {
        eprintln!(
            "note: running headless — this is more detectable. Prefer a visible (headful) window \
             for anti-detect work; headless is best kept for screenshots/CI."
        );
    }

    let mut extra_args = a.browser_arg.clone();
    if a.no_sandbox {
        extra_args.push("--no-sandbox".into());
    }
    let (user_data_dir, keep_user_data) = match &a.persist {
        Some(name) => (Some(quark_launch::persistent_user_data_dir(name)), true),
        None => (None, a.keep_user_data),
    };
    let opts = LaunchOptions {
        executable: a.executable.clone(),
        headless: a.headless,
        port: a.port,
        keep_user_data,
        user_data_dir,
        responsive: false,
        extra_args,
        auto_download: true,
    };

    let mut browser = LaunchedBrowser::launch(&profile, &opts).context("launching browser")?;

    // Restore a saved session (cookies) before navigating to the target.
    if let Some(path) = &a.session {
        match browser.load_session(path) {
            Ok(n) if n > 0 => eprintln!("session: restored {n} cookie(s) from {}", path.display()),
            Ok(_) => eprintln!(
                "session: {} is empty/absent, starting fresh",
                path.display()
            ),
            Err(e) => eprintln!("session: could not restore ({e})"),
        }
        if let Some(url) = &deferred_url {
            browser
                .navigate(url)
                .context("navigating after session restore")?;
        }
    }

    if bridge {
        // Machine-readable: just the endpoint, for Meridian to pick up.
        println!("{}", browser.endpoint_json());
    } else {
        println!("Quark launched:");
        println!("  pid        : {}", browser.pid);
        println!("  CDP        : {}", browser.ws_endpoint);
        println!("  user-data  : {}", browser.user_data_dir.display());
        println!("  device     : {}", browser.device_digest);
    }
    for w in &browser.warnings {
        eprintln!("  warning: {w}");
    }

    eprintln!("\nPress Enter to close the browser...");
    let mut line = String::new();
    let _ = std::io::stdin().read_line(&mut line);

    // Persist the (possibly rotated) session before closing.
    if let Some(path) = &a.session {
        match browser.save_session(path) {
            Ok(n) => eprintln!("session: saved {n} cookie(s) to {}", path.display()),
            Err(e) => eprintln!("session: could not save ({e})"),
        }
    }

    browser.kill();
    Ok(())
}

fn report_issues(p: &Profile) {
    let issues = consistency::check_profile(p);
    let errors = issues
        .iter()
        .filter(|i| i.severity == Severity::Error)
        .count();
    if issues.is_empty() {
        eprintln!("consistency: OK");
    } else {
        eprintln!("consistency: {} issue(s), {errors} error(s)", issues.len());
        print_issue_list(&issues);
    }
}

fn print_issue_list(issues: &[consistency::Issue]) {
    for i in issues {
        let tag = match i.severity {
            Severity::Error => "ERROR",
            Severity::Warn => "warn ",
        };
        eprintln!("  [{tag}] {}: {}", i.field, i.message);
    }
}
