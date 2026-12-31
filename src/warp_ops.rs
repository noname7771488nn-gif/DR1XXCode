// High-level WARP Direct / WARP Direct V2 operations used by the Rust UI.
//
// Two independent cards with their own profiles, wireproxy ports, state files
// and cancellation flags:
//   prefix "warp-direct"    -> WARP Direct     (classic, reuses a verified profile)
//   prefix "warp-direct-v2" -> WARP Direct V2  (fresh IP every time, probe-session
//                                               check, persisted used-IP list that
//                                               is never handed out again)

use crate::api::Api;
use crate::warp::{
    add_used, apply_route, load_used, now_ms, probe_free_ip, register_profile, restore_route,
    start_tunnel, stop_tunnel, UsedIp, WarpStateFile,
};
use crate::warp::{ProbeOutcome, RunningTunnel};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::fs;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

pub const OLD_PREFIX: &str = "warp-direct";
pub const V2_PREFIX: &str = "warp-direct-v2";
pub const OLD_PORT_BASE: u16 = 40110;
pub const V2_PORT_BASE: u16 = 40130;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CurrentInfo {
    pub ip: String,
    pub loc: String,
    pub colo: String,
    pub warp: String,
    pub endpoint: String,
    pub port: u16,
    pub at: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct V2Settings {
    #[serde(default = "default_attempts")]
    pub attempts: u32,
    #[serde(default)]
    pub rotate_forever: bool,
    #[serde(default = "default_true")]
    pub probe: bool,
    #[serde(default = "default_true")]
    pub auto_resume: bool,
    #[serde(default = "default_true")]
    pub auto_on_limit: bool,
}

fn default_attempts() -> u32 {
    15
}
fn default_true() -> bool {
    true
}

impl Default for V2Settings {
    fn default() -> Self {
        Self {
            attempts: 15,
            rotate_forever: false,
            probe: true,
            auto_resume: true,
            auto_on_limit: true,
        }
    }
}

impl V2Settings {
    pub fn normalized(mut self) -> Self {
        self.attempts = self.attempts.clamp(1, 50);
        self
    }
}

pub fn settings_file() -> std::path::PathBuf {
    crate::warp::state_dir().join("warp-direct-v2-settings.json")
}
pub fn history_file() -> std::path::PathBuf {
    crate::warp::state_dir().join("warp-direct-v2-history.json")
}
pub fn used_file() -> std::path::PathBuf {
    crate::warp::state_dir().join("warp-direct-v2-used.json")
}

pub fn load_settings() -> V2Settings {
    fs::read_to_string(settings_file())
        .ok()
        .and_then(|s| serde_json::from_str::<V2Settings>(&s).ok())
        .unwrap_or_default()
        .normalized()
}

pub fn save_settings(settings: &V2Settings) -> Result<(), String> {
    let s = settings.clone().normalized();
    let text = serde_json::to_string_pretty(&s).map_err(|e| e.to_string())?;
    fs::write(settings_file(), text).map_err(|e| format!("не удалось сохранить настройки V2: {e}"))
}

pub fn forget_used() -> Result<(), String> {
    match fs::remove_file(used_file()) {
        Ok(_) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(format!("не удалось очистить список IP: {e}")),
    }
}

pub fn load_history() -> Vec<serde_json::Value> {
    fs::read_to_string(history_file())
        .ok()
        .and_then(|s| serde_json::from_str::<Vec<serde_json::Value>>(&s).ok())
        .unwrap_or_default()
}

fn record_history(ip: &str, ok: bool, attempt: u32, note: &str) {
    let mut list = load_history();
    list.insert(
        0,
        json!({
            "at": now_ms(),
            "ip": ip,
            "ok": ok,
            "attempt": attempt,
            "note": note.chars().take(220).collect::<String>(),
        }),
    );
    list.truncate(60);
    if let Ok(text) = serde_json::to_string_pretty(&list) {
        let _ = fs::write(history_file(), text);
    }
}

pub struct CardRuntime {
    pub prefix: String,
    pub port_base: u16,
    pub slot: Mutex<Option<RunningTunnel>>,
    pub busy: AtomicBool,
    pub progress: Mutex<String>,
    pub cancel: AtomicBool,
    pub last_error: Mutex<Option<String>>,
    pub current: Mutex<Option<CurrentInfo>>,
}

impl CardRuntime {
    pub fn new(prefix: &str, port_base: u16) -> Arc<Self> {
        Arc::new(Self {
            prefix: prefix.to_string(),
            port_base,
            slot: Mutex::new(None),
            busy: AtomicBool::new(false),
            progress: Mutex::new(String::new()),
            cancel: AtomicBool::new(false),
            last_error: Mutex::new(None),
            current: Mutex::new(None),
        })
    }

    pub fn set_progress(&self, text: &str) {
        *self.progress.lock().unwrap_or_else(|e| e.into_inner()) = text.to_string();
    }

    pub fn progress(&self) -> String {
        self.progress
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    pub fn busy(&self) -> bool {
        self.busy.load(Ordering::SeqCst)
    }

    pub fn stop_current(&self) -> bool {
        let mut slot = self.slot.lock().unwrap_or_else(|e| e.into_inner());
        let had = slot.is_some();
        stop_tunnel(&mut slot);
        *self.current.lock().unwrap_or_else(|e| e.into_inner()) = None;
        had
    }
}

#[derive(Clone, Debug, Default)]
pub struct V2Status {
    pub settings: V2Settings,
    pub used: Vec<UsedIp>,
    pub history: Vec<serde_json::Value>,
    pub used_file: String,
    pub state_dir: String,
}

#[derive(Clone, Debug, Default)]
pub struct CardStatus {
    pub prefix: String,
    pub title: String,
    pub busy: bool,
    pub progress: String,
    pub connected: bool,
    pub error: Option<String>,
    pub registered_at: Option<String>,
    pub has_profile: bool,
    pub last_ok: Option<serde_json::Value>,
    pub current: Option<CurrentInfo>,
    pub v2: Option<V2Status>,
}

fn info_from_tunnel(t: &RunningTunnel) -> CurrentInfo {
    CurrentInfo {
        ip: t.info.ip.clone(),
        loc: t.info.loc.clone(),
        colo: t.info.colo.clone(),
        warp: t.info.warp.clone(),
        endpoint: t.endpoint.clone(),
        port: t.port,
        at: now_ms(),
    }
}

pub fn status_of(rt: &Arc<CardRuntime>, title: &str, with_v2: bool) -> CardStatus {
    let mut connected = false;
    {
        let mut slot = rt.slot.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(t) = slot.as_mut() {
            match t.child.try_wait() {
                Ok(Some(_)) => {
                    *slot = None;
                }
                _ => connected = true,
            }
        }
    }
    if !connected {
        *rt.current.lock().unwrap_or_else(|e| e.into_inner()) = None;
    }
    let state = WarpStateFile::load(&rt.prefix);
    let current = rt
        .current
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone();
    let error = rt
        .last_error
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone();
    let v2 = if with_v2 {
        let dir = crate::warp::state_dir();
        Some(V2Status {
            settings: load_settings(),
            used: load_used(),
            history: load_history(),
            used_file: used_file().display().to_string(),
            state_dir: dir.display().to_string(),
        })
    } else {
        None
    };
    CardStatus {
        prefix: rt.prefix.clone(),
        title: title.to_string(),
        busy: rt.busy(),
        progress: rt.progress(),
        connected,
        error,
        registered_at: state.registered_at.clone(),
        has_profile: state
            .profile
            .as_ref()
            .map(|p| p.is_complete())
            .unwrap_or(false),
        last_ok: state.last_ok.clone(),
        current,
        v2,
    }
}

fn sleep_cancel(cancel: &AtomicBool, ms: u64) {
    let steps = (ms / 50).max(1);
    for _ in 0..steps {
        if cancel.load(Ordering::SeqCst) {
            return;
        }
        thread::sleep(Duration::from_millis(50));
    }
}

fn kill_running(tunnel: &mut RunningTunnel) {
    let _ = tunnel.child.kill();
    let _ = tunnel.child.wait();
}

fn now_rfc3339() -> String {
    chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true)
}

fn error_restore(rt: &CardRuntime, error: String, progress: &dyn Fn(&str)) -> String {
    rt.last_error
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .replace(error.clone());
    progress(&error);
    error
}

fn clear_error(rt: &CardRuntime) {
    *rt.last_error.lock().unwrap_or_else(|e| e.into_inner()) = None;
}

/// WARP Direct (classic): reuse the saved profile unless `new_profile` is true.
/// Returns only after Cloudflare trace confirms the tunnel; applies the engine egress route.
pub fn old_connect<F: Fn(&str)>(
    rt: &Arc<CardRuntime>,
    api: &Api,
    new_profile: bool,
    progress: F,
) -> Result<CurrentInfo, String> {
    rt.cancel.store(false, Ordering::SeqCst);
    rt.busy.store(true, Ordering::SeqCst);
    clear_error(rt);
    let result = (|| -> Result<CurrentInfo, String> {
        let mut state = WarpStateFile::load(&rt.prefix);
        let has = state
            .profile
            .as_ref()
            .map(|p| p.is_complete())
            .unwrap_or(false);
        let (profile, fresh) = if new_profile || !has {
            if new_profile {
                progress("Новая регистрация WARP...");
            } else {
                progress("Профиля ещё нет — новая регистрация WARP...");
            }
            (register_profile()?, true)
        } else {
            progress("Подключение по сохранённому профилю WARP...");
            (state.profile.clone().unwrap(), false)
        };
        if rt.cancel.load(Ordering::SeqCst) {
            return Err("Отменено".to_string());
        }
        let had = rt.stop_current();
        if had {
            let _ = restore_route(api);
        }
        progress("Запуск wireproxy и проверка Cloudflare trace...");
        let mut tunnel = match start_tunnel(&rt.prefix, &profile, rt.port_base, &rt.cancel) {
            Ok(t) => t,
            Err(e) => {
                let _ = restore_route(api);
                return Err(e);
            }
        };
        let info = CurrentInfo {
            at: now_ms(),
            ..info_from_tunnel(&tunnel)
        };
        if let Err(e) = apply_route(api, tunnel.port) {
            kill_running(&mut tunnel);
            let _ = restore_route(api);
            return Err(format!("не удалось применить маршрут движка: {e}"));
        }
        state.profile = Some(tunnel.profile.clone());
        if fresh || state.registered_at.is_none() {
            state.registered_at = Some(now_rfc3339());
        }
        state.last_ok = Some(json!({
            "ip": info.ip,
            "loc": info.loc,
            "colo": info.colo,
            "warp": info.warp,
            "endpoint": info.endpoint,
            "port": info.port,
            "at": info.at,
        }));
        if let Err(e) = state.save(&rt.prefix) {
            // The tunnel is up; keep it but report the state problem.
            progress(&format!("Туннель работает, но состояние не сохранено: {e}"));
        }
        {
            let mut slot = rt.slot.lock().unwrap_or_else(|e| e.into_inner());
            *slot = Some(tunnel);
        }
        *rt.current.lock().unwrap_or_else(|e| e.into_inner()) = Some(info.clone());
        progress(&format!(
            "WARP Direct подключён: {} · {} · {}",
            info.ip, info.loc, info.warp
        ));
        Ok(info)
    })();
    rt.busy.store(false, Ordering::SeqCst);
    match result {
        Ok(info) => Ok(info),
        Err(e) => {
            if rt.slot.lock().unwrap_or_else(|x| x.into_inner()).is_none() {
                let _ = restore_route(api);
            }
            if e == "Отменено" {
                progress("WARP Direct: отменено");
                Err(e)
            } else {
                Err(error_restore(rt, format!("WARP Direct: {e}"), &progress))
            }
        }
    }
}

/// WARP Direct V2 rotation. Always registers a fresh WARP device; the exit IP
/// must not be in the persisted used-IP list and (with `probe`) must answer a
/// tiny probe prompt on a temporary "IP probe" session without a free-limit error.
/// On success applies the egress route and optionally resumes `resume_sid`.
#[allow(clippy::too_many_arguments)]
pub fn v2_rotate<F: Fn(&str)>(
    rt: &Arc<CardRuntime>,
    api: &Api,
    settings: &V2Settings,
    probe_model: serde_json::Value,
    directory: String,
    resume_sid: Option<String>,
    resume: bool,
    progress: F,
) -> Result<CurrentInfo, String> {
    rt.cancel.store(false, Ordering::SeqCst);
    rt.busy.store(true, Ordering::SeqCst);
    clear_error(rt);
    let settings = settings.clone().normalized();
    let result = (|| -> Result<CurrentInfo, String> {
        let had = rt.stop_current();
        if had {
            progress("Останавливаю старый туннель WARP Direct V2...");
            let _ = restore_route(api);
        }
        let mut used = load_used();
        let max_attempts: u32 = if settings.rotate_forever {
            u32::MAX
        } else {
            settings.attempts.clamp(1, 50)
        };
        let mut last_err = String::new();
        let mut done: u32 = 0;
        let mut attempt: u32 = 1;
        while attempt <= max_attempts {
            if rt.cancel.load(Ordering::SeqCst) {
                let _ = restore_route(api);
                return Err("Отменено".to_string());
            }
            let label = if settings.rotate_forever {
                format!("попытка {attempt}")
            } else {
                format!("попытка {attempt}/{}", settings.attempts.clamp(1, 50))
            };
            progress(&format!(
                "WARP Direct V2: {label} — новая регистрация WARP..."
            ));
            let profile = match register_profile() {
                Ok(p) => p,
                Err(e) => {
                    done += 1;
                    last_err = e.clone();
                    record_history("", false, attempt, &format!("регистрация: {e}"));
                    if rt.cancel.load(Ordering::SeqCst) {
                        let _ = restore_route(api);
                        return Err("Отменено".to_string());
                    }
                    if attempt < max_attempts {
                        sleep_cancel(&rt.cancel, 900);
                        attempt += 1;
                        continue;
                    }
                    break;
                }
            };
            progress(&format!(
                "WARP Direct V2: {label} — запуск wireproxy и проверка trace..."
            ));
            let mut tunnel = match start_tunnel(&rt.prefix, &profile, rt.port_base, &rt.cancel) {
                Ok(t) => t,
                Err(e) => {
                    if rt.cancel.load(Ordering::SeqCst) {
                        let _ = restore_route(api);
                        return Err("Отменено".to_string());
                    }
                    done += 1;
                    last_err = e.clone();
                    record_history("", false, attempt, &format!("туннель: {e}"));
                    if attempt < max_attempts {
                        sleep_cancel(&rt.cancel, 500);
                        attempt += 1;
                        continue;
                    }
                    break;
                }
            };
            let ip = tunnel.info.ip.clone();
            let port = tunnel.port;
            if used.iter().any(|u| u.ip == ip) {
                progress(&format!(
                    "WARP Direct V2: IP {ip} уже использовался — пропускаю без подключения..."
                ));
                record_history(&ip, false, attempt, "IP уже использовался — пропущен");
                done += 1;
                kill_running(&mut tunnel);
                if rt.cancel.load(Ordering::SeqCst) {
                    let _ = restore_route(api);
                    return Err("Отменено".to_string());
                }
                attempt += 1;
                continue;
            }
            // Route the engine through the candidate tunnel BEFORE probing so
            // the probe request leaves through the new exit IP.
            if let Err(e) = apply_route(api, port) {
                done += 1;
                last_err = format!("маршрут: {e}");
                record_history(&ip, false, attempt, &format!("маршрут: {e}"));
                kill_running(&mut tunnel);
                let _ = restore_route(api);
                if attempt < max_attempts {
                    sleep_cancel(&rt.cancel, 500);
                    attempt += 1;
                    continue;
                }
                break;
            }
            let mut verified = true;
            if settings.probe {
                progress(&format!(
                    "WARP Direct V2: проверка IP {ip} probe-сессией (лимит ещё не израсходован?)..."
                ));
                match probe_free_ip(api, &probe_model, &directory, &rt.cancel) {
                    ProbeOutcome::Clean => {}
                    ProbeOutcome::Limited(msg) => {
                        progress(&format!(
                            "WARP Direct V2: IP {ip} уже с лимитом ({msg}) — записываю в использованные и меняю..."
                        ));
                        add_used(&mut used, &ip, "limit");
                        record_history(&ip, false, attempt, &format!("лимит: {msg}"));
                        done += 1;
                        last_err = msg;
                        verified = false;
                        kill_running(&mut tunnel);
                    }
                    ProbeOutcome::Inconclusive(msg) => {
                        if rt.cancel.load(Ordering::SeqCst) {
                            let _ = probe_free_ip_cleanup_marker();
                            kill_running(&mut tunnel);
                            let _ = restore_route(api);
                            return Err("Отменено".to_string());
                        }
                        progress(&format!(
                            "WARP Direct V2: IP {ip} не прошёл проверку ({msg}) — меняю..."
                        ));
                        add_used(&mut used, &ip, &format!("probe: {msg}"));
                        record_history(&ip, false, attempt, &format!("probe: {msg}"));
                        done += 1;
                        last_err = msg;
                        verified = false;
                        kill_running(&mut tunnel);
                    }
                }
            }
            if !verified {
                if attempt < max_attempts {
                    sleep_cancel(&rt.cancel, 450);
                    attempt += 1;
                    continue;
                }
                break;
            }
            // Success: persist profile + state, remember this IP as used so no
            // future rotation can hand it out again, keep tunnel in the slot.
            add_used(&mut used, &ip, "active");
            let now = now_rfc3339();
            let mut state = WarpStateFile::load(&rt.prefix);
            let info = info_from_tunnel(&tunnel);
            state.profile = Some(tunnel.profile.clone());
            state.registered_at = Some(now);
            state.last_ok = Some(json!({
                "ip": info.ip,
                "loc": info.loc,
                "colo": info.colo,
                "warp": info.warp,
                "endpoint": info.endpoint,
                "port": info.port,
                "at": info.at,
            }));
            if let Err(e) = state.save(&rt.prefix) {
                progress(&format!("Туннель работает, но состояние не сохранено: {e}"));
            }
            record_history(
                &ip,
                true,
                attempt,
                if settings.probe {
                    "IP проверен probe-сессией"
                } else {
                    " probe выключен"
                },
            );
            {
                let mut slot = rt.slot.lock().unwrap_or_else(|e| e.into_inner());
                *slot = Some(tunnel);
            }
            *rt.current.lock().unwrap_or_else(|e| e.into_inner()) = Some(info.clone());
            progress(&format!(
                "WARP Direct V2: IP {ip} проверен и подключён ({} · {})",
                info.loc, info.warp
            ));
            if resume {
                if let Some(sid) = resume_sid.as_deref() {
                    progress("WARP Direct V2: продолжаю чат после смены IP...");
                    if let Err(e) = api.continue_chat(sid, "warp-direct-v2") {
                        progress(&format!(
                            "WARP Direct V2: IP сменён, но чат не продолжился: {e}"
                        ));
                    }
                }
            }
            return Ok(info);
        }
        let _ = restore_route(api);
        Err(if last_err.is_empty() {
            "не удалось получить новый чистый IP WARP".to_string()
        } else {
            format!(
                "не удалось получить новый чистый IP WARP (попыток: {done}, последняя ошибка: {last_err})"
            )
        })
    })();
    rt.busy.store(false, Ordering::SeqCst);
    match result {
        Ok(info) => Ok(info),
        Err(e) => {
            if e == "Отменено" {
                rt.set_progress("WARP Direct V2: остановлено");
                Err(e)
            } else {
                let _ = rt.stop_current();
                let _ = restore_route(api);
                Err(error_restore(
                    rt,
                    format!("WARP Direct V2: {e}"),
                    &progress,
                ))
            }
        }
    }
}

fn probe_free_ip_cleanup_marker() {}

/// Auto (WARP + WireGuard): try a fresh Cloudflare WARP registration with a
/// clean-IP probe first. If WARP is unavailable or every exit is limited,
/// fail over to the WireGuard VPN Pool (standard `.conf` files) and finally
/// to the direct egress route so the chat can keep working.
#[allow(clippy::too_many_arguments)]
pub fn auto_rotate<F: Fn(&str)>(
    rt: &Arc<CardRuntime>,
    api: &Api,
    settings: &V2Settings,
    probe_model: serde_json::Value,
    directory: String,
    resume_sid: Option<String>,
    resume: bool,
    progress: F,
) -> Result<CurrentInfo, String> {
    rt.cancel.store(false, Ordering::SeqCst);
    clear_error(rt);
    progress("Auto: шаг 1/3 — Cloudflare WARP (новый IP + probe)...");
    rt.busy.store(true, Ordering::SeqCst);
    let warp_res = v2_rotate(
        rt,
        api,
        settings,
        probe_model,
        directory,
        None,
        false,
        &progress,
    );
    if let Ok(info) = warp_res {
        if resume {
            if let Some(sid) = resume_sid.as_deref() {
                progress("Auto: WARP подключён — продолжаю чат...");
                if let Err(e) = api.continue_chat(sid, "auto-warp") {
                    progress(&format!("Auto: чат не продолжился: {e}"));
                }
            }
        }
        rt.set_progress(&format!(
            "Auto: WARP подключён · {} · {}",
            info.ip, info.warp
        ));
        return Ok(info);
    }
    let warp_err = warp_res.err().unwrap_or_default();
    if warp_err == "Отменено" || rt.cancel.load(Ordering::SeqCst) {
        return Err("Отменено".to_string());
    }
    progress(&format!(
        "Auto: WARP недоступен или лимитирован ({warp_err}). Шаг 2/3 — WireGuard VPN Pool..."
    ));
    rt.busy.store(true, Ordering::SeqCst);
    let pool = crate::warp::load_wireguard_pool();
    let mut wg_errors: Vec<String> = Vec::new();
    if pool.is_empty() {
        progress("Auto: WireGuard-профили не найдены (положите .conf в папку wireguard) — шаг 3/3, прямой маршрут...");
    }
    for wg in &pool {
        if rt.cancel.load(Ordering::SeqCst) {
            let _ = restore_route(api);
            rt.busy.store(false, Ordering::SeqCst);
            return Err("Отменено".to_string());
        }
        progress(&format!("Auto: WireGuard VPN Pool — профиль {}...", wg.name));
        let mut tunnel = match crate::warp::start_wireguard_tunnel(&rt.prefix, wg, rt.port_base, &rt.cancel) {
            Ok(t) => t,
            Err(e) => {
                wg_errors.push(format!("{}: {e}", wg.name));
                continue;
            }
        };
        if let Err(e) = apply_route(api, tunnel.port) {
            kill_running(&mut tunnel);
            let _ = restore_route(api);
            wg_errors.push(format!("{}: маршрут: {e}", wg.name));
            continue;
        }
        let info = info_from_tunnel(&tunnel);
        let mut state = WarpStateFile::load(&rt.prefix);
        state.profile = Some(tunnel.profile.clone());
        state.registered_at.get_or_insert_with(now_rfc3339);
        state.last_ok = Some(json!({
            "ip": info.ip,
            "loc": info.loc,
            "colo": info.colo,
            "warp": info.warp,
            "endpoint": info.endpoint,
            "port": info.port,
            "at": info.at,
            "profile": wg.name,
        }));
        let _ = state.save(&rt.prefix);
        record_history(
            &info.ip,
            true,
            1,
            &format!("Auto failover: WireGuard VPN Pool ({})", wg.name),
        );
        {
            let mut slot = rt.slot.lock().unwrap_or_else(|e| e.into_inner());
            *slot = Some(tunnel);
        }
        *rt.current.lock().unwrap_or_else(|e| e.into_inner()) = Some(info.clone());
        clear_error(rt);
        progress(&format!(
            "Auto: WARP недоступен — подключён WireGuard ({}) · {}",
            wg.name, info.ip
        ));
        rt.busy.store(false, Ordering::SeqCst);
        if resume {
            if let Some(sid) = resume_sid.as_deref() {
                if let Err(e) = api.continue_chat(sid, "auto-wireguard") {
                    progress(&format!("Auto: чат не продолжился: {e}"));
                }
            }
        }
        return Ok(info);
    }
    // Final fallback: restore the direct engine route and still resume the
    // interrupted chat so the user is not stuck at the limit error.
    let _ = restore_route(api);
    rt.busy.store(false, Ordering::SeqCst);
    let wg_detail = if pool.is_empty() {
        "WireGuard VPN Pool пуст".to_string()
    } else {
        format!("WireGuard VPN Pool: {}", wg_errors.join("; "))
    };
    let msg = format!(
        "WARP недоступен ({warp_err}); {wg_detail}. Включён прямой маршрут — добавьте .conf в {} для следующего failover.",
        crate::warp::wireguard_dir().display()
    );
    if resume {
        if let Some(sid) = resume_sid.as_deref() {
            progress("Auto: прямой маршрут — продолжаю чат...");
            if let Err(e) = api.continue_chat(sid, "auto-direct") {
                progress(&format!("Auto: чат не продолжился: {e}"));
            }
        }
    }
    progress(&format!("Auto: {msg}"));
    let _ = error_restore(rt, format!("Auto: {msg}"), &progress);
    Err(msg)
}

/// Stop the card: cancel a running rotation and stop its tunnel. When no
/// background operation owns the card, restore the engine egress route.
pub fn disconnect(rt: &Arc<CardRuntime>, api: &Api) -> Result<(), String> {
    let was_busy = rt.busy();
    rt.cancel.store(true, Ordering::SeqCst);
    rt.stop_current();
    if was_busy {
        rt.set_progress("Остановка...");
        Ok(())
    } else {
        rt.set_progress("Отключено");
        restore_route(api).map(|_| ())
    }
}

pub fn cancel(rt: &Arc<CardRuntime>) {
    rt.cancel.store(true, Ordering::SeqCst);
    if rt.busy() {
        rt.set_progress("Остановка...");
    }
}
