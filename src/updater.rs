//! In-app updates backed by GitHub Releases.
//!
//! The app asks the GitHub API for the latest release of `GITHUB_REPO`; when
//! its tag is newer than `APP_VERSION`, the UI shows an "Update to vX" pill in
//! the footer. Clicking it downloads the `DR1XXCode-Setup.exe` asset from the
//! release and launches the installer in silent mode, which replaces the
//! running install in place.

use serde_json::Value;
use std::io::{Read, Write};
use std::path::PathBuf;
use std::time::Duration;

/// Current application version (must match assets/DR1XXCode.rc, installer and Cargo.toml).
pub const APP_VERSION: &str = "1.1.0";
pub const GITHUB_REPO: &str = "noname7771488nn-gif/DR1XXCode";
pub const REPO_PAGE: &str = "https://github.com/noname7771488nn-gif/DR1XXCode";
pub const RELEASES_PAGE: &str = "https://github.com/noname7771488nn-gif/DR1XXCode/releases";

#[derive(Clone, Debug, Default)]
pub struct UpdateInfo {
    /// Latest version without the leading "v" (e.g. "1.1.0").
    pub latest: Option<String>,
    /// Release tag (e.g. "v1.1.0").
    pub tag: String,
    /// Direct download URL of the Setup asset, when present.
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
            return UpdateInfo {
                url: Some(format!(
                    "{}/download/{}/DR1XXCode-Setup.exe",
                    RELEASES_PAGE, tag
                )),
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
    let api = format!(
        "https://api.github.com/repos/{}/releases/latest",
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
    let val: Value = match resp.json::<Value>() {
        Ok(v) => v,
        Err(e) => return fallback(Some(format!("ответ GitHub не разобран: {e}"))),
    };
    let mut tag = val
        .get("tag_name")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_string();
    if tag.is_empty() {
        info.error = Some("В последнем релизе нет тега версии.".to_string());
        return info;
    }
    let mut url: Option<String> = None;
    if let Some(assets) = val.get("assets").and_then(|v| v.as_array()) {
        // Prefer the canonical Setup asset name, otherwise any *Setup*.exe.
        for a in assets {
            let name = a.get("name").and_then(|v| v.as_str()).unwrap_or("");
            let lower = name.to_lowercase();
            if lower.ends_with(".exe") && lower.contains("setup") {
                let u = a
                    .get("browser_download_url")
                    .and_then(|v| v.as_str())
                    .map(|s| s.to_string());
                if name == "DR1XXCode-Setup.exe" {
                    url = u;
                    break;
                }
                if url.is_none() {
                    url = u;
                }
            }
        }
    }
    let mut has_override = false;
    if let Some(fake) = &override_tag {
        tag = fake.clone();
        has_override = true;
    }
    let latest = tag.trim_start_matches(['v', 'V']).to_string();
    info.newer = is_newer(&latest, APP_VERSION) || has_override;
    info.latest = Some(latest);
    info.tag = normalize_tag(&tag);
    info.url = url;
    info
}

/// Local path for the downloaded installer of a given version tag.
pub fn installer_path(tag: &str) -> PathBuf {
    let clean: String = tag
        .trim_start_matches(['v', 'V'])
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '.' || *c == '-' || *c == '_')
        .collect();
    std::env::temp_dir().join(format!("DR1XXCode-Setup-{}.exe", clean))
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
    let tmp = dest.with_extension("exe.part");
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
    std::fs::rename(&tmp, dest).map_err(|e| e.to_string())?;
    if last_pct < 100 {
        progress(100);
    }
    Ok(done)
}
