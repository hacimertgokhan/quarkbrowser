//! `quark install` / `quark uninstall` — register Quark as a desktop app so it
//! opens like any other application (from the menu / Launchpad), not a script.

use std::path::PathBuf;

use anyhow::{bail, Context, Result};

const ICON_SVG: &str = include_str!("../assets/quark-icon.svg");

fn home() -> Result<PathBuf> {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .context("HOME is not set")
}

fn exe() -> Result<PathBuf> {
    std::env::current_exe().context("cannot locate the quark executable")
}

/// Install Quark as a desktop application for the current user.
pub fn install() -> Result<()> {
    match std::env::consts::OS {
        "linux" => install_linux(),
        "macos" => install_macos(),
        other => {
            println!(
                "Desktop registration isn't automated on {other}. Quark is already runnable: \
                 just run `quark` (no arguments) to open the browser."
            );
            Ok(())
        }
    }
}

/// Remove the desktop registration created by [`install`].
pub fn uninstall() -> Result<()> {
    match std::env::consts::OS {
        "linux" => {
            let h = home()?;
            remove(h.join(".local/share/applications/quark-browser.desktop"));
            remove(h.join(".local/share/icons/hicolor/scalable/apps/quark-browser.svg"));
            println!("Removed Quark from the applications menu.");
            Ok(())
        }
        "macos" => {
            remove(home()?.join("Applications/Quark Browser.app"));
            println!("Removed Quark Browser.app.");
            Ok(())
        }
        other => {
            println!("Nothing to remove on {other}.");
            Ok(())
        }
    }
}

fn remove(p: PathBuf) {
    if p.is_dir() {
        let _ = std::fs::remove_dir_all(&p);
    } else {
        let _ = std::fs::remove_file(&p);
    }
}

fn install_linux() -> Result<()> {
    let h = home()?;
    let exe = exe()?;

    let icon_dir = h.join(".local/share/icons/hicolor/scalable/apps");
    std::fs::create_dir_all(&icon_dir)?;
    let icon_path = icon_dir.join("quark-browser.svg");
    std::fs::write(&icon_path, ICON_SVG)?;

    let apps_dir = h.join(".local/share/applications");
    std::fs::create_dir_all(&apps_dir)?;
    let desktop = apps_dir.join("quark-browser.desktop");
    let contents = format!(
        "[Desktop Entry]\n\
         Type=Application\n\
         Name=Quark Browser\n\
         GenericName=Anti-detect Browser\n\
         Comment=A hardened, consistent-identity browser\n\
         Exec={} app\n\
         Icon=quark-browser\n\
         Terminal=false\n\
         Categories=Network;WebBrowser;\n\
         Keywords=browser;privacy;anti-detect;quark;\n\
         StartupNotify=true\n",
        exe.display()
    );
    std::fs::write(&desktop, contents)?;

    // Best-effort: refresh the menu database so it shows up immediately.
    let _ = std::process::Command::new("update-desktop-database")
        .arg(&apps_dir)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status();

    println!("Installed Quark Browser into your applications menu.");
    println!("  launcher : {}", desktop.display());
    println!("  icon     : {}", icon_path.display());
    println!(
        "Open it from your app menu, or run `quark` in a terminal. Remove with `quark uninstall`."
    );
    Ok(())
}

fn install_macos() -> Result<()> {
    let h = home()?;
    let exe = exe()?;
    let app = h.join("Applications/Quark Browser.app");
    let macos = app.join("Contents/MacOS");
    let resources = app.join("Contents/Resources");
    std::fs::create_dir_all(&macos)?;
    std::fs::create_dir_all(&resources)?;

    // A tiny launcher script that runs the real binary in app mode.
    let launcher = macos.join("Quark Browser");
    std::fs::write(
        &launcher,
        format!("#!/bin/sh\nexec \"{}\" app\n", exe.display()),
    )?;
    make_executable(&launcher)?;

    std::fs::write(resources.join("quark-icon.svg"), ICON_SVG)?;

    let plist = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
        <!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n\
        <plist version=\"1.0\"><dict>\n\
        <key>CFBundleName</key><string>Quark Browser</string>\n\
        <key>CFBundleDisplayName</key><string>Quark Browser</string>\n\
        <key>CFBundleIdentifier</key><string>com.hacimertgokhan.quarkbrowser</string>\n\
        <key>CFBundleExecutable</key><string>Quark Browser</string>\n\
        <key>CFBundlePackageType</key><string>APPL</string>\n\
        <key>CFBundleVersion</key><string>1.0</string>\n\
        </dict></plist>\n";
    std::fs::write(app.join("Contents/Info.plist"), plist)?;

    if !macos.join("Quark Browser").is_file() {
        bail!("failed to create the app bundle at {}", app.display());
    }
    println!("Installed {}", app.display());
    println!("Open it from Finder / Launchpad, or run `quark`. Remove with `quark uninstall`.");
    Ok(())
}

#[cfg(unix)]
fn make_executable(p: &std::path::Path) -> Result<()> {
    use std::os::unix::fs::PermissionsExt;
    let mut perm = std::fs::metadata(p)?.permissions();
    perm.set_mode(0o755);
    std::fs::set_permissions(p, perm)?;
    Ok(())
}
#[cfg(not(unix))]
fn make_executable(_p: &std::path::Path) -> Result<()> {
    Ok(())
}
