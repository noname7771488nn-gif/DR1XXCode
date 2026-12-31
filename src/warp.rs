// Cloudflare WARP Direct tunnel: registration (X25519 + WARP API), wireproxy
// config/spawn, SOCKS5 trace verification and egress route switching.
//
// Used by both cards of the Rust app:
//   prefix "warp-direct"    -> WARP Direct     (classic: reuse a verified profile)
//   prefix "warp-direct-v2" -> WARP Direct V2  (fresh IP checked by a probe session,
//                                                never hands out an IP already used)

use crate::api::Api;
use base64::Engine as _;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

pub const WARP_REG_URL: &str = "https://api.cloudflareclient.com/v0a2158/reg";
pub const WARP_ENDPOINTS: [&str; 12] = [
    "162.159.192.1:2408",
    "162.159.195.1:2408",
    "162.159.192.1:4198",
    "162.159.192.1:1701",
    "188.114.97.1:4500",
    "162.159.192.1:4500",
    "162.159.193.1:2408",
    "188.114.96.1:2408",
    "162.159.192.1:500",
    "162.159.193.1:500",
    "162.159.193.1:4500",
    "162.159.192.1:854",
];
pub const OLD_PREFIX: &str = "warp-direct";
pub const V2_PREFIX: &str = "warp-direct-v2";
pub const OLD_PORT_BASE: u16 = 40110;
pub const V2_PORT_BASE: u16 = 40130;

pub fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

pub fn state_dir() -> PathBuf {
    if !cfg!(windows) {
        // Linux / macOS: follow the XDG base directory spec so WARP profiles,
        // the used-IP ledger and shield-mode.json live next to appearance.json.
        let base = std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
            .unwrap_or_else(|| PathBuf::from("."));
        let dir = base.join("DR1XXCode");
        let _ = fs::create_dir_all(&dir);
        return dir;
    }
    let base = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("LOCALAPPDATA").map(PathBuf::from))
        .unwrap_or_else(|| PathBuf::from("."));
    let dir = base.join("DR1XXCode");
    let legacy = base.join("olliecode-rs");
    // First launch after the rename: bring the saved WARP profile, settings
    // and used-IP ledger over from the old application-data folder.
    if !dir.exists() && legacy.is_dir() {
        let _ = fs::create_dir_all(&dir);
        if let Ok(entries) = fs::read_dir(&legacy) {
            for e in entries.flatten() {
                let src = e.path();
                if src.is_file() {
                    if let Some(name) = src.file_name() {
                        let _ = fs::copy(&src, dir.join(name));
                    }
                }
            }
        }
    }
    let _ = fs::create_dir_all(&dir);
    dir
}

#[derive(Clone, Serialize, Deserialize, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct WarpProfile {
    #[serde(default)]
    pub private_key: String,
    #[serde(default)]
    pub address: String,
    #[serde(default)]
    pub address6: String,
    #[serde(default)]
    pub peer_key: String,
    #[serde(default)]
    pub endpoint: String,
}

impl WarpProfile {
    pub fn is_complete(&self) -> bool {
        !self.private_key.is_empty()
            && !self.address.is_empty()
            && !self.peer_key.is_empty()
            && !self.endpoint.is_empty()
    }
}

#[derive(Clone, Serialize, Deserialize, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct WarpStateFile {
    #[serde(default)]
    pub profile: Option<WarpProfile>,
    #[serde(default)]
    pub registered_at: Option<String>,
    #[serde(default)]
    pub last_ok: Option<Value>,
}

impl WarpStateFile {
    pub fn load(prefix: &str) -> Self {
        let path = state_dir().join(format!("{prefix}.json"));
        fs::read_to_string(path)
            .ok()
            .and_then(|s| serde_json::from_str::<WarpStateFile>(&s).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, prefix: &str) -> Result<(), String> {
        let path = state_dir().join(format!("{prefix}.json"));
        let text = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        fs::write(path, text).map_err(|e| format!("не удалось сохранить {}: {e}", prefix))
    }
}

#[derive(Clone, Serialize, Deserialize, Debug, Default)]
pub struct TraceInfo {
    pub ip: String,
    pub loc: String,
    pub colo: String,
    pub warp: String,
}

#[derive(Clone, Serialize, Deserialize, Debug, Default)]
pub struct UsedIp {
    pub ip: String,
    pub at: u64,
    pub reason: String,
}

pub struct RunningTunnel {
    pub child: Child,
    pub port: u16,
    pub info: TraceInfo,
    pub endpoint: String,
    pub profile: WarpProfile,
}

pub fn stop_tunnel(slot: &mut Option<RunningTunnel>) {
    if let Some(mut t) = slot.take() {
        let _ = t.child.kill();
        let _ = t.child.wait();
    }
}

#[cfg(windows)]
fn hide_window(cmd: &mut Command) {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    cmd.creation_flags(CREATE_NO_WINDOW);
}

#[cfg(not(windows))]
fn hide_window(_cmd: &mut Command) {}

fn env_dir(key: &str) -> Option<PathBuf> {
    std::env::var_os(key).map(PathBuf::from)
}

pub fn find_wireproxy() -> Option<PathBuf> {
    for key in ["OLLIECODE_WIREPROXY_BIN", "DR1XXCODE_WIREPROXY_BIN"] {
        if let Ok(p) = std::env::var(key) {
            let pb = PathBuf::from(p);
            if pb.is_file() {
                return Some(pb);
            }
        }
    }
    let names: &[&str] = if cfg!(windows) {
        &["wireproxy.exe"]
    } else {
        &["wireproxy"]
    };
    let mut candidates: Vec<PathBuf> = Vec::new();
    if let Ok(local) = std::env::var("LOCALAPPDATA") {
        let local = PathBuf::from(local);
        for app in ["DR1XXCode", "olliEcode Free", "OllieEcode Free", "OpenCode Infinite Rune"] {
            for n in names {
                candidates.push(local.join("Programs").join(app).join("deps/wireproxy").join(n));
                candidates.push(local.join("Programs").join(app).join("resources/bin").join(n));
                candidates.push(local.join("Programs").join(app).join("resources/wireproxy").join(n));
                candidates.push(local.join("Programs").join(app).join("resources").join(n));
            }
        }
    }
    if let Ok(exe) = std::env::current_exe() {
        let mut dir = exe.parent().map(|p| p.to_path_buf());
        for _ in 0..6 {
            if let Some(d) = dir {
                for n in names {
                    candidates.push(d.join("deps/wireproxy").join(n));
                    candidates.push(d.join("deps").join(n));
                    candidates.push(d.join("resources/bin").join(n));
                    candidates.push(d.join("resources").join(n));
                    candidates.push(d.join(n));
                }
                // macOS bundle layout: DR1XXCode.app/Contents/MacOS/DR1XXCode
                candidates.push(d.join("Resources").join("wireproxy"));
                dir = d.parent().map(|p| p.to_path_buf());
            } else {
                break;
            }
        }
    }
    if let Ok(path) = std::env::var("PATH") {
        for d in std::env::split_paths(&path) {
            for n in names {
                candidates.push(d.join(n));
            }
        }
    }
    if !cfg!(windows) {
        for d in ["/usr/local/bin", "/opt/homebrew/bin", "/usr/bin"] {
            for n in names {
                candidates.push(PathBuf::from(d).join(n));
            }
        }
        if let Some(home) = env_dir("HOME") {
            for n in names {
                candidates.push(home.join(".local/bin").join(n));
                candidates.push(home.join(".local/opt/DR1XXCode").join(n));
            }
        }
    }
    candidates.into_iter().find(|p| p.is_file())
}

pub fn parse_trace(text: &str) -> TraceInfo {
    let mut info = TraceInfo::default();
    for line in text.lines() {
        if let Some((k, v)) = line.split_once('=') {
            let v = v.trim().to_string();
            match k.trim() {
                "ip" => info.ip = v,
                "loc" => info.loc = v,
                "colo" => info.colo = v,
                "warp" => info.warp = v,
                _ => {}
            }
        }
    }
    info
}

pub fn trace_via_socks(port: u16, timeout: Duration) -> Option<TraceInfo> {
    trace_via_socks_ex(port, timeout, true)
}

fn trace_via_socks_ex(port: u16, timeout: Duration, require_warp: bool) -> Option<TraceInfo> {
    let proxy = reqwest::Proxy::all(format!("socks5h://127.0.0.1:{port}")).ok()?;
    let client = reqwest::blocking::Client::builder()
        .no_proxy()
        .proxy(proxy)
        .timeout(timeout)
        .build()
        .ok()?;
    let text = client
        .get("https://www.cloudflare.com/cdn-cgi/trace")
        .header("User-Agent", "DR1XXCode/0.1")
        .send()
        .ok()?
        .text()
        .ok()?;
    let info = parse_trace(&text);
    if info.ip.is_empty() {
        return None;
    }
    if require_warp && (info.warp.is_empty() || info.warp == "off") {
        return None;
    }
    Some(info)
}

fn random_bytes() -> Result<[u8; 32], String> {
    let mut b = [0u8; 32];
    getrandom::getrandom(&mut b).map_err(|e| format!("нет случайных байтов: {e}"))?;
    Ok(b)
}

/// Register a new WARP device (fresh X25519 keypair). Returns the profile with
/// the registration endpoint host; the caller may replace the endpoint.
pub fn register_profile() -> Result<WarpProfile, String> {
    let secret = x25519_dalek::StaticSecret::from(random_bytes()?);
    let public = x25519_dalek::PublicKey::from(&secret);
    let private_key = base64::engine::general_purpose::STANDARD.encode(secret.to_bytes());
    let public_key = base64::engine::general_purpose::STANDARD.encode(public.as_bytes());
    let tos = chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
    let body = json!({
        "key": public_key,
        "install_id": "",
        "fcm_token": "",
        "tos": tos,
        "model": "PC",
        "serial_number": "",
        "locale": "en_US",
        "type": "Windows",
        "warp_enabled": true
    });
    let client = reqwest::blocking::Client::builder()
        .no_proxy()
        .timeout(Duration::from_secs(22))
        .build()
        .map_err(|e| e.to_string())?;
    let mut last_err = String::new();
    for attempt in 0..2 {
        let resp = client
            .post(WARP_REG_URL)
            .header("CF-Client-Version", "a-6.10-2158")
            .header("User-Agent", "okhttp/3.12.1")
            .header("Accept", "application/json")
            .header("Content-Type", "application/json")
            .body(body.to_string())
            .send();
        match resp {
            Ok(r) => {
                let status = r.status().as_u16();
                let text = r.text().unwrap_or_default();
                let data: Value = serde_json::from_str(&text).unwrap_or(Value::Null);
                if status == 429 {
                    return Err(
                        "Cloudflare временно отклоняет регистрации WARP (HTTP 429). Попробуйте позже."
                            .to_string(),
                    );
                }
                let address = data
                    .pointer("/config/interface/addresses/v4")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                let address6 = data
                    .pointer("/config/interface/addresses/v6")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                let peer_key = data
                    .pointer("/config/peers/0/public_key")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                let endpoint = data
                    .pointer("/config/peers/0/endpoint/host")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                if !(200..300).contains(&status) || address.is_empty() || peer_key.is_empty() || endpoint.is_empty() {
                    let detail = data
                        .get("error")
                        .and_then(|v| v.as_str())
                        .or_else(|| data.get("message").and_then(|v| v.as_str()))
                        .unwrap_or("");
                    return Err(format!(
                        "Cloudflare отказал в регистрации WARP (HTTP {status}){}{}",
                        if detail.is_empty() { "" } else { ": " },
                        detail
                    ));
                }
                return Ok(WarpProfile {
                    private_key,
                    address,
                    address6,
                    peer_key,
                    endpoint,
                });
            }
            Err(e) => {
                last_err = e.to_string();
                if attempt == 0 {
                    thread::sleep(Duration::from_millis(600));
                }
            }
        }
    }
    Err(format!(
        "Не удалось связаться с Cloudflare для регистрации WARP: {last_err}"
    ))
}

pub fn build_wireproxy_config(profile: &WarpProfile, endpoint: &str, port: u16) -> String {
    let addresses = if profile.address6.trim().is_empty() {
        format!("{}/32", profile.address.trim())
    } else {
        format!("{}/32, {}/128", profile.address.trim(), profile.address6.trim())
    };
    let mut out = String::new();
    out.push_str("# Generated by DR1XXCode (WARP Direct). Delete the profile json to force a new registration.\n");
    out.push_str("[Interface]\n");
    out.push_str(&format!("Address = {addresses}\n"));
    out.push_str(&format!("PrivateKey = {}\n", profile.private_key.trim()));
    out.push_str("DNS = 1.1.1.1\n");
    out.push_str("MTU = 1280\n\n");
    out.push_str("[Peer]\n");
    out.push_str(&format!("PublicKey = {}\n", profile.peer_key.trim()));
    out.push_str(&format!("Endpoint = {endpoint}\n"));
    out.push_str("AllowedIPs = 0.0.0.0/0, ::/0\n");
    out.push_str("PersistentKeepalive = 15\n\n");
    out.push_str("[Socks5]\n");
    out.push_str(&format!("BindAddress = 127.0.0.1:{port}\n"));
    out
}

fn choose_port(base: u16) -> u16 {
    for offset in 0..80u16 {
        let port = base.saturating_add(offset);
        if port == 0 || port > 65000 {
            break;
        }
        if std::net::TcpListener::bind(("127.0.0.1", port)).is_ok() {
            return port;
        }
    }
    std::net::TcpListener::bind("127.0.0.1:0")
        .ok()
        .and_then(|l| l.local_addr().ok())
        .map(|a| a.port())
        .unwrap_or(base)
}

fn endpoint_candidates(profile: &WarpProfile) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let seed = profile.endpoint.trim();
    if !seed.is_empty() {
        out.push(seed.to_string());
    }
    for ep in WARP_ENDPOINTS {
        if !out.iter().any(|e| e == ep) {
            out.push(ep.to_string());
        }
    }
    out
}

fn log_tail(path: &PathBuf) -> String {
    let text = fs::read_to_string(path).unwrap_or_default();
    let lines: Vec<&str> = text.lines().filter(|l| !l.trim().is_empty()).collect();
    let tail: Vec<&str> = lines.iter().rev().take(2).rev().copied().collect();
    let joined = tail.join(" | ");
    joined.chars().take(220).collect()
}

/// Start wireproxy for `profile`, trying the saved endpoint first and then the
/// hardened WARP endpoint pool. Returns only after Cloudflare's trace confirms
/// `warp=on` through the new local SOCKS5 listener.
pub fn start_tunnel(
    prefix: &str,
    profile: &WarpProfile,
    port_base: u16,
    cancel: &AtomicBool,
) -> Result<RunningTunnel, String> {
    let endpoints = endpoint_candidates(profile);
    start_tunnel_inner(prefix, profile, &endpoints, port_base, cancel, true)
}

fn start_tunnel_inner(
    prefix: &str,
    profile: &WarpProfile,
    endpoints: &[String],
    port_base: u16,
    cancel: &AtomicBool,
    require_warp: bool,
) -> Result<RunningTunnel, String> {
    if !profile.is_complete() {
        return Err("Профиль WireGuard неполный".to_string());
    }
    let wp = find_wireproxy().ok_or_else(|| {
        if cfg!(windows) {
            "wireproxy.exe не найден. Установите olliEcode Free / OpenCode Infinite Rune или положите wireproxy.exe в deps\\wireproxy рядом с DR1XXCode.exe".to_string()
        } else {
            "wireproxy не найден. Установите его в PATH (например, ~/.local/bin/wireproxy) или укажите DR1XXCODE_WIREPROXY_BIN".to_string()
        }
    })?;
    let dir = state_dir();
    let conf_path = dir.join(format!("{prefix}.conf"));
    let log_path = dir.join(format!("{prefix}.log"));
    let mut last_err = String::new();
    for endpoint in endpoints.iter().take(6) {
        if cancel.load(Ordering::SeqCst) {
            return Err("Отменено".to_string());
        }
        let port = choose_port(port_base);
        let conf = build_wireproxy_config(profile, endpoint, port);
        fs::write(&conf_path, conf).map_err(|e| format!("не удалось записать конфиг wireproxy: {e}"))?;
        let log = fs::File::create(&log_path).map_err(|e| format!("не удалось открыть лог: {e}"))?;
        let log_err = log.try_clone().ok();
        let mut cmd = Command::new(&wp);
        cmd.arg("-c")
            .arg(&conf_path)
            .current_dir(&dir)
            .stdin(Stdio::null())
            .stdout(Stdio::from(log));
        if let Some(e) = log_err {
            cmd.stderr(Stdio::from(e));
        } else {
            cmd.stderr(Stdio::null());
        }
        hide_window(&mut cmd);
        let mut child = match cmd.spawn() {
            Ok(c) => c,
            Err(e) => return Err(format!("wireproxy не запустился: {e}")),
        };
        let started = Instant::now();
        let deadline = started + Duration::from_secs(13);
        loop {
            if cancel.load(Ordering::SeqCst) {
                let _ = child.kill();
                let _ = child.wait();
                return Err("Отменено".to_string());
            }
            if let Ok(Some(status)) = child.try_wait() {
                let tail = log_tail(&log_path);
                last_err = format!("wireproxy завершился на {endpoint} ({status}): {tail}");
                break;
            }
            if let Some(mut info) = trace_via_socks_ex(port, Duration::from_millis(3200), require_warp) {
                if !require_warp {
                    info.warp = "wireguard".to_string();
                }
                let mut profile_ok = profile.clone();
                profile_ok.endpoint = endpoint.clone();
                return Ok(RunningTunnel {
                    child,
                    port,
                    info,
                    endpoint: endpoint.clone(),
                    profile: profile_ok,
                });
            }
            if Instant::now() >= deadline {
                let _ = child.kill();
                let _ = child.wait();
                let tail = log_tail(&log_path);
                last_err = format!(
                    "{} не подтвердил маршрут через {endpoint} (127.0.0.1:{port}){}{}",
                    if require_warp { "Cloudflare" } else { "WireGuard" },
                    if tail.is_empty() { "" } else { ": " },
                    tail
                );
                break;
            }
            thread::sleep(Duration::from_millis(250));
        }
    }
    Err(if last_err.is_empty() {
        "Не удалось поднять туннель".to_string()
    } else {
        format!("Не удалось поднять туннель: {last_err}")
    })
}

// ---------------------------------------------------------------------------
// WireGuard VPN Pool (Auto failover profiles)
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
pub struct WgProfile {
    pub name: String,
    pub profile: WarpProfile,
}

/// Directory where users drop standard wg-quick `.conf` files for Auto failover.
pub fn wireguard_dir() -> PathBuf {
    let dir = state_dir().join("wireguard");
    let _ = fs::create_dir_all(&dir);
    dir
}

fn parse_wg_conf(name: &str, text: &str) -> Option<WgProfile> {
    let mut section = String::new();
    let mut private_key = String::new();
    let mut address = String::new();
    let mut address6 = String::new();
    let mut peer_key = String::new();
    let mut endpoint = String::new();
    for raw in text.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with(';') {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            section = line[1..line.len() - 1].trim().to_lowercase();
            continue;
        }
        let Some((k, v)) = line.split_once('=') else { continue };
        let key = k.trim().to_lowercase();
        let val = v.trim().trim_matches('"').to_string();
        if section == "interface" {
            match key.as_str() {
                "privatekey" => private_key = val,
                "address" => {
                    for part in val.split(',') {
                        let p = part.trim().split('/').next().unwrap_or("").trim();
                        if p.is_empty() {
                            continue;
                        }
                        if p.contains(':') {
                            if address6.is_empty() {
                                address6 = p.to_string();
                            }
                        } else if address.is_empty() {
                            address = p.to_string();
                        }
                    }
                }
                _ => {}
            }
        } else if section == "peer" {
            match key.as_str() {
                "publickey" if peer_key.is_empty() => peer_key = val,
                "endpoint" if endpoint.is_empty() => endpoint = val,
                _ => {}
            }
        }
    }
    let profile = WarpProfile {
        private_key,
        address,
        address6,
        peer_key,
        endpoint,
    };
    if profile.is_complete() {
        Some(WgProfile {
            name: name.to_string(),
            profile,
        })
    } else {
        None
    }
}

/// Load enabled WireGuard profiles from `DR1XXCODE_WIREGUARD_CONF`
/// (file or folder) and `<state_dir>/wireguard/*.conf`.
pub fn load_wireguard_pool() -> Vec<WgProfile> {
    let mut files: Vec<PathBuf> = Vec::new();
    for key in ["DR1XXCODE_WIREGUARD_CONF", "OLLIECODE_WIREGUARD_CONF"] {
        if let Ok(p) = std::env::var(key) {
            let pb = PathBuf::from(p);
            if pb.is_file() {
                files.push(pb);
            } else if pb.is_dir() {
                if let Ok(rd) = fs::read_dir(&pb) {
                    for e in rd.flatten() {
                        let path = e.path();
                        if path.extension().and_then(|s| s.to_str()).map(|s| s.eq_ignore_ascii_case("conf")).unwrap_or(false) {
                            files.push(path);
                        }
                    }
                }
            }
        }
    }
    let dir = wireguard_dir();
    if let Ok(rd) = fs::read_dir(&dir) {
        for e in rd.flatten() {
            let path = e.path();
            if path.extension().and_then(|s| s.to_str()).map(|s| s.eq_ignore_ascii_case("conf")).unwrap_or(false) {
                files.push(path);
            }
        }
    }
    files.sort();
    files.dedup();
    let mut out: Vec<WgProfile> = Vec::new();
    for path in files {
        let name = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("wireguard")
            .to_string();
        if out.iter().any(|p| p.name == name) {
            continue;
        }
        if let Ok(text) = fs::read_to_string(&path) {
            if let Some(p) = parse_wg_conf(&name, &text) {
                out.push(p);
            }
        }
    }
    out
}

/// Start a third-party WireGuard profile through wireproxy. Unlike
/// `start_tunnel`, Cloudflare trace is not required to report `warp=on`: the
/// profile only has to produce a working exit IP different from the direct one.
pub fn start_wireguard_tunnel(
    prefix: &str,
    wg: &WgProfile,
    port_base: u16,
    cancel: &AtomicBool,
) -> Result<RunningTunnel, String> {
    let endpoints = vec![wg.profile.endpoint.clone()];
    start_tunnel_inner(prefix, &wg.profile, &endpoints, port_base, cancel, false)
}

// ---------------------------------------------------------------------------
// Used IPs (WARP Direct V2)
// ---------------------------------------------------------------------------

pub fn used_file() -> PathBuf {
    state_dir().join("warp-direct-v2-used.json")
}

pub fn load_used() -> Vec<UsedIp> {
    fs::read_to_string(used_file())
        .ok()
        .and_then(|s| serde_json::from_str::<Vec<UsedIp>>(&s).ok())
        .unwrap_or_default()
}

pub fn save_used(list: &[UsedIp]) -> Vec<UsedIp> {
    if let Ok(text) = serde_json::to_string_pretty(list) {
        let _ = fs::write(used_file(), text);
    }
    list.to_vec()
}

pub fn add_used(list: &mut Vec<UsedIp>, ip: &str, reason: &str) -> Vec<UsedIp> {
    if ip.is_empty() {
        return list.clone();
    }
    if !list.iter().any(|u| u.ip == ip) {
        list.push(UsedIp {
            ip: ip.to_string(),
            at: now_ms(),
            reason: reason.to_string(),
        });
    }
    save_used(list)
}

// ---------------------------------------------------------------------------
// Free-limit detection + probe session
// ---------------------------------------------------------------------------

pub fn is_limit_error(err: &Value) -> bool {
    if err.is_null() {
        return false;
    }
    let ty = err.get("type").and_then(|v| v.as_str()).unwrap_or("");
    if ty == "provider.free-limit" {
        return true;
    }
    if ty.ends_with("-limit") && ty != "provider.context-limit" {
        return true;
    }
    if err.get("status").and_then(|v| v.as_u64()) == Some(429) {
        return true;
    }
    let text = format!(
        "{} {}",
        err.get("message").and_then(|v| v.as_str()).unwrap_or(""),
        err.pointer("/response/body").and_then(|v| v.as_str()).unwrap_or("")
    )
    .to_lowercase();
    [
        "freeusagelimiterror",
        "free usage limit",
        "usage limit",
        "rate limit",
        "too many requests",
        "limit reached",
        "freebuff_limit",
    ]
    .iter()
    .any(|k| text.contains(k))
}

pub fn error_message(err: &Value) -> String {
    if let Some(m) = err.get("message").and_then(|v| v.as_str()) {
        if !m.trim().is_empty() {
            return m.trim().chars().take(240).collect();
        }
    }
    let raw = err.to_string();
    raw.chars().take(200).collect()
}

pub fn limit_message_ids(messages: &[Value]) -> Vec<String> {
    let mut out = Vec::new();
    for m in messages {
        let ty = m.get("type").and_then(|v| v.as_str()).unwrap_or("");
        let id = m.get("id").and_then(|v| v.as_str()).unwrap_or("").to_string();
        if id.is_empty() {
            continue;
        }
        if ty == "idle" {
            if m.get("outcome").and_then(|v| v.as_str()) == Some("failed") {
                if let Some(err) = m.get("error") {
                    if is_limit_error(err) {
                        out.push(id);
                    }
                }
            }
        } else if ty == "assistant" && m.get("finish").and_then(|v| v.as_str()) == Some("error") {
            if let Some(err) = m.get("error") {
                if is_limit_error(err) {
                    out.push(id);
                }
            }
        }
    }
    out
}

pub enum ProbeOutcome {
    Clean,
    Limited(String),
    Inconclusive(String),
}

/// Pick the free model to verify a fresh IP with: the active chat's model when
/// it is itself a free model, otherwise the built-in OpenCode free model.
pub fn probe_model(session_model: Option<&Value>) -> Value {
    if let Some(m) = session_model {
        let id = m.get("id").and_then(|v| v.as_str()).unwrap_or("");
        let provider = m.get("providerID").and_then(|v| v.as_str()).unwrap_or("");
        if !id.is_empty() && !provider.is_empty() && id.to_lowercase().contains("free") {
            return m.clone();
        }
    }
    json!({ "id": "deepseek-v4.1-flash-free", "providerID": "opencode", "variant": "max" })
}

/// Check a fresh WARP IP like Rune does: open a tiny temporary "IP probe"
/// session on the free model, send a one-word prompt, and look at the outcome.
/// A free-limit/429 answer means the IP is already spent.
pub fn probe_free_ip(
    api: &Api,
    model: &Value,
    directory: &str,
    cancel: &AtomicBool,
) -> ProbeOutcome {
    let body = json!({
        "title": "IP probe",
        "model": model,
        "location": { "directory": directory }
    });
    let created = match api.create_session(body) {
        Ok(v) => v,
        Err(e) => return ProbeOutcome::Inconclusive(format!("не удалось создать probe-сессию: {e}")),
    };
    let sid = created
        .get("id")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    if sid.is_empty() {
        return ProbeOutcome::Inconclusive("движок не вернул id probe-сессии".to_string());
    }
    let started = now_ms();
    let outcome = (|| {
        if let Err(e) = api.prompt(&sid, "Reply with exactly the word: pong") {
            return ProbeOutcome::Inconclusive(format!("probe prompt: {e}"));
        }
        let deadline = Instant::now() + Duration::from_secs(55);
        loop {
            if cancel.load(Ordering::SeqCst) {
                return ProbeOutcome::Inconclusive("Отменено".to_string());
            }
            if let Ok(msgs) = api.messages(&sid) {
                for m in msgs.iter().rev() {
                    let created_ms = m
                        .pointer("/time/created")
                        .and_then(|v| v.as_u64())
                        .unwrap_or(0);
                    if created_ms > 0 && created_ms + 1500 < started {
                        continue;
                    }
                    let ty = m.get("type").and_then(|v| v.as_str()).unwrap_or("");
                    if ty == "idle" {
                        match m.get("outcome").and_then(|v| v.as_str()) {
                            Some("succeeded") => return ProbeOutcome::Clean,
                            Some("failed") => {
                                let err = m.get("error").cloned().unwrap_or(Value::Null);
                                let msg = error_message(&err);
                                return if is_limit_error(&err) {
                                    ProbeOutcome::Limited(msg)
                                } else {
                                    ProbeOutcome::Inconclusive(msg)
                                };
                            }
                            Some("interrupted") => {
                                return ProbeOutcome::Inconclusive("probe прерван".to_string())
                            }
                            _ => {}
                        }
                    } else if ty == "assistant"
                        && m.get("finish").and_then(|v| v.as_str()) == Some("error")
                    {
                        if let Some(err) = m.get("error") {
                            if !err.is_null() {
                                let msg = error_message(err);
                                return if is_limit_error(err) {
                                    ProbeOutcome::Limited(msg)
                                } else {
                                    ProbeOutcome::Inconclusive(msg)
                                };
                            }
                        }
                    }
                }
            }
            if Instant::now() >= deadline {
                return ProbeOutcome::Inconclusive("таймаут проверки IP".to_string());
            }
            thread::sleep(Duration::from_millis(700));
        }
    })();
    let _ = api.delete_session(&sid);
    outcome
}

// ---------------------------------------------------------------------------
// Egress route (engine traffic -> our local SOCKS5 listener)
// ---------------------------------------------------------------------------

pub fn apply_route(api: &Api, port: u16) -> Result<(), String> {
    let backup_file = state_dir().join("route-backup.json");
    if !backup_file.exists() {
        if let Ok(eg) = api.egress_get() {
            if let Some(cfg) = eg.get("config") {
                let backup = json!({
                    "warpProxyUrl": cfg.get("warpProxyUrl").cloned().unwrap_or(json!("socks5h://127.0.0.1:40000")),
                    "activeMethod": cfg.get("activeMethod").cloned().unwrap_or(json!("direct")),
                    "mode": cfg.get("mode").cloned().unwrap_or(json!("auto")),
                    "enabled": cfg.get("enabled").cloned().unwrap_or(json!(true)),
                    "autoRotateOnLimit": cfg.get("autoRotateOnLimit").cloned().unwrap_or(json!(false)),
                    "autoResumeOnRotate": cfg.get("autoResumeOnRotate").cloned().unwrap_or(json!(false)),
                });
                let _ = fs::write(&backup_file, serde_json::to_string_pretty(&backup).unwrap_or_default());
            }
        }
    }
    api.egress_config(json!({
        "enabled": true,
        "mode": "auto",
        "activeMethod": "cloudflare-warp",
        "warpProxyUrl": format!("socks5h://127.0.0.1:{port}"),
        "autoRotateOnLimit": false
    }))?;
    Ok(())
}

pub fn restore_route(api: &Api) -> Result<(), String> {
    let backup_file = state_dir().join("route-backup.json");
    let backup: Option<Value> = fs::read_to_string(&backup_file)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok());
    // Never touch the engine egress unless we actually changed it earlier.
    // Without this guard a failed attempt or closing the app would reset the
    // user's existing route (for example the classic add-on WARP tunnel).
    let Some(patch) = backup else {
        return Ok(());
    };
    api.egress_config(patch)?;
    let _ = fs::remove_file(backup_file);
    Ok(())
}

pub fn write_last_ok(state: &mut WarpStateFile, tunnel: &RunningTunnel) {
    state.profile = Some(tunnel.profile.clone());
    if state.registered_at.is_none() {
        state.registered_at = Some(chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true));
    }
    state.last_ok = Some(json!({
        "ip": tunnel.info.ip,
        "loc": tunnel.info.loc,
        "colo": tunnel.info.colo,
        "warp": tunnel.info.warp,
        "endpoint": tunnel.endpoint,
        "at": now_ms()
    }));
}

/// Keep log files from growing without bound while debugging.
pub fn trim_log(prefix: &str) {
    let path = state_dir().join(format!("{prefix}.log"));
    if let Ok(meta) = fs::metadata(&path) {
        if meta.len() > 1_500_000 {
            let _ = fs::File::create(&path).and_then(|mut f| f.write_all(b""));
        }
    }
}
