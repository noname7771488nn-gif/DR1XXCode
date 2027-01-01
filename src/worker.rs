// Background worker: owns the engine connection, WARP tunnels and all blocking
// HTTP calls. The egui UI only sends commands and receives events.

use crate::api::Api;
use crate::context::{self, ContextData};
use crate::engine::{self, Engine};
use crate::updater;
use crate::vpn;
use crate::warp::{error_message, is_limit_error, probe_model as choose_probe_model};
use crate::warp_ops::{
    auto_rotate, cancel as warp_cancel, disconnect as warp_disconnect, forget_used, load_settings,
    old_connect, save_settings, status_of, v2_rotate, CardRuntime, CardStatus, V2Settings,
    OLD_PORT_BASE, OLD_PREFIX, V2_PORT_BASE, V2_PREFIX,
};
use serde_json::{json, Value};
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

#[derive(Clone, Debug, Default)]
pub struct SessionItem {
    pub id: String,
    pub title: String,
    pub outcome: String,
    pub updated: u64,
    pub directory: String,
}

/// All-time usage totals shown in the sidebar and on the Statistics page.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct UsageStats {
    pub input: u64,
    pub output: u64,
    pub reasoning: u64,
    pub cache_read: u64,
    pub cache_write: u64,
    pub sessions: u64,
    pub prompts: u64,
    pub steps: u64,
    pub active_days: u64,
    pub streak: u64,
    pub cost: f64,
}

impl UsageStats {
    /// Everything billed to the engine: prompt, completion, reasoning and
    /// prompt-cache traffic.
    pub fn total(&self) -> u64 {
        self.input
            .saturating_add(self.output)
            .saturating_add(self.reasoning)
            .saturating_add(self.cache_read)
            .saturating_add(self.cache_write)
    }

    fn parse(v: &Value) -> Self {
        let n = |p: &str| -> u64 { v.pointer(p).and_then(|x| x.as_u64()).unwrap_or(0) };
        Self {
            input: n("/tokens/input"),
            output: n("/tokens/output"),
            reasoning: n("/tokens/reasoning"),
            cache_read: n("/tokens/cache/read"),
            cache_write: n("/tokens/cache/write"),
            sessions: n("/sessions"),
            prompts: n("/prompts"),
            steps: n("/steps"),
            active_days: n("/activeDays"),
            streak: n("/streak"),
            cost: v.get("cost").and_then(|x| x.as_f64()).unwrap_or(0.0),
        }
    }
}

#[derive(Clone, Debug)]
pub struct ModelItem {
    /// Display name with the variant suffix (used by context/fallback labels).
    pub label: String,
    /// Display name without the variant suffix, e.g. "Claude Opus 5.6".
    pub name: String,
    /// `{ "id", "providerID" }` payload for the engine (no variant).
    pub value: Value,
    pub context_limit: u64,
    pub id: String,
    pub provider_id: String,
    /// Human readable provider name ("DR1XXCode", "Anthropic", ...).
    pub provider_name: String,
    /// Variant ids exposed by the engine ("max", "high", ...).
    pub variants: Vec<String>,
    /// Currently selected variant; `None` = the model's Default variant.
    pub variant: Option<String>,
    /// Free model (zero cost or "free" in the id/name).
    pub free: bool,
    /// Model flagged as latest by the engine catalog.
    pub latest: bool,
    /// Provider sorts after `opencode` (engine default provider) or alphabetically.
    pub provider_rank: u8,
}


/// Free models served by the built-in `opencode` provider. They are shown in
/// the picker right away (and kept as a fallback) so a freshly installed
/// DR1XXCode never opens with an empty model menu, even if the local engine
/// has no provider catalog yet.
const BUILTIN_MODELS: &[(&str, &str, u64, &[&str])] = &[
    (
        "deepseek-v4.1-flash-free",
        "DeepSeek V4.1 Flash 1214 Free",
        200_000,
        &["low", "high", "max"],
    ),
    (
        "muse-ember-1.1-free",
        "Muse Ember 1.1 Free",
        1_048_576,
        &["minimal", "low", "medium", "high", "xhigh", "max"],
    ),
    ("flint-v1.1-free", "Flint 1.1 Free", 262_144, &[]),
    ("hy4-flash-free", "Hy4.1 flash Free", 1_048_576, &["none", "high"]),
    ("iceman-free", "Iceman Free", 262_144, &[]),
    (
        "nemotron-3.5-super-vl-free",
        "Nemotron 3.5 Super VL Free",
        1_048_576,
        &["none", "minimal", "low", "medium", "high", "xhigh"],
    ),
    ("mimo-v2.6-flash-free", "MiMo-V2.6-Flash Free", 200_000, &[]),
    (
        "nemotron-3.5-lightning-free",
        "Nemotron 3.5 Lightning Free",
        262_144,
        &[],
    ),
    ("big-pickle", "Big Pickle", 200_000, &[]),
];

/// Sorts by provider (DR1XXCode first, then alphabetical) and by model name.
pub fn sort_models(models: &mut [ModelItem]) {
    models.sort_by(|a, b| {
        a.provider_rank
            .cmp(&b.provider_rank)
            .then_with(|| a.provider_name.to_lowercase().cmp(&b.provider_name.to_lowercase()))
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
}

pub fn builtin_models() -> Vec<ModelItem> {
    BUILTIN_MODELS
        .iter()
        .map(|(id, name, limit, vars)| {
            let variants: Vec<String> = vars.iter().map(|v| v.to_string()).collect();
            let value = json!({ "id": id, "providerID": "opencode" });
            ModelItem {
                label: name.to_string(),
                name: name.to_string(),
                value,
                context_limit: *limit,
                id: id.to_string(),
                provider_id: "opencode".to_string(),
                provider_name: "DR1XXCode".to_string(),
                variants,
                variant: None,
                free: true,
                latest: false,
                provider_rank: 0,
            }
        })
        .collect()
}

/// A model is free when every cost entry is zero, or its id/name says "free".
pub fn model_is_free(m: &Value) -> bool {
    let id = m.get("id").and_then(|v| v.as_str()).unwrap_or("");
    let name = m.get("name").and_then(|v| v.as_str()).unwrap_or("");
    if id.to_lowercase().contains("free") || name.to_lowercase().contains("free") {
        return true;
    }
    let Some(entries) = m.get("cost").and_then(|v| v.as_array()) else {
        return false;
    };
    if entries.is_empty() {
        return false;
    }
    let mut saw_number = false;
    for e in entries {
        let mut nums: Vec<f64> = Vec::new();
        for key in ["input", "output"] {
            if let Some(n) = e.get(key).and_then(|v| v.as_f64()) {
                nums.push(n);
            }
        }
        if let Some(cache) = e.get("cache") {
            for key in ["read", "write"] {
                if let Some(n) = cache.get(key).and_then(|v| v.as_f64()) {
                    nums.push(n);
                }
            }
        }
        for n in nums {
            saw_number = true;
            if n > 0.0 {
                return false;
            }
        }
    }
    saw_number
}

pub enum Cmd {
    Refresh,
    RefreshWarp,
    SelectSession(String),
    NewSession(Value),
    SendPrompt {
        sid: Option<String>,
        model: Value,
        text: String,
        /// Inline prompt attachments (`{ uri, name, description }`).
        files: Vec<Value>,
    },
    /// Connect an OpenAI-compatible provider: append it to opencode.json,
    /// reload the engine config and refresh the model catalog.
    AddProvider {
        name: String,
        base_url: String,
        api_key: String,
        models: Vec<String>,
    },
    /// Remove a custom provider from opencode.json.
    RemoveProvider {
        id: String,
    },
    StopSession,
    SetModel(Value),
    LoadContext {
        sid: Option<String>,
    },
    /// Refresh Auto JB enabled state from the engine.
    AutoJbGet,
    /// Toggle Auto JB (`POST /_olliecode/abliterated?enabled=1|0`).
    AutoJbSetEnabled(bool),
    /// Load the current Auto JB instruction set + limits.
    AutoJbLoadContent,
    /// Save custom instructions, or reset to the bundled sheet when `None`.
    AutoJbSaveContent {
        content: Option<String>,
    },
    /// Rotate the engine egress route right now (Shield pill refresh button).
    EgressRotate,
    WarpOldConnect {
        new_profile: bool,
    },
    WarpOldDisconnect,
    WarpV2Rotate,
    WarpV2Disconnect,
    WarpV2Cancel,
    WarpV2SaveSettings(V2Settings),
    WarpV2ForgetUsed,
    /// Select one of the four Shield Mode cards (saved to shield-mode.json).
    ShieldSetMode(String),
    /// "Reset Limit Now": run the reset pipeline of the selected mode and
    /// continue the current chat when the reset succeeded.
    ShieldResetNow,
    /// "One-Click Install WARP" / quick setup of the selected mode.
    ShieldConnectNow,
    /// Disconnect the selected mode.
    ShieldDisconnect,
    /// One-time elevated setup of the NoDramaVPN helper.
    DramaSetup,
    /// The Shield Mode modal was opened (true) or closed (false) - external
    /// status probes run faster while the modal is visible.
    ShieldVisible(bool),
    /// Internal: an X-VPN status probe finished.
    XvpnProbeDone(vpn::XvpnStatus),
    /// Internal: a NoDramaVPN status probe finished.
    DramaProbeDone(vpn::DramaStatus),
    /// Internal: a background shield action (X-VPN / NoDramaVPN) finished.
    ShieldActionDone {
        mode: String,
        ok: bool,
        message: String,
        resume_sid: Option<String>,
        xvpn: Option<vpn::XvpnStatus>,
        drama: Option<vpn::DramaStatus>,
    },
    /// Internal: background token usage stats probe finished.
    StatsDone(Option<UsageStats>),
    /// Ask GitHub Releases for the latest version (also runs once at start).
    CheckUpdate,
    /// Download the Setup asset of a release and run it silently.
    InstallUpdate {
        url: String,
        version: String,
    },
    /// Enable or disable desktop control (persisted to desktop-control.json)
    /// and register / unregister the local `--desktop-mcp` server in the engine.
    DesktopSetEnabled(bool),
    /// Force re-registering the desktop MCP server for the current directory.
    DesktopSync,
    /// Delete every chat stored by the engine (paginates all session pages).
    DeleteAllSessions,
    /// Internal: background delete-all job finished.
    DeleteAllDone {
        ok: bool,
        deleted: usize,
        failed: usize,
        remaining: usize,
        message: String,
    },
    /// Change the context window override (0 = engine default).
    SetContextWindow(u64),
    Shutdown,
}

/// State of the Shield Mode cards shown in the modal.
#[derive(Clone, Debug, Default)]
pub struct ShieldState {
    /// "xvpn" | "nodrama" | "warp" | "warp_v2"
    pub mode: String,
    pub xvpn: vpn::XvpnStatus,
    pub drama: vpn::DramaStatus,
    pub xvpn_busy: bool,
    pub xvpn_error: Option<String>,
    /// "connect" | "disconnect" | "setup" while a NoDramaVPN action runs.
    pub drama_busy: Option<String>,
    pub drama_error: Option<String>,
}

pub enum Evt {
    EngineStatus {
        ok: bool,
        text: String,
    },
    Sessions(Vec<SessionItem>),
    Models(Vec<ModelItem>),
    /// Outcome of adding / removing a custom provider.
    ProviderResult {
        ok: bool,
        message: String,
    },
    /// All-time token usage totals (footer counter, Statistics page).
    Stats(UsageStats),
    SessionSelected {
        created: bool,
        sid: String,
        model: Option<Value>,
        directory: Option<String>,
    },
    Current {
        sid: String,
        messages: Vec<Value>,
        busy: bool,
    },
    Context(ContextData),
    ContextFailed(String),
    Warp {
        old: CardStatus,
        v2: CardStatus,
        egress: String,
        egress_data: Value,
        shield: ShieldState,
    },
    /// Auto JB enabled state (initial sync, toggle result or error).
    AutoJbStatus {
        ok: bool,
        enabled: bool,
        error: Option<String>,
    },
    /// Auto JB instruction set loaded from the engine.
    AutoJbContent {
        ok: bool,
        content: String,
        default: String,
        custom: bool,
        max: usize,
        error: Option<String>,
    },
    /// Auto JB instructions saved (or reset to the bundled default).
    AutoJbSaved {
        ok: bool,
        reset: bool,
        content: String,
        custom: bool,
        default: String,
        max: usize,
        enabled: Option<bool>,
        error: Option<String>,
    },
    /// Result of a quick Shield pill egress rotation.
    EgressRotated {
        ok: bool,
        title: String,
        description: String,
    },
    /// Result of a background X-VPN / NoDramaVPN action.
    ShieldDone {
        title: String,
        ok: bool,
        message: String,
    },
    RotationDone {
        title: String,
        ok: bool,
        message: String,
    },
    WarpProgress {
        prefix: String,
        message: String,
    },
    WarpPoke,
    Toast(String),
    /// Result of a GitHub Releases update check.
    Update {
        latest: Option<String>,
        tag: String,
        url: Option<String>,
        newer: bool,
        error: Option<String>,
    },
    /// Download progress of the update installer (0..=100).
    UpdateProgress(u8),
    /// Result of an urgent stop request (sent from the dedicated stop thread).
    StopResult {
        ok: bool,
        message: String,
    },
    /// Desktop control MCP registration state changed.
    Desktop {
        enabled: bool,
        registered: bool,
        text: String,
    },
    /// Pending chat import finished.
    ImportDone {
        ok: bool,
        sid: Option<String>,
        message: String,
    },
    /// "Delete all chats" finished.
    DeleteAllDone {
        ok: bool,
        deleted: usize,
        failed: usize,
        remaining: usize,
        message: String,
    },
    /// The installer was launched; the app should close now.
    UpdateReady {
        version: String,
    },
    UpdateError(String),
}

/// State shared between the worker and the urgent-stop thread.
#[derive(Default)]
pub struct SharedCtl {
    pub api: Mutex<Option<Api>>,
    pub sid: Mutex<Option<String>>,
    /// PID of the engine child spawned by this app (None for attached engines).
    pub engine_pid: Mutex<Option<u32>>,
    /// Whether the current engine process belongs to us and can be restarted.
    pub engine_owned: AtomicBool,
    /// Set by the urgent-stop thread when the engine had to be killed; the
    /// worker picks it up on its next tick and reconnects/respawns.
    pub force_restart: AtomicBool,
}

#[cfg(windows)]
fn terminate_process(pid: u32) {
    #[link(name = "kernel32")]
    extern "system" {
        fn OpenProcess(access: u32, inherit: i32, pid: u32) -> *mut core::ffi::c_void;
        fn TerminateProcess(handle: *mut core::ffi::c_void, code: u32) -> i32;
        fn CloseHandle(handle: *mut core::ffi::c_void) -> i32;
    }
    const PROCESS_TERMINATE: u32 = 0x0001;
    unsafe {
        let h = OpenProcess(PROCESS_TERMINATE, 0, pid);
        if !h.is_null() {
            let _ = TerminateProcess(h, 1);
            let _ = CloseHandle(h);
        }
    }
}

#[cfg(not(windows))]
fn terminate_process(_pid: u32) {}

pub struct Backend {
    pub tx: Sender<Cmd>,
    pub rx: Receiver<Evt>,
    /// Signalled by the worker after a clean shutdown (tunnels stopped, route restored).
    pub done: Receiver<()>,
    /// Urgent stop requests handled outside the worker command queue.
    pub stop: Sender<()>,
    /// True while a `Cmd::Refresh` is in flight (UI backpressure gate).
    pub refresh_busy: Arc<AtomicBool>,
    /// True while a `Cmd::RefreshWarp` is in flight (UI backpressure gate).
    pub warp_busy: Arc<AtomicBool>,
}

pub fn start() -> Backend {
    let (cmd_tx, cmd_rx) = mpsc::channel::<Cmd>();
    let (evt_tx, evt_rx) = mpsc::channel::<Evt>();
    let (done_tx, done_rx) = mpsc::channel::<()>();
    let (stop_tx, stop_rx) = mpsc::channel::<()>();
    let refresh_busy = Arc::new(AtomicBool::new(false));
    let warp_busy = Arc::new(AtomicBool::new(false));
    let ctl = Arc::new(SharedCtl::default());

    // Immediate stop path: interrupts the active session on its own thread with
    // a short timeout, so a busy or hung worker can never delay pressing Stop.
    {
        let ctl = ctl.clone();
        let evt_tx = evt_tx.clone();
        thread::spawn(move || {
            while stop_rx.recv().is_ok() {
                let ctl = ctl.clone();
                let evt_tx = evt_tx.clone();
                thread::spawn(move || {
                    let api = ctl.api.lock().ok().and_then(|g| g.clone());
                    let sid = ctl.sid.lock().ok().and_then(|g| g.clone());
                    let had_target = api.is_some() && sid.is_some();
                    let res = match (api, sid) {
                        (Some(api), Some(sid)) => api.interrupt(&sid),
                        _ => Err("движок или чат ещё не готовы".to_string()),
                    };
                    let evt = match res {
                        Ok(_) => Evt::StopResult {
                            ok: true,
                            message: String::new(),
                        },
                        Err(e) => {
                            // A hung engine never answers /interrupt. If the
                            // request failed (timeout / broken connection)
                            // rather than being rejected by the engine, force
                            // a restart so the chat and UI cannot stay stuck.
                            let rejected = e.starts_with("HTTP 4");
                            if had_target && !rejected {
                                ctl.force_restart.store(true, Ordering::SeqCst);
                                let owned = ctl.engine_owned.load(Ordering::SeqCst);
                                let pid = ctl.engine_pid.lock().ok().and_then(|g| *g);
                                if owned {
                                    if let Some(pid) = pid {
                                        terminate_process(pid);
                                    }
                                }
                                Evt::StopResult {
                                    ok: true,
                                    message: String::new(),
                                }
                            } else {
                                Evt::StopResult {
                                    ok: false,
                                    message: e,
                                }
                            }
                        }
                    };
                    let _ = evt_tx.send(evt);
                });
            }
        });
    }

    let cmd_tx_worker = cmd_tx.clone();
    let ctl_w = ctl.clone();
    let rb = refresh_busy.clone();
    let wb = warp_busy.clone();
    thread::spawn(move || {
        let mut worker = Worker::new(evt_tx, cmd_tx_worker, ctl_w, rb, wb);
        worker.init();
        while let Ok(first) = cmd_rx.recv() {
            // Commands that queued up while the previous one was blocked are
            // coalesced: any number of Refresh/RefreshWarp ticks collapse into
            // one, and Shutdown jumps to the front of the batch.
            let mut batch = vec![first];
            while let Ok(c) = cmd_rx.try_recv() {
                batch.push(c);
                if batch.len() >= 256 {
                    break;
                }
            }
            let mut urgent = Vec::new();
            let mut want_refresh = false;
            let mut want_warp = false;
            let mut shutdown = false;
            for c in batch {
                match c {
                    Cmd::Refresh => want_refresh = true,
                    Cmd::RefreshWarp => want_warp = true,
                    Cmd::Shutdown => {
                        shutdown = true;
                        urgent.push(Cmd::Shutdown);
                    }
                    other => urgent.push(other),
                }
            }
            let mut stop = false;
            if shutdown {
                // Handle Shutdown before anything else in the batch.
                if let Some(pos) = urgent
                    .iter()
                    .position(|c| matches!(c, Cmd::Shutdown))
                {
                    let sd = urgent.remove(pos);
                    if !worker.handle(sd) {
                        stop = true;
                    }
                }
            }
            if !stop {
                for c in urgent {
                    if !worker.handle(c) {
                        stop = true;
                        break;
                    }
                }
            }
            if !stop && want_refresh && !worker.handle(Cmd::Refresh) {
                stop = true;
            }
            if !stop && want_warp && !worker.handle(Cmd::RefreshWarp) {
                stop = true;
            }
            if stop {
                break;
            }
        }
        let _ = done_tx.send(());
    });
    Backend {
        tx: cmd_tx,
        rx: evt_rx,
        done: done_rx,
        stop: stop_tx,
        refresh_busy,
        warp_busy,
    }
}

struct Worker {
    tx: Sender<Evt>,
    cmd_tx: Sender<Cmd>,
    ctl: Arc<SharedCtl>,
    refresh_busy: Arc<AtomicBool>,
    warp_busy: Arc<AtomicBool>,
    last_sessions_poll: Option<Instant>,
    last_err_toast: Option<(String, Instant)>,
    engine: Option<Engine>,
    api: Option<Api>,
    engine_last_err: Option<String>,
    last_engine_try: Option<Instant>,
    sessions: Vec<SessionItem>,
    sessions_sig: String,
    stats: Option<UsageStats>,
    stats_probing: bool,
    last_stats: Option<Instant>,
    stats_kick_at: Option<Instant>,
    all_models: Vec<Value>,
    free_models: Vec<ModelItem>,
    models_loaded: bool,
    /// Signature of the last emitted model catalog (skips redundant emits
    /// while the reload poller re-reads an unchanged list).
    models_sig: String,
    /// While the engine reloads its config after a provider change, poll the
    /// catalog until the new models show up (or the deadline passes).
    models_reload_until: Option<Instant>,
    /// Deadline while the engine is (re)building its provider catalog and
    /// /api/model still returns an empty / opencode-less list.
    models_warmup_until: Option<Instant>,
    last_models_poll: Option<Instant>,
    current_sid: Option<String>,
    cur_msgs_sig: String,
    cur_busy: bool,
    cur_messages: Vec<Value>,
    cur_model: Option<Value>,
    cur_directory: Option<String>,
    started_ms: u64,
    context_sid: Option<String>,
    last_context_sig: String,
    last_auto_limit_id: Option<String>,
    old_rt: Arc<CardRuntime>,
    v2_rt: Arc<CardRuntime>,
    egress_text: String,
    egress_json: Value,
    shield: ShieldState,
    shield_visible: bool,
    xvpn_probing: bool,
    drama_probing: bool,
    last_xvpn_probe: Option<Instant>,
    last_drama_probe: Option<Instant>,
    egress_sig: String,
    auto_jb_synced: bool,
    /// Desktop control: last read enabled flag, directories registered in the
    /// engine, last successfully applied state and last emitted UI status.
    desktop_enabled: bool,
    desktop_dirs: Vec<String>,
    desktop_state: Option<(bool, String)>,
    desktop_last_try: Option<Instant>,
    desktop_last_emit: Option<(bool, bool, String)>,
    /// Pending `import-chat.json` import was started this run.
    import_started: bool,
    /// Engine liveness watchdog.
    last_health: Option<Instant>,
    health_failures: u32,
    /// After an engine (re)connect no turn can be running yet: ignore stale
    /// "busy" tails in persisted messages until the user sends a prompt.
    ignore_stale_busy: bool,
    /// Background "delete all chats" job is running.
    delete_all_running: bool,
}

impl Worker {
    fn new(
        tx: Sender<Evt>,
        cmd_tx: Sender<Cmd>,
        ctl: Arc<SharedCtl>,
        refresh_busy: Arc<AtomicBool>,
        warp_busy: Arc<AtomicBool>,
    ) -> Self {
        let prefs = vpn::load_shield_prefs();
        Self {
            tx,
            cmd_tx,
            ctl,
            refresh_busy,
            warp_busy,
            last_sessions_poll: None,
            last_err_toast: None,
            engine: None,
            api: None,
            engine_last_err: None,
            last_engine_try: None,
            sessions: Vec::new(),
            sessions_sig: String::new(),
            stats: None,
            stats_probing: false,
            last_stats: None,
            stats_kick_at: None,
            all_models: Vec::new(),
            free_models: builtin_models(),
            models_loaded: false,
            models_sig: String::new(),
            models_reload_until: None,
            models_warmup_until: None,
            last_models_poll: None,
            current_sid: None,
            cur_msgs_sig: String::new(),
            cur_busy: false,
            cur_messages: Vec::new(),
            cur_model: None,
            cur_directory: None,
            started_ms: crate::warp::now_ms(),
            context_sid: None,
            last_context_sig: String::new(),
            last_auto_limit_id: None,
            old_rt: CardRuntime::new(OLD_PREFIX, OLD_PORT_BASE),
            v2_rt: CardRuntime::new(V2_PREFIX, V2_PORT_BASE),
            egress_text: String::new(),
            egress_json: Value::Null,
            shield: ShieldState {
                mode: prefs.mode,
                ..Default::default()
            },
            shield_visible: false,
            xvpn_probing: false,
            drama_probing: false,
            last_xvpn_probe: None,
            last_drama_probe: None,
            egress_sig: String::new(),
            auto_jb_synced: false,
            desktop_enabled: crate::desktop::is_enabled(),
            desktop_dirs: Vec::new(),
            desktop_state: None,
            desktop_last_try: None,
            desktop_last_emit: None,
            import_started: false,
            last_health: None,
            health_failures: 0,
            ignore_stale_busy: true,
            delete_all_running: false,
        }
    }

    fn init(&mut self) {
        // Publish the built-in opencode free models immediately: the menu is
        // usable even while the engine is still starting.
        self.emit(Evt::Models(self.free_models.clone()));
        self.ensure_engine(true);
        if self.api.is_some() {
            self.load_models();
            // Registering the desktop MCP server makes the engine rebuild its
            // provider catalog, and /api/model may briefly answer with an empty
            // list. Retry here, before the UI starts driving Refresh ticks, so
            // the catalog and the context-window override settle predictably
            // at startup instead of depending on UI frame timing.
            let warm_start = Instant::now();
            while !self.models_loaded
                && self.api.is_some()
                && warm_start.elapsed() < Duration::from_secs(15)
            {
                thread::sleep(Duration::from_millis(500));
                self.load_models();
            }
            self.refresh_sessions(true);
            self.request_stats();
            self.auto_jb_get();
        }
        self.refresh_warp();
        // Check GitHub Releases for a newer version in the background: the UI
        // only shows the "Update to vX" pill when an update really exists.
        let tx = self.tx.clone();
        thread::spawn(move || {
            let info = updater::fetch_latest();
            let _ = tx.send(Evt::Update {
                latest: info.latest,
                tag: info.tag,
                url: info.url,
                newer: info.newer,
                error: info.error,
            });
        });
    }

    fn emit(&self, evt: Evt) {
        let _ = self.tx.send(evt);
    }

    /// Register the desktop-control MCP server for one project directory in
    /// the running engine (runtime-only; opencode.json is never modified).
    fn register_desktop_dir(&mut self, api: &Api, dir: &str) -> Result<(), String> {
        let exe = std::env::current_exe()
            .map_err(|e| format!("не удалось определить путь DR1XXCode.exe: {e}"))?
            .display()
            .to_string();
        let data_dir = crate::desktop::data_dir().display().to_string();
        api.mcp_register_local(
            crate::desktop::SERVER_NAME,
            dir,
            &[exe, "--desktop-mcp".to_string()],
            Some(json!({ "DR1XXCODE_DATA_DIR": data_dir })),
        )?;
        if !self.desktop_dirs.iter().any(|d| d == dir) {
            self.desktop_dirs.push(dir.to_string());
        }
        Ok(())
    }

    fn emit_desktop(&mut self, registered: bool, text: String) {
        let enabled = self.desktop_enabled;
        let sig = (enabled, registered, text.clone());
        if self.desktop_last_emit.as_ref() != Some(&sig) {
            self.desktop_last_emit = Some(sig);
            self.emit(Evt::Desktop {
                enabled,
                registered,
                text,
            });
        }
    }

    /// Keep the engine's runtime MCP registration in sync with the
    /// desktop-control setting and the current project directory.
    fn sync_desktop(&mut self, force: bool) {
        self.desktop_enabled = crate::desktop::is_enabled();
        let Some(api) = self.api.clone() else { return };
        let dir = self.cur_directory.clone().unwrap_or_else(default_dir);
        let desired = (self.desktop_enabled, dir.clone());
        if self.desktop_state.as_ref() == Some(&desired) {
            return;
        }
        if !force {
            if let Some(t) = self.desktop_last_try {
                if t.elapsed() < Duration::from_secs(5) {
                    return;
                }
            }
        }
        self.desktop_last_try = Some(Instant::now());
        if !self.desktop_enabled {
            for d in std::mem::take(&mut self.desktop_dirs) {
                let _ = api.mcp_unregister(crate::desktop::SERVER_NAME, &d);
            }
            self.desktop_state = Some(desired);
            self.emit_desktop(false, "выключен".to_string());
            return;
        }
        match self.register_desktop_dir(&api, &dir) {
            Ok(()) => {
                let stale: Vec<String> = self
                    .desktop_dirs
                    .iter()
                    .filter(|d| d.as_str() != dir.as_str())
                    .cloned()
                    .collect();
                for d in stale {
                    let _ = api.mcp_unregister(crate::desktop::SERVER_NAME, &d);
                    self.desktop_dirs.retain(|x| x != &d);
                }
                self.desktop_state = Some((true, dir.clone()));
                self.emit_desktop(true, format!("подключён для папки {dir}"));
                // Runtime MCP registration makes the engine rebuild its
                // provider/model catalog: do not freeze the previous or an
                // empty catalog, poll until it is populated again.
                self.models_loaded = false;
                self.models_warmup_until = Some(Instant::now() + Duration::from_secs(25));
                self.models_sig.clear();
                self.last_models_poll = None;
            }
            Err(e) => self.emit_desktop(false, format!("ошибка подключения: {e}")),
        }
    }

    /// Import `app_data_dir()/import-chat.json` once per run, in the
    /// background, as soon as the engine is connected.
    fn kick_import(&mut self) {
        if self.import_started {
            return;
        }
        let Some(api) = self.api.clone() else { return };
        let path = crate::desktop::data_dir().join("import-chat.json");
        if !path.is_file() {
            return;
        }
        self.import_started = true;
        let tx = self.tx.clone();
        thread::spawn(move || {
            let mut result = api.import_session_file(&path);
            if let Err(e) = &result {
                // The engine may already hold an older copy of the same chat
                // (same session id). Replace it with the fresh transcript.
                if e.contains("already exists") {
                    match import_file_session_id(&path) {
                        Some(existing) => match api.delete_session_for_import(&existing) {
                            Ok(()) => result = api.import_session_file(&path),
                            Err(de) => {
                                result = Err(format!(
                                    "{e}; не удалось удалить старую копию чата: {de}"
                                ));
                            }
                        },
                        None => {}
                    }
                }
            }
            let evt = match result {
                Ok(v) => {
                    let sid = v
                        .pointer("/data/id")
                        .or_else(|| v.get("id"))
                        .and_then(|x| x.as_str())
                        .map(|s| s.to_string());
                    let done = path.with_extension("json.imported");
                    let _ = std::fs::remove_file(&done);
                    let _ = std::fs::rename(&path, &done);
                    let message = match &sid {
                        Some(s) => format!("Чат перенесён: {s}"),
                        None => "Чат перенесён".to_string(),
                    };
                    Evt::ImportDone {
                        ok: true,
                        sid,
                        message,
                    }
                }
                Err(e) => {
                    let failed = path.with_extension("json.failed");
                    let _ = std::fs::remove_file(&failed);
                    let _ = std::fs::rename(&path, &failed);
                    Evt::ImportDone {
                        ok: false,
                        sid: None,
                        message: e,
                    }
                }
            };
            let _ = tx.send(evt);
        });
    }

    fn set_current(&mut self, sid: Option<String>) {
        if let Ok(mut g) = self.ctl.sid.lock() {
            *g = sid.clone();
        }
        self.current_sid = sid;
    }

    /// Toast at most once per 15 s for the same transient polling error.
    fn toast_throttled(&mut self, msg: String) {
        let now = Instant::now();
        let show = match &self.last_err_toast {
            Some((prev, at)) => prev != &msg || at.elapsed() >= Duration::from_secs(15),
            None => true,
        };
        if show {
            self.last_err_toast = Some((msg.clone(), now));
            self.emit(Evt::Toast(msg));
        } else {
            self.last_err_toast = Some((msg, now));
        }
    }

    /// Fetch all-time token stats on a helper thread so a slow aggregate query
    /// never stalls session / chat polling.
    fn request_stats(&mut self) {
        if self.stats_probing {
            return;
        }
        let Some(api) = self.api.clone() else { return };
        self.stats_probing = true;
        self.last_stats = Some(Instant::now());
        let tx = self.cmd_tx.clone();
        thread::spawn(move || {
            let parsed = api.stats().ok().map(|v| UsageStats::parse(&v));
            let _ = tx.send(Cmd::StatsDone(parsed));
        });
    }

    fn ensure_engine(&mut self, force: bool) {
        if self.engine.is_some() {
            return;
        }
        if !force {
            if let Some(t) = self.last_engine_try {
                if t.elapsed() < Duration::from_secs(4) {
                    return;
                }
            }
        }
        self.last_engine_try = Some(Instant::now());
        match engine::connect_or_spawn() {
            Ok(e) => {
                let text = if e.owned {
                    format!("Движок запущен: {}", e.base)
                } else {
                    format!("Движок DR1XXCode: {}", e.base)
                };
                self.api = Some(e.api.clone());
                if let Ok(mut g) = self.ctl.api.lock() {
                    *g = Some(e.api.clone());
                }
                if let Ok(mut g) = self.ctl.engine_pid.lock() {
                    *g = e.pid();
                }
                self.ctl.engine_owned.store(e.owned, Ordering::SeqCst);
                self.ctl.force_restart.store(false, Ordering::SeqCst);
                self.engine = Some(e);
                self.engine_last_err = None;
                self.health_failures = 0;
                self.last_health = Some(Instant::now());
                // A freshly connected/spawned engine has no active turn for
                // this chat yet; persisted assistant/tool tails can otherwise
                // look "busy" forever after a crash or app restart.
                self.ignore_stale_busy = true;
                self.cur_msgs_sig.clear();
                self.emit(Evt::EngineStatus { ok: true, text });
                // Runtime MCP registrations do not survive an engine restart.
                self.desktop_state = None;
                self.desktop_dirs.clear();
                self.desktop_last_try = None;
                self.sync_desktop(true);
                self.kick_import();
            }
            Err(e) => {
                if let Ok(mut g) = self.ctl.engine_pid.lock() {
                    *g = None;
                }
                self.ctl.engine_owned.store(false, Ordering::SeqCst);
                if let Ok(mut g) = self.ctl.api.lock() {
                    *g = None;
                }
                if self.engine_last_err.as_deref() != Some(e.as_str()) {
                    self.engine_last_err = Some(e.clone());
                    self.emit(Evt::EngineStatus {
                        ok: false,
                        text: format!("Движок недоступен: {e}"),
                    });
                }
            }
        }
    }

    /// Drop the current engine connection (killing the owned process) and
    /// reconnect/respawn it, restoring MCP registration and the chat view.
    fn restart_engine(&mut self, reason: &str) {
        if let Ok(mut g) = self.ctl.api.lock() {
            *g = None;
        }
        if let Ok(mut g) = self.ctl.engine_pid.lock() {
            *g = None;
        }
        self.ctl.engine_owned.store(false, Ordering::SeqCst);
        self.ctl.force_restart.store(false, Ordering::SeqCst);
        self.api = None;
        // Dropping an owned Engine kills its child process.
        if let Some(engine) = self.engine.take() {
            drop(engine);
        }
        self.engine_last_err = None;
        self.last_engine_try = None;
        self.last_health = None;
        self.health_failures = 0;
        self.models_loaded = false;
        self.models_reload_until = None;
        self.models_warmup_until = None;
        self.last_models_poll = None;
        self.last_sessions_poll = None;
        self.desktop_state = None;
        self.desktop_dirs.clear();
        self.desktop_last_try = None;
        self.ignore_stale_busy = true;
        self.cur_msgs_sig.clear();
        self.emit(Evt::Toast(format!("Перезапуск движка: {reason}")));
        self.ensure_engine(true);
        if self.api.is_some() {
            self.load_models();
            self.refresh_sessions(true);
        }
    }

    /// Periodic liveness check: respawns a dead/hung engine and honours the
    /// forced restart requested by the urgent-stop thread.
    fn check_engine_health(&mut self) {
        if self.ctl.force_restart.swap(false, Ordering::SeqCst) {
            self.restart_engine("остановка при неотвечающем движке");
            return;
        }
        if self.engine.is_none() {
            self.ensure_engine(false);
            if self.api.is_some() {
                self.load_models();
                self.refresh_sessions(true);
            }
            return;
        }
        if let Some(t) = self.last_health {
            if t.elapsed() < Duration::from_millis(2200) {
                return;
            }
        }
        self.last_health = Some(Instant::now());
        let exited = self
            .engine
            .as_mut()
            .map(|e| e.has_exited())
            .unwrap_or(true);
        let alive = match self.api.clone() {
            Some(api) => api.ping_within(Duration::from_millis(1500)),
            None => false,
        };
        if exited || !alive {
            self.health_failures += 1;
            if exited || self.health_failures >= 2 {
                self.restart_engine(if exited {
                    "процесс движка завершился"
                } else {
                    "движок не отвечает"
                });
            }
        } else {
            self.health_failures = 0;
        }
    }

    /// Keep the engine model catalog in sync with the context-window setting.
    fn sync_context_window(&mut self) {
        let tokens = crate::provider::context_tokens();
        let cur = self.cur_model.as_ref();
        let cur_id = cur.and_then(|m| m.get("id")).and_then(|v| v.as_str()).unwrap_or("");
        let cur_prov = cur
            .and_then(|m| m.get("providerID"))
            .and_then(|v| v.as_str())
            .unwrap_or("");
        let mut targets: Vec<crate::provider::ContextModel> = Vec::new();
        for m in &self.all_models {
            let id = m.get("id").and_then(|v| v.as_str()).unwrap_or("");
            let prov = m.get("providerID").and_then(|v| v.as_str()).unwrap_or("");
            if id.is_empty() || prov.is_empty() {
                continue;
            }
            let is_cur = !cur_id.is_empty() && id == cur_id && (cur_prov.is_empty() || prov == cur_prov);
            if prov == "opencode" || is_cur {
                targets.push(crate::provider::ContextModel {
                    provider: prov.to_string(),
                    id: id.to_string(),
                    name: m.get("name").and_then(|v| v.as_str()).unwrap_or(id).to_string(),
                    output: m.pointer("/limit/output").and_then(|v| v.as_u64()).unwrap_or(32_000),
                });
            }
        }
        if targets.is_empty() && tokens > 0 {
            return;
        }
        match crate::provider::apply_context_override(tokens, &targets) {
            Ok(true) => {
                self.models_sig.clear();
                self.models_reload_until = Some(Instant::now() + Duration::from_secs(10));
                self.last_models_poll = None;
                if let Some(api) = self.api.clone() {
                    if let Err(e) = api.reload_locations() {
                        self.toast_throttled(format!("Окно контекста: {e}"));
                    }
                }
                self.last_context_sig.clear();
                if let Some(sid) = self.context_sid.clone() {
                    self.emit_context(&sid, false);
                }
            }
            Ok(false) => {}
            Err(e) => self.toast_throttled(format!("Окно контекста: {e}")),
        }
    }

    /// Run "delete all chats" in the background so the worker keeps polling.
    fn start_delete_all(&mut self) {
        if self.delete_all_running {
            return;
        }
        let Some(api) = self.api.clone() else {
            self.emit(Evt::DeleteAllDone {
                ok: false,
                deleted: 0,
                failed: 0,
                remaining: 0,
                message: "Движок недоступен.".to_string(),
            });
            return;
        };
        self.delete_all_running = true;
        let cmd_tx = self.cmd_tx.clone();
        let cur = self.current_sid.clone();
        thread::spawn(move || {
            if let Some(sid) = cur {
                let _ = api.interrupt(&sid);
            }
            let sessions = match api.all_sessions() {
                Ok(v) => v,
                Err(e) => {
                    let _ = cmd_tx.send(Cmd::DeleteAllDone {
                        ok: false,
                        deleted: 0,
                        failed: 0,
                        remaining: 0,
                        message: e,
                    });
                    return;
                }
            };
            let ids: Vec<String> = sessions
                .iter()
                .filter_map(|s| s.get("id").and_then(|v| v.as_str()).map(|s| s.to_string()))
                .collect();
            let total = ids.len();
            let mut deleted = 0usize;
            let mut failed = 0usize;
            let mut first_err = String::new();
            for sid in ids {
                match api.delete_session(&sid) {
                    Ok(()) => deleted += 1,
                    Err(e) if e.starts_with("HTTP 404") => deleted += 1,
                    Err(e) => {
                        failed += 1;
                        if first_err.is_empty() {
                            first_err = e;
                        }
                    }
                }
            }
            let remaining = api.all_sessions().map(|v| v.len()).unwrap_or(failed);
            let message = if failed == 0 && remaining == 0 {
                format!("Удалено чатов: {deleted}")
            } else if !first_err.is_empty() {
                format!("Удалено: {deleted} из {total}, ошибок: {failed} ({first_err})")
            } else {
                format!("Удалено: {deleted} из {total}, осталось: {remaining}")
            };
            let _ = cmd_tx.send(Cmd::DeleteAllDone {
                ok: failed == 0 && remaining == 0,
                deleted,
                failed,
                remaining,
                message,
            });
        });
    }

    fn load_models(&mut self) {
        let Some(api) = self.api.clone() else {
            self.emit(Evt::Models(self.free_models.clone()));
            return;
        };
        match api.models() {
            Ok(list) => {
                // Provider display names (DR1XXCode instead of the engine's own
                // name for the default `opencode` provider). Only ask for the
                // provider list once real models exist: right after the engine
                // starts or an MCP server is registered, /api/provider can
                // block while the catalog is being rebuilt.
                let mut provider_names: std::collections::HashMap<String, String> =
                    std::collections::HashMap::new();
                if !list.is_empty() {
                    if let Ok(provs) = api.providers() {
                        for p in &provs {
                            let pid = p.get("id").and_then(|v| v.as_str()).unwrap_or("");
                            let pname = p.get("name").and_then(|v| v.as_str()).unwrap_or(pid);
                            if !pid.is_empty() && !pname.is_empty() {
                                provider_names.insert(pid.to_string(), pname.to_string());
                            }
                        }
                    }
                }
                self.all_models = list.clone();
                let mut catalog: Vec<ModelItem> = Vec::new();
                for m in &list {
                    let id = m.get("id").and_then(|v| v.as_str()).unwrap_or("");
                    let provider = m.get("providerID").and_then(|v| v.as_str()).unwrap_or("");
                    let name = m.get("name").and_then(|v| v.as_str()).unwrap_or(id);
                    if id.is_empty() || provider.is_empty() {
                        continue;
                    }
                    if m.get("enabled").and_then(|v| v.as_bool()) == Some(false) {
                        continue;
                    }
                    let display_provider = if provider == "opencode" {
                        "DR1XXCode".to_string()
                    } else {
                        provider_names
                            .get(provider)
                            .cloned()
                            .unwrap_or_else(|| provider.to_string())
                    };
                    let variants: Vec<String> = m
                        .get("variants")
                        .and_then(|v| v.as_array())
                        .map(|a| {
                            a.iter()
                                .filter_map(|x| {
                                    x.get("id").and_then(|s| s.as_str()).map(|s| s.to_string())
                                })
                                .collect()
                        })
                        .unwrap_or_default();
                    let value = json!({ "id": id, "providerID": provider });
                    let engine_limit = m
                        .pointer("/limit/context")
                        .and_then(|v| v.as_u64())
                        .unwrap_or(200_000);
                    let override_tokens = crate::provider::context_tokens();
                    let limit = if override_tokens > 0 {
                        override_tokens
                    } else {
                        engine_limit
                    };
                    let latest = m.get("latest").and_then(|v| v.as_bool()).unwrap_or(false);
                    catalog.push(ModelItem {
                        label: name.to_string(),
                        name: name.to_string(),
                        value,
                        context_limit: limit,
                        id: id.to_string(),
                        provider_id: provider.to_string(),
                        provider_name: display_provider,
                        variants,
                        variant: None,
                        free: model_is_free(m),
                        latest,
                        provider_rank: if provider == "opencode" { 0 } else { 1 },
                    });
                }
                let has_opencode = catalog.iter().any(|m| m.provider_id == "opencode");
                let mut models: Vec<ModelItem> = if has_opencode && !catalog.is_empty() {
                    catalog
                } else {
                    // No opencode provider in the engine catalog (fresh install
                    // or a config clash): keep our built-in models and append
                    // whatever else the engine knows about.
                    let mut merged = builtin_models();
                    for m in catalog {
                        if !merged
                            .iter()
                            .any(|b| b.id == m.id && b.provider_id == m.provider_id)
                        {
                            merged.push(m);
                        }
                    }
                    merged
                };
                sort_models(&mut models);
                let sig = models
                    .iter()
                    .map(|m| {
                        format!(
                            "{}:{}:{}:{}:{}",
                            m.provider_id, m.id, m.label, m.free as u8, m.variants.join(",")
                        )
                    })
                    .collect::<Vec<_>>()
                    .join("|");
                let changed = sig != self.models_sig;
                self.models_sig = sig;
                self.free_models = models;
                if changed {
                    self.emit(Evt::Models(self.free_models.clone()));
                }
                // The engine rebuilds its provider catalog asynchronously
                // (first start, config reload, runtime MCP registration) and
                // can answer /api/model with an empty list meanwhile. Keep
                // polling for a grace period instead of freezing that empty
                // catalog, otherwise the context-window override would never
                // be applied. Once the deadline passes, settle on whatever the
                // engine reports (e.g. a config with no `opencode` provider).
                let now = Instant::now();
                if list.is_empty() || !has_opencode {
                    let grace = if list.is_empty() {
                        Duration::from_secs(25)
                    } else {
                        Duration::from_secs(5)
                    };
                    let deadline = *self
                        .models_warmup_until
                        .get_or_insert_with(|| now + grace);
                    if now < deadline {
                        self.models_loaded = false;
                    } else {
                        self.models_loaded = true;
                        self.models_warmup_until = None;
                    }
                } else {
                    self.models_loaded = true;
                    self.models_warmup_until = None;
                }
                // First catalog after (re)connect / model switch: make sure
                // the context-window override in opencode.json is up to date.
                self.sync_context_window();
            }
            Err(e) => {
                if self.free_models.is_empty() {
                    self.free_models = builtin_models();
                }
                self.emit(Evt::Models(self.free_models.clone()));
                if self.models_reload_until.is_none() {
                    self.emit(Evt::Toast(format!("Не удалось получить список моделей: {e}")));
                }
            }
        }
    }

    fn default_model(&self) -> Value {
        self.free_models
            .first()
            .map(|m| m.value.clone())
            .unwrap_or_else(|| json!({ "id": "deepseek-v4.1-flash-free", "providerID": "opencode" }))
    }

    fn refresh_sessions(&mut self, force_emit: bool) {
        let Some(api) = self.api.clone() else { return };
        match api.sessions() {
            Ok(list) => {
                let sessions: Vec<SessionItem> = list
                    .iter()
                    .filter_map(|s| {
                        let id = s.get("id").and_then(|v| v.as_str())?.to_string();
                        let title = s
                            .get("title")
                            .and_then(|v| v.as_str())
                            .unwrap_or("")
                            .to_string();
                        let outcome = s
                            .get("outcome")
                            .and_then(|v| v.as_str())
                            .unwrap_or("")
                            .to_string();
                        let updated = s
                            .pointer("/time/updated")
                            .or_else(|| s.pointer("/time/created"))
                            .and_then(|v| v.as_u64())
                            .unwrap_or(0);
                        let directory = s
                            .pointer("/location/directory")
                            .and_then(|v| v.as_str())
                            .unwrap_or("")
                            .to_string();
                        Some(SessionItem {
                            id,
                            title,
                            outcome,
                            updated,
                            directory,
                        })
                    })
                    .collect();
                let sig = sessions
                    .iter()
                    .map(|s| format!("{}:{}:{}:{}", s.id, s.title, s.outcome, s.updated))
                    .collect::<Vec<_>>()
                    .join("|");
                if force_emit || sig != self.sessions_sig {
                    self.sessions_sig = sig;
                    self.sessions = sessions.clone();
                    self.emit(Evt::Sessions(sessions));
                }
            }
            Err(e) => {
                if self.engine_last_err.is_none() {
                    self.toast_throttled(format!("Сессии: {e}"));
                }
            }
        }
    }

    fn refresh_current(&mut self) -> bool {
        let Some(api) = self.api.clone() else { return false };
        let Some(sid) = self.current_sid.clone() else { return false };
        let session = match api.session(&sid) {
            Ok(s) => s,
            Err(e) => {
                if !e.starts_with("HTTP 404") {
                    self.toast_throttled(format!("Сессия: {e}"));
                }
                return false;
            }
        };
        if let Some(dir) = session.pointer("/location/directory").and_then(|v| v.as_str()) {
            self.cur_directory = Some(dir.to_string());
        }
        if let Some(model) = session.get("model").filter(|m| m.is_object()) {
            if model.get("id").and_then(|v| v.as_str()).is_some() {
                self.cur_model = Some(model.clone());
            }
        }
        let raw = match api.recent_messages(&sid, 200) {
            Ok(m) => m,
            Err(e) => {
                self.toast_throttled(format!("Сообщения: {e}"));
                return false;
            }
        };
        let msg_busy = raw
            .last()
            .map(|m| m.get("type").and_then(|v| v.as_str()) != Some("idle"))
            .unwrap_or(false);
        let time_busy = session
            .pointer("/time/busy")
            .and_then(|v| v.as_f64())
            .map(|b| {
                let idle = session
                    .pointer("/time/idle")
                    .and_then(|v| v.as_f64())
                    .unwrap_or(0.0);
                b > idle
            })
            .unwrap_or(false);
        let busy = if self.ignore_stale_busy {
            false
        } else {
            msg_busy || time_busy
        };
        let sig = messages_sig(&raw, busy);
        if sig != self.cur_msgs_sig {
            let was_busy = self.cur_busy;
            self.cur_msgs_sig = sig;
            self.cur_busy = busy;
            self.cur_messages = raw.clone();
            if was_busy && !busy {
                // Pick up freshly spent tokens once the engine settles.
                self.stats_kick_at = Some(Instant::now() + Duration::from_millis(1200));
            }
            let slim: Vec<Value> = raw.iter().map(slim_message).collect();
            self.emit(Evt::Current {
                sid: sid.clone(),
                messages: slim,
                busy,
            });
            self.maybe_auto_rotate(&raw);
            if self.context_sid.as_deref() == Some(sid.as_str()) && !busy {
                self.emit_context(&sid, true);
            }
        }
        true
    }

    fn maybe_auto_rotate(&mut self, raw: &[Value]) {
        let settings = load_settings();
        if !settings.auto_on_limit {
            return;
        }
        let mode = self.shield.mode.clone();
        let busy = match mode.as_str() {
            vpn::MODE_WARP => self.old_rt.busy(),
            vpn::MODE_XVPN => self.shield.xvpn_busy,
            vpn::MODE_NODRAMA => self.shield.drama_busy.is_some(),
            vpn::MODE_OFF => return,
            _ => self.v2_rt.busy(),
        };
        if busy {
            return;
        }
        // Automatic reset only runs while the selected mode is available /
        // active. Otherwise opening the app or an old chat would hijack the
        // engine route used by the Electron app, and old limit errors from
        // past chats would trigger endless resets.
        let active = match mode.as_str() {
            vpn::MODE_WARP => status_of(&self.old_rt, "WARP Direct", false).connected,
            vpn::MODE_XVPN => self.shield.xvpn.installed && self.shield.xvpn.checked,
            vpn::MODE_NODRAMA => self.shield.drama.installed && self.shield.drama.checked,
            vpn::MODE_AUTO => self.engine_ready(),
            vpn::MODE_OFF => false,
            _ => status_of(&self.v2_rt, "WARP Direct V2", false).connected,
        };
        if !active {
            return;
        }
        let Some(_sid) = self.current_sid.clone() else { return };
        let fresh_after = self.started_ms.saturating_sub(1500);
        let mut limit: Option<(String, String)> = None;
        for m in raw.iter().rev() {
            let ty = m.get("type").and_then(|v| v.as_str()).unwrap_or("");
            if ty == "user" {
                break;
            }
            let created = m
                .pointer("/time/created")
                .and_then(|v| v.as_u64())
                .unwrap_or(0);
            // Ignore errors that already existed before this app run.
            if created == 0 || created < fresh_after {
                continue;
            }
            if ty == "idle" && m.get("outcome").and_then(|v| v.as_str()) == Some("failed") {
                if let Some(err) = m.get("error") {
                    if is_limit_error(err) {
                        limit = Some((
                            m.get("id").and_then(|v| v.as_str()).unwrap_or("idle").to_string(),
                            error_message(err),
                        ));
                        break;
                    }
                }
            }
            if ty == "assistant"
                && m.get("finish").and_then(|v| v.as_str()) == Some("error")
            {
                if let Some(err) = m.get("error") {
                    if is_limit_error(err) {
                        limit = Some((
                            m.get("id").and_then(|v| v.as_str()).unwrap_or("asst").to_string(),
                            error_message(err),
                        ));
                        break;
                    }
                }
            }
        }
        let Some((id, msg)) = limit else { return };
        if self.last_auto_limit_id.as_deref() == Some(id.as_str()) {
            return;
        }
        self.last_auto_limit_id = Some(id);
        let sid = self.current_sid.clone().unwrap_or_default();
        match mode.as_str() {
            vpn::MODE_XVPN => {
                self.emit(Evt::Toast(format!(
                    "Лимит бесплатной модели ({msg}). X-VPN перезапускается на TCP и продолжит чат…"
                )));
                self.start_xvpn_action(true, Some(sid));
            }
            vpn::MODE_NODRAMA => {
                self.emit(Evt::Toast(format!(
                    "Лимит бесплатной модели ({msg}). NoDramaVPN переподключается и продолжит чат…"
                )));
                self.start_drama_action("connect", true);
            }
            vpn::MODE_WARP => {
                self.emit(Evt::Toast(format!(
                    "Лимит бесплатной модели ({msg}). WARP Direct меняет IP и продолжит чат…"
                )));
                self.start_old_connect(true, Some(sid));
            }
            vpn::MODE_AUTO => {
                self.emit(Evt::Toast(format!(
                    "Лимит бесплатной модели ({msg}). Auto (WARP + WireGuard) меняет маршрут и продолжит чат…"
                )));
                self.start_auto_rotation(true);
            }
            _ => {
                self.emit(Evt::Toast(format!(
                    "Лимит бесплатной модели ({msg}). WARP Direct V2 меняет IP и продолжит чат…"
                )));
                self.start_v2_rotation(true);
            }
        }
    }

    /// X-VPN pipeline: Restart drives the app to Protocol -> TCP, reconnects
    /// and minimizes the window. `sid` is resumed ("continue") when the
    /// restart succeeded and the action was triggered by a usage limit.
    fn start_xvpn_action(&mut self, resume: bool, sid: Option<String>) {
        if self.shield.xvpn_busy {
            self.emit(Evt::Toast("X-VPN уже выполняется.".to_string()));
            return;
        }
        self.shield.xvpn_busy = true;
        self.shield.xvpn_error = None;
        self.refresh_warp();
        let tx = self.cmd_tx.clone();
        let resume_sid = if resume { sid } else { None };
        thread::spawn(move || {
            let st = vpn::xvpn_restart();
            let ok = st.ok && st.connected;
            let msg = if ok {
                format!(
                    "X-VPN перезапущен на Protocol → {} ({})",
                    st.protocol.clone().unwrap_or_else(|| vpn::XVPN_PROTOCOL.to_string()),
                    if st.changed {
                        "подключён заново"
                    } else {
                        "соединение восстановлено"
                    }
                )
            } else {
                st.error
                    .clone()
                    .unwrap_or_else(|| "X-VPN не подключился.".to_string())
            };
            let _ = tx.send(Cmd::ShieldActionDone {
                mode: vpn::MODE_XVPN.to_string(),
                ok,
                message: msg,
                resume_sid,
                xvpn: Some(st),
                drama: None,
            });
        });
    }

    /// NoDramaVPN pipeline. `restart` = drop the current tunnel first (usage
    /// limit reset), then Connect (Shadow / OpenVPN TCP + Auto).
    fn start_drama_action(&mut self, action: &str, restart: bool) {
        if self.shield.drama_busy.is_some() {
            self.emit(Evt::Toast("NoDramaVPN уже выполняется.".to_string()));
            return;
        }
        self.shield.drama_busy = Some(action.to_string());
        self.shield.drama_error = None;
        self.refresh_warp();
        let tx = self.cmd_tx.clone();
        let action = action.to_string();
        let resume_sid = if restart && action == "connect" {
            self.current_sid.clone()
        } else {
            None
        };
        thread::spawn(move || {
            if action == "connect" && restart {
                let _ = vpn::drama_disconnect();
            }
            let st = if action == "connect" {
                vpn::drama_connect()
            } else {
                vpn::drama_disconnect()
            };
            let ok = st.ok;
            let msg = if ok {
                if action == "connect" {
                    format!(
                        "NoDramaVPN подключён ({}{})",
                        st.protocol.clone().unwrap_or_else(|| "Shadow".to_string()),
                        st.server_name
                            .as_ref()
                            .map(|s| format!(" · {s}"))
                            .unwrap_or_default()
                    )
                } else {
                    "NoDramaVPN отключён".to_string()
                }
            } else {
                st.error
                    .clone()
                    .unwrap_or_else(|| "NoDramaVPN не ответил.".to_string())
            };
            let _ = tx.send(Cmd::ShieldActionDone {
                mode: vpn::MODE_NODRAMA.to_string(),
                ok,
                message: msg,
                resume_sid,
                xvpn: None,
                drama: Some(st),
            });
        });
    }

    fn start_drama_setup(&mut self) {
        if self.shield.drama_busy.is_some() {
            return;
        }
        self.shield.drama_busy = Some("setup".to_string());
        self.shield.drama_error = None;
        self.refresh_warp();
        let tx = self.cmd_tx.clone();
        thread::spawn(move || {
            let (ok, msg, st) = match vpn::drama_setup() {
                Ok(()) => (
                    true,
                    "Помощник NoDramaVPN настроен.".to_string(),
                    Some(vpn::drama_status()),
                ),
                Err(e) => (false, e, None),
            };
            let _ = tx.send(Cmd::ShieldActionDone {
                mode: vpn::MODE_NODRAMA.to_string(),
                ok,
                message: msg,
                resume_sid: None,
                xvpn: None,
                drama: st,
            });
        });
    }

    /// Kick off asynchronous X-VPN / NoDramaVPN status probes (throttled).
    fn spawn_shield_probes(&mut self) {
        let now = Instant::now();
        // While the modal is closed the external apps are probed rarely: the
        // X-VPN bridge drives the UWP app through UI Automation and PowerShell
        // startup is not free. With the modal open we follow the timings of
        // the browser add-on (8 s / 6 s).
        let xvpn_ttl = if self.shield_visible { 8000 } else { 60_000 };
        let drama_ttl = if self.shield_visible { 6000 } else { 20_000 };
        let xvpn_due = self
            .last_xvpn_probe
            .map(|t| t.elapsed() >= Duration::from_millis(xvpn_ttl))
            .unwrap_or(true);
        if !self.xvpn_probing && xvpn_due {
            self.xvpn_probing = true;
            self.last_xvpn_probe = Some(now);
            let tx = self.cmd_tx.clone();
            thread::spawn(move || {
                let st = vpn::xvpn_status();
                let _ = tx.send(Cmd::XvpnProbeDone(st));
            });
        }
        let drama_due = self
            .last_drama_probe
            .map(|t| t.elapsed() >= Duration::from_millis(drama_ttl))
            .unwrap_or(true);
        if !self.drama_probing && drama_due {
            self.drama_probing = true;
            self.last_drama_probe = Some(now);
            let tx = self.cmd_tx.clone();
            thread::spawn(move || {
                let st = vpn::drama_status();
                let _ = tx.send(Cmd::DramaProbeDone(st));
            });
        }
    }

    /// Writes the visible `DR1XXCode-egress.json` mirror (footer note).
    fn write_egress_mirror(&mut self) {
        let mode = self.shield.mode.clone();
        let old = status_of(&self.old_rt, "WARP Direct", false);
        let v2 = status_of(&self.v2_rt, "WARP Direct V2", false);
        let (connected, detail) = match mode.as_str() {
            vpn::MODE_XVPN => (
                self.shield.xvpn.connected,
                self.shield
                    .xvpn
                    .protocol
                    .clone()
                    .unwrap_or_else(|| vpn::XVPN_PROTOCOL.to_string()),
            ),
            vpn::MODE_NODRAMA => (
                self.shield.drama.connected,
                format!(
                    "{} · {}",
                    self.shield
                        .drama
                        .protocol
                        .clone()
                        .unwrap_or_else(|| "Shadow".to_string()),
                    self.shield
                        .drama
                        .location
                        .clone()
                        .unwrap_or_else(|| "Auto".to_string())
                ),
            ),
            vpn::MODE_WARP => (
                old.connected,
                old.current
                    .as_ref()
                    .map(|c| c.ip.clone())
                    .unwrap_or_default(),
            ),
            vpn::MODE_AUTO => (
                v2.connected,
                v2.current
                    .as_ref()
                    .map(|c| format!("{} · {}", c.ip, c.warp))
                    .unwrap_or_else(|| "direct failover".to_string()),
            ),
            vpn::MODE_OFF => (false, "off".to_string()),
            _ => (
                v2.connected,
                v2.current
                    .as_ref()
                    .map(|c| c.ip.clone())
                    .unwrap_or_default(),
            ),
        };
        let sig = format!("{mode}|{connected}|{detail}");
        if sig == self.egress_sig {
            return;
        }
        self.egress_sig = sig;
        let body = json!({
            "app": "DR1XXCode",
            "mode": mode,
            "activeMethod": mode,
            "connected": connected,
            "detail": detail,
            "updatedAt": crate::warp::now_ms(),
        });
        if let Ok(text) = serde_json::to_string_pretty(&body) {
            let _ = std::fs::write(crate::warp::state_dir().join("DR1XXCode-egress.json"), text);
        }
    }

    fn start_v2_rotation(&mut self, resume: bool) {
        let Some(api) = self.api.clone() else {
            self.emit(Evt::Toast("Движок недоступен — нельзя сменить IP.".to_string()));
            return;
        };
        if self.v2_rt.busy() {
            self.emit(Evt::Toast("WARP Direct V2 уже выполняется.".to_string()));
            return;
        }
        let settings: V2Settings = load_settings();
        let pm = choose_probe_model(self.cur_model.as_ref());
        let dir = self.cur_directory.clone().unwrap_or_else(default_dir);
        let resume_sid = if resume { self.current_sid.clone() } else { None };
        let rt = self.v2_rt.clone();
        let tx = self.tx.clone();
        rt.cancel.store(false, Ordering::SeqCst);
        rt.busy.store(true, Ordering::SeqCst);
        rt.set_progress("WARP Direct V2: подготовка...");
        self.refresh_warp();
        thread::spawn(move || {
            let progress = |msg: &str| {
                rt.set_progress(msg);
                let _ = tx.send(Evt::WarpProgress {
                    prefix: V2_PREFIX.to_string(),
                    message: msg.to_string(),
                });
            };
            let res = v2_rotate(
                &rt, &api, &settings, pm, dir, resume_sid, resume, progress,
            );
            match res {
                Ok(info) => {
                    let _ = tx.send(Evt::RotationDone {
                        title: "WARP Direct V2".to_string(),
                        ok: true,
                        message: format!("Новый чистый IP: {}", info.ip),
                    });
                }
                Err(e) => {
                    let _ = tx.send(Evt::RotationDone {
                        title: "WARP Direct V2".to_string(),
                        ok: false,
                        message: e,
                    });
                }
            }
            let _ = tx.send(Evt::WarpPoke);
        });
    }

    fn start_auto_rotation(&mut self, resume: bool) {
        let Some(api) = self.api.clone() else {
            self.emit(Evt::Toast("Движок недоступен — нельзя запустить Auto.".to_string()));
            return;
        };
        if self.v2_rt.busy() {
            self.emit(Evt::Toast("Auto (WARP + WireGuard) уже выполняется.".to_string()));
            return;
        }
        let settings: V2Settings = load_settings();
        let pm = choose_probe_model(self.cur_model.as_ref());
        let dir = self.cur_directory.clone().unwrap_or_else(default_dir);
        let resume_sid = if resume { self.current_sid.clone() } else { None };
        let rt = self.v2_rt.clone();
        let tx = self.tx.clone();
        rt.cancel.store(false, Ordering::SeqCst);
        rt.busy.store(true, Ordering::SeqCst);
        rt.set_progress("Auto (WARP + WireGuard): подготовка...");
        self.refresh_warp();
        thread::spawn(move || {
            let progress = |msg: &str| {
                rt.set_progress(msg);
                let _ = tx.send(Evt::WarpProgress {
                    prefix: V2_PREFIX.to_string(),
                    message: msg.to_string(),
                });
            };
            let res = auto_rotate(
                &rt, &api, &settings, pm, dir, resume_sid, resume, progress,
            );
            match res {
                Ok(info) => {
                    let _ = tx.send(Evt::RotationDone {
                        title: "Auto (WARP + WireGuard)".to_string(),
                        ok: true,
                        message: format!("Активный маршрут: {}", info.ip),
                    });
                }
                Err(e) => {
                    let _ = tx.send(Evt::RotationDone {
                        title: "Auto (WARP + WireGuard)".to_string(),
                        ok: false,
                        message: e,
                    });
                }
            }
            let _ = tx.send(Evt::WarpPoke);
        });
    }

    fn start_old_connect(&mut self, new_profile: bool, resume_sid: Option<String>) {
        let Some(api) = self.api.clone() else {
            self.emit(Evt::Toast("Движок недоступен — нельзя подключить WARP Direct.".to_string()));
            return;
        };
        if self.old_rt.busy() {
            self.emit(Evt::Toast("WARP Direct уже выполняется.".to_string()));
            return;
        }
        let rt = self.old_rt.clone();
        let tx = self.tx.clone();
        rt.cancel.store(false, Ordering::SeqCst);
        rt.busy.store(true, Ordering::SeqCst);
        rt.set_progress("WARP Direct: подготовка...");
        self.refresh_warp();
        thread::spawn(move || {
            let progress = |msg: &str| {
                rt.set_progress(msg);
                let _ = tx.send(Evt::WarpProgress {
                    prefix: OLD_PREFIX.to_string(),
                    message: msg.to_string(),
                });
            };
            let res = old_connect(&rt, &api, new_profile, progress);
            match res {
                Ok(info) => {
                    let mut note = format!("Подключено: {}", info.ip);
                    if let Some(sid) = resume_sid.as_deref() {
                        match api.continue_chat(sid, "warp-direct") {
                            Ok(_) => note.push_str(" · чат продолжен"),
                            Err(e) => note.push_str(&format!(" · чат не продолжился: {e}")),
                        }
                    }
                    let _ = tx.send(Evt::RotationDone {
                        title: "WARP Direct".to_string(),
                        ok: true,
                        message: note,
                    });
                }
                Err(e) => {
                    let _ = tx.send(Evt::RotationDone {
                        title: "WARP Direct".to_string(),
                        ok: false,
                        message: e,
                    });
                }
            }
            let _ = tx.send(Evt::WarpPoke);
        });
    }

    fn refresh_warp(&mut self) {
        let old = status_of(&self.old_rt, "WARP Direct", false);
        let v2 = status_of(&self.v2_rt, "WARP Direct V2", true);
        if let Some(api) = self.api.clone() {
            if let Ok(eg) = api.egress_get() {
                self.egress_json = eg.clone();
                let cfg = eg.get("config").cloned().unwrap_or(Value::Null);
                let active = cfg.get("activeMethod").and_then(|v| v.as_str()).unwrap_or("?");
                let url = cfg.get("warpProxyUrl").and_then(|v| v.as_str()).unwrap_or("");
                let enabled = cfg.get("enabled").and_then(|v| v.as_bool()).unwrap_or(false);
                self.egress_text = if enabled {
                    format!("маршрут движка: {active} {url}")
                } else {
                    format!("маршрут движка: выключен ({active})")
                };
            }
        } else {
            self.egress_text = "движок недоступен".to_string();
            self.egress_json = Value::Null;
        }
        self.spawn_shield_probes();
        self.write_egress_mirror();
        self.emit(Evt::Warp {
            old,
            v2,
            egress: self.egress_text.clone(),
            egress_data: self.egress_json.clone(),
            shield: self.shield.clone(),
        });
    }

    /// Read Auto JB enabled state from the engine and publish it to the UI.
    fn auto_jb_get(&mut self) {
        let Some(api) = self.api.clone() else {
            self.emit(Evt::AutoJbStatus {
                ok: false,
                enabled: false,
                error: None,
            });
            return;
        };
        match api.auto_jb_status() {
            Ok(v) => {
                self.auto_jb_synced = true;
                let enabled = v.get("enabled").and_then(Value::as_bool).unwrap_or(false);
                self.emit(Evt::AutoJbStatus {
                    ok: true,
                    enabled,
                    error: None,
                });
            }
            Err(e) => self.emit(Evt::AutoJbStatus {
                ok: false,
                enabled: false,
                error: Some(crate::api::strip_http_prefix(e)),
            }),
        }
    }

    fn auto_jb_set_enabled(&mut self, enabled: bool) {
        let Some(api) = self.api.clone() else {
            self.emit(Evt::AutoJbStatus {
                ok: false,
                enabled: false,
                error: Some("Движок недоступен.".to_string()),
            });
            return;
        };
        match api.auto_jb_set_enabled(enabled) {
            Ok(v) if v.get("ok").and_then(Value::as_bool).unwrap_or(false) => {
                let enabled = v.get("enabled").and_then(Value::as_bool).unwrap_or(enabled);
                self.emit(Evt::AutoJbStatus {
                    ok: true,
                    enabled,
                    error: None,
                });
            }
            Ok(v) => self.emit(Evt::AutoJbStatus {
                ok: false,
                enabled: false,
                error: Some(
                    v.get("error")
                        .and_then(Value::as_str)
                        .unwrap_or("engine rejected the Auto JB state change")
                        .to_string(),
                ),
            }),
            Err(e) => self.emit(Evt::AutoJbStatus {
                ok: false,
                enabled: false,
                error: Some(crate::api::strip_http_prefix(e)),
            }),
        }
    }

    fn auto_jb_load_content(&mut self) {
        let Some(api) = self.api.clone() else {
            self.emit(Evt::AutoJbContent {
                ok: false,
                content: String::new(),
                default: String::new(),
                custom: false,
                max: 750_000,
                error: Some("Движок недоступен.".to_string()),
            });
            return;
        };
        match api.auto_jb_content() {
            Ok(v) => {
                let content = v.get("content").and_then(Value::as_str).unwrap_or("").to_string();
                let default = v.get("default").and_then(Value::as_str).unwrap_or("").to_string();
                let custom = v.get("custom").and_then(Value::as_bool).unwrap_or(false);
                let max = v
                    .get("max")
                    .and_then(Value::as_u64)
                    .filter(|n| *n > 0)
                    .map(|n| n as usize)
                    .unwrap_or(750_000);
                self.emit(Evt::AutoJbContent {
                    ok: true,
                    content,
                    default,
                    custom,
                    max,
                    error: None,
                });
            }
            Err(e) => self.emit(Evt::AutoJbContent {
                ok: false,
                content: String::new(),
                default: String::new(),
                custom: false,
                max: 750_000,
                error: Some(crate::api::strip_http_prefix(e)),
            }),
        }
    }

    fn emit_auto_jb_save_error(&mut self, reset: bool, error: String) {
        self.emit(Evt::AutoJbSaved {
            ok: false,
            reset,
            content: String::new(),
            custom: false,
            default: String::new(),
            max: 0,
            enabled: None,
            error: Some(error),
        });
    }

    /// `content = None` resets the instruction set to the bundled sheet.
    /// Saving non-empty custom instructions also turns Auto JB on, matching
    /// the old desktop editor.
    fn auto_jb_save_content(&mut self, content: Option<String>) {
        let Some(api) = self.api.clone() else {
            self.emit_auto_jb_save_error(content.is_none(), "Движок недоступен.".to_string());
            return;
        };
        match content {
            None => match api.auto_jb_save_content(json!({ "reset": true })) {
                Ok(v) if v.get("ok").and_then(Value::as_bool).unwrap_or(false) => {
                    let mut content = String::new();
                    let mut default = String::new();
                    let mut custom = false;
                    let mut max = 750_000usize;
                    if let Ok(v) = api.auto_jb_content() {
                        content = v.get("content").and_then(Value::as_str).unwrap_or("").to_string();
                        default = v.get("default").and_then(Value::as_str).unwrap_or("").to_string();
                        custom = v.get("custom").and_then(Value::as_bool).unwrap_or(false);
                        if let Some(n) = v.get("max").and_then(Value::as_u64).filter(|n| *n > 0) {
                            max = n as usize;
                        }
                    }
                    let enabled = api
                        .auto_jb_status()
                        .ok()
                        .and_then(|v| v.get("enabled").and_then(Value::as_bool));
                    self.emit(Evt::AutoJbSaved {
                        ok: true,
                        reset: true,
                        content,
                        custom,
                        default,
                        max,
                        enabled,
                        error: None,
                    });
                }
                Ok(v) => self.emit_auto_jb_save_error(
                    true,
                    crate::api::strip_http_prefix(auto_jb_error_from(&v, "reset failed")),
                ),
                Err(e) => self.emit_auto_jb_save_error(
                    true,
                    crate::api::strip_http_prefix(e),
                ),
            },
            Some(content) => match api.auto_jb_save_content(json!({ "content": content })) {
                Ok(v) if v.get("ok").and_then(Value::as_bool).unwrap_or(false) => {
                    let custom = v.get("custom").and_then(Value::as_bool).unwrap_or(false);
                    let mut enabled = None;
                    if !content.trim().is_empty() {
                        if let Ok(ev) = api.auto_jb_set_enabled(true) {
                            if ev.get("ok").and_then(Value::as_bool).unwrap_or(false) {
                                enabled = ev.get("enabled").and_then(Value::as_bool);
                            }
                        }
                    }
                    self.emit(Evt::AutoJbSaved {
                        ok: true,
                        reset: false,
                        content,
                        custom,
                        default: String::new(),
                        max: 0,
                        enabled,
                        error: None,
                    });
                }
                Ok(v) => self.emit_auto_jb_save_error(
                    false,
                    crate::api::strip_http_prefix(auto_jb_error_from(&v, "save failed")),
                ),
                Err(e) => self.emit_auto_jb_save_error(
                    false,
                    crate::api::strip_http_prefix(e),
                ),
            },
        }
    }

    fn egress_rotate_quick(&mut self) {
        let Some(api) = self.api.clone() else {
            self.emit(Evt::EgressRotated {
                ok: false,
                title: "Egress rotation failed".to_string(),
                description: "Движок недоступен.".to_string(),
            });
            return;
        };
        let tx = self.tx.clone();
        thread::spawn(move || {
            match api.egress_rotate(json!({ "reason": "quick pill rotation" })) {
                Ok(v) => {
                    let ok = v.get("ok").and_then(Value::as_bool).unwrap_or(false);
                    let r = v.get("result").cloned().unwrap_or(Value::Null);
                    let method = r.get("method").and_then(Value::as_str).unwrap_or("");
                    let title = if ok {
                        format!("IP Switched ({})", egress_method_label(method))
                    } else {
                        "IP Switch Failed".to_string()
                    };
                    let from = r.get("fromIp").and_then(Value::as_str).unwrap_or("");
                    let to = r.get("toIp").and_then(Value::as_str).unwrap_or("");
                    let colo = r.get("colo").and_then(Value::as_str).unwrap_or("");
                    let detail = r.get("detail").and_then(Value::as_str).unwrap_or("");
                    let description = if !from.is_empty() && !to.is_empty() && from != to {
                        if colo.is_empty() {
                            format!("{from} → {to}")
                        } else {
                            format!("{from} → {to} ({colo})")
                        }
                    } else if !detail.is_empty() {
                        detail.to_string()
                    } else if !from.is_empty() {
                        format!("{from} → {to}")
                    } else {
                        String::new()
                    };
                    let _ = tx.send(Evt::EgressRotated {
                        ok,
                        title,
                        description,
                    });
                }
                Err(e) => {
                    let _ = tx.send(Evt::EgressRotated {
                        ok: false,
                        title: "Egress rotation failed".to_string(),
                        description: crate::api::strip_http_prefix(e),
                    });
                }
            }
        });
    }

    fn emit_context(&mut self, sid: &str, quiet_if_same: bool) {
        let failed = || self.emit(Evt::ContextFailed(sid.into()));
        let Some(api) = self.api.clone() else { return failed() };
        let session = match api.session(sid) {
            Ok(s) => s,
            Err(_) => return failed(),
        };
        let ctx_items = match api.context(sid) {
            Ok(c) => c,
            Err(_) => return failed(),
        };
        let messages = api
            .recent_messages(sid, 200)
            .unwrap_or_else(|_| self.cur_messages.clone());
        let (limit, label) = self.limit_for_session(&session);
        let mut data = context::compute(&session, &ctx_items, &messages, limit, label);
        data.sid = sid.to_string();
        if quiet_if_same && data.sid == sid && self.last_context_sig == context_sig(&data) {
            return;
        }
        self.last_context_sig = context_sig(&data);
        self.context_sid = Some(sid.to_string());
        self.emit(Evt::Context(data));
    }

    fn limit_for_session(&self, session: &Value) -> (Option<u64>, Option<String>) {
        let override_tokens = crate::provider::context_tokens();
        let model = session
            .get("model")
            .filter(|m| m.is_object())
            .cloned()
            .or_else(|| self.cur_model.clone());
        let mut id = model
            .as_ref()
            .and_then(|m| m.get("id"))
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let mut provider = model
            .as_ref()
            .and_then(|m| m.get("providerID"))
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        if id.is_empty() {
            if let Some(m) = self.free_models.first() {
                id = m.id.clone();
                provider = m.provider_id.clone();
            }
        }
        let short_id = id.rsplit('/').next().unwrap_or(&id).to_string();
        for m in &self.all_models {
            let mid = m.get("id").and_then(|v| v.as_str()).unwrap_or("");
            let mprov = m.get("providerID").and_then(|v| v.as_str()).unwrap_or("");
            if (mid == id || (mid == short_id && !short_id.is_empty()))
                && (provider.is_empty() || mprov == provider)
            {
                let limit = m
                    .pointer("/limit/context")
                    .and_then(|v| v.as_u64())
                    .filter(|n| *n > 0);
                let name = m
                    .get("name")
                    .and_then(|v| v.as_str())
                    .map(|s| s.to_string());
                if limit.is_some() || name.is_some() {
                    let effective = if override_tokens > 0 {
                        Some(override_tokens)
                    } else {
                        limit
                    };
                    return (effective, name);
                }
            }
        }
        for m in &self.free_models {
            if m.id == id || m.id == short_id {
                let effective = if override_tokens > 0 {
                    override_tokens
                } else {
                    m.context_limit
                };
                return (Some(effective), Some(m.label.clone()));
            }
        }
        if override_tokens > 0 {
            return (Some(override_tokens), None);
        }
        (None, None)
    }

    /// Returns false when the worker should stop.
    fn handle(&mut self, cmd: Cmd) -> bool {
        match cmd {
            Cmd::DesktopSetEnabled(enabled) => {
                crate::desktop::set_enabled(enabled);
                self.desktop_state = None;
                self.desktop_last_try = None;
                self.desktop_last_emit = None;
                self.sync_desktop(true);
                self.emit(Evt::Toast(if enabled {
                    "Доступ к рабочему столу включён".to_string()
                } else {
                    "Доступ к рабочему столу выключен".to_string()
                }));
            }
            Cmd::DesktopSync => {
                self.desktop_state = None;
                self.desktop_last_try = None;
                self.sync_desktop(true);
            }
            Cmd::Shutdown => {
                self.old_rt.cancel.store(true, Ordering::SeqCst);
                self.v2_rt.cancel.store(true, Ordering::SeqCst);
                self.old_rt.stop_current();
                self.v2_rt.stop_current();
                if let Some(api) = self.api.clone() {
                    let _ = crate::warp::restore_route(&api);
                }
                return false;
            }
            Cmd::CheckUpdate => {
                let tx = self.tx.clone();
                thread::spawn(move || {
                    let info = updater::fetch_latest();
                    let _ = tx.send(Evt::Update {
                        latest: info.latest,
                        tag: info.tag,
                        url: info.url,
                        newer: info.newer,
                        error: info.error,
                    });
                });
            }
            Cmd::InstallUpdate { url, version } => {
                let tx = self.tx.clone();
                thread::spawn(move || {
                    let dest = updater::installer_path(&version);
                    let ptx = tx.clone();
                    match updater::download(&url, &dest, |p| {
                        let _ = ptx.send(Evt::UpdateProgress(p));
                    }) {
                        Ok(_) => match updater::launch_installer(&dest, &version) {
                            Ok(_) => {
                                let _ = tx.send(Evt::UpdateReady { version });
                            }
                            Err(e) => {
                                let _ = tx.send(Evt::UpdateError(e));
                            }
                        },
                        Err(e) => {
                            let _ = tx.send(Evt::UpdateError(format!(
                                "Не удалось скачать обновление: {e}"
                            )));
                        }
                    }
                });
            }
            Cmd::Refresh => {
                self.check_engine_health();
                if self.api.is_some() {
                    if !self.auto_jb_synced {
                        self.auto_jb_get();
                    }
                    if let Some(until) = self.models_reload_until {
                        if Instant::now() >= until {
                            self.models_reload_until = None;
                            self.last_models_poll = None;
                        }
                    }
                    let poll_due = self
                        .last_models_poll
                        .map(|t| t.elapsed() >= Duration::from_millis(650))
                        .unwrap_or(true);
                    if poll_due && (!self.models_loaded || self.models_reload_until.is_some()) {
                        self.last_models_poll = Some(Instant::now());
                        self.load_models();
                    }
                    let sessions_due = self
                        .last_sessions_poll
                        .map(|t| t.elapsed() >= Duration::from_secs(4))
                        .unwrap_or(true);
                    if sessions_due {
                        self.last_sessions_poll = Some(Instant::now());
                        self.refresh_sessions(false);
                    }
                    self.refresh_current();
                    self.sync_desktop(false);
                    let stale = match self.last_stats {
                        None => true,
                        Some(t) => t.elapsed() >= Duration::from_secs(20),
                    };
                    let kicked = self
                        .stats_kick_at
                        .map(|t| Instant::now() >= t)
                        .unwrap_or(false);
                    if stale || kicked {
                        self.stats_kick_at = None;
                        if self.stats_probing && stale && kicked {
                            // A probe is still running; retry on a later tick.
                            self.stats_kick_at = Some(Instant::now() + Duration::from_millis(800));
                        } else {
                            self.request_stats();
                        }
                    }
                }
                self.refresh_busy.store(false, Ordering::SeqCst);
            }
            Cmd::RefreshWarp => {
                self.refresh_warp();
                self.warp_busy.store(false, Ordering::SeqCst);
            }
            Cmd::SelectSession(sid) => {
                self.set_current(Some(sid.clone()));
                self.cur_msgs_sig.clear();
                self.cur_busy = false;
                self.last_context_sig.clear();
                self.last_auto_limit_id = None;
                self.context_sid = None;
                let mut model = None;
                let mut directory = None;
                if let Some(api) = self.api.clone() {
                    if let Ok(s) = api.session(&sid) {
                        if let Some(m) = s.get("model").filter(|m| m.is_object()) {
                            if m.get("id").and_then(|v| v.as_str()).is_some() {
                                model = Some(m.clone());
                                self.cur_model = Some(m.clone());
                            }
                        }
                        if let Some(d) = s.pointer("/location/directory").and_then(|v| v.as_str()) {
                            directory = Some(d.to_string());
                            self.cur_directory = Some(d.to_string());
                        }
                    }
                }
                self.sync_desktop(false);
                self.emit(Evt::SessionSelected {
                    created: false,
                    sid: sid.clone(),
                    model,
                    directory,
                });
                self.refresh_current();
                self.sync_context_window();
            }
            Cmd::NewSession(model) => {
                let Some(api) = self.api.clone() else {
                    self.emit(Evt::Toast("Движок недоступен.".to_string()));
                    return true;
                };
                let dir = default_dir();
                let body = json!({
                    "title": "Новый чат",
                    "model": model,
                    "location": { "directory": dir }
                });
                match api.create_session(body) {
                    Ok(s) => {
                        let sid = s
                            .get("id")
                            .and_then(|v| v.as_str())
                            .unwrap_or("")
                            .to_string();
                        if sid.is_empty() {
                            self.emit(Evt::Toast("Движок не вернул id новой сессии.".to_string()));
                            return true;
                        }
                        self.set_current(Some(sid.clone()));
                        self.cur_model = Some(model.clone());
                        self.cur_directory = Some(dir.clone());
                        self.cur_msgs_sig.clear();
                        self.cur_messages.clear();
                        self.cur_busy = false;
                        self.last_context_sig.clear();
                        self.last_auto_limit_id = None;
                        self.context_sid = None;
                        self.emit(Evt::SessionSelected {
                            created: true,
                            sid: sid.clone(),
                            model: Some(model),
                            directory: Some(dir),
                        });
                        self.emit(Evt::Current {
                            sid,
                            messages: Vec::new(),
                            busy: false,
                        });
                        self.refresh_sessions(false);
                    }
                    Err(e) => self.emit(Evt::Toast(format!("Не удалось создать чат: {e}"))),
                }
            }
            Cmd::SendPrompt { sid, model, text, files } => {
                let Some(api) = self.api.clone() else {
                    self.emit(Evt::Toast("Движок недоступен.".to_string()));
                    return true;
                };
                let text = text.trim().to_string();
                if text.is_empty() && files.is_empty() {
                    return true;
                }
                let sid = match sid.or_else(|| self.current_sid.clone()) {
                    Some(s) => s,
                    None => {
                        // Create a session on the fly.
                        let dir = default_dir();
                        let body = json!({
                            "title": "Новый чат",
                            "model": model,
                            "location": { "directory": dir }
                        });
                        match api.create_session(body) {
                            Ok(s) => {
                                let new_sid = s
                                    .get("id")
                                    .and_then(|v| v.as_str())
                                    .unwrap_or("")
                                    .to_string();
                                if new_sid.is_empty() {
                                    self.emit(Evt::Toast("Движок не вернул id сессии.".to_string()));
                                    return true;
                                }
                                self.set_current(Some(new_sid.clone()));
                                self.cur_model = Some(model.clone());
                                self.cur_directory = Some(dir.clone());
                                self.cur_msgs_sig.clear();
                                self.last_context_sig.clear();
                                self.emit(Evt::SessionSelected {
                                    created: false,
                                    sid: new_sid.clone(),
                                    model: Some(model.clone()),
                                    directory: Some(dir),
                                });
                                new_sid
                            }
                            Err(e) => {
                                self.emit(Evt::Toast(format!("Не удалось создать чат: {e}")));
                                return true;
                            }
                        }
                    }
                };
                if self.cur_model.as_ref() != Some(&model) {
                    if let Err(e) = api.set_model(&sid, &model) {
                        self.emit(Evt::Toast(format!("Модель: {e}")));
                    } else {
                        self.cur_model = Some(model.clone());
                    }
                }
                // A real turn is starting: stop suppressing persisted busy flags.
                self.ignore_stale_busy = false;
                self.cur_msgs_sig.clear();
                match api.prompt_with_files(&sid, &text, &files) {
                    Ok(_) => {
                        self.cur_msgs_sig.clear();
                    }
                    Err(e) => {
                        self.emit(Evt::Toast(format!("Не удалось отправить: {e}")));
                        let slim: Vec<Value> = self.cur_messages.iter().map(slim_message).collect();
                        self.emit(Evt::Current { sid, messages: slim, busy: false });
                    }
                }
            }
            Cmd::AddProvider { name, base_url, api_key, models } => {
                let Some(api) = self.api.clone() else {
                    self.emit(Evt::ProviderResult {
                        ok: false,
                        message: "Движок недоступен.".to_string(),
                    });
                    return true;
                };
                match crate::provider::add_provider(&name, &base_url, &api_key, &models) {
                    Ok((_id, display)) => {
                        self.models_sig.clear();
                        self.models_reload_until =
                            Some(Instant::now() + Duration::from_secs(10));
                        self.last_models_poll = None;
                        match api.reload_locations() {
                            Ok(_) => self.emit(Evt::ProviderResult {
                                ok: true,
                                message: format!(
                                    "Провайдер «{display}» подключён · моделей: {}",
                                    models.len()
                                ),
                            }),
                            Err(e) => self.emit(Evt::ProviderResult {
                                ok: false,
                                message: format!(
                                    "Провайдер записан в opencode.json, но движок не перечитал конфиг: {e}"
                                ),
                            }),
                        }
                    }
                    Err(e) => self.emit(Evt::ProviderResult {
                        ok: false,
                        message: e,
                    }),
                }
            }
            Cmd::RemoveProvider { id } => {
                let Some(api) = self.api.clone() else {
                    self.emit(Evt::ProviderResult {
                        ok: false,
                        message: "Движок недоступен.".to_string(),
                    });
                    return true;
                };
                match crate::provider::remove_provider(&id) {
                    Ok(display) => {
                        if let Err(e) = api.reload_locations() {
                            self.emit(Evt::ProviderResult {
                                ok: false,
                                message: format!(
                                    "Удалён из opencode.json, но движок не перечитал конфиг: {e}"
                                ),
                            });
                            return true;
                        }
                        self.models_sig.clear();
                        self.models_reload_until =
                            Some(Instant::now() + Duration::from_secs(10));
                        self.last_models_poll = None;
                        self.emit(Evt::ProviderResult {
                            ok: true,
                            message: format!("Провайдер «{display}» удалён"),
                        });
                    }
                    Err(e) => self.emit(Evt::ProviderResult {
                        ok: false,
                        message: e,
                    }),
                }
            }
            Cmd::StopSession => {
                if let (Some(api), Some(sid)) = (self.api.clone(), self.current_sid.clone()) {
                    if let Err(e) = api.interrupt(&sid) {
                        self.emit(Evt::Toast(format!("Стоп: {e}")));
                    }
                }
            }
            Cmd::SetModel(model) => {
                self.cur_model = Some(model.clone());
                self.refresh_warp();
                self.sync_context_window();
            }
            Cmd::DeleteAllSessions => self.start_delete_all(),
            Cmd::DeleteAllDone {
                ok,
                deleted,
                failed,
                remaining,
                message,
            } => {
                self.delete_all_running = false;
                if ok {
                    self.set_current(None);
                    self.cur_msgs_sig.clear();
                    self.cur_busy = false;
                    self.cur_messages.clear();
                    self.cur_model = None;
                    self.cur_directory = None;
                    self.context_sid = None;
                    self.last_context_sig.clear();
                    self.last_auto_limit_id = None;
                    self.last_sessions_poll = Some(Instant::now());
                    self.sessions.clear();
                    self.sessions_sig = "deleted-all".to_string();
                    self.emit(Evt::Sessions(Vec::new()));
                    self.emit(Evt::Current {
                        sid: String::new(),
                        messages: Vec::new(),
                        busy: false,
                    });
                } else {
                    self.last_sessions_poll = None;
                    self.refresh_sessions(true);
                }
                self.emit(Evt::DeleteAllDone {
                    ok,
                    deleted,
                    failed,
                    remaining,
                    message,
                });
            }
            Cmd::SetContextWindow(tokens) => {
                match crate::provider::set_context_tokens(tokens) {
                    Ok(()) => {
                        self.sync_context_window();
                        self.last_context_sig.clear();
                        if let Some(sid) = self.context_sid.clone() {
                            self.emit_context(&sid, false);
                        }
                        self.emit(Evt::Toast(if tokens == 0 {
                            "Окно контекста: значение движка по умолчанию".to_string()
                        } else {
                            format!(
                                "Окно контекста: {} токенов (запросы тяжелее; при ошибке переполнения контекста — «Сброс»)",
                                tokens
                            )
                        }));
                    }
                    Err(e) => self.emit(Evt::Toast(format!("Окно контекста: {e}"))),
                }
            }
            Cmd::LoadContext { sid } => {
                let sid = sid.or_else(|| self.current_sid.clone());
                if let Some(sid) = sid {
                    self.context_sid = Some(sid.clone());
                    self.emit_context(&sid, false);
                } else {
                    self.emit(Evt::Toast("Сначала выберите чат.".to_string()));
                }
            }
            Cmd::AutoJbGet => self.auto_jb_get(),
            Cmd::AutoJbSetEnabled(enabled) => self.auto_jb_set_enabled(enabled),
            Cmd::AutoJbLoadContent => self.auto_jb_load_content(),
            Cmd::AutoJbSaveContent { content } => self.auto_jb_save_content(content),
            Cmd::EgressRotate => self.egress_rotate_quick(),
            Cmd::WarpOldConnect { new_profile } => self.start_old_connect(new_profile, None),
            Cmd::WarpOldDisconnect => {
                if let Some(api) = self.api.clone() {
                    match warp_disconnect(&self.old_rt, &api) {
                        Ok(_) => self.emit(Evt::Toast("WARP Direct отключён.".to_string())),
                        Err(e) => self.emit(Evt::Toast(format!("WARP Direct: {e}"))),
                    }
                } else {
                    let _ = self.old_rt.stop_current();
                }
                self.refresh_warp();
            }
            Cmd::WarpV2Rotate => self.start_v2_rotation(false),
            Cmd::WarpV2Disconnect => {
                if let Some(api) = self.api.clone() {
                    match warp_disconnect(&self.v2_rt, &api) {
                        Ok(_) => self.emit(Evt::Toast("WARP Direct V2 отключается...".to_string())),
                        Err(e) => self.emit(Evt::Toast(format!("WARP Direct V2: {e}"))),
                    }
                } else {
                    let _ = self.v2_rt.stop_current();
                }
                self.refresh_warp();
            }
            Cmd::WarpV2Cancel => {
                warp_cancel(&self.v2_rt);
                self.refresh_warp();
            }
            Cmd::WarpV2SaveSettings(settings) => {
                let s = settings.normalized();
                match save_settings(&s) {
                    Ok(_) => {
                        self.emit(Evt::Toast("Настройки WARP Direct V2 сохранены.".to_string()));
                    }
                    Err(e) => self.emit(Evt::Toast(e)),
                }
                self.refresh_warp();
            }
            Cmd::WarpV2ForgetUsed => {
                if self.v2_rt.busy() {
                    self.emit(Evt::Toast(
                        "Нельзя очистить список, пока идёт смена IP.".to_string(),
                    ));
                } else {
                    match forget_used() {
                        Ok(_) => self.emit(Evt::Toast(
                            "Список использованных IP очищен — можно использовать их снова."
                                .to_string(),
                        )),
                        Err(e) => self.emit(Evt::Toast(e)),
                    }
                }
                self.refresh_warp();
            }
            Cmd::ShieldSetMode(mode) => {
                let prefs = vpn::ShieldPrefs { mode }.normalized();
                match vpn::save_shield_prefs(&prefs) {
                    Ok(_) => {
                        self.shield.mode = prefs.mode.clone();
                        // Probe the newly selected mode right away.
                        if prefs.mode == vpn::MODE_XVPN {
                            self.last_xvpn_probe = None;
                        }
                        if prefs.mode == vpn::MODE_NODRAMA {
                            self.last_drama_probe = None;
                        }
                    }
                    Err(e) => self.emit(Evt::Toast(e)),
                }
                self.refresh_warp();
            }
            Cmd::ShieldResetNow => {
                if !self.engine_ready() {
                    self.emit(Evt::Toast(
                        "Движок ещё не готов — подождите пару секунд".to_string(),
                    ));
                    return true;
                }
                let mode = self.shield.mode.clone();
                match mode.as_str() {
                    vpn::MODE_XVPN => self.start_xvpn_action(true, self.current_sid.clone()),
                    vpn::MODE_NODRAMA => self.start_drama_action("connect", true),
                    vpn::MODE_WARP => self.start_old_connect(true, self.current_sid.clone()),
                    vpn::MODE_AUTO => self.start_auto_rotation(true),
                    vpn::MODE_OFF => self.emit(Evt::Toast(
                        "Shield выключен — включите режим в окне Usage Shield.".to_string(),
                    )),
                    _ => self.start_v2_rotation(true),
                }
            }
            Cmd::ShieldConnectNow => {
                if !self.engine_ready()
                    && matches!(
                        self.shield.mode.as_str(),
                        vpn::MODE_WARP | vpn::MODE_WARP_V2 | vpn::MODE_AUTO
                    )
                {
                    self.emit(Evt::Toast(
                        "Движок ещё не готов — подождите пару секунд".to_string(),
                    ));
                    return true;
                }
                let mode = self.shield.mode.clone();
                match mode.as_str() {
                    vpn::MODE_XVPN => self.start_xvpn_action(false, None),
                    vpn::MODE_NODRAMA => self.start_drama_action("connect", false),
                    vpn::MODE_WARP => {
                        let connected = status_of(&self.old_rt, "WARP Direct", false).connected;
                        if connected || self.old_rt.busy() {
                            self.emit(Evt::Toast(
                                "WARP Direct уже подключён — проверяю соединение…".to_string(),
                            ));
                            self.refresh_warp();
                        } else {
                            self.start_old_connect(false, None);
                        }
                    }
                    vpn::MODE_OFF => {
                        self.emit(Evt::Toast(
                            "Shield выключен — выберите режим в окне Usage Shield.".to_string(),
                        ));
                    }
                    vpn::MODE_AUTO => {
                        if self.v2_rt.busy() {
                            return true;
                        }
                        let connected =
                            status_of(&self.v2_rt, "Auto (WARP + WireGuard)", false).connected;
                        if connected {
                            self.emit(Evt::Toast(
                                "Auto уже подключён — проверяю соединение…".to_string(),
                            ));
                            self.refresh_warp();
                        } else {
                            self.start_auto_rotation(false);
                        }
                    }
                    _ => {
                        if self.v2_rt.busy() {
                            return true;
                        }
                        let connected =
                            status_of(&self.v2_rt, "WARP Direct V2", false).connected;
                        if connected {
                            self.emit(Evt::Toast(
                                "WARP Direct V2 уже подключён — проверяю соединение…".to_string(),
                            ));
                            self.refresh_warp();
                        } else {
                            self.start_v2_rotation(false);
                        }
                    }
                }
            }
            Cmd::ShieldDisconnect => {
                let mode = self.shield.mode.clone();
                match mode.as_str() {
                    vpn::MODE_NODRAMA => self.start_drama_action("disconnect", false),
                    vpn::MODE_WARP => {
                        if let Some(api) = self.api.clone() {
                            match warp_disconnect(&self.old_rt, &api) {
                                Ok(_) => self.emit(Evt::Toast("WARP Direct отключён.".to_string())),
                                Err(e) => self.emit(Evt::Toast(format!("WARP Direct: {e}"))),
                            }
                        } else {
                            let _ = self.old_rt.stop_current();
                        }
                        self.refresh_warp();
                    }
                    vpn::MODE_OFF => {}
                    vpn::MODE_WARP_V2 | vpn::MODE_AUTO => {
                        if let Some(api) = self.api.clone() {
                            match warp_disconnect(&self.v2_rt, &api) {
                                Ok(_) => self.emit(Evt::Toast(
                                    "WARP Direct V2 отключается...".to_string(),
                                )),
                                Err(e) => {
                                    self.emit(Evt::Toast(format!("WARP Direct V2: {e}")))
                                }
                            }
                        } else {
                            let _ = self.v2_rt.stop_current();
                        }
                        self.refresh_warp();
                    }
                    _ => {
                        self.emit(Evt::Toast(
                            "X-VPN отключается только перезапуском (кнопка Connect / Reset)."
                                .to_string(),
                        ));
                    }
                }
            }
            Cmd::StatsDone(stats) => {
                self.stats_probing = false;
                if let Some(st) = stats {
                    if self.stats.as_ref() != Some(&st) {
                        self.stats = Some(st.clone());
                        self.emit(Evt::Stats(st));
                    }
                }
            }
            Cmd::DramaSetup => self.start_drama_setup(),
            Cmd::ShieldVisible(visible) => {
                let was = self.shield_visible;
                self.shield_visible = visible;
                if visible && !was {
                    // Fresh status as soon as the modal opens.
                    self.last_xvpn_probe = None;
                    self.last_drama_probe = None;
                    self.refresh_warp();
                }
            }
            Cmd::XvpnProbeDone(st) => {
                self.xvpn_probing = false;
                self.shield.xvpn_error = if st.error.is_some() {
                    st.error.clone()
                } else {
                    None
                };
                self.shield.xvpn = st;
                self.last_xvpn_probe = Some(Instant::now());
                self.refresh_warp();
            }
            Cmd::DramaProbeDone(st) => {
                self.drama_probing = false;
                self.shield.drama = st;
                self.last_drama_probe = Some(Instant::now());
                self.refresh_warp();
            }
            Cmd::ShieldActionDone {
                mode,
                ok,
                message,
                resume_sid,
                xvpn,
                drama,
            } => {
                let mut final_msg = message;
                if mode == vpn::MODE_XVPN {
                    self.shield.xvpn_busy = false;
                    if let Some(st) = xvpn {
                        self.shield.xvpn_error = if st.error.is_some() {
                            st.error.clone()
                        } else {
                            None
                        };
                        self.shield.xvpn = st;
                        self.last_xvpn_probe = Some(Instant::now());
                    }
                } else if mode == vpn::MODE_NODRAMA {
                    self.shield.drama_busy = None;
                    if let Some(st) = drama {
                        if !st.ok && st.error.is_some() {
                            self.shield.drama_error = st.error.clone();
                        } else {
                            self.shield.drama_error = None;
                        }
                        self.shield.drama = st;
                        self.last_drama_probe = Some(Instant::now());
                    } else {
                        if !ok {
                            self.shield.drama_error = Some(final_msg.clone());
                        }
                        self.last_drama_probe = None;
                    }
                }
                if ok {
                    if let (Some(sid), Some(api)) =
                        (resume_sid.as_deref(), self.api.clone())
                    {
                        match api.continue_chat(sid, &mode) {
                            Ok(_) => final_msg.push_str(" · чат продолжен"),
                            Err(e) => {
                                final_msg.push_str(&format!(" · чат не продолжился: {e}"))
                            }
                        }
                    }
                }
                let title = if mode == vpn::MODE_XVPN {
                    "X-VPN"
                } else {
                    "NoDramaVPN"
                };
                self.emit(Evt::ShieldDone {
                    title: title.to_string(),
                    ok,
                    message: final_msg,
                });
                self.refresh_warp();
            }
        }
        true
    }

    fn engine_ready(&self) -> bool {
        self.api.is_some()
    }
}

fn auto_jb_error_from(v: &Value, fallback: &str) -> String {
    v.get("error")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .unwrap_or(fallback)
        .to_string()
}

fn egress_method_label(method: &str) -> &'static str {
    match method {
        "wireguard" => "WireGuard",
        "ssh-tunnel" => "SSH",
        "cloudflare-worker" => "CF Proxy",
        "cloudflare-warp" => "WARP",
        "proxy-pool" => "Proxy Pool",
        "tor" => "Tor",
        "auto" => "Auto",
        _ => "Direct",
    }
}

/// Read `info.id` from the beginning of a prepared `session.import` body.
fn import_file_session_id(path: &std::path::Path) -> Option<String> {
    use std::io::Read;
    let mut f = std::fs::File::open(path).ok()?;
    let mut buf = vec![0u8; 16 * 1024];
    let n = f.read(&mut buf).ok()?;
    buf.truncate(n);
    let head = String::from_utf8_lossy(&buf);
    let info = head.find("\"info\"")?;
    let rest = &head[info..];
    let id_key = rest.find("\"id\"")?;
    let after = &rest[id_key + 4..];
    let colon = after.find(':')?;
    let after_colon = after[colon + 1..].trim_start();
    let after_quote = after_colon.strip_prefix('"')?;
    let end = after_quote.find('"')?;
    let id = &after_quote[..end];
    if id.is_empty() {
        None
    } else {
        Some(id.to_string())
    }
}

pub fn default_dir() -> String {
    if let Some(home) = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")) {
        let docs = std::path::PathBuf::from(&home).join("Documents");
        if docs.is_dir() {
            return docs.display().to_string();
        }
        return std::path::PathBuf::from(home).display().to_string();
    }
    std::env::current_dir()
        .map(|p| p.display().to_string())
        .unwrap_or_else(|_| ".".to_string())
}

fn messages_sig(raw: &[Value], busy: bool) -> String {
    let mut h = DefaultHasher::new();
    busy.hash(&mut h);
    for m in raw {
        m.get("id").and_then(|v| v.as_str()).unwrap_or("").hash(&mut h);
        m.get("type").and_then(|v| v.as_str()).unwrap_or("").hash(&mut h);
        m.get("finish").and_then(|v| v.as_str()).unwrap_or("").hash(&mut h);
        m.get("outcome").and_then(|v| v.as_str()).unwrap_or("").hash(&mut h);
        m.pointer("/time/created").and_then(|v| v.as_u64()).unwrap_or(0).hash(&mut h);
        if let Some(e) = m.get("error") {
            e.get("type").and_then(|v| v.as_str()).unwrap_or("").hash(&mut h);
            e.get("message").and_then(|v| v.as_str()).unwrap_or("").hash(&mut h);
        }
        if let Some(c) = m.get("content").and_then(|v| v.as_array()) {
            c.len().hash(&mut h);
            for part in c {
                part.get("type").and_then(|v| v.as_str()).unwrap_or("").hash(&mut h);
                part.get("name").and_then(|v| v.as_str()).unwrap_or("").hash(&mut h);
                part.pointer("/state/status").and_then(|v| v.as_str()).unwrap_or("").hash(&mut h);
                let len = part
                    .get("text")
                    .and_then(|v| v.as_str())
                    .map(|s| s.len())
                    .or_else(|| {
                        part.pointer("/state/content")
                            .map(|v| v.to_string().len())
                    })
                    .unwrap_or(0);
                len.hash(&mut h);
            }
        }
    }
    format!("{:x}", h.finish())
}

fn context_sig(d: &ContextData) -> String {
    let mut s = format!(
        "{}:{}:{}:{}:{}:{}",
        d.sid,
        d.measured,
        d.limit,
        d.buckets.len(),
        d.steps.len(),
        d.cache_read
    );
    for b in &d.buckets {
        s.push_str(&format!("|{}:{}", b.id, b.tokens));
    }
    s
}

fn truncate_str(s: &str, max_chars: usize) -> Value {
    if s.chars().count() <= max_chars {
        Value::String(s.to_string())
    } else {
        let cut: String = s.chars().take(max_chars).collect();
        Value::String(format!("{cut}\n… [обрезано для отображения]"))
    }
}

fn slim_value(v: &Value, max_chars: usize) -> Value {
    match v {
        Value::String(s) => truncate_str(s, max_chars),
        Value::Array(a) => Value::Array(a.iter().map(|x| slim_value(x, max_chars)).collect()),
        Value::Object(o) => {
            let mut out = serde_json::Map::new();
            for (k, val) in o {
                // metadata can be huge and is not needed by the chat renderer
                if k == "metadata" {
                    continue;
                }
                out.insert(k.clone(), slim_value(val, max_chars));
            }
            Value::Object(out)
        }
        other => other.clone(),
    }
}

fn slim_message(m: &Value) -> Value {
    match m {
        Value::Object(o) => {
            let mut out = serde_json::Map::new();
            for (k, v) in o {
                match k.as_str() {
                    "metadata" => {}
                    "content" | "files" | "error" => {
                        out.insert(k.clone(), slim_value(v, 6000));
                    }
                    "text" => {
                        out.insert(k.clone(), slim_value(v, 12000));
                    }
                    _ => {
                        out.insert(k.clone(), slim_value(v, 6000));
                    }
                }
            }
            Value::Object(out)
        }
        other => other.clone(),
    }
}
