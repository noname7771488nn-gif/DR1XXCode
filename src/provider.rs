// Custom OpenAI-compatible providers: opencode.json editing + /models probe.
//
// The engine reads providers from the global config document
// (`~/.config/opencode/opencode.json` by default). The config API cannot add
// providers, so we edit the document directly (preserving every other key and
// creating a timestamped backup first) and then ask the engine to reload.

use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::time::Duration;

pub const OPENAI_COMPAT_PACKAGE: &str = "@opencode/ai/providers/openai-compatible";

/// A manually added provider shown in the connect dialog.
#[derive(Clone, Debug)]
pub struct CustomProvider {
    pub id: String,
    pub name: String,
    pub base_url: String,
}

/// Path of the global engine config document.
pub fn config_path() -> PathBuf {
    if let Ok(explicit) = std::env::var("OPENCODE_CONFIG") {
        let explicit = explicit.trim();
        if !explicit.is_empty() {
            return PathBuf::from(explicit);
        }
    }
    if let Ok(xdg) = std::env::var("XDG_CONFIG_HOME") {
        let xdg = xdg.trim();
        if !xdg.is_empty() {
            return PathBuf::from(xdg).join("opencode").join("opencode.json");
        }
    }
    let home = std::env::var("HOME")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .or_else(|| {
            std::env::var("USERPROFILE")
                .ok()
                .filter(|s| !s.trim().is_empty())
        })
        .unwrap_or_default();
    let mut p = PathBuf::from(home);
    p.push(".config");
    p.push("opencode");
    p.push("opencode.json");
    p
}

/// Trim whitespace / trailing slashes and strip a pasted endpoint suffix such
/// as `/chat/completions` so the base URL is what the OpenAI SDK expects.
pub fn normalize_base_url(input: &str) -> String {
    let mut s = input.trim().trim_end_matches('/').to_string();
    loop {
        let mut cut = false;
        for suffix in ["/chat/completions", "/completions", "/responses"] {
            if s.ends_with(suffix) {
                s.truncate(s.len() - suffix.len());
                s = s.trim_end_matches('/').to_string();
                cut = true;
            }
        }
        if !cut {
            break;
        }
    }
    s
}

pub fn valid_base_url(url: &str) -> bool {
    let u = url.trim();
    (u.starts_with("http://") || u.starts_with("https://"))
        && u.len() > 8
        && !u.chars().any(|c| c.is_whitespace())
}

fn slugify(name: &str) -> String {
    let mut out = String::new();
    let mut last_dash = false;
    for ch in name.trim().to_lowercase().chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch);
            last_dash = false;
        } else if !last_dash && !out.is_empty() {
            out.push('-');
            last_dash = true;
        }
    }
    while out.ends_with('-') {
        out.pop();
    }
    out.truncate(28);
    while out.ends_with('-') {
        out.pop();
    }
    out
}

fn host_of(url: &str) -> String {
    let no_scheme = url.trim().split("://").nth(1).unwrap_or(url);
    let authority = no_scheme.split('/').next().unwrap_or("");
    let host_port = authority.rsplit('@').next().unwrap_or(authority);
    host_port.split(':').next().unwrap_or("").to_string()
}

/// Display name for the provider: explicit name, else the host of the URL.
pub fn display_name(name: &str, url: &str) -> String {
    let n = name.trim();
    if !n.is_empty() {
        return n.to_string();
    }
    let h = host_of(url);
    if h.is_empty() {
        "Custom provider".to_string()
    } else {
        h
    }
}

fn unique_provider_id(base: &str, taken: &[String]) -> String {
    let mut stem = slugify(base);
    if stem.is_empty() {
        stem = "custom".to_string();
    }
    let mut id = stem.clone();
    let mut n = 2;
    while taken.iter().any(|t| t == &id) {
        id = format!("{stem}-{n}");
        n += 1;
    }
    id
}

fn read_doc(path: &Path) -> Result<Value, String> {
    match std::fs::read_to_string(path) {
        Ok(text) => {
            let text = text.trim_start_matches('\u{feff}');
            let v: Value =
                serde_json::from_str(text).map_err(|e| format!("opencode.json: {e}"))?;
            if v.is_object() {
                Ok(v)
            } else {
                Err("opencode.json: ожидался JSON-объект".to_string())
            }
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(json!({})),
        Err(e) => Err(format!("opencode.json: {e}")),
    }
}

fn write_doc(path: &Path, doc: &Value, backup: bool) -> Result<(), String> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("папка конфига: {e}"))?;
    }
    if backup && path.exists() {
        let ts = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis())
            .unwrap_or(0);
        let bak = path.with_extension(format!("json.bak-dr1xx-{ts}"));
        let _ = std::fs::copy(path, bak);
    }
    let mut text = serde_json::to_string_pretty(doc).map_err(|e| e.to_string())?;
    text.push('\n');
    std::fs::write(path, text.as_bytes()).map_err(|e| format!("запись opencode.json: {e}"))
}

fn custom_package(pkg: &str) -> bool {
    pkg.starts_with("@opencode/ai/providers/openai-compatible")
}

/// Providers in the config that were connected through the OpenAI-compatible
/// dialog (or look equivalent: package openai-compatible).
pub fn list_custom() -> Vec<CustomProvider> {
    let Ok(doc) = read_doc(&config_path()) else {
        return Vec::new();
    };
    let Some(map) = doc.get("providers").and_then(|v| v.as_object()) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for (id, p) in map {
        let pkg = p.get("package").and_then(|v| v.as_str()).unwrap_or("");
        if !custom_package(pkg) {
            continue;
        }
        let pname = p
            .get("name")
            .and_then(|v| v.as_str())
            .filter(|s| !s.trim().is_empty())
            .unwrap_or(id.as_str())
            .to_string();
        let base = p
            .get("settings")
            .and_then(|s| s.get("baseURL"))
            .or_else(|| p.pointer("/options/baseURL"))
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        if base.is_empty() {
            continue;
        }
        out.push(CustomProvider {
            id: id.clone(),
            name: pname,
            base_url: base,
        });
    }
    out.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    out
}

/// Add (or update) an OpenAI-compatible provider in opencode.json.
/// Returns `(id, display name)`.
pub fn add_provider(
    name: &str,
    base_url: &str,
    api_key: &str,
    models: &[String],
) -> Result<(String, String), String> {
    let url = normalize_base_url(base_url);
    if !valid_base_url(&url) {
        return Err("Укажите Base URL, начинающийся с http:// или https://".to_string());
    }
    let mut model_ids: Vec<String> = Vec::new();
    for m in models {
        let m = m.trim();
        if !m.is_empty() && !model_ids.iter().any(|x| x == m) {
            model_ids.push(m.to_string());
        }
    }
    if model_ids.is_empty() {
        return Err("Добавьте хотя бы одну модель".to_string());
    }
    let path = config_path();
    let mut doc = read_doc(&path)?;
    if !doc.is_object() {
        return Err("opencode.json: ожидался JSON-объект".to_string());
    }
    if doc.get("$schema").is_none() {
        doc["$schema"] = json!("https://opencode.ai/config.json");
    }
    let taken: Vec<String> = doc
        .get("providers")
        .and_then(|v| v.as_object())
        .map(|m| m.keys().cloned().collect())
        .unwrap_or_default();
    let display = display_name(name, &url);
    let id = unique_provider_id(if name.trim().is_empty() { &display } else { name }, &taken);

    let mut settings = serde_json::Map::new();
    settings.insert("baseURL".to_string(), json!(url));
    let key = api_key.trim();
    if !key.is_empty() {
        settings.insert("apiKey".to_string(), json!(key));
    }
    let mut model_map = serde_json::Map::new();
    for m in &model_ids {
        model_map.insert(m.clone(), json!({ "name": m }));
    }
    let entry = json!({
        "name": display,
        "package": OPENAI_COMPAT_PACKAGE,
        "settings": Value::Object(settings),
        "models": Value::Object(model_map),
    });
    if !doc.get("providers").map(|v| v.is_object()).unwrap_or(false) {
        doc["providers"] = json!({});
    }
    doc["providers"][&id] = entry;
    write_doc(&path, &doc, true)?;
    Ok((id, display))
}

/// Remove a provider from opencode.json. Returns its display name.
pub fn remove_provider(id: &str) -> Result<String, String> {
    let path = config_path();
    let mut doc = read_doc(&path)?;
    let Some(map) = doc.get_mut("providers").and_then(|v| v.as_object_mut()) else {
        return Err("В конфиге нет провайдеров".to_string());
    };
    let Some(removed) = map.remove(id) else {
        return Err(format!("Провайдер «{id}» не найден в конфиге"));
    };
    let name = removed
        .get("name")
        .and_then(|v| v.as_str())
        .unwrap_or(id)
        .to_string();
    write_doc(&path, &doc, true)?;
    Ok(name)
}

fn ids_from_array(arr: &[Value], out: &mut Vec<String>) {
    for item in arr {
        let id = match item {
            Value::String(s) => Some(s.clone()),
            Value::Object(o) => o
                .get("id")
                .or_else(|| o.get("model"))
                .or_else(|| o.get("name"))
                .and_then(|v| v.as_str())
                .map(|s| s.to_string()),
            _ => None,
        };
        if let Some(id) = id {
            let id = id.trim().to_string();
            if !id.is_empty() && !out.iter().any(|x| x == &id) {
                out.push(id);
            }
        }
    }
}

fn parse_model_ids(v: &Value) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    if let Some(arr) = v.as_array() {
        ids_from_array(arr, &mut out);
        return out;
    }
    for key in ["data", "models"] {
        match v.get(key) {
            Some(Value::Array(arr)) => ids_from_array(arr, &mut out),
            Some(Value::Object(map)) => {
                for (id, item) in map {
                    let id_ok = item.is_object() || item.is_string() || item.is_boolean();
                    if id_ok && !out.iter().any(|x| x == id) {
                        out.push(id.clone());
                    }
                }
            }
            _ => {}
        }
    }
    if out.is_empty() {
        if let Some(arr) = v.get("data").and_then(|d| d.as_array()) {
            ids_from_array(arr, &mut out);
        }
    }
    out.sort_by(|a, b| a.to_lowercase().cmp(&b.to_lowercase()));
    out
}

fn fetch_models_at(
    client: &reqwest::blocking::Client,
    url: &str,
    api_key: &str,
) -> Result<Vec<String>, (Option<u16>, String)> {
    let mut req = client
        .get(url)
        .header("Accept", "application/json")
        .header("User-Agent", "DR1XXCode");
    if !api_key.is_empty() {
        req = req.header("Authorization", format!("Bearer {api_key}"));
    }
    let resp = req.send().map_err(|e| (None, format!("{e}")))?;
    let status = resp.status();
    if !status.is_success() {
        let code = status.as_u16();
        let snippet: String = resp.text().unwrap_or_default().chars().take(240).collect();
        let msg = match code {
            401 | 403 => "неверный API-ключ или нет доступа (HTTP 401/403)".to_string(),
            404 => "список моделей не найден (HTTP 404)".to_string(),
            429 => "слишком много запросов (HTTP 429)".to_string(),
            _ => format!("сервер ответил HTTP {code}: {}", snippet.trim()),
        };
        return Err((Some(code), msg));
    }
    let v: Value = resp.json().map_err(|e| (Some(status.as_u16()), format!("ответ не JSON: {e}")))?;
    let ids = parse_model_ids(&v);
    if ids.is_empty() {
        return Err((Some(status.as_u16()), "в ответе нет списка моделей".to_string()));
    }
    Ok(ids)
}

/// Blocking `GET {base}/models` probe (call from a background thread).
pub fn fetch_models(base_url: &str, api_key: &str) -> Result<Vec<String>, String> {
    let base = normalize_base_url(base_url);
    if !valid_base_url(&base) {
        return Err("Укажите корректный Base URL (http:// или https://)".to_string());
    }
    let client = reqwest::blocking::Client::builder()
        .connect_timeout(Duration::from_secs(7))
        .timeout(Duration::from_secs(18))
        .redirect(reqwest::redirect::Policy::limited(5))
        .build()
        .map_err(|e| e.to_string())?;
    let key = api_key.trim();
    let first = format!("{base}/models");
    match fetch_models_at(&client, &first, key) {
        Ok(ids) => Ok(ids),
        Err((Some(404), _)) if !base.ends_with("/v1") && !base.ends_with("/v1beta") => {
            let alt = format!("{base}/v1/models");
            fetch_models_at(&client, &alt, key)
                .map_err(|(_, msg)| format!("Не удалось получить модели: {msg}"))
        }
        Err((None, raw)) => {
            let low = raw.to_lowercase();
            let msg = if low.contains("timed out") || low.contains("timeout") {
                "сервер не ответил вовремя".to_string()
            } else if low.contains("dns") || low.contains("resolve") {
                "не удалось найти сервер (проверьте адрес)".to_string()
            } else if low.contains("refused") {
                "сервер отклонил подключение".to_string()
            } else if low.contains("certificate") || low.contains("tls") || low.contains("ssl") {
                "ошибка TLS-сертификата сервера".to_string()
            } else {
                format!("нет соединения ({raw})")
            };
            Err(format!("Не удалось получить модели: {msg}"))
        }
        Err((_, msg)) => Err(format!("Не удалось получить модели: {msg}")),
    }
}

/// Parse comma / newline / whitespace separated model ids typed by hand.
pub fn parse_manual_models(input: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for part in input.split(|c: char| c == ',' || c == ';' || c == '\n' || c == '\r') {
        for tok in part.split_whitespace() {
            let t = tok.trim();
            if !t.is_empty() && !out.iter().any(|x| x == t) {
                out.push(t.to_string());
            }
        }
    }
    out
}
