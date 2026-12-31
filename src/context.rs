// Context window breakdown ("Контекст") for the current chat session.
//
// Rune gets exact numbers from `/api/experimental/session/:id/context/usage`.
// The engine bundled with olliEcode does not have that endpoint yet, so this
// module computes the same view from `/api/session/:id/context` and the session
// messages: estimates every visible part (files, terminal, Code Mode, thinking,
// messages, skills, MCP, ...), then reconciles the estimate with the measured
// provider prompt tokens (`input + cache.read + cache.write` of the last step).
// Whatever is left in the real prompt is shown as the system/tool-catalog
// overhead.

use serde_json::Value;
use std::collections::BTreeMap;

#[derive(Clone, Debug, Default)]
pub struct BucketItem {
    pub label: String,
    pub tokens: u64,
    pub chars: u64,
}

#[derive(Clone, Debug, Default)]
pub struct Bucket {
    pub id: String,
    pub est_tok: u64,
    pub tokens: u64,
    pub count: u64,
    pub share_used: f64,
    /// Extra line shown in the ledger (for example "7 · 1.1 MB" for images).
    pub detail: Option<String>,
    pub items: Vec<BucketItem>,
}

#[derive(Clone, Debug, Default)]
pub struct Step {
    pub index: usize,
    pub prompt: u64,
    pub delta: u64,
    pub cache_pct: u32,
    pub primary_cat: String,
    pub label: String,
}

#[derive(Clone, Debug, Default)]
pub struct ContextData {
    pub sid: String,
    pub title: String,
    pub measured: u64,
    pub est_total: u64,
    pub limit: u64,
    pub limit_is_estimate: bool,
    pub usage_pct: Option<u32>,
    pub cache_pct: u32,
    pub sess_cache_pct: f64,
    pub cache_read: u64,
    pub cache_in: u64,
    pub cache_write: u64,
    pub compaction_trigger: Option<u64>,
    pub buckets: Vec<Bucket>,
    pub steps: Vec<Step>,
    pub unattributed: u64,
    pub reconcile_note: String,
    pub compacted: bool,
    pub is_estimate_only: bool,
    pub model_label: String,
}

#[derive(Default)]
struct RawBucket {
    est_tok: u64,
    count: u64,
    items: Vec<BucketItem>,
    /// images / media: count, bytes, detail string
    detail: Option<String>,
}

fn as_u64(v: Option<&Value>) -> u64 {
    match v {
        Some(Value::Number(n)) => n
            .as_u64()
            .or_else(|| n.as_f64().map(|f| f.max(0.0).round() as u64))
            .unwrap_or(0),
        Some(Value::String(s)) => s.trim().parse::<u64>().unwrap_or(0),
        _ => 0,
    }
}

fn as_str<'a>(v: Option<&'a Value>) -> &'a str {
    v.and_then(|x| x.as_str()).unwrap_or("")
}

pub fn est_tokens(chars: usize) -> u64 {
    if chars == 0 {
        0
    } else {
        ((chars as f64) / 3.1).round().max(1.0) as u64
    }
}

fn text_chars(v: &Value) -> usize {
    match v {
        Value::Null => 0,
        Value::String(s) => s.chars().count(),
        Value::Array(a) => a.iter().map(text_chars).sum(),
        Value::Object(o) => o
            .iter()
            .map(|(k, val)| k.chars().count() + 2 + text_chars(val))
            .sum(),
        other => other.to_string().chars().count(),
    }
}

fn content_text(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Array(a) => a
            .iter()
            .map(|x| {
                x.get("text")
                    .and_then(|t| t.as_str())
                    .map(|s| s.to_string())
                    .unwrap_or_else(|| x.to_string())
            })
            .collect::<Vec<_>>()
            .join("\n"),
        other => other.to_string(),
    }
}

pub fn tool_category(name: &str) -> &'static str {
    let n = name.to_lowercase();
    match n.as_str() {
        "read" | "grep" | "glob" | "list" | "edit" | "write" | "apply_patch" | "patch" | "multiedit" => {
            "files"
        }
        "shell" | "bash" | "terminal" | "exec" => "shell",
        "execute" | "codemode" | "code_mode" | "script" => "codemode",
        "skill" | "skills" | "skill_search" => "skills",
        "webfetch" | "websearch" | "web_search" | "fetch" => "notices",
        "question" | "ask" | "task" | "todo" | "todowrite" | "todoread" => "chat",
        _ => "mcp",
    }
}

struct RawMap {
    map: BTreeMap<String, RawBucket>,
    media_count: u64,
    media_bytes: u64,
}

impl RawMap {
    fn new() -> Self {
        Self {
            map: BTreeMap::new(),
            media_count: 0,
            media_bytes: 0,
        }
    }

    fn entry(&mut self, cat: &str) -> &mut RawBucket {
        self.map.entry(cat.to_string()).or_default()
    }

    fn add_text(&mut self, cat: &str, text: &str, count: u64) {
        let chars = text.chars().count();
        if chars == 0 && count == 0 {
            return;
        }
        let tok = est_tokens(chars);
        let e = self.entry(cat);
        e.est_tok += tok;
        e.count += count;
        if cat == "skills" || cat == "mcp" || cat == "notices" {
            // keep a couple of representative items for the ledger
            if e.items.len() < 6 && !text.is_empty() {
                let label: String = text
                    .lines()
                    .next()
                    .unwrap_or("")
                    .chars()
                    .take(48)
                    .collect();
                e.items.push(BucketItem {
                    label,
                    tokens: tok,
                    chars: chars as u64,
                });
            }
        }
    }

    fn add_tool(&mut self, name: &str, state: &Value) {
        let cat = tool_category(name);
        let mut chars = text_chars(state.get("input").unwrap_or(&Value::Null));
        let mut text_for_label = String::new();
        if let Some(input) = state.get("input") {
            if let Some(cmd) = input.get("command").and_then(|v| v.as_str()) {
                text_for_label = cmd.lines().next().unwrap_or("").to_string();
            } else if let Some(path) = input
                .get("path")
                .or_else(|| input.get("filePath"))
                .or_else(|| input.get("file"))
                .and_then(|v| v.as_str())
            {
                text_for_label = path.to_string();
            } else if let Some(q) = input
                .get("query")
                .or_else(|| input.get("pattern"))
                .or_else(|| input.get("url"))
                .and_then(|v| v.as_str())
            {
                text_for_label = q.to_string();
            } else if let Some(id) = input.get("id").and_then(|v| v.as_str()) {
                text_for_label = id.to_string();
            }
        }
        if let Some(content) = state.get("content") {
            chars += text_chars(content);
        }
        if let Some(output) = state.get("output") {
            chars += text_chars(output);
        }
        if let Some(err) = state.get("error") {
            chars += text_chars(err);
        }
        chars += 32; // call/result envelope
        let tok = est_tokens(chars);
        let e = self.entry(cat);
        e.est_tok += tok;
        e.count += 1;
        if e.items.len() < 8 {
            let label = if text_for_label.trim().is_empty() {
                name.to_string()
            } else {
                format!("{} · {}", name, text_for_label.trim())
            };
            e.items.push(BucketItem {
                label: label.chars().take(90).collect(),
                tokens: tok,
                chars: chars as u64,
            });
        }
    }
}

fn add_media_from_user(files: &Value, raw: &mut RawMap) {
    let Some(arr) = files.as_array() else {
        return;
    };
    for f in arr {
        let name = as_str(f.get("name").or_else(|| f.get("filename")));
        let mime = as_str(f.get("mime").or_else(|| f.get("mimeType")).or_else(|| f.get("type")));
        let is_img = mime.starts_with("image/")
            || [".png", ".jpg", ".jpeg", ".webp", ".gif", ".bmp"]
                .iter()
                .any(|ext| name.to_lowercase().ends_with(ext));
        if is_img {
            raw.media_count += 1;
            // We do not get the pixels from the API; use a typical vision token
            // estimate (about 1k tokens per image, Rune reports 6.9k for 7).
            let e = raw.entry("media");
            e.est_tok += 1000;
            e.count += 1;
            if e.items.len() < 6 {
                e.items.push(BucketItem {
                    label: if name.is_empty() {
                        "изображение".to_string()
                    } else {
                        name.to_string()
                    },
                    tokens: 1000,
                    chars: 0,
                });
            }
        }
    }
}

fn find_assistant_part_token_sum(part: &Value) -> (String, usize) {
    let ty = as_str(part.get("type"));
    match ty {
        "reasoning" => ("reasoning".to_string(), text_chars(part.get("text").unwrap_or(&Value::Null)) + 24),
        "text" => ("chat".to_string(), text_chars(part.get("text").unwrap_or(&Value::Null))),
        "tool" => {
            let name = as_str(part.get("name"));
            let st = part.get("state").unwrap_or(&Value::Null);
            let mut chars = text_chars(st.get("input").unwrap_or(&Value::Null))
                + text_chars(st.get("content").unwrap_or(&Value::Null))
                + text_chars(st.get("error").unwrap_or(&Value::Null))
                + 32;
            if st.get("output").is_some() {
                chars += text_chars(st.get("output").unwrap_or(&Value::Null));
            }
            (tool_category(name).to_string(), chars)
        }
        _ => ("chat".to_string(), 0),
    }
}

/// Build the context view from raw engine data.
/// `ctx_items` is `/api/session/{id}/context` (active messages after compaction),
/// `all_messages` is the full message list used for cache stats and the growth chart.
pub fn compute(
    session: &Value,
    ctx_items: &[Value],
    all_messages: &[Value],
    context_limit: Option<u64>,
    model_label: Option<String>,
) -> ContextData {
    let mut out = ContextData::default();
    out.sid = as_str(session.get("id")).to_string();
    out.title = as_str(session.get("title")).to_string();
    let limit = context_limit.filter(|n| *n > 0);
    out.limit_is_estimate = limit.is_none();
    out.limit = limit.unwrap_or(200_000);
    out.model_label = model_label.unwrap_or_default();
    if out.model_label.is_empty() {
        let m = session.get("model");
        let id = as_str(m.and_then(|x| x.get("id")));
        out.model_label = id.to_string();
    }
    if out.limit > 0 {
        let reserve = 16_000u64.max((out.limit as f64 * 0.15).round() as u64);
        out.compaction_trigger = out.limit.checked_sub(reserve).filter(|n| *n > 0);
    }

    let mut raw = RawMap::new();
    let mut last_tokens: Option<Value> = None;

    for m in ctx_items {
        let ty = as_str(m.get("type"));
        match ty {
            "user" => {
                let text = as_str(m.get("text"));
                raw.add_text("chat", text, 1);
                if let Some(files) = m.get("files") {
                    add_media_from_user(files, &mut raw);
                }
                if let Some(att) = m.get("attachments") {
                    add_media_from_user(att, &mut raw);
                }
            }
            "assistant" => {
                if let Some(c) = m.get("content").and_then(|v| v.as_array()) {
                    for part in c {
                        match as_str(part.get("type")) {
                            "text" => {
                                let text = as_str(part.get("text"));
                                raw.add_text("chat", text, 0);
                            }
                            "reasoning" => {
                                let text = as_str(part.get("text"));
                                raw.add_text("reasoning", text, 0);
                            }
                            "tool" => {
                                let name = as_str(part.get("name"));
                                raw.add_tool(
                                    name,
                                    part.get("state").unwrap_or(&Value::Null),
                                );
                            }
                            _ => {}
                        }
                    }
                }
                if let Some(t) = m.get("tokens") {
                    if t.is_object() {
                        last_tokens = Some(t.clone());
                    }
                }
            }
            "compaction" => {
                let text = as_str(m.get("text"));
                raw.add_text("compaction", text, 1);
            }
            "system" => {
                let text = as_str(m.get("text"));
                raw.add_text("baseline", text, 1);
            }
            "synthetic" => {
                let text = as_str(m.get("text"));
                raw.add_text("notices", text, 1);
            }
            "skill" => {
                let text = as_str(m.get("text"));
                raw.add_text("skills", text, 1);
            }
            _ => {}
        }
    }

    // Media detail line
    if raw.media_count > 0 {
        if let Some(e) = raw.map.get_mut("media") {
            e.detail = Some(format!("{} шт.", raw.media_count));
        }
    }
    if raw.map.get("skills").map(|b| b.count).unwrap_or(0) > 0 {
        if let Some(e) = raw.map.get_mut("skills") {
            e.detail = Some(format!("{} шт.", e.count));
        }
    }
    if raw.map.get("mcp").map(|b| b.count).unwrap_or(0) > 0 {
        if let Some(e) = raw.map.get_mut("mcp") {
            e.detail = Some(format!("{} выз.", e.count));
        }
    }
    if raw.map.get("codemode").map(|b| b.count).unwrap_or(0) > 0 {
        if let Some(e) = raw.map.get_mut("codemode") {
            e.detail = Some(format!("{} вып.", e.count));
        }
    }

    let (mut measured, mut last_read) = (0u64, 0u64);
    if let Some(t) = &last_tokens {
        let input = as_u64(t.get("input"));
        let cache = t.get("cache").cloned().unwrap_or(Value::Null);
        let read = as_u64(cache.get("read"));
        let write = as_u64(cache.get("write"));
        measured = input + read + write;
        last_read = read;
    }

    // Cache + growth steps from the full session timeline.
    let mut step_list: Vec<Step> = Vec::new();
    let (mut sess_in, mut sess_read, mut sess_write) = (0u64, 0u64, 0u64);
    let mut prev_prompt = 0u64;
    let mut step_no = 0usize;
    for m in all_messages {
        if as_str(m.get("type")) != "assistant" {
            continue;
        }
        let Some(t) = m.get("tokens") else { continue };
        if !t.is_object() {
            continue;
        }
        let input = as_u64(t.get("input"));
        let cache = t.get("cache").cloned().unwrap_or(Value::Null);
        let read = as_u64(cache.get("read"));
        let write = as_u64(cache.get("write"));
        let prompt = input + read + write;
        sess_in += input;
        sess_read += read;
        sess_write += write;
        step_no += 1;
        if prompt == 0 {
            continue;
        }
        // primary category contributed by this assistant step
        let mut per_cat: BTreeMap<String, usize> = BTreeMap::new();
        let mut label = String::new();
        if let Some(c) = m.get("content").and_then(|v| v.as_array()) {
            for part in c {
                let (cat, chars) = find_assistant_part_token_sum(part);
                *per_cat.entry(cat).or_insert(0) += chars;
                if label.is_empty() && as_str(part.get("type")) == "tool" {
                    label = as_str(part.get("name")).to_string();
                }
            }
        }
        let primary_cat = per_cat
            .into_iter()
            .max_by_key(|(_, c)| *c)
            .map(|(k, _)| k)
            .unwrap_or_else(|| "chat".to_string());
        let delta = if prev_prompt == 0 {
            prompt
        } else if prompt > prev_prompt {
            prompt - prev_prompt
        } else {
            0
        };
        let cache_pct = if prompt > 0 {
            ((read as f64 / prompt as f64) * 100.0).round() as u32
        } else {
            0
        };
        step_list.push(Step {
            index: step_no,
            prompt,
            delta,
            cache_pct,
            primary_cat,
            label,
        });
        prev_prompt = prompt;
    }

    // Steps are capped to the last 90 for the chart, but keep original indices.
    if step_list.len() > 90 {
        let drop = step_list.len() - 90;
        step_list.drain(0..drop);
    }
    out.steps = step_list;

    let sess_denom = sess_in + sess_read + sess_write;
    out.sess_cache_pct = if sess_denom > 0 {
        (sess_read as f64 / sess_denom as f64) * 100.0
    } else {
        0.0
    };
    out.cache_pct = if measured > 0 {
        ((last_read as f64 / measured as f64) * 100.0).round() as u32
    } else {
        out.sess_cache_pct.round() as u32
    };
    // Keep the raw counters on the same basis as sess_cache_pct, even if the
    // latest prompt happens to be a cache miss.
    out.cache_read = sess_read;
    out.cache_in = sess_in;
    out.cache_write = sess_write;

    // Unscaled estimates from visible content.
    let mut est_total: u64 = raw.map.values().map(|b| b.est_tok).sum();
    let mut buckets: Vec<Bucket> = Vec::new();
    let mut scaled_note = String::new();
    let mut unattributed = 0u64;
    let total_used;

    if measured > 0 {
        if est_total == 0 {
            unattributed = measured;
            buckets.push(Bucket {
                id: "baseline".to_string(),
                est_tok: measured,
                tokens: measured,
                count: 1,
               share_used: 0.0,
                detail: None,
                items: vec![BucketItem {
                    label: "Системный промпт и каталог инструментов".to_string(),
                    tokens: measured,
                    chars: 0,
                }],
            });
            total_used = measured;
        } else if est_total > measured {
            let mut cumulative = 0u128;
            let mut allocated = 0u64;
            let over = (est_total - measured) as f64 / measured as f64;
            for (id, rb) in &raw.map {
                if rb.est_tok == 0 {
                    continue;
                }
                // Round cumulative endpoints. Even when there are fewer tokens
                // than categories, shares sum to exactly one measured prompt.
                cumulative += rb.est_tok as u128;
                let end = ((cumulative * measured as u128 + (est_total / 2) as u128) / est_total as u128) as u64;
                let disp = end - allocated;
                allocated = end;
                buckets.push(Bucket {
                    id: id.clone(),
                    est_tok: rb.est_tok,
                    tokens: disp,
                    count: rb.count,
                   share_used: 0.0,
                    detail: rb.detail.clone(),
                    items: rb.items.clone(),
                });
            }
            if over > 0.15 {
                scaled_note = format!(
                    "Оценка по сообщениям выше фактического промпта на {}% — шкала подогнана под {} ток.",
                    (over * 100.0).round() as u64,
                    fmt_short(measured)
                );
            } else if over > 0.03 {
                scaled_note = format!(
                    "Оценка уменьшена на {}% под фактический промпт ({} ток.).",
                    (over * 100.0).round() as u64,
                    fmt_short(measured)
                );
            }
            debug_assert_eq!(allocated, measured);
            total_used = measured;
        } else {
            for (id, rb) in &raw.map {
                if rb.est_tok == 0 {
                    continue;
                }
                buckets.push(Bucket {
                    id: id.clone(),
                    est_tok: rb.est_tok,
                    tokens: rb.est_tok,
                    count: rb.count,
                   share_used: 0.0,
                    detail: rb.detail.clone(),
                    items: rb.items.clone(),
                });
            }
            let residual = measured - est_total;
            unattributed = residual;
            if residual > 0 {
                let existing = buckets.iter().position(|b| b.id == "baseline");
                if let Some(idx) = existing {
                    buckets[idx].est_tok += residual;
                    buckets[idx].tokens += residual;
                    buckets[idx].count += 1;
                    buckets[idx].items.push(BucketItem {
                        label: "Системный промпт и каталог инструментов (остаток)".to_string(),
                        tokens: residual,
                        chars: 0,
                    });
                } else {
                    buckets.push(Bucket {
                        id: "baseline".to_string(),
                        est_tok: residual,
                        tokens: residual,
                        count: 1,
                        share_used: 0.0,
detail: None,
                        items: vec![BucketItem {
                            label: "Системный промпт и каталог инструментов (остаток)".to_string(),
                            tokens: residual,
                            chars: 0,
                        }],
                    });
                }
            }
            total_used = measured;
        }
    } else {
        // No request yet: show the raw estimate and mark it as an estimate.
        for (id, rb) in &raw.map {
            if rb.est_tok == 0 {
                continue;
            }
            buckets.push(Bucket {
                id: id.clone(),
                est_tok: rb.est_tok,
                tokens: rb.est_tok,
                count: rb.count,
                share_used: 0.0,
detail: rb.detail.clone(),
                items: rb.items.clone(),
            });
        }
        est_total = buckets.iter().map(|b| b.tokens).sum();
        total_used = est_total;
        out.is_estimate_only = true;
    }

    buckets.retain(|b| b.tokens > 0);
    buckets.sort_by_key(|b| std::cmp::Reverse(b.tokens));
    let denom = total_used.max(1);
    for b in &mut buckets {
        b.share_used = b.tokens as f64 / denom as f64;
    }

    out.measured = total_used;
    out.est_total = est_total;
    out.unattributed = unattributed;
    out.buckets = buckets;
    out.usage_pct = if out.limit > 0 && total_used > 0 {
        Some(((total_used as f64 / out.limit as f64) * 100.0).round() as u32)
    } else {
        None
    };
    let mut notes: Vec<String> = Vec::new();
    if out.is_estimate_only {
        notes.push("Промпт ещё не отправлялся — показана оценка по сообщениям.".to_string());
    }
    if !scaled_note.is_empty() {
        notes.push(scaled_note);
    }
    if unattributed > 0 && measured > 0 {
        notes.push(format!(
            "Системный остаток: {} ток. (промпт минус видимые сообщения).",
            fmt_short(unattributed)
        ));
    }
    out.reconcile_note = notes.join(" ");
    out.compacted = all_messages
        .iter()
        .any(|m| as_str(m.get("type")) == "compaction");
    out
}

pub fn fmt_short(n: u64) -> String {
    if n >= 1_000_000 {
        let v = n as f64 / 1_000_000.0;
        if v >= 10.0 || (v - v.round()).abs() < 0.004 {
            format!("{}M", v.round() as u64)
        } else if v < 2.0 {
            let s = format!("{:.2}", v);
            s.trim_end_matches('0').trim_end_matches('.').to_string() + "M"
        } else {
            format!("{:.1}M", v)
        }
    } else if n >= 10_000 {
        format!("{}k", (n as f64 / 1000.0).round() as u64)
    } else if n >= 1000 {
        format!("{:.1}k", n as f64 / 1000.0)
    } else {
        format!("{}", n)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn rounded_categories_match_tiny_prompts() {
        let messages = vec![
            json!({"type":"user", "text":"Пример пользовательского вопроса"}),
            json!({"type":"system", "text":"Правила проекта"}),
            json!({"type":"assistant", "tokens":{"input":1},
                "content":[{"type":"reasoning", "text":"Анализ сообщения"}]}),
        ];
        let d = compute(&Value::Null, &messages, &messages, Some(8192), None);
        assert_eq!(d.measured,1);
        assert_eq!(d.buckets.iter().map(|b|b.tokens).sum::<u64>(), d.measured);
        assert!(!d.limit_is_estimate && d.compaction_trigger.is_none());
    }

    #[test]
    fn cache_totals_do_not_mix_recent_and_last_request() {
        let messages = vec![
            json!({"type":"assistant","tokens":{"input":10,"cache":{"read":13,"write":3}}}),
            json!({"type":"assistant","tokens":{"input":25,"cache":{"read":45,"write":4}}}),
        ];
        let d = compute(&Value::Null, &messages,&messages,None,None);
        assert_eq!((d.cache_in,d.cache_read,d.cache_write),(35,58,7));
        assert_eq!(d.measured,74);
        assert!((d.sess_cache_pct - 58.).abs() < 1e-6);
        assert!(d.limit_is_estimate);
    }
}
