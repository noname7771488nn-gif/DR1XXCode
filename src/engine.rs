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
    if let Some(home) = env_dir("USERPROFILE").or_else(|| env_dir("HOME")) {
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
    for rel in [
        "desktop-pkg/resources/opencode-cli.exe",
        "resources/opencode-cli.exe",
        "opencode-cli.exe",
        "opencode-cli.exe", // next to the app exe
    ] {
        if let Some(p) = find_in_roots(rel) {
            return Some(p);
        }
    }
    // PATH
    if let Ok(path) = std::env::var("PATH") {
        for dir in std::env::split_paths(&path) {
            let cand = dir.join("opencode-cli.exe");
            if cand.is_file() {
                return Some(cand);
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
        "Не найден opencode-cli.exe — движок OpenCode. Положите opencode-cli.exe рядом с DR1XXCode.exe или установите olliEcode Free.".to_string()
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
