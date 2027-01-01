use super::*;
use egui::{pos2, vec2};

pub(super) fn activity(
    ui: &mut egui::Ui,
    width: f32,
    tools: &[ToolView],
    open: bool,
    live: bool,
    now_ms: f64,
) -> bool {
    let (parts, errors) = tools_summary_parts(tools);
    // Running tools of the live turn count up to `now_ms`; finished tools use
    // their real completed-created span. Cap at 24h (long autonomous runs).
    let ms: f64 = tools
        .iter()
        .map(|t| {
            if t.created <= 0. {
                return 0.;
            }
            let end = if t.completed > t.created {
                t.completed
            } else if live && matches!(t.status.as_str(), "running" | "pending") {
                now_ms
            } else {
                0.
            };
            if end > t.created && end - t.created < 86_400_000. {
                end - t.created
            } else {
                0.
            }
        })
        .sum();
    let details = parts
        .iter()
        .map(|(verb, count)| format!("{verb} {count}"))
        .collect::<Vec<_>>()
        .join("\n");
    let running = tools
        .iter()
        .any(|t| matches!(t.status.as_str(), "running" | "pending"));
    let mut title = plural_ru(tools.len(), "действие", "действия", "действий");
    if errors > 0 {
        title.push_str(&format!(" · ошибок: {errors}"));
    }
    let (r, resp) = ui.allocate_exact_size(vec2(width, 32.), Sense::click());
    let p = ui.painter();
    if resp.hovered() {
        p.rect_filled(r, 7, hover_overlay());
    }
    let c = r.left_center() + vec2(12., 0.);
    if errors > 0 {
        paint_icon(p, c, Icon::Info, danger());
    } else if running {
        p.circle_filled(c, 3., accent());
    } else {
        paint_check(p, c, success());
    }
    p.text(
        c + vec2(16., 0.),
        Align2::LEFT_CENTER,
        title,
        FontId::proportional(12.5),
        if open { text_strong() } else { text_muted() },
    );
    if ms > 0. && width > 280. {
        p.text(
            r.right_center() - vec2(36., 0.),
            Align2::RIGHT_CENTER,
            fmt_duration_ms(ms),
            FontId::monospace(12.),
            text_faint(),
        );
    }
    let end = if open { vec2(0., -2.) } else { vec2(0., 2.) };
    let c = r.right_center() - vec2(14., 0.);
    p.add(egui::Shape::line(
        vec![c - end - vec2(4., 0.), c + end, c - end + vec2(4., 0.)],
        Stroke::new(1.5, text_faint()),
    ));
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(details)
        .clicked()
}

// Lightweight highlighting for common code fences. Preserve all source bytes,
// including unknown syntax, for selection and the clipboard.
fn highlight(code: &str, lang: &str, width: f32) -> egui::text::LayoutJob {
    let mut job = egui::text::LayoutJob::default();
    job.wrap.max_width = width;
    let kw = if is_light() {
        Color32::from_rgb(91, 58, 163)
    } else {
        Color32::from_rgb(184, 183, 253)
    };
    let value = if is_light() {
        Color32::from_rgb(143, 79, 16)
    } else {
        warning()
    };
    let hash = matches!(
        lang,
        "py" | "python" | "sh" | "bash" | "yaml" | "toml" | "powershell"
    );
    let mut rest = code;
    while let Some(ch) = rest.chars().next() {
        let mut len = ch.len_utf8();
        let mut col = text_strong();
        if (hash && ch == '#') || rest.starts_with("//") {
            len = rest.find('\n').unwrap_or(rest.len());
            col = text_faint();
        } else if matches!(ch, '\'' | '"' | '`') {
            let mut escape = false;
            for c in rest[len..].chars() {
                if c == '\n' {
                    break;
                }
                len += c.len_utf8();
                if !escape && c == ch {
                    break;
                }
                escape = c == '\\' && !escape;
            }
            col = accent();
        } else if ch.is_alphanumeric() || ch == '_' {
            len = rest
                .find(|c: char| !c.is_alphanumeric() && c != '_')
                .unwrap_or(rest.len());
            col = match &rest[..len] {
                "fn" | "let" | "use" | "pub" | "mut" | "impl" | "enum" | "struct" | "if" | "else"
                | "return" | "for" | "while" | "in" | "match" | "const" | "async" | "await" | "import"
                | "from" | "def" | "class" | "function" | "export" | "local" | "end" | "then" | "var"
                | "new" | "try" | "catch" => kw,
                "true" | "false" | "None" | "null" | "nil" | "True" | "False" => value,
                _ if ch.is_ascii_digit() => value,
                _ => text_strong(),
            };
        } else if ch != '\n' {
            len = rest
                .find(|c: char| c.is_alphanumeric() || matches!(c, '\n' | '"' | '\'' | '`' | '/' | '#' | '_'))
                .unwrap_or(rest.len())
                .max(len);
        }
        let mut fmt = egui::TextFormat::simple(FontId::monospace(13.), col);
        fmt.line_height = Some(20.);
        job.append(&rest[..len], 0., fmt);
        rest = &rest[len..];
    }
    job
}

pub(super) fn code(ui: &mut egui::Ui, code: &str, lang: &str, width: f32) {
    let lang = lang.split_whitespace().next().unwrap_or("Код");
    let (r, _) = ui.allocate_exact_size(vec2(width, 28.), Sense::hover());
    let id = ui.id().with(("copy_code", ui.next_auto_id()));
    let resp = ui.interact(
        egui::Rect::from_min_size(pos2(r.right() - 112., r.top()), vec2(112., 28.)),
        id,
        Sense::click(),
    );
    if resp.clicked() {
        ui.ctx().copy_text(code.to_string());
        ui.data_mut(|d| d.insert_temp(id, Instant::now()));
    }
    let copied = ui
        .data(|d| d.get_temp::<Instant>(id))
        .is_some_and(|t| t.elapsed() < Duration::from_millis(1400));
    let p = ui.painter();
    let mut label = r;
    label.max.x -= 116.;
    workspace::line(p, label, lang, FontId::monospace(12.), text_faint());
    if copied {
        paint_check(p, r.right_center() - vec2(100., 0.), success());
    }
    p.text(
        r.right_center(),
        Align2::RIGHT_CENTER,
        if copied {
            "Скопировано"
        } else {
            "Копировать"
        },
        FontId::proportional(12.),
        if resp.hovered() || copied {
            accent()
        } else {
            text_muted()
        },
    );
    resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    p.hline(r.x_range(), r.bottom(), Stroke::new(1., border()));
    ui.add_space(8.);
    ui.add(egui::Label::new(highlight(code, lang, width)).selectable(true));
}

#[cfg(test)]
mod tests {
    #[test]
    fn source_survives_highlighting() {
        for src in [
            "",
            "let π = \"цитата\\\"\"; // текст\n\t42",
            "# ツ\nprint('👍')",
            "//",
            "1 / 3 #",
            "`\n'\n/",
        ] {
            assert_eq!(super::highlight(src, "py", 200.).text, src);
        }
    }
}
