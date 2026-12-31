//! In-app updates backed by GitHub Releases.
//!
//! The app asks the GitHub API for the latest release of `GITHUB_REPO`; when
//! its tag is newer than `APP_VERSION`, the UI shows an "Update to vX" pill in
//! the footer. Clicking it downloads the release asset for the current OS:
//!
//! * Windows — `DR1XXCode-Setup.exe`, launched in silent mode (`--silent`);
//! * Linux   — `DR1XXCode-Linux-x86_64.tar.gz` (or the source installer
//!   `DR1XXCode-Linux-Installer.tar.gz`), unpacked and installed by its
//!   `install.sh --silent --update`;
//! * macOS   — `DR1XXCode-macOS-Installer.tar.gz`, unpacked and installed by
//!   its `install.sh --silent --update`.

use serde_json::Value;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Current application version (must match assets/DR1XXCode.rc, installer and Cargo.toml).
pub const APP_VERSION: &str = "1.0.0-beta";
pub const GITHUB_REPO: &str = "noname7771488nn-gif/DR1XXCode";
pub const REPO_PAGE: &str = "https://github.com/noname7771488nn-gif/DR1XXCode";
pub const RELEASES_PAGE: &str = "https://github.com/noname7771488nn-gif/DR1XXCode/releases";

#[derive(Clone, Debug, Default)]
pub struct UpdateInfo {
    /// Latest version without the leading "v" (e.g. "1.0.0-beta").
    pub latest: Option<String>,
    /// Release tag (e.g. "v1.0.0-beta").
    pub tag: String,
    /// Direct download URL of the installer asset for this OS, when present.
    pub url: Option<String>,
    /// True when the latest release is newer than `APP_VERSION`.
    pub newer: bool,
    pub error: Option<String>,
}

fn version_parts(v: &str) -> (u64, u64, u64) {
    let clean = v.trim().trim_start_matches(['v', 'V']);
    let mut nums = clean
        .split(|c: char| !c.is_ascii_digit())
        .filter(|s| !s.is_empty())
        .map(|s| s.parse::<u64>().unwrap_or(0));
    (
        nums.next().unwrap_or(0),
        nums.next().unwrap_or(0),
        nums.next().unwrap_or(0),
    )
}

/// True when `latest` is a strictly newer semantic version than `current`.
pub fn is_newer(latest: &str, current: &str) -> bool {
    version_parts(latest) > version_parts(current)
}

fn client() -> Result<reqwest::blocking::Client, String> {
    reqwest::blocking::Client::builder()
        .connect_timeout(Duration::from_secs(10))
        .timeout(Duration::from_secs(25))
        .user_agent(format!("DR1XXCode/{}", APP_VERSION))
        .build()
        .map_err(|e| e.to_string())
}

fn normalize_tag(tag: &str) -> String {
    let t = tag.trim();
    if t.starts_with('v') || t.starts_with('V') {
        t.to_string()
    } else {
        format!("v{t}")
    }
}

/// Release asset names valid for the current platform, most preferred first.
pub fn platform_assets() -> Vec<&'static str> {
    #[cfg(windows)]
    {
        vec!["DR1XXCode-Setup.exe"]
    }
    #[cfg(target_os = "macos")]
    {
        match std::env::consts::ARCH {
            "aarch64" => vec![
                "DR1XXCode-macOS-arm64.tar.gz",
                "DR1XXCode-macOS-Installer.tar.gz",
                "DR1XXCode-macOS.tar.gz",
            ],
            _ => vec![
                "DR1XXCode-macOS-x86_64.tar.gz",
                "DR1XXCode-macOS-Installer.tar.gz",
                "DR1XXCode-macOS.tar.gz",
            ],
        }
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        match std::env::consts::ARCH {
            "aarch64" => vec![
                "DR1XXCode-Linux-aarch64.tar.gz",
                "DR1XXCode-Linux-arm64.tar.gz",
                "DR1XXCode-Linux-Installer.tar.gz",
            ],
            _ => vec![
                "DR1XXCode-Linux-x86_64.tar.gz",
                "DR1XXCode-Linux-Installer.tar.gz",
                "DR1XXCode-Linux.tar.gz",
            ],
        }
    }
    #[cfg(not(any(windows, unix)))]
    {
        vec![]
    }
}

fn asset_url(a: &Value) -> Option<String> {
    a.get("browser_download_url")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string())
}

/// Pick the download URL of the installer asset that fits the current OS.
fn pick_asset(assets: &[Value]) -> Option<String> {
    let names: Vec<(&str, Option<String>)> = assets
        .iter()
        .map(|a| {
            (
                a.get("name").and_then(|v| v.as_str()).unwrap_or(""),
                asset_url(a),
            )
        })
        .collect();
    for wanted in platform_assets() {
        if let Some((_, url)) = names.iter().find(|(n, _)| *n == wanted) {
            if url.is_some() {
                return url.clone();
            }
        }
    }
    // Fuzzy fallback if the publisher renamed the asset.
    #[cfg(windows)]
    {
        let lower = |s: &str| s.to_lowercase();
        for (n, url) in &names {
            let l = lower(n);
            if l.ends_with(".exe") && l.contains("setup") {
                return url.clone();
            }
        }
    }
    #[cfg(target_os = "macos")]
    {
        for (n, url) in &names {
            let l = n.to_lowercase();
            if l.contains("macos") || l.contains("darwin") {
                return url.clone();
            }
        }
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        for (n, url) in &names {
            let l = n.to_lowercase();
            if l.contains("linux") && l.contains("installer") {
                return url.clone();
            }
        }
    }
    #[cfg(not(any(windows, unix)))]
    let _ = &names;
    None
}

/// Ask GitHub for the latest public release and decide whether it is newer.
pub fn fetch_latest() -> UpdateInfo {
    // Test hook: pretend a specific release tag is the latest (used to verify
    // the update pill without actually publishing a newer release). It also
    // works while the repository has no published releases yet.
    let override_tag = std::env::var("DR1XXCODE_UPDATE_TEST_TAG")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    let fallback = |err: Option<String>| -> UpdateInfo {
        if let Some(t) = &override_tag {
            let tag = normalize_tag(t);
            let latest = tag.trim_start_matches(['v', 'V']).to_string();
            let asset = platform_assets()
                .first()
                .copied()
                .unwrap_or("DR1XXCode-Setup.exe");
            return UpdateInfo {
                url: Some(format!("{}/download/{}/{}", RELEASES_PAGE, tag, asset)),
                latest: Some(latest),
                tag,
                newer: true,
                error: None,
            };
        }
        UpdateInfo {
            error: err,
            ..Default::default()
        }
    };
    let mut info = UpdateInfo::default();
    let client = match client() {
        Ok(c) => c,
        Err(e) => return fallback(Some(e)),
    };
    // List releases instead of `/releases/latest`: GitHub excludes prereleases
    // from the "latest" endpoint, while a beta release must still be visible
    // to the in-app update check and to the "you have the latest version" line.
    let api = format!(
        "https://api.github.com/repos/{}/releases?per_page=20",
        GITHUB_REPO
    );
    let resp = match client
        .get(&api)
        .header("Accept", "application/vnd.github+json")
        .send()
    {
        Ok(r) => r,
        Err(e) => return fallback(Some(format!("GitHub недоступен: {e}"))),
    };
    if resp.status().as_u16() == 404 {
        return fallback(Some("на GitHub ещё нет опубликованных релизов".to_string()));
    }
    let resp = match resp.error_for_status() {
        Ok(r) => r,
        Err(e) => {
            return fallback(Some(format!(
                "GitHub ответил ошибкой {}",
                e.status().map(|s| s.as_u16()).unwrap_or(0)
            )));
        }
    };
    let list: Value = match resp.json::<Value>() {
        Ok(v) => v,
        Err(e) => return fallback(Some(format!("ответ GitHub не разобран: {e}"))),
    };
    let val: Value = match list
        .as_array()
        .and_then(|arr| {
            arr.iter()
                .find(|r| !r.get("draft").and_then(Value::as_bool).unwrap_or(false))
        })
        .cloned()
    {
        Some(v) => v,
        None => return fallback(Some("на GitHub ещё нет опубликованных релизов".to_string())),
    };
    let mut tag = val
        .get("tag_name")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_string();
    if tag.is_empty() && override_tag.is_none() {
        info.error = Some("В последнем релизе нет тега версии.".to_string());
        return info;
    }
    let mut url: Option<String> = None;
    if let Some(assets) = val.get("assets").and_then(|v| v.as_array()) {
        url = pick_asset(assets);
    }
    let mut has_override = false;
    if let Some(fake) = &override_tag {
        tag = fake.clone();
        has_override = true;
    }
    if tag.is_empty() {
        tag = "0.0.0".to_string();
    }
    let latest = tag.trim_start_matches(['v', 'V']).to_string();
    info.newer = is_newer(&latest, APP_VERSION) || has_override;
    info.latest = Some(latest);
    info.tag = normalize_tag(&tag);
    info.url = url;
    info
}

fn temp_suffix() -> &'static str {
    if cfg!(windows) {
        "exe"
    } else {
        "tar.gz"
    }
}

/// Local path for the downloaded installer of a given version tag.
pub fn installer_path(tag: &str) -> PathBuf {
    let clean: String = tag
        .trim_start_matches(['v', 'V'])
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '.' || *c == '-' || *c == '_')
        .collect();
    std::env::temp_dir().join(format!("DR1XXCode-installer-{}.{}", clean, temp_suffix()))
}

/// Download the installer asset into `dest`, reporting integer progress 0..=100.
pub fn download(url: &str, dest: &PathBuf, mut progress: impl FnMut(u8)) -> Result<u64, String> {
    let client = client()?;
    let mut resp = client
        .get(url)
        .header("Accept", "application/octet-stream")
        .send()
        .map_err(|e| e.to_string())?
        .error_for_status()
        .map_err(|e| e.to_string())?;
    let total = resp.content_length().unwrap_or(0);
    if let Some(dir) = dest.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let mut tmp_os = dest.as_os_str().to_os_string();
    tmp_os.push(".part");
    let tmp = PathBuf::from(tmp_os);
    let mut file = std::fs::File::create(&tmp).map_err(|e| e.to_string())?;
    let mut buf = [0u8; 64 * 1024];
    let mut done: u64 = 0;
    let mut last_pct: i32 = -1;
    progress(0);
    loop {
        let n = resp.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        file.write_all(&buf[..n]).map_err(|e| e.to_string())?;
        done += n as u64;
        if total > 0 {
            let pct = ((done as f64 / total as f64) * 100.0).min(100.0) as i32;
            if pct != last_pct {
                last_pct = pct;
                progress(pct as u8);
            }
        }
    }
    drop(file);
    if done == 0 {
        let _ = std::fs::remove_file(&tmp);
        return Err("сервер вернул пустой файл".to_string());
    }
    let _ = std::fs::remove_file(dest);
    std::fs::rename(&tmp, dest).map_err(|e| e.to_string())?;
    if last_pct < 100 {
        progress(100);
    }
    Ok(done)
}

/// Start the downloaded installer in the background.
///
/// * Windows: `DR1XXCode-Setup.exe --silent`.
/// * Linux / macOS: unpack the `.tar.gz` installer into a temp folder and run
///   its `install.sh --silent --update` in the background (the script writes a
///   log and relaunches DR1XXCode when done).
pub fn launch_installer(archive: &Path, version: &str) -> Result<(), String> {
    #[cfg(windows)]
    {
        let _ = version;
        use std::os::windows::process::CommandExt;
        std::process::Command::new(archive)
            .arg("--silent")
            .creation_flags(0x0800_0000)
            .spawn()
            .map(|_| ())
            .map_err(|e| format!("Не удалось запустить установщик: {e}"))
    }
    #[cfg(unix)]
    {
        let clean: String = version
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || *c == '.' || *c == '-')
            .collect();
        let dir = std::env::temp_dir().join(format!("DR1XXCode-update-{}", clean));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).map_err(|e| format!("Не удалось создать папку: {e}"))?;
        let status = std::process::Command::new("tar")
            .arg("-xzf")
            .arg(archive)
            .arg("-C")
            .arg(&dir)
            .status()
            .map_err(|e| format!("Не удалось распаковать установщик (tar): {e}"))?;
        if !status.success() {
            return Err("Не удалось распаковать архив установщика.".to_string());
        }
        let script = find_install_script(&dir)
            .ok_or_else(|| "В архиве обновления нет install.sh.".to_string())?;
        let parent = script
            .parent()
            .map(|p| p.to_path_buf())
            .unwrap_or_else(|| dir.clone());
        let log_path = std::env::temp_dir().join("DR1XXCode-update.log");
        let log = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&log_path)
            .ok();
        let mut cmd = std::process::Command::new("/bin/bash");
        cmd.arg(&script)
            .arg("--silent")
            .arg("--update")
            .current_dir(&parent)
            .stdin(std::process::Stdio::null())
            .stdout(
                log.as_ref()
                    .and_then(|f| f.try_clone().ok())
                    .map(std::process::Stdio::from)
                    .unwrap_or_else(std::process::Stdio::null),
            )
            .stderr(
                log.as_ref()
                    .and_then(|f| f.try_clone().ok())
                    .map(std::process::Stdio::from)
                    .unwrap_or_else(std::process::Stdio::null),
            );
        cmd.spawn()
            .map(|_| ())
            .map_err(|e| format!("Не удалось запустить install.sh: {e}"))
    }
}

/// Locate `install.sh` inside an extracted installer archive (root or 1 level deep).
#[cfg(unix)]
fn find_install_script(dir: &Path) -> Option<PathBuf> {
    let direct = dir.join("install.sh");
    if direct.is_file() {
        return Some(direct);
    }
    let entries = std::fs::read_dir(dir).ok()?;
    for e in entries.flatten() {
        let p = e.path();
        if p.is_dir() {
            let cand = p.join("install.sh");
            if cand.is_file() {
                return Some(cand);
            }
        }
    }
    None
}
