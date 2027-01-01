//! The context inspector uses the same column widths in both tabs, including
//! when the transcript and the inspector share the minimum window width.
use super::*;
use egui::{pos2, vec2, Rect};

pub(super) fn percent(part: u64, total: u64) -> String {
    if total == 0 {
        return "—".into();
    }
    let pct = part as f64 * 100. / total as f64;
    if part == 0 {
        return "0%".into();
    }
    if pct < 0.1 {
        return "<0,1%".into();
    }
    if pct > 99.9 && part < total {
        return ">99,9%".into();
    }
    if pct < 100.5 && part > total {
        return ">100%".into();
    }
    if pct < 10. || (pct > 99. && pct < 100.) {
        return format!("{}%", fmt_dec_ru(pct, 1).trim_end_matches(",0"));
    }
    format!("{pct:.0}%")
}

fn amount(n: u64) -> String {
    if n >= 1_000_000 {
        fmt_short(n).replace('.', ",")
    } else {
        fmt_group(n)
    }
}

fn meter_ink(d: &ContextData) -> Color32 {
    if d.measured >= d.limit && d.limit > 0 {
        danger()
    } else if d.compaction_trigger.is_some_and(|t| d.measured >= t) {
        warning()
    } else {
        accent()
    }
}

pub(super) fn summary(ui: &mut egui::Ui, r: Rect, data: Option<&ContextData>, has_chat: bool) -> bool {
    let resp = ui.interact(
        r,
        ui.scope_id().with("usage_context"),
        if has_chat { Sense::click() } else { Sense::hover() },
    );
    let p = ui.painter();
    let body = r.shrink(16.);
    p.text(
        body.min,
        Align2::LEFT_TOP,
        "Контекст чата",
        font_semibold(13.),
        text_strong(),
    );
    if has_chat {
        if resp.hovered() || resp.has_focus() {
            p.rect_stroke(r, 14., Stroke::new(1., border_strong()), egui::StrokeKind::Inside);
        }
        paint_chevron_right(p, body.right_top() + vec2(-5., 8.), text_muted());
    }
    if let Some(d) = data {
        let label = format!(
            "{}{}",
            if d.limit_is_estimate || d.is_estimate_only {
                "≈ "
            } else {
                ""
            },
            percent(d.measured, d.limit)
        );
        p.text(
            body.min + vec2(0., 44.),
            Align2::LEFT_CENTER,
            label,
            FontId::proportional(23.),
            text_strong(),
        );
        p.text(
            body.right_top() + vec2(0., 44.),
            Align2::RIGHT_CENTER,
            format!("{} / {}", amount(d.measured), amount(d.limit)),
            FontId::proportional(12.),
            text_muted(),
        );
        let bar = Rect::from_min_size(body.min + vec2(0., 66.), vec2(body.width(), 6.));
        p.rect_filled(bar, 3., track());
        if d.measured > 0 {
            let size = (d.measured as f32 / d.limit.max(1) as f32 * bar.width()).clamp(1., bar.width());
            p.rect_filled(Rect::from_min_size(bar.min, vec2(size, 6.)), 3., meter_ink(d));
        }
        for (i, b) in d.buckets.iter().take(3).enumerate() {
            let row = Rect::from_min_size(
                body.min + vec2(0., 82. + i as f32 * 22.),
                vec2(body.width() - 76., 20.),
            );
            workspace::line(p, row, cat_meta(&b.id).0, FontId::proportional(12.), text_muted());
            p.text(
                pos2(body.right(), row.center().y),
                Align2::RIGHT_CENTER,
                amount(b.tokens),
                FontId::proportional(12.),
                text_muted(),
            );
        }
    } else {
        let text = if has_chat {
            "Открыть данные текущего чата"
        } else {
            "Выберите диалог в истории, чтобы увидеть расход контекста."
        };
        let g = p.layout(text.into(), FontId::proportional(13.), text_faint(), body.width());
        p.galley(body.min + vec2(0., 44.), g, text_faint());
    }
    has_chat
        && resp
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .on_hover_text("Открыть контекст")
            .clicked()
}

fn divider(ui: &mut egui::Ui) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.), Sense::hover());
    ui.painter()
        .hline(r.x_range(), r.center().y, Stroke::new(1., border()));
}

fn heading(ui: &mut egui::Ui, title: &str, right: &str) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 32.), Sense::hover());
    let p = ui.painter();
    p.text(
        r.left_center(),
        Align2::LEFT_CENTER,
        title,
        font_semibold(13.),
        text_strong(),
    );
    p.text(
        r.right_center(),
        Align2::RIGHT_CENTER,
        right,
        FontId::proportional(12.),
        text_faint(),
    );
}

fn pair(ui: &mut egui::Ui, label: &str, value: &str) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 26.), Sense::hover());
    let p = ui.painter();
    p.text(
        r.left_center(),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(12.),
        text_muted(),
    );
    p.text(
        r.right_center(),
        Align2::RIGHT_CENTER,
        value,
        FontId::proportional(12.),
        text_strong(),
    );
}

fn hint(ui: &mut egui::Ui, text: &str) {
    ui.label(RichText::new(text).size(12.).color(text_faint()));
}

fn action(ui: &mut egui::Ui, c: egui::Pos2, icon: Icon, label: &str, enabled: bool) -> bool {
    let r = Rect::from_center_size(c, vec2(32., 32.));
    let resp = ui.interact(
        r,
        ui.scope_id().with(label),
        if enabled { Sense::click() } else { Sense::hover() },
    );
    let active = enabled && (resp.hovered() || resp.has_focus());
    if active {
        ui.painter().rect_filled(r, 7., hover_overlay());
    }
    paint_icon(
        ui.painter(),
        c,
        icon,
        if active {
            text_strong()
        } else if enabled {
            text_muted()
        } else {
            text_faint()
        },
    );
    resp.on_hover_cursor(if enabled {
        egui::CursorIcon::PointingHand
    } else {
        egui::CursorIcon::Default
    })
    .on_hover_text(label)
    .clicked()
        && enabled
}

impl App {
    pub(super) fn refresh_inspector(&mut self) {
        if !self.context_loading && self.current_sid.is_some() {
            self.context_loading = true;
            self.context_failed = false;
            self.send(Cmd::LoadContext {
                sid: self.current_sid.clone(),
            });
        }
    }

    pub(super) fn render_context_drawer(&mut self, ui: &mut egui::Ui) {
        let w = ui.available_width();
        ui.spacing_mut().item_spacing.y = 0.;
        if let Some(t) = self.context_enter {
            let u = t.elapsed().as_secs_f32() / 0.14;
            if u < 1. && self.motion_enabled() {
                ui.set_opacity(0.45 + 0.55 * ease_out_cubic(u));
                ui.ctx().request_repaint();
            } else {
                self.context_enter = None;
            }
        }
        let (r, _) = ui.allocate_exact_size(vec2(w, 44.), Sense::hover());
        let p = ui.painter().clone();
        p.text(
            r.left_center(),
            Align2::LEFT_CENTER,
            "Контекст",
            font_semibold(16.),
            text_strong(),
        );
        if action(
            ui,
            r.right_center() - vec2(12., 0.),
            Icon::Close,
            "Закрыть · Esc",
            true,
        ) {
            self.toggle_context();
            return;
        }
        let refresh = r.right_center() - vec2(48., 0.);
        if self.context_loading && self.motion_enabled() {
            ui.put(
                Rect::from_center_size(refresh, vec2(16., 16.)),
                egui::Spinner::new().size(14.).color(text_muted()),
            );
        } else if action(
            ui,
            refresh,
            Icon::Refresh,
            "Обновить данные",
            self.current_sid.is_some() && !self.context_loading,
        ) {
            self.refresh_inspector();
        }
        let (tabs, _) = ui.allocate_exact_size(vec2(w, 36.), Sense::hover());
        p.hline(tabs.x_range(), tabs.bottom(), Stroke::new(1., border()));
        for (raw, label, x, width) in [(false, "Обзор", 0., 42.), (true, "Данные", 68., 52.)] {
            let r = Rect::from_min_size(tabs.min + vec2(x, 0.), vec2(width, 36.));
            let resp = ui.interact(r.expand2(vec2(6., 0.)), ui.scope_id().with(raw), Sense::click());
            let active = self.context_raw == raw;
            let ink = if active || resp.hovered() || resp.has_focus() {
                text_strong()
            } else {
                text_faint()
            };
            p.text(
                r.center(),
                Align2::CENTER_CENTER,
                label,
                FontId::proportional(13.),
                ink,
            );
            if active {
                p.hline(r.x_range(), r.bottom(), Stroke::new(2., accent()));
            }
            if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() && !active {
                self.context_raw = raw;
                self.play_sfx(crate::sound::Sfx::Toggle);
            }
        }
        ui.add_space(8.);
        let sid = self.current_sid.as_deref();
        let data = self.context.as_ref().filter(|d| Some(d.sid.as_str()) == sid);
        let mut set_window: Option<u64> = None;
        let mut ask_window: Option<u64> = None;
        let mut cancel_window = false;
        egui::ScrollArea::vertical()
            .id_salt(("inspector", sid, self.context_raw))
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.set_width((ui.available_width() - 4.).max(1.));
                if self.context_failed {
                    ui.add_space(12.);
                    hint(
                        ui,
                        if data.is_some() {
                            "Не удалось обновить данные. Показан последний результат."
                        } else {
                            "Контекст недоступен. Проверьте подключение и повторите обновление."
                        },
                    );
                    ui.add_space(8.);
                }
                // ---- Context window override (opencode.json providers.*.models.*.limit.context) ----
                {
                    let configured = crate::provider::context_tokens();
                    ui.add_space(10.);
                    ui.label(
                        RichText::new("Окно контекста")
                            .size(13.)
                            .strong()
                            .color(text_strong()),
                    );
                    ui.add_space(2.);
                    ui.label(
                        RichText::new(if configured == 0 {
                            "Сейчас: значение движка по умолчанию".to_string()
                        } else {
                            format!("Сейчас: {} токенов", fmt_group(configured))
                        })
                        .size(11.5)
                        .color(text_faint()),
                    );
                    ui.add_space(6.);
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        ui.spacing_mut().item_spacing.y = 6.0;
                        for (label, tokens) in [
                            ("200K", 200_000u64),
                            ("500K", 500_000u64),
                            ("1M", 1_000_000u64),
                            ("2M", 2_000_000u64),
                            ("Сброс", 0u64),
                        ] {
                            let active = if tokens == 0 {
                                configured == 0
                            } else {
                                configured == tokens
                            };
                            let btn = egui::Button::new(
                                RichText::new(label)
                                    .size(11.5)
                                    .strong()
                                    .color(if active { on_accent() } else { text_muted() }),
                            )
                            .fill(if active { accent() } else { card2() })
                            .stroke(Stroke::new(
                                1.0,
                                if active { accent() } else { border() },
                            ))
                            .corner_radius(7);
                            if ui.add_enabled(!active, btn).clicked() {
                                ask_window = Some(tokens);
                            }
                        }
                    });
                    ui.add_space(4.);
                    ui.add(
                        egui::Label::new(
                            RichText::new("Влияет на лимит контекста в opencode.json (с резервной копией), момент авто-сжатия и полосу «Контекст». «Сброс» возвращает значение движка.")
                                .size(11.0)
                                .color(text_faint()),
                        )
                        .wrap(),
                    );
                    let confirming = self.context_window_confirm;
                    if let Some(tokens) = confirming {
                        ui.add_space(6.);
                        egui::Frame::NONE
                            .fill(mix(card(), warning(), 0.12))
                            .stroke(Stroke::new(1.0, mix(border(), warning(), 0.55)))
                            .corner_radius(8)
                            .inner_margin(egui::Margin::symmetric(9, 8))
                            .show(ui, |ui| {
                                ui.label(
                                    RichText::new(if tokens == 0 {
                                        "Сбросить окно контекста на значение движка?"
                                    } else {
                                        "Изменить окно контекста?"
                                    })
                                    .size(12.0)
                                    .strong()
                                    .color(text_strong()),
                                );
                                ui.add_space(3.);
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(if tokens == 0 {
                                            "Override будет убран из opencode.json (прежние значения вернутся), движок перезагрузит конфиг. Авто-сжатие снова будет срабатывать по лимиту движка (обычно 200K).".to_string()
                                        } else {
                                            format!(
                                                "Будет установлен лимит {} токенов: чат дольше остаётся без сжатия и лучше помнит историю, но каждый запрос становится тяжелее и медленнее, а на очень длинном контексте модель может хуже удерживать детали. Это заявленный лимит для движка, а не гарантия модели: если реальный лимит провайдера меньше, запрос может упасть с ошибкой переполнения контекста — тогда выберите 200K или «Сброс».",
                                                fmt_group(tokens)
                                            )
                                        })
                                        .size(11.0)
                                        .color(text_muted()),
                                    )
                                    .wrap(),
                                );
                                ui.add_space(6.);
                                ui.horizontal(|ui| {
                                    let ok_label = if tokens == 0 { "Сбросить" } else { "Применить" };
                                    let ok_btn = egui::Button::new(
                                        RichText::new(ok_label)
                                            .size(11.5)
                                            .strong()
                                            .color(on_accent()),
                                    )
                                    .fill(if tokens == 0 { accent() } else { warning() })
                                    .stroke(Stroke::NONE)
                                    .corner_radius(7);
                                    if ui.add(ok_btn).clicked() {
                                        set_window = Some(tokens);
                                        cancel_window = true;
                                    }
                                    if ui
                                        .add(
                                            egui::Button::new(RichText::new("Отмена").size(11.5))
                                                .corner_radius(7),
                                        )
                                        .clicked()
                                    {
                                        cancel_window = true;
                                    }
                                });
                            });
                    }
                    ui.add_space(8.);
                    divider(ui);
                }
                let Some(data) = data else {
                    if !self.context_failed {
                        ui.add_space(20.);
                        hint(
                            ui,
                            if sid.is_none() {
                                "Выберите чат в истории, чтобы увидеть расход токенов."
                            } else if self.context_loading {
                                "Загружаем данные чата…"
                            } else {
                                "Нажмите «Обновить данные»."
                            },
                        );
                    }
                    return;
                };
                if self.context_raw {
                    details(ui, data);
                } else {
                    overview(ui, data, &mut self.ledger_open);
                }
                ui.add_space(16.);
            });
        if let Some(tokens) = ask_window {
            self.context_window_confirm = Some(tokens);
        }
        if cancel_window {
            self.context_window_confirm = None;
        }
        if let Some(tokens) = set_window {
            self.context_window_confirm = None;
            self.send(Cmd::SetContextWindow(tokens));
            self.play_sfx(crate::sound::Sfx::Toggle);
        }
    }
}

fn overview(ui: &mut egui::Ui, d: &ContextData, expanded: &mut HashSet<String>) {
    let w = ui.available_width();
    let used = d.measured;
    let approx = d.is_estimate_only || d.limit_is_estimate;
    let (r, resp) = ui.allocate_exact_size(vec2(w, 116.), Sense::hover());
    let ink = meter_ink(d);
    let p = ui.painter();
    let model = if d.model_label.is_empty() {
        "Текущая модель"
    } else {
        &d.model_label
    };
    workspace::line(
        p,
        Rect::from_min_size(r.min, vec2(w, 28.)),
        model,
        FontId::proportional(12.),
        text_faint(),
    );
    let pct = percent(used, d.limit);
    let number = p.text(
        r.min + vec2(0., 49.),
        Align2::LEFT_CENTER,
        &pct,
        FontId::proportional(30.),
        text_strong(),
    );
    let capacity = format!("{} из {}", amount(used), amount(d.limit));
    workspace::line(
        p,
        Rect::from_min_max(
            pos2(number.right() + 12., r.top() + 36.),
            r.right_top() + vec2(0., 68.),
        ),
        &capacity,
        FontId::proportional(13.),
        text_muted(),
    );
    let bar = Rect::from_min_size(r.min + vec2(0., 76.), vec2(w, 8.));
    let ratio = (used as f32 / d.limit.max(1) as f32).min(1.);
    let slots = (w / 6.).floor().max(1.);
    for i in 0..slots as usize {
        let part = Rect::from_min_size(bar.min + vec2(i as f32 * w / slots, 0.), vec2(w / slots - 2., 8.));
        p.rect_filled(part, 1., track());
        let fill = (ratio * slots - i as f32).clamp(0., 1.);
        if fill > 0. {
            p.rect_filled(
                Rect::from_min_size(part.min, vec2((part.width() * fill).max(1.), 8.)),
                1.,
                ink,
            );
        }
    }
    let (left, color) = if used > d.limit {
        (format!("Сверх лимита: {} ток.", amount(used - d.limit)), danger())
    } else {
        (format!("Свободно: {} ток.", amount(d.limit - used)), text_muted())
    };
    p.text(
        r.left_bottom() - vec2(0., 4.),
        Align2::LEFT_BOTTOM,
        left,
        FontId::proportional(12.),
        color,
    );
    if approx {
        p.text(
            r.right_bottom() - vec2(0., 4.),
            Align2::RIGHT_BOTTOM,
            "Оценка",
            FontId::proportional(12.),
            text_faint(),
        );
    }
    let mut tip = format!(
        "{model}\nИспользовано {} из {} токенов",
        fmt_group(used),
        fmt_group(d.limit)
    );
    if let Some(t) = d.compaction_trigger {
        tip.push_str(&format!("\nОриентир для сжатия: {}", fmt_group(t)));
    }
    resp.on_hover_text(tip);
    if d.limit_is_estimate {
        hint(
            ui,
            "Лимит модели неизвестен. Для расчёта принято 200 000 токенов.",
        );
    }
    if used == 0 {
        ui.add_space(16.);
        divider(ui);
        ui.add_space(16.);
        hint(ui, "После первого сообщения здесь появится состав контекста.");
        return;
    }
    ui.add_space(12.);
    divider(ui);
    if d.steps.len() >= 2 {
        history(ui, d);
        divider(ui);
    }
    for (settings, label) in [(false, "Диалог"), (true, "Инструкции и система")] {
        let mut group: Vec<_> = d
            .buckets
            .iter()
            .filter(|b| is_settings_cat(&b.id) == settings)
            .collect();
        if group.is_empty() {
            continue;
        }
        group.sort_by_key(|b| std::cmp::Reverse(b.tokens));
        ui.add_space(12.);
        heading(ui, label, &amount(group.iter().map(|b| b.tokens).sum()));
        for b in group {
            category(ui, b, used, expanded);
        }
    }
    ui.add_space(12.);
    divider(ui);
    ui.add_space(12.);
    if !d.steps.is_empty() {
        pair(ui, "Из кэша на последнем шаге", &format!("{}%", d.cache_pct));
        pair(
            ui,
            "Из кэша за последние шаги",
            &format!("{}%", fmt_dec_ru(d.sess_cache_pct, 1)),
        );
        ui.add_space(8.);
    }
    hint(
        ui,
        if d.is_estimate_only {
            "Токены оценены по содержимому сообщений."
        } else {
            "Общий расход передала модель. Доли категорий рассчитаны приблизительно."
        },
    );
}

fn category(ui: &mut egui::Ui, b: &Bucket, used: u64, expanded: &mut HashSet<String>) {
    let available = !b.items.is_empty();
    let (r, resp) = ui.allocate_exact_size(
        vec2(ui.available_width(), 36.),
        if available { Sense::click() } else { Sense::hover() },
    );
    let (name, short, _) = cat_meta(&b.id);
    let open = expanded.contains(&b.id);
    let active = available && (resp.hovered() || resp.has_focus());
    let p = ui.painter();
    if active {
        p.rect_filled(r.expand2(vec2(4., 0.)), 6., hover_overlay());
    }
    if available {
        let c = r.left_center() + vec2(6., 0.);
        if open {
            draw_chevron_down(p, c, text_faint());
        } else {
            paint_chevron_right(p, c, text_faint());
        }
    }
    let label = Rect::from_min_max(r.min + vec2(20., 0.), r.max - vec2(124., 0.));
    let font = FontId::proportional(12.5);
    let fits = p.layout_no_wrap(name.into(), font.clone(), text_muted()).size().x <= label.width();
    workspace::line(
        p,
        label,
        if fits { name } else { short },
        font,
        if active { text_strong() } else { text_muted() },
    );
    p.text(
        r.right_center() - vec2(72., 0.),
        Align2::RIGHT_CENTER,
        percent(b.tokens, used),
        FontId::proportional(12.),
        text_faint(),
    );
    p.text(
        r.right_center(),
        Align2::RIGHT_CENTER,
        amount(b.tokens),
        FontId::proportional(12.5),
        text_strong(),
    );
    let tip = format!(
        "{name} · {} токенов{}",
        fmt_group(b.tokens),
        b.detail.as_ref().map(|s| format!("\n{s}")).unwrap_or_default()
    );
    let resp = resp.on_hover_text(tip);
    if available && resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
        if open {
            expanded.remove(&b.id);
        } else {
            expanded.insert(b.id.clone());
        }
    }
    if open && available {
        for item in &b.items {
            let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 28.), Sense::hover());
            if !ui.is_rect_visible(r) {
                continue;
            }
            let p = ui.painter();
            p.vline(r.left() + 6., r.y_range(), Stroke::new(1., border()));
            workspace::line(
                p,
                Rect::from_min_max(r.min + vec2(20., 0.), r.max - vec2(84., 0.)),
                &item.label,
                FontId::proportional(12.),
                text_faint(),
            );
            let n = if b.est_tok > 0 {
                (item.tokens as f64 * b.tokens as f64 / b.est_tok as f64).round() as u64
            } else {
                item.tokens
            };
            p.text(
                r.right_center(),
                Align2::RIGHT_CENTER,
                format!("≈ {}", amount(n)),
                FontId::proportional(12.),
                text_muted(),
            );
            resp.on_hover_text(format!(
                "{}\n{} знаков · до пересчёта: {} токенов",
                item.label,
                fmt_group(item.chars),
                fmt_group(item.tokens)
            ));
        }
        ui.add_space(4.);
    }
}

fn history(ui: &mut egui::Ui, d: &ContextData) {
    let steps = &d.steps;
    let last = steps.len() - 1;
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 132.), Sense::click_and_drag());
    let chart = Rect::from_min_max(r.min + vec2(4., 44.), r.max - vec2(4., 32.));
    let peak = steps.iter().map(|s| s.prompt).max().unwrap_or(1).max(1) as f32;
    let index = |x: f32| (((x - chart.left()) / chart.width()).clamp(0., 1.) * last as f32).round() as usize;
    let id = resp.id.with(&d.sid);
    let mut selected = ui.data(|m| m.get_temp::<usize>(id)).unwrap_or(last).min(last);
    if let Some(pt) = resp
        .interact_pointer_pos()
        .filter(|_| resp.clicked() || resp.dragged())
    {
        selected = index(pt.x);
        resp.request_focus();
    }
    if resp.has_focus() {
        ui.input_mut(|i| {
            if i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowRight) {
                selected = (selected + 1).min(last);
            }
            if i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowLeft) {
                selected = selected.saturating_sub(1);
            }
        });
        ui.data_mut(|m| m.insert_temp(id, selected));
    } else {
        selected = last;
    }
    if let Some(pt) = resp.hover_pos().filter(|p| chart.expand(6.).contains(*p)) {
        selected = index(pt.x);
    }
    let current = &steps[selected];
    let p = ui.painter();
    p.text(
        r.min + vec2(0., 20.),
        Align2::LEFT_CENTER,
        "По шагам",
        font_semibold(13.),
        text_strong(),
    );
    p.text(
        r.right_top() + vec2(0., 20.),
        Align2::RIGHT_CENTER,
        format!("Шаг {}  ·  {}", current.index, amount(current.prompt)),
        FontId::proportional(12.),
        text_muted(),
    );
    for y in [chart.top(), chart.center().y, chart.bottom()] {
        p.hline(chart.x_range(), y, Stroke::new(1., border()));
    }
    let mut points = Vec::with_capacity(steps.len());
    let mut fill = egui::Mesh::default();
    for (i, step) in steps.iter().enumerate() {
        let x = chart.left() + i as f32 * chart.width() / last as f32;
        let y = chart.bottom() - step.prompt as f32 / peak * chart.height();
        points.push(pos2(x, y));
        fill.colored_vertex(pos2(x, y), alpha(accent(), 40));
        fill.colored_vertex(pos2(x, chart.bottom()), alpha(accent(), 0));
        if i > 0 {
            let k = (i * 2) as u32;
            fill.add_triangle(k - 2, k - 1, k);
            fill.add_triangle(k, k - 1, k + 1);
        }
    }
    let c = points[selected];
    p.add(egui::Shape::mesh(fill));
    p.add(egui::Shape::line(points, Stroke::new(1.6, accent())));
    p.vline(c.x, chart.y_range(), Stroke::new(1., alpha(accent(), 100)));
    p.circle_filled(c, 4.5, bg());
    p.circle_filled(c, 3., accent());
    for (at, align, step) in [
        (r.left_bottom(), Align2::LEFT_CENTER, &steps[0]),
        (r.right_bottom(), Align2::RIGHT_CENTER, &steps[last]),
    ] {
        p.text(
            at - vec2(0., 14.),
            align,
            format!("Шаг {}", step.index),
            FontId::proportional(11.5),
            text_faint(),
        );
    }
    resp.on_hover_cursor(egui::CursorIcon::Crosshair)
        .on_hover_text(format!(
            "Шаг {} · {} токенов\nКэш: {}% · {}",
            current.index,
            fmt_group(current.prompt),
            current.cache_pct,
            cat_meta(&current.primary_cat).0
        ));
}

fn details(ui: &mut egui::Ui, d: &ContextData) {
    heading(ui, "Расчёт контекста", "Токены");
    for (name, n) in [
        ("Всего", d.measured),
        ("Оценка по сообщениям", d.est_total),
        ("Системный остаток", d.unattributed),
        (
            if d.limit_is_estimate {
                "Лимит (оценка)"
            } else {
                "Лимит модели"
            },
            d.limit,
        ),
    ] {
        pair(ui, name, &fmt_group(n));
    }
    if let Some(n) = d.compaction_trigger {
        pair(ui, "Ориентир для сжатия", &fmt_group(n));
    }
    pair(ui, "Было сжатие", if d.compacted { "Да" } else { "Нет" });
    if !d.reconcile_note.is_empty() {
        ui.add_space(8.);
        hint(ui, &d.reconcile_note);
    }
    ui.add_space(16.);
    divider(ui);
    ui.add_space(12.);
    heading(ui, "Недавние запросы", "Токены");
    pair(ui, "Ввод без кэша", &fmt_group(d.cache_in));
    pair(ui, "Чтение кэша", &fmt_group(d.cache_read));
    pair(ui, "Запись кэша", &fmt_group(d.cache_write));
    pair(
        ui,
        "Доля чтения",
        &format!("{}%", fmt_dec_ru(d.sess_cache_pct, 2)),
    );
    ui.add_space(8.);
    hint(
        ui,
        "Учтено до 200 последних сообщений. В таблице — до 90 последних шагов.",
    );
    if !d.steps.is_empty() {
        ui.add_space(12.);
        let row = |ui: &mut egui::Ui, values: [String; 4], color| {
            let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 28.), Sense::hover());
            if ui.is_rect_visible(r) {
                let p = ui.painter();
                if resp.hovered() {
                    p.rect_filled(r.expand2(vec2(4., 0.)), 5., hover_overlay());
                }
                for (i, (frac, value)) in [0., 0.49, 0.79, 1.].into_iter().zip(values).enumerate() {
                    p.text(
                        r.left_center() + vec2(r.width() * frac, 0.),
                        if i == 0 {
                            Align2::LEFT_CENTER
                        } else {
                            Align2::RIGHT_CENTER
                        },
                        value,
                        FontId::proportional(12.),
                        color,
                    );
                }
            }
            resp
        };
        row(
            ui,
            ["Шаг", "Контекст", "Прирост", "Кэш"].map(String::from),
            text_faint(),
        );
        for s in d.steps.iter().rev() {
            row(
                ui,
                [
                    s.index.to_string(),
                    amount(s.prompt),
                    format!("+{}", amount(s.delta)),
                    format!("{}%", s.cache_pct),
                ],
                text_strong(),
            )
            .on_hover_text(format!(
                "{} {}\n{} токенов",
                cat_meta(&s.primary_cat).0,
                s.label,
                fmt_group(s.prompt)
            ));
        }
    }
    ui.add_space(16.);
    divider(ui);
    ui.add_space(12.);
    heading(ui, "Категории", "Элементы · токены");
    for b in &d.buckets {
        pair(ui, &b.id, &format!("{}  ·  {}", b.count, fmt_group(b.tokens)));
    }
    ui.add_space(16.);
    hint(ui, "ID чата");
    ui.add(
        egui::Label::new(RichText::new(&d.sid).monospace().size(12.).color(text_muted()))
            .selectable(true)
            .wrap(),
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fractions_never_claim_full_or_empty() {
        for (used, limit, label) in [
            (0, 0, "—"),
            (0, 200000, "0%"),
            (45, 200000, "<0,1%"),
            (199999, 200000, ">99,9%"),
            (100, 100, "100%"),
            (110, 100, "110%"),
        ] {
            assert_eq!(percent(used, limit), label);
        }
    }
}
