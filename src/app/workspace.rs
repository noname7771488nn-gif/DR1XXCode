use super::*;
use egui::{pos2, vec2, Rect};
use std::collections::HashMap;

#[cfg(windows)]
pub(super) fn reduced_motion() -> bool {
    #[link(name = "user32")]
    extern "system" {
        fn SystemParametersInfoW(action: u32, arg: u32, value: *mut i32, flags: u32) -> i32;
    }
    let mut enabled = 1;
    // SPI_GETCLIENTAREAANIMATION writes a BOOL to the supplied storage.
    let ok = unsafe { SystemParametersInfoW(0x1042, 0, &mut enabled, 0) };
    ok != 0 && enabled == 0
}

#[cfg(not(windows))]
pub(super) fn reduced_motion() -> bool {
    false
}

/// Serializable attachment inside a persisted draft.
#[derive(Default, Clone, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub(super) struct SavedAttachment {
    pub name: String,
    pub mime: String,
    pub data_url: String,
    pub size_bytes: usize,
}

/// Composer draft (text + attachments) for one chat, or the launch screen ("").
#[derive(Default, Clone, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub(super) struct Draft {
    pub text: String,
    pub files: Vec<SavedAttachment>,
}

/// Total inline attachment payload kept in `drafts.json` per chat (6 MB).
const DRAFT_ATTACHMENT_BUDGET: usize = 6_000_000;

fn trim_draft_files(files: Vec<SavedAttachment>) -> Vec<SavedAttachment> {
    let mut out = Vec::new();
    let mut total = 0usize;
    for f in files {
        let len = f.data_url.len();
        if total + len > DRAFT_ATTACHMENT_BUDGET {
            continue;
        }
        total += len;
        out.push(f);
    }
    out
}

#[derive(Default, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub(super) struct Workspace {
    pub(super) tabs: bool,
    pub(super) hide_reasoning: bool,
    by_project: bool,
    pins: HashSet<String>,
    #[serde(skip)]
    pub(super) focus: bool,
    #[serde(skip)]
    pub(super) settings: bool,
    #[serde(skip)]
    drafts: HashMap<String, Draft>,
    #[serde(skip)]
    skill_search: String,
    #[serde(skip)]
    pub(super) ripple: Option<(Instant, egui::Pos2)>,
    #[serde(skip)]
    pub(super) departure: Option<(Instant, Rect)>,
    #[serde(skip)]
    pub(super) orbit: Option<Rect>,
    #[serde(skip)]
    pub(super) preview: Option<(usize, Instant)>,
    #[serde(skip)]
    pub(super) previous_anchor: Option<(egui::Pos2, f32)>,
    #[serde(skip)]
    pub(super) reduced_motion: bool,
    #[serde(skip)]
    pub(super) toolbar: Option<Rect>,
}

impl Workspace {
    pub(super) fn load() -> Self {
        std::fs::read(app_data_dir().join("workspace.json"))
            .ok()
            .and_then(|v| serde_json::from_slice(&v).ok())
            .unwrap_or_default()
    }

    pub(super) fn save(&self) {
        let dir = app_data_dir();
        if let Ok(data) = serde_json::to_vec_pretty(self) {
            let _ = std::fs::create_dir_all(&dir);
            let _ = std::fs::write(dir.join("workspace.json"), data);
        }
    }

    /// Pop a stored draft by key (used to restore the launch-screen draft).
    pub(super) fn take_draft(&mut self, key: &str) -> Draft {
        self.drafts.remove(key).unwrap_or_default()
    }

    /// Restore persisted composer drafts from `drafts.json` (next to workspace.json).
    pub(super) fn load_persisted_drafts(&mut self) {
        if let Ok(raw) = std::fs::read(app_data_dir().join("drafts.json")) {
            if let Ok(map) = serde_json::from_slice::<HashMap<String, Draft>>(&raw) {
                self.drafts = map;
            }
        }
    }

    /// Persist the draft map plus the currently active composer draft under
    /// `active_key` ("" for the launch screen). Large attachments beyond the
    /// budget are skipped so autosave stays fast; text is always saved.
    /// Forget every chat-scoped preference: pinned chats and all drafts.
    pub(super) fn clear_all_chats(&mut self) {
        self.drafts.clear();
        self.pins.clear();
        self.save();
        let dir = app_data_dir();
        let _ = std::fs::remove_file(dir.join("drafts.json"));
        let _ = std::fs::remove_file(dir.join("drafts.json.tmp"));
    }

    pub(super) fn save_drafts(&self, active_key: &str, active: Option<Draft>) {
        let mut map = self.drafts.clone();
        map.remove(active_key);
        if let Some(mut d) = active {
            if !d.text.is_empty() || !d.files.is_empty() {
                d.files = trim_draft_files(d.files);
                map.insert(active_key.to_string(), d);
            }
        }
        for d in map.values_mut() {
            if d.files.len() > 0 {
                d.files = trim_draft_files(std::mem::take(&mut d.files));
            }
        }
        map.retain(|_, d| !d.text.is_empty() || !d.files.is_empty());
        let dir = app_data_dir();
        if let Ok(data) = serde_json::to_vec(&map) {
            let _ = std::fs::create_dir_all(&dir);
            let tmp = dir.join("drafts.json.tmp");
            if std::fs::write(&tmp, &data).is_ok() {
                let _ = std::fs::rename(&tmp, dir.join("drafts.json"));
            }
        }
    }
}

pub(super) fn line(p: &egui::Painter, r: Rect, label: &str, font: FontId, color: Color32) {
    if r.width() < 4.0 {
        return;
    }
    let mut job = egui::text::LayoutJob::simple_singleline(label.to_owned(), font, color);
    job.wrap = egui::text::TextWrapping::truncate_at_width(r.width());
    let g = p.layout_job(job);
    p.galley(pos2(r.left(), r.center().y - g.size().y * 0.5), g, color);
}

fn button(ui: &mut egui::Ui, c: egui::Pos2, icon: Icon, tip: &str, active: bool) -> bool {
    let r = Rect::from_center_size(c, vec2(32., 32.));
    let resp = ui.interact(r, ui.id().with(tip), Sense::click());
    if active || resp.hovered() || resp.has_focus() {
        ui.painter()
            .rect_filled(r, 8, if active { tab_active_bg() } else { hover_overlay() });
    }
    paint_icon(
        ui.painter(),
        c,
        icon,
        if active {
            accent()
        } else if resp.hovered() {
            text_strong()
        } else {
            text_faint()
        },
    );
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(tip)
        .clicked()
}

pub(super) fn toolbar_search(ui: &mut egui::Ui, bar: Rect) -> bool {
    button(
        ui,
        bar.left_center() + vec2(24., 0.),
        Icon::Search,
        "Поиск · Ctrl+K",
        false,
    )
}

pub(super) fn toolbar_focus(ui: &mut egui::Ui, bar: Rect) -> bool {
    button(
        ui,
        bar.right_center() - vec2(162., 0.),
        Icon::Focus,
        "Режим концентрации · F11",
        false,
    )
}

fn time_group(ms: u64, today: chrono::NaiveDate) -> &'static str {
    let Some(date) = chrono::DateTime::from_timestamp_millis(ms as i64) else {
        return "Ранее";
    };
    match (today - date.with_timezone(&chrono::Local).date_naive()).num_days() {
        ..=0 => "Сегодня",
        1 => "Вчера",
        2..=6 => "Последние 7 дней",
        _ => "Ранее",
    }
}

impl App {
    pub(super) fn motion_enabled(&self) -> bool {
        self.prefs.motion && !self.work.reduced_motion
    }
    pub(super) fn render_agents_page(&mut self, ui: &mut egui::Ui) {
        self.directory_page(ui, false);
    }

    pub(super) fn render_skills_page(&mut self, ui: &mut egui::Ui) {
        self.directory_page(ui, true);
    }

    fn directory_page(&mut self, ui: &mut egui::Ui, skills: bool) {
        let mut prompt = None;
        let mut open = None;
        let mut start = false;
        egui::ScrollArea::vertical()
            .id_salt(("directory", skills))
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let width = (ui.available_width() - 64.).min(860.);
                let inset = (ui.available_width() - width) * 0.5;
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.;
                    ui.add_space(inset);
                    ui.vertical(|ui| {
                        ui.set_width(width);
                        ui.spacing_mut().item_spacing.y = 4.;
                        ui.add_space(28.);
                        if skills {
                            nav_page_header(
                                ui,
                                width,
                                "Навыки",
                                "Выберите шаблон, чтобы добавить его в начало сообщения",
                            );
                            egui::Frame::NONE
                                .fill(card())
                                .stroke(Stroke::new(1., border()))
                                .corner_radius(10)
                                .inner_margin(egui::Margin::symmetric(12, 8))
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        let (r, _) = ui.allocate_exact_size(vec2(24., 24.), Sense::hover());
                                        paint_icon(ui.painter(), r.center(), Icon::Search, text_faint());
                                        ui.add(
                                            egui::TextEdit::singleline(&mut self.work.skill_search)
                                                .hint_text("Поиск шаблонов")
                                                .frame(egui::Frame::NONE)
                                                .desired_width(width - 56.),
                                        );
                                    });
                                });
                            ui.add_space(16.);
                            let query = self.work.skill_search.trim().to_lowercase();
                            let mut shown = 0;
                            for (i, (title, desc, body)) in SUGGESTIONS.iter().enumerate() {
                                if !format!("{title} {desc} {body}").to_lowercase().contains(&query) {
                                    continue;
                                }
                                shown += 1;
                                if entry(ui, width, suggestion_icon(i), title, desc, "Вставить") {
                                    prompt = Some(*body);
                                }
                            }
                            if shown == 0 {
                                ui.label(RichText::new("Шаблонов с таким названием нет").color(text_faint()));
                            }
                        } else {
                            nav_page_header(
                                ui,
                                width,
                                "Агенты",
                                "Начните задачу или вернитесь к недавней работе",
                            );
                            let (r, _) = ui.allocate_exact_size(vec2(width, 112.), Sense::hover());
                            let p = ui.painter();
                            p.hline(r.x_range(), r.bottom(), Stroke::new(1., border()));
                            let mark = r.left_center() + vec2(20., 0.);
                            paint_icon(p, mark, Icon::Bot, text_muted());
                            p.text(
                                mark + vec2(24., -12.),
                                Align2::LEFT_CENTER,
                                "Build",
                                font_semibold(15.),
                                text_strong(),
                            );
                            p.text(
                                mark + vec2(24., 12.),
                                Align2::LEFT_CENTER,
                                "Правки кода, запуск команд и проверка результата",
                                FontId::proportional(12.5),
                                text_muted(),
                            );
                            let b = Rect::from_center_size(r.right_center() - vec2(84., 0.), vec2(120., 36.));
                            let resp = ui.interact(b, ui.id().with("start_build"), Sense::click());
                            p.rect_filled(
                                b,
                                8,
                                if resp.hovered() {
                                    mix(text_strong(), accent(), 0.25)
                                } else {
                                    text_strong()
                                },
                            );
                            p.text(
                                b.center(),
                                Align2::CENTER_CENTER,
                                "Новый чат",
                                font_semibold(12.5),
                                bg(),
                            );
                            start = resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked();
                            ui.add_space(24.);
                            ui.label(RichText::new("Последние задачи").color(text_faint()).size(12.));
                            ui.add_space(8.);
                            if self.sessions.is_empty() {
                                ui.label(
                                    RichText::new("Здесь появятся ваши диалоги с агентом").color(text_muted()),
                                );
                            }
                            for s in self.sessions.iter().take(8) {
                                let project = s
                                    .directory
                                    .trim_end_matches(['/', '\\'])
                                    .rsplit(['/', '\\'])
                                    .next()
                                    .unwrap_or_default();
                                let date = fmt_session_date(s.updated).unwrap_or_default();
                                let status = if self.busy && self.current_sid.as_deref() == Some(&s.id) {
                                    "В работе"
                                } else {
                                    match s.outcome.as_str() {
                                        "failed" => "Ошибка",
                                        "succeeded" => "Завершено",
                                        _ => "Открыть",
                                    }
                                };
                                if entry(
                                    ui,
                                    width,
                                    Icon::Chat,
                                    &s.title,
                                    &format!("{project}   {date}"),
                                    status,
                                ) {
                                    open = Some(s.id.clone());
                                }
                            }
                        }
                        ui.add_space(24.);
                    });
                });
            });
        if let Some(text) = prompt {
            self.go_page(NavPage::Home);
            self.input.insert_str(0, text);
            self.focus_composer = true;
        }
        if let Some(sid) = open {
            self.go_page(NavPage::Home);
            self.send(Cmd::SelectSession(sid));
        }
        if start {
            self.new_chat();
        }
    }

    pub(super) fn swap_draft(&mut self, next: &str, created: bool) {
        // Empty key is the launch screen, before the engine allocates an ID.
        let previous = self.current_sid.clone().unwrap_or_default();
        if next == previous {
            return;
        }
        if !self.input.is_empty() || !self.attachments.is_empty() {
            let files = saved_attachments(&self.attachments);
            let text = std::mem::take(&mut self.input);
            self.attachments.clear();
            self.work.drafts.insert(previous, Draft { text, files });
        }
        let target = if created { "" } else { next };
        let draft = self.work.drafts.remove(target).unwrap_or_default();
        self.input = draft.text;
        self.attachments = draft
            .files
            .iter()
            .map(|f| self.attachment_from_saved(f))
            .collect();
        self.persist_drafts();
    }

    pub(super) fn settings(&mut self) {
        self.toggle_palette();
        self.work.settings = self.palette_open;
    }

    pub(super) fn render_nav_sidebar(&mut self, ui: &mut egui::Ui) {
        if self.work.focus {
            return;
        }
        let w = self.nav_width();
        let wide = w > 152.;
        let surface = page_bg();
        egui::Panel::left("lumina_navigation")
            .exact_size(w)
            .resizable(false)
            .show_separator_line(false)
            .frame(egui::Frame::NONE.fill(surface))
            .show(ui, |ui| {
                let a = ui.max_rect();
                let p = ui.painter().clone();
                let at = |x, y| a.min + vec2(x, y);
                let row = |y| Rect::from_min_size(at(12., y), vec2(w - 24., 32.));
                if wide {
                    let brand = Rect::from_min_max(at(12., 12.), at(w - 48., 48.));
                    let back = ui.interact(brand, ui.id().with("home"), Sense::click());
                    p.image(
                        self.brand_marks[is_light() as usize].id(),
                        Rect::from_center_size(at(28., 30.), vec2(29., 29.)),
                        Rect::from_min_max(pos2(0., 0.), pos2(1., 1.)),
                        Color32::WHITE,
                    );
                    line(
                        &p,
                        Rect::from_min_max(at(46., 12.), at(w - 44., 48.)),
                        "DR1XXCode",
                        font_semibold(14.),
                        text_strong(),
                    );
                    if back
                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                        .on_hover_text("Вернуться в чат")
                        .clicked()
                    {
                        self.go_page(NavPage::Home);
                        self.focus_composer = true;
                    }
                }
                if button(
                    ui,
                    at(if wide { w - 28. } else { 28. }, 30.),
                    Icon::PanelLeft,
                    if wide {
                        "Свернуть панель"
                    } else {
                        "Развернуть панель"
                    },
                    false,
                ) {
                    self.nav_open = !self.nav_open;
                    self.play_sfx(crate::sound::Sfx::Toggle);
                }
                let pages = [
                    (Icon::Plus, "Новый чат", None),
                    (Icon::Search, "Поиск", None),
                    (Icon::Bot, "Агенты", Some(NavPage::Agents)),
                    (Icon::Chart, "Статистика", Some(NavPage::Usage)),
                    (Icon::Library, "Навыки", Some(NavPage::Skills)),
                    (Icon::Monitor, "Рабочий стол", Some(NavPage::Desktop)),
                ];
                for (i, (icon, title, page)) in pages.into_iter().enumerate() {
                    let r = row(56. + i as f32 * 36.);
                    let resp = ui.interact(r, ui.id().with(("nav", i)), Sense::click());
                    let on = Some(self.nav_page) == page
                        || (i == 0 && self.nav_page == NavPage::Home && self.turns.is_empty() && !self.busy);
                    let k = if self.motion_enabled() {
                        ui.ctx()
                            .animate_bool_with_time(resp.id, resp.hovered() || resp.has_focus(), 0.12)
                    } else {
                        resp.hovered() as u8 as f32
                    };
                    if on || k > 0. {
                        let base = if on { mix(surface, bg(), 0.8) } else { surface };
                        p.rect_filled(r, 7, mix(base, text_strong(), 0.055 * k));
                    }
                    let ink = if on || i == 0 {
                        text_strong()
                    } else {
                        mix(text_muted(), text_strong(), k)
                    };
                    paint_icon(&p, at(28., r.center().y - a.top()), icon, ink);
                    if wide {
                        p.text(
                            pos2(a.left() + 46., r.center().y),
                            Align2::LEFT_CENTER,
                            title,
                            if i == 0 {
                                font_semibold(13.)
                            } else {
                                FontId::proportional(13.)
                            },
                            ink,
                        );
                        if i <= 1 && w > 200. && (i == 1 || resp.hovered()) {
                            let key =
                                Rect::from_center_size(pos2(r.right() - 30., r.center().y), vec2(44., 20.));
                            p.text(
                                key.center(),
                                Align2::CENTER_CENTER,
                                if i == 0 { "Ctrl N" } else { "Ctrl K" },
                                FontId::proportional(11.),
                                text_faint(),
                            );
                        }
                    }
                    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
                    let resp = if wide { resp } else { resp.on_hover_text(title) };
                    if resp.clicked() {
                        match page {
                            Some(page) => self.go_page(page),
                            None if i == 0 => self.new_chat(),
                            _ => self.toggle_palette(),
                        }
                    }
                }
                let foot = a.bottom() - 64.;
                let has_update = self.update_latest.is_some();
                let end = foot - if has_update { 44. } else { 8. };
                if wide {
                    p.text(
                        at(20., 300.),
                        Align2::LEFT_CENTER,
                        if self.work.by_project {
                            "Проекты"
                        } else {
                            "Чаты"
                        },
                        FontId::proportional(12.),
                        text_faint(),
                    );
                    if button(
                        ui,
                        at(w - 60., 300.),
                        Icon::Grid,
                        if self.work.by_project {
                            "Группировать по дате"
                        } else {
                            "Группировать по проектам"
                        },
                        self.work.by_project,
                    ) {
                        self.work.by_project = !self.work.by_project;
                        self.work.save();
                    }
                    if button(ui, at(w - 28., 300.), Icon::Clock, "Все чаты", self.sidebar_open) {
                        self.sidebar_open = !self.sidebar_open;
                        self.send_refresh();
                    }
                    let list = Rect::from_min_max(at(12., 320.), pos2(a.right() - 12., end));
                    ui.scope_builder(egui::UiBuilder::new().max_rect(list), |ui| {
                        ui.set_clip_rect(list);
                        ui.spacing_mut().item_spacing.y = 2.;
                        self.history(ui, list.width());
                    });
                } else if button(ui, at(28., 300.), Icon::Clock, "Все чаты", false) {
                    self.sidebar_open = true;
                }
                if has_update {
                    let r = row(foot - a.top() - 40.);
                    let resp = ui.interact(r, ui.id().with("new_version"), Sense::click());
                    paint_icon(&p, pos2(a.left() + 28., r.center().y), Icon::Download, accent());
                    if wide {
                        p.text(
                            pos2(a.left() + 48., r.center().y),
                            Align2::LEFT_CENTER,
                            self.update_downloading
                                .map(|pct| format!("Загрузка · {pct}%"))
                                .unwrap_or_else(|| "Обновить".into()),
                            FontId::proportional(12.),
                            accent(),
                        );
                    }
                    if resp.on_hover_text("Обновить DR1XXCode").clicked() && self.update_downloading.is_none()
                    {
                        self.start_update_download();
                    }
                }
                p.hline(a.left() + 12. ..=a.right() - 12., foot, Stroke::new(1., border()));
                let cy = foot + 32.;
                if wide {
                    let name = os_profile_name();
                    let av = pos2(a.left() + 30., cy);
                    p.circle_filled(av, 15., mix(surface, text_strong(), 0.09));
                    p.text(
                        av,
                        Align2::CENTER_CENTER,
                        profile_initials(&name),
                        font_semibold(11.),
                        text_muted(),
                    );
                    let dot = av + vec2(11., 10.);
                    p.circle_filled(dot, 5., surface);
                    p.circle_filled(dot, 3., if self.engine_ok { success() } else { warning() });
                    let r = Rect::from_min_max(pos2(a.left() + 54., cy - 18.), pos2(a.right() - 84., cy));
                    line(&p, r, &name, font_semibold(12.), text_strong());
                    let total = self
                        .stats
                        .as_ref()
                        .map(|s| format!("{} ток.", fmt_tokens_total(s.total())))
                        .unwrap_or_else(|| "Профиль".into());
                    line(
                        &p,
                        r.translate(vec2(0., 18.)),
                        &total,
                        FontId::proportional(11.),
                        text_faint(),
                    );
                    let tip = self
                        .stats
                        .as_ref()
                        .map(stats_breakdown_tip)
                        .unwrap_or_else(|| self.engine_text.clone());
                    if ui
                        .interact(
                            Rect::from_min_max(pos2(a.left() + 12., cy - 22.), pos2(a.right() - 84., cy + 22.)),
                            ui.id().with("usage"),
                            Sense::click(),
                        )
                        .on_hover_text(tip)
                        .clicked()
                    {
                        self.go_page(NavPage::Usage);
                    }
                    if button(ui, pos2(a.right() - 64., cy), Icon::Palette, "Оформление", false) {
                        self.appearance_open = true;
                    }
                }
                if button(
                    ui,
                    pos2(a.right() - 28., cy),
                    Icon::Settings,
                    "Настройки · Ctrl+,",
                    false,
                ) {
                    self.settings();
                }
            });
    }

    pub(super) fn nav_width(&self) -> f32 {
        if self.work.focus {
            0.
        } else {
            56. + 184. * ease_in_out_cubic(self.nav_anim)
        }
    }

    fn history(&mut self, ui: &mut egui::Ui, width: f32) {
        let today = chrono::Local::now().date_naive();
        let mut groups: Vec<(&str, Vec<&SessionItem>)> = vec![("Закреплённые", Vec::new())];
        for s in &self.sessions {
            if self.work.pins.contains(&s.id) {
                groups[0].1.push(s);
                continue;
            }
            let title = if self.work.by_project {
                s.directory.as_str()
            } else {
                time_group(s.updated, today)
            };
            if let Some(group) = groups[1..].iter_mut().find(|g| g.0 == title) {
                group.1.push(s);
            } else {
                groups.push((title, vec![s]));
            }
        }
        let mut pin = None;
        let mut select = None;
        egui::ScrollArea::vertical()
            .id_salt(("history", self.work.by_project))
            .auto_shrink([false, false])
            .show(ui, |ui| {
                if self.sessions.is_empty() {
                    ui.add_space(8.);
                    ui.horizontal(|ui| {
                        ui.add_space(4.);
                        ui.label(
                            RichText::new(if self.sessions_loaded {
                                "Пока пусто"
                            } else {
                                "Загрузка…"
                            })
                            .size(12.)
                            .color(text_faint()),
                        );
                    });
                }
                for (i, (name, items)) in groups.into_iter().enumerate() {
                    if items.is_empty() {
                        continue;
                    }
                    let name = name
                        .trim_end_matches(['/', '\\'])
                        .rsplit(['/', '\\'])
                        .next()
                        .filter(|v| !v.is_empty())
                        .unwrap_or("Без проекта");
                    let (r, _) = ui.allocate_exact_size(vec2(width, 26.), Sense::hover());
                    if ui.is_rect_visible(r) {
                        line(
                            ui.painter(),
                            r.shrink2(vec2(10., 0.)),
                            name,
                            FontId::proportional(11.),
                            if i == 0 { accent() } else { meta_gray() },
                        );
                    }
                    for s in items {
                        let (r, _) = ui.allocate_exact_size(vec2(width, 32.), Sense::hover());
                        if !ui.is_rect_visible(r) {
                            continue;
                        }
                        let active =
                            self.current_sid.as_deref() == Some(&s.id) && self.nav_page == NavPage::Home;
                        let running = self.busy && self.current_sid.as_deref() == Some(&s.id);
                        let resp = ui.interact(r, ui.scope_id().with(&s.id), Sense::click());
                        let hover = ui.rect_contains_pointer(r) || resp.has_focus();
                        let p = ui.painter();
                        if active || hover {
                            p.rect_filled(
                                r,
                                8,
                                if active {
                                    mix(page_bg(), text_strong(), if is_light() { 0.055 } else { 0.085 })
                                } else {
                                    hover_overlay()
                                },
                            );
                        }
                        let title = if s.title.trim().is_empty() {
                            "Без названия"
                        } else {
                            s.title.trim()
                        };
                        let x = r.left() + 10.;
                        let draft = self.work.drafts.contains_key(&s.id);
                        if running {
                            p.circle_filled(pos2(x + 3., r.center().y), 3., accent());
                        } else if draft {
                            paint_icon(p, pos2(x + 6., r.center().y), Icon::Edit, text_faint());
                        }
                        let mut text = r;
                        text.min.x = x + if running {
                            12.
                        } else if draft {
                            22.
                        } else {
                            0.
                        };
                        text.max.x -= if hover || i == 0 { 36. } else { 12. };
                        line(
                            p,
                            text,
                            title,
                            FontId::proportional(12.5),
                            if active || hover {
                                text_strong()
                            } else {
                                text_muted()
                            },
                        );
                        if resp.secondary_clicked() {
                            pin = Some(s.id.clone());
                        }
                        if resp
                            .on_hover_cursor(egui::CursorIcon::PointingHand)
                            .on_hover_text(format!(
                                "{}{}\n{}",
                                if draft { "Черновик · " } else { "" },
                                title,
                                s.directory
                            ))
                            .clicked()
                        {
                            select = Some(s.id.clone());
                        }
                        if hover || i == 0 {
                            let c = pos2(r.right() - 18., r.center().y);
                            paint_icon(p, c, Icon::Star, if i == 0 { accent() } else { text_faint() });
                            if ui
                                .interact(
                                    Rect::from_center_size(c, vec2(28., 28.)),
                                    ui.id().with(("pin", &s.id)),
                                    Sense::click(),
                                )
                                .on_hover_text(if i == 0 {
                                    "Открепить"
                                } else {
                                    "Закрепить"
                                })
                                .clicked()
                            {
                                pin = Some(s.id.clone());
                            }
                        }
                    }
                    ui.add_space(6.);
                }
            });
        if let Some(id) = pin {
            if !self.work.pins.remove(&id) {
                self.work.pins.insert(id);
            }
            self.work.save();
        }
        if let Some(id) = select {
            self.go_page(NavPage::Home);
            self.send(Cmd::SelectSession(id));
        }
    }

    pub(super) fn title_bar(&mut self, ui: &mut egui::Ui, bar: Rect) {
        let p = ui.painter().clone();
        let cy = bar.center().y;
        let x = bar.right() - 138.;
        if button(
            ui,
            pos2(x - 24., cy),
            Icon::Focus,
            "Режим концентрации · F11",
            self.work.focus,
        ) {
            self.toggle_focus();
        }
        let home = self.nav_page == NavPage::Home;
        let mut end = x - 48.;
        if home && !self.work.focus && (self.current_sid.is_some() || self.context_open) {
            let ring = Rect::from_center_size(pos2(x - 88., cy), vec2(72., 30.));
            self.context_ring(ui, ring);
            end = ring.left() - 12.;
        }
        let mut start = bar.left() + if self.dock_star(bar.width()) { 54. } else { 20. };
        if self.work.focus {
            if button(ui, pos2(start, cy), Icon::Search, "Поиск · Ctrl+K", false) {
                self.toggle_palette();
            }
            start += 28.;
        }
        if home && self.current_sid.is_some() {
            let project = self.project_label();
            if !project.is_empty() && project != "DR1XXCode" {
                let w = p
                    .layout_no_wrap(project.clone(), FontId::proportional(12.5), text_faint())
                    .size()
                    .x
                    .min(180.);
                let r = Rect::from_min_size(pos2(start, cy - 16.), vec2(w, 32.));
                line(&p, r, &project, FontId::proportional(12.5), text_faint());
                if ui
                    .interact(r, ui.id().with("projects"), Sense::click())
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .on_hover_text(format!("{} · Чаты и проекты", project))
                    .clicked()
                {
                    self.sidebar_open = true;
                }
                p.text(
                    pos2(r.right() + 14., cy),
                    Align2::CENTER_CENTER,
                    "/",
                    FontId::proportional(13.),
                    meta_gray(),
                );
                start += w + 28.;
            }
            let title = self.current_title();
            let w = (p
                .layout_no_wrap(title.clone(), font_semibold(13.), text_strong())
                .size()
                .x
                .ceil()
                + 2.)
                .min((end - start).max(12.));
            let r = Rect::from_min_size(pos2(start, cy - 16.), vec2(w, 32.));
            line(&p, r, &title, font_semibold(13.), text_strong());
            if let Some(sid) = &self.current_sid {
                if ui
                    .interact(r, ui.id().with("copy_sid"), Sense::click())
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .on_hover_text(format!("{title}\nСкопировать ID чата"))
                    .clicked()
                {
                    ui.ctx().copy_text(sid.clone());
                    self.show_toast("ID чата скопирован".into());
                }
            }
        } else if !home {
            let r = Rect::from_min_size(pos2(start - 8., cy - 16.), vec2(112., 32.));
            let back = ui.interact(r, ui.id().with("back_chat"), Sense::click());
            let ink = if back.hovered() {
                text_strong()
            } else {
                text_muted()
            };
            paint_icon(&p, pos2(start + 4., cy), Icon::Back, ink);
            p.text(
                pos2(start + 20., cy),
                Align2::LEFT_CENTER,
                "К чату",
                FontId::proportional(13.),
                ink,
            );
            if back.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                self.go_page(NavPage::Home);
                self.focus_composer = true;
            }
        }
    }

    pub(super) fn toggle_focus(&mut self) {
        self.work.focus = !self.work.focus;
        if self.work.focus {
            self.go_page(NavPage::Home);
        }
        self.focus_composer = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn local_history_buckets() {
        let today = chrono::Local::now().date_naive();
        for (n, expected) in [
            (0, "Сегодня"),
            (1, "Вчера"),
            (2, "Последние 7 дней"),
            (6, "Последние 7 дней"),
            (7, "Ранее"),
        ] {
            let day = today - chrono::Duration::days(n);
            let stamp = day
                .and_hms_opt(12, 0, 0)
                .unwrap()
                .and_local_timezone(chrono::Local)
                .unwrap()
                .timestamp_millis() as u64;
            assert_eq!(time_group(stamp, today), expected);
        }
    }
    #[test]
    fn persist_choices_but_never_drafts() {
        let mut w = Workspace::default();
        w.pins.insert("chat".into());
        w.tabs = true;
        w.drafts.insert(
            "draft".into(),
            Draft {
                text: "private".into(),
                files: Vec::new(),
            },
        );
        let text = serde_json::to_string(&w).unwrap();
        assert!(!text.contains("private"));
        let v: Workspace = serde_json::from_str(&text).unwrap();
        assert!(v.pins.contains("chat") && v.tabs && v.drafts.is_empty());
    }
}

fn entry(ui: &mut egui::Ui, width: f32, icon: Icon, title: &str, desc: &str, action: &str) -> bool {
    let (r, resp) = ui.allocate_exact_size(vec2(width, 64.), Sense::click());
    let p = ui.painter();
    let active = resp.hovered() || resp.has_focus();
    if active {
        p.rect_filled(r, 10, card());
    }
    p.hline(r.x_range(), r.bottom(), Stroke::new(1., border()));
    paint_icon(
        p,
        r.left_center() + vec2(20., 0.),
        icon,
        if active { accent() } else { text_faint() },
    );
    let label = Rect::from_min_size(r.min + vec2(44., 12.), vec2(width - 176., 20.));
    line(p, label, title, FontId::proportional(14.), text_strong());
    line(
        p,
        label.translate(vec2(0., 20.)),
        desc,
        FontId::proportional(12.),
        text_faint(),
    );
    p.text(
        r.right_center() - vec2(16., 0.),
        Align2::RIGHT_CENTER,
        action,
        FontId::proportional(12.),
        if active { accent() } else { text_faint() },
    );
    resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}
