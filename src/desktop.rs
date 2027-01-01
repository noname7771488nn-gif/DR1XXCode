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

/// Desktop control is on by default; users can switch it off in the
/// "Рабочий стол" page of DR1XXCode.
pub fn is_enabled() -> bool {
    std::fs::read_to_string(settings_path())
        .ok()
        .and_then(|raw| serde_json::from_str::<Value>(&raw).ok())
        .and_then(|v| v.get("enabled").and_then(|b| b.as_bool()))
        .unwrap_or(true)
}

pub fn set_enabled(enabled: bool) {
    let dir = data_dir();
    let _ = std::fs::create_dir_all(&dir);
    let body = json!({ "enabled": enabled });
    if let Ok(data) = serde_json::to_vec_pretty(&body) {
        let _ = std::fs::write(settings_path(), data);
    }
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

const INSTRUCTIONS: &str = "Desktop control for the user's real computer. ALWAYS start with desktop_control_computer_screenshot to see the current screen; coordinates are physical screen pixels of the virtual desktop (origin top-left of the primary monitor, negative values are possible on multi-monitor setups). After every action take a fresh screenshot (the action tools do it automatically unless screenshot=false) and verify the result before the next step. Prefer keyboard shortcuts and clipboard paste (desktop_control_computer_clipboard_set + desktop_control_computer_key ctrl+v) for long or non-ASCII text. Wait briefly (desktop_control_computer_wait) for slow apps or page loads. If an action seems to have no effect, the target window may be elevated (run as administrator) or unfocused: call desktop_control_computer_focus_window first. Do not use shell commands to simulate GUI input; use these tools. You also have direct internet access: web_search finds pages and web_fetch opens any URL and returns its readable text (use them for current facts, docs, prices, news or downloads).";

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
            "description": "Launch an application, open a file/URL or run a document with the shell. Examples: target=\"notepad\", \"calc\", \"cmd\", \"explorer.exe\", \"https://example.com\", \"C:\\\\path\\\\app.exe\" with optional args.",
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
        _ => Value::Null,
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
    if bare != "computer_list_windows"
        && bare != "computer_clipboard_get"
        && bare != "computer_screenshot"
        && !is_enabled()
    {
        return ToolResult::error(
            "Desktop control is disabled in DR1XXCode (Рабочий стол → Доступ к рабочему столу).",
        );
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
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn GlobalAlloc(u_flags: u32, dw_bytes: usize) -> HGLOBAL;
        fn GlobalLock(h_mem: HGLOBAL) -> LPVOID;
        fn GlobalUnlock(h_mem: HGLOBAL) -> BOOL;
        fn GlobalFree(h_mem: HGLOBAL) -> HGLOBAL;
        fn GetCurrentThreadId() -> u32;
        fn GetLastError() -> u32;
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

    pub fn clipboard_get() -> Result<String, String> {
        Err(ERR.to_string())
    }

    pub fn clipboard_set(_text: &str) -> Result<(), String> {
        Err(ERR.to_string())
    }
}
