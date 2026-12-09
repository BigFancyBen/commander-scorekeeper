//! Updates from GitHub Releases. A few seconds after launch the app asks for
//! the latest release; if it is newer, the title bar shows an update button.
//! Nothing is downloaded until that button is clicked. Updating downloads the
//! release's installer, checks its SHA-256 against the one GitHub reports,
//! and runs it silently; the installer closes this copy, replaces the exe and
//! starts the new one.

use std::{
    fs,
    io::{self, Read, Write},
    path::PathBuf,
    process::Command,
    time::Duration,
};

use serde::Deserialize;
use sha2::{Digest, Sha256};

const LATEST: &str = "https://api.github.com/repos/BigFancyBen/commander-scorekeeper/releases/latest";
/// The installer asset every release carries (.github/workflows/release.yml).
const ASSET: &str = "Commander-Setup.exe";

#[derive(Debug, Clone)]
pub struct Release {
    pub version: String,
    url: String,
    /// "sha256:<hex>", when GitHub reports one.
    digest: Option<String>,
}

#[derive(Deserialize)]
struct GhRelease {
    tag_name: String,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
    assets: Vec<GhAsset>,
}

#[derive(Deserialize)]
struct GhAsset {
    name: String,
    browser_download_url: String,
    digest: Option<String>,
}

fn agent() -> ureq::Agent {
    use ureq::tls::{RootCerts, TlsConfig, TlsProvider};
    ureq::Agent::config_builder()
        .tls_config(
            TlsConfig::builder()
                // Windows' own TLS and certificate store: nothing bundled.
                .provider(TlsProvider::NativeTls)
                .root_certs(RootCerts::PlatformVerifier)
                .build(),
        )
        .timeout_global(Some(Duration::from_secs(60)))
        .user_agent("commander-updater")
        .build()
        .new_agent()
}

/// The latest release, if it is newer than this build. Debug builds and
/// COMMANDER_NO_UPDATE never update. COMMANDER_UPDATE_FEED replaces the
/// GitHub URL (for testing against a local server).
pub fn check() -> Option<Release> {
    if cfg!(debug_assertions) || std::env::var_os("COMMANDER_NO_UPDATE").is_some() {
        return None;
    }
    let feed = std::env::var("COMMANDER_UPDATE_FEED").unwrap_or_else(|_| LATEST.to_string());
    let release: GhRelease = agent()
        .get(&feed)
        .header("Accept", "application/vnd.github+json")
        .call()
        .ok()?
        .body_mut()
        .read_json()
        .ok()?;
    if release.draft || release.prerelease {
        return None;
    }
    let version = release.tag_name.trim_start_matches('v').to_string();
    if !is_newer(&version, env!("CARGO_PKG_VERSION")) {
        return None;
    }
    let asset = release.assets.into_iter().find(|a| a.name == ASSET)?;
    Some(Release { version, url: asset.browser_download_url, digest: asset.digest })
}

fn parse(v: &str) -> Option<(u64, u64, u64)> {
    let mut parts = v.split('.').map(|p| p.parse::<u64>().ok());
    Some((parts.next()??, parts.next()??, parts.next()??))
}

fn is_newer(candidate: &str, current: &str) -> bool {
    match (parse(candidate), parse(current)) {
        (Some(a), Some(b)) => a > b,
        _ => false,
    }
}

/// Downloads and verifies the installer, then starts it silently. On success
/// the caller should exit so the installer can replace the exe.
pub fn install(release: &Release) -> Result<(), String> {
    let path: PathBuf = std::env::temp_dir().join(format!("Commander-Setup-{}.exe", release.version));
    let mut response = agent()
        .get(&release.url)
        .call()
        .map_err(|e| format!("download failed: {e}"))?;
    let mut reader = response.body_mut().with_config().limit(200 * 1024 * 1024).reader();
    let mut file = fs::File::create(&path).map_err(|e| format!("could not save the installer: {e}"))?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    let mut first = Vec::new();
    loop {
        let n = reader.read(&mut buf).map_err(|e| format!("download failed: {e}"))?;
        if n == 0 {
            break;
        }
        if first.len() < 2 {
            first.extend_from_slice(&buf[..n.min(2)]);
        }
        hasher.update(&buf[..n]);
        file.write_all(&buf[..n]).map_err(|e: io::Error| format!("could not save the installer: {e}"))?;
    }
    drop(file);

    if !first.starts_with(b"MZ") {
        let _ = fs::remove_file(&path);
        return Err("the download is not an installer".into());
    }
    if let Some(expected) = release.digest.as_deref().and_then(|d| d.strip_prefix("sha256:")) {
        let actual: String = hasher.finalize().iter().map(|b| format!("{b:02x}")).collect();
        if !actual.eq_ignore_ascii_case(expected) {
            let _ = fs::remove_file(&path);
            return Err("the installer's checksum does not match the release".into());
        }
    }

    Command::new(&path)
        .args(["/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART", "/SP-"])
        .spawn()
        .map_err(|e| format!("could not start the installer: {e}"))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::is_newer;

    #[test]
    fn compares_versions_numerically() {
        assert!(is_newer("0.2.0", "0.1.9"));
        assert!(is_newer("0.10.0", "0.9.0"));
        assert!(is_newer("1.0.0", "0.99.99"));
        assert!(!is_newer("0.1.0", "0.1.0"));
        assert!(!is_newer("0.1.0", "0.2.0"));
        assert!(!is_newer("nonsense", "0.1.0"));
    }
}
