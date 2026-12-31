use super::*;
use egui::{pos2, vec2, Rect};

// A small, two-tone companion. All runs share a mesh, including the eyes,
// so a flip rotates the entire silhouette around its centre.
pub(super) fn companion(
    p: &egui::Painter,
    center: egui::Pos2,
    size: f32,
    tint: Color32,
    gaze: egui::Vec2,
    blink: bool,
    angle: f32,
) {
    const SPRITE: [&str; 15] = [
        ".......x.......",
        "......xxx......",
        "......xxx......",
        ".....xxxxx.....",
        "....xxxxxxx....",
        ".xxxxxxxxxxxxx.",
        "xxxxxxxxxxxxxxx",
        ".xxxxxxxxxxxx+.",
        "..xxxxxxxxxx+..",
        "...xxxxxxxx+...",
        "...xxxxxxxx+...",
        "..xxxxx+xxx++..",
        "..xxx++..xxx+..",
        "..xx+.....x++..",
        "..++.......++..",
    ];
    let mut mesh = egui::Mesh::default();
    let base = mix(tint, Color32::WHITE, if is_light() { 0.25 } else { 0.42 });
    let pixel = size / 17.;
    let mut run = |x: f32, y: f32, w: f32, h: f32, color| {
        mesh.add_colored_rect(
            Rect::from_min_size(center + vec2(x - 7.5, y - 7.5) * pixel, vec2(w, h) * pixel),
            color,
        );
    };
    for (y, row) in SPRITE.iter().enumerate() {
        let bytes = row.as_bytes();
        let mut x = 0;
        while x < bytes.len() {
            let start = x;
            let mark = bytes[x];
            while x < bytes.len() && bytes[x] == mark {
                x += 1;
            }
            if mark != b'.' {
                run(
                    start as f32,
                    y as f32,
                    (x - start) as f32,
                    1.,
                    if mark == b'+' {
                        mix(base, Color32::BLACK, 0.24)
                    } else {
                        base
                    },
                );
            }
        }
    }
    for x in [4.5, 9.] {
        run(
            x + gaze.x * 0.65,
            6. + gaze.y * 0.65 + if blink { 1. } else { 0. },
            1.5,
            if blink { 0.8 } else { 3. },
            Color32::from_rgb(24, 26, 32),
        );
    }
    let rotation = egui::emath::Rot2::from_angle(angle);
    for v in &mut mesh.vertices {
        v.pos = center + rotation * (v.pos - center);
    }
    p.add(egui::Shape::mesh(mesh));
}

// Project a regular sheet of dots. The offset between rows produces the
// folded contours, with the brightest edge facing the reader.
fn sheet(x: f32, z: f32, bend: f32) -> f32 {
    let u = x * 8.4 - 0.8 + z * 1.75;
    0.53 + (z - 0.5) * 0.39 + (u + bend).sin() * 0.17 + (x * 13.0 - z * 2.2 + 0.4).cos() * 0.087
}

fn wave(
    p: &egui::Painter,
    r: Rect,
    opacity: f32,
    bend: f32,
    cursor: Option<egui::Pos2>,
    ripple: Option<(f32, egui::Pos2)>,
) {
    let cols = (r.width() / 5.).round() as usize;
    let rows = 26;
    let mut mesh = egui::Mesh::default();
    mesh.vertices.reserve(cols * rows * 4);
    mesh.indices.reserve(cols * rows * 6);
    let ink = mix(text_muted(), accent(), 0.28);
    for i in 0..cols {
        let x = i as f32 / cols as f32;
        let edge = (x.min(1. - x) * 5.).clamp(0., 1.);
        for j in 0..rows {
            let z = j as f32 / (rows - 1) as f32;
            let mut pt = r.min + vec2(x * r.width() + (z - 0.5) * 18., sheet(x, z, bend) * r.height());
            let mut lift = 0.;
            if let Some(mouse) = cursor {
                lift = (1. - pt.distance(mouse) / 74.).max(0.).powi(2);
                pt.y -= 8. * lift;
            }
            if let Some((age, origin)) = ripple {
                let d = (pt.distance(origin) - age * 420.) / 36.;
                pt.y -= 9. * (1. - d.abs()).max(0.).powi(2) * (1. - age);
            }
            let intensity = edge * (0.14 + 0.64 * z + 0.22 * lift);
            let size = 0.85 + 1.12 * intensity;
            mesh.add_colored_rect(
                Rect::from_center_size(pt, vec2(size, size)),
                alpha(ink, (opacity * intensity * 178.) as u8),
            );
        }
    }
    p.add(egui::Shape::mesh(mesh));
}

impl App {
    pub(super) fn welcome(&mut self, ui: &mut egui::Ui) {
        let area = ui.available_rect_before_wrap();
        if self.work.focus || self.context_open || area.height() < 84. || area.width() < 220. {
            self.work.orbit = None;
            return;
        }
        let motion = self.motion_enabled();
        let enter = if motion {
            ease_out_cubic(self.welcome_anim)
        } else {
            1.
        };
        let typing = if motion {
            ui.ctx()
                .animate_bool_with_time(ui.id().with("sheet_typing"), !self.input.is_empty(), 0.18)
        } else {
            0.
        };
        if winter::active() {
            self.winter_home(ui, area, enter, typing);
            return;
        }
        let width = (self.composer_rect.width() - 44.).clamp(176., 608.);
        let height = (area.height() - 16.).min(width * 0.24).min(144.);
        let center = pos2(
            area.center().x,
            area.bottom() - height * 0.5 - 12. + 4. * (1. - enter),
        );
        let r = Rect::from_center_size(center, vec2(width, height));
        self.work.orbit = Some(r);
        let pointer = ui
            .input(|i| i.pointer.hover_pos())
            .filter(|p| motion && !self.dialog_open() && r.contains(*p));
        if let Some(pt) = pointer {
            if ui.input(|i| i.pointer.primary_clicked()) {
                self.work.ripple = Some((Instant::now(), pt));
            }
        }
        let ripple = self
            .work
            .ripple
            .map(|(at, pt)| (at.elapsed().as_secs_f32(), pt))
            .filter(|(age, _)| motion && *age < 1.);
        if ripple.is_some() {
            ui.ctx().request_repaint_after(Duration::from_millis(16));
        }
        wave(
            ui.painter(),
            r,
            enter * (1. - typing * 0.48),
            typing * 0.18,
            pointer,
            ripple,
        );
        if self.prefs.star {
            let size = (star_size_px(&self.prefs.star_size) * 0.38).min(height * 0.48);
            let anchor = r.min + vec2(width * 0.645, height * 0.24 - size * 0.27);
            self.hero_star_anchor = Some((anchor, size));
            self.welcome_visible = true;
        }
    }

    pub(super) fn dissolve(&mut self, ui: &egui::Ui) {
        if let Some((at, rect)) = self.work.departure {
            let t = at.elapsed().as_secs_f32() / 0.16;
            if t >= 1. || !self.motion_enabled() {
                self.work.departure = None;
                return;
            }
            wave(ui.painter(), rect, (1. - t) * 0.5, 0.18, None, None);
            ui.ctx().request_repaint_after(Duration::from_millis(16));
        }
    }
}
