//! Auto-download of Chrome-for-Testing so Quark works with no browser installed.
//!
//! Quark drives a Chromium-family engine rather than bundling one. To keep the
//! "download and run" promise, when no system browser is found we fetch a
//! pinned Chrome-for-Testing build into a per-user cache and reuse it forever
//! after. This is the same engine our live tests run against.

use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use crate::{LaunchError, Result};

const VERSIONS_JSON: &str =
    "https://googlechromelabs.github.io/chrome-for-testing/last-known-good-versions-with-downloads.json";

/// The Chrome-for-Testing platform key for the host, or `None` if unsupported.
fn platform() -> Option<&'static str> {
    match (std::env::consts::OS, std::env::consts::ARCH) {
        ("linux", "x86_64") => Some("linux64"),
        ("linux", "aarch64") => Some("linux-arm64"),
        ("macos", "aarch64") => Some("mac-arm64"),
        ("macos", "x86_64") => Some("mac-x64"),
        ("windows", "x86_64") => Some("win64"),
        ("windows", "x86") => Some("win32"),
        _ => None,
    }
}

/// The chrome binary's path inside an extracted `chrome-<platform>/` folder.
fn binary_rel(platform: &str) -> PathBuf {
    match platform {
        "win64" | "win32" => PathBuf::from(format!("chrome-{platform}")).join("chrome.exe"),
        "mac-arm64" | "mac-x64" => PathBuf::from(format!("chrome-{platform}"))
            .join("Google Chrome for Testing.app")
            .join("Contents")
            .join("MacOS")
            .join("Google Chrome for Testing"),
        _ => PathBuf::from(format!("chrome-{platform}")).join("chrome"),
    }
}

/// Where downloaded builds are cached: `$QUARK_BROWSERS_DIR/chrome` when set,
/// else `~/.quark-browsers/chrome`.
fn cache_root() -> PathBuf {
    if let Some(dir) = std::env::var_os("QUARK_BROWSERS_DIR") {
        return PathBuf::from(dir).join("chrome");
    }
    let home = std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    home.join(".quark-browsers").join("chrome")
}

/// Return a cached Chrome binary if one was already downloaded.
pub fn cached() -> Option<PathBuf> {
    let plat = platform()?;
    let root = cache_root();
    let entries = std::fs::read_dir(&root).ok()?;
    for e in entries.flatten() {
        let bin = e.path().join(binary_rel(plat));
        if bin.is_file() {
            return Some(bin);
        }
    }
    None
}

/// Ensure a usable browser exists: prefer a system install, then the cache,
/// then download Chrome-for-Testing. `progress` receives human status lines.
pub fn ensure(progress: impl Fn(&str)) -> Result<PathBuf> {
    if let Some(p) = crate::find_browser() {
        return Ok(p);
    }
    if let Some(p) = cached() {
        return Ok(p);
    }
    download(progress)
}

/// Download the pinned Stable Chrome-for-Testing for this platform into the
/// cache and return the binary path.
pub fn download(progress: impl Fn(&str)) -> Result<PathBuf> {
    let plat = platform().ok_or_else(|| {
        LaunchError::Fetch(format!(
            "no Chrome-for-Testing build for {}/{}",
            std::env::consts::OS,
            std::env::consts::ARCH
        ))
    })?;

    progress("Resolving the latest Chrome-for-Testing build…");
    let meta: serde_json::Value = ureq::get(VERSIONS_JSON)
        .call()
        .map_err(|e| LaunchError::Fetch(format!("versions request failed: {e}")))?
        .into_json()
        .map_err(|e| LaunchError::Fetch(format!("versions JSON parse failed: {e}")))?;

    let stable = &meta["channels"]["Stable"];
    let version = stable["version"].as_str().unwrap_or("unknown").to_string();
    let url = stable["downloads"]["chrome"]
        .as_array()
        .and_then(|arr| {
            arr.iter()
                .find(|d| d["platform"].as_str() == Some(plat))
                .and_then(|d| d["url"].as_str())
        })
        .ok_or_else(|| LaunchError::Fetch(format!("no chrome download for platform {plat}")))?
        .to_string();

    let dest = cache_root().join(format!("{version}-{plat}"));
    let bin = dest.join(binary_rel(plat));
    if bin.is_file() {
        return Ok(bin);
    }
    std::fs::create_dir_all(&dest)?;

    progress(&format!(
        "Downloading Chrome {version} ({plat}) — this is a one-time ~150 MB fetch…"
    ));
    let zip_path = dest.join("chrome.zip");
    download_to_file(&url, &zip_path, &progress)?;

    progress("Extracting…");
    extract_zip(&zip_path, &dest)?;
    let _ = std::fs::remove_file(&zip_path);

    #[cfg(unix)]
    make_executable(&bin)?;

    if !bin.is_file() {
        return Err(LaunchError::Fetch(format!(
            "download completed but the binary is missing at {}",
            bin.display()
        )));
    }
    progress(&format!("Chrome ready at {}", bin.display()));
    Ok(bin)
}

fn download_to_file(url: &str, path: &Path, progress: &impl Fn(&str)) -> Result<()> {
    let resp = ureq::get(url)
        .call()
        .map_err(|e| LaunchError::Fetch(format!("download request failed: {e}")))?;
    let total: u64 = resp
        .header("Content-Length")
        .and_then(|s| s.parse().ok())
        .unwrap_or(0);

    let mut reader = resp.into_reader();
    let mut file = std::io::BufWriter::new(std::fs::File::create(path)?);
    let mut buf = [0u8; 64 * 1024];
    let mut done: u64 = 0;
    let mut last_pct = 0u64;
    loop {
        let n = reader
            .read(&mut buf)
            .map_err(|e| LaunchError::Fetch(format!("download read failed: {e}")))?;
        if n == 0 {
            break;
        }
        file.write_all(&buf[..n])?;
        done += n as u64;
        if let Some(pct) = (done * 100).checked_div(total) {
            if pct >= last_pct + 10 {
                last_pct = pct;
                progress(&format!("  … {pct}%"));
            }
        }
    }
    file.flush()?;
    Ok(())
}

fn extract_zip(zip_path: &Path, dest: &Path) -> Result<()> {
    let file = std::fs::File::open(zip_path)?;
    let mut archive =
        zip::ZipArchive::new(file).map_err(|e| LaunchError::Fetch(format!("bad zip: {e}")))?;
    for i in 0..archive.len() {
        let mut entry = archive
            .by_index(i)
            .map_err(|e| LaunchError::Fetch(format!("zip entry {i}: {e}")))?;
        let Some(rel) = entry.enclosed_name() else {
            continue; // skip unsafe paths (zip-slip guard)
        };
        let out = dest.join(rel);
        if entry.is_dir() {
            std::fs::create_dir_all(&out)?;
            continue;
        }
        if let Some(parent) = out.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let mut w = std::io::BufWriter::new(std::fs::File::create(&out)?);
        std::io::copy(&mut entry, &mut w)
            .map_err(|e| LaunchError::Fetch(format!("extract {i}: {e}")))?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            if let Some(mode) = entry.unix_mode() {
                let _ = std::fs::set_permissions(&out, std::fs::Permissions::from_mode(mode));
            }
        }
    }
    Ok(())
}

#[cfg(unix)]
fn make_executable(bin: &Path) -> Result<()> {
    use std::os::unix::fs::PermissionsExt;
    let mut perms = std::fs::metadata(bin)?.permissions();
    perms.set_mode(perms.mode() | 0o755);
    std::fs::set_permissions(bin, perms)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn host_platform_is_supported() {
        // The CI/dev hosts Quark targets must all map to a CfT platform.
        assert!(platform().is_some(), "unsupported host platform");
    }

    #[test]
    fn binary_paths_match_cft_layout() {
        assert_eq!(
            binary_rel("linux64"),
            PathBuf::from("chrome-linux64/chrome")
        );
        assert_eq!(
            binary_rel("win64"),
            PathBuf::from("chrome-win64/chrome.exe")
        );
        assert!(binary_rel("mac-arm64")
            .to_string_lossy()
            .ends_with("Google Chrome for Testing.app/Contents/MacOS/Google Chrome for Testing"));
    }

    #[test]
    fn cache_root_honours_env_override() {
        // Serialised implicitly by cargo per-test process env; restore after.
        let prev = std::env::var_os("QUARK_BROWSERS_DIR");
        std::env::set_var("QUARK_BROWSERS_DIR", "/tmp/quark-x");
        assert_eq!(cache_root(), PathBuf::from("/tmp/quark-x/chrome"));
        match prev {
            Some(v) => std::env::set_var("QUARK_BROWSERS_DIR", v),
            None => std::env::remove_var("QUARK_BROWSERS_DIR"),
        }
    }
}
