// HTTP client for the local OpenCode engine API used by DR1XXCode
// (Basic auth: opencode:<password>).

use base64::Engine as _;
use reqwest::blocking::Client;
use reqwest::header::{ACCEPT, AUTHORIZATION, CONTENT_TYPE};
use reqwest::Method;
use serde_json::{json, Value};
use std::time::Duration;

#[derive(Clone)]
pub struct Api {
    pub base: String,
    auth: String,
    client: Client,
}

fn error_text(status: u16, val: &Value, raw: &str) -> String {
    let msg = val
        .pointer("/error/message")
        .and_then(|v| v.as_str())
        .or_else(|| val.get("message").and_then(|v| v.as_str()))
        .or_else(|| val.get("error").and_then(|v| v.as_str()))
        .map(|s| s.to_string())
        .unwrap_or_else(|| {
            let t = raw.trim();
            if t.is_empty() {
                format!("HTTP {status}")
            } else {
                t.chars().take(300).collect()
            }
        });
    format!("HTTP {status}: {msg}")
}

impl Api {
    pub fn new(base: &str, password: &str) -> Self {
        let client = Client::builder()
            .no_proxy()
            .timeout(Duration::from_secs(120))
            .build()
            .unwrap_or_else(|_| Client::new());
        let auth = format!(
            "Basic {}",
            base64::engine::general_purpose::STANDARD.encode(format!("opencode:{password}"))
        );
        Self {
            base: base.trim_end_matches('/').to_string(),
            auth,
            client,
        }
    }

    fn request(
        &self,
        method: Method,
        path: &str,
        body: Option<Value>,
        timeout: Option<Duration>,
    ) -> Result<(u16, Value), String> {
        let url = format!("{}{}", self.base, path);
        let mut req = self
            .client
            .request(method, url)
            .header(AUTHORIZATION, &self.auth)
            .header(ACCEPT, "application/json");
        if let Some(t) = timeout {
            req = req.timeout(t);
        }
        if let Some(b) = body {
            req = req.header(CONTENT_TYPE, "application/json").json(&b);
        }
        match req.send() {
            Ok(resp) => {
                let status = resp.status().as_u16();
                let raw = resp.text().unwrap_or_default();
                let val: Value = if raw.trim().is_empty() {
                    Value::Null
                } else {
                    serde_json::from_str(&raw).unwrap_or_else(|_| Value::String(raw.clone()))
                };
                if (200..300).contains(&status) {
                    Ok((status, val))
                } else {
                    Err(error_text(status, &val, &raw))
                }
            }
            Err(e) => Err(format!("нет связи с движком: {e}")),
        }
    }

    fn get(&self, path: &str) -> Result<Value, String> {
        self.request(Method::GET, path, None, None).map(|(_, v)| v)
    }

    fn post(&self, path: &str, body: Value) -> Result<Value, String> {
        self.request(Method::POST, path, Some(body), None).map(|(_, v)| v)
    }

    /// Polling GET with a short timeout: a busy engine must never stall the
    /// desktop worker for minutes.
    fn get_t(&self, path: &str, timeout: Duration) -> Result<Value, String> {
        self.request(Method::GET, path, None, Some(timeout)).map(|(_, v)| v)
    }

    fn post_t(&self, path: &str, body: Value, timeout: Duration) -> Result<Value, String> {
        self.request(Method::POST, path, Some(body), Some(timeout))
            .map(|(_, v)| v)
    }

    pub fn ping(&self) -> bool {
        self.ping_within(Duration::from_millis(2500))
    }

    /// Health check with a caller-chosen timeout (short for the worker loop).
    pub fn ping_within(&self, timeout: Duration) -> bool {
        matches!(
            self.request(Method::GET, "/api/info", None, Some(timeout)),
            Ok((s, _)) if (200..300).contains(&s)
        )
    }

    pub fn info(&self) -> Result<Value, String> {
        self.get("/api/info")
    }

    pub fn sessions(&self) -> Result<Vec<Value>, String> {
        let v = self.get_t("/api/session?order=desc&limit=100", Duration::from_secs(6))?;
        Ok(v.get("data").and_then(|d| d.as_array()).cloned().unwrap_or_default())
    }

    /// One page of sessions (newest first) plus the opaque cursor for the next page.
    pub fn sessions_page(
        &self,
        cursor: Option<&str>,
        limit: usize,
    ) -> Result<(Vec<Value>, Option<String>), String> {
        let mut path = format!(
            "/api/session?order=desc&limit={}",
            limit.clamp(1, 200)
        );
        if let Some(c) = cursor.filter(|c| !c.trim().is_empty()) {
            path.push_str("&cursor=");
            path.push_str(&enc(c));
        }
        let v = self.get_t(&path, Duration::from_secs(10))?;
        let data = v
            .get("data")
            .and_then(|d| d.as_array())
            .cloned()
            .unwrap_or_default();
        let next = v
            .pointer("/cursor/next")
            .and_then(|c| c.as_str())
            .filter(|s| !s.is_empty())
            .map(|s| s.to_string());
        Ok((data, next))
    }

    /// Walk every session page using the engine cursor (no 50/100 item cap).
    pub fn all_sessions(&self) -> Result<Vec<Value>, String> {
        let mut out: Vec<Value> = Vec::new();
        let mut seen_ids = std::collections::HashSet::new();
        let mut cursor: Option<String> = None;
        let mut seen_cursors = std::collections::HashSet::new();
        for _ in 0..500 {
            let (page, next) = self.sessions_page(cursor.as_deref(), 100)?;
            for s in page {
                let id = s.get("id").and_then(|v| v.as_str()).unwrap_or("").to_string();
                if !id.is_empty() && seen_ids.insert(id) {
                    out.push(s);
                }
            }
            match next {
                Some(c) if seen_cursors.insert(c.clone()) => cursor = Some(c),
                _ => break,
            }
        }
        Ok(out)
    }

    /// Aggregate usage statistics across all sessions (`from=0` = all time).
    pub fn stats(&self) -> Result<Value, String> {
        self.request(
            Method::GET,
            "/api/experimental/session/stats?from=0&tools=none",
            None,
            Some(Duration::from_secs(45)),
        )
        .map(|(_, v)| v.get("data").cloned().unwrap_or(v))
    }

    pub fn session(&self, id: &str) -> Result<Value, String> {
        let v = self.get_t(&format!("/api/session/{}", enc(id)), Duration::from_secs(6))?;
        Ok(v.get("data").cloned().unwrap_or(v))
    }

    pub fn messages(&self, id: &str) -> Result<Vec<Value>, String> {
        let v = self.get_t(
            &format!("/api/session/{}/message?order=asc&limit=200", enc(id)),
            Duration::from_secs(8),
        )?;
        Ok(v.get("data").and_then(|d| d.as_array()).cloned().unwrap_or_default())
    }

    /// Newest `limit` messages, returned oldest-first for display.
    pub fn recent_messages(&self, id: &str, limit: usize) -> Result<Vec<Value>, String> {
        // The engine rejects message limits above 200.
        let limit = limit.clamp(1, 200);
        let v = self.get_t(
            &format!(
                "/api/session/{}/message?order=desc&limit={}",
                enc(id),
                limit
            ),
            Duration::from_secs(8),
        )?;
        let mut list = v
            .get("data")
            .and_then(|d| d.as_array())
            .cloned()
            .unwrap_or_default();
        list.reverse();
        Ok(list)
    }

    /// Active context messages (everything after the last compaction).
    pub fn context(&self, id: &str) -> Result<Vec<Value>, String> {
        let v = self.get_t(
            &format!("/api/session/{}/context", enc(id)),
            Duration::from_secs(10),
        )?;
        Ok(v.get("data").and_then(|d| d.as_array()).cloned().unwrap_or_default())
    }

    pub fn create_session(&self, body: Value) -> Result<Value, String> {
        let v = self.post_t("/api/session", body, Duration::from_secs(15))?;
        Ok(v.get("data").cloned().unwrap_or(v))
    }

    pub fn prompt(&self, session_id: &str, text: &str) -> Result<(), String> {
        self.prompt_with_files(session_id, text, &[])
    }

    /// Send a prompt with optional inline file attachments (data URLs).
    pub fn prompt_with_files(
        &self,
        session_id: &str,
        text: &str,
        files: &[Value],
    ) -> Result<(), String> {
        let mut body = json!({ "text": text });
        if !files.is_empty() {
            body["files"] = Value::Array(files.to_vec());
        }
        let _ = self.post_t(
            &format!("/api/session/{}/prompt", enc(session_id)),
            body,
            Duration::from_secs(30),
        )?;
        Ok(())
    }

    /// Ask the engine to reload configuration documents (used after adding a
    /// provider to opencode.json).
    pub fn reload_locations(&self) -> Result<(), String> {
        self.request(
            Method::POST,
            "/api/location/reload",
            Some(json!({})),
            Some(Duration::from_secs(15)),
        )
        .map(|_| ())
    }

    /// Ask the chat to continue after an IP reset (same shape the desktop
    /// add-on and Rune use). Falls back to a normal prompt on older builds.
    pub fn continue_chat(&self, session_id: &str, source: &str) -> Result<(), String> {
        let body = json!({
            "text": "continue",
            "description": "Continue after a usage limit reset",
            "metadata": { "source": "dr1xxcode", "via": source },
            "delivery": "steer",
            "resume": true
        });
        match self.post_t(
            &format!("/api/session/{}/synthetic", enc(session_id)),
            body,
            Duration::from_secs(20),
        ) {
            Ok(_) => Ok(()),
            Err(_) => self.prompt(session_id, "continue"),
        }
    }

    pub fn interrupt(&self, session_id: &str) -> Result<(), String> {
        let _ = self.post_t(
            &format!("/api/session/{}/interrupt", enc(session_id)),
            json!({}),
            Duration::from_secs(5),
        )?;
        Ok(())
    }

    pub fn delete_session(&self, session_id: &str) -> Result<(), String> {
        self.request(
            Method::DELETE,
            &format!("/api/session/{}", enc(session_id)),
            None,
            Some(Duration::from_secs(12)),
        )
        .map(|_| ())
    }

    /// Delete a session with a long timeout (used when replacing an older copy
    /// of a large chat during `import-chat.json` processing).
    pub fn delete_session_for_import(&self, session_id: &str) -> Result<(), String> {
        self.request(
            Method::DELETE,
            &format!("/api/session/{}", enc(session_id)),
            None,
            Some(Duration::from_secs(180)),
        )
        .map(|_| ())
    }

    pub fn set_model(&self, session_id: &str, model: &Value) -> Result<(), String> {
        let _ = self.post_t(
            &format!("/api/session/{}/model", enc(session_id)),
            json!({ "model": model }),
            Duration::from_secs(12),
        )?;
        Ok(())
    }

    pub fn set_agent(&self, session_id: &str, agent: &str) -> Result<(), String> {
        let _ = self.post_t(
            &format!("/api/session/{}/agent", enc(session_id)),
            json!({ "agent": agent }),
            Duration::from_secs(12),
        )?;
        Ok(())
    }

    pub fn patch_session(&self, session_id: &str, body: Value) -> Result<Value, String> {
        self.request(
            Method::PATCH,
            &format!("/api/session/{}", enc(session_id)),
            Some(body),
            Some(Duration::from_secs(12)),
        )
        .map(|(_, v)| v)
    }

    pub fn models(&self) -> Result<Vec<Value>, String> {
        let v = self.get_t("/api/model", Duration::from_secs(10))?;
        Ok(v.get("data").and_then(|d| d.as_array()).cloned().unwrap_or_default())
    }

    /// Provider catalog: `[ { id, name, ... } ]`.
    pub fn providers(&self) -> Result<Vec<Value>, String> {
        let v = self.get_t("/api/provider", Duration::from_secs(8))?;
        Ok(v.get("data").and_then(|d| d.as_array()).cloned().unwrap_or_default())
    }

    pub fn agents(&self) -> Result<Vec<Value>, String> {
        let v = self.get_t("/api/agent", Duration::from_secs(8))?;
        Ok(v.get("data").and_then(|d| d.as_array()).cloned().unwrap_or_default())
    }

    pub fn permission_requests(&self) -> Result<Vec<Value>, String> {
        let v = self.get_t("/api/permission/request", Duration::from_secs(8))?;
        Ok(v.get("data").and_then(|d| d.as_array()).cloned().unwrap_or_default())
    }

    pub fn reply_permission(
        &self,
        session_id: &str,
        request_id: &str,
        decision: &str,
    ) -> Result<(), String> {
        let _ = self.post_t(
            &format!(
                "/api/session/{}/permission/{}/reply",
                enc(session_id),
                enc(request_id)
            ),
            json!({ "decision": decision }),
            Duration::from_secs(10),
        )?;
        Ok(())
    }

    pub fn egress_get(&self) -> Result<Value, String> {
        self.get_t("/_olliecode/egress", Duration::from_secs(4))
    }

    pub fn egress_config(&self, patch: Value) -> Result<Value, String> {
        let v = self.post_t("/_olliecode/egress/config", patch, Duration::from_secs(20))?;
        if v.get("ok").and_then(|b| b.as_bool()) == Some(false) {
            return Err(v
                .get("error")
                .and_then(|e| e.as_str())
                .unwrap_or("egress config rejected")
                .to_string());
        }
        Ok(v)
    }

    pub fn limits(&self) -> Result<Value, String> {
        self.get_t("/api/experimental/usage/limits", Duration::from_secs(8))
    }

    /// Auto JB state of the engine (`/_olliecode/abliterated`).
    pub fn auto_jb_status(&self) -> Result<Value, String> {
        self.get_t("/_olliecode/abliterated", Duration::from_secs(6))
    }

    /// Enable or disable Auto JB. The engine reads `?enabled=1|0` and stores
    /// the flag in its own `olliecode-abliterated.json` state file.
    pub fn auto_jb_set_enabled(&self, enabled: bool) -> Result<Value, String> {
        self.request(
            Method::POST,
            &format!("/_olliecode/abliterated?enabled={}", u8::from(enabled)),
            None,
            Some(Duration::from_secs(15)),
        )
        .map(|(_, v)| v)
    }

    /// Bundled / custom Auto JB instruction set and its size limit.
    pub fn auto_jb_content(&self) -> Result<Value, String> {
        self.get_t("/_olliecode/abliterated/content", Duration::from_secs(8))
    }

    /// Save a custom instruction set (`{ "content": "..." }`) or reset it to
    /// the bundled sheet (`{ "reset": true }`).
    pub fn auto_jb_save_content(&self, body: Value) -> Result<Value, String> {
        self.post_t("/_olliecode/abliterated/content", body, Duration::from_secs(15))
            .map_err(|e| strip_http_prefix(e))
    }

    /// Ask the engine network shield to switch IP / reset usage now.
    pub fn egress_rotate(&self, body: Value) -> Result<Value, String> {
        self.request(
            Method::POST,
            "/_olliecode/egress/rotate",
            Some(body),
            Some(Duration::from_secs(240)),
        )
        .map(|(_, v)| v)
    }

    /// Import a session transcript prepared in the `session.import` request
    /// shape (`{ info, messages, location }`). Used for pending chat transfers.
    pub fn import_session_file(&self, path: &std::path::Path) -> Result<Value, String> {
        let bytes = std::fs::read(path).map_err(|e| format!("не удалось прочитать файл импорта: {e}"))?;
        let url = format!("{}{}", self.base, "/api/experimental/session/import");
        let req = self
            .client
            .post(url)
            .header(AUTHORIZATION, &self.auth)
            .header(ACCEPT, "application/json")
            .header(CONTENT_TYPE, "application/json")
            .timeout(Duration::from_secs(900))
            .body(bytes);
        match req.send() {
            Ok(resp) => {
                let status = resp.status().as_u16();
                let raw = resp.text().unwrap_or_default();
                let val: Value = if raw.trim().is_empty() {
                    Value::Null
                } else {
                    serde_json::from_str(&raw).unwrap_or_else(|_| Value::String(raw.clone()))
                };
                if (200..300).contains(&status) {
                    Ok(val)
                } else {
                    Err(error_text(status, &val, &raw))
                }
            }
            Err(e) => Err(format!("нет ответа от движка: {e}")),
        }
    }

    fn mcp_url(&self, name: &str, dir: &str) -> String {
        format!(
            "/api/experimental/mcp/{}?location%5Bdirectory%5D={}",
            enc(name),
            enc(dir)
        )
    }

    /// Register a local stdio MCP server at runtime (does not touch opencode.json).
    pub fn mcp_register_local(
        &self,
        name: &str,
        dir: &str,
        command: &[String],
        environment: Option<Value>,
    ) -> Result<(), String> {
        let mut cfg = json!({
            "type": "local",
            "command": command,
            "codemode": false,
            "timeout": { "startup": 20000, "catalog": 20000, "execution": 180000 }
        });
        if let Some(env) = environment {
            cfg["environment"] = env;
        }
        self.request(
            Method::PUT,
            &self.mcp_url(name, dir),
            Some(json!({ "config": cfg })),
            Some(Duration::from_secs(15)),
        )
        .map(|_| ())
    }

    pub fn mcp_unregister(&self, name: &str, dir: &str) -> Result<(), String> {
        self.request(
            Method::DELETE,
            &self.mcp_url(name, dir),
            None,
            Some(Duration::from_secs(10)),
        )
        .map(|_| ())
    }

    /// MCP server statuses for a project directory.
    pub fn mcp_list(&self, dir: &str) -> Result<Vec<Value>, String> {
        let path = format!("/api/mcp?location%5Bdirectory%5D={}", enc(dir));
        let v = self.get_t(&path, Duration::from_secs(8))?;
        Ok(v.get("data").and_then(|d| d.as_array()).cloned().unwrap_or_default())
    }
}

/// Turn `HTTP 400: content is empty` into the plain engine message the old
/// desktop app showed in its Auto JB dialog.
pub fn strip_http_prefix(err: String) -> String {
    if let Some(rest) = err.strip_prefix("HTTP ") {
        if let Some((_, msg)) = rest.split_once(": ") {
            return msg.to_string();
        }
    }
    err
}

pub fn enc(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char)
            }
            _ => out.push_str(&format!("%{:02X}", b)),
        }
    }
    out
}
