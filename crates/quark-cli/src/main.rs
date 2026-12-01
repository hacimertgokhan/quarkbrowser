//! `quark` — the Quark Browser command-line interface.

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
    command: Command,
}

#[derive(Subcommand)]
enum Command {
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
    /// Extra raw browser flag, repeatable (e.g. --browser-arg=--disable-gpu).
    #[arg(long = "browser-arg")]
    browser_arg: Vec<String>,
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
    match cli.command {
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
    println!("  device stamp   : {}", jar.device.as_deref().unwrap_or("(none)"));
    println!(
        "  Google login   : {} ({} anchor cookie(s))",
        if jar.holds_google_login() { "LIVE" } else { "not detected" },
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
        extra_args,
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
    let profile = build_profile(
        &a.name,
        a.os,
        a.device,
        &a.country,
        a.seed,
        a.webrtc,
        a.ip_version,
    );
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
        extra_args,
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
        extra_args,
    };

    let mut browser = LaunchedBrowser::launch(&profile, &opts).context("launching browser")?;

    // Restore a saved session (cookies) before navigating to the target.
    if let Some(path) = &a.session {
        match browser.load_session(path) {
            Ok(n) if n > 0 => eprintln!("session: restored {n} cookie(s) from {}", path.display()),
            Ok(_) => eprintln!("session: {} is empty/absent, starting fresh", path.display()),
            Err(e) => eprintln!("session: could not restore ({e})"),
        }
        if let Some(url) = &deferred_url {
            browser.navigate(url).context("navigating after session restore")?;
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
