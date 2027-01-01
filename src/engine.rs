// Engine discovery: attach to a running local engine when its service is
// alive, otherwise spawn our own `opencode-cli serve` on a free port.

use crate::api::Api;
use serde_json::Value;
use std::fs;
use std::io::{BufRead, BufReader};
use std::net::TcpListener;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

pub struct Engine {
    pub api: Api,
    pub base: String,
    pub owned: bool,
    pub exe: Option<PathBuf>,
    child: Option<Child>,
}

impl Engine {
    /// Process id of the engine child we spawned (None for attached engines).
    pub fn pid(&self) -> Option<u32> {
        self.child.as_ref().map(|c| c.id())
    }

    /// True when the owned engine process has already exited.
    pub fn has_exited(&mut self) -> bool {
        match self.child.as_mut() {
            Some(c) => matches!(c.try_wait(), Ok(Some(_))),
            None => false,
        }
    }
}

impl Drop for Engine {
    fn drop(&mut self) {
        if self.owned {
            if let Some(mut c) = self.child.take() {
                let _ = c.kill();
                let _ = c.wait();
            }
        }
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

fn service_files() -> Vec<PathBuf> {
    let mut files = Vec::new();
    if let Some(roaming) = env_dir("APPDATA") {
        for name in [
            "ai.olliecode.desktop.dev",
            "ai.olliecode.desktop",
            "ai.olliecode.desktop.beta",
        ] {
            files.push(roaming.join(name).join("opencode").join("service-local.json"));
        }
    }
    if let Some(state) = env_dir("XDG_STATE_HOME") {
        files.push(state.join("opencode").join("service-local.json"));
    }
    if let Some(cfg) = env_dir("XDG_CONFIG_HOME") {
        files.push(cfg.join("opencode").join("service-local.json"));
    }
    if let Some(home) = env_dir("USERPROFILE").or_else(|| env_dir("HOME")) {
        files.push(home.join(".opencode").join("service-local.json"));
        files.push(
            home.join(".local")
                .join("state")
                .join("opencode")
                .join("service-local.json"),
        );
        files.push(home.join(".config").join("opencode").join("service-local.json"));
    }
    files
}

fn read_service_file(file: &PathBuf) -> Option<(String, String)> {
    let raw = fs::read_to_string(file).ok()?;
    let v: Value = serde_json::from_str(&raw).ok()?;
    let url = v.get("url")?.as_str()?.trim().trim_end_matches('/').to_string();
    let password = v.get("password")?.as_str()?.to_string();
    if url.is_empty() || password.is_empty() {
        return None;
    }
    Some((url, password))
}

/// Try to attach to an already running engine (Electron app or our previous run).
fn attach() -> Option<Engine> {
    let env_url = std::env::var("DR1XXCODE_ENGINE_URL")
        .or_else(|_| std::env::var("OLLIECODE_RS_ENGINE_URL"));
    if let Ok(url) = env_url {
        let pw = std::env::var("DR1XXCODE_ENGINE_PASSWORD")
            .or_else(|_| std::env::var("OLLIECODE_RS_ENGINE_PASSWORD"))
            .unwrap_or_default();
        if !pw.is_empty() {
            let api = Api::new(&url, &pw);
            if api.ping() {
                return Some(Engine {
                    api,
                    base: url,
                    owned: false,
                    exe: None,
                    child: None,
                });
            }
        }
    }
    for file in service_files() {
        if let Some((url, pw)) = read_service_file(&file) {
            let api = Api::new(&url, &pw);
            if api.ping() {
                return Some(Engine {
                    api,
                    base: url,
                    owned: false,
                    exe: None,
                    child: None,
                });
            }
        }
    }
    None
}

fn engine_names() -> &'static [&'static str] {
    if cfg!(windows) {
        &["opencode-cli.exe", "opencode.exe"]
    } else {
        // Linux / macOS builds of the OpenCode CLI are shipped as `opencode`
        // (or a custom `opencode-cli` / `opencode-cli-<platform>` binary).
        &["opencode-cli", "opencode", "opencode-cli-linux-x64", "opencode-linux-x64"]
    }
}

fn find_in_roots(rel: &str) -> Option<PathBuf> {
    let mut roots: Vec<PathBuf> = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        let mut dir = exe.parent().map(|p| p.to_path_buf());
        for _ in 0..5 {
            if let Some(d) = dir.clone() {
                roots.push(d.clone());
                dir = d.parent().map(|p| p.to_path_buf());
            } else {
                break;
            }
        }
        // macOS app bundle: DR1XXCode.app/Contents/MacOS/DR1XXCode —
        // the bundled engine/wireproxy live in Contents/Resources, not
        // inside Contents/MacOS itself.
        if let Some(mac) = exe.parent() {
            if mac.file_name().and_then(|s| s.to_str()) == Some("MacOS") {
                roots.push(mac.to_path_buf());
                if let Some(contents) = mac.parent() {
                    roots.push(contents.join("Resources"));
                }
            }
        }
    }
    if let Some(local) = env_dir("LOCALAPPDATA") {
        for name in [
            "DR1XXCode",
            "olliEcode Free",
            "OllieEcode Free",
            "OpenCode Infinite Rune",
        ] {
            roots.push(local.join("Programs").join(name));
        }
    }
    if !cfg!(windows) {
        if let Some(home) = env_dir("HOME") {
            roots.push(home.join(".local/opt/DR1XXCode"));
            roots.push(home.join(".local/bin"));
            roots.push(home.join(".opencode/bin"));
            roots.push(home.join(".bun/bin"));
            roots.push(home.join(".npm-global/bin"));
        }
        for d in [
            "/usr/local/bin",
            "/opt/homebrew/bin",
            "/usr/bin",
            "/opt/DR1XXCode",
        ] {
            roots.push(PathBuf::from(d));
        }
    }
    for r in roots {
        let cand = r.join(rel);
        if cand.is_file() {
            return Some(cand);
        }
    }
    None
}

fn find_engine_exe() -> Option<PathBuf> {
    for key in [
        "DR1XXCODE_ENGINE_EXE",
        "DR1XXCODE_CLI",
        "OLLIECODE_RS_ENGINE_EXE",
        "OLLIECODE_CLI",
        "OPENCODE_CLI",
    ] {
        if let Ok(p) = std::env::var(key) {
            let pb = PathBuf::from(p);
            if pb.is_file() {
                return Some(pb);
            }
        }
    }
    let names = engine_names();
    for name in names {
        for rel in [
            format!("desktop-pkg/resources/{name}"),
            format!("resources/{name}"),
            format!("resources/bin/{name}"),
            name.to_string(),
        ] {
            if let Some(p) = find_in_roots(&rel) {
                return Some(p);
            }
        }
    }
    // PATH
    if let Ok(path) = std::env::var("PATH") {
        for dir in std::env::split_paths(&path) {
            for name in names {
                let cand = dir.join(name);
                if cand.is_file() {
                    return Some(cand);
                }
            }
        }
    }
    None
}

fn free_port() -> u16 {
    TcpListener::bind("127.0.0.1:0")
        .ok()
        .and_then(|l| l.local_addr().ok())
        .map(|a| a.port())
        .unwrap_or(4096)
}

pub fn connect_or_spawn() -> Result<Engine, String> {
    if let Some(e) = attach() {
        return Ok(e);
    }
    spawn_engine()
}

pub fn spawn_engine() -> Result<Engine, String> {
    let exe = find_engine_exe().ok_or_else(|| {
        if cfg!(windows) {
            "Не найден opencode-cli.exe — движок OpenCode. Положите opencode-cli.exe рядом с DR1XXCode.exe или установите olliEcode Free.".to_string()
        } else {
            "Не найден движок OpenCode (opencode / opencode-cli). Установите OpenCode CLI в PATH или укажите путь в DR1XXCODE_ENGINE_EXE.".to_string()
        }
    })?;
    let port = free_port();
    let mut cmd = Command::new(&exe);
    cmd.args([
        "serve",
        "--hostname",
        "127.0.0.1",
        "--port",
        &port.to_string(),
        "--print-logs",
    ])
    .stdin(Stdio::null())
    .stdout(Stdio::piped())
    .stderr(Stdio::null());
    hide_window(&mut cmd);
    let mut child = cmd
        .spawn()
        .map_err(|e| format!("Не удалось запустить движок {}: {e}", exe.display()))?;
    let stdout = child
        .stdout
        .take()
        .ok_or_else(|| "У движка нет stdout".to_string())?;
    let (tx, rx) = mpsc::channel::<String>();
    thread::spawn(move || {
        let reader = BufReader::new(stdout);
        for line in reader.lines().map_while(Result::ok) {
            if let Some(idx) = line.find("server password") {
                let pw = line[idx + "server password".len()..].trim().to_string();
                let _ = tx.send(pw);
            }
        }
    });
    let start = Instant::now();
    let password = loop {
        match rx.recv_timeout(Duration::from_millis(80)) {
            Ok(pw) => break pw,
            Err(mpsc::RecvTimeoutError::Timeout) => {
                if let Ok(Some(status)) = child.try_wait() {
                    return Err(format!("Движок завершился при запуске ({status})"));
                }
                if start.elapsed() > Duration::from_secs(30) {
                    let _ = child.kill();
                    return Err("Движок не сообщил пароль за 30 секунд".to_string());
                }
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => {
                return Err("Движок закрыл stdout до сообщения пароля".to_string());
            }
        }
    };
    let base = format!("http://127.0.0.1:{port}");
    let api = Api::new(&base, &password);
    let wait_start = Instant::now();
    loop {
        if api.ping() {
            return Ok(Engine {
                api,
                base,
                owned: true,
                exe: Some(exe),
                child: Some(child),
            });
        }
        if let Ok(Some(status)) = child.try_wait() {
            return Err(format!("Движок завершился при запуске ({status})"));
        }
        if wait_start.elapsed() > Duration::from_secs(30) {
            let _ = child.kill();
            return Err("Движок не ответил на /api/info за 30 секунд".to_string());
        }
        thread::sleep(Duration::from_millis(150));
    }
}
