use super::*;
use chrono::Datelike;
use egui::{pos2, vec2, Pos2, Rect, Vec2};

pub(super) const ID: &str = "winter";
const GOLD: Color32 = Color32::from_rgb(242, 201, 133);
const SNOW: Color32 = Color32::from_rgb(220, 236, 232);
const BERRY: Color32 = Color32::from_rgb(208, 67, 70);
const PINE: Color32 = Color32::from_rgb(16, 46, 42);

pub(super) fn palette() -> &'static Theme {
    static WINTER: OnceLock<Theme> = OnceLock::new();
    WINTER.get_or_init(|| {
        let mut t = theme_seed(
            ID,
            "Зимний вечер",
            "Хвоя и тёплый свет",
            Color32::from_rgb(15, 26, 28),
            Color32::from_rgb(21, 35, 37),
            GOLD,
        );
        t.text_strong = Color32::from_rgb(239, 243, 237);
        t.text_muted = Color32::from_rgb(195, 211, 206);
        t.text_faint = Color32::from_rgb(153, 177, 172);
        t.meta_gray = t.text_faint;
        t.card = Color32::from_rgb(31, 46, 47);
        t.user_bubble = Color32::from_rgb(41, 63, 59);
        t.tab_active_bg = Color32::from_rgb(44, 64, 61);
        t.code_bg = Color32::from_rgb(17, 29, 31);
        t.interactive = Color32::from_rgb(157, 214, 193);
        t.success = Color32::from_rgb(146, 208, 173);
        t.danger = Color32::from_rgb(250, 147, 141);
        t
    })
}

pub(super) fn active() -> bool {
    active_theme_id() == ID
}

impl AppPrefs {
    fn holiday_on(&self, date: chrono::NaiveDate) -> bool {
        self.star_seasonal
            && (self.winter_always
                || (date.month() == 12 && date.day() >= 15)
                || (date.month() == 1 && date.day() <= 10))
    }

    pub(super) fn effective_theme(&self) -> &str {
        if self.holiday_on(chrono::Local::now().date_naive()) {
            ID
        } else {
            &self.theme
        }
    }

    pub(super) fn select_base(&mut self, id: &str) {
        if self.effective_theme() == ID {
            self.star_seasonal = false;
            self.winter_always = false;
        }
        self.theme = id.to_owned();
    }
}

impl App {
    pub(super) fn sync_season(&mut self) {
        let selected = self.prefs.effective_theme();
        if selected != active_theme_id() {
            set_theme(selected);
            self.theme_changed = true;
        }
    }

    pub(super) fn winter_controls(&mut self, ui: &mut egui::Ui, r: Rect) {
        let p = ui.painter().clone();
        let before = self.prefs.clone();
        let selected = if !self.prefs.star_seasonal {
            2
        } else if self.prefs.winter_always {
            1
        } else {
            0
        };
        p.rect_filled(r, 10., mix(bg(), text_strong(), 0.045));
        snowflake(
            &p,
            r.left_center() + vec2(22., 0.),
            9.,
            if active() { GOLD } else { text_muted() },
        );
        p.text(
            r.left_center() + vec2(42., -10.),
            Align2::LEFT_CENTER,
            "Зимний вечер",
            font_semibold(13.),
            text_strong(),
        );
        p.text(
            r.left_center() + vec2(42., 10.),
            Align2::LEFT_CENTER,
            "15 декабря — 10 января",
            FontId::proportional(11.5),
            text_faint(),
        );
        let modes = Rect::from_center_size(r.center() - vec2(28., 0.), vec2(210., 32.));
        p.rect_filled(modes, 8., mix(bg(), page_bg(), 0.4));
        for (i, label) in ["Авто", "Всегда", "Выкл."].iter().enumerate() {
            let b = Rect::from_min_size(modes.min + vec2(i as f32 * 70., 0.), vec2(70., 32.));
            let resp = ui
                .interact(b, ui.scope_id().with(("winter_mode", i)), Sense::click())
                .on_hover_cursor(egui::CursorIcon::PointingHand);
            if i == selected || resp.hovered() || resp.has_focus() {
                p.rect_filled(
                    b.shrink(2.),
                    6.,
                    if i == selected {
                        tab_active_bg()
                    } else {
                        hover_overlay()
                    },
                );
            }
            p.text(
                b.center(),
                Align2::CENTER_CENTER,
                *label,
                FontId::proportional(12.),
                if i == selected {
                    text_strong()
                } else {
                    text_muted()
                },
            );
            if resp.clicked() {
                self.prefs.star_seasonal = i != 2;
                self.prefs.winter_always = i == 1;
            }
        }
        let mut x = r.right() - 254.;
        for (label, w, on) in [
            ("Снег", 68., &mut self.prefs.star_snow_pile),
            ("Огоньки", 88., &mut self.prefs.winter_lights),
            ("Шапка", 80., &mut self.prefs.star_hat_auto),
        ] {
            let b = Rect::from_min_size(pos2(x, r.center().y - 16.), vec2(w, 32.));
            let resp = ui
                .interact(b, ui.scope_id().with(label), Sense::click())
                .on_hover_cursor(egui::CursorIcon::PointingHand);
            if resp.clicked() {
                *on = !*on;
            }
            let check = Rect::from_center_size(b.left_center() + vec2(10., 0.), vec2(15., 15.));
            if *on {
                p.rect_filled(check, 4., accent());
                paint_check(&p, check.center(), on_accent());
            } else {
                p.rect_stroke(
                    check,
                    4.,
                    Stroke::new(1., border_strong()),
                    egui::StrokeKind::Inside,
                );
            }
            p.text(
                b.left_center() + vec2(24., 0.),
                Align2::LEFT_CENTER,
                label,
                FontId::proportional(12.),
                if resp.hovered() || resp.has_focus() {
                    text_strong()
                } else {
                    text_muted()
                },
            );
            x += w;
        }
        if before != self.prefs {
            self.work.preview = None;
            self.sync_season();
            save_prefs(&self.prefs);
            self.play_sfx(crate::sound::Sfx::Toggle);
            ui.ctx().request_repaint();
        }
    }

    pub(super) fn winter_home(&mut self, ui: &egui::Ui, area: Rect, enter: f32, typing: f32) {
        self.work.orbit = None;
        let moving = self.motion_enabled() && !self.dialog_open();
        let time = if self.motion_enabled() {
            ui.input(|i| i.time) as f32
        } else {
            0.
        };
        let mut p = ui.painter().with_clip_rect(area);
        p.set_opacity(enter * (1. - 0.28 * typing));
        let w = self.composer_rect.width().min(area.width() - 24.).min(700.);
        let h = (area.height() - 44.).min(w * 0.33).min(212.);
        if h < 70. {
            self.welcome_visible = false;
            return;
        }
        let r = Rect::from_center_size(pos2(area.center().x, area.bottom() - h * 0.5 - 4.), vec2(w, h));
        let at = |x: f32, y: f32| r.min + vec2(w * x, h * y);
        if self.prefs.winter_lights && area.height() > 175. {
            lights(&p, area, time);
        }
        // Three ridges use the same baseline and soften into the chat surface
        // at either end. A quiet gap in the foreground frames the cabin.
        for (layer, col) in [
            (0, Color32::from_rgb(39, 64, 67)),
            (1, Color32::from_rgb(55, 85, 87)),
            (2, Color32::from_rgb(91, 122, 121)),
        ] {
            let mut mesh = egui::Mesh::default();
            for i in 0..=140 {
                let x = i as f32 / 140.;
                let y = ridge(x, layer);
                let k = (x.min(1. - x) * 5.5).clamp(0., 1.);
                let c = mix(bg(), col, k);
                mesh.colored_vertex(at(x, y), mix(c, SNOW, k * if layer == 2 { 0.36 } else { 0.08 }));
                mesh.colored_vertex(at(x, y + 0.032), c);
                mesh.colored_vertex(at(x, 0.99), bg());
                if i > 0 {
                    for j in 0..2 {
                        let n = i * 3 + j;
                        mesh.add_triangle(n - 3, n - 2, n);
                        mesh.add_triangle(n, n - 2, n + 1);
                    }
                }
            }
            p.add(egui::Shape::mesh(mesh));
            if layer < 2 {
                for i in 0..54 {
                    let x = 0.08 + 0.84 * (i as f32 + hash01(i + 22)) / 54.;
                    let size = h * (0.045 + hash01(i + layer * 55) * 0.13);
                    let shade = mix(col, PINE, 0.48);
                    pine(&p, at(x, ridge(x, layer) + 0.11), size, shade, false);
                }
            }
        }
        let moon = at(0.32, 0.255);
        p.circle_filled(moon, h * 0.067, Color32::from_rgb(255, 229, 175));
        p.circle_filled(moon + vec2(0.028, -0.018) * h, h * 0.061, bg());
        for i in 0..30 {
            let x = 0.12 + hash01(i + 405) * 0.76;
            let pt = at(x, 0.08 + hash01(i + 19) * 0.35);
            if pt.distance(moon) > h * 0.09 {
                p.circle_filled(pt, 0.6 + hash01(i + 58) * 0.55, alpha(GOLD, 140));
            }
        }
        for (x, sz) in [
            (0.18, 0.24),
            (0.23, 0.39),
            (0.27, 0.21),
            (0.36, 0.29),
            (0.64, 0.22),
            (0.70, 0.32),
            (0.77, 0.45),
            (0.82, 0.26),
        ] {
            pine(&p, at(x, ridge(x, 2) + 0.038), h * sz, PINE, true);
        }
        cabin(&p, at(0.467, ridge(0.467, 2) + 0.03), h * 0.36);
        if self.prefs.star_snow_pile {
            for i in 0..((area.width() * area.height() / 1950.) as u32).clamp(32, 180) {
                let depth = hash01(7 * i + 1);
                let y = (hash01(7 * i + 2) + time * (9. + depth * 18.) / area.height()).fract();
                let pt = area.min
                    + vec2(
                        hash01(7 * i + 3) * area.width() + 8. * (time * 0.53 + 3.7 * i as f32 + y * 4.).sin(),
                        y * area.height(),
                    );
                let fade = (y.min(1. - y) * 9.).min(1.);
                let color = alpha(SNOW, ((43. + depth * 123.) * fade) as u8);
                if i % 23 == 0 {
                    snowflake(&p, pt, 2.5 + depth * 2., color);
                } else {
                    p.circle_filled(pt, 0.55 + depth * 1.12, color);
                }
            }
        }
        if self.prefs.star {
            let size = (star_size_px(&self.prefs.star_size) * 0.48).min(h * 0.27);
            self.hero_star_anchor = Some((at(0.61, 0.32), size));
            self.welcome_visible = true;
        }
        if moving && (self.prefs.star_snow_pile || self.prefs.winter_lights) && ui.input(|i| i.focused) {
            ui.ctx().request_repaint_after(Duration::from_millis(33));
        }
    }
}

fn ridge(x: f32, layer: u32) -> f32 {
    let k = (x.min(1. - x) * 5.).clamp(0., 1.);
    let y = match layer {
        0 => 0.53 + 0.06 * (x * 16.).sin() + 0.035 * (x * 39.).cos(),
        1 => 0.67 + 0.052 * (x * 12.1 - 0.8).sin(),
        _ => 0.80 + 0.048 * (x * 11.7).sin(),
    };
    0.99 - (0.99 - y) * k
}

fn snowflake(p: &egui::Painter, c: Pos2, r: f32, color: Color32) {
    for i in 0..3 {
        let v = Vec2::angled(i as f32 * std::f32::consts::PI / 3. + 0.4) * r;
        p.line_segment([c - v, c + v], Stroke::new(1., color));
    }
}

fn lights(p: &egui::Painter, r: Rect, time: f32) {
    let n = (r.width() / 250.).round().clamp(2., 6.);
    let at = |x: f32| {
        let u = (x * n).fract();
        pos2(r.left() + r.width() * x, r.top() + 1. + u * (1. - u) * 87.)
    };
    p.add(egui::Shape::line(
        (0..=144).map(|i| at(i as f32 / 144.)).collect(),
        Stroke::new(1.2, Color32::from_rgb(68, 87, 72)),
    ));
    let colors = [
        GOLD,
        Color32::from_rgb(221, 114, 100),
        Color32::from_rgb(166, 211, 183),
        GOLD,
    ];
    let count = (n as usize) * 7;
    for i in 0..count {
        let x = (i as f32 + 0.5) / count as f32;
        let c = at(x);
        let col = colors[i % 4];
        let off = vec2((at(x - 0.003).y - at(x + 0.003).y) * 0.4, 6.);
        p.line_segment(
            [c, c + off * 0.68],
            Stroke::new(2.4, Color32::from_rgb(105, 113, 86)),
        );
        let k = 0.84 + 0.14 * (time * 0.87 + i as f32 * 1.71).sin();
        p.circle_filled(c + off, 7., alpha(col, (15. * k) as u8));
        p.circle_filled(c + off, 3.8, alpha(col, (30. * k) as u8));
        p.circle_filled(c + off, 2.35, alpha(col, (255. * k) as u8));
    }
}

fn pine(p: &egui::Painter, root: Pos2, h: f32, color: Color32, snow: bool) {
    let at = |x: f32, y: f32| root + vec2(x, -y) * h;
    p.line_segment([root, at(0., 0.24)], Stroke::new((h * 0.05).max(1.), color));
    for i in 0..3 {
        let y = 0.12 + i as f32 * 0.22;
        let w = 0.23 - i as f32 * 0.047;
        p.add(egui::Shape::convex_polygon(
            vec![at(-w, y), at(0., y + 0.44), at(w, y)],
            color,
            Stroke::NONE,
        ));
        if snow {
            let snow_col = mix(SNOW, color, 0.20);
            p.add(egui::Shape::convex_polygon(
                vec![
                    at(-w * 0.86, y + 0.06),
                    at(0., y + 0.45),
                    at(w * 0.64, y + 0.16),
                    at(-w * 0.2, y + 0.13),
                ],
                snow_col,
                Stroke::NONE,
            ));
        }
    }
}

fn cabin(p: &egui::Painter, c: Pos2, h: f32) {
    let at = |x: f32, y: f32| c + vec2(x, y) * h;
    let wall = Color32::from_rgb(99, 62, 48);
    let wood = Color32::from_rgb(66, 49, 43);
    let rect = |x, y, w, b, col| {
        p.rect_filled(Rect::from_min_max(at(x, y), at(w, b)), 0., col);
    };
    rect(-0.49, -0.48, 0.47, 0., wall);
    rect(-0.49, -0.48, -0.13, 0., wood);
    rect(-0.31, -0.86, -0.20, -0.49, wood);
    rect(-0.33, -0.88, -0.18, -0.84, SNOW);
    p.add(egui::Shape::convex_polygon(
        vec![at(-0.19, -0.47), at(0.16, -0.84), at(0.51, -0.47)],
        wall,
        Stroke::NONE,
    ));
    p.add(egui::Shape::convex_polygon(
        vec![
            at(-0.57, -0.43),
            at(-0.23, -0.84),
            at(0.16, -0.84),
            at(-0.17, -0.43),
        ],
        mix(SNOW, PINE, 0.28),
        Stroke::NONE,
    ));
    p.add(egui::Shape::line(
        vec![at(-0.19, -0.44), at(0.16, -0.84), at(0.55, -0.44)],
        Stroke::new(h * 0.07, SNOW),
    ));
    rect(0.24, -0.35, 0.39, 0., wood);
    for x in [-0.31, 0.045] {
        let pt = at(x, -0.255);
        p.circle_filled(pt, h * 0.22, alpha(GOLD, 18));
        rect(
            x - 0.082,
            -0.35,
            x + 0.082,
            -0.16,
            Color32::from_rgb(255, 195, 106),
        );
        rect(x - 0.01, -0.35, x + 0.01, -0.16, wood);
        rect(x - 0.082, -0.27, x + 0.082, -0.25, wood);
    }
    p.circle_filled(at(0.16, -0.55), h * 0.05, GOLD);
    p.line_segment(
        [at(-0.53, 0.), at(0.53, 0.)],
        Stroke::new(h * 0.048, mix(SNOW, PINE, 0.36)),
    );
}

pub(super) fn hat(p: &egui::Painter, c: Pos2, size: f32, angle: f32) {
    let rot = egui::emath::Rot2::from_angle(angle - 0.13);
    let at = |x: f32, y: f32| c + rot * vec2(x, y) * size;
    let white = Color32::from_rgb(255, 246, 228);
    p.add(egui::Shape::convex_polygon(
        vec![
            at(-0.23, -0.20),
            at(-0.14, -0.48),
            at(0.01, -0.59),
            at(0.18, -0.47),
            at(0.22, -0.20),
        ],
        BERRY,
        Stroke::NONE,
    ));
    p.add(egui::Shape::convex_polygon(
        vec![at(0., -0.59), at(0.21, -0.55), at(0.33, -0.37), at(0.15, -0.43)],
        Color32::from_rgb(175, 48, 54),
        Stroke::NONE,
    ));
    p.line_segment(
        [at(-0.21, -0.21), at(0.22, -0.21)],
        Stroke::new(size * 0.105, white),
    );
    for x in [-0.21, 0.22] {
        p.circle_filled(at(x, -0.21), size * 0.054, white);
    }
    p.circle_filled(at(0.33, -0.36), size * 0.084, white);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn season_crosses_year_and_obeys_manual_choices() {
        let mut p = AppPrefs::default();
        for (year, m, d, yes) in [
            (2026, 12, 14, false),
            (2026, 12, 15, true),
            (2026, 12, 31, true),
            (2027, 1, 1, true),
            (2027, 1, 10, true),
            (2027, 1, 11, false),
            (2028, 2, 29, false),
        ] {
            let date = chrono::NaiveDate::from_ymd_opt(year, m, d).unwrap();
            assert_eq!(p.holiday_on(date), yes);
            p.winter_always = true;
            assert!(p.holiday_on(date));
            p.star_seasonal = false;
            assert!(!p.holiday_on(date));
            p.star_seasonal = true;
            p.winter_always = false;
        }
        p.winter_always = true;
        p.select_base("midnight");
        assert_eq!(p.effective_theme(), "midnight");
    }
}
