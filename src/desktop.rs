// Desktop control: a local stdio MCP server (`DR1XXCode.exe --desktop-mcp`)
// that gives the engine's model eyes and hands on the desktop — screenshots,
// mouse move / click / drag / scroll, Unicode typing, hotkeys, clipboard,
// window listing / focusing and launching apps. Codex-style computer use for
// DR1XXCode, registered at runtime through the engine's experimental MCP API
// (never touching opencode.json).
//
// stdout is the MCP JSON-RPC channel: every diagnostic goes to stderr / the
// activity log in the app data directory.

use base64::Engine as _;
use serde_json::{json, Value};
use std::io::{BufRead, Read, Seek, Write};

pub const SERVER_NAME: &str = "desktop-control";
pub const TOOL_PREFIX: &str = "desktop_control";

pub fn data_dir() -> std::path::PathBuf {
    if let Some(d) = std::env::var_os("DR1XXCODE_DATA_DIR") {
        return std::path::PathBuf::from(d);
    }
    if let Some(d) = std::env::var_os("APPDATA") {
        return std::path::PathBuf::from(d).join("DR1XXCode");
    }
    if let Some(h) = std::env::var_os("HOME") {
        return std::path::PathBuf::from(h)
            .join(".config")
            .join("DR1XXCode");
    }
    std::path::PathBuf::from(".dr1xxcode")
}

fn settings_path() -> std::path::PathBuf {
    data_dir().join("desktop-control.json")
}

fn log_path() -> std::path::PathBuf {
    data_dir().join("desktop-control.log")
}

fn pending_path() -> std::path::PathBuf {
    data_dir().join("desktop-control-pending.json")
}

fn decision_path() -> std::path::PathBuf {
    data_dir().join("desktop-control-decision.json")
}

fn stop_path() -> std::path::PathBuf {
    data_dir().join("desktop-control-stop.json")
}

#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
#[serde(default)]
struct DesktopSettings {
    enabled: Option<bool>,
    /// Executable basenames (lowercase) the user allowed ("Always allow").
    allowed_apps: Vec<String>,
}

fn read_settings() -> DesktopSettings {
    std::fs::read_to_string(settings_path())
        .ok()
        .and_then(|raw| {
            serde_json::from_str::<DesktopSettings>(raw.trim_start_matches('\u{feff}')).ok()
        })
        .unwrap_or(DesktopSettings {
            enabled: None,
            allowed_apps: Vec::new(),
        })
}

fn write_settings(settings: &DesktopSettings) -> Result<(), String> {
    let dir = data_dir();
    std::fs::create_dir_all(&dir).map_err(|e| format!("папка настроек: {e}"))?;
    let mut data = serde_json::to_vec_pretty(settings).map_err(|e| e.to_string())?;
    data.push(b'\n');
    std::fs::write(settings_path(), data).map_err(|e| format!("desktop-control.json: {e}"))
}

/// Desktop control is on by default; users can switch it off in the
/// "Рабочий стол" page of DR1XXCode.
pub fn is_enabled() -> bool {
    read_settings().enabled.unwrap_or(true)
}

pub fn set_enabled(enabled: bool) {
    let mut settings = read_settings();
    settings.enabled = Some(enabled);
    let _ = write_settings(&settings);
}

/// Apps the user permanently allowed ("Always allow").
pub fn allowed_apps() -> Vec<String> {
    let mut list = read_settings().allowed_apps;
    list.sort();
    list.dedup();
    list
}

pub fn allow_app(app: &str) {
    let app = app.trim().to_lowercase();
    if app.is_empty() {
        return;
    }
    let mut settings = read_settings();
    if !settings.allowed_apps.iter().any(|a| a == &app) {
        settings.allowed_apps.push(app);
        let _ = write_settings(&settings);
    }
}

pub fn is_app_allowed(app: &str) -> bool {
    let app = app.trim().to_lowercase();
    read_settings().allowed_apps.iter().any(|a| a == &app)
}

/// Revoke a permanent app permission. Returns true when it was present.
pub fn revoke_app(app: &str) -> bool {
    let app = app.trim().to_lowercase();
    let mut settings = read_settings();
    let before = settings.allowed_apps.len();
    settings.allowed_apps.retain(|a| a != &app);
    let removed = settings.allowed_apps.len() != before;
    if removed {
        let _ = write_settings(&settings);
    }
    removed
}

/// A permission / dangerous-action prompt waiting for the user's decision in
/// the DR1XXCode "Рабочий стол" page.
#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct PendingRequest {
    pub id: String,
    /// "permission" (first access to an app) or "confirm" (dangerous action).
    pub kind: String,
    pub app: String,
    pub title: String,
    pub tool: String,
    pub action: String,
    pub detail: String,
    pub reason: String,
    pub created_ms: u64,
}

/// Currently pending prompt (ignored when older than 10 minutes).
pub fn read_pending() -> Option<PendingRequest> {
    let raw = std::fs::read_to_string(pending_path()).ok()?;
    let req: PendingRequest =
        serde_json::from_str(raw.trim_start_matches('\u{feff}')).ok()?;
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0);
    if req.created_ms > 0 && now.saturating_sub(req.created_ms) > 10 * 60 * 1000 {
        return None;
    }
    if req.id.is_empty() {
        return None;
    }
    Some(req)
}

fn write_decision(id: &str, decision: &str) {
    let dir = data_dir();
    let _ = std::fs::create_dir_all(&dir);
    let body = json!({
        "id": id,
        "decision": decision,
        "ts_ms": std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0),
    });
    if let Ok(data) = serde_json::to_vec(&body) {
        let _ = std::fs::write(decision_path(), data);
    }
}

/// Answer a pending prompt from the UI: "once", "always" or "deny".
pub fn decide_pending(id: &str, decision: &str) -> bool {
    let Some(req) = read_pending() else {
        return false;
    };
    if req.id != id {
        return false;
    }
    if decision == "always" && req.kind == "permission" && !req.app.is_empty() {
        allow_app(&req.app);
    }
    write_decision(id, decision);
    true
}

/// Emergency stop: blocks further desktop tool calls and aborts any pending
/// permission prompt immediately.
pub fn request_stop() {
    let dir = data_dir();
    let _ = std::fs::create_dir_all(&dir);
    let body = json!({
        "stopped": true,
        "ts_ms": std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0),
    });
    if let Ok(data) = serde_json::to_vec(&body) {
        let _ = std::fs::write(stop_path(), data);
    }
    if let Some(req) = read_pending() {
        write_decision(&req.id, "deny");
    }
}

pub fn stop_requested() -> bool {
    stop_path().exists()
}

pub fn stop_ts_ms() -> Option<u64> {
    let raw = std::fs::read_to_string(stop_path()).ok()?;
    let v: Value = serde_json::from_str(&raw).ok()?;
    v.get("ts_ms").and_then(|x| x.as_u64())
}

pub fn clear_stop() {
    let _ = std::fs::remove_file(stop_path());
}

/// Last `limit` lines of the desktop-control activity log (newest last).
pub fn read_log(limit: usize) -> Vec<String> {
    let path = log_path();
    let Ok(mut f) = std::fs::File::open(&path) else {
        return Vec::new();
    };
    let len = f.metadata().map(|m| m.len()).unwrap_or(0);
    let start = len.saturating_sub(96 * 1024);
    let _ = f.seek(std::io::SeekFrom::Start(start));
    let mut buf = Vec::new();
    let _ = f.read_to_end(&mut buf);
    let text = String::from_utf8_lossy(&buf);
    let mut lines: Vec<String> = text
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| l.to_string())
        .collect();
    if start > 0 && !lines.is_empty() {
        lines.remove(0); // may be a partial line
    }
    if lines.len() > limit {
        lines = lines.split_off(lines.len() - limit);
    }
    lines
}

pub fn clear_log() {
    let _ = std::fs::write(log_path(), "");
}

fn log_action(tool: &str, detail: &str) {
    let dir = data_dir();
    let _ = std::fs::create_dir_all(&dir);
    let path = log_path();
    if let Ok(meta) = std::fs::metadata(&path) {
        if meta.len() > 256 * 1024 {
            let old = data_dir().join("desktop-control.log.old");
            let _ = std::fs::remove_file(&old);
            let _ = std::fs::rename(&path, &old);
        }
    }
    let stamp = chrono::Local::now().format("%Y-%m-%d %H:%M:%S");
    let line = format!("[{stamp}] {tool} {detail}\n");
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&path) {
        let _ = f.write_all(line.as_bytes());
    }
}

// ---------------------------------------------------------------------------
// MCP stdio server
// ---------------------------------------------------------------------------

struct ToolResult {
    content: Vec<Value>,
    is_error: bool,
    /// Set when the engine should be able to call `desktop_control_<tool>`
    /// quickly without scanning the full list again.
    _hint: Option<&'static str>,
}

impl ToolResult {
    fn text(text: impl Into<String>) -> Self {
        Self {
            content: vec![json!({ "type": "text", "text": text.into() })],
            is_error: false,
            _hint: None,
        }
    }

    fn error(text: impl Into<String>) -> Self {
        Self {
            content: vec![json!({ "type": "text", "text": text.into() })],
            is_error: true,
            _hint: None,
        }
    }

    fn with_image(mut self, jpeg: &[u8]) -> Self {
        let data = base64::engine::general_purpose::STANDARD.encode(jpeg);
        self.content.push(json!({
            "type": "image",
            "data": data,
            "mimeType": "image/jpeg"
        }));
        self
    }
}

fn emit(v: Value) -> bool {
    let stdout = std::io::stdout();
    let mut out = stdout.lock();
    if writeln!(out, "{}", v).is_err() {
        return false;
    }
    out.flush().is_ok()
}

fn emit_err(id: Value, code: i32, message: &str) -> bool {
    emit(json!({
        "jsonrpc": "2.0",
        "id": id,
        "error": { "code": code, "message": message }
    }))
}

/// Entry point for `DR1XXCode.exe --desktop-mcp`. Blocks until stdin closes.
pub fn run_mcp_server() {
    #[cfg(windows)]
    imp::init_dpi();
    let stdin = std::io::stdin();
    let mut reader = std::io::BufReader::new(stdin.lock());
    let mut line = String::new();
    loop {
        line.clear();
        match reader.read_line(&mut line) {
            Ok(0) => break,
            Ok(_) => {}
            Err(_) => break,
        }
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let req: Value = match serde_json::from_str(trimmed) {
            Ok(v) => v,
            Err(_) => {
                if !emit_err(Value::Null, -32700, "Parse error") {
                    break;
                }
                continue;
            }
        };
        let Some(resp) = handle_rpc(&req) else {
            continue;
        };
        if !emit(resp) {
            break;
        }
    }
}

fn handle_rpc(req: &Value) -> Option<Value> {
    let id = req.get("id").cloned();
    let method = req.get("method").and_then(|v| v.as_str()).unwrap_or("");
    // Notifications carry no id and must not receive a response.
    let id = id?;
    let reply = |result: Value| {
        json!({ "jsonrpc": "2.0", "id": id, "result": result })
    };
    match method {
        "initialize" => {
            let requested = req
                .pointer("/params/protocolVersion")
                .and_then(|v| v.as_str())
                .unwrap_or("2025-06-18");
            Some(reply(json!({
                "protocolVersion": requested,
                "capabilities": { "tools": {} },
                "serverInfo": {
                    "name": "dr1xx-desktop",
                    "version": env!("CARGO_PKG_VERSION")
                },
                "instructions": INSTRUCTIONS
            })))
        }
        "ping" => Some(reply(json!({}))),
        "tools/list" => Some(reply(json!({ "tools": tool_defs() }))),
        "tools/call" => {
            let name = req
                .pointer("/params/name")
                .and_then(|v| v.as_str())
                .unwrap_or("");
            let args = req
                .pointer("/params/arguments")
                .cloned()
                .unwrap_or_else(|| json!({}));
            let outcome = dispatch_tool(name, &args);
            Some(reply(json!({
                "content": outcome.content,
                "isError": outcome.is_error
            })))
        }
        "resources/list" => Some(reply(json!({ "resources": [] }))),
        "prompts/list" => Some(reply(json!({ "prompts": [] }))),
        other => Some(json!({
            "jsonrpc": "2.0",
            "id": id,
            "error": { "code": -32601, "message": format!("Method not found: {other}") }
        })),
    }
}

const INSTRUCTIONS: &str = "Desktop control for the user's real computer (Codex-style, Windows UI Automation). PREFERRED WORKFLOW: 1) desktop_control_list_windows or desktop_control_list_apps to find the target window (handle or title substring). 2) desktop_control_get_window_state(window=handle or title substring) — returns a screenshot of that window plus its UI Automation tree with [index] numbers, roles, names, values, states and a diff against the previous snapshot. 3) Act on the window: desktop_control_click(element_index=...) (or x/y in window-relative pixels), desktop_control_type_text(text=..., element_index=..., submit=...), desktop_control_press_key(keys=\"ctrl+s\"), desktop_control_scroll(element_index=... or x/y), desktop_control_drag(from_x/from_y/to_x/to_y), desktop_control_set_value(element_index, value), desktop_control_perform_secondary_action(element_index, action=toggle|expand|collapse|select|invoke|default|scroll_into_view|focus), desktop_control_activate_window, desktop_control_launch_app(target). 4) After every action call desktop_control_get_window_state again and verify the change before the next step; indices are valid only for the latest snapshot of that window. x/y in click/drag/scroll are window-relative pixels; bounds in the tree are screen pixels. PERMISSIONS: the first access to any app asks the user in DR1XXCode (Рабочий стол) within 60 s; if the user denies, presses Стоп or the request times out — do not retry, tell the user. Terminals, shells, scripts, DR1XXCode itself and its engine, critical system processes, elevated (administrator) apps and unknown processes are always blocked. Dangerous actions (Delete/Remove/Send/Pay/Install/Confirm/Allow/Reset/Uninstall etc.) and launching unknown executables require a separate confirmation. The legacy desktop_control_computer_* tools (screen pixels, virtual desktop origin, SendInput) still work; prefer the window tools above. Never use shell commands to simulate GUI input. Internet: web_search finds pages and web_fetch opens any URL and returns its readable text.";

fn schema_str(desc: &str) -> Value {
    json!({ "type": "string", "description": desc })
}

fn tool_defs() -> Value {
    let screenshot_prop = json!({
        "type": "boolean",
        "description": "Take a fresh screenshot after the action and attach it to the result (default true). Set false when batching many actions.",
        "default": true
    });
    json!([
        {
            "name": "computer_screenshot",
            "description": "Capture the desktop screen (all monitors combined) and return it as an image plus a short text summary (screen size, cursor position, active window). Call this first, and again to verify what changed.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "region": {
                        "type": "object",
                        "description": "Optional crop in screen pixels, e.g. {\"x\":0,\"y\":0,\"width\":800,\"height\":600} to zoom into a dialog.",
                        "properties": {
                            "x": { "type": "integer" },
                            "y": { "type": "integer" },
                            "width": { "type": "integer" },
                            "height": { "type": "integer" }
                        }
                    },
                    "max_width": {
                        "type": "integer",
                        "description": "Downscale the returned image to at most this width (default 1600, 0 = original size). Coordinates always stay in original screen pixels.",
                        "default": 1600
                    },
                    "quality": { "type": "integer", "description": "JPEG quality 30-95 (default 72).", "default": 72 }
                }
            }
        },
        {
            "name": "computer_move",
            "description": "Move the mouse cursor to screen pixel (x, y).",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "x": { "type": "integer" },
                    "y": { "type": "integer" },
                    "screenshot": screenshot_prop
                },
                "required": ["x", "y"]
            }
        },
        {
            "name": "computer_click",
            "description": "Click a mouse button. Pass x and y to move the cursor there first, or omit them to click at the current cursor position. Use count=2 for double-click.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "x": { "type": "integer", "description": "Screen X in pixels (optional)." },
                    "y": { "type": "integer", "description": "Screen Y in pixels (optional)." },
                    "button": { "type": "string", "enum": ["left", "right", "middle"], "default": "left" },
                    "count": { "type": "integer", "description": "Number of clicks (default 1, max 3).", "default": 1 },
                    "screenshot": screenshot_prop
                }
            }
        },
        {
            "name": "computer_drag",
            "description": "Press the mouse button at (from_x, from_y), drag smoothly to (to_x, to_y) and release. Useful for selecting text, moving windows and sliders.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "from_x": { "type": "integer" },
                    "from_y": { "type": "integer" },
                    "to_x": { "type": "integer" },
                    "to_y": { "type": "integer" },
                    "button": { "type": "string", "enum": ["left", "right", "middle"], "default": "left" },
                    "duration_ms": { "type": "integer", "description": "Drag duration in ms (default 350).", "default": 350 },
                    "screenshot": screenshot_prop
                },
                "required": ["from_x", "from_y", "to_x", "to_y"]
            }
        },
        {
            "name": "computer_scroll",
            "description": "Scroll the mouse wheel at an optional (x, y) position.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "x": { "type": "integer" },
                    "y": { "type": "integer" },
                    "direction": { "type": "string", "enum": ["up", "down", "left", "right"], "default": "down" },
                    "amount": { "type": "integer", "description": "Number of wheel notches (default 3).", "default": 3 },
                    "screenshot": screenshot_prop
                }
            }
        },
        {
            "name": "computer_type",
            "description": "Type text (any Unicode including Cyrillic and emoji) into the currently focused field/window. Use submit=true to press Enter afterwards.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "text": { "type": "string" },
                    "submit": { "type": "boolean", "description": "Press Enter after typing (default false).", "default": false },
                    "interval_ms": { "type": "integer", "description": "Delay between characters in ms (default 2).", "default": 2 },
                    "screenshot": screenshot_prop
                },
                "required": ["text"]
            }
        },
        {
            "name": "computer_key",
            "description": "Press a key or a hotkey combination. Examples: \"enter\", \"esc\", \"tab\", \"backspace\", \"delete\", \"up\", \"f5\", \"ctrl+c\", \"ctrl+shift+t\", \"alt+tab\", \"win+r\", \"ctrl+v\". Use repeat for held repeats.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "keys": { "type": "string", "description": "Key or combo, modifiers joined with '+'." },
                    "repeat": { "type": "integer", "description": "How many times to press (default 1).", "default": 1 },
                    "screenshot": screenshot_prop
                },
                "required": ["keys"]
            }
        },
        {
            "name": "computer_wait",
            "description": "Wait for the given number of milliseconds (max 30000), then optionally return a fresh screenshot. Use after launching apps or heavy actions.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "ms": { "type": "integer" },
                    "screenshot": screenshot_prop
                },
                "required": ["ms"]
            }
        },
        {
            "name": "computer_list_windows",
            "description": "List visible top-level windows with their title, handle, process id, screen rectangle and focus/minimized state. Use the handle or a title substring with computer_focus_window.",
            "inputSchema": { "type": "object", "properties": {} }
        },
        {
            "name": "computer_focus_window",
            "description": "Bring a window to the foreground (restoring it if minimized) by handle id or by a case-insensitive substring of its title.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "handle": { "type": "integer", "description": "Window handle from computer_list_windows." },
                    "title": { "type": "string", "description": "Title substring to search for." },
                    "screenshot": screenshot_prop
                }
            }
        },
        {
            "name": "computer_launch",
            "description": "Legacy screen-level launcher: open an application, file or URL with the shell. Examples: target=\"notepad\", \"calc\", \"https://example.com\", \"C:\\\\path\\\\app.exe\" with optional args. Terminals, shells, scripts, installers, DR1XXCode and system processes are blocked; prefer launch_app for applications.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "target": { "type": "string" },
                    "args": { "type": "string", "description": "Optional command-line arguments / parameters." },
                    "wait_ms": { "type": "integer", "description": "How long to wait for the app to appear before the screenshot (default 1500).", "default": 1500 },
                    "screenshot": screenshot_prop
                },
                "required": ["target"]
            }
        },
        {
            "name": "computer_clipboard_get",
            "description": "Read the current clipboard text.",
            "inputSchema": { "type": "object", "properties": {} }
        },
        {
            "name": "computer_clipboard_set",
            "description": "Put text into the clipboard (then use computer_key \"ctrl+v\" to paste it).",
            "inputSchema": {
                "type": "object",
                "properties": { "text": { "type": "string" } },
                "required": ["text"]
            }
        },
        {
            "name": "list_apps",
            "description": "List running applications that have visible windows: exe name, permission status (allowed / asks on first use / blocked) and window titles. Read-only; does not require permission.",
            "inputSchema": { "type": "object", "properties": {} }
        },
        {
            "name": "list_windows",
            "description": "List visible top-level windows with handle, exe, pid, screen rectangle, focused/minimized flags, permission status and title. Use the handle (or a title substring) as `window` in the other window tools. Read-only; does not require permission.",
            "inputSchema": { "type": "object", "properties": {} }
        },
        {
            "name": "get_window_state",
            "description": "Get the state of one window: a screenshot of that window (PrintWindow, window-relative coordinates) plus its Windows UI Automation tree with stable [index] numbers, role, name, automation id, value, toggle/expand/selected/focused state, screen bounds and available actions. Each call returns a diff (added/removed/changed elements) against the previous snapshot of the same window. Start every task with this and call it again after every action to verify. First access to an app asks the user for permission.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "window": { "type": ["string", "integer"], "description": "Window handle from list_windows (number or hex string) or a case-insensitive title substring. Omit for the foreground window." },
                    "screenshot": { "type": "boolean", "description": "Attach a screenshot of the window (default true).", "default": true },
                    "max_depth": { "type": "integer", "description": "Maximum UI Automation tree depth (default 7, 1-16).", "default": 7 },
                    "max_nodes": { "type": "integer", "description": "Maximum number of elements in the tree (default 400, 10-1500).", "default": 400 },
                    "max_width": { "type": "integer", "description": "Downscale the returned screenshot to at most this width (default 1400, 0 = original).", "default": 1400 },
                    "quality": { "type": "integer", "description": "JPEG quality 30-95 (default 72).", "default": 72 }
                }
            }
        },
        {
            "name": "click",
            "description": "Click inside a window. Prefer element_index from the latest get_window_state of that window (the element is scrolled into view, the window is activated and its center is clicked; if the element has no visible bounds its Invoke/Toggle/Select/Default action is used). Alternatively pass x and y in window-relative pixels. Buttons labeled Delete/Remove/Send/Pay/Install/Confirm etc. require user confirmation; first access to the app requires permission.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "window": { "type": ["string", "integer"], "description": "Window handle or title substring (default: foreground window)." },
                    "element_index": { "type": "integer", "description": "Element [index] from the latest get_window_state of this window." },
                    "x": { "type": "integer", "description": "Window-relative X in pixels (alternative to element_index)." },
                    "y": { "type": "integer", "description": "Window-relative Y in pixels (alternative to element_index)." },
                    "button": { "type": "string", "enum": ["left", "right", "middle"], "default": "left" },
                    "count": { "type": "integer", "description": "Number of clicks (default 1, max 3).", "default": 1 },
                    "double_click": { "type": "boolean", "description": "Double click (same as count=2).", "default": false }
                }
            }
        },
        {
            "name": "type_text",
            "description": "Type Unicode text (including Cyrillic and emoji) into a window after focusing it; optional element_index focuses that element first (e.g. an edit field). submit=true presses Enter afterwards. First access to the app requires permission.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "window": { "type": ["string", "integer"], "description": "Window handle or title substring (default: foreground window)." },
                    "text": { "type": "string", "description": "Text to type." },
                    "element_index": { "type": "integer", "description": "Optional element [index] to focus before typing." },
                    "submit": { "type": "boolean", "description": "Press Enter after typing (default false).", "default": false },
                    "interval_ms": { "type": "integer", "description": "Delay between characters in ms (default 2).", "default": 2 }
                },
                "required": ["text"]
            }
        },
        {
            "name": "press_key",
            "description": "Press a key or hotkey combination in a window (activated first): \"enter\", \"tab\", \"esc\", \"ctrl+c\", \"ctrl+shift+t\", \"alt+f4\" and so on. Win+R, Win+X and Ctrl+Alt+Del are blocked as system dialogs. First access to the app requires permission.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "window": { "type": ["string", "integer"], "description": "Window handle or title substring (default: foreground window)." },
                    "keys": { "type": "string", "description": "Key or combo with '+' between modifiers, e.g. \"ctrl+s\"." },
                    "repeat": { "type": "integer", "description": "How many times to press (default 1, max 20).", "default": 1 }
                },
                "required": ["keys"]
            }
        },
        {
            "name": "scroll",
            "description": "Scroll a window or an element: element_index scrolls that element's nearest scrollable container via UI Automation (ScrollItem into view + ScrollPattern); without element_index the first scrollable element is used, and if there is none the mouse wheel is scrolled at (x, y) window-relative pixels or the window center. amount: 1 = small step, 3 = one page (default 3).",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "window": { "type": ["string", "integer"], "description": "Window handle or title substring (default: foreground window)." },
                    "direction": { "type": "string", "enum": ["up", "down", "left", "right"], "default": "down" },
                    "amount": { "type": "integer", "description": "Scroll amount (default 3, max 30).", "default": 3 },
                    "element_index": { "type": "integer", "description": "Element [index] to scroll into view / scroll its container." },
                    "x": { "type": "integer", "description": "Window-relative X for the wheel fallback." },
                    "y": { "type": "integer", "description": "Window-relative Y for the wheel fallback." }
                }
            }
        },
        {
            "name": "drag",
            "description": "Press the mouse button inside a window, drag to another point and release. All coordinates are window-relative pixels.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "window": { "type": ["string", "integer"], "description": "Window handle or title substring (default: foreground window)." },
                    "from_x": { "type": "integer" },
                    "from_y": { "type": "integer" },
                    "to_x": { "type": "integer" },
                    "to_y": { "type": "integer" },
                    "button": { "type": "string", "enum": ["left", "right", "middle"], "default": "left" },
                    "duration_ms": { "type": "integer", "description": "Drag duration in ms (default 350).", "default": 350 }
                },
                "required": ["from_x", "from_y", "to_x", "to_y"]
            }
        },
        {
            "name": "set_value",
            "description": "Set the value of an element from the latest get_window_state directly via UI Automation (ValuePattern, RangeValue for sliders/spinners, LegacyIAccessible as fallback) — works without focusing the field. For elements that do not support patterns use click + type_text. Changing a dangerous element requires confirmation.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "window": { "type": ["string", "integer"], "description": "Window handle or title substring (default: foreground window)." },
                    "element_index": { "type": "integer", "description": "Element [index] from the latest get_window_state." },
                    "value": { "type": ["string", "number"], "description": "New value." }
                },
                "required": ["element_index", "value"]
            }
        },
        {
            "name": "perform_secondary_action",
            "description": "Run a secondary UI Automation action on an element: toggle, expand, collapse, select, invoke, default (LegacyIAccessible default action), scroll_into_view, focus. Without action the best available one is chosen (toggle -> expand -> select -> invoke -> default -> scroll_into_view). Dangerous element names require confirmation.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "window": { "type": ["string", "integer"], "description": "Window handle or title substring (default: foreground window)." },
                    "element_index": { "type": "integer", "description": "Element [index] from the latest get_window_state." },
                    "action": { "type": "string", "enum": ["toggle", "expand", "collapse", "select", "invoke", "default", "scroll_into_view", "focus"], "description": "Action to perform (optional)." }
                },
                "required": ["element_index"]
            }
        },
        {
            "name": "launch_app",
            "description": "Launch an application (.exe name or full path) with optional arguments. Shells, terminals, scripts, installers, shortcuts (.bat/.cmd/.ps1/.vbs/.msi/.lnk etc.), DR1XXCode and system processes are always blocked. First launch of an app asks for permission; executables outside the well-known list require an extra confirmation.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "target": { "type": "string", "description": "Executable name (\"notepad\") or full path (\"C:\\\\Windows\\\\notepad.exe\")." },
                    "args": { "type": "string", "description": "Optional command-line arguments." },
                    "wait_ms": { "type": "integer", "description": "How long to wait for the window to appear (default 1500).", "default": 1500 }
                },
                "required": ["target"]
            }
        },
        {
            "name": "activate_window",
            "description": "Bring a window to the foreground (restoring it if minimized) by handle or title substring. First access to the app requires permission.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "window": { "type": ["string", "integer"], "description": "Window handle or title substring (default: foreground window)." }
                }
            }
        },
        {
            "name": "web_search",
            "description": "Search the internet (DuckDuckGo, falling back to Bing) and return the top results with titles, URLs and snippets. Use it for current facts, docs, news, prices or anything not in your training data, then read a result with web_fetch.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "query": { "type": "string", "description": "Search query." },
                    "max_results": { "type": "integer", "description": "How many results to return (default 6, max 12).", "default": 6 }
                },
                "required": ["query"]
            }
        },
        {
            "name": "web_fetch",
            "description": "Open a web page or HTTP API URL and return its readable text. HTML is stripped of scripts, styles and tags; JSON and plain text are returned as-is.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "url": { "type": "string", "description": "http(s) URL to open." },
                    "max_chars": { "type": "integer", "description": "Maximum characters of text to return (default 20000, max 200000).", "default": 20000 }
                },
                "required": ["url"]
            }
        }
    ])
}

fn arg_i64(args: &Value, key: &str) -> Option<i64> {
    args.get(key).and_then(|v| {
        v.as_i64()
            .or_else(|| v.as_f64().map(|f| f.round() as i64))
            .or_else(|| v.as_str().and_then(|s| s.trim().parse::<i64>().ok()))
    })
}

fn arg_str<'a>(args: &'a Value, key: &str) -> Option<&'a str> {
    args.get(key).and_then(|v| v.as_str())
}

fn arg_bool(args: &Value, key: &str, default: bool) -> bool {
    args.get(key).and_then(|v| v.as_bool()).unwrap_or(default)
}

fn log_detail(name: &str, args: &Value) -> String {
    let safe = match name {
        "computer_type" | "computer_clipboard_set" => {
            let text = arg_str(args, "text").unwrap_or("");
            let preview: String = text.chars().take(80).collect();
            let preview = preview.replace('\n', "\\n");
            json!({ "text_chars": text.chars().count(), "preview": preview })
        }
        "computer_key" | "computer_click" | "computer_drag" | "computer_scroll" | "computer_move" => {
            let mut obj = serde_json::Map::new();
            for key in [
                "keys",
                "x",
                "y",
                "button",
                "count",
                "from_x",
                "from_y",
                "to_x",
                "to_y",
                "direction",
                "amount",
                "repeat",
            ] {
                if let Some(v) = args.get(key) {
                    obj.insert(key.to_string(), v.clone());
                }
            }
            Value::Object(obj)
        }
        "computer_launch" => {
            let mut obj = serde_json::Map::new();
            for key in ["target", "args"] {
                if let Some(v) = args.get(key) {
                    obj.insert(key.to_string(), v.clone());
                }
            }
            Value::Object(obj)
        }
        "computer_focus_window" => {
            let mut obj = serde_json::Map::new();
            for key in ["handle", "title"] {
                if let Some(v) = args.get(key) {
                    obj.insert(key.to_string(), v.clone());
                }
            }
            Value::Object(obj)
        }
        "web_search" => json!({ "query": arg_str(args, "query").unwrap_or("") }),
        "web_fetch" => json!({ "url": arg_str(args, "url").unwrap_or("") }),
        "type_text" | "set_value" => {
            let mut obj = serde_json::Map::new();
            for key in ["window", "element_index", "submit"] {
                if let Some(v) = args.get(key) {
                    obj.insert(key.to_string(), v.clone());
                }
            }
            let text = arg_str(args, "text").or_else(|| arg_str(args, "value")).unwrap_or("");
            obj.insert("text_chars".to_string(), json!(text.chars().count()));
            obj.insert("preview".to_string(), json!(text.chars().take(60).collect::<String>().replace('\n', "\\n")));
            Value::Object(obj)
        }
        _ => {
            if args.is_object() {
                let mut obj = serde_json::Map::new();
                for (k, v) in args.as_object().unwrap() {
                    match v {
                        Value::String(s) => {
                            let cut: String = s.chars().take(80).collect();
                            obj.insert(k.clone(), json!(cut));
                        }
                        _ => {
                            obj.insert(k.clone(), v.clone());
                        }
                    }
                }
                Value::Object(obj)
            } else {
                Value::Null
            }
        }
    };
    let text = safe.to_string();
    text.chars().take(360).collect()
}

fn dispatch_tool(name: &str, args: &Value) -> ToolResult {
    // Accept both the bare tool name and a server-prefixed variant.
    let bare = name
        .strip_prefix("desktop_control_")
        .or_else(|| name.strip_prefix("desktop-control_"))
        .or_else(|| name.strip_prefix("desktop-control__"))
        .unwrap_or(name);
    let read_only = matches!(
        bare,
        "computer_list_windows"
            | "computer_clipboard_get"
            | "computer_screenshot"
            | "computer_wait"
            | "list_apps"
            | "list_windows"
            | "get_window_state"
            | "web_search"
            | "web_fetch"
    );
    if !read_only && !is_enabled() {
        return ToolResult::error(
            "Desktop control is disabled in DR1XXCode (Рабочий стол → Доступ к рабочему столу).",
        );
    }
    if !read_only && stop_requested() {
        log_action(bare, "rejected: desktop stop");
        return ToolResult::error(STOPPED_MSG);
    }
    let detail = log_detail(bare, args);
    log_action(bare, &detail);
    let res = match bare {
        "computer_screenshot" => tool_screenshot(args),
        "computer_move" => tool_move(args),
        "computer_click" => tool_click(args),
        "computer_drag" => tool_drag(args),
        "computer_scroll" => tool_scroll(args),
        "computer_type" => tool_type(args),
        "computer_key" => tool_key(args),
        "computer_wait" => tool_wait(args),
        "computer_list_windows" => tool_list_windows(),
        "computer_focus_window" => tool_focus_window(args),
        "computer_launch" => tool_launch(args),
        "computer_clipboard_get" => tool_clipboard_get(),
        "computer_clipboard_set" => tool_clipboard_set(args),
        "list_apps" => tool_list_apps(),
        "list_windows" => tool_window_list(),
        "get_window_state" => tool_get_window_state(args),
        "click" => tool_win_click(args),
        "type_text" => tool_win_type_text(args),
        "press_key" => tool_win_press_key(args),
        "scroll" => tool_win_scroll(args),
        "drag" => tool_win_drag(args),
        "set_value" => tool_set_value(args),
        "perform_secondary_action" => tool_secondary_action(args),
        "launch_app" => tool_launch_app(args),
        "activate_window" => tool_activate_window(args),
        "web_search" => tool_web_search(args),
        "web_fetch" => tool_web_fetch(args),
        other => ToolResult::error(format!("Unknown tool: {other}")),
    };
    res
}

fn max_width_arg(args: &Value) -> u32 {
    arg_i64(args, "max_width").unwrap_or(1600).clamp(0, 8000) as u32
}

fn quality_arg(args: &Value) -> u8 {
    arg_i64(args, "quality").unwrap_or(72).clamp(30, 95) as u8
}

struct Shot {
    jpeg: Vec<u8>,
    summary: String,
}

fn take_shot(args: &Value) -> Result<Shot, String> {
    let region = args.get("region").and_then(|r| {
        if !r.is_object() {
            return None;
        }
        let x = r.get("x").and_then(|v| v.as_i64()).unwrap_or(0) as i32;
        let y = r.get("y").and_then(|v| v.as_i64()).unwrap_or(0) as i32;
        let w = r.get("width").and_then(|v| v.as_i64()).unwrap_or(0).max(1) as u32;
        let h = r.get("height").and_then(|v| v.as_i64()).unwrap_or(0).max(1) as u32;
        Some((x, y, w, h))
    });
    capture_screen_summary(region, max_width_arg(args), quality_arg(args))
}

fn capture_screen_summary(
    region: Option<(i32, i32, u32, u32)>,
    max_width: u32,
    quality: u8,
) -> Result<Shot, String> {
    let info = imp::screen_info();
    if info.width == 0 || info.height == 0 {
        return Err("экран недоступен".to_string());
    }
    let (sx, sy, sw, sh) = (info.x, info.y, info.width, info.height);
    let (cx, cy, cw, ch) = match region {
        Some((rx, ry, rw, rh)) => {
            let x0 = rx.clamp(sx, sx + sw as i32 - 1);
            let y0 = ry.clamp(sy, sy + sh as i32 - 1);
            let x1 = (rx + rw as i32).clamp(x0 + 1, sx + sw as i32);
            let y1 = (ry + rh as i32).clamp(y0 + 1, sy + sh as i32);
            (x0, y0, (x1 - x0) as u32, (y1 - y0) as u32)
        }
        None => (sx, sy, sw, sh),
    };
    let rgba = imp::capture_rgba(cx, cy, cw, ch)?;
    let (scaled, ow, oh) = if max_width > 0 && cw > max_width {
        let (tw, th, data) = crate::paste::thumbnail_rgba(cw, ch, &rgba, max_width);
        (data, tw, th)
    } else {
        (rgba, cw, ch)
    };
    let jpeg = encode_jpeg(&scaled, ow, oh, quality)?;
    let scale = ow as f64 / cw as f64;
    let mut summary = format!(
        "Screen: virtual desktop {}x{} at ({}, {}). Cursor: ({}, {}). Active window: \"{}\".\n",
        sw, sh, sx, sy, info.cursor_x, info.cursor_y, info.active_title
    );
    summary.push_str(&format!(
        "Captured region: x={} y={} w={} h={}; image {}x{} (scale {:.3}). Click coordinates are original screen pixels.",
        cx, cy, cw, ch, ow, oh, scale
    ));
    Ok(Shot { jpeg, summary })
}

fn maybe_screenshot(args: &Value, mut res: ToolResult) -> ToolResult {
    if res.is_error || !arg_bool(args, "screenshot", true) {
        return res;
    }
    match capture_screen_summary(None, max_width_arg(args), quality_arg(args)) {
        Ok(shot) => {
            if let Some(Value::String(s)) = res.content.get_mut(0).and_then(|c| c.get_mut("text")) {
                s.push('\n');
                s.push_str(&shot.summary);
            }
            res.with_image(&shot.jpeg)
        }
        Err(e) => {
            if let Some(Value::String(s)) = res.content.get_mut(0).and_then(|c| c.get_mut("text")) {
                s.push_str(&format!("\n(screenshot failed: {e})"));
            }
            res
        }
    }
}

fn encode_jpeg(rgba: &[u8], w: u32, h: u32, quality: u8) -> Result<Vec<u8>, String> {
    use image::ImageEncoder as _;
    if w == 0 || h == 0 {
        return Err("пустое изображение".to_string());
    }
    let mut rgb = Vec::with_capacity(w as usize * h as usize * 3);
    for px in rgba.chunks_exact(4) {
        rgb.extend_from_slice(&px[..3]);
    }
    let mut out = Vec::new();
    let enc = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, quality.clamp(20, 95));
    enc.write_image(&rgb, w, h, image::ExtendedColorType::Rgb8)
        .map_err(|e| format!("JPEG encode: {e}"))?;
    Ok(out)
}

fn tool_screenshot(args: &Value) -> ToolResult {
    match take_shot(args) {
        Ok(shot) => ToolResult::text(shot.summary).with_image(&shot.jpeg),
        Err(e) => ToolResult::error(format!("Screenshot failed: {e}")),
    }
}

fn tool_move(args: &Value) -> ToolResult {
    let (Some(x), Some(y)) = (arg_i64(args, "x"), arg_i64(args, "y")) else {
        return ToolResult::error("x and y are required");
    };
    let (x, y) = (x as i32, y as i32);
    match imp::move_cursor(x, y) {
        Ok(()) => maybe_screenshot(args, ToolResult::text(format!("Moved cursor to ({x}, {y})."))),
        Err(e) => ToolResult::error(e),
    }
}

fn tool_click(args: &Value) -> ToolResult {
    let button = arg_str(args, "button").unwrap_or("left");
    let count = arg_i64(args, "count").unwrap_or(1).clamp(1, 3) as u32;
    let pos = match (arg_i64(args, "x"), arg_i64(args, "y")) {
        (Some(x), Some(y)) => {
            if let Err(e) = imp::move_cursor(x as i32, y as i32) {
                return ToolResult::error(e);
            }
            std::thread::sleep(std::time::Duration::from_millis(25));
            format!(" at ({x}, {y})")
        }
        _ => " at cursor".to_string(),
    };
    for i in 0..count {
        if let Err(e) = imp::mouse_button(button, true) {
            return ToolResult::error(e);
        }
        std::thread::sleep(std::time::Duration::from_millis(30));
        if let Err(e) = imp::mouse_button(button, false) {
            return ToolResult::error(e);
        }
        if i + 1 < count {
            std::thread::sleep(std::time::Duration::from_millis(70));
        }
    }
    maybe_screenshot(
        args,
        ToolResult::text(format!("Clicked {button} x{count}{pos}.")),
    )
}

fn tool_drag(args: &Value) -> ToolResult {
    let (Some(fx), Some(fy), Some(tx), Some(ty)) = (
        arg_i64(args, "from_x"),
        arg_i64(args, "from_y"),
        arg_i64(args, "to_x"),
        arg_i64(args, "to_y"),
    ) else {
        return ToolResult::error("from_x, from_y, to_x, to_y are required");
    };
    let (fx, fy, tx, ty) = (fx as i32, fy as i32, tx as i32, ty as i32);
    let button = arg_str(args, "button").unwrap_or("left");
    let duration = arg_i64(args, "duration_ms").unwrap_or(350).clamp(60, 5000) as u64;
    if let Err(e) = imp::move_cursor(fx, fy) {
        return ToolResult::error(e);
    }
    std::thread::sleep(std::time::Duration::from_millis(40));
    if let Err(e) = imp::mouse_button(button, true) {
        return ToolResult::error(e);
    }
    let steps = (duration / 15).clamp(6, 80);
    for i in 1..=steps {
        let t = i as f64 / steps as f64;
        let x = fx as f64 + (tx - fx) as f64 * t;
        let y = fy as f64 + (ty - fy) as f64 * t;
        let _ = imp::move_cursor(x.round() as i32, y.round() as i32);
        std::thread::sleep(std::time::Duration::from_millis(15));
    }
    std::thread::sleep(std::time::Duration::from_millis(30));
    if let Err(e) = imp::mouse_button(button, false) {
        return ToolResult::error(e);
    }
    maybe_screenshot(
        args,
        ToolResult::text(format!(
            "Dragged {button} from ({fx}, {fy}) to ({tx}, {ty}) over {duration} ms."
        )),
    )
}

fn tool_scroll(args: &Value) -> ToolResult {
    if let (Some(x), Some(y)) = (arg_i64(args, "x"), arg_i64(args, "y")) {
        if let Err(e) = imp::move_cursor(x as i32, y as i32) {
            return ToolResult::error(e);
        }
        std::thread::sleep(std::time::Duration::from_millis(30));
    }
    let dir = arg_str(args, "direction").unwrap_or("down");
    let amount = arg_i64(args, "amount").unwrap_or(3).clamp(1, 50) as i32;
    if let Err(e) = imp::mouse_wheel(dir, amount) {
        return ToolResult::error(e);
    }
    maybe_screenshot(
        args,
        ToolResult::text(format!("Scrolled {dir} by {amount} notch(es).")),
    )
}

fn tool_type(args: &Value) -> ToolResult {
    let Some(text) = arg_str(args, "text") else {
        return ToolResult::error("text is required");
    };
    let interval = arg_i64(args, "interval_ms").unwrap_or(2).clamp(0, 200) as u64;
    if let Err(e) = imp::type_text(text, interval) {
        return ToolResult::error(e);
    }
    if arg_bool(args, "submit", false) {
        if let Err(e) = imp::press_key("enter", 1) {
            return ToolResult::error(e);
        }
    }
    let chars = text.chars().count();
    maybe_screenshot(
        args,
        ToolResult::text(format!("Typed {chars} character(s).")),
    )
}

fn tool_key(args: &Value) -> ToolResult {
    let Some(keys) = arg_str(args, "keys") else {
        return ToolResult::error("keys is required");
    };
    let repeat = arg_i64(args, "repeat").unwrap_or(1).clamp(1, 100) as u32;
    if let Err(e) = imp::press_key(keys, repeat) {
        return ToolResult::error(e);
    }
    maybe_screenshot(args, ToolResult::text(format!("Pressed {keys} x{repeat}.")))
}

fn tool_wait(args: &Value) -> ToolResult {
    let ms = arg_i64(args, "ms").unwrap_or(500).clamp(0, 30_000) as u64;
    std::thread::sleep(std::time::Duration::from_millis(ms));
    maybe_screenshot(args, ToolResult::text(format!("Waited {ms} ms.")))
}

fn tool_list_windows() -> ToolResult {
    let list = imp::list_windows();
    if list.is_empty() {
        return ToolResult::text("No visible windows found.");
    }
    let mut out = String::from("Visible windows (handle | pid | rect | flags | title):\n");
    for w in &list {
        out.push_str(&format!(
            "{} | pid {} | x={} y={} {}x{} |{}{} | {}\n",
            w.handle,
            w.pid,
            w.x,
            w.y,
            w.width,
            w.height,
            if w.focused { " focused" } else { "" },
            if w.minimized { " minimized" } else { "" },
            w.title
        ));
    }
    ToolResult::text(out)
}

fn tool_focus_window(args: &Value) -> ToolResult {
    let handle = arg_i64(args, "handle");
    let title = arg_str(args, "title");
    if handle.is_none() && title.map(|t| t.trim().is_empty()).unwrap_or(true) {
        return ToolResult::error("handle or title is required");
    }
    match imp::focus_window(handle, title.filter(|t| !t.trim().is_empty())) {
        Ok(found) => {
            let res = ToolResult::text(format!("Focused window: {found}"));
            maybe_screenshot(args, res)
        }
        Err(e) => ToolResult::error(e),
    }
}

fn tool_launch(args: &Value) -> ToolResult {
    let Some(target) = arg_str(args, "target") else {
        return ToolResult::error("target is required");
    };
    let target = target.trim();
    if target.is_empty() {
        return ToolResult::error("target is empty");
    }
    if let Some(why) = launch_block_reason(target) {
        log_action("computer_launch", &format!("blocked target={} reason={}", clip(target, 80), why));
        return ToolResult::error(format!("Заблокировано: {why}."));
    }
    let cmd_args = arg_str(args, "args");
    if let Err(e) = imp::launch_target(target, cmd_args) {
        return ToolResult::error(e);
    }
    let wait = arg_i64(args, "wait_ms").unwrap_or(1500).clamp(0, 20_000) as u64;
    if wait > 0 {
        std::thread::sleep(std::time::Duration::from_millis(wait));
    }
    let res = ToolResult::text(format!("Launched: {target}"));
    maybe_screenshot(args, res)
}

fn tool_clipboard_get() -> ToolResult {
    match imp::clipboard_get() {
        Ok(text) => {
            if text.chars().count() > 100_000 {
                let cut: String = text.chars().take(100_000).collect();
                ToolResult::text(format!("Clipboard text (truncated to 100000 chars):\n{cut}"))
            } else {
                ToolResult::text(format!("Clipboard text:\n{text}"))
            }
        }
        Err(e) => ToolResult::error(e),
    }
}

fn tool_clipboard_set(args: &Value) -> ToolResult {
    let Some(text) = arg_str(args, "text") else {
        return ToolResult::error("text is required");
    };
    match imp::clipboard_set(text) {
        Ok(()) => ToolResult::text(format!(
            "Clipboard now holds {} character(s).",
            text.chars().count()
        )),
        Err(e) => ToolResult::error(e),
    }
}

// ---------------------------------------------------------------------------
// Internet tools: web_search (DuckDuckGo / Bing HTML) + web_fetch (page → text)
// ---------------------------------------------------------------------------

fn http_client() -> Result<reqwest::blocking::Client, String> {
    reqwest::blocking::Client::builder()
        .timeout(std::time::Duration::from_secs(25))
        .connect_timeout(std::time::Duration::from_secs(10))
        .redirect(reqwest::redirect::Policy::limited(10))
        .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0 Safari/537.36")
        .build()
        .map_err(|e| format!("HTTP client: {e}"))
}

fn url_encode(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(b as char),
            b' ' => out.push('+'),
            _ => out.push_str(&format!("%{:02X}", b)),
        }
    }
    out
}

fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out: Vec<u8> = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            let h = (bytes[i + 1] as char).to_digit(16);
            let l = (bytes[i + 2] as char).to_digit(16);
            if let (Some(h), Some(l)) = (h, l) {
                out.push((h * 16 + l) as u8);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn decode_entities(s: &str) -> String {
    let out = s
        .replace("&nbsp;", " ")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&#x27;", "'")
        .replace("&apos;", "'")
        .replace("&hellip;", "…")
        .replace("&mdash;", "—")
        .replace("&ndash;", "–")
        .replace("&laquo;", "«")
        .replace("&raquo;", "»")
        .replace("&amp;", "&");
    let mut res = String::with_capacity(out.len());
    let mut rest = out.as_str();
    while let Some(pos) = rest.find("&#") {
        res.push_str(&rest[..pos]);
        let after = &rest[pos + 2..];
        let mut handled = false;
        if let Some(end) = after.find(';') {
            let num = &after[..end];
            let code = if let Some(hex) = num.strip_prefix('x').or_else(|| num.strip_prefix('X')) {
                u32::from_str_radix(hex, 16).ok()
            } else {
                num.parse::<u32>().ok()
            };
            if let Some(ch) = code.and_then(char::from_u32) {
                res.push(ch);
                rest = &after[end + 1..];
                handled = true;
            }
        }
        if !handled {
            res.push_str("&#");
            rest = after;
        }
    }
    res.push_str(rest);
    res
}

/// Remove tags and decode entities (used for titles/snippets/fragments).
fn strip_tags(html: &str) -> String {
    let mut out = String::with_capacity(html.len());
    let mut in_tag = false;
    for ch in html.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => out.push(ch),
            _ => {}
        }
    }
    decode_entities(&out)
}

fn extract_title(html: &str) -> String {
    let lower = html.to_ascii_lowercase();
    if let Some(s) = lower.find("<title") {
        if let Some(gt) = lower[s..].find('>') {
            let start = s + gt + 1;
            if let Some(end) = lower[start..].find("</title>") {
                return strip_tags(&html[start..start + end])
                    .trim()
                    .chars()
                    .take(200)
                    .collect();
            }
        }
    }
    String::new()
}

/// Convert an HTML document into readable plain text.
fn html_to_text(html: &str) -> String {
    // 1. Drop script / style / noscript blocks (ASCII lowercase keeps byte offsets).
    let lower = html.to_ascii_lowercase();
    let mut cleaned = String::with_capacity(html.len());
    let mut i = 0usize;
    while i < html.len() {
        let rest = &lower[i..];
        let tag = if rest.starts_with("<script") {
            Some("script")
        } else if rest.starts_with("<style") {
            Some("style")
        } else if rest.starts_with("<noscript") {
            Some("noscript")
        } else {
            None
        };
        if let Some(tag) = tag {
            let close = format!("</{tag}");
            if let Some(end) = rest.find(&close) {
                if let Some(gt) = rest[end..].find('>') {
                    i += end + gt + 1;
                    continue;
                }
            }
            break;
        }
        let ch = match html[i..].chars().next() {
            Some(c) => c,
            None => break,
        };
        cleaned.push(ch);
        i += ch.len_utf8();
    }
    // 2. Replace block-level tags with line breaks, inline tags with nothing.
    let mut text = String::with_capacity(cleaned.len());
    let mut in_tag = false;
    let mut tag_buf = String::new();
    for ch in cleaned.chars() {
        if in_tag {
            if ch == '>' {
                in_tag = false;
                let name = tag_buf
                    .trim_start_matches('/')
                    .split(|c: char| c.is_whitespace() || c == '/')
                    .next()
                    .unwrap_or("")
                    .to_ascii_lowercase();
                if matches!(
                    name.as_str(),
                    "p" | "div"
                        | "br"
                        | "li"
                        | "tr"
                        | "h1"
                        | "h2"
                        | "h3"
                        | "h4"
                        | "h5"
                        | "h6"
                        | "section"
                        | "article"
                        | "header"
                        | "footer"
                        | "ul"
                        | "ol"
                        | "table"
                        | "blockquote"
                        | "pre"
                ) {
                    text.push('\n');
                } else if matches!(name.as_str(), "td" | "th") {
                    text.push(' ');
                }
                tag_buf.clear();
            } else if tag_buf.len() < 64 {
                tag_buf.push(ch);
            }
        } else if ch == '<' {
            in_tag = true;
            tag_buf.clear();
        } else if ch == '\n' || ch == '\r' || ch == '\t' {
            // Source whitespace collapses to a space; only block tags emit '\n'.
            text.push(' ');
        } else {
            text.push(ch);
        }
    }
    let decoded = decode_entities(&text);
    // 3. Collapse whitespace, keep at most one blank line between blocks.
    let mut out = String::with_capacity(decoded.len());
    let mut pending_space = false;
    let mut pending_newlines = 0usize;
    for ch in decoded.chars() {
        if ch == '\r' {
            continue;
        }
        if ch == '\n' {
            pending_newlines += 1;
        } else if ch.is_whitespace() {
            pending_space = true;
        } else {
            if !out.is_empty() {
                let nl = pending_newlines.min(2);
                for _ in 0..nl {
                    out.push('\n');
                }
                if nl == 0 && pending_space && !out.ends_with(' ') {
                    out.push(' ');
                }
            }
            pending_newlines = 0;
            pending_space = false;
            out.push(ch);
        }
    }
    out.trim().to_string()
}

struct SearchHit {
    title: String,
    url: String,
    snippet: String,
}

fn html_attr(tag: &str, name: &str) -> Option<String> {
    let needle = format!(" {name}=\"");
    let start = tag.find(&needle)? + needle.len();
    let rest = &tag[start..];
    let end = rest.find('"')?;
    Some(decode_entities(&rest[..end]))
}

/// Find the next `<a ... class="marker" ...>TITLE</a>` at or after `from`.
/// `norm` must already have single quotes normalised to double quotes.
fn find_anchor_with_class(
    norm: &str,
    class_marker: &str,
    from: usize,
) -> Option<(String, String, usize)> {
    let at = from + norm[from..].find(class_marker)?;
    let tag_start = norm[..at].rfind("<a ")?;
    let tag_end = at + norm[at..].find('>')?;
    let tag = &norm[tag_start..tag_end];
    let href = html_attr(tag, "href").unwrap_or_default();
    let close = tag_end + norm[tag_end..].find("</a>")?;
    let title = strip_tags(&norm[tag_end + 1..close]).trim().to_string();
    Some((href, title, close + 4))
}

fn ddg_clean_url(href: &str) -> String {
    let mut h = href.trim().to_string();
    if h.starts_with("//") {
        h = format!("https:{h}");
    }
    if let Some(pos) = h.find("uddg=") {
        let after = &h[pos + 5..];
        let enc = after.split('&').next().unwrap_or(after);
        return percent_decode(enc);
    }
    h
}

fn parse_ddg(body: &str, class_marker: &str, snippet_marker: &str, snippet_close: &str) -> Vec<SearchHit> {
    let norm = body.replace('\'', "\"");
    let mut out = Vec::new();
    let mut pos = 0usize;
    while out.len() < 12 {
        let Some((href, title, end)) = find_anchor_with_class(&norm, class_marker, pos) else {
            break;
        };
        let mut snippet = String::new();
        if let Some(rel) = norm[end..].find(snippet_marker) {
            let s_at = end + rel;
            if let Some(gt) = norm[s_at..].find('>') {
                let content_start = s_at + gt + 1;
                if let Some(close) = norm[content_start..].find(snippet_close) {
                    snippet = strip_tags(&norm[content_start..content_start + close])
                        .split_whitespace()
                        .collect::<Vec<_>>()
                        .join(" ");
                }
            }
        }
        let url = ddg_clean_url(&href);
        if !url.is_empty() && !title.is_empty() {
            out.push(SearchHit { title, url, snippet });
        }
        pos = end.max(pos + 1);
    }
    out
}

fn parse_bing(body: &str) -> Vec<SearchHit> {
    let norm = body.replace('\'', "\"");
    let mut out = Vec::new();
    let mut pos = 0usize;
    while out.len() < 12 {
        let Some(rel) = norm[pos..].find("class=\"b_algo\"") else {
            break;
        };
        let block_start = pos + rel;
        let block_end = norm[block_start..]
            .find("</li>")
            .map(|x| block_start + x)
            .unwrap_or(norm.len());
        let block = &norm[block_start..block_end];
        let mut hit: Option<(String, String)> = None;
        if let Some(h2_rel) = block.find("<h2") {
            let h2 = &block[h2_rel..];
            if let Some(a_rel) = h2.find("<a ") {
                let tag_end = h2[a_rel..].find('>').map(|x| a_rel + x).unwrap_or(h2.len());
                let tag = &h2[a_rel..tag_end];
                if let Some(href) = html_attr(tag, "href") {
                    let title_end = h2[tag_end..].find("</a>").map(|x| tag_end + x).unwrap_or(h2.len());
                    let title = strip_tags(&h2[tag_end + 1..title_end]).trim().to_string();
                    hit = Some((href, title));
                }
            }
        }
        if let Some((href, title)) = hit {
            let mut snippet = String::new();
            if let Some(p_rel) = block.find("<p") {
                let p = &block[p_rel..];
                if let Some(gt) = p.find('>') {
                    let end_p = p[gt..].find("</p>").map(|x| gt + x).unwrap_or(p.len());
                    snippet = strip_tags(&p[gt + 1..end_p])
                        .split_whitespace()
                        .collect::<Vec<_>>()
                        .join(" ");
                }
            }
            if href.starts_with("http") && !title.is_empty() {
                out.push(SearchHit {
                    title,
                    url: decode_entities(&href),
                    snippet,
                });
            }
        }
        pos = if block_end > block_start {
            block_end
        } else {
            block_start + 12
        };
    }
    out
}

fn tool_web_search(args: &Value) -> ToolResult {
    let Some(query) = arg_str(args, "query")
        .map(|q| q.trim())
        .filter(|q| !q.is_empty())
    else {
        return ToolResult::error("query is required");
    };
    let max_results = arg_i64(args, "max_results").unwrap_or(6).clamp(1, 12) as usize;
    let client = match http_client() {
        Ok(c) => c,
        Err(e) => return ToolResult::error(e),
    };
    let enc = url_encode(query);
    let attempts = [
        (
            "DuckDuckGo",
            format!("https://lite.duckduckgo.com/lite/?q={enc}"),
        ),
        (
            "DuckDuckGo",
            format!("https://html.duckduckgo.com/html/?q={enc}"),
        ),
        (
            "Bing",
            format!("https://www.bing.com/search?q={enc}&setlang=ru&count=20"),
        ),
    ];
    let mut errors: Vec<String> = Vec::new();
    for (engine, url) in &attempts {
        let resp = match client
            .get(url)
            .header("Accept-Language", "ru,en;q=0.8")
            .send()
        {
            Ok(r) => r,
            Err(e) => {
                errors.push(format!("{engine}: {e}"));
                continue;
            }
        };
        let status = resp.status();
        if !status.is_success() {
            errors.push(format!("{engine}: HTTP {}", status.as_u16()));
            continue;
        }
        let body = match resp.text() {
            Ok(t) => t,
            Err(e) => {
                errors.push(format!("{engine}: {e}"));
                continue;
            }
        };
        let hits = if url.contains("lite.duckduckgo") {
            parse_ddg(
                &body,
                "class=\"result-link\"",
                "class=\"result-snippet\"",
                "</td>",
            )
        } else if url.contains("html.duckduckgo") {
            parse_ddg(
                &body,
                "class=\"result__a\"",
                "class=\"result__snippet\"",
                "</a>",
            )
        } else {
            parse_bing(&body)
        };
        if hits.is_empty() {
            errors.push(format!("{engine}: 0 results"));
            continue;
        }
        let mut out = format!("Search results for \"{query}\" ({engine}):\n");
        for (i, h) in hits.iter().take(max_results).enumerate() {
            out.push_str(&format!("{}. {}\n   {}\n", i + 1, h.title, h.url));
            if !h.snippet.is_empty() {
                out.push_str(&format!("   {}\n", h.snippet));
            }
        }
        out.push_str("\nUse web_fetch with one of these URLs to read the full page.");
        return ToolResult::text(out);
    }
    ToolResult::error(format!("Web search failed: {}", errors.join("; ")))
}

fn tool_web_fetch(args: &Value) -> ToolResult {
    let Some(raw_url) = arg_str(args, "url")
        .map(|u| u.trim())
        .filter(|u| !u.is_empty())
    else {
        return ToolResult::error("url is required");
    };
    let url = if raw_url.starts_with("http://") || raw_url.starts_with("https://") {
        raw_url.to_string()
    } else {
        format!("https://{raw_url}")
    };
    let max_chars = arg_i64(args, "max_chars")
        .unwrap_or(20_000)
        .clamp(500, 200_000) as usize;
    let client = match http_client() {
        Ok(c) => c,
        Err(e) => return ToolResult::error(e),
    };
    let resp = match client
        .get(&url)
        .header(
            "Accept",
            "text/html,application/xhtml+xml,application/json,text/plain;q=0.9,*/*;q=0.5",
        )
        .header("Accept-Language", "ru,en;q=0.8")
        .send()
    {
        Ok(r) => r,
        Err(e) => return ToolResult::error(format!("Fetch failed: {e}")),
    };
    let status = resp.status().as_u16();
    let final_url = resp.url().to_string();
    let ctype = resp
        .headers()
        .get("content-type")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_lowercase();
    let body = match resp.text() {
        Ok(t) => t,
        Err(e) => return ToolResult::error(format!("Read body failed: {e}")),
    };
    let binary = ctype.contains("image/")
        || ctype.contains("audio/")
        || ctype.contains("video/")
        || ctype.contains("application/pdf")
        || ctype.contains("application/octet-stream")
        || ctype.contains("application/zip");
    if binary {
        return ToolResult::text(format!(
            "URL: {final_url}\nStatus: {status}\nContent-Type: {ctype}\nBody: {} bytes (binary content cannot be shown as text)",
            body.len()
        ));
    }
    let head = body.trim_start();
    let head_lower: String = head.chars().take(32).collect::<String>().to_ascii_lowercase();
    let is_html = ctype.contains("html")
        || head_lower.starts_with("<!doctype html")
        || head_lower.starts_with("<html");
    let title = if is_html {
        extract_title(&body)
    } else {
        String::new()
    };
    let text = if is_html {
        html_to_text(&body)
    } else {
        body.replace("\r\n", "\n")
    };
    let total = text.chars().count();
    let mut shown: String = text.chars().take(max_chars).collect();
    if total > max_chars {
        shown.push_str(&format!("\n…[truncated: {max_chars} of {total} chars]"));
    }
    let mut out = format!("URL: {final_url}\nStatus: {status}\n");
    if !title.is_empty() {
        out.push_str(&format!("Title: {title}\n"));
    }
    if status >= 400 {
        out.push_str("(non-success status)\n");
    }
    out.push('\n');
    out.push_str(&shown);
    ToolResult::text(out)
}

// ---------------------------------------------------------------------------
// Windows implementation (Win32 via direct FFI, no extra crates)
// ---------------------------------------------------------------------------

#[cfg(windows)]
mod imp {
    use std::ffi::c_void;
    use std::sync::OnceLock;

    type BOOL = i32;
    type HWND = *mut c_void;
    type HDC = *mut c_void;
    type HBITMAP = *mut c_void;
    type HGDIOBJ = *mut c_void;
    type HANDLE = *mut c_void;
    type HGLOBAL = *mut c_void;
    type LPVOID = *mut c_void;
    type LPCWSTR = *const u16;

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct POINT {
        x: i32,
        y: i32,
    }

    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    struct RECT {
        left: i32,
        top: i32,
        right: i32,
        bottom: i32,
    }

    #[repr(C)]
    struct BITMAPINFOHEADER {
        bi_size: u32,
        bi_width: i32,
        bi_height: i32,
        bi_planes: u16,
        bi_bit_count: u16,
        bi_compression: u32,
        bi_size_image: u32,
        bi_x_pels_per_meter: i32,
        bi_y_pels_per_meter: i32,
        bi_clr_used: u32,
        bi_clr_important: u32,
    }

    #[repr(C)]
    struct BITMAPINFO {
        bmi_header: BITMAPINFOHEADER,
        bmi_colors: [u32; 1],
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct MOUSEINPUT {
        dx: i32,
        dy: i32,
        mouse_data: u32,
        dw_flags: u32,
        time: u32,
        dw_extra_info: usize,
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct KEYBDINPUT {
        w_vk: u16,
        w_scan: u16,
        dw_flags: u32,
        time: u32,
        dw_extra_info: usize,
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct HARDWAREINPUT {
        u_msg: u32,
        w_param_l: u16,
        w_param_h: u16,
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    union INPUT_UNION {
        mi: MOUSEINPUT,
        ki: KEYBDINPUT,
        hi: HARDWAREINPUT,
    }

    #[repr(C)]
    struct INPUT {
        r#type: u32,
        u: INPUT_UNION,
    }

    const INPUT_MOUSE: u32 = 0;
    const INPUT_KEYBOARD: u32 = 1;

    const KEYEVENTF_KEYUP: u32 = 0x0002;
    const KEYEVENTF_UNICODE: u32 = 0x0004;
    const KEYEVENTF_EXTENDEDKEY: u32 = 0x0001;

    const MOUSEEVENTF_LEFTDOWN: u32 = 0x0002;
    const MOUSEEVENTF_LEFTUP: u32 = 0x0004;
    const MOUSEEVENTF_RIGHTDOWN: u32 = 0x0008;
    const MOUSEEVENTF_RIGHTUP: u32 = 0x0010;
    const MOUSEEVENTF_MIDDLEDOWN: u32 = 0x0020;
    const MOUSEEVENTF_MIDDLEUP: u32 = 0x0040;
    const MOUSEEVENTF_WHEEL: u32 = 0x0800;
    const MOUSEEVENTF_HWHEEL: u32 = 0x01000;

    const SM_XVIRTUALSCREEN: i32 = 76;
    const SM_YVIRTUALSCREEN: i32 = 77;
    const SM_CXVIRTUALSCREEN: i32 = 78;
    const SM_CYVIRTUALSCREEN: i32 = 79;

    const SRCCOPY: u32 = 0x00CC_0020;
    const CAPTUREBLT: u32 = 0x4000_0000;
    const DIB_RGB_COLORS: u32 = 0;

    const CF_UNICODETEXT: u32 = 13;
    const GMEM_MOVEABLE: u32 = 0x0002;

    const SW_SHOWNORMAL: i32 = 1;
    const SW_SHOW: i32 = 5;
    const SW_RESTORE: i32 = 9;

    type EnumWindowsProc = unsafe extern "system" fn(HWND, isize) -> BOOL;

    #[link(name = "user32")]
    extern "system" {
        fn GetSystemMetrics(n_index: i32) -> i32;
        fn GetCursorPos(lp_point: *mut POINT) -> BOOL;
        fn SetCursorPos(x: i32, y: i32) -> BOOL;
        fn SendInput(c_inputs: u32, p_inputs: *const INPUT, cb_size: i32) -> u32;
        fn GetDC(hwnd: HWND) -> HDC;
        fn ReleaseDC(hwnd: HWND, hdc: HDC) -> i32;
        fn GetForegroundWindow() -> HWND;
        fn GetWindowTextW(hwnd: HWND, lp_string: *mut u16, n_max_count: i32) -> i32;
        fn GetWindowTextLengthW(hwnd: HWND) -> i32;
        fn GetWindowRect(hwnd: HWND, lp_rect: *mut RECT) -> BOOL;
        fn IsWindowVisible(hwnd: HWND) -> BOOL;
        fn IsIconic(hwnd: HWND) -> BOOL;
        fn IsWindow(hwnd: HWND) -> BOOL;
        fn EnumWindows(lp_enum_func: EnumWindowsProc, l_param: isize) -> BOOL;
        fn GetWindowThreadProcessId(hwnd: HWND, lpdw_process_id: *mut u32) -> u32;
        fn ShowWindow(hwnd: HWND, n_cmd_show: i32) -> BOOL;
        fn SetForegroundWindow(hwnd: HWND) -> BOOL;
        fn BringWindowToTop(hwnd: HWND) -> BOOL;
        fn AttachThreadInput(id_attach: u32, id_attach_to: u32, f_attach: BOOL) -> BOOL;
        fn MapVirtualKeyW(u_code: u32, u_map_type: u32) -> u32;
        fn VkKeyScanW(ch: u16) -> i16;
        fn OpenClipboard(hwnd_new_owner: HWND) -> BOOL;
        fn CloseClipboard() -> BOOL;
        fn EmptyClipboard() -> BOOL;
        fn GetClipboardData(u_format: u32) -> HANDLE;
        fn SetClipboardData(u_format: u32, h_mem: HANDLE) -> HANDLE;
        fn IsClipboardFormatAvailable(format: u32) -> BOOL;
        fn SetProcessDpiAwarenessContext(value: isize) -> BOOL;
        fn PrintWindow(hwnd: HWND, hdc_blt: HDC, flags: u32) -> BOOL;
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn GlobalAlloc(u_flags: u32, dw_bytes: usize) -> HGLOBAL;
        fn GlobalLock(h_mem: HGLOBAL) -> LPVOID;
        fn GlobalUnlock(h_mem: HGLOBAL) -> BOOL;
        fn GlobalFree(h_mem: HGLOBAL) -> HGLOBAL;
        fn GetCurrentThreadId() -> u32;
        fn GetLastError() -> u32;
        fn OpenProcess(dw_desired_access: u32, b_inherit_handle: BOOL, dw_process_id: u32) -> HANDLE;
        fn QueryFullProcessImageNameW(
            h_process: HANDLE,
            dw_flags: u32,
            lp_exe_name: *mut u16,
            lpdw_size: *mut u32,
        ) -> BOOL;
        fn CloseHandle(h_object: HANDLE) -> BOOL;
    }

    #[link(name = "advapi32")]
    extern "system" {
        fn OpenProcessToken(
            process_handle: HANDLE,
            desired_access: u32,
            token_handle: *mut HANDLE,
        ) -> BOOL;
        fn GetTokenInformation(
            token_handle: HANDLE,
            token_information_class: i32,
            token_information: *mut c_void,
            token_information_length: u32,
            return_length: *mut u32,
        ) -> BOOL;
    }

    #[link(name = "gdi32")]
    extern "system" {
        fn CreateCompatibleDC(hdc: HDC) -> HDC;
        fn DeleteDC(hdc: HDC) -> BOOL;
        fn CreateDIBSection(
            hdc: HDC,
            pbmi: *const BITMAPINFO,
            usage: u32,
            ppv_bits: *mut *mut c_void,
            h_section: HANDLE,
            offset: u32,
        ) -> HBITMAP;
        fn SelectObject(hdc: HDC, h: HGDIOBJ) -> HGDIOBJ;
        fn DeleteObject(ho: HGDIOBJ) -> BOOL;
        fn BitBlt(
            hdc: HDC,
            x: i32,
            y: i32,
            cx: i32,
            cy: i32,
            hdc_src: HDC,
            x1: i32,
            y1: i32,
            rop: u32,
        ) -> BOOL;
    }

    #[link(name = "shell32")]
    extern "system" {
        fn ShellExecuteW(
            hwnd: HWND,
            lp_operation: LPCWSTR,
            lp_file: LPCWSTR,
            lp_parameters: LPCWSTR,
            lp_directory: LPCWSTR,
            n_show_cmd: i32,
        ) -> isize;
    }

    pub fn init_dpi() {
        static INIT: OnceLock<()> = OnceLock::new();
        INIT.get_or_init(|| unsafe {
            // DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2 = -4
            let _ = SetProcessDpiAwarenessContext(-4isize);
        });
    }

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn window_title(hwnd: HWND) -> String {
        unsafe {
            let len = GetWindowTextLengthW(hwnd);
            if len <= 0 {
                return String::new();
            }
            let mut buf = vec![0u16; (len + 1) as usize];
            let n = GetWindowTextW(hwnd, buf.as_mut_ptr(), len + 1);
            if n <= 0 {
                return String::new();
            }
            String::from_utf16_lossy(&buf[..n as usize])
        }
    }

    pub struct ScreenInfo {
        pub x: i32,
        pub y: i32,
        pub width: u32,
        pub height: u32,
        pub cursor_x: i32,
        pub cursor_y: i32,
        pub active_title: String,
    }

    pub fn screen_info() -> ScreenInfo {
        init_dpi();
        unsafe {
            let x = GetSystemMetrics(SM_XVIRTUALSCREEN);
            let y = GetSystemMetrics(SM_YVIRTUALSCREEN);
            let mut w = GetSystemMetrics(SM_CXVIRTUALSCREEN);
            let mut h = GetSystemMetrics(SM_CYVIRTUALSCREEN);
            if w <= 0 {
                w = GetSystemMetrics(0);
            }
            if h <= 0 {
                h = GetSystemMetrics(1);
            }
            let mut pt = POINT { x: 0, y: 0 };
            let _ = GetCursorPos(&mut pt);
            let fg = GetForegroundWindow();
            ScreenInfo {
                x,
                y,
                width: w.max(0) as u32,
                height: h.max(0) as u32,
                cursor_x: pt.x,
                cursor_y: pt.y,
                active_title: window_title(fg),
            }
        }
    }

    /// Capture a rectangle of the virtual desktop and return tightly packed RGBA.
    pub fn capture_rgba(x: i32, y: i32, w: u32, h: u32) -> Result<Vec<u8>, String> {
        if w == 0 || h == 0 {
            return Err("пустая область".to_string());
        }
        unsafe {
            let screen_dc = GetDC(std::ptr::null_mut());
            if screen_dc.is_null() {
                return Err("GetDC failed".to_string());
            }
            let mem_dc = CreateCompatibleDC(screen_dc);
            if mem_dc.is_null() {
                ReleaseDC(std::ptr::null_mut(), screen_dc);
                return Err("CreateCompatibleDC failed".to_string());
            }
            let bmi = BITMAPINFO {
                bmi_header: BITMAPINFOHEADER {
                    bi_size: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    bi_width: w as i32,
                    bi_height: -(h as i32), // top-down bitmap
                    bi_planes: 1,
                    bi_bit_count: 32,
                    bi_compression: 0, // BI_RGB
                    bi_size_image: 0,
                    bi_x_pels_per_meter: 0,
                    bi_y_pels_per_meter: 0,
                    bi_clr_used: 0,
                    bi_clr_important: 0,
                },
                bmi_colors: [0],
            };
            let mut bits: *mut c_void = std::ptr::null_mut();
            let bmp = CreateDIBSection(mem_dc, &bmi, DIB_RGB_COLORS, &mut bits, std::ptr::null_mut(), 0);
            if bmp.is_null() || bits.is_null() {
                DeleteDC(mem_dc);
                ReleaseDC(std::ptr::null_mut(), screen_dc);
                return Err("CreateDIBSection failed".to_string());
            }
            let old = SelectObject(mem_dc, bmp);
            let ok = BitBlt(
                mem_dc,
                0,
                0,
                w as i32,
                h as i32,
                screen_dc,
                x,
                y,
                SRCCOPY | CAPTUREBLT,
            );
            let result = if ok == 0 {
                Err(format!("BitBlt failed (GetLastError={})", GetLastError()))
            } else {
                let src = std::slice::from_raw_parts(bits as *const u8, w as usize * h as usize * 4);
                let mut rgba = vec![0u8; w as usize * h as usize * 4];
                // DIB is BGRA (alpha unused on screen DCs): swap R/B, force alpha 255.
                for (s, d) in src.chunks_exact(4).zip(rgba.chunks_exact_mut(4)) {
                    d[0] = s[2];
                    d[1] = s[1];
                    d[2] = s[0];
                    d[3] = 255;
                }
                Ok(rgba)
            };
            SelectObject(mem_dc, old);
            DeleteObject(bmp);
            DeleteDC(mem_dc);
            ReleaseDC(std::ptr::null_mut(), screen_dc);
            result
        }
    }

    pub fn cursor_pos() -> (i32, i32) {
        unsafe {
            let mut pt = POINT { x: 0, y: 0 };
            let _ = GetCursorPos(&mut pt);
            (pt.x, pt.y)
        }
    }

    pub fn move_cursor(x: i32, y: i32) -> Result<(), String> {
        init_dpi();
        unsafe {
            if SetCursorPos(x, y) == 0 {
                return Err(format!("SetCursorPos({x}, {y}) failed (GetLastError={})", GetLastError()));
            }
        }
        Ok(())
    }

    fn send_mouse(flags: u32, data: u32) -> Result<(), String> {
        let input = INPUT {
            r#type: INPUT_MOUSE,
            u: INPUT_UNION {
                mi: MOUSEINPUT {
                    dx: 0,
                    dy: 0,
                    mouse_data: data,
                    dw_flags: flags,
                    time: 0,
                    dw_extra_info: 0,
                },
            },
        };
        let sent = unsafe { SendInput(1, &input, std::mem::size_of::<INPUT>() as i32) };
        if sent != 1 {
            return Err(format!(
                "SendInput(mouse) failed (GetLastError={}) — target may be elevated (run as administrator)",
                unsafe { GetLastError() }
            ));
        }
        Ok(())
    }

    pub fn mouse_button(button: &str, down: bool) -> Result<(), String> {
        let flags = match (button.to_lowercase().as_str(), down) {
            ("right", true) => MOUSEEVENTF_RIGHTDOWN,
            ("right", false) => MOUSEEVENTF_RIGHTUP,
            ("middle", true) => MOUSEEVENTF_MIDDLEDOWN,
            ("middle", false) => MOUSEEVENTF_MIDDLEUP,
            ("left", true) | (_, true) => MOUSEEVENTF_LEFTDOWN,
            ("left", false) | (_, false) => MOUSEEVENTF_LEFTUP,
        };
        send_mouse(flags, 0)
    }

    pub fn mouse_wheel(direction: &str, amount: i32) -> Result<(), String> {
        let d = direction.to_lowercase();
        match d.as_str() {
            "up" => send_mouse(MOUSEEVENTF_WHEEL, (120 * amount) as u32),
            "down" => send_mouse(MOUSEEVENTF_WHEEL, (120 * -amount) as u32),
            "right" => send_mouse(MOUSEEVENTF_HWHEEL, (120 * amount) as u32),
            "left" => send_mouse(MOUSEEVENTF_HWHEEL, (120 * -amount) as u32),
            other => Err(format!("unknown scroll direction: {other}")),
        }
    }

    fn send_key_event(vk: u16, up: bool) -> Result<(), String> {
        let scan = unsafe { MapVirtualKeyW(vk as u32, 0) } as u16;
        let ext = matches!(
            vk,
            0x21 | 0x22 | 0x23 | 0x24 | 0x25 | 0x26 | 0x27 | 0x28 | 0x2C | 0x2D | 0x2E | 0x5B | 0x5D | 0x90 | 0xA3 | 0xA5
        );
        let mut flags = 0u32;
        if ext {
            flags |= KEYEVENTF_EXTENDEDKEY;
        }
        if up {
            flags |= KEYEVENTF_KEYUP;
        }
        let input = INPUT {
            r#type: INPUT_KEYBOARD,
            u: INPUT_UNION {
                ki: KEYBDINPUT {
                    w_vk: vk,
                    w_scan: scan,
                    dw_flags: flags,
                    time: 0,
                    dw_extra_info: 0,
                },
            },
        };
        let sent = unsafe { SendInput(1, &input, std::mem::size_of::<INPUT>() as i32) };
        if sent != 1 {
            return Err(format!(
                "SendInput(key) failed (GetLastError={}) — target may be elevated (run as administrator)",
                unsafe { GetLastError() }
            ));
        }
        Ok(())
    }

    fn is_extended_modifier(vk: u16) -> bool {
        matches!(vk, 0x5B | 0x5C | 0x5D | 0xA3 | 0xA5)
    }

    fn vk_for(name: &str) -> Option<u16> {
        let n = name.trim().to_lowercase();
        let vk = match n.as_str() {
            "ctrl" | "control" | "ctl" => 0x11,
            "shift" => 0x10,
            "alt" | "option" => 0x12,
            "win" | "windows" | "meta" | "super" | "cmd" | "command" => 0x5B,
            "enter" | "return" | "ok" => 0x0D,
            "esc" | "escape" => 0x1B,
            "tab" => 0x09,
            "space" | "spacebar" => 0x20,
            "backspace" | "back" | "bksp" => 0x08,
            "delete" | "del" => 0x2E,
            "insert" | "ins" => 0x2D,
            "home" => 0x24,
            "end" => 0x23,
            "pageup" | "pgup" | "prior" => 0x21,
            "pagedown" | "pgdn" | "next" => 0x22,
            "up" | "arrowup" => 0x26,
            "down" | "arrowdown" => 0x28,
            "left" | "arrowleft" => 0x25,
            "right" | "arrowright" => 0x27,
            "capslock" | "caps" => 0x14,
            "numlock" => 0x90,
            "scrolllock" => 0x91,
            "printscreen" | "prtsc" | "print" => 0x2C,
            "pause" => 0x13,
            "apps" | "menu" | "contextmenu" => 0x5D,
            "minus" | "-" => 0xBD,
            "equal" | "=" => 0xBB,
            "comma" | "," => 0xBC,
            "period" | "." => 0xBE,
            "slash" | "/" => 0xBF,
            "backslash" | "\\" => 0xDC,
            "semicolon" | ";" => 0xBA,
            "quote" | "'" => 0xDE,
            "backtick" | "`" | "grave" => 0xC0,
            "bracketleft" | "[" => 0xDB,
            "bracketright" | "]" => 0xDD,
            "plus" => 0xBB,
            "multiply" => 0x6A,
            "add" => 0x6B,
            "subtract" => 0x6D,
            "decimal" => 0x6E,
            "divide" => 0x6F,
            _ => {
                if let Some(rest) = n.strip_prefix('f') {
                    if let Ok(k) = rest.parse::<u16>() {
                        if (1..=24).contains(&k) {
                            return Some(0x70 + k - 1);
                        }
                    }
                    return None;
                }
                let chars: Vec<char> = n.chars().collect();
                if chars.len() == 1 {
                    let c = chars[0];
                    if c.is_ascii_alphanumeric() {
                        return Some(c.to_ascii_uppercase() as u16);
                    }
                    // Use the keyboard layout mapping for punctuation / local letters.
                    let scan = unsafe { VkKeyScanW(c as u16) };
                    if scan != -1 {
                        return Some((scan & 0xFF) as u16);
                    }
                }
                return None;
            }
        };
        Some(vk)
    }

    fn is_modifier(vk: u16) -> bool {
        matches!(vk, 0x10 | 0x11 | 0x12 | 0x5B | 0x5C | 0xA0 | 0xA1 | 0xA2 | 0xA3 | 0xA4 | 0xA5)
    }

    fn press_combo(combo: &str) -> Result<(), String> {
        let parts: Vec<&str> = combo
            .split('+')
            .map(|s| s.trim())
            .filter(|s| !s.is_empty())
            .collect();
        if parts.is_empty() {
            return Err("empty key combo".to_string());
        }
        // "ctrl++" style: a trailing '+' token is the plus key itself.
        let mut keys: Vec<u16> = Vec::new();
        for part in &parts {
            let vk = vk_for(part).ok_or_else(|| format!("unknown key: {part}"))?;
            keys.push(vk);
        }
        let (mods, main) = if keys.len() == 1 {
            (&keys[..0], keys[0])
        } else {
            // Everything except the final key is held as a modifier. If the
            // last one is itself a modifier, it is just pressed/released.
            (&keys[..keys.len() - 1], keys[keys.len() - 1])
        };
        for &m in mods {
            let ext = is_extended_modifier(m);
            let scan = unsafe { MapVirtualKeyW(m as u32, 0) } as u16;
            let mut flags = 0u32;
            if ext {
                flags |= KEYEVENTF_EXTENDEDKEY;
            }
            let input = INPUT {
                r#type: INPUT_KEYBOARD,
                u: INPUT_UNION {
                    ki: KEYBDINPUT {
                        w_vk: m,
                        w_scan: scan,
                        dw_flags: flags,
                        time: 0,
                        dw_extra_info: 0,
                    },
                },
            };
            unsafe {
                if SendInput(1, &input, std::mem::size_of::<INPUT>() as i32) != 1 {
                    return Err("SendInput(modifier down) failed".to_string());
                }
            }
            // Release non-modifier companions? All combo prefixes are held.
            if !is_modifier(m) {
                std::thread::sleep(std::time::Duration::from_millis(20));
                let _ = send_key_event(m, true);
                return Err(format!("not a modifier in combo: {combo}"));
            }
            std::thread::sleep(std::time::Duration::from_millis(12));
        }
        let res = (|| {
            send_key_event(main, false)?;
            std::thread::sleep(std::time::Duration::from_millis(24));
            send_key_event(main, true)
        })();
        for &m in mods.iter().rev() {
            std::thread::sleep(std::time::Duration::from_millis(10));
            let _ = send_key_event(m, true);
        }
        res
    }

    pub fn press_key(combo: &str, repeat: u32) -> Result<(), String> {
        for i in 0..repeat.max(1) {
            press_combo(combo)?;
            if i + 1 < repeat {
                std::thread::sleep(std::time::Duration::from_millis(35));
            }
        }
        Ok(())
    }

    fn send_unicode_unit(unit: u16, up: bool) -> Result<(), String> {
        let mut flags = KEYEVENTF_UNICODE;
        if up {
            flags |= KEYEVENTF_KEYUP;
        }
        let input = INPUT {
            r#type: INPUT_KEYBOARD,
            u: INPUT_UNION {
                ki: KEYBDINPUT {
                    w_vk: 0,
                    w_scan: unit,
                    dw_flags: flags,
                    time: 0,
                    dw_extra_info: 0,
                },
            },
        };
        let sent = unsafe { SendInput(1, &input, std::mem::size_of::<INPUT>() as i32) };
        if sent != 1 {
            return Err(format!("SendInput(unicode) failed (GetLastError={})", unsafe { GetLastError() }));
        }
        Ok(())
    }

    pub fn type_text(text: &str, interval_ms: u64) -> Result<(), String> {
        for ch in text.chars() {
            if ch == '\r' {
                continue;
            }
            if ch == '\n' {
                send_key_event(0x0D, false)?;
                std::thread::sleep(std::time::Duration::from_millis(20));
                send_key_event(0x0D, true)?;
                std::thread::sleep(std::time::Duration::from_millis(30));
                continue;
            }
            let mut buf = [0u16; 2];
            for unit in ch.encode_utf16(&mut buf) {
                send_unicode_unit(*unit, false)?;
                send_unicode_unit(*unit, true)?;
            }
            if interval_ms > 0 {
                std::thread::sleep(std::time::Duration::from_millis(interval_ms));
            }
        }
        Ok(())
    }

    #[derive(Clone)]
    pub struct WindowEntry {
        pub handle: i64,
        pub pid: u32,
        pub x: i32,
        pub y: i32,
        pub width: i32,
        pub height: i32,
        pub title: String,
        pub minimized: bool,
        pub focused: bool,
    }

    unsafe extern "system" fn enum_windows_proc(hwnd: HWND, lparam: isize) -> BOOL {
        let out = &mut *(lparam as *mut Vec<WindowEntry>);
        if IsWindowVisible(hwnd) == 0 {
            return 1;
        }
        let title = window_title(hwnd);
        if title.trim().is_empty() {
            return 1;
        }
        let mut rect = RECT::default();
        if GetWindowRect(hwnd, &mut rect) == 0 {
            return 1;
        }
        let w = rect.right - rect.left;
        let h = rect.bottom - rect.top;
        if w < 24 || h < 24 {
            return 1;
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, &mut pid);
        let fg = GetForegroundWindow();
        out.push(WindowEntry {
            handle: hwnd as isize as i64,
            pid,
            x: rect.left,
            y: rect.top,
            width: w,
            height: h,
            title,
            minimized: IsIconic(hwnd) != 0,
            focused: hwnd == fg,
        });
        1
    }

    pub fn list_windows() -> Vec<WindowEntry> {
        let mut out: Vec<WindowEntry> = Vec::new();
        unsafe {
            EnumWindows(enum_windows_proc, &mut out as *mut _ as isize);
        }
        // Foreground window first, then by area (largest first).
        out.sort_by(|a, b| {
            b.focused
                .cmp(&a.focused)
                .then_with(|| (b.width as i64 * b.height as i64).cmp(&(a.width as i64 * a.height as i64)))
        });
        out
    }

    pub fn focus_window(handle: Option<i64>, title: Option<&str>) -> Result<String, String> {
        let mut target: Option<(HWND, String)> = None;
        if let Some(h) = handle {
            let hwnd = h as isize as HWND;
            unsafe {
                if IsWindow(hwnd) == 0 {
                    return Err(format!("window handle {h} not found"));
                }
                target = Some((hwnd, window_title(hwnd)));
            }
        } else if let Some(q) = title {
            let ql = q.to_lowercase();
            let list = list_windows();
            let best = list
                .iter()
                .find(|w| w.title.to_lowercase() == ql)
                .or_else(|| list.iter().find(|w| w.title.to_lowercase().contains(&ql)))
                .cloned();
            match best {
                Some(w) => target = Some((w.handle as isize as HWND, w.title)),
                None => return Err(format!("no visible window title contains \"{q}\"")),
            }
        }
        let Some((hwnd, wtitle)) = target else {
            return Err("handle or title is required".to_string());
        };
        unsafe {
            let fg = GetForegroundWindow();
            let fg_tid = if fg.is_null() {
                0
            } else {
                GetWindowThreadProcessId(fg, std::ptr::null_mut())
            };
            let cur_tid = GetCurrentThreadId();
            let attached = fg_tid != 0 && fg_tid != cur_tid && AttachThreadInput(cur_tid, fg_tid, 1) != 0;
            if IsIconic(hwnd) != 0 {
                ShowWindow(hwnd, SW_RESTORE);
            } else {
                ShowWindow(hwnd, SW_SHOW);
            }
            BringWindowToTop(hwnd);
            let ok = SetForegroundWindow(hwnd);
            if attached {
                AttachThreadInput(cur_tid, fg_tid, 0);
            }
            if ok == 0 {
                // Fallback: a short Alt tap usually unlocks SetForegroundWindow.
                let _ = send_key_event(0x12, false);
                let _ = send_key_event(0x12, true);
                let _ = SetForegroundWindow(hwnd);
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(160));
        Ok(format!("{wtitle} (handle {})", hwnd as isize))
    }

    pub fn launch_target(target: &str, args: Option<&str>) -> Result<(), String> {
        let op = wide("open");
        let file = wide(target);
        let params = args.map(wide);
        let ret = unsafe {
            ShellExecuteW(
                std::ptr::null_mut(),
                op.as_ptr(),
                file.as_ptr(),
                params.as_ref().map(|p| p.as_ptr()).unwrap_or(std::ptr::null()),
                std::ptr::null(),
                SW_SHOWNORMAL,
            )
        };
        if ret <= 32 {
            return Err(format!(
                "ShellExecuteW failed for \"{target}\" (code {ret})"
            ));
        }
        Ok(())
    }

    pub fn window_valid(handle: i64) -> bool {
        unsafe { IsWindow(handle as isize as HWND) != 0 }
    }

    pub fn window_pid(handle: i64) -> u32 {
        let mut pid = 0u32;
        unsafe {
            GetWindowThreadProcessId(handle as isize as HWND, &mut pid);
        }
        pid
    }

    pub fn window_title_of(handle: i64) -> String {
        window_title(handle as isize as HWND)
    }

    pub fn window_rect_of(handle: i64) -> Option<(i32, i32, i32, i32)> {
        let mut rect = RECT::default();
        let ok = unsafe { GetWindowRect(handle as isize as HWND, &mut rect) };
        if ok == 0 {
            return None;
        }
        Some((rect.left, rect.top, rect.right - rect.left, rect.bottom - rect.top))
    }

    pub fn window_minimized(handle: i64) -> bool {
        unsafe { IsIconic(handle as isize as HWND) != 0 }
    }

    pub fn foreground_hwnd() -> i64 {
        unsafe { GetForegroundWindow() as isize as i64 }
    }

    /// Full executable path of a process (None when it cannot be queried).
    pub fn process_exe(pid: u32) -> Option<String> {
        if pid == 0 {
            return None;
        }
        unsafe {
            let h = OpenProcess(0x1000 /* PROCESS_QUERY_LIMITED_INFORMATION */, 0, pid);
            if h.is_null() {
                return None;
            }
            let mut buf = vec![0u16; 1024];
            let mut len = buf.len() as u32;
            let ok = QueryFullProcessImageNameW(h, 0, buf.as_mut_ptr(), &mut len);
            CloseHandle(h);
            if ok == 0 || len == 0 {
                return None;
            }
            Some(String::from_utf16_lossy(&buf[..len as usize]))
        }
    }

    /// True when the process runs elevated (or its token cannot be inspected,
    /// which we treat as elevated for safety).
    pub fn process_elevated(pid: u32) -> bool {
        #[repr(C)]
        struct TokenElevation {
            token_is_elevated: u32,
        }
        if pid == 0 {
            return true;
        }
        unsafe {
            let h = OpenProcess(0x1000, 0, pid);
            if h.is_null() {
                return true;
            }
            let mut tok: HANDLE = std::ptr::null_mut();
            let ok = OpenProcessToken(h, 0x0008 /* TOKEN_QUERY */, &mut tok);
            let mut elevated = true;
            if ok != 0 && !tok.is_null() {
                let mut info = TokenElevation { token_is_elevated: 0 };
                let mut ret_len = 0u32;
                let ok2 = GetTokenInformation(
                    tok,
                    20, // TokenElevation
                    &mut info as *mut TokenElevation as *mut c_void,
                    std::mem::size_of::<TokenElevation>() as u32,
                    &mut ret_len,
                );
                if ok2 != 0 {
                    elevated = info.token_is_elevated != 0;
                }
                CloseHandle(tok);
            }
            CloseHandle(h);
            elevated
        }
    }

    /// Capture one top-level window as RGBA: PrintWindow (PW_RENDERFULLCONTENT)
    /// with a BitBlt of the window rectangle on screen as a fallback.
    pub fn capture_window_rgba(handle: i64) -> Result<(Vec<u8>, u32, u32), String> {
        init_dpi();
        let hwnd = handle as isize as HWND;
        unsafe {
            let mut rect = RECT::default();
            if GetWindowRect(hwnd, &mut rect) == 0 {
                return Err("GetWindowRect failed".to_string());
            }
            let w = rect.right - rect.left;
            let h = rect.bottom - rect.top;
            if w <= 0 || h <= 0 {
                return Err("окно свёрнуто или имеет нулевой размер".to_string());
            }
            let (wu, hu) = (w as u32, h as u32);
            let screen_dc = GetDC(std::ptr::null_mut());
            if screen_dc.is_null() {
                return Err("GetDC failed".to_string());
            }
            let mem_dc = CreateCompatibleDC(screen_dc);
            if mem_dc.is_null() {
                ReleaseDC(std::ptr::null_mut(), screen_dc);
                return Err("CreateCompatibleDC failed".to_string());
            }
            let bmi = BITMAPINFO {
                bmi_header: BITMAPINFOHEADER {
                    bi_size: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    bi_width: w,
                    bi_height: -h,
                    bi_planes: 1,
                    bi_bit_count: 32,
                    bi_compression: 0,
                    bi_size_image: 0,
                    bi_x_pels_per_meter: 0,
                    bi_y_pels_per_meter: 0,
                    bi_clr_used: 0,
                    bi_clr_important: 0,
                },
                bmi_colors: [0],
            };
            let mut bits: *mut c_void = std::ptr::null_mut();
            let bmp = CreateDIBSection(mem_dc, &bmi, DIB_RGB_COLORS, &mut bits, std::ptr::null_mut(), 0);
            if bmp.is_null() || bits.is_null() {
                DeleteDC(mem_dc);
                ReleaseDC(std::ptr::null_mut(), screen_dc);
                return Err("CreateDIBSection failed".to_string());
            }
            let old = SelectObject(mem_dc, bmp);
            let pw = PrintWindow(hwnd, mem_dc, 2 /* PW_RENDERFULLCONTENT */);
            let ok = if pw != 0 {
                1
            } else {
                BitBlt(
                    mem_dc,
                    0,
                    0,
                    w,
                    h,
                    screen_dc,
                    rect.left,
                    rect.top,
                    SRCCOPY | CAPTUREBLT,
                )
            };
            let result = if ok == 0 {
                Err(format!("PrintWindow/BitBlt failed (GetLastError={})", GetLastError()))
            } else {
                let src = std::slice::from_raw_parts(bits as *const u8, wu as usize * hu as usize * 4);
                let mut rgba = vec![0u8; wu as usize * hu as usize * 4];
                for (s, d) in src.chunks_exact(4).zip(rgba.chunks_exact_mut(4)) {
                    d[0] = s[2];
                    d[1] = s[1];
                    d[2] = s[0];
                    d[3] = 255;
                }
                Ok(rgba)
            };
            SelectObject(mem_dc, old);
            DeleteObject(bmp);
            DeleteDC(mem_dc);
            ReleaseDC(std::ptr::null_mut(), screen_dc);
            result.map(|rgba| (rgba, wu, hu))
        }
    }

    fn open_clipboard_retry() -> bool {
        for _ in 0..12 {
            let ok = unsafe { OpenClipboard(std::ptr::null_mut()) };
            if ok != 0 {
                return true;
            }
            std::thread::sleep(std::time::Duration::from_millis(30));
        }
        false
    }

    pub fn clipboard_get() -> Result<String, String> {
        unsafe {
            if IsClipboardFormatAvailable(CF_UNICODETEXT) == 0 {
                return Ok(String::new());
            }
            if !open_clipboard_retry() {
                return Err("OpenClipboard failed (clipboard is busy)".to_string());
            }
            let handle = GetClipboardData(CF_UNICODETEXT);
            if handle.is_null() {
                CloseClipboard();
                return Ok(String::new());
            }
            let ptr = GlobalLock(handle) as *const u16;
            let mut out = String::new();
            if !ptr.is_null() {
                let mut units: Vec<u16> = Vec::new();
                let mut i = 0usize;
                while i < 2_000_000 {
                    let u = *ptr.add(i);
                    if u == 0 {
                        break;
                    }
                    units.push(u);
                    i += 1;
                }
                GlobalUnlock(handle);
                out = String::from_utf16_lossy(&units);
            }
            CloseClipboard();
            Ok(out)
        }
    }

    pub fn clipboard_set(text: &str) -> Result<(), String> {
        let units: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
        let bytes = units.len() * 2;
        unsafe {
            let hmem = GlobalAlloc(GMEM_MOVEABLE, bytes);
            if hmem.is_null() {
                return Err("GlobalAlloc failed".to_string());
            }
            let dst = GlobalLock(hmem) as *mut u16;
            if dst.is_null() {
                GlobalFree(hmem);
                return Err("GlobalLock failed".to_string());
            }
            std::ptr::copy_nonoverlapping(units.as_ptr(), dst, units.len());
            GlobalUnlock(hmem);
            if !open_clipboard_retry() {
                GlobalFree(hmem);
                return Err("OpenClipboard failed (clipboard is busy)".to_string());
            }
            let _ = EmptyClipboard();
            let set = SetClipboardData(CF_UNICODETEXT, hmem);
            CloseClipboard();
            if set.is_null() {
                GlobalFree(hmem);
                return Err("SetClipboardData failed".to_string());
            }
        }
        Ok(())
    }

}

// ---------------------------------------------------------------------------
// Non-Windows stub: the MCP server still speaks the protocol and explains
// that desktop control needs Windows.
// ---------------------------------------------------------------------------

#[cfg(not(windows))]
mod imp {
    pub struct ScreenInfo {
        pub x: i32,
        pub y: i32,
        pub width: u32,
        pub height: u32,
        pub cursor_x: i32,
        pub cursor_y: i32,
        pub active_title: String,
    }

    pub struct WindowEntry {
        pub handle: i64,
        pub pid: u32,
        pub x: i32,
        pub y: i32,
        pub width: i32,
        pub height: i32,
        pub title: String,
        pub minimized: bool,
        pub focused: bool,
    }

    const ERR: &str = "desktop control is implemented for Windows in this build";

    pub fn screen_info() -> ScreenInfo {
        ScreenInfo {
            x: 0,
            y: 0,
            width: 0,
            height: 0,
            cursor_x: 0,
            cursor_y: 0,
            active_title: String::new(),
        }
    }

    pub fn capture_rgba(_x: i32, _y: i32, _w: u32, _h: u32) -> Result<Vec<u8>, String> {
        Err(ERR.to_string())
    }

    pub fn move_cursor(_x: i32, _y: i32) -> Result<(), String> {
        Err(ERR.to_string())
    }

    pub fn mouse_button(_button: &str, _down: bool) -> Result<(), String> {
        Err(ERR.to_string())
    }

    pub fn mouse_wheel(_direction: &str, _amount: i32) -> Result<(), String> {
        Err(ERR.to_string())
    }

    pub fn press_key(_combo: &str, _repeat: u32) -> Result<(), String> {
        Err(ERR.to_string())
    }

    pub fn type_text(_text: &str, _interval_ms: u64) -> Result<(), String> {
        Err(ERR.to_string())
    }

    pub fn list_windows() -> Vec<WindowEntry> {
        Vec::new()
    }

    pub fn focus_window(_handle: Option<i64>, _title: Option<&str>) -> Result<String, String> {
        Err(ERR.to_string())
    }

    pub fn launch_target(_target: &str, _args: Option<&str>) -> Result<(), String> {
        Err(ERR.to_string())
    }

    pub fn window_valid(_handle: i64) -> bool {
        false
    }

    pub fn window_pid(_handle: i64) -> u32 {
        0
    }

    pub fn window_title_of(_handle: i64) -> String {
        String::new()
    }

    pub fn window_rect_of(_handle: i64) -> Option<(i32, i32, i32, i32)> {
        None
    }

    pub fn window_minimized(_handle: i64) -> bool {
        false
    }

    pub fn foreground_hwnd() -> i64 {
        0
    }

    pub fn process_exe(_pid: u32) -> Option<String> {
        None
    }

    pub fn process_elevated(_pid: u32) -> bool {
        false
    }

    pub fn capture_window_rgba(_handle: i64) -> Result<(Vec<u8>, u32, u32), String> {
        Err(ERR.to_string())
    }

    pub fn clipboard_get() -> Result<String, String> {
        Err(ERR.to_string())
    }

    pub fn clipboard_set(_text: &str) -> Result<(), String> {
        Err(ERR.to_string())
    }
}

// ---------------------------------------------------------------------------
// UI Automation layer: tree snapshots + element actions (Codex-style computer
// use). The cache of indexed elements lives in a thread-local because COM
// interfaces are apartment-bound; the MCP server handles requests on one thread.
// ---------------------------------------------------------------------------

#[cfg(windows)]
mod uia {
    use std::cell::RefCell;
    use std::collections::HashMap;
    use windows::core::BSTR;
    use windows::Win32::Foundation::HWND;
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED,
    };
    use windows::Win32::UI::Accessibility::*;

    #[derive(Clone, Debug)]
    pub struct Node {
        pub index: usize,
        pub depth: usize,
        pub parent: Option<usize>,
        pub role: String,
        pub name: String,
        pub automation_id: String,
        pub value: String,
        pub toggle: String,
        pub expand: String,
        pub selected: Option<bool>,
        pub bounds: (i32, i32, i32, i32),
        pub enabled: bool,
        pub offscreen: bool,
        pub focused: bool,
        pub patterns: Vec<String>,
    }

    pub struct Snapshot {
        pub nodes: Vec<Node>,
        pub truncated: bool,
        pub first: bool,
        pub diff: Vec<String>,
    }

    struct Cached {
        nodes: Vec<Node>,
        elements: Vec<IUIAutomationElement>,
        keys: Vec<String>,
        states: Vec<String>,
    }

    thread_local! {
        static AUTO: RefCell<Option<IUIAutomation>> = RefCell::new(None);
        static CACHE: RefCell<HashMap<isize, Cached>> = RefCell::new(HashMap::new());
    }

    fn automation() -> Result<IUIAutomation, String> {
        AUTO.with(|cell| {
            let mut b = cell.borrow_mut();
            if let Some(a) = b.as_ref() {
                return Ok(a.clone());
            }
            unsafe {
                let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
                let a: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER)
                    .map_err(|e| format!("UI Automation недоступен: {e}"))?;
                *b = Some(a.clone());
                Ok(a)
            }
        })
    }

    fn role_name(id: i32) -> String {
        let s = match id {
            50000 => "button",
            50001 => "calendar",
            50002 => "checkbox",
            50003 => "combobox",
            50004 => "edit",
            50005 => "link",
            50006 => "image",
            50007 => "listitem",
            50008 => "list",
            50009 => "menu",
            50010 => "menubar",
            50011 => "menuitem",
            50012 => "progressbar",
            50013 => "radio",
            50014 => "scrollbar",
            50015 => "slider",
            50016 => "spinner",
            50017 => "statusbar",
            50018 => "tab",
            50019 => "tabitem",
            50020 => "text",
            50021 => "toolbar",
            50022 => "tooltip",
            50023 => "tree",
            50024 => "treeitem",
            50025 => "custom",
            50026 => "group",
            50027 => "thumb",
            50028 => "datagrid",
            50029 => "dataitem",
            50030 => "document",
            50031 => "splitbutton",
            50032 => "window",
            50033 => "pane",
            50034 => "header",
            50035 => "headeritem",
            50036 => "table",
            50037 => "titlebar",
            50038 => "separator",
            50039 => "semanticzoom",
            50040 => "appbar",
            _ => "element",
        };
        s.to_string()
    }

    fn bstr(r: windows::core::Result<BSTR>) -> String {
        r.map(|b| b.to_string()).unwrap_or_default()
    }

    unsafe fn describe(
        el: &IUIAutomationElement,
        index: usize,
        depth: usize,
        parent: Option<usize>,
    ) -> Node {
        let role = role_name(el.CurrentControlType().map(|c| c.0).unwrap_or(0));
        let name = bstr(el.CurrentName()).trim().to_string();
        let automation_id = bstr(el.CurrentAutomationId());
        let r = el.CurrentBoundingRectangle().unwrap_or_default();
        let bounds = (r.left, r.top, r.right - r.left, r.bottom - r.top);
        let enabled = el.CurrentIsEnabled().map(|b| b.as_bool()).unwrap_or(true);
        let offscreen = el.CurrentIsOffscreen().map(|b| b.as_bool()).unwrap_or(false);
        let focused = el.CurrentHasKeyboardFocus().map(|b| b.as_bool()).unwrap_or(false);

        let mut patterns: Vec<String> = Vec::new();
        let mut value = String::new();
        if let Ok(vp) = el.GetCurrentPatternAs::<IUIAutomationValuePattern>(UIA_ValuePatternId) {
            patterns.push("value".to_string());
            if let Ok(v) = vp.CurrentValue() {
                value = v.to_string();
            }
            if vp.CurrentIsReadOnly().map(|b| b.as_bool()).unwrap_or(false) {
                patterns.push("readonly".to_string());
            }
        }
        if let Ok(rp) = el.GetCurrentPatternAs::<IUIAutomationRangeValuePattern>(UIA_RangeValuePatternId) {
            patterns.push("range".to_string());
            if value.is_empty() {
                if let Ok(v) = rp.CurrentValue() {
                    value = format!("{}", (v * 1000.0).round() / 1000.0);
                }
            }
            if rp.CurrentIsReadOnly().map(|b| b.as_bool()).unwrap_or(false)
                && !patterns.iter().any(|p| p == "readonly")
            {
                patterns.push("readonly".to_string());
            }
        }
        if el
            .GetCurrentPatternAs::<IUIAutomationInvokePattern>(UIA_InvokePatternId)
            .is_ok()
        {
            patterns.push("invoke".to_string());
        }
        let mut toggle = String::new();
        if let Ok(tp) = el.GetCurrentPatternAs::<IUIAutomationTogglePattern>(UIA_TogglePatternId) {
            patterns.push("toggle".to_string());
            toggle = match tp.CurrentToggleState() {
                Ok(s) if s == ToggleState_On => "on",
                Ok(s) if s == ToggleState_Off => "off",
                Ok(s) if s == ToggleState_Indeterminate => "mixed",
                _ => "",
            }
            .to_string();
        }
        let mut expand = String::new();
        if let Ok(ep) =
            el.GetCurrentPatternAs::<IUIAutomationExpandCollapsePattern>(UIA_ExpandCollapsePatternId)
        {
            patterns.push("expand".to_string());
            expand = match ep.CurrentExpandCollapseState() {
                Ok(s) if s == ExpandCollapseState_Expanded => "expanded",
                Ok(s) if s == ExpandCollapseState_Collapsed => "collapsed",
                Ok(s) if s == ExpandCollapseState_PartiallyExpanded => "partial",
                _ => "",
            }
            .to_string();
        }
        if el
            .GetCurrentPatternAs::<IUIAutomationScrollPattern>(UIA_ScrollPatternId)
            .is_ok()
        {
            patterns.push("scroll".to_string());
        }
        if el
            .GetCurrentPatternAs::<IUIAutomationScrollItemPattern>(UIA_ScrollItemPatternId)
            .is_ok()
        {
            patterns.push("scrollitem".to_string());
        }
        let mut selected = None;
        if let Ok(sp) =
            el.GetCurrentPatternAs::<IUIAutomationSelectionItemPattern>(UIA_SelectionItemPatternId)
        {
            patterns.push("select".to_string());
            selected = sp.CurrentIsSelected().ok().map(|b| b.as_bool());
        }
        if el
            .GetCurrentPatternAs::<IUIAutomationLegacyIAccessiblePattern>(UIA_LegacyIAccessiblePatternId)
            .is_ok()
        {
            patterns.push("default".to_string());
        }
        if el.CurrentIsKeyboardFocusable().map(|b| b.as_bool()).unwrap_or(false) {
            patterns.push("focusable".to_string());
        }

        Node {
            index,
            depth,
            parent,
            role,
            name,
            automation_id,
            value,
            toggle,
            expand,
            selected,
            bounds,
            enabled,
            offscreen,
            focused,
            patterns,
        }
    }

    fn keys_for(nodes: &[Node]) -> Vec<String> {
        let mut counts: HashMap<String, usize> = HashMap::new();
        nodes
            .iter()
            .map(|n| {
                let base = format!("{}|{}|{}", n.role, n.name, n.automation_id);
                let c = counts.entry(base.clone()).or_insert(0);
                *c += 1;
                format!("{base}#{c}")
            })
            .collect()
    }

    fn state_of(n: &Node) -> String {
        format!(
            "val={}|tog={}|exp={}|sel={:?}|en={}|off={}|foc={}",
            n.value, n.toggle, n.expand, n.selected, n.enabled, n.offscreen, n.focused
        )
    }

    fn state_brief(n: &Node) -> String {
        let mut parts: Vec<String> = Vec::new();
        if !n.value.is_empty() {
            parts.push(format!("value={:?}", crate::desktop::clip(&n.value, 60)));
        }
        if !n.toggle.is_empty() {
            parts.push(format!("toggle={}", n.toggle));
        }
        if !n.expand.is_empty() {
            parts.push(format!("expand={}", n.expand));
        }
        if n.selected == Some(true) {
            parts.push("selected".to_string());
        }
        if n.focused {
            parts.push("focused".to_string());
        }
        if !n.enabled {
            parts.push("disabled".to_string());
        }
        if n.offscreen {
            parts.push("offscreen".to_string());
        }
        parts.join(" ")
    }

    #[allow(clippy::too_many_arguments)]
    unsafe fn visit(
        walker: &IUIAutomationTreeWalker,
        el: &IUIAutomationElement,
        depth: usize,
        parent: Option<usize>,
        max_depth: usize,
        max_nodes: usize,
        nodes: &mut Vec<Node>,
        elements: &mut Vec<IUIAutomationElement>,
        truncated: &mut bool,
    ) {
        if nodes.len() >= max_nodes {
            *truncated = true;
            return;
        }
        let index = nodes.len() + 1;
        let node = describe(el, index, depth, parent);
        let child = walker.GetFirstChildElement(el).ok();
        let has_children = child.is_some();
        nodes.push(node);
        elements.push(el.clone());
        if !has_children {
            return;
        }
        if depth >= max_depth {
            *truncated = true;
            return;
        }
        let mut cur = child;
        while let Some(c) = cur {
            if nodes.len() >= max_nodes {
                *truncated = true;
                break;
            }
            visit(walker, &c, depth + 1, Some(index), max_depth, max_nodes, nodes, elements, truncated);
            cur = walker.GetNextSiblingElement(&c).ok();
        }
    }

    /// Walk the ControlView tree of `hwnd` (max_depth / max_nodes caps) and
    /// diff it against the previous snapshot of the same window.
    pub fn snapshot(hwnd: isize, max_depth: usize, max_nodes: usize) -> Result<Snapshot, String> {
        let auto = automation()?;
        let root = unsafe { auto.ElementFromHandle(HWND(hwnd)) }
            .map_err(|e| format!("не удалось получить UI Automation дерево окна: {e}"))?;
        let walker = unsafe { auto.ControlViewWalker() }
            .map_err(|e| format!("ControlViewWalker: {e}"))?;
        let mut nodes: Vec<Node> = Vec::new();
        let mut elements: Vec<IUIAutomationElement> = Vec::new();
        let mut truncated = false;
        unsafe {
            visit(
                &walker,
                &root,
                0,
                None,
                max_depth,
                max_nodes,
                &mut nodes,
                &mut elements,
                &mut truncated,
            );
        }
        let new_keys = keys_for(&nodes);
        let new_states: Vec<String> = nodes.iter().map(state_of).collect();

        let old = CACHE.with(|c| {
            c.borrow()
                .get(&hwnd)
                .map(|cached| (cached.keys.clone(), cached.states.clone(), cached.nodes.clone()))
        });

        let mut diff: Vec<String> = Vec::new();
        let first = old.is_none();
        if let Some((old_keys, old_states, old_nodes)) = old {
            let old_map: HashMap<&str, usize> = old_keys
                .iter()
                .enumerate()
                .map(|(i, k)| (k.as_str(), i))
                .collect();
            let new_key_set: std::collections::HashSet<&str> =
                new_keys.iter().map(|k| k.as_str()).collect();
            for (i, n) in nodes.iter().enumerate() {
                match old_map.get(new_keys[i].as_str()) {
                    Some(&oi) => {
                        if old_states[oi] != new_states[i] {
                            diff.push(format!(
                                "~ [{}] {} \"{}\": {} -> {}",
                                n.index,
                                n.role,
                                crate::desktop::clip(&n.name, 70),
                                state_brief(&old_nodes[oi]),
                                state_brief(n)
                            ));
                        }
                    }
                    None => {
                        let b = state_brief(n);
                        diff.push(format!(
                            "+ [{}] {} \"{}\"{}",
                            n.index,
                            n.role,
                            crate::desktop::clip(&n.name, 70),
                            if b.is_empty() { String::new() } else { format!(" ({b})") }
                        ));
                    }
                }
            }
            for (oi, onode) in old_nodes.iter().enumerate() {
                if !new_key_set.contains(old_keys[oi].as_str()) {
                    diff.push(format!(
                        "- [{}] {} \"{}\"",
                        onode.index,
                        onode.role,
                        crate::desktop::clip(&onode.name, 70)
                    ));
                }
            }
        }

        CACHE.with(|c| {
            c.borrow_mut().insert(
                hwnd,
                Cached {
                    nodes: nodes.clone(),
                    elements,
                    keys: new_keys,
                    states: new_states,
                },
            );
        });

        Ok(Snapshot {
            nodes,
            truncated,
            first,
            diff,
        })
    }

    fn element_at(hwnd: isize, index: usize) -> Result<IUIAutomationElement, String> {
        if index == 0 {
            return Err("Индекс элемента начинается с 1 (см. get_window_state).".to_string());
        }
        CACHE.with(|c| {
            let b = c.borrow();
            let Some(cached) = b.get(&hwnd) else {
                return Err(
                    "Сначала вызовите get_window_state для этого окна, чтобы получить индексы элементов."
                        .to_string(),
                );
            };
            cached.elements.get(index - 1).cloned().ok_or_else(|| {
                format!(
                    "Элемент [{index}] не найден в последнем снимке окна (в дереве {} элементов). Вызовите get_window_state заново.",
                    cached.nodes.len()
                )
            })
        })
    }

    pub fn element_info(hwnd: isize, index: usize) -> Result<(String, String, Vec<String>), String> {
        CACHE.with(|c| {
            let b = c.borrow();
            let Some(cached) = b.get(&hwnd) else {
                return Err(
                    "Сначала вызовите get_window_state для этого окна, чтобы получить индексы элементов."
                        .to_string(),
                );
            };
            let n = cached.nodes.get(index.saturating_sub(1)).ok_or_else(|| {
                format!(
                    "Элемент [{index}] не найден в последнем снимке окна (в дереве {} элементов). Вызовите get_window_state заново.",
                    cached.nodes.len()
                )
            })?;
            Ok((n.role.clone(), n.name.clone(), n.patterns.clone()))
        })
    }

    pub fn element_bounds(hwnd: isize, index: usize) -> Result<(i32, i32, i32, i32), String> {
        let el = element_at(hwnd, index)?;
        unsafe {
            let r = el
                .CurrentBoundingRectangle()
                .map_err(|e| format!("не удалось получить границы элемента [{index}]: {e}"))?;
            Ok((r.left, r.top, r.right - r.left, r.bottom - r.top))
        }
    }

    pub fn scroll_into_view(hwnd: isize, index: usize) -> bool {
        let Ok(el) = element_at(hwnd, index) else {
            return false;
        };
        unsafe {
            if let Ok(si) = el.GetCurrentPatternAs::<IUIAutomationScrollItemPattern>(UIA_ScrollItemPatternId) {
                return si.ScrollIntoView().is_ok();
            }
        }
        false
    }

    pub fn focus_element(hwnd: isize, index: usize) -> Result<(), String> {
        let el = element_at(hwnd, index)?;
        unsafe { el.SetFocus().map_err(|e| format!("SetFocus [{index}]: {e}")) }
    }

    pub fn invoke(hwnd: isize, index: usize) -> Result<(), String> {
        let el = element_at(hwnd, index)?;
        unsafe {
            let p = el
                .GetCurrentPatternAs::<IUIAutomationInvokePattern>(UIA_InvokePatternId)
                .map_err(|_| format!("Элемент [{index}] не поддерживает Invoke."))?;
            p.Invoke().map_err(|e| format!("Invoke [{index}]: {e}"))
        }
    }

    pub fn toggle(hwnd: isize, index: usize) -> Result<(), String> {
        let el = element_at(hwnd, index)?;
        unsafe {
            let p = el
                .GetCurrentPatternAs::<IUIAutomationTogglePattern>(UIA_TogglePatternId)
                .map_err(|_| format!("Элемент [{index}] не поддерживает Toggle."))?;
            p.Toggle().map_err(|e| format!("Toggle [{index}]: {e}"))
        }
    }

    pub fn toggle_expand(hwnd: isize, index: usize) -> Result<(), String> {
        let el = element_at(hwnd, index)?;
        unsafe {
            let p = el
                .GetCurrentPatternAs::<IUIAutomationExpandCollapsePattern>(UIA_ExpandCollapsePatternId)
                .map_err(|_| format!("Элемент [{index}] не поддерживает ExpandCollapse."))?;
            let st = p.CurrentExpandCollapseState().unwrap_or(ExpandCollapseState_Collapsed);
            if st == ExpandCollapseState_Expanded {
                p.Collapse().map_err(|e| format!("Collapse [{index}]: {e}"))
            } else {
                p.Expand().map_err(|e| format!("Expand [{index}]: {e}"))
            }
        }
    }

    pub fn set_expand(hwnd: isize, index: usize, expand: bool) -> Result<(), String> {
        let el = element_at(hwnd, index)?;
        unsafe {
            let p = el
                .GetCurrentPatternAs::<IUIAutomationExpandCollapsePattern>(UIA_ExpandCollapsePatternId)
                .map_err(|_| format!("Элемент [{index}] не поддерживает ExpandCollapse."))?;
            if expand {
                p.Expand().map_err(|e| format!("Expand [{index}]: {e}"))
            } else {
                p.Collapse().map_err(|e| format!("Collapse [{index}]: {e}"))
            }
        }
    }

    pub fn select_item(hwnd: isize, index: usize) -> Result<(), String> {
        let el = element_at(hwnd, index)?;
        unsafe {
            let p = el
                .GetCurrentPatternAs::<IUIAutomationSelectionItemPattern>(UIA_SelectionItemPatternId)
                .map_err(|_| format!("Элемент [{index}] не поддерживает SelectionItem."))?;
            p.Select().map_err(|e| format!("Select [{index}]: {e}"))
        }
    }

    pub fn default_action(hwnd: isize, index: usize) -> Result<(), String> {
        let el = element_at(hwnd, index)?;
        unsafe {
            let p = el
                .GetCurrentPatternAs::<IUIAutomationLegacyIAccessiblePattern>(UIA_LegacyIAccessiblePatternId)
                .map_err(|_| format!("Элемент [{index}] не поддерживает DefaultAction."))?;
            p.DoDefaultAction()
                .map_err(|e| format!("DefaultAction [{index}]: {e}"))
        }
    }

    pub fn set_value(hwnd: isize, index: usize, value: &str) -> Result<(), String> {
        let el = element_at(hwnd, index)?;
        unsafe {
            if let Ok(vp) = el.GetCurrentPatternAs::<IUIAutomationValuePattern>(UIA_ValuePatternId) {
                if vp.CurrentIsReadOnly().map(|b| b.as_bool()).unwrap_or(false) {
                    return Err(format!("Элемент [{index}] только для чтения."));
                }
                let b = BSTR::from(value);
                vp.SetValue(&b)
                    .map_err(|e| format!("ValuePattern.SetValue [{index}]: {e}"))?;
                return Ok(());
            }
            if let Ok(rp) = el.GetCurrentPatternAs::<IUIAutomationRangeValuePattern>(UIA_RangeValuePatternId) {
                if rp.CurrentIsReadOnly().map(|b| b.as_bool()).unwrap_or(false) {
                    return Err(format!("Элемент [{index}] только для чтения."));
                }
                let num: f64 = value
                    .trim()
                    .replace(',', ".")
                    .parse()
                    .map_err(|_| format!("Элемент [{index}] — ползунок/счётчик, значение должно быть числом."))?;
                rp.SetValue(num)
                    .map_err(|e| format!("RangeValuePattern.SetValue [{index}]: {e}"))?;
                return Ok(());
            }
            if let Ok(lp) = el.GetCurrentPatternAs::<IUIAutomationLegacyIAccessiblePattern>(UIA_LegacyIAccessiblePatternId) {
                let wide: Vec<u16> = value.encode_utf16().chain(std::iter::once(0)).collect();
                lp.SetValue(windows::core::PCWSTR(wide.as_ptr()))
                    .map_err(|e| format!("LegacyIAccessible.SetValue [{index}]: {e}"))?;
                return Ok(());
            }
        }
        Err(format!(
            "Элемент [{index}] не поддерживает установку значения (нет ValuePattern/RangeValue). Используйте click по элементу и type_text."
        ))
    }

    fn scroll_pattern_of(el: &IUIAutomationElement) -> Option<IUIAutomationScrollPattern> {
        unsafe {
            el.GetCurrentPatternAs::<IUIAutomationScrollPattern>(UIA_ScrollPatternId)
                .ok()
        }
    }

    /// Scroll a container via ScrollPattern: `index > 0` targets the element
    /// (or its nearest scrollable ancestor), `index == 0` uses the first
    /// scrollable element from the last snapshot. Returns Ok(false) when no
    /// scroll pattern is available so the caller can fall back to the wheel.
    pub fn scroll_pattern(hwnd: isize, index: usize, direction: &str, amount: i32) -> Result<bool, String> {
        if index > 0 {
            let el = element_at(hwnd, index)?;
            unsafe {
                if let Ok(si) = el.GetCurrentPatternAs::<IUIAutomationScrollItemPattern>(UIA_ScrollItemPatternId) {
                    let _ = si.ScrollIntoView();
                    std::thread::sleep(std::time::Duration::from_millis(150));
                }
            }
        }
        let found = CACHE.with(|c| {
            let b = c.borrow();
            let cached = b.get(&hwnd)?;
            let mut pos = if index > 0 {
                if index > cached.nodes.len() {
                    return None;
                }
                Some(index - 1)
            } else {
                cached
                    .nodes
                    .iter()
                    .position(|n| n.patterns.iter().any(|p| p == "scroll"))
            };
            let mut guard = 0;
            while let Some(p) = pos {
                if cached.nodes[p].patterns.iter().any(|x| x == "scroll") {
                    return cached
                        .elements
                        .get(p)
                        .and_then(|el| scroll_pattern_of(el));
                }
                guard += 1;
                if guard > 8 {
                    break;
                }
                pos = cached.nodes[p].parent.and_then(|parent| parent.checked_sub(1));
            }
            None
        });
        let Some(sp) = found else {
            return Ok(false);
        };
        unsafe {
            let d = direction.to_lowercase();
            let small = amount <= 1;
            let repeat = if small { amount.clamp(1, 10) } else { (amount / 3).clamp(1, 6) };
            let (h_amt, v_amt) = match d.as_str() {
                "up" => (
                    ScrollAmount_NoAmount,
                    if small { ScrollAmount_SmallDecrement } else { ScrollAmount_LargeDecrement },
                ),
                "down" => (
                    ScrollAmount_NoAmount,
                    if small { ScrollAmount_SmallIncrement } else { ScrollAmount_LargeIncrement },
                ),
                "left" => (
                    if small { ScrollAmount_SmallDecrement } else { ScrollAmount_LargeDecrement },
                    ScrollAmount_NoAmount,
                ),
                "right" => (
                    if small { ScrollAmount_SmallIncrement } else { ScrollAmount_LargeIncrement },
                    ScrollAmount_NoAmount,
                ),
                _ => return Err(format!("Неизвестное направление прокрутки: {direction}")),
            };
            for _ in 0..repeat {
                if sp.Scroll(h_amt, v_amt).is_err() {
                    return Ok(false);
                }
                std::thread::sleep(std::time::Duration::from_millis(60));
            }
            Ok(true)
        }
    }
}

#[cfg(not(windows))]
mod uia {
    #[derive(Clone, Debug)]
    pub struct Node {
        pub index: usize,
        pub depth: usize,
        pub parent: Option<usize>,
        pub role: String,
        pub name: String,
        pub automation_id: String,
        pub value: String,
        pub toggle: String,
        pub expand: String,
        pub selected: Option<bool>,
        pub bounds: (i32, i32, i32, i32),
        pub enabled: bool,
        pub offscreen: bool,
        pub focused: bool,
        pub patterns: Vec<String>,
    }

    pub struct Snapshot {
        pub nodes: Vec<Node>,
        pub truncated: bool,
        pub first: bool,
        pub diff: Vec<String>,
    }

    const ERR: &str = "UI Automation доступен только в Windows";

    pub fn snapshot(_hwnd: isize, _max_depth: usize, _max_nodes: usize) -> Result<Snapshot, String> {
        Err(ERR.to_string())
    }
    pub fn element_info(_hwnd: isize, _index: usize) -> Result<(String, String, Vec<String>), String> {
        Err(ERR.to_string())
    }
    pub fn element_bounds(_hwnd: isize, _index: usize) -> Result<(i32, i32, i32, i32), String> {
        Err(ERR.to_string())
    }
    pub fn scroll_into_view(_hwnd: isize, _index: usize) -> bool {
        false
    }
    pub fn focus_element(_hwnd: isize, _index: usize) -> Result<(), String> {
        Err(ERR.to_string())
    }
    pub fn invoke(_hwnd: isize, _index: usize) -> Result<(), String> {
        Err(ERR.to_string())
    }
    pub fn toggle(_hwnd: isize, _index: usize) -> Result<(), String> {
        Err(ERR.to_string())
    }
    pub fn toggle_expand(_hwnd: isize, _index: usize) -> Result<(), String> {
        Err(ERR.to_string())
    }
    pub fn set_expand(_hwnd: isize, _index: usize, _expand: bool) -> Result<(), String> {
        Err(ERR.to_string())
    }
    pub fn select_item(_hwnd: isize, _index: usize) -> Result<(), String> {
        Err(ERR.to_string())
    }
    pub fn default_action(_hwnd: isize, _index: usize) -> Result<(), String> {
        Err(ERR.to_string())
    }
    pub fn set_value(_hwnd: isize, _index: usize, _value: &str) -> Result<(), String> {
        Err(ERR.to_string())
    }
    pub fn scroll_pattern(_hwnd: isize, _index: usize, _direction: &str, _amount: i32) -> Result<bool, String> {
        Err(ERR.to_string())
    }
}

// ---------------------------------------------------------------------------
// Codex-style window tools: list_apps / list_windows / get_window_state /
// click / type_text / press_key / scroll / drag / set_value /
// perform_secondary_action / launch_app / activate_window.
//
// Permissions: every app is identified by its exe basename. The first action
// on an app writes a pending request for the "Рабочий стол" page and blocks up
// to 60 s for the user's decision ("once" / "always" -> allowed_apps / "deny").
// Terminals, scripts, DR1XXCode itself, critical system processes and elevated
// apps are refused before any prompt. Dangerous actions and unknown launches
// need a separate confirmation. The "Стоп" button writes a stop marker that is
// checked before every action and while waiting for a decision.
// ---------------------------------------------------------------------------

const STOPPED_MSG: &str = "Рабочий стол остановлен кнопкой «Стоп» в DR1XXCode (страница «Рабочий стол»). Снимите стоп, чтобы разрешить действия.";

const BLOCKED_TERMINALS: &[&str] = &[
    "cmd.exe",
    "powershell.exe",
    "pwsh.exe",
    "windowsterminal.exe",
    "wt.exe",
    "conhost.exe",
    "bash.exe",
    "wsl.exe",
    "sh.exe",
    "zsh.exe",
    "fish.exe",
    "cscript.exe",
    "wscript.exe",
    "mshta.exe",
    "reg.exe",
    "regedit.exe",
    "mintty.exe",
    "putty.exe",
    "kitty.exe",
    "alacritty.exe",
    "wezterm-gui.exe",
    "hyper.exe",
    "cmd.exe",
];

const BLOCKED_SELF: &[&str] = &["dr1xxcode.exe", "opencode-cli.exe", "opencode.exe", "olliecode.exe"];

const BLOCKED_SYSTEM: &[&str] = &[
    "winlogon.exe",
    "csrss.exe",
    "smss.exe",
    "wininit.exe",
    "services.exe",
    "lsass.exe",
    "lsaiso.exe",
    "svchost.exe",
    "systemsettings.exe",
    "taskmgr.exe",
    "mmc.exe",
    "control.exe",
    "consent.exe",
    "logonui.exe",
    "securityhealthservice.exe",
    "securityhealthsystray.exe",
    "msmpeng.exe",
    "spoolsv.exe",
    "dwm.exe",
    "fontdrvhost.exe",
    "sihost.exe",
    "ctfmon.exe",
    "runtimebroker.exe",
    "searchhost.exe",
    "startmenuexperiencehost.exe",
    "shellexperiencehost.exe",
    "lockapp.exe",
    "userinit.exe",
];

/// Executables that launch_app may start without an extra "unknown exe"
/// confirmation (the per-app permission prompt still applies the first time).
const KNOWN_LAUNCH_APPS: &[&str] = &[
    "notepad.exe",
    "calc.exe",
    "mspaint.exe",
    "explorer.exe",
    "winword.exe",
    "excel.exe",
    "powerpnt.exe",
    "outlook.exe",
    "onenote.exe",
    "code.exe",
    "chrome.exe",
    "msedge.exe",
    "firefox.exe",
    "yandex.exe",
    "browser.exe",
    "opera.exe",
    "brave.exe",
    "telegram.exe",
    "discord.exe",
    "vlc.exe",
    "notepad++.exe",
    "snippingtool.exe",
    "msword.exe",
    "wordpad.exe",
    "acrord32.exe",
    "zoom.exe",
    "skype.exe",
    "slack.exe",
    "spotify.exe",
    "explorer.exe",
];

const BLOCKED_SCRIPT_EXTS: &[&str] = &[
    "bat", "cmd", "ps1", "psm1", "psd1", "vbs", "vbe", "js", "jse", "wsf", "wsh", "hta", "scr", "msi",
    "msp", "reg", "inf", "lnk", "url", "pif", "com", "cpl", "jar", "py", "pyw", "sh",
];

pub(crate) fn clip(s: &str, max: usize) -> String {
    let mut out = String::new();
    for (i, ch) in s.chars().enumerate() {
        if i >= max {
            out.push('…');
            break;
        }
        match ch {
            '\n' => out.push_str("\\n"),
            '\r' => {}
            '\t' => out.push_str("\\t"),
            c => out.push(c),
        }
    }
    out
}

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn basename_lower(path: &str) -> String {
    path.rsplit(['/', '\\'])
        .next()
        .unwrap_or(path)
        .trim()
        .to_lowercase()
}

fn blocked_exe_reason(exe: &str) -> Option<&'static str> {
    let exe = exe.trim().to_lowercase();
    if exe.is_empty() {
        return None;
    }
    if BLOCKED_TERMINALS.contains(&exe.as_str()) {
        return Some("терминалы, оболочки и редакторы реестра заблокированы");
    }
    if BLOCKED_SELF.contains(&exe.as_str()) {
        return Some("сам DR1XXCode и его движок заблокированы");
    }
    if BLOCKED_SYSTEM.contains(&exe.as_str()) {
        return Some("критические системные процессы заблокированы");
    }
    None
}

fn space_camel(s: &str) -> String {
    let mut out = String::new();
    let mut prev_lower = false;
    for ch in s.chars() {
        if ch.is_uppercase() && prev_lower {
            out.push(' ');
        }
        out.push(ch);
        prev_lower = ch.is_lowercase() || ch.is_ascii_digit();
    }
    out
}

/// Returns a short description of the dangerous intent found in a button or
/// menu label (None for harmless labels).
fn danger_in_label(label: &str) -> Option<&'static str> {
    if label.trim().is_empty() {
        return None;
    }
    let spaced = space_camel(label).to_lowercase();
    let tokens: Vec<&str> = spaced
        .split(|c: char| !(c.is_alphanumeric() || c == '_'))
        .filter(|t| !t.is_empty())
        .collect();
    const EN: &[(&str, &str)] = &[
        ("delete", "удаление"),
        ("deleteall", "удаление"),
        ("remove", "удаление"),
        ("erase", "удаление"),
        ("wipe", "удаление"),
        ("format", "форматирование"),
        ("uninstall", "удаление программы"),
        ("shutdown", "выключение"),
        ("restart", "перезапуск"),
        ("reboot", "перезагрузка"),
        ("send", "отправка"),
        ("publish", "публикация"),
        ("pay", "оплата"),
        ("payment", "оплата"),
        ("buy", "покупка"),
        ("purchase", "покупка"),
        ("checkout", "оформление заказа"),
        ("confirm", "подтверждение"),
        ("allow", "выдача разрешения"),
        ("grant", "выдача доступа"),
        ("install", "установка"),
        ("reset", "сброс"),
        ("transfer", "перевод"),
        ("discard", "сброс изменений"),
        ("deactivate", "деактивация"),
        ("terminate", "завершение"),
    ];
    const RU: &[(&str, &str)] = &[
        ("удал", "удаление"),
        ("сотр", "удаление"),
        ("стереть", "удаление"),
        ("очист", "очистка"),
        ("формат", "форматирование"),
        ("перезагруз", "перезагрузка"),
        ("перезапуст", "перезапуск"),
        ("выключ", "выключение"),
        ("отправ", "отправка"),
        ("опублик", "публикация"),
        ("оплат", "оплата"),
        ("куп", "покупка"),
        ("оформ", "оформление"),
        ("подтверд", "подтверждение"),
        ("разреш", "выдача разрешения"),
        ("установ", "установка"),
        ("сброс", "сброс"),
        ("перевод", "перевод"),
        ("заверш", "завершение"),
        ("деактив", "деактивация"),
        ("восстанов", "восстановление"),
    ];
    for t in &tokens {
        for (w, why) in EN {
            if t == w {
                return Some(why);
            }
        }
        for (stem, why) in RU {
            if t.starts_with(stem) {
                return Some(why);
            }
        }
    }
    None
}

fn append_note(mut res: ToolResult, note: &str) -> ToolResult {
    if let Some(Value::String(s)) = res.content.get_mut(0).and_then(|c| c.get_mut("text")) {
        s.push('\n');
        s.push_str(note);
    }
    res
}

/// Write a pending prompt for the DR1XXCode "Рабочий стол" page and wait up to
/// 60 s for the user's decision. `kind` is "permission" or "confirm".
#[allow(clippy::too_many_arguments)]
fn wait_for_user(
    kind: &str,
    app: &str,
    title: &str,
    tool: &str,
    action: &str,
    detail: &str,
    reason: &str,
) -> Result<(), String> {
    if stop_requested() {
        return Err(STOPPED_MSG.to_string());
    }
    static SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    let seq = SEQ.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    let ts = now_ms();
    let id = format!("drx-{ts}-{seq}");
    let req = PendingRequest {
        id: id.clone(),
        kind: kind.to_string(),
        app: app.to_string(),
        title: title.to_string(),
        tool: tool.to_string(),
        action: action.to_string(),
        detail: detail.to_string(),
        reason: reason.to_string(),
        created_ms: ts,
    };
    let dir = data_dir();
    std::fs::create_dir_all(&dir).map_err(|e| format!("папка настроек: {e}"))?;
    let _ = std::fs::remove_file(decision_path());
    let mut raw = serde_json::to_vec_pretty(&req).map_err(|e| e.to_string())?;
    raw.push(b'\n');
    std::fs::write(pending_path(), raw).map_err(|e| format!("desktop-control-pending.json: {e}"))?;
    log_action(
        tool,
        &format!("waiting for user decision: {kind} app={app} action={action}"),
    );

    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(60);
    let mut decision: Option<String> = None;
    loop {
        if stop_requested() {
            decision = Some("stop".to_string());
            break;
        }
        if let Ok(text) = std::fs::read_to_string(decision_path()) {
            if let Ok(v) = serde_json::from_str::<Value>(text.trim_start_matches('\u{feff}')) {
                if v.get("id").and_then(|x| x.as_str()) == Some(id.as_str()) {
                    decision = Some(
                        v.get("decision")
                            .and_then(|x| x.as_str())
                            .unwrap_or("deny")
                            .to_string(),
                    );
                    break;
                }
            }
        }
        if std::time::Instant::now() >= deadline {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(120));
    }

    // Only clear the pending prompt when it is still ours.
    if let Ok(text) = std::fs::read_to_string(pending_path()) {
        if let Ok(v) = serde_json::from_str::<Value>(text.trim_start_matches('\u{feff}')) {
            if v.get("id").and_then(|x| x.as_str()) == Some(id.as_str()) {
                let _ = std::fs::remove_file(pending_path());
            }
        }
    }
    let _ = std::fs::remove_file(decision_path());

    match decision.as_deref() {
        Some("once") | Some("always") => {
            if decision.as_deref() == Some("always") && kind == "permission" && !app.is_empty() {
                allow_app(app);
            }
            log_action(tool, &format!("user decision: {} app={app}", decision.as_deref().unwrap_or("")));
            Ok(())
        }
        Some("stop") => {
            log_action(tool, "aborted: desktop stop");
            Err(STOPPED_MSG.to_string())
        }
        Some(_) => {
            log_action(tool, &format!("user decision: deny app={app}"));
            Err(if kind == "confirm" {
                "Пользователь отклонил действие.".to_string()
            } else {
                format!("Пользователь отклонил доступ к приложению {app}.")
            })
        }
        None => {
            log_action(tool, &format!("timeout waiting for decision app={app}"));
            Err("Время ожидания подтверждения истекло (60 с). Попробуйте ещё раз.".to_string())
        }
    }
}

fn ensure_permission(app: &str, tool: &str, title: &str, action: &str, detail: &str) -> Result<(), String> {
    let app = app.trim().to_lowercase();
    if app.is_empty() {
        return Err("Не удалось определить приложение (exe).".to_string());
    }
    if is_app_allowed(&app) {
        return Ok(());
    }
    let reason = format!(
        "Модель запрашивает доступ к приложению {app}. Разрешите один раз или навсегда; кнопка «Стоп» отклонит запрос."
    );
    wait_for_user("permission", &app, title, tool, action, detail, &reason)
}

fn confirm_action(app: &str, tool: &str, title: &str, action: &str, detail: &str) -> Result<(), String> {
    let reason = "Это действие может изменить или удалить данные, что-то отправить или запустить неизвестную программу. Подтвердите его на странице «Рабочий стол» (или нажмите «Стоп»).".to_string();
    wait_for_user("confirm", app, title, tool, action, detail, &reason)
}

struct WinInfo {
    handle: i64,
    title: String,
    pid: u32,
    exe: String,
    exe_path: String,
    elevated: bool,
    rect: (i32, i32, i32, i32),
    minimized: bool,
}

fn window_from_handle(handle: i64) -> Result<WinInfo, String> {
    if !imp::window_valid(handle) {
        return Err(format!(
            "Окно с handle {handle} не найдено (возможно, оно закрыто). Вызовите list_windows, чтобы получить актуальные handle."
        ));
    }
    let title = imp::window_title_of(handle);
    let pid = imp::window_pid(handle);
    let exe_path = imp::process_exe(pid).unwrap_or_default();
    let exe = basename_lower(&exe_path);
    let elevated = if pid > 0 && !exe.is_empty() {
        imp::process_elevated(pid)
    } else {
        true
    };
    let rect = imp::window_rect_of(handle).unwrap_or((0, 0, 0, 0));
    let minimized = imp::window_minimized(handle);
    Ok(WinInfo {
        handle,
        title,
        pid,
        exe,
        exe_path,
        elevated,
        rect,
        minimized,
    })
}

fn parse_handle_str(s: &str) -> Option<i64> {
    let t = s.trim();
    if let Some(hex) = t.strip_prefix("0x").or_else(|| t.strip_prefix("0X")) {
        i64::from_str_radix(hex, 16).ok()
    } else {
        t.parse::<i64>().ok()
    }
}

/// Resolve the target window from the `window` argument (handle number,
/// handle string/hex or title substring). Without it the foreground window is
/// used. `window` may also be passed as `handle` for convenience.
fn resolve_window(args: &Value) -> Result<WinInfo, String> {
    let raw = args
        .get("window")
        .or_else(|| args.get("handle"))
        .or_else(|| args.get("target_window"));
    match raw {
        None | Some(Value::Null) => {
            let fg = imp::foreground_hwnd();
            if fg == 0 {
                return Err("Нет активного окна. Укажите window (handle или часть заголовка) из list_windows.".to_string());
            }
            window_from_handle(fg)
        }
        Some(Value::Number(n)) => {
            let h = n.as_i64().ok_or_else(|| "window: ожидается handle или заголовок".to_string())?;
            window_from_handle(h)
        }
        Some(Value::String(s)) => {
            let s = s.trim();
            if s.is_empty() {
                return Err("window: пустая строка".to_string());
            }
            if let Some(h) = parse_handle_str(s) {
                if imp::window_valid(h) {
                    return window_from_handle(h);
                }
            }
            let q = s.to_lowercase();
            let list = imp::list_windows();
            let lower = |w: &imp::WindowEntry| w.title.to_lowercase();
            let found = list
                .iter()
                .find(|w| lower(w) == q)
                .or_else(|| list.iter().find(|w| lower(w).contains(&q)));
            match found {
                Some(w) => window_from_handle(w.handle),
                None => Err(format!(
                    "Окно с заголовком, содержащим \"{s}\", не найдено. Вызовите list_windows."
                )),
            }
        }
        Some(_) => Err("window: ожидается handle (число/строка) или часть заголовка окна.".to_string()),
    }
}

fn guard_window(win: &WinInfo, tool: &str, action: &str) -> Result<(), String> {
    if let Some(why) = blocked_exe_reason(&win.exe) {
        log_action(tool, &format!("blocked app={} reason={}", win.exe, why));
        return Err(format!(
            "Заблокировано: {why} (приложение {}). Управление этим приложением недоступно.",
            win.exe
        ));
    }
    if win.exe.is_empty() {
        log_action(tool, &format!("blocked app=unknown pid={}", win.pid));
        return Err(format!(
            "Не удалось определить exe приложения окна «{}» (pid {}). Управление таким окном запрещено (возможно, процесс защищён или запущен от администратора).",
            clip(&win.title, 60),
            win.pid
        ));
    }
    if win.elevated {
        log_action(tool, &format!("blocked app={} reason=elevated", win.exe));
        return Err(format!(
            "Приложение {} запущено с правами администратора — управление такими окнами заблокировано.",
            win.exe
        ));
    }
    if is_app_allowed(&win.exe) {
        return Ok(());
    }
    let title = format!("Доступ к приложению {}", win.exe);
    let detail = format!("Окно: «{}» (pid {})", clip(&win.title, 80), win.pid);
    ensure_permission(&win.exe, tool, &title, action, &detail)
}

fn capture_window_jpeg(
    handle: i64,
    max_width: u32,
    quality: u8,
) -> Result<(Vec<u8>, u32, u32, String), String> {
    let (rgba, w, h) = imp::capture_window_rgba(handle)?;
    let (scaled, ow, oh) = if max_width > 0 && w > max_width {
        let (tw, th, data) = crate::paste::thumbnail_rgba(w, h, &rgba, max_width);
        (data, tw, th)
    } else {
        (rgba, w, h)
    };
    let jpeg = encode_jpeg(&scaled, ow, oh, quality)?;
    Ok((jpeg, ow, oh, String::new()))
}

fn format_node(n: &uia::Node) -> String {
    let mut s = String::new();
    for _ in 0..n.depth {
        s.push_str("  ");
    }
    s.push_str(&format!("[{}] {}", n.index, n.role));
    if !n.name.is_empty() {
        s.push_str(&format!(" \"{}\"", clip(&n.name, 140)));
    }
    if !n.automation_id.is_empty() {
        s.push_str(&format!(" id={}", clip(&n.automation_id, 60)));
    }
    if !n.value.is_empty() {
        s.push_str(&format!(" value=\"{}\"", clip(&n.value, 160)));
    }
    if !n.toggle.is_empty() {
        s.push_str(&format!(" toggle={}", n.toggle));
    }
    if !n.expand.is_empty() {
        s.push_str(&format!(" expand={}", n.expand));
    }
    if n.selected == Some(true) {
        s.push_str(" selected");
    }
    if n.focused {
        s.push_str(" focused");
    }
    if !n.enabled {
        s.push_str(" disabled");
    }
    if n.offscreen {
        s.push_str(" offscreen");
    }
    if n.bounds.2 > 0 && n.bounds.3 > 0 {
        s.push_str(&format!(
            " bounds=({},{},{},{})",
            n.bounds.0, n.bounds.1, n.bounds.2, n.bounds.3
        ));
    }
    let acts: Vec<&str> = n
        .patterns
        .iter()
        .map(|p| p.as_str())
        .filter(|p| !matches!(*p, "focusable" | "readonly"))
        .collect();
    if !acts.is_empty() {
        s.push_str(&format!(" actions=[{}]", acts.join(",")));
    }
    s
}

fn tool_list_apps() -> ToolResult {
    let list = imp::list_windows();
    if list.is_empty() {
        return ToolResult::text("Нет видимых окон приложений.");
    }
    let mut map: std::collections::BTreeMap<String, Vec<String>> = std::collections::BTreeMap::new();
    for w in &list {
        let exe = imp::process_exe(w.pid)
            .map(|p| basename_lower(&p))
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| format!("unknown (pid {})", w.pid));
        map.entry(exe)
            .or_default()
            .push(format!("{} (handle {})", clip(&w.title, 70), w.handle));
    }
    let mut out = String::from("Приложения с видимыми окнами (app.exe | статус | окна):\n");
    for (exe, titles) in map {
        let status = if let Some(why) = blocked_exe_reason(&exe) {
            format!("заблокировано ({why})")
        } else if exe.starts_with("unknown") {
            "заблокировано (не удалось определить exe)".to_string()
        } else if is_app_allowed(&exe) {
            "разрешено".to_string()
        } else {
            "спросит разрешение при первом обращении".to_string()
        };
        out.push_str(&format!("{exe} | {status} | {}\n", titles.join("; ")));
    }
    ToolResult::text(out)
}

fn tool_window_list() -> ToolResult {
    let list = imp::list_windows();
    if list.is_empty() {
        return ToolResult::text("Нет видимых окон.");
    }
    let mut out = String::from(
        "Видимые окна (handle | app.exe | pid | rect | flags | статус | заголовок):\n",
    );
    for w in &list {
        let path = imp::process_exe(w.pid).unwrap_or_default();
        let exe = basename_lower(&path);
        let status = if exe.is_empty() {
            "blocked:unknown".to_string()
        } else if let Some(why) = blocked_exe_reason(&exe) {
            format!("blocked:{why}")
        } else if imp::process_elevated(w.pid) {
            "blocked:elevated".to_string()
        } else if is_app_allowed(&exe) {
            "allowed".to_string()
        } else {
            "ask".to_string()
        };
        out.push_str(&format!(
            "{} | {} | pid {} | x={} y={} {}x{} |{}{} | {} | {}\n",
            w.handle,
            if exe.is_empty() { "?" } else { &exe },
            w.pid,
            w.x,
            w.y,
            w.width,
            w.height,
            if w.focused { " focused" } else { "" },
            if w.minimized { " minimized" } else { "" },
            status,
            clip(&w.title, 90)
        ));
    }
    ToolResult::text(out)
}

fn tool_get_window_state(args: &Value) -> ToolResult {
    let win = match resolve_window(args) {
        Ok(w) => w,
        Err(e) => return ToolResult::error(e),
    };
    if let Err(e) = guard_window(
        &win,
        "get_window_state",
        &format!("Чтение состояния окна «{}»", clip(&win.title, 80)),
    ) {
        return ToolResult::error(e);
    }
    let max_depth = arg_i64(args, "max_depth").unwrap_or(7).clamp(1, 16) as usize;
    let max_nodes = arg_i64(args, "max_nodes").unwrap_or(400).clamp(10, 1500) as usize;
    let snap = match uia::snapshot(win.handle as isize, max_depth, max_nodes) {
        Ok(s) => s,
        Err(e) => return ToolResult::error(e),
    };
    let mut text = String::new();
    text.push_str(&format!(
        "Window: \"{}\" | app: {} | pid {} | handle {} | rect x={} y={} {}x{}{}\n",
        clip(&win.title, 120),
        if win.exe.is_empty() { "?" } else { &win.exe },
        win.pid,
        win.handle,
        win.rect.0,
        win.rect.1,
        win.rect.2,
        win.rect.3,
        if win.minimized { " | minimized" } else { "" }
    ));
    text.push_str(&format!(
        "Snapshot: {} element(s) (max_depth={max_depth}, max_nodes={max_nodes}){}\n",
        snap.nodes.len(),
        if snap.truncated {
            " — дерево обрезано лимитом; увеличьте max_nodes/max_depth"
        } else {
            ""
        }
    ));
    if snap.first {
        text.push_str("Diff: первый снимок этого окна (полное дерево ниже).\n");
    } else if snap.diff.is_empty() {
        text.push_str("Diff: без изменений с прошлого снимка.\n");
    } else {
        text.push_str(&format!(
            "Diff ({} изменение(й) с прошлого снимка; + добавлено, - удалено, ~ изменено):\n",
            snap.diff.len()
        ));
        for l in &snap.diff {
            text.push_str(l);
            text.push('\n');
        }
    }
    text.push_str("Tree ([index] используется в click/set_value/perform_secondary_action; x/y в click — пиксели окна, bounds — экранные пиксели):\n");
    for n in &snap.nodes {
        text.push_str(&format_node(n));
        text.push('\n');
    }
    let mut res = ToolResult::text(text);
    if arg_bool(args, "screenshot", true) {
        let max_w = arg_i64(args, "max_width").unwrap_or(1400).clamp(0, 4000) as u32;
        match capture_window_jpeg(win.handle, max_w, quality_arg(args)) {
            Ok((jpeg, ow, oh, _)) => {
                let scale = ow as f64 / win.rect.2.max(1) as f64;
                res = append_note(
                    res,
                    &format!(
                        "Screenshot: окно {}x{} -> изображение {ow}x{oh} (масштаб {scale:.3}). Координаты x/y для click — пиксели окна {}x{} (от левого верхнего угла окна).{}",
                        win.rect.2,
                        win.rect.3,
                        win.rect.2,
                        win.rect.3,
                        if win.minimized {
                            " Окно свёрнуто — разверните его через activate_window."
                        } else {
                            ""
                        }
                    ),
                );
                res = res.with_image(&jpeg);
            }
            Err(e) => {
                res = append_note(res, &format!("(скриншот окна недоступен: {e})"));
            }
        }
    }
    res
}

fn mouse_click_at(button: &str, count: u32) -> Result<(), String> {
    for i in 0..count {
        imp::mouse_button(button, true)?;
        std::thread::sleep(std::time::Duration::from_millis(28));
        imp::mouse_button(button, false)?;
        if i + 1 < count {
            std::thread::sleep(std::time::Duration::from_millis(70));
        }
    }
    Ok(())
}

fn describe_click(args: &Value) -> String {
    let button = arg_str(args, "button").unwrap_or("left");
    if let Some(idx) = arg_i64(args, "element_index").or_else(|| arg_i64(args, "index")).or_else(|| arg_i64(args, "element")) {
        format!("Клик {button} по элементу [{idx}]")
    } else if let (Some(x), Some(y)) = (arg_i64(args, "x"), arg_i64(args, "y")) {
        format!("Клик {button} в точке окна ({x}, {y})")
    } else {
        format!("Клик {button}")
    }
}

fn pattern_click(hwnd: isize, idx: usize, patterns: &[String]) -> Result<String, String> {
    let has = |p: &str| patterns.iter().any(|x| x == p);
    if has("invoke") {
        uia::invoke(hwnd, idx)?;
        return Ok("Invoked".to_string());
    }
    if has("toggle") {
        uia::toggle(hwnd, idx)?;
        return Ok("Toggled".to_string());
    }
    if has("expand") {
        uia::toggle_expand(hwnd, idx)?;
        return Ok("Toggled expand/collapse".to_string());
    }
    if has("select") {
        uia::select_item(hwnd, idx)?;
        return Ok("Selected".to_string());
    }
    if has("default") {
        uia::default_action(hwnd, idx)?;
        return Ok("Performed default action on".to_string());
    }
    if has("focusable") {
        uia::focus_element(hwnd, idx)?;
        return Ok("Focused".to_string());
    }
    Err("Элемент не имеет видимых границ и не поддерживает Invoke/Toggle/Select/Default. Разверните окно через activate_window и кликните по координатам окна (x, y).".to_string())
}

fn tool_win_click(args: &Value) -> ToolResult {
    let win = match resolve_window(args) {
        Ok(w) => w,
        Err(e) => return ToolResult::error(e),
    };
    let action = describe_click(args);
    if let Err(e) = guard_window(&win, "click", &action) {
        return ToolResult::error(e);
    }
    let button = arg_str(args, "button").unwrap_or("left").to_lowercase();
    let button = match button.as_str() {
        "left" | "right" | "middle" => button,
        other => return ToolResult::error(format!("Неизвестная кнопка мыши: {other}")),
    };
    let count = if arg_bool(args, "double_click", false) || arg_bool(args, "double", false) {
        2
    } else {
        arg_i64(args, "count").unwrap_or(1).clamp(1, 3) as u32
    };
    let idx = arg_i64(args, "element_index")
        .or_else(|| arg_i64(args, "index"))
        .or_else(|| arg_i64(args, "element"));
    if let Some(idx) = idx {
        if idx <= 0 {
            return ToolResult::error("element_index начинается с 1 (см. get_window_state).");
        }
        let idx = idx as usize;
        let (role, name, patterns) = match uia::element_info(win.handle as isize, idx) {
            Ok(v) => v,
            Err(e) => return ToolResult::error(e),
        };
        if let Some(word) = danger_in_label(&name) {
            let act = format!("{word}: нажать [{idx}] {role} \"{}\"", clip(&name, 80));
            if let Err(e) = confirm_action(&win.exe, "click", &act, &act, &format!("Окно «{}»", clip(&win.title, 80))) {
                return ToolResult::error(e);
            }
        }
        let mut b = match uia::element_bounds(win.handle as isize, idx) {
            Ok(b) => b,
            Err(e) => return ToolResult::error(e),
        };
        let wr = win.rect;
        let cx0 = b.0 + b.2 / 2;
        let cy0 = b.1 + b.3 / 2;
        let outside = b.2 <= 0
            || b.3 <= 0
            || cx0 < wr.0
            || cx0 > wr.0 + wr.2
            || cy0 < wr.1
            || cy0 > wr.1 + wr.3;
        if outside && uia::scroll_into_view(win.handle as isize, idx) {
            std::thread::sleep(std::time::Duration::from_millis(180));
            b = uia::element_bounds(win.handle as isize, idx).unwrap_or(b);
        }
        let _ = imp::focus_window(Some(win.handle), None);
        if b.2 > 0 && b.3 > 0 {
            let cx = b.0 + b.2 / 2;
            let cy = b.1 + b.3 / 2;
            if let Err(e) = imp::move_cursor(cx, cy) {
                return ToolResult::error(e);
            }
            std::thread::sleep(std::time::Duration::from_millis(40));
            if let Err(e) = mouse_click_at(&button, count) {
                return ToolResult::error(e);
            }
            ToolResult::text(format!(
                "Clicked [{idx}] {role} \"{}\" with {button}{} in {} (\"{}\") at screen ({cx}, {cy}). Проверьте результат через get_window_state.",
                clip(&name, 80),
                if count > 1 { format!(" x{count}") } else { String::new() },
                win.exe,
                clip(&win.title, 60)
            ))
        } else {
            match pattern_click(win.handle as isize, idx, &patterns) {
                Ok(how) => ToolResult::text(format!(
                    "{how} [{idx}] {role} \"{}\" in {}. Проверьте результат через get_window_state.",
                    clip(&name, 80),
                    win.exe
                )),
                Err(e) => ToolResult::error(e),
            }
        }
    } else if let (Some(x), Some(y)) = (arg_i64(args, "x"), arg_i64(args, "y")) {
        if x < 0 || y < 0 || x >= win.rect.2 as i64 || y >= win.rect.3 as i64 {
            return ToolResult::error(format!(
                "Координаты ({x}, {y}) вне окна (размер {}x{}). x/y — пиксели относительно левого верхнего угла окна.",
                win.rect.2, win.rect.3
            ));
        }
        let _ = imp::focus_window(Some(win.handle), None);
        let sx = win.rect.0 + x as i32;
        let sy = win.rect.1 + y as i32;
        if let Err(e) = imp::move_cursor(sx, sy) {
            return ToolResult::error(e);
        }
        std::thread::sleep(std::time::Duration::from_millis(40));
        if let Err(e) = mouse_click_at(&button, count) {
            return ToolResult::error(e);
        }
        ToolResult::text(format!(
            "Clicked {button}{} at window ({x}, {y}) = screen ({sx}, {sy}) in {} (\"{}\"). Проверьте результат через get_window_state.",
            if count > 1 { format!(" x{count}") } else { String::new() },
            win.exe,
            clip(&win.title, 60)
        ))
    } else {
        ToolResult::error("Укажите element_index (из get_window_state) или x и y в пикселях окна.")
    }
}

fn tool_win_type_text(args: &Value) -> ToolResult {
    let text = arg_str(args, "text").unwrap_or("");
    let submit = arg_bool(args, "submit", false);
    if text.is_empty() && !submit {
        return ToolResult::error("text is required");
    }
    let win = match resolve_window(args) {
        Ok(w) => w,
        Err(e) => return ToolResult::error(e),
    };
    let action = format!(
        "Ввод текста ({} симв.){}",
        text.chars().count(),
        if submit { " + Enter" } else { "" }
    );
    if let Err(e) = guard_window(&win, "type_text", &action) {
        return ToolResult::error(e);
    }
    let mut focused_note = String::new();
    if let Some(idx) = arg_i64(args, "element_index")
        .or_else(|| arg_i64(args, "index"))
        .or_else(|| arg_i64(args, "element"))
    {
        if idx > 0 {
            match uia::focus_element(win.handle as isize, idx as usize) {
                Ok(()) => focused_note = format!(" (фокус на элементе [{idx}])"),
                Err(e) => return ToolResult::error(format!("Не удалось сфокусировать элемент [{idx}]: {e}")),
            }
        }
    }
    let _ = imp::focus_window(Some(win.handle), None);
    std::thread::sleep(std::time::Duration::from_millis(60));
    if !text.is_empty() {
        let interval = arg_i64(args, "interval_ms").unwrap_or(2).clamp(0, 200) as u64;
        if let Err(e) = imp::type_text(text, interval) {
            return ToolResult::error(e);
        }
    }
    if submit {
        std::thread::sleep(std::time::Duration::from_millis(70));
        if let Err(e) = imp::press_key("enter", 1) {
            return ToolResult::error(e);
        }
    }
    ToolResult::text(format!(
        "Typed {} char(s){}{focused_note} into {} (\"{}\"). Проверьте результат через get_window_state.",
        text.chars().count(),
        if submit { " + Enter" } else { "" },
        win.exe,
        clip(&win.title, 60)
    ))
}

fn tool_win_press_key(args: &Value) -> ToolResult {
    let keys = arg_str(args, "keys")
        .or_else(|| arg_str(args, "combo"))
        .or_else(|| arg_str(args, "key"))
        .unwrap_or("")
        .trim();
    if keys.is_empty() {
        return ToolResult::error("keys is required (e.g. \"enter\", \"ctrl+c\", \"tab\").");
    }
    let repeat = arg_i64(args, "repeat").unwrap_or(1).clamp(1, 20) as u32;
    let norm: String = keys.chars().filter(|c| !c.is_whitespace()).collect::<String>().to_lowercase();
    let blocked_combo = matches!(
        norm.as_str(),
        "win+r" | "win+r" | "win+x" | "ctrl+shift+esc" | "ctrl+alt+delete" | "ctrl+alt+del"
    );
    if blocked_combo {
        return ToolResult::error(format!(
            "Сочетание {keys} заблокировано: оно открывает системные диалоги (Выполнить / безопасность Windows)."
        ));
    }
    let win = match resolve_window(args) {
        Ok(w) => w,
        Err(e) => return ToolResult::error(e),
    };
    let action = format!("Нажатие клавиш {keys}{}", if repeat > 1 { format!(" x{repeat}") } else { String::new() });
    if let Err(e) = guard_window(&win, "press_key", &action) {
        return ToolResult::error(e);
    }
    let _ = imp::focus_window(Some(win.handle), None);
    std::thread::sleep(std::time::Duration::from_millis(50));
    if let Err(e) = imp::press_key(keys, repeat) {
        return ToolResult::error(e);
    }
    ToolResult::text(format!(
        "Pressed {keys}{} in {} (\"{}\").",
        if repeat > 1 { format!(" x{repeat}") } else { String::new() },
        win.exe,
        clip(&win.title, 60)
    ))
}

fn tool_win_scroll(args: &Value) -> ToolResult {
    let dir = arg_str(args, "direction").unwrap_or("down").to_lowercase();
    if !matches!(dir.as_str(), "up" | "down" | "left" | "right") {
        return ToolResult::error(format!("Неизвестное направление прокрутки: {dir}"));
    }
    let amount = arg_i64(args, "amount").unwrap_or(3).clamp(1, 30) as i32;
    let win = match resolve_window(args) {
        Ok(w) => w,
        Err(e) => return ToolResult::error(e),
    };
    let action = format!("Прокрутка {dir} x{amount}");
    if let Err(e) = guard_window(&win, "scroll", &action) {
        return ToolResult::error(e);
    }
    let idx = arg_i64(args, "element_index")
        .or_else(|| arg_i64(args, "index"))
        .or_else(|| arg_i64(args, "element"))
        .map(|v| v.max(0) as usize);
    if let Some(idx) = idx {
        match uia::scroll_pattern(win.handle as isize, idx, &dir, amount) {
            Ok(true) => {
                return ToolResult::text(format!(
                    "Scrolled {dir} x{amount} via UI Automation in {} (\"{}\").",
                    win.exe,
                    clip(&win.title, 60)
                ));
            }
            Ok(false) => {}
            Err(e) => return ToolResult::error(e),
        }
    } else if let Ok(true) = uia::scroll_pattern(win.handle as isize, 0, &dir, amount) {
        return ToolResult::text(format!(
            "Scrolled {dir} x{amount} via UI Automation in {} (\"{}\").",
            win.exe,
            clip(&win.title, 60)
        ));
    }
    // Fallback: mouse wheel at the element / window-relative point / window center.
    let _ = imp::focus_window(Some(win.handle), None);
    let (wx, wy) = match (arg_i64(args, "x"), arg_i64(args, "y")) {
        (Some(x), Some(y)) => (x as i32, y as i32),
        _ => {
            let mut px = win.rect.2 / 2;
            let mut py = win.rect.3 / 2;
            if let Some(idx) = idx {
                if let Ok(b) = uia::element_bounds(win.handle as isize, idx) {
                    if b.2 > 0 && b.3 > 0 {
                        px = b.0 + b.2 / 2 - win.rect.0;
                        py = b.1 + b.3 / 2 - win.rect.1;
                    }
                }
            }
            (px, py)
        }
    };
    let sx = win.rect.0 + wx.clamp(0, win.rect.2.max(1) - 1);
    let sy = win.rect.1 + wy.clamp(0, win.rect.3.max(1) - 1);
    if let Err(e) = imp::move_cursor(sx, sy) {
        return ToolResult::error(e);
    }
    std::thread::sleep(std::time::Duration::from_millis(40));
    if let Err(e) = imp::mouse_wheel(&dir, amount) {
        return ToolResult::error(e);
    }
    ToolResult::text(format!(
        "Scrolled {dir} x{amount} with mouse wheel at screen ({sx}, {sy}) in {} (\"{}\").",
        win.exe,
        clip(&win.title, 60)
    ))
}

fn tool_win_drag(args: &Value) -> ToolResult {
    let (Some(fx), Some(fy), Some(tx), Some(ty)) = (
        arg_i64(args, "from_x"),
        arg_i64(args, "from_y"),
        arg_i64(args, "to_x"),
        arg_i64(args, "to_y"),
    ) else {
        return ToolResult::error(
            "from_x, from_y, to_x, to_y are required (window-relative pixels).",
        );
    };
    let win = match resolve_window(args) {
        Ok(w) => w,
        Err(e) => return ToolResult::error(e),
    };
    let action = format!("Перетаскивание ({fx}, {fy}) -> ({tx}, {ty})");
    if let Err(e) = guard_window(&win, "drag", &action) {
        return ToolResult::error(e);
    }
    for (label, v, lim) in [("from_x", fx, win.rect.2), ("to_x", tx, win.rect.2), ("from_y", fy, win.rect.3), ("to_y", ty, win.rect.3)] {
        if v < 0 || v >= lim as i64 {
            return ToolResult::error(format!(
                "{label}={v} вне окна (размер {}x{}). Координаты — пиксели окна.",
                win.rect.2, win.rect.3
            ));
        }
    }
    let button = arg_str(args, "button").unwrap_or("left");
    let duration = arg_i64(args, "duration_ms").unwrap_or(350).clamp(60, 5000) as u64;
    let _ = imp::focus_window(Some(win.handle), None);
    let sx0 = win.rect.0 + fx as i32;
    let sy0 = win.rect.1 + fy as i32;
    let sx1 = win.rect.0 + tx as i32;
    let sy1 = win.rect.1 + ty as i32;
    if let Err(e) = imp::move_cursor(sx0, sy0) {
        return ToolResult::error(e);
    }
    std::thread::sleep(std::time::Duration::from_millis(40));
    if let Err(e) = imp::mouse_button(button, true) {
        return ToolResult::error(e);
    }
    let steps = (duration / 15).clamp(6, 80);
    for i in 1..=steps {
        let t = i as f64 / steps as f64;
        let x = sx0 as f64 + (sx1 - sx0) as f64 * t;
        let y = sy0 as f64 + (sy1 - sy0) as f64 * t;
        let _ = imp::move_cursor(x.round() as i32, y.round() as i32);
        std::thread::sleep(std::time::Duration::from_millis(15));
    }
    std::thread::sleep(std::time::Duration::from_millis(30));
    if let Err(e) = imp::mouse_button(button, false) {
        return ToolResult::error(e);
    }
    ToolResult::text(format!(
        "Dragged {button} in window from ({fx}, {fy}) to ({tx}, {ty}) over {duration} ms ({} , \"{}\").",
        win.exe,
        clip(&win.title, 60)
    ))
}

fn tool_set_value(args: &Value) -> ToolResult {
    let Some(idx) = arg_i64(args, "element_index")
        .or_else(|| arg_i64(args, "index"))
        .or_else(|| arg_i64(args, "element"))
    else {
        return ToolResult::error("element_index is required (from get_window_state).");
    };
    let value = match args.get("value") {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Number(n)) => n.to_string(),
        Some(Value::Bool(b)) => b.to_string(),
        _ => return ToolResult::error("value is required."),
    };
    let win = match resolve_window(args) {
        Ok(w) => w,
        Err(e) => return ToolResult::error(e),
    };
    let action = format!("Установка значения элемента [{idx}]: \"{}\"", clip(&value, 60));
    if let Err(e) = guard_window(&win, "set_value", &action) {
        return ToolResult::error(e);
    }
    if idx <= 0 {
        return ToolResult::error("element_index начинается с 1 (см. get_window_state).");
    }
    let idx = idx as usize;
    let (role, name, _patterns) = match uia::element_info(win.handle as isize, idx) {
        Ok(v) => v,
        Err(e) => return ToolResult::error(e),
    };
    if let Some(word) = danger_in_label(&name) {
        let act = format!("{word}: изменить [{idx}] {role} \"{}\"", clip(&name, 80));
        if let Err(e) = confirm_action(&win.exe, "set_value", &act, &act, &format!("Окно «{}»", clip(&win.title, 80))) {
            return ToolResult::error(e);
        }
    }
    if let Err(e) = uia::set_value(win.handle as isize, idx, &value) {
        return ToolResult::error(e);
    }
    ToolResult::text(format!(
        "Set value of [{idx}] {role} \"{}\" to \"{}\" in {} (\"{}\"). Проверьте результат через get_window_state.",
        clip(&name, 80),
        clip(&value, 80),
        win.exe,
        clip(&win.title, 60)
    ))
}

fn tool_secondary_action(args: &Value) -> ToolResult {
    let Some(idx) = arg_i64(args, "element_index")
        .or_else(|| arg_i64(args, "index"))
        .or_else(|| arg_i64(args, "element"))
    else {
        return ToolResult::error("element_index is required (from get_window_state).");
    };
    let win = match resolve_window(args) {
        Ok(w) => w,
        Err(e) => return ToolResult::error(e),
    };
    let action_arg = arg_str(args, "action").unwrap_or("").trim().to_lowercase();
    let action = format!(
        "Дополнительное действие{} элемента [{idx}]",
        if action_arg.is_empty() { String::new() } else { format!(" {action_arg}") }
    );
    if let Err(e) = guard_window(&win, "perform_secondary_action", &action) {
        return ToolResult::error(e);
    }
    if idx <= 0 {
        return ToolResult::error("element_index начинается с 1 (см. get_window_state).");
    }
    let idx = idx as usize;
    let (role, name, patterns) = match uia::element_info(win.handle as isize, idx) {
        Ok(v) => v,
        Err(e) => return ToolResult::error(e),
    };
    let has = |p: &str| patterns.iter().any(|x| x == p);
    let chosen = if !action_arg.is_empty() {
        action_arg.as_str()
    } else if has("toggle") {
        "toggle"
    } else if has("expand") {
        "expand"
    } else if has("select") {
        "select"
    } else if has("invoke") {
        "invoke"
    } else if has("default") {
        "default"
    } else if has("scrollitem") {
        "scroll_into_view"
    } else {
        return ToolResult::error(format!(
            "У элемента [{idx}] {role} \"{}\" нет дополнительных действий (actions=[{}]).",
            clip(&name, 60),
            patterns.join(",")
        ));
    };
    if matches!(chosen, "toggle" | "select" | "invoke" | "default" | "expand" | "collapse") {
        if let Some(word) = danger_in_label(&name) {
            let act = format!("{word}: {chosen} [{idx}] {role} \"{}\"", clip(&name, 80));
            if let Err(e) = confirm_action(
                &win.exe,
                "perform_secondary_action",
                &act,
                &act,
                &format!("Окно «{}»", clip(&win.title, 80)),
            ) {
                return ToolResult::error(e);
            }
        }
    }
    let h = win.handle as isize;
    let result: Result<String, String> = match chosen {
        "toggle" => uia::toggle(h, idx).map(|_| "Toggled".to_string()),
        "expand" => uia::set_expand(h, idx, true).map(|_| "Expanded".to_string()),
        "collapse" => uia::set_expand(h, idx, false).map(|_| "Collapsed".to_string()),
        "select" | "selection" => uia::select_item(h, idx).map(|_| "Selected".to_string()),
        "invoke" => uia::invoke(h, idx).map(|_| "Invoked".to_string()),
        "default" | "default_action" | "do_default_action" => {
            uia::default_action(h, idx).map(|_| "Performed default action".to_string())
        }
        "scroll_into_view" | "scrollintoview" => {
            if uia::scroll_into_view(h, idx) {
                Ok("Scrolled into view".to_string())
            } else {
                Err(format!("Элемент [{idx}] не поддерживает ScrollIntoView."))
            }
        }
        "focus" => uia::focus_element(h, idx).map(|_| "Focused".to_string()),
        other => Err(format!(
            "Неизвестное действие \"{other}\". Доступны: toggle, expand, collapse, select, invoke, default, scroll_into_view, focus."
        )),
    };
    match result {
        Ok(how) => ToolResult::text(format!(
            "{how}: [{idx}] {role} \"{}\" in {} (\"{}\").",
            clip(&name, 80),
            win.exe,
            clip(&win.title, 60)
        )),
        Err(e) => ToolResult::error(e),
    }
}

/// Block reason for a launch target (shared by launch_app and the legacy
/// computer_launch tool). Returns None when the target looks like a normal exe.
fn launch_block_reason(target: &str) -> Option<String> {
    let t = target.trim().to_lowercase();
    if t.is_empty() {
        return Some("пустая цель запуска".to_string());
    }
    if t.starts_with("http://") || t.starts_with("https://") || t.starts_with("mailto:") {
        return None;
    }
    let base = basename_lower(&t);
    let with_ext = if base.contains('.') { base.clone() } else { format!("{base}.exe") };
    if let Some(why) = blocked_exe_reason(&with_ext) {
        return Some(why.to_string());
    }
    if let Some(ext) = with_ext.rsplit('.').next() {
        if BLOCKED_SCRIPT_EXTS.contains(&ext) {
            return Some(format!(
                "запуск файлов .{ext} (сценарии, установщики, ярлыки) через инструменты рабочего стола запрещён"
            ));
        }
    }
    None
}

fn launch_exe_name(target: &str) -> String {
    let base = basename_lower(target);
    if base.contains('.') {
        base
    } else {
        format!("{base}.exe")
    }
}

fn tool_launch_app(args: &Value) -> ToolResult {
    let Some(target_raw) = arg_str(args, "target")
        .or_else(|| arg_str(args, "app"))
        .or_else(|| arg_str(args, "path"))
    else {
        return ToolResult::error("target is required (имя или путь к .exe, например \"notepad\" или \"C:\\\\Windows\\\\notepad.exe\").");
    };
    let target = target_raw.trim();
    if target.is_empty() {
        return ToolResult::error("target is empty");
    }
    if target.starts_with("http://") || target.starts_with("https://") || target.starts_with("mailto:") {
        return ToolResult::error(
            "launch_app запускает только программы (.exe). Для ссылок используйте старый инструмент computer_launch.",
        );
    }
    if let Some(why) = launch_block_reason(target) {
        log_action("launch_app", &format!("blocked target={} reason={}", clip(target, 80), why));
        return ToolResult::error(format!("Заблокировано: {why}."));
    }
    let exe = launch_exe_name(target);
    let ext = exe.rsplit('.').next().unwrap_or("");
    if ext != "exe" {
        return ToolResult::error(format!(
            "launch_app запускает только программы .exe (получено \"{exe}\")."
        ));
    }
    if let Some(why) = blocked_exe_reason(&exe) {
        return ToolResult::error(format!("Заблокировано: {why}."));
    }
    let cmd_args = arg_str(args, "args").filter(|s| !s.trim().is_empty());
    let action = format!(
        "Запуск {exe}{}",
        cmd_args.map(|a| format!(" с аргументами: {}", clip(a, 80))).unwrap_or_default()
    );
    if let Err(e) = ensure_permission(
        &exe,
        "launch_app",
        &format!("Запуск приложения {exe}"),
        &action,
        &format!("Цель: {}", clip(target, 120)),
    ) {
        return ToolResult::error(e);
    }
    let looks_like_path = target.contains('/') || target.contains('\\') || target.contains(':');
    let known = KNOWN_LAUNCH_APPS.contains(&exe.as_str());
    if !known || looks_like_path && !target.to_lowercase().contains("\\windows\\") {
        if let Err(e) = confirm_action(
            &exe,
            "launch_app",
            &format!("Запуск неизвестного приложения {exe}"),
            &action,
            &format!("Цель: {}{}", clip(target, 120), cmd_args.map(|a| format!(" | аргументы: {}", clip(a, 80))).unwrap_or_default()),
        ) {
            return ToolResult::error(e);
        }
    }
    if let Err(e) = imp::launch_target(target, cmd_args) {
        return ToolResult::error(e);
    }
    let wait = arg_i64(args, "wait_ms").unwrap_or(1500).clamp(0, 20_000) as u64;
    if wait > 0 {
        std::thread::sleep(std::time::Duration::from_millis(wait));
    }
    let mut opened: Vec<String> = Vec::new();
    for w in imp::list_windows() {
        let wexe = imp::process_exe(w.pid).map(|p| basename_lower(&p)).unwrap_or_default();
        if wexe == exe {
            opened.push(format!("\"{}\" (handle {})", clip(&w.title, 70), w.handle));
        }
    }
    let tail = if opened.is_empty() {
        "Окно пока не появилось — подождите и вызовите list_windows или get_window_state."
            .to_string()
    } else {
        format!("Окна: {}", opened.join("; "))
    };
    ToolResult::text(format!("Launched: {target}. {tail}"))
}

fn tool_activate_window(args: &Value) -> ToolResult {
    let win = match resolve_window(args) {
        Ok(w) => w,
        Err(e) => return ToolResult::error(e),
    };
    let action = format!("Активация окна «{}»", clip(&win.title, 80));
    if let Err(e) = guard_window(&win, "activate_window", &action) {
        return ToolResult::error(e);
    }
    match imp::focus_window(Some(win.handle), None) {
        Ok(found) => ToolResult::text(format!(
            "Activated window: {found} (app {}). Вызовите get_window_state, чтобы увидеть актуальное дерево и скриншот.",
            win.exe
        )),
        Err(e) => ToolResult::error(e),
    }
}

#[cfg(test)]
mod guard_tests {
    use super::*;

    #[test]
    fn dangerous_labels_are_detected() {
        for label in [
            "Delete",
            "Remove file",
            "DeleteAllChats",
            "Send message",
            "Оплатить",
            "Удалить чат",
            "Подтвердить",
            "Очистить корзину",
            "Сбросить настройки",
            "Uninstall",
            "Publish",
        ] {
            assert!(danger_in_label(label).is_some(), "expected dangerous: {label}");
        }
        for label in ["Cancel", "Save", "Отмена", "Сохранить", "OK", "Открыть", "Копировать", ""] {
            assert!(danger_in_label(label).is_none(), "expected harmless: {label}");
        }
    }

    #[test]
    fn launch_guard_blocks_scripts_terminals_and_self() {
        for target in [
            "cmd",
            "powershell.exe",
            "pwsh",
            "C:\\Windows\\System32\\WindowsTerminal.exe",
            "C:\\temp\\run.bat",
            "C:\\temp\\script.ps1",
            "C:\\temp\\setup.msi",
            "C:\\temp\\link.lnk",
            "dr1xxcode.exe",
            "opencode-cli.exe",
        ] {
            assert!(launch_block_reason(target).is_some(), "expected blocked: {target}");
        }
        for target in ["notepad", "C:\\Windows\\notepad.exe", "calc.exe", "https://example.com"] {
            assert!(launch_block_reason(target).is_none(), "expected allowed: {target}");
        }
    }

    #[test]
    fn clip_flattens_newlines_and_truncates() {
        assert_eq!(clip("a\nb\tc", 100), "a\\nb\\tc");
        assert_eq!(clip("abcdef", 3), "abc…");
    }
}
