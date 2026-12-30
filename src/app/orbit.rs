use super::*;
use egui::{pos2, vec2, Rect};

// Each grain is one quad sampled from egui's white texel. One mesh keeps the
// cost bounded even at high DPI. Phase and depth use stable seeds across frames.
fn dust(
    p: &egui::Painter,
    r: Rect,
    phase: f32,
    enter: f32,
    leave: f32,
    typing: f32,
    pointer: Option<egui::Pos2>,
    wave: Option<(f32, egui::Pos2)>,
) {
    let c = r.center();
    let scale = (1.0 - typing * 0.10) * (0.7 + enter * 0.3);
    let rx = r.width() * 0.36 * scale;
    let ry = r.height() * 0.33 * scale;
    let light = is_light();
    let pale = mix(
        accent(),
        if light { text_strong() } else { Color32::WHITE },
        if light { 0.22 } else { 0.55 },
    );
    let count = if rx < 108. { 1536 } else { 3072 };
    let mut mesh = egui::Mesh::default();
    mesh.vertices.reserve(count * 4);
    mesh.indices.reserve(count * 6);
    for i in 0..count as u32 {
        let seed = hash01(i * 7 + 1);
        let noise = hash01(i * 7 + 2);
        let depth = hash01(i * 7 + 3);
        let band = (i % 12) as f32 / 12.;
        let a = i as f32 * 2.399963 + phase * (0.082 + band * 0.036) + seed * 0.14;
        let (s, x) = a.sin_cos();
        let front = 0.5 + 0.5 * s;
        let ripple = (a * 3. + band * 3.4 - phase * 0.52).sin();
        let diffuse = i % 7 == 0;
        let scatter = if diffuse {
            (seed - 0.25) * 0.60
        } else {
            (seed - 0.5) * (0.06 + 0.14 * depth)
        };
        let radial =
            0.82 + 0.31 * band + 0.065 * ripple + scatter + (1. - enter) * noise * 0.55 + leave * seed * 0.52;
        let mut v = vec2(
            rx * x * radial,
            ry * (s * radial + 0.13 * ripple - 0.19 * x + (noise - 0.5) * 0.085),
        );
        let mut energy = 0.0_f32;
        if let Some(pt) = pointer {
            let d = c + v - pt;
            let f = (1. - d.length() / 60.).max(0.);
            energy = f * f;
            v += d.normalized() * energy * 9.;
        }
        if let Some((age, pt)) = wave {
            let k = (1. - ((c + v - pt).length() - age * 480.).abs() / 42.).max(0.) * (1. - age);
            v += v.normalized() * k * 12.;
            energy += k;
        }
        let size = (0.70 + depth.powi(3) * 1.16 + front * 0.36 + energy * 0.8).min(3.0);
        let fade = (1. - (v.y.abs() / r.height() - 0.41).max(0.) * 12.).max(0.);
        let opacity = (45. + noise * 125. + front * 48. + energy * 125.)
            * fade
            * enter
            * (1. - leave)
            * if diffuse { 0.42 } else { 1. };
        let color = if i % 4 == 0 { pale } else { accent() };
        mesh.add_colored_rect(
            Rect::from_center_size(c + v, vec2(size, size)),
            alpha(color, opacity as u8),
        );
    }
    p.add(egui::Shape::mesh(mesh));
    for (theta, size) in [(0.37, 3.0), (2.86, 3.8), (4.13, 2.4), (5.64, 3.2)] {
        let (s, x) = (theta + phase * 0.07).sin_cos();
        paint_sparkle(
            p,
            c + vec2(x * rx * 1.12, (s - x * 0.19) * ry * 1.09),
            size,
            alpha(pale, (215. * enter * (1. - leave)) as u8),
        );
    }
}

impl App {
    pub(super) fn welcome(&mut self, ui: &mut egui::Ui) {
        let area = ui.available_rect_before_wrap();
        let motion = self.motion_enabled() && !self.work.focus;
        let phase = if motion {
            ui.input(|i| i.time as f32) * self.motion_factor()
        } else {
            0.
        };
        let enter = if motion {
            ease_out_cubic(self.welcome_anim)
        } else {
            1.
        };
        let typing = if motion {
            ui.ctx()
                .animate_bool_with_time(ui.id().with("orbit_typing"), !self.input.is_empty(), 0.24)
        } else {
            0.
        };
        let h = (area.height() - 76.).clamp(0., 268.);
        let c = pos2(area.center().x, area.bottom() - 68. - h * 0.5 + (1. - enter) * 8.);
        if h < 96. {
            return;
        }
        let ring = Rect::from_center_size(c, vec2((h * 1.96).min(area.width() - 20.), h));
        self.work.orbit = Some(ring);
        let pointer = ui.input(|i| i.pointer.hover_pos());
        if motion && ui.input(|i| i.pointer.primary_clicked()) && !self.dialog_open() {
            if let Some(pt) = pointer.filter(|pt| ring.contains(*pt)) {
                self.work.ripple = Some((Instant::now(), pt));
            }
        }
        let wave = self
            .work
            .ripple
            .map(|(time, pt)| (time.elapsed().as_secs_f32(), pt))
            .filter(|(t, _)| *t < 1.);
        let p = ui.painter();
        dust(
            p,
            ring,
            phase,
            enter,
            0.,
            typing,
            pointer.filter(|_| motion && !self.dialog_open()),
            wave,
        );
        let tint = star_color_tint_c(&self.prefs.star_color, &self.prefs.star_custom_color);
        let size = (h * 0.40).min(100.) * (1. - 0.08 * typing);
        if self.prefs.star && !self.work.focus && !self.context_open {
            self.hero_star_anchor = Some((c, size));
            self.welcome_visible = true;
        } else {
            paint_lumina_star(p, c, size * 0.42, phase, motion, accent(), tint);
        }
        p.text(
            pos2(c.x, area.bottom() - 38.),
            Align2::CENTER_CENTER,
            "С чего начнём?",
            font_semibold(if area.width() > 520. { 26. } else { 22. }),
            alpha(text_strong(), (255. * enter) as u8),
        );
        if motion && !self.dialog_open() && ui.input(|i| i.focused) {
            ui.ctx().request_repaint_after(Duration::from_millis(32));
        }
    }

    pub(super) fn dissolve(&mut self, ui: &egui::Ui) {
        if let Some((at, rect)) = self.work.departure {
            let t = at.elapsed().as_secs_f32() / 0.28;
            if t >= 1. || !self.motion_enabled() {
                self.work.departure = None;
                return;
            }
            dust(
                ui.painter(),
                rect,
                ui.input(|i| i.time as f32) * self.motion_factor(),
                1.,
                ease_out_cubic(t),
                1.,
                None,
                None,
            );
            ui.ctx().request_repaint_after(Duration::from_millis(16));
        }
    }
}
