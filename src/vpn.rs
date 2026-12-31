// X-VPN and NoDramaVPN drivers for the Shield Mode cards.
//
// Ported from the ollie-shield-protocol add-on:
//   * X-VPN   - the UWP app is driven through UI Automation by an embedded
//               PowerShell bridge (`ollie-xvpn-bridge.ps1 -Action Status|Restart
//               -Protocol TCP`). The bridge returns one JSON line.
//   * NoDrama - NoDramaVPN runs elevated, so an elevated helper
//               (`ollie-drama-bridge.ps1 -Action Setup|Serve`) listens on
//               127.0.0.1:47658 and is guarded by a per-user token in
//               %LOCALAPPDATA%\ollie-shield\drama.token. It is started through
//               the scheduled task `OllieEcodeDramaBridge` when it is asleep.
//
// The technical file / task / token names are kept identical to the add-on so
// an already installed NoDramaVPN helper keeps working.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

pub const XVPN_PROTOCOL: &str = "TCP";
pub const DRAMA_PORT: u16 = 47658;
pub const DRAMA_TASK_NAME: &str = "OllieEcodeDramaBridge";
pub const DRAMA_APP_EXE: &str = r"C:\Program Files (x86)\NoDramaVPN\NoDramaVPN.exe";

pub const MODE_XVPN: &str = "xvpn";
pub const MODE_NODRAMA: &str = "nodrama";
pub const MODE_WARP: &str = "warp";
pub const MODE_WARP_V2: &str = "warp_v2";
pub const MODE_AUTO: &str = "auto";
pub const MODE_OFF: &str = "off";

const XVPN_SCRIPT: &str = include_str!("bridges/ollie-xvpn-bridge.ps1");
const DRAMA_SCRIPT: &str = include_str!("bridges/ollie-drama-bridge.ps1");

// ---------------------------------------------------------------------------
// Paths and persisted Shield Mode preference
// ---------------------------------------------------------------------------

fn local_app_data() -> PathBuf {
    std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
}

/// `%LOCALAPPDATA%\DR1XXCode\shield` - our copies of the bridge scripts.
pub fn shield_dir() -> PathBuf {
    local_app_data().join("DR1XXCode").join("shield")
}

/// `%LOCALAPPDATA%\ollie-shield\drama.token` - written by the elevated helper
/// (same location as the add-on, so an existing helper installation is reused).
pub fn drama_token_path() -> PathBuf {
    local_app_data().join("ollie-shield").join("drama.token")
}

pub fn shield_prefs_file() -> PathBuf {
    crate::warp::state_dir().join("shield-mode.json")
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ShieldPrefs {
    #[serde(default = "default_mode")]
    pub mode: String,
}

fn default_mode() -> String {
    MODE_WARP_V2.to_string()
}

impl Default for ShieldPrefs {
    fn default() -> Self {
        Self {
            mode: default_mode(),
        }
    }
}

impl ShieldPrefs {
    pub fn normalized(mut self) -> Self {
        if !matches!(
            self.mode.as_str(),
            MODE_XVPN | MODE_NODRAMA | MODE_WARP | MODE_WARP_V2 | MODE_AUTO | MODE_OFF
        ) {
            self.mode = default_mode();
        }
        self
    }
}

pub fn load_shield_prefs() -> ShieldPrefs {
    fs::read_to_string(shield_prefs_file())
        .ok()
        .and_then(|s| serde_json::from_str::<ShieldPrefs>(&s).ok())
        .unwrap_or_default()
        .normalized()
}

pub fn save_shield_prefs(prefs: &ShieldPrefs) -> Result<(), String> {
    let p = prefs.clone().normalized();
    let text = serde_json::to_string_pretty(&p).map_err(|e| e.to_string())?;
    fs::write(shield_prefs_file(), text).map_err(|e| format!("не удалось сохранить режим: {e}"))
}

// ---------------------------------------------------------------------------
// Process helpers
// ---------------------------------------------------------------------------

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

struct ProcOut {
    success: bool,
    code: Option<i32>,
    stdout: String,
    stderr: String,
    timed_out: bool,
    spawn_error: Option<String>,
}

fn run_proc(program: &str, args: &[String], timeout: Duration) -> ProcOut {
    let mut cmd = Command::new(program);
    cmd.args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => {
            return ProcOut {
                success: false,
                code: None,
                stdout: String::new(),
                stderr: String::new(),
                timed_out: false,
                spawn_error: Some(e.to_string()),
            }
        }
    };
    let mut out_pipe = child.stdout.take();
    let mut err_pipe = child.stderr.take();
    let (otx, orx) = mpsc::channel::<Vec<u8>>();
    let (etx, erx) = mpsc::channel::<Vec<u8>>();
    // Reader threads: on timeout we stop waiting for them (a grandchild may
    // keep the pipe open), so they are deliberately detached.
    thread::spawn(move || {
        let mut buf = Vec::new();
        if let Some(p) = out_pipe.as_mut() {
            let _ = p.read_to_end(&mut buf);
        }
        let _ = otx.send(buf);
    });
    thread::spawn(move || {
        let mut buf = Vec::new();
        if let Some(p) = err_pipe.as_mut() {
            let _ = p.read_to_end(&mut buf);
        }
        let _ = etx.send(buf);
    });
    let start = Instant::now();
    let mut timed_out = false;
    let mut code: Option<i32> = None;
    let mut success = false;
    loop {
        match child.try_wait() {
            Ok(Some(st)) => {
                success = st.success();
                code = st.code();
                break;
            }
            Ok(None) => {
                if start.elapsed() >= timeout {
                    timed_out = true;
                    let _ = child.kill();
                    let _ = child.wait();
                    break;
                }
                thread::sleep(Duration::from_millis(60));
            }
            Err(_) => {
                let _ = child.kill();
                break;
            }
        }
    }
    let wait = if timed_out {
        Duration::from_millis(150)
    } else {
        Duration::from_secs(3)
    };
    let stdout = String::from_utf8_lossy(&orx.recv_timeout(wait).unwrap_or_default()).to_string();
    let stderr = String::from_utf8_lossy(&erx.recv_timeout(wait).unwrap_or_default()).to_string();
    ProcOut {
        success,
        code,
        stdout,
        stderr,
        timed_out,
        spawn_error: None,
    }
}

fn powershell_exe() -> String {
    for cand in [
        r"C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe",
        r"C:\Windows\SysWOW64\WindowsPowerShell\v1.0\powershell.exe",
    ] {
        if Path::new(cand).exists() {
            return cand.to_string();
        }
    }
    "powershell.exe".to_string()
}

fn write_if_changed(path: &Path, text: &str) -> std::io::Result<()> {
    if let Ok(cur) = fs::read_to_string(path) {
        if cur == text {
            return Ok(());
        }
    }
    fs::write(path, text)
}

/// Materialises the embedded bridge scripts in `%LOCALAPPDATA%\DR1XXCode\shield`.
pub fn ensure_scripts() -> Result<(PathBuf, PathBuf), String> {
    let dir = shield_dir();
    fs::create_dir_all(&dir).map_err(|e| format!("папка shield: {e}"))?;
    let xvpn = dir.join("ollie-xvpn-bridge.ps1");
    write_if_changed(&xvpn, XVPN_SCRIPT).map_err(|e| format!("мост X-VPN: {e}"))?;
    let drama = dir.join("ollie-drama-bridge.ps1");
    write_if_changed(&drama, DRAMA_SCRIPT).map_err(|e| format!("мост NoDramaVPN: {e}"))?;
    Ok((xvpn, drama))
}

fn parse_json_object(text: &str) -> Option<Value> {
    for line in text.lines().rev() {
        let l = line.trim();
        if l.starts_with('{') && l.ends_with('}') {
            if let Ok(v) = serde_json::from_str::<Value>(l) {
                if v.is_object() {
                    return Some(v);
                }
            }
        }
    }
    let s = text.trim();
    let start = s.find('{')?;
    let end = s.rfind('}')?;
    if start < end {
        serde_json::from_str::<Value>(&s[start..=end]).ok()
    } else {
        None
    }
}

fn jbool(v: &Value, key: &str) -> bool {
    v.get(key).and_then(|x| x.as_bool()).unwrap_or(false)
}

fn jstr(v: &Value, key: &str) -> Option<String> {
    v.get(key)
        .and_then(|x| x.as_str())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

fn jsteps(v: &Value) -> Vec<String> {
    v.get("steps")
        .and_then(|x| x.as_array())
        .map(|a| {
            a.iter()
                .map(|s| {
                    s.as_str()
                        .map(|x| x.to_string())
                        .unwrap_or_else(|| s.to_string())
                })
                .filter(|s| !s.trim().is_empty())
                .collect()
        })
        .unwrap_or_default()
}

// ---------------------------------------------------------------------------
// X-VPN
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, Default)]
pub struct XvpnStatus {
    pub checked: bool,
    pub ok: bool,
    pub installed: bool,
    pub running: bool,
    pub connected: bool,
    pub protocol: Option<String>,
    pub location: Option<String>,
    pub changed: bool,
    pub started: bool,
    pub hidden: bool,
    pub error: Option<String>,
    pub steps: Vec<String>,
}

fn xvpn_run(action: &str, timeout: Duration) -> XvpnStatus {
    let mut st = XvpnStatus {
        checked: true,
        ..Default::default()
    };
    let script = match ensure_scripts() {
        Ok((x, _)) => x,
        Err(e) => {
            st.error = Some(e);
            return st;
        }
    };
    let mut args: Vec<String> = vec![
        "-NoProfile".into(),
        "-ExecutionPolicy".into(),
        "Bypass".into(),
        "-File".into(),
        script.display().to_string(),
        "-Action".into(),
        action.into(),
    ];
    if action == "Restart" {
        args.push("-Protocol".into());
        args.push(XVPN_PROTOCOL.into());
    }
    let res = run_proc(&powershell_exe(), &args, timeout);
    let parsed = parse_json_object(&res.stdout).or_else(|| parse_json_object(&res.stderr));
    let fallback_err = if res.timed_out {
        format!("мост X-VPN не ответил за {} с", timeout.as_secs())
    } else if let Some(e) = &res.spawn_error {
        format!("не удалось запустить PowerShell: {e}")
    } else {
        let s = res.stderr.trim();
        let o = res.stdout.trim();
        if !s.is_empty() {
            s.to_string()
        } else if !o.is_empty() {
            o.to_string()
        } else {
            "мост X-VPN не вернул результат.".to_string()
        }
    };
    match parsed {
        Some(p) => {
            st.ok = jbool(&p, "ok");
            st.installed = jbool(&p, "installed");
            st.running = jbool(&p, "running");
            st.connected = jbool(&p, "connected");
            st.protocol = jstr(&p, "protocol");
            st.location = jstr(&p, "location");
            st.changed = jbool(&p, "changed");
            st.started = jbool(&p, "started");
            st.hidden = jbool(&p, "hidden");
            st.steps = jsteps(&p);
            st.error = jstr(&p, "error");
            if !st.ok && st.error.is_none() {
                st.error = Some(fallback_err);
            }
        }
        None => {
            st.error = Some(fallback_err);
        }
    }
    st
}

pub fn xvpn_status() -> XvpnStatus {
    xvpn_run("Status", Duration::from_secs(25))
}

pub fn xvpn_restart() -> XvpnStatus {
    xvpn_run("Restart", Duration::from_secs(210))
}

// ---------------------------------------------------------------------------
// NoDramaVPN
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, Default)]
pub struct DramaStatus {
    pub checked: bool,
    pub ok: bool,
    pub installed: bool,
    pub running: bool,
    pub connected: bool,
    pub connecting: bool,
    pub bridge_ready: bool,
    pub needs_setup: bool,
    pub protocol: Option<String>,
    pub location: Option<String>,
    pub server_name: Option<String>,
    pub changed: bool,
    pub started: bool,
    pub error: Option<String>,
    pub steps: Vec<String>,
}

pub fn drama_installed() -> bool {
    Path::new(DRAMA_APP_EXE).exists()
}

pub fn read_drama_token() -> Option<String> {
    let t = fs::read_to_string(drama_token_path()).ok()?;
    let t = t.trim().to_string();
    if t.is_empty() {
        None
    } else {
        Some(t)
    }
}

struct DramaResp {
    data: Option<Value>,
    code: Option<&'static str>,
    error: Option<String>,
}

fn drama_request(action: &str, timeout: Duration) -> DramaResp {
    let Some(token) = read_drama_token() else {
        return DramaResp {
            data: None,
            code: Some("token-missing"),
            error: Some("NoDramaVPN helper is not installed".to_string()),
        };
    };
    let addr: SocketAddr = ([127, 0, 0, 1], DRAMA_PORT).into();
    let connect_timeout = timeout.min(Duration::from_millis(1800));
    let mut stream = match TcpStream::connect_timeout(&addr, connect_timeout) {
        Ok(s) => s,
        Err(e) => {
            return DramaResp {
                data: None,
                code: Some("unreachable"),
                error: Some(e.to_string()),
            }
        }
    };
    let _ = stream.set_read_timeout(Some(timeout));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(6)));
    let req = serde_json::json!({ "action": action, "token": token });
    let line = format!("{}\n", req);
    if let Err(e) = stream.write_all(line.as_bytes()) {
        return DramaResp {
            data: None,
            code: Some("write-failed"),
            error: Some(e.to_string()),
        };
    }
    let _ = stream.flush();
    let mut reader = BufReader::new(stream);
    let mut buf = String::new();
    match reader.read_line(&mut buf) {
        Ok(0) => DramaResp {
            data: None,
            code: Some("closed"),
            error: Some("closed".to_string()),
        },
        Ok(_) => match serde_json::from_str::<Value>(buf.trim()) {
            Ok(v) if v.is_object() => DramaResp {
                data: Some(v),
                code: None,
                error: None,
            },
            _ => DramaResp {
                data: None,
                code: Some("bad-response"),
                error: Some("bad response".to_string()),
            },
        },
        Err(e) => {
            let timed_out = matches!(
                e.kind(),
                std::io::ErrorKind::TimedOut | std::io::ErrorKind::WouldBlock
            );
            DramaResp {
                data: None,
                code: Some(if timed_out { "timeout" } else { "unreachable" }),
                error: Some(if timed_out {
                    "timeout".to_string()
                } else {
                    e.to_string()
                }),
            }
        }
    }
}

fn drama_ping(timeout_ms: u64) -> bool {
    let r = drama_request("ping", Duration::from_millis(timeout_ms));
    r.data
        .as_ref()
        .map(|v| jbool(v, "ok"))
        .unwrap_or(false)
}

enum EnsureRes {
    Ready { started: bool },
    NeedsSetup(&'static str),
}

fn drama_ensure_bridge() -> EnsureRes {
    if drama_ping(1500) {
        return EnsureRes::Ready { started: false };
    }
    // No token means the elevated helper was never installed for this user:
    // only an explicit Setup (one UAC prompt) can create it.
    if read_drama_token().is_none() {
        return EnsureRes::NeedsSetup("not-installed");
    }
    // The helper is installed but asleep (idle timeout / reboot): the scheduled
    // task starts it elevated without any prompt.
    let res = run_proc(
        "schtasks.exe",
        &[
            "/Run".into(),
            "/TN".into(),
            DRAMA_TASK_NAME.into(),
        ],
        Duration::from_secs(12),
    );
    if !res.success {
        return EnsureRes::NeedsSetup("task-missing");
    }
    let deadline = Instant::now() + Duration::from_secs(90);
    while Instant::now() < deadline {
        thread::sleep(Duration::from_millis(500));
        if drama_ping(1500) {
            return EnsureRes::Ready { started: true };
        }
    }
    EnsureRes::NeedsSetup("not-answering")
}

pub fn drama_status() -> DramaStatus {
    let mut st = DramaStatus {
        checked: true,
        ok: true,
        installed: drama_installed(),
        ..Default::default()
    };
    match drama_ensure_bridge() {
        EnsureRes::NeedsSetup(_) => {
            // Installed app but helper not ready: needs a one-time Setup (or
            // the helper is starting). The UI shows "Нужна настройка".
            st.bridge_ready = false;
            st.needs_setup = true;
            return st;
        }
        EnsureRes::Ready { started } => {
            st.started = started;
        }
    }
    let resp = drama_request("status", Duration::from_secs(10));
    match resp.data {
        Some(d) => {
            st.ok = d.get("ok").and_then(|v| v.as_bool()) != Some(false);
            st.installed = d.get("installed").and_then(|v| v.as_bool()) != Some(false);
            st.running = jbool(&d, "running");
            st.connected = jbool(&d, "connected");
            st.connecting = jbool(&d, "connecting");
            st.protocol = jstr(&d, "protocol");
            st.location = jstr(&d, "location");
            st.server_name = jstr(&d, "serverName");
            st.bridge_ready = true;
            st.needs_setup = false;
            st.changed = jbool(&d, "changed");
            st.started = st.started || jbool(&d, "started");
            st.steps = jsteps(&d);
            st.error = jstr(&d, "error").or_else(|| {
                if st.ok {
                    None
                } else {
                    Some("NoDramaVPN did not answer.".to_string())
                }
            });
        }
        None => {
            let timed_out = resp.code == Some("timeout");
            st.ok = false;
            st.bridge_ready = timed_out;
            st.needs_setup = !timed_out;
            st.error = if timed_out {
                None
            } else {
                resp.error.clone()
            };
        }
    }
    st
}

fn map_drama_action(action_label: &str, data: &Value) -> DramaStatus {
    let mut st = DramaStatus {
        checked: true,
        ok: jbool(data, "ok"),
        installed: data.get("installed").and_then(|v| v.as_bool()) != Some(false),
        running: jbool(data, "running"),
        connected: jbool(data, "connected"),
        connecting: jbool(data, "connecting"),
        protocol: jstr(data, "protocol"),
        location: jstr(data, "location"),
        server_name: jstr(data, "serverName"),
        bridge_ready: true,
        changed: jbool(data, "changed"),
        started: jbool(data, "started"),
        steps: jsteps(data),
        ..Default::default()
    };
    st.error = jstr(data, "error").or_else(|| {
        if st.ok {
            None
        } else {
            Some(format!("NoDramaVPN: {action_label} не выполнен."))
        }
    });
    st
}

/// Runs `connect` (timeout 280 s) or `disconnect` (timeout 120 s).
pub fn drama_action(action: &str) -> DramaStatus {
    let action_label = if action == "connect" {
        "Connect"
    } else {
        "Disconnect"
    };
    let mut st = DramaStatus {
        checked: true,
        installed: drama_installed(),
        ..Default::default()
    };
    if !st.installed {
        st.error = Some("NoDramaVPN не установлен.".to_string());
        return st;
    }
    match drama_ensure_bridge() {
        EnsureRes::NeedsSetup(_) => {
            st.needs_setup = true;
            st.bridge_ready = false;
            st.error = Some(
                "Помощник NoDramaVPN ещё не настроен. Нажмите «Настроить» один раз.".to_string(),
            );
            return st;
        }
        EnsureRes::Ready { .. } => {}
    }
    let timeout = if action == "connect" {
        Duration::from_secs(280)
    } else {
        Duration::from_secs(120)
    };
    let resp = drama_request(action, timeout);
    match resp.data {
        Some(d) => {
            let mut out = map_drama_action(action_label, &d);
            out.installed = st.installed;
            out.checked = true;
            out.bridge_ready = true;
            out
        }
        None => {
            let timed_out = resp.code == Some("timeout");
            st.ok = false;
            st.bridge_ready = timed_out;
            st.needs_setup = matches!(resp.code, Some("token-missing") | Some("unreachable"));
            st.error = Some(if timed_out {
                "NoDramaVPN слишком долго не отвечает. Проверьте его окно и попробуйте снова."
                    .to_string()
            } else {
                "Помощник NoDramaVPN не ответил. Нажмите «Настроить», чтобы перезапустить его."
                    .to_string()
            });
            st
        }
    }
}

pub fn drama_connect() -> DramaStatus {
    drama_action("connect")
}

pub fn drama_disconnect() -> DramaStatus {
    drama_action("disconnect")
}

/// One-time elevated setup: Windows shows a UAC prompt to register and start
/// the helper. Resolves when the loopback server answers (or the prompt was
/// cancelled / timed out).
pub fn drama_setup() -> Result<(), String> {
    if let EnsureRes::Ready { .. } = drama_ensure_bridge() {
        return Ok(());
    }
    let (_x, script) = ensure_scripts()?;
    let ps = powershell_exe();
    let ps_lit = ps.replace('\'', "''");
    let script_lit = script.display().to_string().replace('\'', "''");
    // Start-Process -Verb RunAs shows the UAC prompt; -Wait waits for the
    // elevated Setup to finish; exit code 1223 = the user cancelled UAC.
    let cmd = format!(
        "try {{ $p = Start-Process -FilePath '{ps_lit}' -Verb RunAs -Wait -PassThru -WindowStyle Hidden -ArgumentList @('-NoProfile','-ExecutionPolicy','Bypass','-File','{script_lit}','-Action','Setup'); exit $p.ExitCode }} catch {{ exit 1223 }}"
    );
    let out = run_proc(
        &ps,
        &[
            "-NoProfile".into(),
            "-ExecutionPolicy".into(),
            "Bypass".into(),
            "-Command".into(),
            cmd,
        ],
        Duration::from_secs(130),
    );
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        if drama_ping(1500) {
            return Ok(());
        }
        if Instant::now() >= deadline {
            break;
        }
        thread::sleep(Duration::from_millis(500));
    }
    if out.code == Some(1223) {
        return Err("Запрос администратора отклонён.".to_string());
    }
    let detail = {
        let s = out.stderr.trim();
        if !s.is_empty() {
            s.to_string()
        } else {
            out.stdout.trim().to_string()
        }
    };
    Err(if detail.is_empty() {
        "Помощник NoDramaVPN не запустился.".to_string()
    } else {
        detail.chars().take(300).collect()
    })
}
