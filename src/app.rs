// DR1XXCode — egui interface: chat, context breakdown, and the two
// WARP cards (WARP Direct + WARP Direct V2).
mod workspace;
mod inspector;
mod winter;
mod orbit;
mod transcript;
use crate::context::{fmt_short, tool_category, Bucket, ContextData};
use crate::warp::is_limit_error;
use crate::warp_ops::{
    CardStatus, CurrentInfo, V2Settings, V2Status,
};
use crate::worker::{Backend, Cmd, Evt, ModelItem, SessionItem, ShieldState, UsageStats};
use eframe::egui;
use egui::{Align, Align2, Color32, FontFamily, FontId, Layout, RichText, Sense, Stroke};
use serde_json::Value;
use std::collections::hash_map::DefaultHasher;
use std::collections::HashSet;
use std::hash::{Hash, Hasher};
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

// ---------------------------------------------------------------------------
// Palette
// ---------------------------------------------------------------------------

// Soft Slate palette for DR1XXCode. The original dark olliEcode look is the
// default "Slate" theme; the other themes are generated from a seed (page bg,
// bg, accent) so every surface stays in harmony. Active theme lives in
// `ACTIVE_THEME` and is persisted to %APPDATA%\DR1XXCode\appearance.json.
use std::sync::atomic::AtomicUsize;
use std::sync::OnceLock;

#[derive(Clone)]
pub struct Theme {
    pub id: &'static str,
    pub label: &'static str,
    pub tagline: &'static str,
    /// Light-surface theme (Porcelain, Sakura, Arctic, Moonlight).
    pub is_light: bool,
    pub page_bg: Color32,
    pub bg: Color32,
    pub panel: Color32,
    pub card: Color32,
    pub card2: Color32,
    pub code_bg: Color32,
    pub border: Color32,
    pub border_strong: Color32,
    pub text_strong: Color32,
    pub text_muted: Color32,
    pub text_faint: Color32,
    pub meta_gray: Color32,
    pub accent: Color32,
    pub accent_hover: Color32,
    pub on_accent: Color32,
    pub interactive: Color32,
    pub tab_active_bg: Color32,
    pub pill_bg: Color32,
    pub pill_bg_hover: Color32,
    pub hover_overlay: Color32,
    pub success: Color32,
    pub warning: Color32,
    pub danger: Color32,
    pub error_red: Color32,
    pub track: Color32,
    pub user_bubble: Color32,
    pub guide_line: Color32,
    pub send_btn: Color32,
    pub send_btn_hover: Color32,
    pub badge_bg: Color32,
}

fn theme_seed(
    id: &'static str,
    label: &'static str,
    tagline: &'static str,
    page_bg: Color32,
    bg: Color32,
    accent: Color32,
) -> Theme {
    let carbon = id == "carbon";
    let text_strong = Color32::from_rgb(234, 235, 237);
    let card = if carbon {
        Color32::from_rgb(39, 41, 41)
    } else {
        mix(bg, text_strong, 0.048)
    };
    let card2 = mix(bg, text_strong, 0.083);
    let border = mix(bg, text_strong, 0.085);
    let border_strong = mix(bg, text_strong, 0.24);
    let text_muted = mix(text_strong, bg, 0.19);
    let text_faint = if carbon {
        Color32::from_rgb(155, 167, 163)
    } else {
        mix(text_strong, bg, 0.34)
    };
    let meta_gray = text_faint;
    let accent_hover = mix(accent, Color32::WHITE, 0.16);
    let send_btn = mix(accent, Color32::WHITE, 0.10);
    Theme {
        id,
        label,
        tagline,
        is_light: false,
        page_bg,
        bg,
        panel: card,
        card,
        card2,
        code_bg: mix(bg, Color32::BLACK, 0.18),
        border,
        border_strong,
        text_strong,
        text_muted,
        text_faint,
        meta_gray,
        accent,
        accent_hover,
        on_accent: mix(bg, Color32::BLACK, 0.55),
        interactive: mix(accent, Color32::WHITE, 0.20),
        tab_active_bg: mix(card, text_strong, 0.075),
        pill_bg: card,
        pill_bg_hover: card2,
        hover_overlay: Color32::from_rgba_unmultiplied(0xff, 0xff, 0xff, 16),
        success: Color32::from_rgb(0x9e, 0xdd, 0xb4),
        warning: Color32::from_rgb(241, 199, 130),
        danger: Color32::from_rgb(255, 137, 142),
        error_red: Color32::from_rgb(0xf2, 0x70, 0x70),
        track: mix(bg, text_strong, 0.10),
        user_bubble: mix(card, text_strong, 0.03),
        guide_line: mix(bg, text_strong, 0.14),
        send_btn,
        send_btn_hover: mix(send_btn, Color32::WHITE, 0.10),
        badge_bg: mix(bg, text_strong, 0.32),
    }
}

fn slate_theme() -> Theme {
    Theme {
        id: "slate",
        label: "Slate",
        tagline: "Стальной и голубой",
        is_light: false,
        page_bg: Color32::from_rgb(0x1e, 0x27, 0x2f),
        bg: Color32::from_rgb(0x18, 0x20, 0x26),
        panel: Color32::from_rgb(0x24, 0x2e, 0x36),
        card: Color32::from_rgb(0x24, 0x2e, 0x36),
        card2: Color32::from_rgb(0x2a, 0x35, 0x3e),
        code_bg: Color32::from_rgb(0x1b, 0x24, 0x2b),
        border: Color32::from_rgb(0x37, 0x43, 0x4c),
        border_strong: Color32::from_rgb(0x56, 0x64, 0x70),
        text_strong: Color32::from_rgb(0xee, 0xf2, 0xf6),
        text_muted: Color32::from_rgb(0xc1, 0xc9, 0xd0),
        text_faint: Color32::from_rgb(0xae, 0xb8, 0xc0),
        meta_gray: Color32::from_rgb(0x8e, 0x99, 0xa3),
        accent: Color32::from_rgb(0xa5, 0xd2, 0xdd),
        accent_hover: Color32::from_rgb(0xbc, 0xe2, 0xec),
        on_accent: Color32::from_rgb(0x0c, 0x16, 0x1d),
        interactive: Color32::from_rgb(0x9b, 0xe3, 0xf5),
        tab_active_bg: Color32::from_rgb(0x33, 0x40, 0x4a),
        pill_bg: Color32::from_rgb(0x24, 0x2e, 0x36),
        pill_bg_hover: Color32::from_rgb(0x2a, 0x35, 0x3e),
        hover_overlay: Color32::from_rgba_unmultiplied(0xff, 0xff, 0xff, 16),
        success: Color32::from_rgb(0x9e, 0xdd, 0xb4),
        warning: Color32::from_rgb(0xf2, 0xcd, 0x86),
        danger: Color32::from_rgb(0xff, 0xa3, 0xb3),
        error_red: Color32::from_rgb(0xf2, 0x70, 0x70),
        track: Color32::from_rgb(0x2c, 0x37, 0x41),
        user_bubble: Color32::from_rgb(0x29, 0x34, 0x3d),
        guide_line: mix(
            Color32::from_rgb(0x19, 0x22, 0x2a),
            Color32::from_rgb(0xee, 0xf2, 0xf6),
            0.14,
        ),
        send_btn: Color32::from_rgb(0xba, 0xdf, 0xe9),
        send_btn_hover: Color32::from_rgb(0xcd, 0xe9, 0xf1),
        badge_bg: Color32::from_rgb(0x5f, 0x66, 0x6e),
    }
}

/// LUMINA light themes: paper-white surfaces, ink text and a saturated accent
/// that stays legible as a text colour on a bright background.
fn light_theme(
    id: &'static str,
    label: &'static str,
    tagline: &'static str,
    page_bg: Color32,
    bg: Color32,
    accent: Color32,
) -> Theme {
    let text_strong = Color32::from_rgb(0x1a, 0x1f, 0x24);
    let card = mix(bg, text_strong, 0.035);
    let card2 = mix(bg, text_strong, 0.07);
    let border = mix(bg, text_strong, 0.105);
    let border_strong = mix(bg, text_strong, 0.30);
    let text_muted = mix(text_strong, bg, 0.25);
    let text_faint = mix(text_strong, bg, 0.36);
    let meta_gray = text_faint;
    Theme {
        id,
        label,
        tagline,
        is_light: true,
        page_bg,
        bg,
        panel: card,
        card,
        card2,
        code_bg: mix(bg, text_strong, 0.055),
        border,
        border_strong,
        text_strong,
        text_muted,
        text_faint,
        meta_gray,
        accent,
        accent_hover: mix(accent, Color32::BLACK, 0.14),
        on_accent: Color32::from_rgb(0xff, 0xff, 0xff),
        interactive: mix(accent, Color32::BLACK, 0.08),
        tab_active_bg: mix(card, text_strong, 0.075),
        pill_bg: card,
        pill_bg_hover: card2,
        hover_overlay: Color32::from_rgba_unmultiplied(0x00, 0x00, 0x00, 14),
        success: Color32::from_rgb(0x1c, 0x8a, 0x55),
        warning: Color32::from_rgb(0xb0, 0x74, 0x0c),
        danger: Color32::from_rgb(0xc4, 0x3d, 0x4b),
        error_red: Color32::from_rgb(0xd0, 0x3f, 0x3f),
        track: mix(bg, text_strong, 0.09),
        user_bubble: mix(card, text_strong, 0.04),
        guide_line: mix(bg, text_strong, 0.14),
        send_btn: accent,
        send_btn_hover: mix(accent, Color32::BLACK, 0.14),
        badge_bg: mix(bg, text_strong, 0.18),
    }
}

pub fn themes() -> &'static [Theme] {
    static CELL: OnceLock<Vec<Theme>> = OnceLock::new();
    CELL.get_or_init(|| {
        vec![
            // LUMINA 1.1 base theme: graphite surfaces with a fresh mint accent.
            theme_seed(
                "carbon",
                "Carbon Mint",
                "Графит и свежая мята",
                Color32::from_rgb(21, 22, 22),
                Color32::from_rgb(29, 31, 31),
                Color32::from_rgb(159, 207, 186),
            ),
            slate_theme(),
            theme_seed(
                "espresso",
                "Espresso",
                "Кофе и карамель",
                Color32::from_rgb(0x1b, 0x14, 0x10),
                Color32::from_rgb(0x21, 0x19, 0x14),
                Color32::from_rgb(0xdf, 0xbb, 0x8b),
            ),
            theme_seed(
                "oxblood",
                "Oxblood",
                "Бордо и роза",
                Color32::from_rgb(0x1a, 0x0f, 0x12),
                Color32::from_rgb(0x22, 0x13, 0x18),
                Color32::from_rgb(0xf0, 0xa7, 0xb8),
            ),
            theme_seed(
                "aurora",
                "Aurora",
                "Индиго и фиалка",
                Color32::from_rgb(0x14, 0x13, 0x24),
                Color32::from_rgb(0x10, 0x10, 0x1c),
                Color32::from_rgb(0xb6, 0xa4, 0xff),
            ),
            theme_seed(
                "phosphor",
                "Phosphor",
                "Тёмная хвоя",
                Color32::from_rgb(0x0d, 0x19, 0x12),
                Color32::from_rgb(0x0b, 0x16, 0x0f),
                Color32::from_rgb(0x91, 0xe9, 0xa3),
            ),
            theme_seed(
                "midnight",
                "Midnight",
                "Холодный графит и лунный свет",
                Color32::from_rgb(19, 20, 23),
                Color32::from_rgb(27, 29, 33),
                Color32::from_rgb(167, 190, 224),
            ),
            // New in the Shield Protocol 2.1 update: Graphite, Neon, Obsidian.
            theme_seed(
                "graphite",
                "Graphite",
                "Уголь и серебро",
                Color32::from_rgb(0x19, 0x1a, 0x1d),
                Color32::from_rgb(0x14, 0x15, 0x17),
                Color32::from_rgb(0xd4, 0xd6, 0xdc),
            ),
            theme_seed(
                "neon",
                "Neon",
                "Яркая фуксия",
                Color32::from_rgb(0x1d, 0x12, 0x26),
                Color32::from_rgb(0x17, 0x0e, 0x1e),
                Color32::from_rgb(0xf6, 0xa2, 0xe1),
            ),
            theme_seed(
                "obsidian",
                "Obsidian",
                "Глубокий чёрный",
                Color32::from_rgb(0x16, 0x17, 0x19),
                Color32::from_rgb(0x10, 0x11, 0x12),
                Color32::from_rgb(0xec, 0xe5, 0xdb),
            ),
            // LUMINA 1.1 additions.
            theme_seed(
                "cherry",
                "Cherry",
                "Вишня и графит",
                Color32::from_rgb(0x18, 0x0e, 0x11),
                Color32::from_rgb(0x1f, 0x12, 0x16),
                Color32::from_rgb(0xff, 0x7d, 0x8f),
            ),
            theme_seed(
                "forest",
                "Forest",
                "Хвоя и нефрит",
                Color32::from_rgb(0x0a, 0x13, 0x0f),
                Color32::from_rgb(0x0e, 0x19, 0x14),
                Color32::from_rgb(0x86, 0xdb, 0xa0),
            ),
            theme_seed(
                "amethyst",
                "Amethyst",
                "Аметист и лаванда",
                Color32::from_rgb(0x12, 0x0e, 0x1c),
                Color32::from_rgb(0x17, 0x12, 0x24),
                Color32::from_rgb(0xb7, 0x9b, 0xff),
            ),
            theme_seed(
                "sunset",
                "Sunset",
                "Тёплый закат",
                Color32::from_rgb(0x18, 0x10, 0x0e),
                Color32::from_rgb(0x1e, 0x14, 0x11),
                Color32::from_rgb(0xff, 0xa0, 0x70),
            ),
            theme_seed(
                "oled",
                "OLED",
                "Чёрный и белый",
                Color32::from_rgb(0x00, 0x00, 0x00),
                Color32::from_rgb(0x00, 0x00, 0x00),
                Color32::from_rgb(0xff, 0xff, 0xff),
            ),
            // LUMINA light set: Porcelain, Sakura, Arctic, Moonlight.
            light_theme(
                "porcelain",
                "Porcelain",
                "Фарфор и олива",
                Color32::from_rgb(231, 233, 235),
                Color32::from_rgb(244, 246, 248),
                Color32::from_rgb(75, 101, 17),
            ),
            light_theme(
                "sakura",
                "Sakura",
                "Сакура и шёлк",
                Color32::from_rgb(0xf6, 0xec, 0xef),
                Color32::from_rgb(0xff, 0xfa, 0xfb),
                Color32::from_rgb(0xc2, 0x3a, 0x6b),
            ),
            light_theme(
                "arctic",
                "Arctic",
                "Арктика и лёд",
                Color32::from_rgb(0xe8, 0xef, 0xf7),
                Color32::from_rgb(0xf9, 0xfb, 0xff),
                Color32::from_rgb(0x1f, 0x63, 0xc4),
            ),
            light_theme(
                "moonlight",
                "Moonlight",
                "Лунный фиолет",
                Color32::from_rgb(0xee, 0xed, 0xf8),
                Color32::from_rgb(0xfa, 0xf9, 0xff),
                Color32::from_rgb(0x5a, 0x48, 0xc8),
            ),
        ]
    })
    .as_slice()
}

static ACTIVE_THEME: AtomicUsize = AtomicUsize::new(0);

fn active_theme_index() -> usize {
    let idx = ACTIVE_THEME.load(std::sync::atomic::Ordering::Relaxed);
    idx.min(themes().len().saturating_sub(1))
}

pub fn theme() -> &'static Theme {
    let index = ACTIVE_THEME.load(std::sync::atomic::Ordering::Relaxed);
    themes().get(index).unwrap_or_else(|| winter::palette())
}

pub fn active_theme_id() -> &'static str {
    theme().id
}

pub fn active_theme_label() -> &'static str {
    theme().label
}

/// True when the active LUMINA theme uses light paper surfaces.
pub fn is_light() -> bool {
    theme().is_light
}

pub fn set_theme(id: &str) -> bool {
    if id == winter::ID {
        ACTIVE_THEME.store(themes().len(), std::sync::atomic::Ordering::Relaxed);
        return true;
    }
    if let Some(i) = themes().iter().position(|t| t.id == id) {
        ACTIVE_THEME.store(i, std::sync::atomic::Ordering::Relaxed);
        true
    } else {
        false
    }
}

fn page_bg() -> Color32 {
    theme().page_bg
}
fn bg() -> Color32 {
    theme().bg
}
fn panel() -> Color32 {
    theme().panel
}
fn card() -> Color32 {
    theme().card
}
fn card2() -> Color32 {
    theme().card2
}
fn code_bg() -> Color32 {
    theme().code_bg
}
fn border() -> Color32 {
    theme().border
}
fn border_strong() -> Color32 {
    theme().border_strong
}
fn text_strong() -> Color32 {
    theme().text_strong
}
fn text_muted() -> Color32 {
    theme().text_muted
}
fn text_faint() -> Color32 {
    theme().text_faint
}
fn meta_gray() -> Color32 {
    theme().meta_gray
}
fn accent() -> Color32 {
    theme().accent
}
fn accent_hover() -> Color32 {
    theme().accent_hover
}
fn on_accent() -> Color32 {
    theme().on_accent
}
fn interactive() -> Color32 {
    theme().interactive
}
fn tab_active_bg() -> Color32 {
    theme().tab_active_bg
}
fn pill_bg() -> Color32 {
    theme().pill_bg
}
fn pill_bg_hover() -> Color32 {
    theme().pill_bg_hover
}
fn hover_overlay() -> Color32 {
    theme().hover_overlay
}
fn success() -> Color32 {
    theme().success
}
fn warning() -> Color32 {
    theme().warning
}
fn danger() -> Color32 {
    theme().danger
}
fn error_red() -> Color32 {
    theme().error_red
}
fn track() -> Color32 {
    theme().track
}
fn user_bubble() -> Color32 {
    theme().user_bubble
}
fn guide_line() -> Color32 {
    theme().guide_line
}
fn send_btn() -> Color32 {
    theme().send_btn
}
fn send_btn_hover() -> Color32 {
    theme().send_btn_hover
}
fn badge_bg() -> Color32 {
    theme().badge_bg
}

// ---------------------------------------------------------------------------
// Appearance + companion preferences (appearance.json)
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq)]
struct AppPrefs {
    theme: String,
    star: bool,
    sounds: bool,
    motion: bool,
    /// Companion crystal color (Sapphire, Ruby, Diamond, ...). Extracted from
    /// the Shield Protocol 2.1 "Star, sounds & motion" settings.
    star_color: String,
    /// Custom crystal color as `#rrggbb` (active when `star_color == "custom"`).
    star_custom_color: String,
    // ---- Full "Star, sounds & motion" settings (Shield Protocol 2.1) ----
    star_name: String,
    star_size: String,
    star_personality: String,
    star_chattiness: String,
    star_wander: String,
    star_comments: bool,
    star_events: bool,
    star_eyes: bool,
    star_pixel: bool,
    star_mood_glow: bool,
    star_seasonal: bool,
    winter_always: bool,
    winter_lights: bool,
    star_snow_pile: bool,
    star_hat_auto: bool,
    sounds_ui: bool,
    sounds_pet: bool,
    sounds_volume: u8,
    sounds_pack: String,
    motion_style: String,
    motion_respect: bool,
    star_x: Option<f32>,
    star_y: Option<f32>,
}

impl Default for AppPrefs {
    fn default() -> Self {
        Self {
            theme: "carbon".to_string(),
            star: true,
            sounds: true,
            motion: true,
            star_color: "sapphire".to_string(),
            star_custom_color: STAR_CUSTOM_DEFAULT.to_string(),
            star_name: String::new(),
            star_size: "medium".to_string(),
            star_personality: "playful".to_string(),
            star_chattiness: "normal".to_string(),
            star_wander: "normal".to_string(),
            star_comments: true,
            star_events: true,
            star_eyes: true,
            star_pixel: false,
            star_mood_glow: true,
            star_seasonal: true,
            winter_always: false,
            winter_lights: true,
            star_snow_pile: true,
            star_hat_auto: true,
            sounds_ui: true,
            sounds_pet: true,
            sounds_volume: 55,
            sounds_pack: "crystal".to_string(),
            motion_style: "balanced".to_string(),
            motion_respect: true,
            star_x: None,
            star_y: None,
        }
    }
}

/// Star pet colors from the update: (id, Russian label, suggested theme, glow).
/// `sapphire` has no theme suggestion (it unlocks the Midnight easter egg).
const STAR_COLORS: &[(&str, &str, &str, u32)] = &[
    ("sapphire", "Сапфир", "", 0x3a66ff),
    ("ruby", "Рубин", "oxblood", 0xff3d6e),
    ("diamond", "Алмаз", "slate", 0xa9c6ff),
    ("amethyst", "Аметист", "aurora", 0xa855f7),
    ("gold", "Золото", "espresso", 0xfbbf24),
    ("emerald", "Изумруд", "phosphor", 0x2bd98a),
    ("magenta", "Маджента", "neon", 0xf45bd6),
    ("onyx", "Оникс", "obsidian", 0x7f8bc4),
];

const STAR_SIZES: &[(&str, &str)] = &[
    ("small", "Маленькая"),
    ("medium", "Средняя"),
    ("large", "Большая"),
];
const STAR_PERSONALITIES: &[(&str, &str)] = &[
    ("playful", "Игривый"),
    ("chill", "Спокойный"),
    ("dramatic", "Драматичный"),
    ("rude", "Грубиян"),
    ("tsundere", "Цундере"),
];
const STAR_CHATTINESS: &[(&str, &str)] = &[
    ("quiet", "Молчаливая"),
    ("normal", "Обычная"),
    ("chatty", "Болтливая"),
];
const STAR_WANDER_RATES: &[(&str, &str)] = &[
    ("off", "Выкл"),
    ("rare", "Редко"),
    ("normal", "Обычно"),
    ("often", "Часто"),
];
const STAR_SOUND_PACKS: &[(&str, &str)] = &[
    ("crystal", "Кристалл"),
    ("velvet", "Бархат"),
    ("bubble", "Пузырьки"),
    ("digital", "Цифровой"),
    ("mechanical", "Механика"),
    ("arcade", "Аркада"),
];
const STAR_MOTION_STYLES: &[(&str, &str)] = &[
    ("subtle", "Деликатный"),
    ("balanced", "Сбалансированный"),
    ("playful", "Игривый"),
];

fn star_size_px(id: &str) -> f32 {
    match id {
        "small" => 88.0,
        "large" => 136.0,
        _ => 112.0,
    }
}

fn opt_label(list: &[(&'static str, &'static str)], id: &str) -> &'static str {
    list.iter().find(|e| e.0 == id).map(|e| e.1).unwrap_or("")
}

fn cycle_opt(list: &[(&'static str, &'static str)], cur: &str) -> String {
    let idx = list.iter().position(|e| e.0 == cur).unwrap_or(0);
    list[(idx + 1) % list.len()].0.to_string()
}

fn star_color_entry(id: &str) -> &'static (&'static str, &'static str, &'static str, u32) {
    STAR_COLORS
        .iter()
        .find(|c| c.0 == id)
        .unwrap_or(&STAR_COLORS[0])
}

/// Default pick for the "Свой цвет" swatch.
const STAR_CUSTOM_DEFAULT: &str = "#22d3ee";

/// Quick picks shown inside the custom color editor.
const STAR_CUSTOM_PALETTE: &[&str] = &[
    "#22d3ee", "#38bdf8", "#6366f1", "#a855f7", "#f472b6", "#fb7185",
    "#f97316", "#facc15", "#a3e635", "#34d399", "#e2e8f0", "#94a3b8",
];

fn parse_hex_color(s: &str) -> Option<(u8, u8, u8)> {
    let t = s.trim().trim_start_matches('#');
    let full: String = match t.len() {
        3 => t.chars().flat_map(|c| [c, c]).collect(),
        6 => t.to_string(),
        _ => return None,
    };
    if !full.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let r = u8::from_str_radix(&full[0..2], 16).ok()?;
    let g = u8::from_str_radix(&full[2..4], 16).ok()?;
    let b = u8::from_str_radix(&full[4..6], 16).ok()?;
    Some((r, g, b))
}

fn normalize_hex_color(s: &str) -> Option<String> {
    let (r, g, b) = parse_hex_color(s)?;
    Some(format!("#{:02x}{:02x}{:02x}", r, g, b))
}

fn hex_to_color32(s: &str) -> Color32 {
    let (r, g, b) = parse_hex_color(s).unwrap_or((0x22, 0xd3, 0xee));
    Color32::from_rgb(r, g, b)
}

fn hsv_from_hex(s: &str) -> (f32, f32, f32) {
    let (r, g, b) = parse_hex_color(s).unwrap_or((0x22, 0xd3, 0xee));
    let (h, sat, v) = rgb_to_hsv(r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0);
    (h * 360.0, sat, v)
}

fn hex_from_hsv(h_deg: f32, s: f32, v: f32) -> String {
    let (r, g, b) = hsv_to_rgb(h_deg / 360.0, s.clamp(0.0, 1.0), v.clamp(0.0, 1.0));
    format!(
        "#{:02x}{:02x}{:02x}",
        (r * 255.0).round().clamp(0.0, 255.0) as u8,
        (g * 255.0).round().clamp(0.0, 255.0) as u8,
        (b * 255.0).round().clamp(0.0, 255.0) as u8
    )
}

/// Aura / swatch color for a preset or the custom pick.
fn star_color_tint_c(id: &str, custom: &str) -> Color32 {
    if id == "custom" {
        return hex_to_color32(custom);
    }
    let hex = star_color_entry(id).3;
    Color32::from_rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

#[allow(dead_code)]
fn star_color_tint(id: &str) -> Color32 {
    star_color_tint_c(id, STAR_CUSTOM_DEFAULT)
}

// ---------------------------------------------------------------------------
// Star pet art (extracted from olliEcode-Shield-Protocol-Setup.exe)
// ---------------------------------------------------------------------------

const STAR_PET_DIM: usize = 384;
static STAR_PET_RGBA: &[u8] = include_bytes!("../assets/star_pet.rgba");
static STAR_PHRASES_JSON: &str = include_str!("../assets/star_phrases.json");

/// Reference sapphire base hue in degrees (median of the artwork).
const STAR_BASE_HUE: f32 = 237.0;

fn rgb_to_hsv(r: f32, g: f32, b: f32) -> (f32, f32, f32) {
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let d = max - min;
    let h = if d <= 1e-6 {
        0.0
    } else if (max - r).abs() <= 1e-6 {
        ((g - b) / d).rem_euclid(6.0) / 6.0
    } else if (max - g).abs() <= 1e-6 {
        ((b - r) / d + 2.0) / 6.0
    } else {
        ((r - g) / d + 4.0) / 6.0
    };
    let s = if max <= 1e-6 { 0.0 } else { d / max };
    (h, s, max)
}

fn hsv_to_rgb(h: f32, s: f32, v: f32) -> (f32, f32, f32) {
    let h = h.rem_euclid(1.0);
    let i = (h * 6.0).floor() as i32;
    let f = h * 6.0 - i as f32;
    let p = v * (1.0 - s);
    let q = v * (1.0 - f * s);
    let t = v * (1.0 - (1.0 - f) * s);
    match i.rem_euclid(6) {
        0 => (v, t, p),
        1 => (q, v, p),
        2 => (p, v, t),
        3 => (p, q, v),
        4 => (t, p, v),
        _ => (v, p, q),
    }
}

/// Crystal tint recipe: target hue (degrees), saturation / brightness
/// multipliers and contrast around mid-grey. `None` keeps the reference
/// sapphire artwork untouched.
fn star_tint_recipe(id: &str) -> Option<(f32, f32, f32, f32)> {
    let (hex, sat, bright, contrast): (&str, f32, f32, f32) = match id {
        "ruby" => ("#ff3d6e", 1.08, 0.98, 1.0),
        "diamond" => ("#cfe4ff", 0.34, 1.12, 1.04),
        "amethyst" => ("#a855f7", 1.05, 0.98, 1.0),
        "gold" => ("#fbbf24", 1.08, 1.02, 1.0),
        "emerald" => ("#16a97a", 0.90, 0.90, 1.03),
        "magenta" => ("#f45bd6", 1.02, 0.98, 1.0),
        "onyx" => ("#6b7bb8", 0.55, 0.62, 1.10),
        _ => return None,
    };
    let (r, g, b) = parse_hex_color(hex)?;
    let (h, _, _) = rgb_to_hsv(r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0);
    Some((h * 360.0, sat, bright, contrast))
}

/// Recipe for an arbitrary hex pick: the crystal adopts the hue of the color
/// while keeping the facet depth, glints and highlights of the artwork.
fn custom_star_recipe(hex: &str) -> (f32, f32, f32, f32) {
    let (h_deg, s, v) = hsv_from_hex(hex);
    let sat_mul = if s < 0.12 {
        0.35
    } else {
        (s / 0.86).clamp(0.28, 1.30)
    };
    let bright = if s < 0.20 {
        (v / 0.92 * 1.05).clamp(0.80, 1.20)
    } else {
        (v / 0.95).clamp(0.62, 1.15)
    };
    (h_deg, sat_mul, bright, 1.02)
}

/// Shift the sapphire reference art to `hue_deg` and apply the recipe.
fn tint_star_recipe(hue_deg: f32, sat_mul: f32, bright: f32, contrast: f32) -> Vec<u8> {
    let hue_shift = (hue_deg - STAR_BASE_HUE) / 360.0;
    let mut out = STAR_PET_RGBA.to_vec();
    for px in out.chunks_exact_mut(4) {
        if px[3] == 0 {
            continue;
        }
        let (h, s, v) = rgb_to_hsv(
            px[0] as f32 / 255.0,
            px[1] as f32 / 255.0,
            px[2] as f32 / 255.0,
        );
        let h = (h + hue_shift).rem_euclid(1.0);
        let s = (s * sat_mul).clamp(0.0, 1.0);
        let v = (v * bright).clamp(0.0, 1.0);
        let (r, g, b) = hsv_to_rgb(h, s, v);
        let adj = |x: f32| -> u8 {
            let c = (x - 0.5) * contrast + 0.5;
            (c.clamp(0.0, 1.0) * 255.0).round() as u8
        };
        px[0] = adj(r);
        px[1] = adj(g);
        px[2] = adj(b);
    }
    out
}

fn tint_star_rgba(id: &str) -> Vec<u8> {
    match star_tint_recipe(id) {
        Some((h, s, b, c)) => tint_star_recipe(h, s, b, c),
        None => STAR_PET_RGBA.to_vec(),
    }
}

fn tint_star_rgba_custom(hex: &str) -> Vec<u8> {
    let (h, s, b, c) = custom_star_recipe(hex);
    tint_star_recipe(h, s, b, c)
}

fn app_data_dir() -> std::path::PathBuf {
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

fn appearance_path() -> std::path::PathBuf {
    app_data_dir().join("appearance.json")
}

/// Human-readable data folder for UI hints (Windows: %APPDATA%\DR1XXCode,
/// Linux/macOS: ~/.config/DR1XXCode).
fn data_dir_display() -> String {
    if cfg!(windows) {
        "%APPDATA%\\DR1XXCode".to_string()
    } else {
        "~/.config/DR1XXCode".to_string()
    }
}

fn load_prefs() -> AppPrefs {
    let mut p = AppPrefs::default();
    let Ok(text) = std::fs::read_to_string(appearance_path()) else {
        return p;
    };
    let Ok(v) = serde_json::from_str::<Value>(&text) else {
        return p;
    };
    if let Some(t) = v.get("theme").and_then(|x| x.as_str()) {
        if themes().iter().any(|th| th.id == t) {
            p.theme = t.to_string();
        }
        // LUMINA migration: files saved before the redesign carry no theme_v2
        // marker. Their "slate" was the old default, so move them to the new
        // default "carbon". Choosing Slate manually afterwards persists it.
        let v2_marker = v.get("theme_v2").and_then(|x| x.as_u64()).unwrap_or(0);
        if t == "slate" && v2_marker == 0 {
            p.theme = "carbon".to_string();
        }
    }
    if let Some(b) = v.get("star").and_then(|x| x.as_bool()) {
        p.star = b;
    }
    if let Some(b) = v.get("sounds").and_then(|x| x.as_bool()) {
        p.sounds = b;
    }
    if let Some(b) = v.get("motion").and_then(|x| x.as_bool()) {
        p.motion = b;
    }
    if let Some(h) = v.get("star_custom_color").and_then(|x| x.as_str()) {
        if let Some(norm) = normalize_hex_color(h) {
            p.star_custom_color = norm;
        }
    }
    if let Some(c) = v.get("star_color").and_then(|x| x.as_str()) {
        if STAR_COLORS.iter().any(|s| s.0 == c) || c == "custom" {
            p.star_color = c.to_string();
        }
    }
    if let Some(n) = v.get("star_name").and_then(|x| x.as_str()) {
        p.star_name = n.chars().take(20).collect();
    }
    let pick = |key: &str, list: &[(&str, &str)], cur: &mut String| {
        if let Some(x) = v.get(key).and_then(|x| x.as_str()) {
            if list.iter().any(|e| e.0 == x) {
                *cur = x.to_string();
            }
        }
    };
    pick("star_size", STAR_SIZES, &mut p.star_size);
    pick("star_personality", STAR_PERSONALITIES, &mut p.star_personality);
    pick("star_chattiness", STAR_CHATTINESS, &mut p.star_chattiness);
    pick("star_wander", STAR_WANDER_RATES, &mut p.star_wander);
    pick("sounds_pack", STAR_SOUND_PACKS, &mut p.sounds_pack);
    if v.get("sounds_pack").and_then(|x| x.as_str()) == Some("soft") {
        p.sounds_pack = "velvet".to_string(); // legacy alias of Бархат
    }
    pick("motion_style", STAR_MOTION_STYLES, &mut p.motion_style);
    let flag = |key: &str, cur: &mut bool| {
        if let Some(b) = v.get(key).and_then(|x| x.as_bool()) {
            *cur = b;
        }
    };
    flag("star_comments", &mut p.star_comments);
    flag("star_events", &mut p.star_events);
    flag("star_eyes", &mut p.star_eyes);
    flag("star_pixel", &mut p.star_pixel);
    flag("star_mood_glow", &mut p.star_mood_glow);
    flag("star_seasonal", &mut p.star_seasonal);
    flag("winter_always", &mut p.winter_always);
    flag("winter_lights", &mut p.winter_lights);
    flag("star_snow_pile", &mut p.star_snow_pile);
    flag("star_hat_auto", &mut p.star_hat_auto);
    flag("sounds_ui", &mut p.sounds_ui);
    flag("sounds_pet", &mut p.sounds_pet);
    flag("motion_respect", &mut p.motion_respect);
    if let Some(n) = v.get("sounds_volume").and_then(|x| x.as_u64()) {
        p.sounds_volume = n.min(100) as u8;
    }
    if let Some(x) = v.get("star_x").and_then(|x| x.as_f64()) {
        p.star_x = Some(x as f32);
    }
    if let Some(y) = v.get("star_y").and_then(|x| x.as_f64()) {
        p.star_y = Some(y as f32);
    }
    p
}

fn save_prefs(p: &AppPrefs) {
    let path = appearance_path();
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let v = serde_json::json!({
        "theme": p.theme,
        "theme_v2": 1,
        "star": p.star,
        "sounds": p.sounds,
        "motion": p.motion,
        "star_color": p.star_color,
        "star_custom_color": p.star_custom_color,
        "star_name": p.star_name,
        "star_size": p.star_size,
        "star_personality": p.star_personality,
        "star_chattiness": p.star_chattiness,
        "star_wander": p.star_wander,
        "star_comments": p.star_comments,
        "star_events": p.star_events,
        "star_eyes": p.star_eyes,
        "star_pixel": p.star_pixel,
        "star_mood_glow": p.star_mood_glow,
        "star_seasonal": p.star_seasonal,
        "winter_always": p.winter_always,
        "winter_lights": p.winter_lights,
        "star_snow_pile": p.star_snow_pile,
        "star_hat_auto": p.star_hat_auto,
        "sounds_ui": p.sounds_ui,
        "sounds_pet": p.sounds_pet,
        "sounds_volume": p.sounds_volume,
        "sounds_pack": p.sounds_pack,
        "motion_style": p.motion_style,
        "motion_respect": p.motion_respect,
        "star_x": p.star_x,
        "star_y": p.star_y,
    });
    let _ = std::fs::write(
        &path,
        serde_json::to_string_pretty(&v).unwrap_or_default(),
    );
}

// ---------------------------------------------------------------------------
// Cross-platform helpers: open URL, notification sound
// ---------------------------------------------------------------------------

fn open_url(url: &str) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let _ = std::process::Command::new("cmd")
            .args(["/c", "start", "", url])
            .creation_flags(0x0800_0000)
            .spawn();
    }
    #[cfg(target_os = "macos")]
    {
        let _ = std::process::Command::new("open").arg(url).spawn();
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let _ = std::process::Command::new("xdg-open").arg(url).spawn();
    }
    #[cfg(not(any(windows, target_os = "macos", unix)))]
    {
        let _ = url;
    }
}

fn font_semibold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("semibold".into()))
}

fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let f = |x: u8, y: u8| -> u8 { (x as f32 + (y as f32 - x as f32) * t).round() as u8 };
    Color32::from_rgb(f(a.r(), b.r()), f(a.g(), b.g()), f(a.b(), b.b()))
}

fn alpha(c: Color32, a: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), a)
}

/// Ink hairline: light-alpha on dark themes, dark-alpha on light themes.
fn ink_line(a: u8) -> Color32 {
    alpha(text_strong(), a)
}

/// Slate border used by code/tool cards, adapted for light surfaces.
fn slate_line(a: u8) -> Color32 {
    if is_light() {
        alpha(text_strong(), ((a as f32) * 0.55) as u8)
    } else {
        Color32::from_rgba_unmultiplied(59, 65, 71, a)
    }
}

// ---------------------------------------------------------------------------
// Category metadata
// ---------------------------------------------------------------------------

fn cat_meta(id: &str) -> (&'static str, &'static str, Color32) {
    match id {
        "files" => ("Файлы", "Файлы", Color32::from_rgb(0x6f, 0x8d, 0xf7)),
        "reasoning" => ("Мышление", "Мышление", Color32::from_rgb(0xc9, 0x95, 0x3f)),
        "shell" => ("Терминал", "Терминал", Color32::from_rgb(0x2f, 0xa6, 0x6a)),
        "compaction" => ("Чекпоинт", "Чекпоинт", Color32::from_rgb(0x5b, 0x7d, 0x8c)),
        "media" => ("Изображения", "Картинки", Color32::from_rgb(0xd9, 0x82, 0x4b)),
        "codemode" => ("Code Mode", "Code Mode", Color32::from_rgb(0x7c, 0x83, 0xe8)),
        "chat" => ("Сообщения", "Сообщения", Color32::from_rgb(0x9a, 0xa0, 0xaa)),
        "cm_catalog" => ("Каталог инструментов", "Инструменты", Color32::from_rgb(0x4f, 0x7d, 0xe0)),
        "baseline" => ("Система", "Система", Color32::from_rgb(0x82, 0x89, 0x96)),
        "skills" => ("Навыки", "Навыки", Color32::from_rgb(0xc0, 0x6b, 0xb5)),
        "agents_global" => ("AGENTS.md (глобальные)", "AGENTS.md", Color32::from_rgb(0xd7, 0x84, 0x48)),
        "agents_local" => ("AGENTS.md (проект)", "AGENTS.md", Color32::from_rgb(0xcf, 0xb0, 0x4a)),
        "agents" => ("Субагенты", "Субагенты", Color32::from_rgb(0x9a, 0x7d, 0xd8)),
        "mcp" => ("Инструкции MCP", "MCP", Color32::from_rgb(0x3f, 0xa9, 0xb8)),
        "notices" => ("Служебные", "Служебные", Color32::from_rgb(0x7d, 0x87, 0x96)),
        "unattributed" => ("Нераспределённое", "Прочее", Color32::from_rgb(0x6f, 0x74, 0x7d)),
        "free" => ("Свободно", "Свободно", Color32::from_rgb(0x55, 0x58, 0x5f)),
        "reserve" => ("Резерв", "Резерв", Color32::from_rgb(0xe3, 0xb3, 0x54)),
        _ => ("Прочее", "Прочее", Color32::from_rgb(0x8a, 0x8f, 0x98)),
    }
}

fn is_settings_cat(id: &str) -> bool {
    matches!(
        id,
        "cm_catalog" | "baseline" | "skills" | "agents_global" | "agents_local" | "mcp" | "notices"
    )
}

// ---------------------------------------------------------------------------
// Setup
// ---------------------------------------------------------------------------

const INTER_REGULAR: &[u8] = include_bytes!("../assets/Inter-Regular.ttf");
const INTER_BOLD: &[u8] = include_bytes!("../assets/Inter-Bold.ttf");

fn setup_style(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    fonts.font_data.insert(
        "inter".to_owned(),
        std::sync::Arc::new(egui::FontData::from_static(INTER_REGULAR)),
    );
    fonts.font_data.insert(
        "inter_bold".to_owned(),
        std::sync::Arc::new(egui::FontData::from_static(INTER_BOLD)),
    );
    fonts
        .families
        .entry(FontFamily::Proportional)
        .or_default()
        .insert(0, "inter".to_owned());
    // fw 530-650 in the Electron UI: egui has no synthetic bold, so medium /
    // semibold labels use the embedded Inter Bold family.
    fonts.families.insert(
        FontFamily::Name("semibold".into()),
        vec!["inter_bold".to_owned(), "inter".to_owned()],
    );
    if let Ok(bytes) = std::fs::read("C:\\Windows\\Fonts\\consola.ttf") {
        fonts.font_data.insert(
            "consolas".to_owned(),
            std::sync::Arc::new(egui::FontData::from_owned(bytes)),
        );
        fonts
            .families
            .entry(FontFamily::Monospace)
            .or_default()
            .insert(0, "consolas".to_owned());
    }
    fonts
        .families
        .entry(FontFamily::Monospace)
        .or_default()
        .push("inter".to_owned());
    ctx.set_fonts(fonts);

    apply_palette(ctx);
}

fn apply_palette(ctx: &egui::Context) {
    ctx.set_theme(if is_light() {
        egui::ThemePreference::Light
    } else {
        egui::ThemePreference::Dark
    });
    let mut style = (*ctx.global_style()).clone();
    style.spacing.item_spacing = egui::vec2(8.0, 6.0);
    style.spacing.button_padding = egui::vec2(10.0, 5.0);
    style.spacing.scroll.bar_width = 10.0;
    style.spacing.window_margin = egui::Margin::same(14);
    style.spacing.interact_size.y = 26.0;
    let mut v = if is_light() {
        egui::Visuals::light()
    } else {
        egui::Visuals::dark()
    };
    v.weak_text_color = Some(text_faint());
    v.override_text_color = Some(text_strong());
    v.panel_fill = bg();
    v.window_fill = card();
    v.extreme_bg_color = code_bg();
    v.faint_bg_color = card();
    v.window_stroke = Stroke::new(1.0, border());
    v.window_corner_radius = 14.into();
    v.menu_corner_radius = 10.0.into();
    v.selection.bg_fill = mix(bg(), accent(), 0.30);
    v.selection.stroke = Stroke::new(1.0, accent());
    v.hyperlink_color = interactive();
    v.widgets.noninteractive.bg_fill = card();
    v.widgets.noninteractive.weak_bg_fill = card();
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, border());
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0, text_muted());
    v.widgets.inactive.bg_fill = card();
    v.widgets.inactive.weak_bg_fill = card2();
    v.widgets.inactive.bg_stroke = Stroke::new(1.0, border());
    v.widgets.inactive.fg_stroke = Stroke::new(1.0, text_strong());
    v.widgets.hovered.bg_fill = card2();
    v.widgets.hovered.weak_bg_fill = card2();
    v.widgets.hovered.bg_stroke = Stroke::new(1.0, border_strong());
    v.widgets.hovered.fg_stroke = Stroke::new(1.0, text_strong());
    v.widgets.active.bg_fill = mix(card2(), accent(), 0.16);
    v.widgets.active.weak_bg_fill = mix(card2(), accent(), 0.16);
    v.widgets.active.bg_stroke = Stroke::new(1.0, accent());
    v.widgets.active.fg_stroke = Stroke::new(1.0, text_strong());
    v.widgets.open.bg_fill = card2();
    v.widgets.open.weak_bg_fill = card2();
    v.widgets.open.bg_stroke = Stroke::new(1.0, border());
    v.widgets.open.fg_stroke = Stroke::new(1.0, text_strong());
    style.visuals = v;
    style
        .text_styles
        .insert(egui::TextStyle::Body, FontId::new(13.0, FontFamily::Proportional));
    style.text_styles.insert(
        egui::TextStyle::Button,
        FontId::new(13.0, FontFamily::Proportional),
    );
    style.text_styles.insert(
        egui::TextStyle::Small,
        FontId::new(11.0, FontFamily::Proportional),
    );
    style.text_styles.insert(
        egui::TextStyle::Heading,
        FontId::new(20.0, FontFamily::Proportional),
    );
    style.text_styles.insert(
        egui::TextStyle::Monospace,
        FontId::new(12.5, FontFamily::Monospace),
    );
    ctx.set_global_style(style);
}

// ---------------------------------------------------------------------------
// Chat helpers
// ---------------------------------------------------------------------------

#[derive(Clone, Default)]
struct ToolView {
    id: String,
    name: String,
    status: String,
    summary: String,
    input: String,
    output: String,
    error: String,
    cat: &'static str,
    created: f64,
    completed: f64,
}

#[derive(Clone, Default)]
struct ReasoningView {
    text: String,
    created: f64,
    completed: f64,
}

/// Original order of assistant parts inside one turn, so the expanded activity
/// list interleaves thoughts and tool calls exactly like the model produced.
#[derive(Clone)]
enum TurnBlock {
    Reasoning(usize),
    Tool(usize),
}

/// One glide of the companion star between the hero orbit and its corner
/// home, drawn as a lifted quadratic Bézier with a sparkling trail.
#[derive(Clone, Copy)]
struct StarFlight {
    /// Star centre at take-off (points, screen space).
    from: egui::Pos2,
    /// Star box size at take-off.
    from_size: f32,
    /// Destination: hero orbit (true) or the corner home (false).
    to_hero: bool,
    started: Instant,
    dur: f32,
    /// Multiplier for the upward-right loft of the curve.
    lift: f32,
}

#[derive(Clone, Default)]
struct Turn {
    key: String,
    /// Creation time (ms since epoch) of the message that opened this turn.
    created: f64,
    user: String,
    /// File names attached to the user message (shown as chips in the bubble).
    user_files: Vec<String>,
    reasoning: Vec<ReasoningView>,
    blocks: Vec<TurnBlock>,
    tools: Vec<ToolView>,
    texts: Vec<String>,
    /// (message, is_limit, repeats)
    errors: Vec<(String, bool, usize)>,
}

/// A file or pasted image attached to the next prompt.
struct Attachment {
    file: crate::paste::PastedFile,
    tex: Option<egui::TextureHandle>,
}

/// A message waiting for the current turn to finish (client-side queue).
#[derive(Clone)]
struct QueueItem {
    id: u64,
    /// Chat this message was queued for (`None` = any chat).
    sid: Option<String>,
    text: String,
    /// Engine prompt attachment objects (`{ uri, name, description }`).
    files: Vec<Value>,
    names: Vec<String>,
}

static DRAFT_TEX_SEQ: AtomicUsize = AtomicUsize::new(1);

fn saved_attachment_from_file(f: &crate::paste::PastedFile) -> workspace::SavedAttachment {
    workspace::SavedAttachment {
        name: f.name.clone(),
        mime: f.mime.clone(),
        data_url: f.data_url.clone(),
        size_bytes: f.size_bytes,
    }
}

fn saved_attachments(atts: &[Attachment]) -> Vec<workspace::SavedAttachment> {
    atts.iter().map(|a| saved_attachment_from_file(&a.file)).collect()
}

fn prompt_files_from_attachments(atts: &[Attachment]) -> Vec<Value> {
    atts.iter()
        .map(|a| {
            serde_json::json!({
                "uri": a.file.data_url,
                "name": a.file.name,
                "description": if a.file.is_image() { "Pasted image" } else { "Attached file" },
            })
        })
        .collect()
}

/// Rebuild a composer attachment (with a small preview texture for images).
fn attachment_from_parts(
    ctx: Option<&egui::Context>,
    name: String,
    data_url: String,
) -> Attachment {
    let file = crate::paste::from_data_url(name, data_url);
    let tex = file.preview_rgba.as_ref().and_then(|(w, h, rgba)| {
        let ctx = ctx?;
        let (tw, th, trgba) = crate::paste::thumbnail_rgba(*w, *h, rgba, 128);
        if tw == 0 || th == 0 {
            return None;
        }
        let img = egui::ColorImage::from_rgba_unmultiplied([tw as usize, th as usize], &trgba);
        let seq = DRAFT_TEX_SEQ.fetch_add(1, Ordering::Relaxed);
        Some(ctx.load_texture(
            format!("drx_draft_att_{seq}"),
            img,
            egui::TextureOptions::LINEAR,
        ))
    });
    Attachment { file, tex }
}

fn attachment_from_file_value(ctx: Option<&egui::Context>, f: &Value) -> Option<Attachment> {
    let uri = f.get("uri").and_then(|v| v.as_str())?;
    let name = f
        .get("name")
        .and_then(|v| v.as_str())
        .unwrap_or("file")
        .to_string();
    Some(attachment_from_parts(ctx, name, uri.to_string()))
}

fn push_error(turn: &mut Turn, err: &Value) {
    let msg = crate::warp::error_message(err);
    if msg.trim().is_empty() {
        return;
    }
    let lim = is_limit_error(err);
    if let Some(last) = turn.errors.last_mut() {
        if last.0 == msg && last.1 == lim {
            last.2 += 1;
            return;
        }
    }
    turn.errors.push((msg, lim, 1));
}

fn input_summary(input: &Value) -> String {
    if !input.is_object() {
        return String::new();
    }
    for key in [
        "command",
        "path",
        "filePath",
        "file",
        "query",
        "pattern",
        "url",
        "title",
        "description",
        "id",
        "code",
    ] {
        if let Some(v) = input.get(key) {
            let s = match v {
                Value::String(s) => s.clone(),
                other => other.to_string(),
            };
            let first = s.lines().next().unwrap_or("").trim();
            if !first.is_empty() {
                return first.chars().take(90).collect();
            }
        }
    }
    String::new()
}

fn tool_output(state: &Value) -> String {
    let mut out = String::new();
    if let Some(content) = state.get("content") {
        match content {
            Value::Array(items) => {
                for it in items {
                    if let Some(t) = it.get("text").and_then(|v| v.as_str()) {
                        if !out.is_empty() {
                            out.push('\n');
                        }
                        out.push_str(t);
                    } else if let Some(s) = it.as_str() {
                        if !out.is_empty() {
                            out.push('\n');
                        }
                        out.push_str(s);
                    }
                }
            }
            Value::String(s) => out.push_str(s),
            other => out.push_str(&other.to_string()),
        }
    }
    if out.is_empty() {
        if let Some(o) = state.get("output") {
            out = match o {
                Value::String(s) => s.clone(),
                other => other.to_string(),
            };
        }
    }
    out
}

fn build_turns(messages: &[Value]) -> Vec<Turn> {
    let mut turns: Vec<Turn> = Vec::new();
    let mut turn_tool_seq = 0usize;
    for (mi, m) in messages.iter().enumerate() {
        let ty = m.get("type").and_then(|v| v.as_str()).unwrap_or("");
        match ty {
            "user" => {
                let text = m.get("text").and_then(|v| v.as_str()).unwrap_or("").to_string();
                let files: Vec<String> = m
                    .get("files")
                    .and_then(|v| v.as_array())
                    .map(|a| {
                        a.iter()
                            .filter_map(|f| {
                                f.get("name")
                                    .and_then(|s| s.as_str())
                                    .filter(|s| !s.trim().is_empty())
                                    .map(|s| s.to_string())
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                let key = m
                    .get("id")
                    .and_then(|v| v.as_str())
                    .map(|s| s.to_string())
                    .unwrap_or_else(|| format!("turn-{mi}"));
                let created = m
                    .pointer("/time/created")
                    .and_then(|v| v.as_f64())
                    .unwrap_or(0.0);
                turns.push(Turn {
                    key,
                    created,
                    user: text,
                    user_files: files,
                    ..Default::default()
                });
            }
            "assistant" => {
                if turns.is_empty() {
                    let created = m
                        .pointer("/time/created")
                        .and_then(|v| v.as_f64())
                        .unwrap_or(0.0);
                    turns.push(Turn {
                        key: format!("lead-{mi}"),
                        created,
                        ..Default::default()
                    });
                }
                let turn = turns.last_mut().unwrap();
                if let Some(content) = m.get("content").and_then(|v| v.as_array()) {
                    for part in content {
                        let pt = part.get("type").and_then(|v| v.as_str()).unwrap_or("");
                        match pt {
                            "reasoning" => {
                                let text = part
                                    .get("text")
                                    .and_then(|v| v.as_str())
                                    .unwrap_or("")
                                    .trim()
                                    .to_string();
                                if !text.is_empty() {
                                    let time = part.get("time").cloned().unwrap_or(Value::Null);
                                    let created = time
                                        .get("created")
                                        .and_then(|v| v.as_f64())
                                        .unwrap_or(0.0);
                                    let completed = time
                                        .get("completed")
                                        .and_then(|v| v.as_f64())
                                        .unwrap_or(0.0);
                                    let idx = turn.reasoning.len();
                                    turn.reasoning.push(ReasoningView {
                                        text,
                                        created,
                                        completed,
                                    });
                                    turn.blocks.push(TurnBlock::Reasoning(idx));
                                }
                            }
                            "text" => {
                                let text = part
                                    .get("text")
                                    .and_then(|v| v.as_str())
                                    .unwrap_or("")
                                    .trim()
                                    .to_string();
                                if !text.is_empty() {
                                    turn.texts.push(text);
                                }
                            }
                            "tool" => {
                                let name = part
                                    .get("name")
                                    .and_then(|v| v.as_str())
                                    .unwrap_or("tool")
                                    .to_string();
                                let state = part.get("state").cloned().unwrap_or(Value::Null);
                                let status = state
                                    .get("status")
                                    .and_then(|v| v.as_str())
                                    .unwrap_or("completed")
                                    .to_string();
                                let input_val = state.get("input").cloned().unwrap_or(Value::Null);
                                let summary = input_summary(&input_val);
                                let input = if input_val.is_object()
                                    && input_val.as_object().map(|o| !o.is_empty()).unwrap_or(false)
                                {
                                    serde_json::to_string_pretty(&input_val).unwrap_or_default()
                                } else {
                                    String::new()
                                };
                                let output = tool_output(&state);
                                let error = state
                                    .pointer("/error/message")
                                    .and_then(|v| v.as_str())
                                    .map(|s| s.to_string())
                                    .or_else(|| {
                                        state
                                            .get("error")
                                            .and_then(|e| e.as_str())
                                            .map(|s| s.to_string())
                                    })
                                    .unwrap_or_default();
                                let time = part.get("time").cloned().unwrap_or(Value::Null);
                                let created = time
                                    .get("created")
                                    .or_else(|| state.pointer("/time/start"))
                                    .and_then(|v| v.as_f64())
                                    .unwrap_or(0.0);
                                let completed = time
                                    .get("completed")
                                    .or_else(|| state.pointer("/time/end"))
                                    .and_then(|v| v.as_f64())
                                    .unwrap_or(0.0);
                                turn_tool_seq += 1;
                                let id = part
                                    .get("id")
                                    .and_then(|v| v.as_str())
                                    .map(|s| s.to_string())
                                    .unwrap_or_else(|| format!("tool-{mi}-{turn_tool_seq}"));
                                let idx = turn.tools.len();
                                turn.tools.push(ToolView {
                                    id,
                                    cat: tool_category(&name),
                                    name,
                                    status,
                                    summary,
                                    input,
                                    output,
                                    error,
                                    created,
                                    completed,
                                });
                                turn.blocks.push(TurnBlock::Tool(idx));
                            }
                            _ => {}
                        }
                    }
                }
                if m.get("finish").and_then(|v| v.as_str()) == Some("error") {
                    if let Some(err) = m.get("error") {
                        if !err.is_null() {
                            push_error(turn, err);
                        }
                    }
                }
            }
            "idle" => {
                if m.get("outcome").and_then(|v| v.as_str()) == Some("failed") {
                    if let Some(turn) = turns.last_mut() {
                        if let Some(err) = m.get("error") {
                            if !err.is_null() {
                                push_error(turn, err);
                            }
                        }
                    }
                }
            }
            _ => {}
        }
    }
    turns
}

fn plural_ru(n: usize, one: &str, few: &str, many: &str) -> String {
    let n100 = n % 100;
    let n10 = n % 10;
    let word = if n100 >= 11 && n100 <= 14 {
        many
    } else if n10 == 1 {
        one
    } else if (2..=4).contains(&n10) {
        few
    } else {
        many
    };
    format!("{n} {word}")
}

/// Rune summary segments: (muted verb, emphasized count), e.g.
/// [("Выполнено", "26 команд"), ("Прочитано", "7 файлов")] plus error count.
fn tools_summary_parts(tools: &[ToolView]) -> (Vec<(String, String)>, usize) {
    let mut shell = 0usize;
    let mut read = 0usize;
    let mut edited = 0usize;
    let mut created = 0usize;
    let mut code = 0usize;
    let mut mcp = 0usize;
    let mut other = 0usize;
    let mut errors = 0usize;
    for t in tools {
        if t.status == "error" {
            errors += 1;
        }
        match t.name.as_str() {
            "read" | "grep" | "glob" | "list" => read += 1,
            "edit" | "apply_patch" | "patch" | "multiedit" => edited += 1,
            "write" => created += 1,
            "shell" | "bash" | "terminal" => shell += 1,
            "execute" => code += 1,
            "webfetch" | "websearch" | "skill" | "question" => other += 1,
            _ => mcp += 1,
        }
    }
    let mut parts: Vec<(String, String)> = Vec::new();
    if shell > 0 {
        parts.push((
            "Выполнено".to_string(),
            plural_ru(shell, "команда", "команды", "команд"),
        ));
    }
    if read > 0 {
        parts.push((
            "Прочитано".to_string(),
            plural_ru(read, "файл", "файла", "файлов"),
        ));
    }
    if edited > 0 {
        parts.push((
            "Изменено".to_string(),
            plural_ru(edited, "файл", "файла", "файлов"),
        ));
    }
    if created > 0 {
        parts.push((
            "Создано".to_string(),
            plural_ru(created, "файл", "файла", "файлов"),
        ));
    }
    if code > 0 {
        parts.push((
            "Выполнено".to_string(),
            plural_ru(code, "скрипт", "скрипта", "скриптов"),
        ));
    }
    if mcp > 0 {
        parts.push((
            "Вызвано".to_string(),
            plural_ru(mcp, "MCP-инструмент", "MCP-инструмента", "MCP-инструментов"),
        ));
    }
    if other > 0 {
        parts.push((
            "Прочих".to_string(),
            plural_ru(other, "вызов", "вызова", "вызовов"),
        ));
    }
    if parts.is_empty() {
        parts.push((
            "Вызвано".to_string(),
            plural_ru(tools.len(), "инструмент", "инструмента", "инструментов"),
        ));
    }
    (parts, errors)
}

fn fmt_duration_ms(ms: f64) -> String {
    if !ms.is_finite() || ms <= 0.0 {
        return String::new();
    }
    let sec = ((ms / 1000.0).round() as u64).max(1);
    if sec < 60 {
        format!("{sec} с")
    } else {
        let m = sec / 60;
        let r = sec % 60;
        if r == 0 {
            format!("{m} мин")
        } else {
            format!("{m} мин {r} с")
        }
    }
}

/// Sum reasoning durations. While the current turn is live (`live == true`),
/// still-running reasoning parts (no `completed` timestamp yet) count up to
/// `now_ms`, so the timer keeps ticking during long thinking phases.
fn reasoning_duration(parts: &[&ReasoningView], live: bool, now_ms: f64) -> String {
    let mut ms = 0.0f64;
    for p in parts {
        if p.created <= 0.0 {
            continue;
        }
        let end = if p.completed > p.created {
            p.completed
        } else if live {
            now_ms
        } else {
            0.0
        };
        if end > p.created && end - p.created < 86_400_000.0 {
            ms += end - p.created;
        }
    }
    fmt_duration_ms(ms)
}

fn tool_label(name: &str) -> String {
    match name {
        "shell" | "bash" | "terminal" => "Терминал".to_string(),
        "read" => "Чтение".to_string(),
        "edit" | "apply_patch" | "patch" | "multiedit" => "Правка".to_string(),
        "write" => "Запись".to_string(),
        "grep" | "glob" | "list" => "Поиск".to_string(),
        "execute" => "Code Mode".to_string(),
        "webfetch" => "Загрузка".to_string(),
        "websearch" => "Поиск в сети".to_string(),
        "skill" => "Навык".to_string(),
        "question" => "Вопрос".to_string(),
        other => other.to_string(),
    }
}

// ---------------------------------------------------------------------------
// Rune-style widgets drawn with the painter
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq)]
enum Icon {
    Back,
    Attach,
    Library,
    Settings,
    Focus,
    Search,
    Plus,
    Grid,
    GridPlus,
    PanelLeft,
    PanelRight,
    WindowAnalytics,
    PanelBottom,
    Close,
    ArrowUp,
    Stop,
    Clock,
    ChevronDown,
    Dots,
    Minimize,
    Maximize,
    Restore,
    Star,
    Chat,
    Eye,
    EyeOff,
    Info,
    Refresh,
    Download,
    Edit,
    Mic,
    // LUMINA base navigation / workspace icons
    Home,
    Bot,
    Chart,
    Sparkles,
    Palette,
    Monitor,
}

fn arc_points(c: egui::Pos2, r: f32, a0: f32, a1: f32, n: usize) -> Vec<egui::Pos2> {
    (0..=n)
        .map(|i| {
            let a = a0 + (a1 - a0) * (i as f32 / n as f32);
            egui::pos2(c.x + r * a.cos(), c.y + r * a.sin())
        })
        .collect()
}

fn paint_icon(p: &egui::Painter, c: egui::Pos2, icon: Icon, color: Color32) {
    let s = Stroke::new(1.45, color);
    match icon {
        Icon::Back => {
            p.add(egui::Shape::line(vec![c + egui::vec2(-1., -5.), c + egui::vec2(-6., 0.), c + egui::vec2(-1., 5.)], s));
            p.line_segment([c - egui::vec2(6., 0.), c + egui::vec2(6., 0.)], s);
        }
        Icon::Attach => {
            // Paperclip (Lucide-style 24px path sampled and scaled to 12px).
            let pts: [(f32, f32); 77] = [
                (5.66, -0.57), (0.15, 4.94), (-0.20, 5.25), (-0.60, 5.52), (-1.02, 5.72),
                (-1.46, 5.88), (-1.93, 5.97), (-2.40, 6.00), (-2.87, 5.97), (-3.33, 5.88),
                (-3.78, 5.72), (-4.20, 5.52), (-4.59, 5.25), (-4.94, 4.94), (-5.25, 4.59),
                (-5.52, 4.20), (-5.72, 3.78), (-5.88, 3.33), (-5.97, 2.87), (-6.00, 2.40),
                (-5.97, 1.93), (-5.88, 1.46), (-5.72, 1.02), (-5.52, 0.60), (-5.25, 0.20),
                (-4.94, -0.15), (0.20, -5.29), (0.43, -5.50), (0.70, -5.67), (0.98, -5.81),
                (1.27, -5.92), (1.58, -5.98), (1.90, -6.00), (2.21, -5.98), (2.52, -5.92),
                (2.82, -5.82), (3.10, -5.68), (3.36, -5.50), (3.60, -5.30), (3.80, -5.06),
                (3.98, -4.80), (4.12, -4.52), (4.22, -4.22), (4.28, -3.91), (4.30, -3.60),
                (4.28, -3.28), (4.22, -2.97), (4.12, -2.68), (3.98, -2.39), (3.81, -2.13),
                (3.60, -1.90), (-1.55, 3.25), (-1.67, 3.35), (-1.80, 3.44), (-1.94, 3.51),
                (-2.09, 3.56), (-2.25, 3.59), (-2.40, 3.60), (-2.56, 3.59), (-2.71, 3.56),
                (-2.86, 3.51), (-3.00, 3.44), (-3.13, 3.35), (-3.25, 3.25), (-3.36, 3.13),
                (-3.44, 3.00), (-3.51, 2.86), (-3.56, 2.71), (-3.59, 2.55), (-3.60, 2.40),
                (-3.59, 2.24), (-3.56, 2.09), (-3.51, 1.94), (-3.44, 1.80), (-3.36, 1.67),
                (-3.25, 1.55), (1.84, -3.54),
            ];
            let line: Vec<egui::Pos2> = pts.iter().map(|(x, y)| c + egui::vec2(*x, *y)).collect();
            p.add(egui::Shape::line(line, Stroke::new(1.4, color)));
        }
        Icon::Library => {
            for x in [-6., -2., 2.] {
                let tilt = if x > 0. { 4. } else { 0. };
                p.line_segment([c + egui::vec2(x, -6.), c + egui::vec2(x + tilt, 6.)], s);
            }
        }
        Icon::Settings => {
            for j in 0..8 {
                let v=egui::Vec2::angled(j as f32*std::f32::consts::FRAC_PI_4);
                p.line_segment([c+v*5.,c+v*6.6], Stroke::new(2.,color));
            }
            p.circle_stroke(c,5.,s);
            p.circle_stroke(c,1.7,s);
        }
        Icon::Focus => {
            for j in 0..4 {
                let v=egui::Vec2::angled(j as f32*std::f32::consts::FRAC_PI_2);
                let u=v.rot90();
                p.add(egui::Shape::line(vec![c+v*6.+u*2.,c+v*6.+u*6.,c+v*2.+u*6.],s));
            }
        }
        Icon::Search => {
            p.circle_stroke(egui::pos2(c.x - 1.3, c.y - 1.3), 4.4, s);
            p.line_segment(
                [egui::pos2(c.x + 2.0, c.y + 2.0), egui::pos2(c.x + 5.5, c.y + 5.5)],
                s,
            );
        }
        Icon::Plus => {
            p.line_segment(
                [egui::pos2(c.x - 5.2, c.y), egui::pos2(c.x + 5.2, c.y)],
                s,
            );
            p.line_segment(
                [egui::pos2(c.x, c.y - 5.2), egui::pos2(c.x, c.y + 5.2)],
                s,
            );
        }
        Icon::Grid => {
            for dx in [-3.2, 0.0, 3.2] {
                for dy in [-3.2, 0.0, 3.2] {
                    p.circle_filled(egui::pos2(c.x + dx, c.y + dy), 1.05, color);
                }
            }
        }
        Icon::GridPlus => {
            let sq = Stroke::new(1.35, color);
            for (dx, dy) in [(-6.0, -6.0), (1.4, -6.0), (-6.0, 1.4)] {
                let r = egui::Rect::from_min_size(
                    egui::pos2(c.x + dx, c.y + dy),
                    egui::vec2(4.6, 4.6),
                );
                p.rect_stroke(r, 1.0, sq, egui::StrokeKind::Inside);
            }
            let pc = egui::pos2(c.x + 3.7, c.y + 3.7);
            p.line_segment(
                [egui::pos2(pc.x - 2.7, pc.y), egui::pos2(pc.x + 2.7, pc.y)],
                sq,
            );
            p.line_segment(
                [egui::pos2(pc.x, pc.y - 2.7), egui::pos2(pc.x, pc.y + 2.7)],
                sq,
            );
        }
        Icon::PanelLeft => {
            let r = egui::Rect::from_center_size(c, egui::vec2(13.4, 11.6));
            p.rect_stroke(r, 2.4, s, egui::StrokeKind::Inside);
            p.line_segment(
                [
                    egui::pos2(r.left() + 4.5, r.top() + 0.5),
                    egui::pos2(r.left() + 4.5, r.bottom() - 0.5),
                ],
                s,
            );
        }
        Icon::PanelRight => {
            let r = egui::Rect::from_center_size(c, egui::vec2(13.4, 11.6));
            p.rect_stroke(r, 2.4, s, egui::StrokeKind::Inside);
            p.line_segment(
                [
                    egui::pos2(r.right() - 4.5, r.top() + 0.5),
                    egui::pos2(r.right() - 4.5, r.bottom() - 0.5),
                ],
                s,
            );
        }
        Icon::WindowAnalytics => {
            let r = egui::Rect::from_min_size(
                egui::pos2(c.x - 6.6, c.y - 5.5),
                egui::vec2(13.2, 11.6),
            );
            p.rect_stroke(r, 2.4, s, egui::StrokeKind::Inside);
            let sr = egui::Rect::from_min_size(
                egui::pos2(c.x + 1.0, c.y - 5.4),
                egui::vec2(4.6, 4.3),
            );
            p.rect_filled(sr.expand(1.1), 1.0, bg());
            p.rect_stroke(sr, 1.1, Stroke::new(1.35, color), egui::StrokeKind::Inside);
        }
        Icon::PanelBottom => {
            let r = egui::Rect::from_center_size(c, egui::vec2(13.4, 11.6));
            p.rect_stroke(r, 2.4, s, egui::StrokeKind::Inside);
            p.line_segment(
                [
                    egui::pos2(r.left() + 0.5, r.bottom() - 4.2),
                    egui::pos2(r.right() - 0.5, r.bottom() - 4.2),
                ],
                s,
            );
        }
        Icon::Close => {
            p.line_segment(
                [egui::pos2(c.x - 4.9, c.y - 4.9), egui::pos2(c.x + 4.9, c.y + 4.9)],
                s,
            );
            p.line_segment(
                [egui::pos2(c.x + 4.9, c.y - 4.9), egui::pos2(c.x - 4.9, c.y + 4.9)],
                s,
            );
        }
        Icon::ArrowUp => {
            p.line_segment(
                [egui::pos2(c.x, c.y + 5.6), egui::pos2(c.x, c.y - 5.6)],
                s,
            );
            p.line_segment(
                [egui::pos2(c.x - 4.6, c.y - 1.2), egui::pos2(c.x, c.y - 5.8)],
                s,
            );
            p.line_segment(
                [egui::pos2(c.x + 4.6, c.y - 1.2), egui::pos2(c.x, c.y - 5.8)],
                s,
            );
        }
        Icon::Stop => {
            let r = egui::Rect::from_center_size(c, egui::vec2(8.8, 8.8));
            p.rect_filled(r, 1.8, color);
        }
        Icon::Clock => {
            p.circle_stroke(c, 5.8, s);
            p.line_segment([c, egui::pos2(c.x, c.y - 3.2)], s);
            p.line_segment([c, egui::pos2(c.x + 2.6, c.y + 0.8)], s);
        }
        Icon::ChevronDown => {
            p.line_segment(
                [egui::pos2(c.x - 3.4, c.y - 1.6), egui::pos2(c.x, c.y + 1.9)],
                s,
            );
            p.line_segment(
                [egui::pos2(c.x + 3.4, c.y - 1.6), egui::pos2(c.x, c.y + 1.9)],
                s,
            );
        }
        Icon::Dots => {
            for dx in [-4.2, 0.0, 4.2] {
                p.circle_filled(egui::pos2(c.x + dx, c.y), 1.35, color);
            }
        }
        Icon::Minimize => {
            p.line_segment(
                [egui::pos2(c.x - 5.0, c.y + 0.5), egui::pos2(c.x + 5.0, c.y + 0.5)],
                Stroke::new(1.3, color),
            );
        }
        Icon::Maximize => {
            let r = egui::Rect::from_center_size(c, egui::vec2(9.6, 9.6));
            p.rect_stroke(r, 1.2, Stroke::new(1.3, color), egui::StrokeKind::Inside);
        }
        Icon::Restore => {
            let r1 = egui::Rect::from_min_size(
                egui::pos2(c.x - 2.6, c.y - 4.8),
                egui::vec2(7.6, 7.6),
            );
            let r2 = egui::Rect::from_min_size(
                egui::pos2(c.x - 4.8, c.y - 2.6),
                egui::vec2(7.6, 7.6),
            );
            p.rect_stroke(r1, 1.0, Stroke::new(1.3, color), egui::StrokeKind::Inside);
            p.rect_filled(r2.shrink(0.7), 0.6, bg());
            p.rect_stroke(r2, 1.0, Stroke::new(1.3, color), egui::StrokeKind::Inside);
        }
        Icon::Star => {
            let mut pts = Vec::with_capacity(10);
            for i in 0..10 {
                let r = if i % 2 == 0 { 6.3 } else { 2.85 };
                let a = -std::f32::consts::FRAC_PI_2 + i as f32 * std::f32::consts::PI / 5.0;
                pts.push(egui::pos2(c.x + r * a.cos(), c.y + 0.3 + r * a.sin()));
            }
            p.add(egui::Shape::closed_line(pts, Stroke::new(1.35, color)));
        }
        Icon::Chat => {
            let r = egui::Rect::from_min_size(
                egui::pos2(c.x - 6.4, c.y - 5.6),
                egui::vec2(12.8, 9.6),
            );
            p.rect_filled(r, 3.0, color);
            let tail = vec![
                egui::pos2(c.x - 4.4, c.y + 3.2),
                egui::pos2(c.x - 5.2, c.y + 6.4),
                egui::pos2(c.x - 0.8, c.y + 3.7),
            ];
            p.add(egui::Shape::convex_polygon(tail, color, Stroke::NONE));
            for dx in [-2.8, 0.0, 2.8] {
                p.circle_filled(egui::pos2(c.x + dx, c.y - 0.8), 0.95, bg());
            }
        }
        Icon::Eye => {
            let mut pts = Vec::with_capacity(34);
            for i in 0..=16 {
                let x = -6.6 + 13.2 * (i as f32 / 16.0);
                let y = -3.7 * (1.0 - (x / 6.6).powi(2));
                pts.push(egui::pos2(c.x + x, c.y + y));
            }
            for i in (1..16).rev() {
                let x = -6.6 + 13.2 * (i as f32 / 16.0);
                let y = 3.7 * (1.0 - (x / 6.6).powi(2));
                pts.push(egui::pos2(c.x + x, c.y + y));
            }
            p.add(egui::Shape::closed_line(pts, Stroke::new(1.35, color)));
            p.circle_stroke(c, 2.0, Stroke::new(1.35, color));
            p.circle_filled(c, 0.85, color);
        }
        Icon::Info => {
            p.circle_stroke(c, 6.8, s);
            p.circle_filled(egui::pos2(c.x, c.y - 3.1), 1.1, color);
            p.line_segment([egui::pos2(c.x, c.y - 0.4), egui::pos2(c.x, c.y + 3.5)], s);
        }
        Icon::EyeOff => {
            let mut pts = Vec::with_capacity(34);
            for i in 0..=16 {
                let x = -6.6 + 13.2 * (i as f32 / 16.0);
                let y = -3.7 * (1.0 - (x / 6.6).powi(2));
                pts.push(egui::pos2(c.x + x, c.y + y));
            }
            for i in (1..16).rev() {
                let x = -6.6 + 13.2 * (i as f32 / 16.0);
                let y = 3.7 * (1.0 - (x / 6.6).powi(2));
                pts.push(egui::pos2(c.x + x, c.y + y));
            }
            p.add(egui::Shape::closed_line(pts, Stroke::new(1.35, color)));
            p.circle_stroke(c, 2.0, Stroke::new(1.35, color));
            p.line_segment(
                [egui::pos2(c.x - 6.0, c.y + 6.0), egui::pos2(c.x + 6.0, c.y - 6.0)],
                Stroke::new(1.45, color),
            );
        }
        Icon::Refresh => {
            let a0 = 0.75_f32;
            let a1 = 0.75 + 5.15;
            let pts = arc_points(c, 4.9, a0, a1, 24);
            let end = *pts.last().unwrap();
            p.add(egui::Shape::line(pts, Stroke::new(1.35, color)));
            let t = egui::vec2(-a1.sin(), a1.cos());
            let n = egui::vec2(a1.cos(), a1.sin());
            let base = end - t * 3.2;
            let w1 = base + n * 2.3;
            let w2 = base - n * 2.3;
            p.line_segment([end, w1], Stroke::new(1.35, color));
            p.line_segment([end, w2], Stroke::new(1.35, color));
        }
        Icon::Download => {
            p.line_segment(
                [egui::pos2(c.x, c.y - 5.4), egui::pos2(c.x, c.y + 1.8)],
                s,
            );
            p.line_segment(
                [egui::pos2(c.x - 3.6, c.y - 1.6), egui::pos2(c.x, c.y + 2.0)],
                s,
            );
            p.line_segment(
                [egui::pos2(c.x + 3.6, c.y - 1.6), egui::pos2(c.x, c.y + 2.0)],
                s,
            );
            let tray = vec![
                egui::pos2(c.x - 5.2, c.y + 2.8),
                egui::pos2(c.x - 5.2, c.y + 5.2),
                egui::pos2(c.x + 5.2, c.y + 5.2),
                egui::pos2(c.x + 5.2, c.y + 2.8),
            ];
            p.add(egui::Shape::line(tray, Stroke::new(1.35, color)));
        }
        Icon::Edit => {
            let sq = Stroke::new(1.3, color);
            let r = egui::Rect::from_min_size(
                egui::pos2(c.x - 5.6, c.y - 5.6),
                egui::vec2(11.2, 11.2),
            );
            // open square (top-right corner left open for the pencil)
            let path = vec![
                egui::pos2(c.x - 1.6, r.top()),
                egui::pos2(r.left() + 1.8, r.top()),
                egui::pos2(r.left(), r.top() + 1.8),
                egui::pos2(r.left(), r.bottom() - 1.8),
                egui::pos2(r.left() + 1.8, r.bottom()),
                egui::pos2(r.right() - 1.8, r.bottom()),
                egui::pos2(r.right(), r.bottom() - 1.8),
                egui::pos2(r.right(), r.top() + 4.6),
            ];
            p.add(egui::Shape::line(path, sq));
            p.line_segment(
                [egui::pos2(c.x + 0.2, c.y + 3.0), egui::pos2(c.x + 4.2, c.y - 1.0)],
                sq,
            );
            p.line_segment(
                [egui::pos2(c.x + 2.2, c.y + 4.8), egui::pos2(c.x + 5.8, c.y + 1.2)],
                sq,
            );
            p.line_segment(
                [egui::pos2(c.x + 3.2, c.y - 2.0), egui::pos2(c.x + 5.2, c.y + 0.0)],
                sq,
            );
        }
        Icon::Mic => {
            let cap = egui::Rect::from_min_size(
                egui::pos2(c.x - 2.6, c.y - 6.3),
                egui::vec2(5.2, 9.4),
            );
            p.rect_stroke(cap, 2.6, Stroke::new(1.35, color), egui::StrokeKind::Inside);
            let pts = arc_points(egui::pos2(c.x, c.y - 0.4), 4.7, 0.0, std::f32::consts::PI, 14);
            p.add(egui::Shape::line(pts, Stroke::new(1.35, color)));
            p.line_segment(
                [egui::pos2(c.x, c.y + 4.3), egui::pos2(c.x, c.y + 6.3)],
                Stroke::new(1.35, color),
            );
            p.line_segment(
                [egui::pos2(c.x - 2.6, c.y + 6.3), egui::pos2(c.x + 2.6, c.y + 6.3)],
                Stroke::new(1.35, color),
            );
        }
        Icon::Home => {
            let roof = vec![
                egui::pos2(c.x - 6.4, c.y - 0.4),
                egui::pos2(c.x, c.y - 6.2),
                egui::pos2(c.x + 6.4, c.y - 0.4),
            ];
            p.add(egui::Shape::line(roof, s));
            let body = vec![
                egui::pos2(c.x - 4.7, c.y - 0.8),
                egui::pos2(c.x - 4.7, c.y + 5.6),
                egui::pos2(c.x - 1.5, c.y + 5.6),
                egui::pos2(c.x - 1.5, c.y + 1.9),
                egui::pos2(c.x + 1.5, c.y + 1.9),
                egui::pos2(c.x + 1.5, c.y + 5.6),
                egui::pos2(c.x + 4.7, c.y + 5.6),
                egui::pos2(c.x + 4.7, c.y - 0.8),
            ];
            p.add(egui::Shape::line(body, s));
        }
        Icon::Bot => {
            let r = egui::Rect::from_center_size(c + egui::vec2(0.0, 1.1), egui::vec2(11.6, 9.2));
            p.rect_stroke(r, 3.0, s, egui::StrokeKind::Inside);
            p.line_segment(
                [egui::pos2(c.x, c.y - 6.2), egui::pos2(c.x, c.y - 3.6)],
                s,
            );
            p.circle_filled(egui::pos2(c.x, c.y - 6.4), 1.15, color);
            p.circle_filled(egui::pos2(c.x - 2.5, c.y + 0.7), 1.1, color);
            p.circle_filled(egui::pos2(c.x + 2.5, c.y + 0.7), 1.1, color);
            p.line_segment(
                [
                    egui::pos2(c.x - 2.0, c.y + 3.6),
                    egui::pos2(c.x + 2.0, c.y + 3.6),
                ],
                Stroke::new(1.25, color),
            );
        }
        Icon::Chart => {
            for (dx, h) in [(-4.2_f32, 4.2_f32), (0.0, 7.2), (4.2, 10.4)] {
                let r = egui::Rect::from_min_max(
                    egui::pos2(c.x + dx - 1.45, c.y + 5.6 - h),
                    egui::pos2(c.x + dx + 1.45, c.y + 5.6),
                );
                p.rect_filled(r, 1.2, color);
            }
        }
        Icon::Sparkles => {
            let spark = |cx: f32, cy: f32, r: f32| {
                let w2 = r * 0.22;
                let v = vec![
                    egui::pos2(cx, cy - r),
                    egui::pos2(cx + w2, cy),
                    egui::pos2(cx, cy + r),
                    egui::pos2(cx - w2, cy),
                ];
                let h = vec![
                    egui::pos2(cx - r * 0.78, cy),
                    egui::pos2(cx, cy - w2),
                    egui::pos2(cx + r * 0.78, cy),
                    egui::pos2(cx, cy + w2),
                ];
                p.add(egui::Shape::convex_polygon(v, color, Stroke::NONE));
                p.add(egui::Shape::convex_polygon(h, color, Stroke::NONE));
            };
            spark(c.x - 1.2, c.y + 1.0, 5.6);
            spark(c.x + 4.4, c.y - 4.2, 2.7);
        }
        Icon::Palette => {
            p.circle_stroke(c, 5.9, s);
            for (dx, dy) in [(-2.4_f32, -1.5_f32), (1.4, -2.5), (2.7, 0.7)] {
                p.circle_filled(egui::pos2(c.x + dx, c.y + dy), 1.15, color);
            }
            p.circle_stroke(egui::pos2(c.x - 1.2, c.y + 2.4), 1.5, Stroke::new(1.2, color));
        }
        Icon::Monitor => {
            let r = egui::Rect::from_center_size(c + egui::vec2(0.0, -1.6), egui::vec2(13.0, 9.0));
            p.rect_stroke(r, 2.0, s, egui::StrokeKind::Inside);
            p.line_segment([egui::pos2(c.x, c.y + 2.9), egui::pos2(c.x, c.y + 5.4)], s);
            p.line_segment(
                [egui::pos2(c.x - 3.4, c.y + 5.6), egui::pos2(c.x + 3.4, c.y + 5.6)],
                s,
            );
        }
    }
}

/// Deterministic hash → 0..1 for procedural Lumina particles.
fn hash01(mut x: u32) -> f32 {
    x ^= x >> 16;
    x = x.wrapping_mul(0x7feb_352d);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846c_a68b);
    x ^= x >> 16;
    (x & 0x00ff_ffff) as f32 / 16_777_215.0
}

/// LUMINA ease curves shared by the motion layer.
fn ease_out_cubic(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    1.0 - (1.0 - t).powi(3)
}

fn ease_in_out_cubic(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    if t < 0.5 {
        4.0 * t * t * t
    } else {
        1.0 - (-2.0 * t + 2.0).powi(3) / 2.0
    }
}

/// Advance a 0..1 entrance animation: rises to 1 while `open`, snaps to 0 closed.
fn advance_anim(cur: &mut f32, open: bool, dt: f32, dur: f32) {
    if open {
        *cur = (*cur + dt / dur).min(1.0);
    } else {
        *cur = 0.0;
    }
}


fn icon_button(
    ui: &mut egui::Ui,
    icon: Icon,
    color: Color32,
    size: f32,
    hover_bg: Color32,
) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(size, size), Sense::click());
    if resp.hovered() {
        ui.painter().rect_filled(rect, 6, hover_bg);
    }
    paint_icon(ui.painter(), rect.center(), icon, color);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

fn paint_caret(p: &egui::Painter, c: egui::Pos2, color: Color32) {
    p.add(egui::Shape::convex_polygon(
        vec![
            egui::pos2(c.x - 3.6, c.y - 2.4),
            egui::pos2(c.x + 3.6, c.y - 2.4),
            egui::pos2(c.x, c.y + 2.4),
        ],
        color,
        Stroke::NONE,
    ));
}


fn wrapped_job(
    text: &str,
    font: egui::FontId,
    color: Color32,
    wrap_width: f32,
    line_height: Option<f32>,
) -> egui::text::LayoutJob {
    let mut fmt = egui::TextFormat::simple(font, color);
    fmt.line_height = line_height;
    let mut job = egui::text::LayoutJob::default();
    job.wrap.max_width = wrap_width;
    job.append(text, 0.0, fmt);
    job
}

fn err_badge_color() -> Color32 {
    if is_light() {
        Color32::from_rgb(0xb3, 0x2d, 0x3a)
    } else {
        Color32::from_rgb(0xe6, 0xa6, 0xa8)
    }
}

fn err_text_color() -> Color32 {
    if is_light() {
        Color32::from_rgb(0x8c, 0x1f, 0x2c)
    } else {
        Color32::from_rgb(241, 212, 215)
    }
}

/// Separate reasoning disclosure: "Размышления 12 с ▾" (semibold 650 label,
/// 12px gray meta, CSS-triangle caret).
fn rune_reason_row(ui: &mut egui::Ui, width: f32, dur: &str) -> bool {
    let size = 13.5;
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(width, 26.0), Sense::click());
    let p = ui.painter();
    let lg = p.layout_no_wrap(
        "Размышления".to_string(),
        font_semibold(size),
        text_strong(),
    );
    let mut x = rect.left();
    p.galley(
        egui::pos2(x, rect.center().y - lg.size().y * 0.5),
        lg.clone(),
        text_strong(),
    );
    x += lg.size().x;
    if !dur.is_empty() {
        x += 5.0;
        let mg = p.layout_no_wrap(
            dur.to_string(),
            FontId::new(12.0, FontFamily::Proportional),
            meta_gray(),
        );
        p.galley(
            egui::pos2(x, rect.center().y - mg.size().y * 0.5 + 1.0),
            mg.clone(),
            meta_gray(),
        );
        x += mg.size().x;
    }
    paint_caret(
        p,
        egui::pos2(x + 7.0 + 3.6, rect.center().y),
        alpha(text_muted(), 204),
    );
    resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}

/// Expanded disclosure panel: 7px left margin, 1.5px line at 14% text color,
/// 14px left padding, 9px gap between flat rows.
fn rune_guide<R>(ui: &mut egui::Ui, width: f32, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    ui.add_space(2.0);
    let inner_w = (width - 22.5).max(120.0);
    let row = ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        ui.add_space(22.0);
        ui.vertical(|ui| {
            ui.set_width(inner_w);
            ui.spacing_mut().item_spacing.y = 9.0;
            add(ui)
        })
        .inner
    });
    let r = row.response.rect;
    let x = r.left() + 7.0;
    if r.height() > 6.0 {
        ui.painter().line_segment(
            [egui::pos2(x, r.top()), egui::pos2(x, r.bottom())],
            Stroke::new(1.5, ink_line(36)),
        );
    }
    row.inner
}

fn section_label(ui: &mut egui::Ui, text: &str) {
    ui.label(
        RichText::new(text.to_uppercase())
            .size(10.5)
            .color(meta_gray()),
    );
}

fn tool_block(ui: &mut egui::Ui, title: &str, body: &str, is_err: bool, id_salt: String) {
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = 3.0;
        section_label(ui, title);
        egui::Frame::NONE
            .fill(code_bg())
            .stroke(Stroke::new(
                1.0,
                if is_err {
                    alpha(error_red(), 102)
                } else {
                    slate_line(153)
                },
            ))
            .corner_radius(7)
            .inner_margin(egui::Margin::symmetric(9, 8))
            .show(ui, |ui| {
                ui.set_min_width((ui.available_width() - 2.0).max(80.0));
                egui::ScrollArea::vertical()
                    .id_salt(id_salt)
                    .max_height(280.0)
                    .show(ui, |ui| {
                        ui.add(
                            egui::Label::new(
                                RichText::new(body.trim_end())
                                    .monospace()
                                    .size(11.5)
                                    .color(if is_err {
                                        err_badge_color()
                                    } else {
                                        text_strong()
                                    }),
                            )
                            .wrap(),
                        );
                    });
            });
    });
}

fn rune_tool_details(ui: &mut egui::Ui, t: &ToolView, key: &str) {
    ui.add_space(5.0);
    egui::Frame::NONE
        .fill(mix(bg(), text_strong(), 0.025))
        .stroke(Stroke::new(
            1.0,
            slate_line(158),
        ))
        .corner_radius(8)
        .inner_margin(egui::Margin::symmetric(10, 8))
        .show(ui, |ui| {
            ui.set_min_width((ui.available_width() - 2.0).max(100.0));
            ui.spacing_mut().item_spacing.y = 8.0;
            let mut shown = false;
            if !t.error.is_empty() {
                tool_block(ui, "Ошибка", &t.error, true, format!("tout-e-{key}"));
                shown = true;
            }
            if !t.input.is_empty() {
                tool_block(ui, "Ввод", &t.input, false, format!("tout-i-{key}"));
                shown = true;
            }
            if !t.output.trim().is_empty() {
                tool_block(ui, "Вывод", &t.output, false, format!("tout-o-{key}"));
                shown = true;
            } else if t.error.is_empty() {
                if shown {
                    ui.add_space(2.0);
                }
                ui.label(
                    RichText::new("Нет вывода.")
                        .size(11.5)
                        .color(meta_gray()),
                );
            }
        });
    ui.add_space(4.0);
}

/// One flat tool row inside the expanded activity group: underlined muted kind
/// + command/path, optional inline status, caret only when open or hovered.
fn rune_tool_row(ui: &mut egui::Ui, t: &ToolView, key: &str, open: bool) -> bool {
    let size = 13.5;
    let kind = tool_label(&t.name);
    let w = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, 23.0), Sense::click());
    let hovered = resp.hovered();
    let p = ui.painter();
    let kind_col = if hovered { text_strong() } else { text_muted() };
    let lg = p.layout_no_wrap(kind, FontId::new(size, FontFamily::Proportional), kind_col);
    let mut x = rect.left();
    let top = rect.center().y;
    p.galley(
        egui::pos2(x, top - lg.size().y * 0.5),
        lg.clone(),
        kind_col,
    );
    if hovered || open {
        let ul = egui::Rect::from_min_max(
            egui::pos2(x, top + lg.size().y * 0.5 - 1.5),
            egui::pos2(x + lg.size().x, top + lg.size().y * 0.5 - 0.5),
        );
        p.rect_filled(ul, 0, mix(bg(), kind_col, 0.45));
    }
    x += lg.size().x;
    let status: Option<(String, Color32)> = match t.status.as_str() {
        "error" => Some((
            exit_code_label(t),
            mix(text_strong(), error_red(), 0.45),
        )),
        "running" | "pending" => Some(("выполняется".to_string(), interactive())),
        _ => None,
    };
    let status_gal = status.as_ref().map(|(txt, col)| {
        (
            p.layout_no_wrap(txt.clone(), FontId::new(11.5, FontFamily::Proportional), *col),
            *col,
        )
    });
    let status_w = status_gal
        .as_ref()
        .map(|(g, _)| g.size().x + 7.0)
        .unwrap_or(0.0);
    let caret_reserve = if open || hovered { 14.0 } else { 0.0 };
    if !t.summary.is_empty() {
        x += 5.0;
        let label_max = (rect.right() - x - status_w - caret_reserve - 2.0).max(40.0);
        let label_col = if t.status == "error" {
            mix(text_strong(), error_red(), 0.38)
        } else {
            text_strong()
        };
        let mut job = egui::text::LayoutJob::simple_singleline(
            t.summary.clone(),
            FontId::new(size, FontFamily::Proportional),
            label_col,
        );
        job.wrap = egui::text::TextWrapping::truncate_at_width(label_max);
        job.wrap.max_rows = 1;
        let g = p.layout_job(job);
        p.galley(
            egui::pos2(x, top - g.size().y * 0.5),
            g.clone(),
            label_col,
        );
        x += g.size().x;
    }
    if let Some((g, col)) = status_gal {
        x += 7.0;
        p.galley(
            egui::pos2(x, top - g.size().y * 0.5 + 1.0),
            g.clone(),
            col,
        );
        x += g.size().x;
    }
    if open || hovered {
        paint_caret(
            p,
            egui::pos2(x + 7.0 + 3.6, top),
            alpha(text_muted(), 204),
        );
    }
    let clicked = resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked();
    if open {
        rune_tool_details(ui, t, key);
    }
    clicked
}

/// Collapsible "Думка" entry inside the activity group; when open the thought
/// text sits under it behind a 1.5px 11%-text guide line.
fn rune_thought(ui: &mut egui::Ui, part: &ReasoningView, open: bool, live: bool, now_ms: f64) -> bool {
    let size = 13.5;
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 23.0), Sense::click());
    let hovered = resp.hovered();
    let p = ui.painter();
    let col = if hovered { text_strong() } else { text_muted() };
    let lg = p.layout_no_wrap("Думка".to_string(), FontId::new(size, FontFamily::Proportional), col);
    let mut x = rect.left();
    p.galley(
        egui::pos2(x, rect.center().y - lg.size().y * 0.5),
        lg.clone(),
        col,
    );
    let ul = egui::Rect::from_min_max(
        egui::pos2(x, rect.center().y + lg.size().y * 0.5 - 1.5),
        egui::pos2(x + lg.size().x, rect.center().y + lg.size().y * 0.5 - 0.5),
    );
    p.rect_filled(ul, 0, mix(bg(), col, 0.45));
    x += lg.size().x;
    let dur = reasoning_duration(&[part], live, now_ms);
    if !dur.is_empty() {
        x += 5.0;
        let mg = p.layout_no_wrap(
            dur,
            FontId::new(12.0, FontFamily::Proportional),
            meta_gray(),
        );
        p.galley(
            egui::pos2(x, rect.center().y - mg.size().y * 0.5 + 1.0),
            mg.clone(),
            meta_gray(),
        );
        x += mg.size().x;
    }
    paint_caret(
        p,
        egui::pos2(x + 7.0 + 3.6, rect.center().y),
        alpha(text_muted(), 204),
    );
    let clicked = resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked();
    if open {
        rune_quote_text(ui, &part.text, 13.5);
    }
    clicked
}

fn rune_quote_text(ui: &mut egui::Ui, text: &str, size: f32) {
    let w = ui.available_width();
    let inner_w = (w - 16.5).max(80.0);
    ui.add_space(3.0);
    let start = ui.cursor().min;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        ui.add_space(16.5);
        ui.vertical(|ui| {
            ui.set_width(inner_w);
            let job = wrapped_job(
                text,
                FontId::new(size, FontFamily::Proportional),
                text_strong(),
                inner_w,
                Some(size * 1.62),
            );
            ui.add(egui::Label::new(job));
        });
    });
    let end_y = ui.cursor().top();
    if end_y - start.y > 6.0 {
        ui.painter().line_segment(
            [
                egui::pos2(start.x + 1.0, start.y),
                egui::pos2(start.x + 1.0, end_y),
            ],
            Stroke::new(1.5, ink_line(28)),
        );
    }
    ui.add_space(2.0);
}

fn inline_job(text: &str, size: f32, color: Color32, wrap_width: f32) -> egui::text::LayoutJob {
    let mut job = egui::text::LayoutJob::default();
    job.wrap.max_width = wrap_width;
    let chars: Vec<char> = text.chars().collect();
    let mut i = 0usize;
    let mut buf = String::new();
    let mut mode = 0u8; // 0 normal, 1 bold, 2 code
    let flush = |job: &mut egui::text::LayoutJob, buf: &mut String, mode: u8| {
        if buf.is_empty() {
            return;
        }
        let mut fmt = egui::TextFormat::default();
        fmt.line_height = Some(size * 1.62);
        match mode {
            1 => {
                fmt.font_id = font_semibold(size);
                fmt.color = text_strong();
            }
            2 => {
                fmt.font_id = FontId::new((size - 1.2).max(9.0), FontFamily::Monospace);
                fmt.color = text_strong();
                fmt.background = mix(bg(), text_strong(), 0.08);
            }
            _ => {
                fmt.font_id = FontId::new(size, FontFamily::Proportional);
                fmt.color = color;
            }
        }
        job.append(buf, 0.0, fmt);
        buf.clear();
    };
    while i < chars.len() {
        if chars[i] == '`' {
            flush(&mut job, &mut buf, mode);
            mode = if mode == 2 { 0 } else { 2 };
            i += 1;
            continue;
        }
        if i + 1 < chars.len() && chars[i] == '*' && chars[i + 1] == '*' {
            flush(&mut job, &mut buf, mode);
            mode = if mode == 1 { 0 } else { 1 };
            i += 2;
            continue;
        }
        if chars[i] == '\\' && i + 1 < chars.len() && matches!(chars[i + 1], '*' | '_' | '`') {
            buf.push(chars[i + 1]);
            i += 2;
            continue;
        }
        buf.push(chars[i]);
        i += 1;
    }
    flush(&mut job, &mut buf, mode);
    job
}

struct InlineSegment {
    text: String,
    url: Option<String>,
}

fn is_safe_url(url: &str) -> bool {
    let u = url.trim();
    u.starts_with("https://") || u.starts_with("http://")
}

/// Parses `[label](url)` at `chars[start] == '['`. Returns label, url and the
/// index of the first char after the closing `)`.
fn parse_md_link_at(
    chars: &[(usize, char)],
    start: usize,
) -> Option<(String, String, usize)> {
    let mut j = start + 1;
    let mut label = String::new();
    let mut depth = 0usize;
    while j < chars.len() {
        let c = chars[j].1;
        if c == '[' {
            depth += 1;
            label.push(c);
        } else if c == ']' {
            if depth == 0 {
                break;
            }
            depth -= 1;
            label.push(c);
        } else {
            label.push(c);
        }
        j += 1;
    }
    if j >= chars.len() || chars[j].1 != ']' {
        return None;
    }
    j += 1;
    if j >= chars.len() || chars[j].1 != '(' {
        return None;
    }
    j += 1;
    let mut url = String::new();
    let mut paren = 0usize;
    while j < chars.len() {
        let c = chars[j].1;
        if c == '(' {
            paren += 1;
            url.push(c);
        } else if c == ')' {
            if paren == 0 {
                break;
            }
            paren -= 1;
            url.push(c);
        } else {
            url.push(c);
        }
        j += 1;
    }
    if j >= chars.len() || chars[j].1 != ')' {
        return None;
    }
    let url = url.trim().trim_matches(|c| c == '<' || c == '>').to_string();
    if label.trim().is_empty() || url.is_empty() {
        return None;
    }
    Some((label, url, j + 1))
}

fn trim_bare_url_end(url: &str) -> &str {
    let mut end = url.len();
    while end > 0 {
        let last = url[..end].chars().last().unwrap();
        let strip = match last {
            '.' | ',' | ';' | ':' | '!' | '?' | ']' | '}' => true,
            ')' => url[..end].matches('(').count() < url[..end].matches(')').count(),
            _ => false,
        };
        if !strip {
            break;
        }
        end -= last.len_utf8();
    }
    &url[..end]
}

/// Splits a text line into plain runs and clickable http(s) links. Handles
/// both markdown links and bare URLs so links are never shown as raw markup.
fn parse_inline_segments(line: &str) -> Vec<InlineSegment> {
    let chars: Vec<(usize, char)> = line.char_indices().collect();
    let mut segs: Vec<InlineSegment> = Vec::new();
    let mut plain = String::new();
    let flush = |segs: &mut Vec<InlineSegment>, plain: &mut String| {
        if !plain.is_empty() {
            segs.push(InlineSegment {
                text: std::mem::take(plain),
                url: None,
            });
        }
    };
    let mut i = 0usize;
    while i < chars.len() {
        let (byte_idx, ch) = chars[i];
        if ch == '[' {
            if let Some((label, url, next_i)) = parse_md_link_at(&chars, i) {
                flush(&mut segs, &mut plain);
                if is_safe_url(&url) {
                    segs.push(InlineSegment {
                        text: label,
                        url: Some(url),
                    });
                } else {
                    segs.push(InlineSegment {
                        text: format!("{label} ({url})"),
                        url: None,
                    });
                }
                i = next_i;
                continue;
            }
        }
        let rest = &line[byte_idx..];
        if ch == 'h' && (rest.starts_with("https://") || rest.starts_with("http://")) {
            let mut end = byte_idx;
            for (rel, c) in rest.char_indices() {
                if c.is_whitespace() || matches!(c, '<' | '>' | '"' | '«' | '»') {
                    break;
                }
                end = byte_idx + rel + c.len_utf8();
            }
            let url = trim_bare_url_end(&line[byte_idx..end]);
            if url.len() > 8 {
                flush(&mut segs, &mut plain);
                segs.push(InlineSegment {
                    text: url.to_string(),
                    url: Some(url.to_string()),
                });
                let next_byte = byte_idx + url.len();
                while i < chars.len() && chars[i].0 < next_byte {
                    i += 1;
                }
                continue;
            }
        }
        plain.push(ch);
        i += 1;
    }
    flush(&mut segs, &mut plain);
    segs
}

fn render_inline_line(
    ui: &mut egui::Ui,
    text: &str,
    size: f32,
    color: Color32,
    wrap_width: f32,
    strong: bool,
) {
    let segs = parse_inline_segments(text);
    if segs.is_empty() {
        return;
    }
    if segs.len() == 1 && segs[0].url.is_none() {
        let s = if strong {
            format!("**{}**", segs[0].text)
        } else {
            segs[0].text.clone()
        };
        let job = inline_job(&s, size, color, wrap_width);
        ui.add(egui::Label::new(job));
        return;
    }
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        ui.spacing_mut().item_spacing.y = 2.0;
        for seg in segs {
            match seg.url {
                Some(url) => {
                    let label = RichText::new(seg.text)
                        .size(size)
                        .color(interactive())
                        .underline();
                    ui.add(egui::Hyperlink::from_label_and_url(label, url));
                }
                None => {
                    let txt = if strong {
                        format!("**{}**", seg.text)
                    } else {
                        seg.text
                    };
                    let job = inline_job(&txt, size, color, wrap_width.max(80.0));
                    ui.add(egui::Label::new(job));
                }
            }
        }
    });
}

fn render_markdown(ui: &mut egui::Ui, text: &str) {
    let width = ui.available_width().max(120.0);
    let lines: Vec<&str> = text.lines().collect();
    let mut i = 0usize;
    while i < lines.len() {
        let line = lines[i];
        let trimmed = line.trim_start();
        if trimmed.starts_with("```") {
            let mut code = String::new();
            i += 1;
            while i < lines.len() && !lines[i].trim_start().starts_with("```") {
                if !code.is_empty() {
                    code.push('\n');
                }
                code.push_str(lines[i]);
                i += 1;
            }
            i += 1;
            egui::Frame::NONE
                .fill(code_bg())
                .stroke(Stroke::new(
                    1.0,
                    slate_line(166),
                ))
                .corner_radius(9)
                .inner_margin(egui::Margin::symmetric(12, 10))
                .show(ui, |ui| {
                    let inner = (width - 26.0).max(80.0);
                    ui.set_width(inner);
                    transcript::code(ui, &code, trimmed.trim_start_matches('`').trim(), inner);
                });
            ui.add_space(10.0);
            continue;
        }
        if trimmed.is_empty() {
            ui.add_space(4.0);
            i += 1;
            continue;
        }
        if trimmed == "---" || trimmed == "***" || trimmed == "___" {
            ui.add_space(8.0);
            let (r, _) = ui.allocate_exact_size(egui::vec2(width, 1.0), Sense::hover());
            ui.painter().rect_filled(
                r,
                0,
                slate_line(191),
            );
            ui.add_space(8.0);
        } else if let Some(rest) = trimmed.strip_prefix("### ") {
            ui.add_space(8.0);
            render_inline_line(ui, rest, 15.4, text_strong(), width, true);
            ui.add_space(4.0);
        } else if let Some(rest) = trimmed.strip_prefix("## ") {
            ui.add_space(10.0);
            render_inline_line(ui, rest, 17.1, text_strong(), width, true);
            ui.add_space(5.0);
        } else if let Some(rest) = trimmed.strip_prefix("# ") {
            ui.add_space(12.0);
            render_inline_line(ui, rest, 18.9, text_strong(), width, true);
            ui.add_space(6.0);
        } else if let Some(rest) = trimmed
            .strip_prefix("- ")
            .or_else(|| trimmed.strip_prefix("* "))
            .or_else(|| trimmed.strip_prefix("• "))
        {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                ui.add_space(6.0);
                ui.label(RichText::new("•").size(14.0).color(text_muted()));
                render_inline_line(ui, rest, 14.0, text_strong(), (width - 44.0).max(80.0), false);
            });
            ui.add_space(2.0);
        } else if let Some(rest) = trimmed.strip_prefix("> ") {
            ui.add_space(2.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                let (r, _) = ui.allocate_exact_size(egui::vec2(3.0, 22.0), Sense::hover());
                ui.painter().rect_filled(r, 1, border());
                ui.add_space(12.0);
                ui.vertical(|ui| {
                    render_inline_line(
                        ui,
                        rest,
                        14.0,
                        text_muted(),
                        (width - 20.0).max(80.0),
                        false,
                    );
                });
            });
            ui.add_space(4.0);
        } else {
            render_inline_line(ui, trimmed, 14.0, text_strong(), width, false);
            ui.add_space(4.0);
        }
        i += 1;
    }
}

// ---------------------------------------------------------------------------
// Rune chrome helpers
// ---------------------------------------------------------------------------

fn capitalize(s: &str) -> String {
    let mut ch = s.chars();
    match ch.next() {
        Some(first) => first.to_uppercase().collect::<String>() + ch.as_str(),
        None => String::new(),
    }
}

fn draw_chevron_down(p: &egui::Painter, c: egui::Pos2, color: Color32) {
    let s = Stroke::new(1.5, color);
    p.line_segment([egui::pos2(c.x - 4.2, c.y - 1.8), egui::pos2(c.x, c.y + 2.4)], s);
    p.line_segment([egui::pos2(c.x + 4.2, c.y - 1.8), egui::pos2(c.x, c.y + 2.4)], s);
}


#[derive(Clone, Copy, PartialEq, Eq)]
enum WinBtn {
    Minimize,
    Maximize,
    Restore,
    Close,
}

fn win_control_at(ui: &mut egui::Ui, rect: egui::Rect, kind: WinBtn) -> bool {
    let resp = ui.interact(
        rect,
        ui.id().with(("win_ctl", kind as u8, rect.left().round() as i32)),
        Sense::click(),
    );
    let hovered = resp.hovered();
    let p = ui.painter();
    if hovered {
        if kind == WinBtn::Close {
            p.rect_filled(rect, 0, Color32::from_rgb(0xc4, 0x2b, 0x1c));
        } else {
            p.rect_filled(rect.shrink2(egui::vec2(4.0, 4.0)), 6, hover_overlay());
        }
    }
    let col = if kind == WinBtn::Close && hovered {
        Color32::WHITE
    } else {
        text_muted()
    };
    let icon = match kind {
        WinBtn::Minimize => Icon::Minimize,
        WinBtn::Maximize => Icon::Maximize,
        WinBtn::Restore => Icon::Restore,
        WinBtn::Close => Icon::Close,
    };
    paint_icon(p, rect.center(), icon, col);
    resp.clicked()
}


fn semi_inline(text: &str, size: f32, color: Color32) -> egui::text::LayoutJob {
    egui::text::LayoutJob::simple_singleline(text.to_string(), font_semibold(size), color)
}

fn exit_code_label(t: &ToolView) -> String {
    let hay = format!("{}\n{}", t.error, t.output).to_lowercase();
    for marker in [
        "exit code ",
        "exit code: ",
        "exit status ",
        "exited with code ",
        "exited with status ",
        "код возврата ",
    ] {
        if let Some(pos) = hay.find(marker) {
            let rest = &hay[pos + marker.len()..];
            let digits: String = rest
                .chars()
                .skip_while(|c| !c.is_ascii_digit())
                .take_while(|c| c.is_ascii_digit())
                .collect();
            if !digits.is_empty() {
                return format!("Код выхода {}", digits);
            }
        }
    }
    "ошибка".to_string()
}

fn fmt_session_date(ms: u64) -> Option<String> {
    if ms == 0 {
        return None;
    }
    chrono::DateTime::from_timestamp_millis(ms as i64).map(|d| d.format("%d.%m").to_string())
}

/// Composer model picker: 28px flat button, 13px muted text + 16px chevron.
/// LUMINA shared page heading: bold title and muted wrapped subtitle.
/// Paints into a fixed 78 px block.
fn nav_page_header(ui: &mut egui::Ui, width: f32, title: &str, subtitle: &str) {
    let (r, _) = ui.allocate_exact_size(egui::vec2(width, 78.0), Sense::hover());
    let p = ui.painter();
    p.text(
        egui::pos2(r.left(), r.top() + 2.0),
        Align2::LEFT_TOP,
        title,
        font_semibold(23.0),
        text_strong(),
    );
    let g = p.layout(
        subtitle.to_string(),
        FontId::proportional(12.4),
        text_muted(),
        width.min(640.0),
    );
    p.galley(egui::pos2(r.left(), r.top() + 38.0), g, text_muted());
}

fn measure_ui_text(ui: &egui::Ui, text: &str, font: FontId) -> f32 {
    ui.painter()
        .layout_no_wrap(text.to_string(), font, text_muted())
        .size()
        .x
}

fn auto_jb_pill_width(ui: &egui::Ui) -> f32 {
    let text_w = measure_ui_text(ui, "Auto JB", font_semibold(11.5));
    (8.0 + text_w + 6.0 + 22.0 + 8.0 + 1.0 + 26.0).round()
}

/// `(with metadata, without metadata)` widths of the Network Shield pill.
fn egress_pill_widths(ui: &egui::Ui, info: &EgressPillInfo) -> (f32, f32) {
    let label_w = measure_ui_text(ui, &info.label, font_semibold(11.5));
    let buttons = (if info.has_ip { 28.0 } else { 0.0 }) + 28.0;
    let compact = 10.0 + 7.0 + 6.0 + label_w + 10.0 + buttons;
    let meta_w = measure_ui_text(ui, &info.meta, FontId::new(10.5, FontFamily::Monospace));
    let full = compact + 6.0 + 1.0 + 7.0 + meta_w;
    (full.round(), compact.round())
}

fn model_selector_widget(
    ui: &mut egui::Ui,
    model: Option<&ModelItem>,
    menu_open: bool,
    reserved_after: f32,
) -> egui::Response {
    let name = model
        .map(|m| m.name.clone())
        .unwrap_or_else(|| "Модель недоступна".to_string());
    let col = text_muted();
    let font = FontId::new(13.0, FontFamily::Proportional);
    let full = ui.painter().layout_no_wrap(name, font.clone(), col);
    let max_name = (ui.available_width() - reserved_after - 38.0).clamp(40.0, 320.0);
    let text_w = full.size().x.min(max_name);
    let w = 11.0 + text_w + 4.0 + 16.0 + 7.0;
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, 28.0), Sense::click());
    let p = ui.painter();
    if resp.hovered() || menu_open {
        p.rect_filled(
            rect,
            6,
            if menu_open {
                tab_active_bg()
            } else {
                hover_overlay()
            },
        );
    }
    let mut job = egui::text::LayoutJob::simple_singleline(
        model
            .map(|m| m.name.clone())
            .unwrap_or_else(|| "Модель недоступна".to_string()),
        font,
        col,
    );
    job.wrap = egui::text::TextWrapping::truncate_at_width(max_name);
    job.wrap.max_rows = 1;
    let g = p.layout_job(job);
    let tw = g.size().x;
    p.galley(
        egui::pos2(rect.left() + 11.0, rect.center().y - g.size().y * 0.5),
        g,
        col,
    );
    draw_chevron_down(
        p,
        egui::pos2(rect.left() + 11.0 + tw + 4.0 + 8.0, rect.center().y),
        col,
    );
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(model.map_or_else(
            || "Выбрать модель или подключить провайдера".to_string(),
            |m| {
                format!(
                    "{} · {}\nВыбрать модель или подключить провайдера",
                    m.provider_name, m.name
                )
            },
        ))
}

/// Composer variant picker ("Max" / "High" ...), same flat 28px style.
fn variant_selector_width(ui: &egui::Ui, label: &str) -> f32 {
    let tw = measure_ui_text(ui, label, FontId::proportional(12.0)).min(74.0);
    11.0 + tw + 4.0 + 16.0 + 7.0
}

fn variant_selector_widget(
    ui: &mut egui::Ui,
    variants: &[String],
    current: Option<&str>,
    menu_open: bool,
) -> egui::Response {
    let label = current.map(capitalize).unwrap_or_else(|| "Стандарт".to_string());
    let enabled = variants.len() > 1;
    let col = if enabled { text_muted() } else { text_faint() };
    let mut job = egui::text::LayoutJob::simple_singleline(label.clone(), FontId::proportional(12.), col);
    job.wrap = egui::text::TextWrapping::truncate_at_width(74.);
    let g = ui.painter().layout_job(job);
    let w = 11.0 + g.size().x + 4.0 + 16.0 + 7.0;
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, 28.0), Sense::click());
    let p = ui.painter();
    if enabled && (resp.hovered() || menu_open) {
        p.rect_filled(
            rect,
            6,
            if menu_open {
                tab_active_bg()
            } else {
                hover_overlay()
            },
        );
    }
    p.galley(
        egui::pos2(rect.left() + 11.0, rect.center().y - g.size().y * 0.5),
        g.clone(),
        col,
    );
    let ccol = if enabled { text_muted() } else { text_faint() };
    draw_chevron_down(
        p,
        egui::pos2(rect.left() + 11.0 + g.size().x + 4.0 + 8.0, rect.center().y),
        ccol,
    );
    if enabled {
        resp.on_hover_cursor(egui::CursorIcon::PointingHand)
            .on_hover_text("Выбрать вариант модели")
    } else {
        resp.on_hover_text("У этой модели один вариант")
    }
}

// ---------------------------------------------------------------------------
// Auto JB: presets + engine helpers (parity with the old olliEcode editor)
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
struct AutoJbPreset {
    id: String,
    name: String,
    content: String,
}

fn auto_jb_presets_path() -> std::path::PathBuf {
    app_data_dir().join("auto-jb-presets.json")
}

fn load_auto_jb_presets() -> Vec<AutoJbPreset> {
    let Ok(text) = std::fs::read_to_string(auto_jb_presets_path()) else {
        return Vec::new();
    };
    let Ok(v) = serde_json::from_str::<Value>(&text) else {
        return Vec::new();
    };
    let Some(arr) = v.as_array() else {
        return Vec::new();
    };
    arr.iter()
        .filter_map(|e| {
            let id = e.get("id")?.as_str()?;
            let name = e.get("name")?.as_str()?;
            let content = e.get("content")?.as_str()?;
            Some(AutoJbPreset {
                id: id.to_string(),
                name: name.to_string(),
                content: content.to_string(),
            })
        })
        .collect()
}

fn save_auto_jb_presets(list: &[AutoJbPreset]) {
    let path = auto_jb_presets_path();
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let arr = Value::Array(
        list.iter()
            .map(|p| {
                serde_json::json!({
                    "id": p.id,
                    "name": p.name,
                    "content": p.content,
                })
            })
            .collect(),
    );
    if let Ok(text) = serde_json::to_string_pretty(&arr) {
        let _ = std::fs::write(path, text);
    }
}

fn new_auto_jb_preset_id() -> String {
    use std::sync::atomic::{AtomicU64, Ordering};
    static SEQ: AtomicU64 = AtomicU64::new(0);
    let seq = SEQ.fetch_add(1, Ordering::Relaxed);
    let ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    format!("preset-{ms:x}-{seq:x}")
}

/// JS `.length` counts UTF-16 code units; the engine's 750000-char limit and
/// the old dialog counter both use it.
fn utf16_len(s: &str) -> usize {
    s.encode_utf16().count()
}

#[derive(Clone, Copy)]
enum EgressAction {
    Open,
    ToggleReveal,
    Rotate,
}

#[derive(Clone, Debug)]
struct EgressPillInfo {
    tone: &'static str,
    label: String,
    meta: String,
    has_ip: bool,
    rotating: bool,
}

fn egress_method_label_ui(method: &str) -> &'static str {
    match method {
        "wireguard" => "WireGuard",
        "ssh-tunnel" => "SSH",
        "cloudflare-worker" => "CF Proxy",
        "cloudflare-warp" => "WARP",
        "proxy-pool" => "Proxy Pool",
        "tor" => "Tor",
        "auto" => "Auto",
        _ => "Direct",
    }
}

/// Status pill shown at the bottom of the workspace, ported from the old
/// olliEcode Network Shield pill (`A$n` / `H$n` in the desktop renderer).
fn egress_pill_info(v: &Value, reveal: bool, local_rotating: bool) -> EgressPillInfo {
    let state_rotating = v
        .pointer("/state/rotating")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let state = v.get("state");
    let auto_rotate = v
        .pointer("/config/autoRotateOnLimit")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let current_ip = state
        .and_then(|s| s.get("currentIp"))
        .and_then(Value::as_str)
        .unwrap_or("");
    let current_colo = state
        .and_then(|s| s.get("currentColo"))
        .and_then(Value::as_str)
        .unwrap_or("");
    let has_ip = !current_ip.is_empty();
    let meta = if has_ip {
        let shown = if reveal {
            current_ip.to_string()
        } else {
            "••••••••".to_string()
        };
        if current_colo.is_empty() {
            shown
        } else {
            format!("{shown} · {current_colo}")
        }
    } else if auto_rotate {
        "Auto-Reset Ready".to_string()
    } else {
        "Off".to_string()
    };

    if !v.is_object() || v.is_null() {
        return EgressPillInfo {
            tone: if local_rotating { "rotating" } else { "armed" },
            label: if local_rotating { "Switching…" } else { "Shield" }.to_string(),
            meta: "Connecting".to_string(),
            has_ip: false,
            rotating: local_rotating,
        };
    }

    let cfg_enabled = v
        .pointer("/config/enabled")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let method = v
        .pointer("/config/activeMethod")
        .and_then(Value::as_str)
        .unwrap_or("direct");
    let caps = v.get("capabilities");
    let warp_installed = caps
        .and_then(|c| c.get("warpInstalled"))
        .and_then(Value::as_bool);
    let warp_connected = caps
        .and_then(|c| c.get("warpConnected"))
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let warp_proxy_open = caps
        .and_then(|c| c.get("warpProxyOpen"))
        .and_then(Value::as_bool);
    let warp_status = caps
        .and_then(|c| c.get("warpStatusText"))
        .and_then(Value::as_str)
        .unwrap_or("");
    let tor_port_open = caps
        .and_then(|c| c.get("torPortOpen"))
        .and_then(Value::as_bool)
        .unwrap_or(false);

    let (tone, label): (&'static str, String) = if local_rotating {
        ("rotating", "Switching…".to_string())
    } else if state_rotating {
        ("rotating", "Resetting…".to_string())
    } else if !cfg_enabled || method == "direct" {
        if auto_rotate {
            ("armed", "Auto-Reset".to_string())
        } else {
            ("direct", "Shield Off".to_string())
        }
    } else {
        match method {
            "cloudflare-warp" => {
                if warp_installed == Some(false) {
                    ("armed", "Setup Needed".to_string())
                } else if warp_connected && warp_proxy_open != Some(false) {
                    ("protected", "Shield On".to_string())
                } else if warp_status.to_lowercase().contains("connecting") {
                    ("rotating", "Connecting…".to_string())
                } else if !warp_connected {
                    ("armed", "Shield Paused".to_string())
                } else {
                    ("protected", "Shield On".to_string())
                }
            }
            "tor" => {
                if !tor_port_open {
                    ("armed", "Starting…".to_string())
                } else {
                    ("protected", "Shield On".to_string())
                }
            }
            "proxy-pool" => {
                let proxies = v
                    .pointer("/config/proxies")
                    .and_then(Value::as_array);
                let idx = v
                    .pointer("/config/activeProxyIndex")
                    .and_then(Value::as_u64)
                    .unwrap_or(0) as usize;
                let chain = v
                    .pointer("/config/chainProxiesViaWarp")
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                let active = proxies
                    .and_then(|list| list.get(idx))
                    .or_else(|| {
                        proxies.and_then(|list| {
                            list.iter().find(|p| {
                                p.get("enabled").and_then(Value::as_bool).unwrap_or(false)
                            })
                        })
                    });
                let via_warp = active
                    .and_then(|p| p.get("viaWarp"))
                    .and_then(Value::as_bool)
                    .unwrap_or(chain);
                if via_warp {
                    if warp_installed == Some(false) {
                        ("armed", "WARP Needed".to_string())
                    } else if !warp_connected {
                        ("armed", "Connect WARP".to_string())
                    } else {
                        ("protected", "Shield (WARP+Proxy)".to_string())
                    }
                } else {
                    ("protected", "Shield (Proxy Pool)".to_string())
                }
            }
            other => (
                "protected",
                format!("Shield ({})", egress_method_label_ui(other)),
            ),
        }
    };

    EgressPillInfo {
        tone,
        label,
        meta,
        has_ip,
        rotating: local_rotating || state_rotating,
    }
}

// ---------------------------------------------------------------------------
// App
// ---------------------------------------------------------------------------

fn model_key(m: &ModelItem) -> String {
    format!("{}:{}", m.provider_id, m.id)
}

fn model_prefs_path() -> std::path::PathBuf {
    crate::warp::state_dir().join("model-prefs.json")
}

fn load_model_prefs() -> (Vec<String>, Vec<String>) {
    let Ok(text) = std::fs::read_to_string(model_prefs_path()) else {
        return (Vec::new(), Vec::new());
    };
    let Ok(v) = serde_json::from_str::<Value>(&text) else {
        return (Vec::new(), Vec::new());
    };
    let list = |k: &str| -> Vec<String> {
        v.get(k)
            .and_then(|x| x.as_array())
            .map(|a| {
                a.iter()
                    .filter_map(|x| x.as_str().map(|s| s.to_string()))
                    .collect()
            })
            .unwrap_or_default()
    };
    (list("favorites"), list("recent"))
}

fn save_model_prefs(favorites: &[String], recent: &[String]) {
    let path = model_prefs_path();
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let v = serde_json::json!({ "favorites": favorites, "recent": recent });
    if let Ok(text) = serde_json::to_string_pretty(&v) {
        let _ = std::fs::write(path, text);
    }
}

enum PickerEntry {
    Header(String),
    Row { idx: usize, show_provider: bool },
}

fn paint_check(p: &egui::Painter, c: egui::Pos2, color: Color32) {
    let s = Stroke::new(1.8, color);
    p.line_segment([egui::pos2(c.x - 5.0, c.y + 0.2), egui::pos2(c.x - 1.6, c.y + 3.6)], s);
    p.line_segment([egui::pos2(c.x - 1.6, c.y + 3.6), egui::pos2(c.x + 5.0, c.y - 3.4)], s);
}

fn paint_chevron_right(p: &egui::Painter, c: egui::Pos2, color: Color32) {
    let s = Stroke::new(1.5, color);
    p.line_segment([egui::pos2(c.x - 2.2, c.y - 4.2), egui::pos2(c.x + 2.2, c.y)], s);
    p.line_segment([egui::pos2(c.x + 2.2, c.y), egui::pos2(c.x - 2.2, c.y + 4.2)], s);
}


fn build_picker_entries(
    models: &[ModelItem],
    query: &str,
    favorites: &[String],
    recent: &[String],
) -> Vec<PickerEntry> {
    let q = query.trim().to_lowercase();
    let mut groups: Vec<(String, String, u8, Vec<usize>)> = Vec::new();
    for (i, m) in models.iter().enumerate() {
        if let Some(g) = groups.iter_mut().find(|g| g.0 == m.provider_id) {
            g.3.push(i);
        } else {
            groups.push((
                m.provider_id.clone(),
                m.provider_name.clone(),
                m.provider_rank,
                vec![i],
            ));
        }
    }
    groups.sort_by(|a, b| {
        a.2.cmp(&b.2)
            .then_with(|| a.1.to_lowercase().cmp(&b.1.to_lowercase()))
    });
    if !q.is_empty() {
        let mut out = Vec::new();
        for (_, pname, _, idxs) in groups {
            let items: Vec<usize> = idxs
                .into_iter()
                .filter(|&i| {
                    let m = &models[i];
                    m.name.to_lowercase().contains(&q)
                        || m.id.to_lowercase().contains(&q)
                        || m.provider_name.to_lowercase().contains(&q)
                })
                .collect();
            if items.is_empty() {
                continue;
            }
            out.push(PickerEntry::Header(pname));
            for i in items {
                out.push(PickerEntry::Row {
                    idx: i,
                    show_provider: false,
                });
            }
        }
        return out;
    }
    let mut key_to_idx: std::collections::HashMap<String, usize> =
        std::collections::HashMap::new();
    for (i, m) in models.iter().enumerate() {
        key_to_idx.insert(model_key(m), i);
    }
    let mut used: HashSet<String> = HashSet::new();
    let mut out = Vec::new();
    let fav_idx: Vec<usize> = favorites
        .iter()
        .filter_map(|k| key_to_idx.get(k).copied())
        .collect();
    if !fav_idx.is_empty() {
        out.push(PickerEntry::Header("Избранные".to_string()));
        for i in fav_idx {
            used.insert(model_key(&models[i]));
            out.push(PickerEntry::Row {
                idx: i,
                show_provider: true,
            });
        }
    }
    let recent_idx: Vec<usize> = recent
        .iter()
        .filter(|k| !favorites.contains(k))
        .filter_map(|k| key_to_idx.get(k).copied())
        .collect();
    if !recent_idx.is_empty() {
        out.push(PickerEntry::Header("Недавние".to_string()));
        for i in recent_idx {
            used.insert(model_key(&models[i]));
            out.push(PickerEntry::Row {
                idx: i,
                show_provider: true,
            });
        }
    }
    for (_, pname, _, idxs) in groups {
        let items: Vec<usize> = idxs
            .into_iter()
            .filter(|&i| !used.contains(&model_key(&models[i])))
            .collect();
        if items.is_empty() {
            continue;
        }
        out.push(PickerEntry::Header(pname));
        for i in items {
            out.push(PickerEntry::Row {
                idx: i,
                show_provider: false,
            });
        }
    }
    out
}

/// LUMINA left-rail workspace pages. `Home` is the chat / welcome screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum NavPage {
    Home,
    Agents,
    Usage,
    Skills,
    Desktop,
}

pub struct App {
    work: workspace::Workspace,
    backend: Backend,
    sessions: Vec<SessionItem>,
    sessions_loaded: bool,
    /// All-time token usage from the engine (footer counter + Statistics).
    stats: Option<UsageStats>,
    current_sid: Option<String>,
    current_dir: Option<String>,
    /// Parsed turns for the current session; rebuilt only when messages change.
    turns: Vec<Turn>,
    busy: bool,
    /// Click time of the last Stop request (urgent interrupt in flight).
    stopping: Option<Instant>,
    /// Local timestamp (ms) when the current busy phase was first observed.
    busy_since_ms: Option<u64>,
    input: String,
    /// Files / pasted images queued for the next prompt.
    attachments: Vec<Attachment>,
    attach_seq: u64,
    paste_seq: u32,
    /// Messages waiting for the current turn to finish.
    queue: Vec<QueueItem>,
    queue_paused: bool,
    queue_seq: u64,
    /// A prompt was just dispatched before the worker created its session.
    pending_dispatch_session: bool,
    /// Last message id processed for the current chat, and the id that was
    /// current when the latest prompt was dispatched (guards against a stale
    /// idle snapshot arriving right after dispatch and flushing the queue).
    last_msg_id: Option<String>,
    dispatch_guard_id: Option<String>,
    /// Test hooks (`DR1XXCODE_TEST_PROMPT` / `DR1XXCODE_TEST_QUEUE`) fired once.
    test_prompt_sent: bool,
    test_queue_added: bool,
    /// Signature of the last persisted composer draft (autosave debounce).
    drafts_sig: String,
    last_drafts_save: Instant,
    /// Shared egui context for restoring draft attachment previews.
    egui_ctx: Option<egui::Context>,
    /// Screen rect of the composer form on the last frame (star bubble avoids it).
    composer_rect: egui::Rect,
    models: Vec<ModelItem>,
    model_idx: usize,
    models_loaded: bool,
    engine_ok: bool,
    engine_text: String,
    context: Option<ContextData>,
    context_loading: bool,
    context_failed: bool,
    context_enter: Option<Instant>,
    ledger_open: HashSet<String>,
    old_status: CardStatus,
    v2_status: CardStatus,
    egress: String,
    settings: V2Settings,
    settings_loaded: bool,
    show_used: bool,
    show_history: bool,
    expanded_tools: HashSet<String>,
    expanded_reasoning: HashSet<String>,
    expanded_thoughts: HashSet<String>,
    expanded_users: HashSet<String>,
    expanded_tool_details: HashSet<String>,
    toast: Option<(String, Instant)>,
    last_refresh: Instant,
    last_warp_refresh: Instant,
    auto_scroll_pending: bool,
    /// LUMINA navigation: persistent left sidebar (expanded / icon rail) and
    /// the active workspace page.
    nav_open: bool,
    nav_page: NavPage,
    /// One-shot launch chime flag.
    launch_sound_done: bool,
    // ---- LUMINA motion (Layer 5): eased 0..1 progress values.
    /// Sidebar width: 0 = 56 px rail, 1 = 240 px expanded panel.
    nav_anim: f32,
    /// Non-home workspace page entrance.
    page_anim: f32,
    /// Entrance of the dotted wave on the launch screen.
    welcome_anim: f32,
    /// Appearance modal entrance.
    appear_anim: f32,
    sidebar_open: bool,
    context_open: bool,
    warp_open: bool,
    /// Last visibility value sent to the worker (drives probe throttling).
    shield_visible_sent: bool,
    /// Session tabs shown in the top strip (Rune-style), most recent last.
    tabs: Vec<String>,
    search: String,
    /// Model command-palette picker (modal).
    model_menu_open: bool,
    model_query: String,
    /// Active (hovered / keyboard-highlighted) row key `provider:id`.
    model_active: String,
    /// Variant flyout open for the active row, and highlighted flyout index.
    model_flyout: bool,
    model_flyout_idx: usize,
    model_focus_search: bool,
    /// True for the frame the picker was opened: the click that opened it
    /// must not activate a row / the backdrop under the cursor.
    model_just_opened: bool,
    model_scroll_to: Option<String>,
    /// Favorites and recents, stored as `provider:id`.
    model_favorites: Vec<String>,
    model_recent: Vec<String>,
    variant: Option<String>,
    variant_menu_open: bool,
    context_raw: bool,
    focus_search: bool,
    focus_composer: bool,
    /// Mask the current address in connection settings.
    mask_ip: bool,
    /// Shield modal view: false = Simple (Usage Shield overview), true = Advanced.
    shield_advanced: bool,
    /// Selected Shield Mode card: 0 = X-VPN, 1 = NoDramaVPN,
    /// 2 = WARP Direct, 3 = Auto, 4 = WARP Direct V2, 5 = Off.
    shield_card: u8,
    /// Advanced view tab: 0 overview, 1 VPN & SSH, 2 proxy, 3 pool & Tor, 4 log.
    shield_tab: usize,
    /// WARP protocol selection: 0 auto, 1 WireGuard (UDP), 2 MASQUE.
    warp_protocol: u8,
    shield_rotate_identity: bool,
    shield_egress_enabled: bool,
    shield_failover: Vec<String>,
    shield_max_rotations: u32,
    shield_cooldown: u32,
    shield_scope: usize,
    /// X-VPN / NoDramaVPN status and action state from the worker.
    shield: ShieldState,
    _last_len: usize,
    /// HWND of our main window (filled lazily to strip the OS caption).
    hwnd: isize,
    // ---- Appearance / companion preferences
    prefs: AppPrefs,
    appearance_open: bool,
    star_pop: bool,
    about_pop: bool,
    star_chat_open: bool,
    star_chat_input: String,
    /// Star chat history: (from_user, text).
    star_chat_msgs: Vec<(bool, String)>,
    star_reply_idx: usize,
    theme_changed: bool,
    brand_marks: [egui::TextureHandle; 2],
    about_cover: Option<egui::TextureHandle>,
    // ---- Star pet (art + settings extracted from Shield Protocol 2.1) ----
    star_tex: Vec<Option<egui::TextureHandle>>,
    /// Cached texture for the custom color: (normalized `#rrggbb`, texture).
    star_custom_tex: Option<(String, egui::TextureHandle)>,
    /// Text currently shown in the custom color HEX field.
    star_hex_input: String,
    /// HSV state of the custom pick (keeps slider drags smooth).
    star_custom_hsv: Option<(f32, f32, f32)>,
    star_tab: u8,
    pet_pos: Option<egui::Pos2>,
    pet_pointer_off: egui::Vec2,
    pet_dragging: bool,
    pet_drag_moved: bool,
    pet_wander: Option<(egui::Pos2, egui::Pos2, Instant)>,
    pet_next_wander: Option<Instant>,
    pet_bubble: Option<(String, Instant)>,
    pet_last_phrase: String,
    pet_last_react: Instant,
    pet_last_click: Option<Instant>,
    pet_flip_at: Option<Instant>,
    pet_pop_at: Option<Instant>,
    pet_emotion: String,
    pet_emotion_until: Option<Instant>,
    pet_next_blink: Instant,
    pet_blink_until: Option<Instant>,
    pet_next_idle: Instant,
    pet_greeted: bool,
    pet_rng: u64,
    pet_started: Instant,
    // ---- LUMINA star travel: hero orbit ⇄ corner companion ----
    /// Screen-space anchor (center, size) of the companion star while it sits
    /// at the heart of the welcome orbit.
    hero_star_anchor: Option<(egui::Pos2, f32)>,
    /// True while the welcome orbit is on screen (set by render_welcome).
    welcome_visible: bool,
    /// When the welcome orbit first became visible (debounce for the fly-in).
    welcome_since: Option<Instant>,
    /// True while the companion star lives in the hero orbit instead of the corner.
    pet_at_hero: bool,
    /// In-flight star move between the hero orbit and its corner home.
    star_flight: Option<StarFlight>,
    // ---- In-app updates (GitHub Releases)
    update_latest: Option<String>,
    update_url: Option<String>,
    update_checking: bool,
    update_error: Option<String>,
    update_downloading: Option<u8>,
    update_launching: Option<Instant>,
    prev_busy: bool,
    // ---- LUMINA motion: popup entrances, chat cascade & command palette
    warp_anim: f32,
    star_pop_anim: f32,
    about_anim: f32,
    star_chat_anim: f32,
    sidebar_anim: f32,
    picker_anim: f32,
    palette_anim: f32,
    palette_open: bool,
    palette_query: String,
    palette_idx: usize,
    palette_focus: bool,
    palette_just_opened: bool,
    /// Keys of the turns shown on the last frame (drives the staggered entrance).
    turn_anim_keys: Vec<String>,
    /// Number of trailing turns that are fresh and still easing in.
    turn_anim_new: usize,
    turn_anim_start: Instant,
    /// Sparkle burst around the pet after a click (hero or corner).
    pet_burst_at: Option<Instant>,
    // ---- Connect a custom OpenAI-compatible provider (opencode.json)
    provider_open: bool,
    provider_anim: f32,
    provider_name: String,
    provider_url: String,
    provider_key: String,
    provider_show_key: bool,
    provider_manual: String,
    /// Models discovered via GET /models, with a checked flag per row.
    provider_models: Vec<(String, bool)>,
    provider_fetching: bool,
    provider_fetch_rx: Option<std::sync::mpsc::Receiver<Result<Vec<String>, String>>>,
    provider_error: Option<String>,
    provider_busy: bool,
    /// True while the in-flight provider action is "add" (vs "remove").
    provider_pending_add: bool,
    provider_focus: bool,
    provider_confirm_remove: Option<String>,
    provider_custom: Vec<crate::provider::CustomProvider>,
    // ---- Auto JB (engine `/_olliecode/abliterated*`, pill + instructions modal)
    auto_jb_ready: bool,
    auto_jb_enabled: bool,
    auto_jb_busy: bool,
    auto_jb_modal_open: bool,
    auto_jb_modal_anim: f32,
    auto_jb_loading: bool,
    auto_jb_saving: bool,
    auto_jb_content: String,
    auto_jb_default: String,
    auto_jb_custom: bool,
    auto_jb_max: usize,
    auto_jb_error: Option<String>,
    auto_jb_presets: Vec<AutoJbPreset>,
    auto_jb_selected: String,
    auto_jb_preset_name_open: bool,
    auto_jb_preset_name: String,
    auto_jb_focus_preset_name: bool,
    auto_jb_confirm_delete_prompt: bool,
    auto_jb_confirm_delete_preset: bool,
    auto_jb_close_after_save: bool,
    auto_jb_pending_select: Option<String>,
    auto_jb_preset_menu_open: bool,
    // ---- Engine egress pill (Network Shield status / quick rotate)
    egress_json: Value,
    egress_reveal: bool,
    egress_rotating: bool,
    // ---- Desktop control (local stdio MCP server `--desktop-mcp`)
    desktop_enabled: bool,
    desktop_registered: bool,
    desktop_text: String,
    /// Confirmation panel is open before turning desktop access on.
    desktop_confirm: bool,
    desktop_log: Vec<String>,
    desktop_log_at: Option<Instant>,
    desktop_pending: Option<crate::desktop::PendingRequest>,
    desktop_stopped: bool,
    desktop_poll_at: Option<Instant>,
    delete_all_confirm: bool,
    delete_all_running: bool,
    /// Context-window preset waiting for the user's confirmation in the drawer.
    context_window_confirm: Option<u64>,
}

impl App {
    fn artwork(ctx: &egui::Context, name: &str, png: &[u8]) -> egui::TextureHandle {
        let image = image::load_from_memory(png).expect("bundled DR1XXCode artwork").to_rgba8();
        let size = [image.width() as usize, image.height() as usize];
        let options = egui::TextureOptions {
            mipmap_mode: Some(egui::TextureFilter::Linear),
            ..egui::TextureOptions::LINEAR
        };
        ctx.load_texture(name, egui::ColorImage::from_rgba_unmultiplied(size, image.as_raw()), options)
    }

    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let prefs = load_prefs();
        set_theme(prefs.effective_theme());
        setup_style(&cc.egui_ctx);
        // Seasonal overrides are resolved at runtime. Only explicit changes
        // should write the user's underlying theme back to disk.
        crate::sound::configure(&prefs.sounds_pack, prefs.sounds, prefs.sounds_volume);
        let backend = crate::worker::start();
        let now = Instant::now();
        let pet_seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0x9e37_79b9_7f4a_7c15);
        let pet_pos = match (prefs.star_x, prefs.star_y) {
            (Some(x), Some(y)) => Some(egui::pos2(x, y)),
            _ => None,
        };
        let (model_favorites, model_recent) = load_model_prefs();
        let mut work = workspace::Workspace::load();
        work.load_persisted_drafts();
        let launch_draft = work.take_draft("");
        let mut restored_input = launch_draft.text.clone();
        if restored_input.is_empty() {
            if let Ok(d) = std::env::var("DR1XXCODE_TEST_DRAFT") {
                if !d.is_empty() {
                    restored_input = d;
                }
            }
        }
        if std::env::var_os("DR1XXCODE_TEST_TRACE").is_some() {
            eprintln!(
                "[trace] launch draft chars={} files={}",
                launch_draft.text.chars().count(),
                launch_draft.files.len()
            );
        }
        let restored_attachments: Vec<Attachment> = launch_draft
            .files
            .iter()
            .map(|f| attachment_from_parts(Some(&cc.egui_ctx), f.name.clone(), f.data_url.clone()))
            .collect();
        // Visual-check hook: opens a dialog on an isolated launch so screenshots
        // do not depend on synthetic keyboard input.
        let open_about = std::env::var_os("DR1XXCODE_SHOW_ABOUT").is_some();
        let open_shield = std::env::var_os("DR1XXCODE_SHOW_SHIELD").is_some();
        let open_desktop = std::env::var_os("DR1XXCODE_SHOW_DESKTOP").is_some();
        let shield_adv_hook = std::env::var_os("DR1XXCODE_SHIELD_ADVANCED").is_some();
        let shield_tab_hook = std::env::var("DR1XXCODE_SHIELD_TAB")
            .ok()
            .and_then(|v| v.parse::<usize>().ok())
            .unwrap_or(0)
            .min(4);
        Self {
            backend,
            sessions: Vec::new(),
            sessions_loaded: false,
            stats: None,
            current_sid: None,
            current_dir: None,
            turns: Vec::new(),
            busy: false,
            stopping: None,
            busy_since_ms: None,
            input: restored_input,
            attachments: restored_attachments,
            attach_seq: 0,
            paste_seq: 0,
            queue: Vec::new(),
            queue_paused: false,
            queue_seq: 0,
            pending_dispatch_session: false,
            last_msg_id: None,
            dispatch_guard_id: None,
            test_prompt_sent: false,
            test_queue_added: false,
            drafts_sig: String::new(),
            last_drafts_save: now.checked_sub(Duration::from_secs(10)).unwrap_or(now),
            egui_ctx: Some(cc.egui_ctx.clone()),
            composer_rect: egui::Rect::NOTHING,
            models: crate::worker::builtin_models(),
            model_idx: 0,
            models_loaded: false,
            engine_ok: false,
            engine_text: "Подключение к движку…".to_string(),
            context: None,
            context_loading: false,
            context_failed: false,
            context_enter: None,
            ledger_open: HashSet::new(),
            old_status: CardStatus::default(),
            v2_status: CardStatus::default(),
            egress: String::new(),
            settings: V2Settings::default(),
            settings_loaded: false,
            show_used: false,
            show_history: false,
            expanded_tools: HashSet::new(),
            expanded_reasoning: HashSet::new(),
            expanded_thoughts: HashSet::new(),
            expanded_users: HashSet::new(),
            expanded_tool_details: HashSet::new(),
            toast: None,
            last_refresh: now.checked_sub(Duration::from_secs(10)).unwrap_or(now),
            last_warp_refresh: now.checked_sub(Duration::from_secs(10)).unwrap_or(now),
            auto_scroll_pending: false,
            nav_open: true,
            nav_page: if open_desktop { NavPage::Desktop } else { NavPage::Home },
            launch_sound_done: false,
            nav_anim: 1.0,
            page_anim: 1.0,
            welcome_anim: 0.0,
            appear_anim: 0.0,
            sidebar_open: false,
            context_open: false,
            warp_open: open_shield,
            shield_visible_sent: false,
            tabs: Vec::new(),
            search: String::new(),
            model_menu_open: false,
            model_query: String::new(),
            model_active: String::new(),
            model_flyout: false,
            model_flyout_idx: 0,
            model_focus_search: false,
            model_just_opened: false,
            model_scroll_to: None,
            model_favorites,
            model_recent,
            variant: None,
            variant_menu_open: false,
            context_raw: false,
            focus_search: false,
            focus_composer: true,
            work,
            mask_ip: true,
            shield_advanced: shield_adv_hook,
            shield_card: 4,
            shield_tab: shield_tab_hook,
            warp_protocol: 0,
            shield_rotate_identity: true,
            shield_egress_enabled: true,
            shield_failover: vec![
                "cloudflare-warp".into(),
                "wireguard".into(),
                "warp-direct-v2".into(),
                "direct".into(),
            ],
            shield_max_rotations: 90,
            shield_cooldown: 3,
            shield_scope: 0,
            shield: ShieldState::default(),
            _last_len: 0,
            hwnd: 0,
            prefs,
            appearance_open: false,
            star_pop: false,
            about_pop: open_about,
            star_chat_open: false,
            star_chat_input: String::new(),
            star_chat_msgs: Vec::new(),
            star_reply_idx: 0,
            theme_changed: false,
            brand_marks: [
                Self::artwork(&cc.egui_ctx, "brand-light", include_bytes!("../assets/mark.png")),
                Self::artwork(&cc.egui_ctx, "brand-ink", include_bytes!("../assets/mark-ink.png")),
            ],
            about_cover: None,
            star_tex: vec![None; STAR_COLORS.len()],
            star_custom_tex: None,
            star_hex_input: String::new(),
            star_custom_hsv: None,
            star_tab: 0,
            pet_pos,
            pet_pointer_off: egui::Vec2::ZERO,
            pet_dragging: false,
            pet_drag_moved: false,
            pet_wander: None,
            pet_next_wander: None,
            pet_bubble: None,
            pet_last_phrase: String::new(),
            pet_last_react: now.checked_sub(Duration::from_secs(10)).unwrap_or(now),
            pet_last_click: None,
            pet_flip_at: None,
            pet_pop_at: None,
            pet_emotion: "happy".to_string(),
            pet_emotion_until: None,
            pet_next_blink: now + Duration::from_millis(2600),
            pet_blink_until: None,
            pet_next_idle: now + Duration::from_secs(26),
            pet_greeted: false,
            pet_rng: pet_seed | 1,
            pet_started: now,
            hero_star_anchor: None,
            welcome_visible: false,
            welcome_since: None,
            pet_at_hero: false,
            star_flight: None,
            update_latest: None,
            update_url: None,
            update_checking: false,
            update_error: None,
            update_downloading: None,
            update_launching: None,
            prev_busy: false,
            warp_anim: if open_shield { 1.0 } else { 0.0 },
            star_pop_anim: 0.0,
            about_anim: if open_about { 1.0 } else { 0.0 },
            star_chat_anim: 0.0,
            sidebar_anim: 0.0,
            picker_anim: 0.0,
            palette_anim: 0.0,
            palette_open: false,
            palette_query: String::new(),
            palette_idx: 0,
            palette_focus: false,
            palette_just_opened: false,
            turn_anim_keys: Vec::new(),
            turn_anim_new: 0,
            turn_anim_start: now.checked_sub(Duration::from_secs(10)).unwrap_or(now),
            pet_burst_at: None,
            provider_open: false,
            provider_anim: 0.0,
            provider_name: String::new(),
            provider_url: String::new(),
            provider_key: String::new(),
            provider_show_key: false,
            provider_manual: String::new(),
            provider_models: Vec::new(),
            provider_fetching: false,
            provider_fetch_rx: None,
            provider_error: None,
            provider_busy: false,
            provider_pending_add: false,
            provider_focus: false,
            provider_confirm_remove: None,
            provider_custom: Vec::new(),
            auto_jb_ready: false,
            auto_jb_enabled: false,
            auto_jb_busy: false,
            auto_jb_modal_open: false,
            auto_jb_modal_anim: 0.0,
            auto_jb_loading: false,
            auto_jb_saving: false,
            auto_jb_content: String::new(),
            auto_jb_default: String::new(),
            auto_jb_custom: false,
            auto_jb_max: 750_000,
            auto_jb_error: None,
            auto_jb_presets: load_auto_jb_presets(),
            auto_jb_selected: "default".to_string(),
            auto_jb_preset_name_open: false,
            auto_jb_preset_name: String::new(),
            auto_jb_focus_preset_name: false,
            auto_jb_confirm_delete_prompt: false,
            auto_jb_confirm_delete_preset: false,
            auto_jb_close_after_save: false,
            auto_jb_pending_select: None,
            auto_jb_preset_menu_open: false,
            egress_json: Value::Null,
            egress_reveal: false,
            egress_rotating: false,
            desktop_enabled: crate::desktop::is_enabled(),
            desktop_registered: false,
            desktop_text: "ожидание движка…".to_string(),
            desktop_confirm: false,
            desktop_log: crate::desktop::read_log(80),
            desktop_log_at: Some(now),
            desktop_pending: crate::desktop::read_pending(),
            desktop_stopped: crate::desktop::stop_requested(),
            desktop_poll_at: Some(now),
            delete_all_confirm: false,
            delete_all_running: false,
            context_window_confirm: None,
        }
    }

    /// Strip the OS caption / resize frame from our top-level window so the
    /// egui content starts at y = 0 (winit may leave WS_CAPTION set even with
    /// `with_decorations(false)`, and re-applies styles on maximize).
    fn ensure_frameless(&mut self) {
        if self.hwnd == 0 {
            // Honour the test-instance title override so an isolated copy gets
            // the same frameless treatment as the production window.
            let title = std::env::var("DR1XXCODE_WINDOW_TITLE")
                .unwrap_or_else(|_| "DR1XXCode".to_string());
            self.hwnd = crate::winfix::find_window(&title);
        }
        if self.hwnd != 0 {
            crate::winfix::strip_caption(self.hwnd);
        }
    }

    fn send(&self, cmd: Cmd) {
        let _ = self.backend.tx.send(cmd);
    }

    /// Poll the worker only when the previous Refresh already finished
    /// (backpressure: slow engine calls can never pile up a command backlog).
    fn send_refresh(&mut self) {
        if !self.backend.refresh_busy.swap(true, Ordering::SeqCst) {
            let _ = self.backend.tx.send(Cmd::Refresh);
        }
    }

    fn send_refresh_warp(&mut self) {
        if !self.backend.warp_busy.swap(true, Ordering::SeqCst) {
            let _ = self.backend.tx.send(Cmd::RefreshWarp);
        }
    }

    fn draft_sig(&self) -> String {
        let mut h = DefaultHasher::new();
        self.current_sid.hash(&mut h);
        self.input.hash(&mut h);
        for a in &self.attachments {
            a.file.name.hash(&mut h);
            a.file.data_url.len().hash(&mut h);
            for b in a.file.data_url.as_bytes().iter().take(96) {
                b.hash(&mut h);
            }
        }
        format!("{:x}", h.finish())
    }

    /// Persist all drafts plus the active composer draft to `drafts.json`.
    fn persist_drafts(&mut self) {
        let key = self.current_sid.clone().unwrap_or_default();
        let files = saved_attachments(&self.attachments);
        let active = if self.input.is_empty() && files.is_empty() {
            None
        } else {
            Some(workspace::Draft {
                text: self.input.clone(),
                files,
            })
        };
        self.work.save_drafts(&key, active);
        self.drafts_sig = self.draft_sig();
        self.last_drafts_save = Instant::now();
    }

    fn attachment_from_saved(&self, s: &workspace::SavedAttachment) -> Attachment {
        attachment_from_parts(self.egui_ctx.as_ref(), s.name.clone(), s.data_url.clone())
    }

    /// Send a prompt straight to the worker (used by submit and queue flush).
    fn dispatch_prompt(&mut self, text: String, files: Vec<Value>) {
        if std::env::var_os("DR1XXCODE_TEST_TRACE").is_some() {
            eprintln!("[trace] dispatch_prompt sid={:?} text={:?}", self.current_sid, text);
        }
        self.work.departure = self.work.orbit.take().map(|rect| (Instant::now(), rect));
        if self.current_sid.is_none() {
            self.pending_dispatch_session = true;
        }
        self.dispatch_guard_id = self.last_msg_id.clone();
        self.busy = true;
        self.busy_since_ms = Some(crate::warp::now_ms());
        self.auto_scroll_pending = true;
        self.focus_composer = true;
        self.play_sfx(crate::sound::Sfx::Send);
        let model = self.selected_model_value();
        self.send(Cmd::SendPrompt {
            sid: self.current_sid.clone(),
            model,
            text,
            files,
        });
    }

    /// Send the next queued message for the current chat once idle. Stopping a
    /// turn pauses the queue; natural completion resumes it automatically.
    fn flush_queue_if_idle(&mut self) {
        if self.busy
            || self.stopping.is_some()
            || self.queue_paused
            || self.queue.is_empty()
            || !self.engine_ok
        {
            return;
        }
        let idx = self.queue.iter().position(|q| match (&q.sid, &self.current_sid) {
            (Some(qs), Some(cs)) => qs == cs,
            (Some(_), None) => false,
            (None, _) => true,
        });
        let Some(i) = idx else { return };
        let item = self.queue.remove(i);
        let text = item.text.trim().to_string();
        if text.is_empty() && item.files.is_empty() {
            return;
        }
        if self.nav_page != NavPage::Home {
            self.go_page(NavPage::Home);
        }
        if std::env::var_os("DR1XXCODE_TEST_TRACE").is_some() {
            eprintln!("[trace] flush_queue dispatch {:?}", text);
        }
        self.dispatch_prompt(text, item.files);
    }

    /// Pressing Stop uses the dedicated urgent channel: it never waits behind
    /// the worker's polling commands.
    fn request_stop(&mut self) {
        if self.stopping.is_some() {
            return;
        }
        self.stopping = Some(Instant::now());
        if std::env::var_os("DR1XXCODE_TEST_TRACE").is_some() {
            eprintln!("[trace] request_stop busy={} sid={:?}", self.busy, self.current_sid);
        }
        let _ = self.backend.stop.send(());
        self.play_sfx(crate::sound::Sfx::Click);
    }

    fn finish_stop(&mut self, ok: bool, message: String) {
        let was_stopping = self.stopping.take().is_some();
        if std::env::var_os("DR1XXCODE_TEST_TRACE").is_some() {
            eprintln!("[trace] finish_stop ok={ok} was_stopping={was_stopping} msg={message}");
        }
        self.busy = false;
        self.busy_since_ms = None;
        self.prev_busy = false;
        self.queue_paused = true;
        if !ok {
            if message.is_empty() {
                self.show_toast("Не удалось остановить".to_string());
            } else {
                self.show_toast(format!("Стоп: {message}"));
            }
        } else if was_stopping {
            self.show_toast("Остановлено".to_string());
        }
        self.send_refresh();
    }

    /// Reset every chat-scoped piece of UI state after the worker deleted all
    /// sessions on the engine.
    fn clear_after_delete_all(&mut self) {
        self.current_sid = None;
        self.current_dir = None;
        self.turns.clear();
        self._last_len = 0;
        self.last_msg_id = None;
        self.dispatch_guard_id = None;
        self.pending_dispatch_session = false;
        self.busy = false;
        self.stopping = None;
        self.busy_since_ms = None;
        self.prev_busy = false;
        self.queue.clear();
        self.queue_paused = false;
        self.sessions.clear();
        self.sessions_loaded = true;
        self.tabs.clear();
        self.context = None;
        self.context_loading = false;
        self.context_failed = false;
        self.ledger_open.clear();
        self.expanded_tools.clear();
        self.expanded_reasoning.clear();
        self.expanded_thoughts.clear();
        self.expanded_users.clear();
        self.expanded_tool_details.clear();
        self.turn_anim_keys.clear();
        self.input.clear();
        self.attachments.clear();
        self.auto_scroll_pending = false;
        self.work.clear_all_chats();
        self.drafts_sig.clear();
        self.last_drafts_save = Instant::now();
        self.delete_all_confirm = false;
        self.sidebar_open = false;
        self.context_open = false;
        self.nav_page = NavPage::Home;
    }

    fn selected_model(&self) -> Option<&ModelItem> {
        self.models.get(self.model_idx)
    }

    /// `provider:id` key of the model currently selected in the composer.
    fn selected_key(&self) -> String {
        self.selected_model().map(model_key).unwrap_or_default()
    }

    fn current_variant(&self) -> Option<String> {
        let m = self.models.get(self.model_idx)?;
        if let Some(v) = &self.variant {
            if m.variants.iter().any(|x| x == v) {
                return Some(v.clone());
            }
        }
        None
    }

    fn selected_model_value(&self) -> Value {
        let mut v = self
            .selected_model()
            .map(|m| m.value.clone())
            .unwrap_or_else(|| {
                serde_json::json!({"id":"deepseek-v4.1-flash-free","providerID":"opencode"})
            });
        if let Some(obj) = v.as_object_mut() {
            match self.current_variant() {
                Some(var) => {
                    obj.insert("variant".to_string(), Value::String(var));
                }
                None => {
                    obj.remove("variant");
                }
            }
        }
        v
    }

    fn open_model_picker(&mut self) {
        self.model_menu_open = true;
        self.variant_menu_open = false;
        self.star_chat_open = false;
        self.star_pop = false;
        self.about_pop = false;
        self.sidebar_open = false;
        self.play_sfx(crate::sound::Sfx::Open);
        self.model_query.clear();
        self.model_flyout = false;
        self.model_flyout_idx = 0;
        self.model_focus_search = true;
        self.model_just_opened = true;
        // Start with the current model highlighted (and scrolled to).
        let cur = self.selected_key();
        self.model_active = cur.clone();
        if !cur.is_empty() {
            self.model_scroll_to = Some(cur);
        }
    }

    fn close_model_picker(&mut self) {
        self.focus_composer = true;
        self.model_menu_open = false;
        self.model_flyout = false;
        self.model_query.clear();
        self.play_sfx(crate::sound::Sfx::Close);
    }

    fn toggle_model_favorite(&mut self, key: &str) {
        if key.is_empty() {
            return;
        }
        if let Some(pos) = self.model_favorites.iter().position(|k| k == key) {
            self.model_favorites.remove(pos);
        } else {
            self.model_favorites.push(key.to_string());
        }
        save_model_prefs(&self.model_favorites, &self.model_recent);
    }

    /// Selects a model (optionally setting its variant) and records it as recent.
    fn select_model_at(&mut self, idx: usize, variant: Option<Option<String>>) {
        let Some(m) = self.models.get(idx) else {
            return;
        };
        let key = model_key(m);
        if idx != self.model_idx {
            self.model_idx = idx;
            self.variant = None;
        }
        if let Some(v) = variant {
            let valid = v.filter(|x| {
                self.models
                    .get(idx)
                    .map(|m| m.variants.iter().any(|y| y == x))
                    .unwrap_or(false)
            });
            self.variant = valid;
        }
        self.model_recent.retain(|k| k != &key);
        self.model_recent.insert(0, key);
        self.model_recent.truncate(12);
        save_model_prefs(&self.model_favorites, &self.model_recent);
        let val = self.selected_model_value();
        self.send(Cmd::SetModel(val));
    }

    fn toggle_context(&mut self) {
        self.context_open = !self.context_open;
        if self.context_open {
            self.context_enter = Some(Instant::now());
            self.refresh_inspector();
            self.play_sfx(crate::sound::Sfx::Open);
        } else {
            self.focus_composer = true;
            self.play_sfx(crate::sound::Sfx::Close);
        }
    }

    fn toggle_warp(&mut self) {
        self.warp_open = !self.warp_open;
        if self.warp_open {
            // Keep the selected Shield Mode card in sync with the saved mode.
            self.shield_card = shield_card_for_mode(&self.shield.mode);
            self.send_refresh_warp();
        }
    }

    /// Adds a session to the top tab strip, keeping at most 7 tabs open and
    /// evicting the oldest non-active one.
    fn add_tab(&mut self, sid: &str) {
        if let Some(pos) = self.tabs.iter().position(|t| t == sid) {
            self.tabs.remove(pos);
        }
        self.tabs.push(sid.to_string());
        while self.tabs.len() > 7 {
            let cur = self.current_sid.clone().unwrap_or_default();
            if let Some(pos) = self.tabs.iter().position(|t| *t != cur) {
                self.tabs.remove(pos);
            } else {
                break;
            }
        }
    }

    fn show_toast(&mut self, text: String) {
        self.toast = Some((text, Instant::now()));
    }

    fn drain_events(&mut self) {
        let mut events: Vec<Evt> = Vec::new();
        while events.len() < 128 {
            match self.backend.rx.try_recv() {
                Ok(evt) => events.push(evt),
                Err(_) => break,
            }
        }
        // Only the newest `Current` snapshot per session matters: rebuilding
        // turns several times in one frame is wasted work.
        let mut seen_sids: Vec<String> = Vec::new();
        let mut keep = vec![true; events.len()];
        for i in (0..events.len()).rev() {
            if let Evt::Current { sid, .. } = &events[i] {
                if seen_sids.iter().any(|s| s == sid) {
                    keep[i] = false;
                } else {
                    seen_sids.push(sid.clone());
                }
            }
        }
        let events: Vec<Evt> = events
            .into_iter()
            .zip(keep)
            .filter_map(|(e, k)| if k { Some(e) } else { None })
            .collect();
        for evt in events {
            match evt {
                Evt::EngineStatus { ok, text } => {
                    self.engine_ok = ok;
                    self.engine_text = text;
                }
                Evt::Sessions(list) => {
                    let first_load = !self.sessions_loaded;
                    self.sessions = list;
                    self.sessions_loaded = true;
                    if first_load && self.tabs.is_empty() {
                        self.tabs = self
                            .sessions
                            .iter()
                            .take(6)
                            .map(|s| s.id.clone())
                            .collect();
                    }
                    // Start on a clean workspace. History remains available without creating a session.
                }
                Evt::Stats(st) => {
                    self.stats = Some(st);
                }
                Evt::ProviderResult { ok, message } => {
                    self.provider_busy = false;
                    if ok {
                        self.provider_error = None;
                        if self.provider_pending_add {
                            self.provider_open = false;
                            self.reset_provider_form();
                            self.show_toast(message);
                            // Reopen the picker so the freshly added models are visible.
                            self.open_model_picker();
                        } else {
                            self.provider_custom = crate::provider::list_custom();
                            self.provider_confirm_remove = None;
                            self.show_toast(message);
                            self.play_sfx(crate::sound::Sfx::Done);
                        }
                    } else if self.provider_open {
                        self.provider_error = Some(message);
                        self.play_sfx(crate::sound::Sfx::Error);
                    } else {
                        self.show_toast(message);
                    }
                }
                Evt::Models(list) => {
                    // Keep the current selection when the full catalog arrives;
                    // otherwise fall back to the first model of the catalog.
                    let prev_key = self.selected_key();
                    let prev_id = self
                        .selected_model()
                        .map(|m| m.id.clone())
                        .unwrap_or_default();
                    if !list.is_empty() {
                        self.models = list;
                    }
                    self.models_loaded = true;
                    if let Some(idx) = self.models.iter().position(|m| model_key(m) == prev_key) {
                        self.model_idx = idx;
                    } else if let Some(idx) = self.models.iter().position(|m| m.id == prev_id) {
                        self.model_idx = idx;
                    } else if self.model_idx >= self.models.len() {
                        self.model_idx = 0;
                    }
                    if let Some(m) = self.models.get(self.model_idx) {
                        let valid = self
                            .variant
                            .as_ref()
                            .map(|v| m.variants.iter().any(|x| x == v))
                            .unwrap_or(false);
                        if !valid {
                            self.variant = None;
                        }
                    }
                    if self.model_active.is_empty() {
                        self.model_active = self.selected_key();
                    }
                    let model = self.selected_model_value();
                    self.send(Cmd::SetModel(model));
                }
                Evt::SessionSelected {
                    created, sid,
                    model,
                    directory,
                } => {
                    // The worker allocates a session on the fly for a prompt
                    // sent from the launch screen: keep the pending busy state
                    // until the first Current snapshot arrives.
                    let keep_busy = self.pending_dispatch_session && self.busy;
                    self.pending_dispatch_session = false;
                    self.swap_draft(&sid, created);
                    self.current_sid = Some(sid.clone());
                    self.current_dir = directory;
                    self.add_tab(&sid);
                    self.turns.clear();
                    self._last_len = 0;
                    self.last_msg_id = None;
                    self.dispatch_guard_id = None;
                    self.auto_scroll_pending = true;
                    self.busy = keep_busy;
                    self.prev_busy = false;
                    if !keep_busy {
                        self.stopping = None;
                        self.busy_since_ms = None;
                    }
                    self.expanded_tools.clear();
                    self.expanded_reasoning.clear();
                    self.expanded_thoughts.clear();
                    self.expanded_users.clear();
                    self.expanded_tool_details.clear();
                    self.context = None;
                    self.context_loading = true;
                    self.context_failed = false;
                    self.context_raw = false;
                    self.ledger_open.clear();
                    self.model_menu_open = false;
                    self.variant_menu_open = false;
                    self.sidebar_open = false;
                    self.focus_composer = true;
                    let mut wanted_variant: Option<String> = None;
                    if let Some(m) = model {
                        let mid = m.get("id").and_then(|v| v.as_str()).unwrap_or("");
                        let mprov = m
                            .get("providerID")
                            .and_then(|v| v.as_str())
                            .unwrap_or("");
                        wanted_variant = m
                            .get("variant")
                            .and_then(|v| v.as_str())
                            .map(|s| s.to_string());
                        if let Some(idx) = self
                            .models
                            .iter()
                            .position(|mi| mi.id == mid && (mprov.is_empty() || mi.provider_id == mprov))
                        {
                            self.model_idx = idx;
                        }
                    }
                    let known = self
                        .models
                        .get(self.model_idx)
                        .map(|m| {
                            wanted_variant
                                .as_ref()
                                .map(|v| m.variants.iter().any(|x| x == v))
                                .unwrap_or(false)
                        })
                        .unwrap_or(false);
                    self.variant = if known { wanted_variant } else { None };
                    self.model_active = self.selected_key();
                    // Always fetch the context breakdown: the header token ring
                    // and the context modal both read from it.
                    self.send(Cmd::LoadContext {
                        sid: self.current_sid.clone(),
                    });
                }
                Evt::Current {
                    sid,
                    messages,
                    busy,
                } => {
                    let last_id = messages
                        .last()
                        .and_then(|m| m.get("id"))
                        .and_then(|v| v.as_str())
                        .map(|s| s.to_string());
                    let same_chat = self.current_sid.as_deref() == Some(sid.as_str());
                    // A snapshot computed before our prompt reached the worker
                    // can arrive right after dispatch; flipping to idle on it
                    // would prematurely flush the queue.
                    let stale_idle = same_chat
                        && !busy
                        && self.busy
                        && self.stopping.is_none()
                        && self.dispatch_guard_id.is_some()
                        && last_id == self.dispatch_guard_id;
                    if std::env::var_os("DR1XXCODE_TEST_TRACE").is_some() && busy != self.busy {
                        eprintln!(
                            "[trace] Current busy={busy} (was {}) msgs={} stopping={} stale={stale_idle}",
                            self.busy,
                            messages.len(),
                            self.stopping.is_some()
                        );
                    }
                    if !stale_idle {
                        if busy {
                            self.dispatch_guard_id = None;
                        }
                        if same_chat {
                            let len = messages.len();
                            if len != self._last_len {
                                if self._last_len == 0 { self.auto_scroll_pending = true; }
                                self._last_len = len;
                            }
                            if busy && !self.busy {
                                self.busy_since_ms = Some(crate::warp::now_ms());
                            }
                            if !busy {
                                self.busy_since_ms = None;
                                if self.stopping.is_some() {
                                    // The engine settled before our StopResult arrived.
                                    self.stopping = None;
                                    self.queue_paused = true;
                                    self.prev_busy = false;
                                }
                            }
                            self.busy = busy;
                            self.last_msg_id = last_id;
                            self.turns = build_turns(&messages);
                        }
                    }
                }
                Evt::Context(data) => {
                    if self.current_sid.as_deref() == Some(data.sid.as_str()) {
                        self.context = Some(data);
                        self.context_loading = false;
                        self.context_failed = false;
                    }
                }
                Evt::ContextFailed(sid) => {
                    if self.current_sid.as_deref() == Some(sid.as_str()) {
                        self.context_loading = false;
                        self.context_failed = true;
                    }
                }
                Evt::Warp {
                    old,
                    v2,
                    egress,
                    egress_data,
                    shield,
                } => {
                    self.old_status = old;
                    self.v2_status = v2;
                    self.egress = egress;
                    self.egress_json = egress_data;
                    self.shield_card = shield_card_for_mode(&shield.mode);
                    self.shield = shield;
                    if !self.settings_loaded {
                        if let Some(v2s) = self.v2_status.v2.as_ref() {
                            self.settings = v2s.settings.clone();
                            self.settings_loaded = true;
                        }
                    }
                }
                Evt::AutoJbStatus {
                    ok,
                    enabled,
                    error,
                } => {
                    let was_busy = self.auto_jb_busy;
                    self.auto_jb_busy = false;
                    if ok {
                        self.auto_jb_ready = true;
                        self.auto_jb_enabled = enabled;
                    } else {
                        if was_busy || (error.is_some() && self.auto_jb_ready) {
                            if let Some(err) = error {
                                self.show_toast(format!("Auto JB: {err}"));
                            } else {
                                self.show_toast("Auto JB: не удалось изменить состояние.".to_string());
                            }
                        }
                    }
                }
                Evt::AutoJbContent {
                    ok,
                    content,
                    default,
                    custom,
                    max,
                    error,
                } => {
                    self.auto_jb_loading = false;
                    if ok {
                        self.auto_jb_content = content.clone();
                        self.auto_jb_default = default;
                        self.auto_jb_custom = custom;
                        if max > 0 {
                            self.auto_jb_max = max;
                        }
                        self.auto_jb_error = None;
                        self.auto_jb_selected = if custom {
                            self.auto_jb_presets
                                .iter()
                                .find(|p| p.content == content)
                                .map(|p| p.id.clone())
                                .unwrap_or_else(|| "custom".to_string())
                        } else {
                            "default".to_string()
                        };
                    } else {
                        self.auto_jb_error = Some(error.unwrap_or_else(|| "Unknown error".into()));
                    }
                }
                Evt::AutoJbSaved {
                    ok,
                    reset,
                    content,
                    custom,
                    default,
                    max,
                    enabled,
                    error,
                } => {
                    self.auto_jb_saving = false;
                    if let Some(en) = enabled {
                        self.auto_jb_ready = true;
                        self.auto_jb_enabled = en;
                    }
                    if ok {
                        self.auto_jb_error = None;
                        self.auto_jb_custom = custom;
                        self.auto_jb_content = content.clone();
                        if reset {
                            self.auto_jb_default = default;
                            if max > 0 {
                                self.auto_jb_max = max;
                            }
                            self.auto_jb_selected = "default".to_string();
                            self.auto_jb_pending_select = None;
                        } else {
                            let trimmed = !content.trim().is_empty();
                            if let Some(sel) = self.auto_jb_pending_select.take() {
                                self.auto_jb_selected = if trimmed { sel } else { "default".to_string() };
                            } else {
                                self.auto_jb_selected = if !trimmed {
                                    "default".to_string()
                                } else if let Some(p) = self
                                    .auto_jb_presets
                                    .iter()
                                    .find(|p| p.content == content)
                                {
                                    p.id.clone()
                                } else {
                                    "custom".to_string()
                                };
                            }
                        }
                        self.auto_jb_confirm_delete_prompt = false;
                        self.auto_jb_confirm_delete_preset = false;
                        if self.auto_jb_close_after_save {
                            self.auto_jb_close_after_save = false;
                            self.auto_jb_modal_open = false;
                            self.play_sfx(crate::sound::Sfx::Done);
                        }
                    } else {
                        self.auto_jb_pending_select = None;
                        self.auto_jb_close_after_save = false;
                        self.auto_jb_error = Some(error.unwrap_or_else(|| "Unknown error".into()));
                        self.play_sfx(crate::sound::Sfx::Error);
                    }
                }
                Evt::EgressRotated {
                    ok: _,
                    title,
                    description,
                } => {
                    self.egress_rotating = false;
                    if description.is_empty() {
                        self.show_toast(title);
                    } else {
                        self.show_toast(format!("{title} — {description}"));
                    }
                    self.send_refresh_warp();
                }
                Evt::ShieldDone {
                    title,
                    ok,
                    message,
                } => {
                    self.show_toast(format!(
                        "{title}: {}{}",
                        if ok { "готово — " } else { "ошибка — " },
                        message
                    ));
                }
                Evt::RotationDone {
                    title,
                    ok,
                    message,
                } => {
                    self.show_toast(format!(
                        "{title}: {}{}",
                        if ok { "готово — " } else { "ошибка — " },
                        message
                    ));
                    self.send_refresh_warp();
                }
                Evt::WarpProgress { prefix, message } => {
                    let st = if prefix == "warp-direct-v2" {
                        &mut self.v2_status
                    } else {
                        &mut self.old_status
                    };
                    st.progress = message;
                    st.busy = true;
                }
                Evt::WarpPoke => {
                    self.send_refresh_warp();
                }
                Evt::Toast(msg) => {
                    if msg.starts_with("Не удалось отправить") || msg.starts_with("Не удалось создать чат")
                    {
                        self.busy = false;
                    }
                    self.show_toast(msg);
                }
                Evt::Update {
                    latest,
                    tag: _tag,
                    url,
                    newer,
                    error,
                } => {
                    self.update_checking = false;
                    self.update_error = error;
                    if newer && latest.is_some() {
                        self.update_latest = latest;
                        self.update_url = url;
                    } else {
                        self.update_latest = None;
                        self.update_url = None;
                    }
                }
                Evt::StopResult { ok, message } => {
                    self.finish_stop(ok, message);
                }
                Evt::Desktop {
                    enabled,
                    registered,
                    text,
                } => {
                    self.desktop_enabled = enabled;
                    self.desktop_registered = registered;
                    self.desktop_text = text;
                }
                Evt::ImportDone { ok, sid, message } => {
                    if ok {
                        self.show_toast(message);
                        if let Some(sid) = sid {
                            self.nav_page = NavPage::Home;
                            self.send(Cmd::SelectSession(sid));
                        }
                    } else {
                        self.show_toast(format!("Импорт чата не удался: {message}"));
                    }
                }
                Evt::DeleteAllDone {
                    ok,
                    deleted,
                    failed,
                    remaining,
                    message,
                } => {
                    self.delete_all_running = false;
                    if ok {
                        self.clear_after_delete_all();
                    }
                    if failed > 0 || remaining > 0 {
                        self.show_toast(format!("Не все чаты удалены: {message}"));
                    } else {
                        self.show_toast(format!("Все чаты удалены ({deleted})"));
                    }
                }
                Evt::UpdateProgress(pct) => {
                    self.update_downloading = Some(pct);
                }
                Evt::UpdateReady { version } => {
                    self.show_toast(format!(
                        "DR1XXCode {version} установлен — перезапускаю…"
                    ));
                    self.update_launching = Some(Instant::now());
                }
                Evt::UpdateError(msg) => {
                    self.update_downloading = None;
                    self.update_error = Some(msg.clone());
                    self.show_toast(msg);
                }
            }
        }
    }

    fn submit_prompt(&mut self) {
        let text = self.input.trim().to_string();
        if text.is_empty() && self.attachments.is_empty() {
            return;
        }
        if !self.engine_ok {
            self.show_toast("Движок ещё подключается. Черновик сохранён в окне.".into());
            return;
        }
        // While the model is working (or stopping), Enter / Send queues the
        // message instead of ignoring it.
        if self.busy || self.stopping.is_some() {
            let files = prompt_files_from_attachments(&self.attachments);
            let names: Vec<String> = self.attachments.iter().map(|a| a.file.name.clone()).collect();
            self.queue_seq = self.queue_seq.wrapping_add(1);
            let id = self.queue_seq;
            self.queue.push(QueueItem {
                id,
                sid: self.current_sid.clone(),
                text,
                files,
                names,
            });
            self.input.clear();
            self.attachments.clear();
            self.persist_drafts();
            self.focus_composer = true;
            self.play_sfx(crate::sound::Sfx::Send);
            self.show_toast("Сообщение добавлено в очередь".to_string());
            return;
        }
        let files = prompt_files_from_attachments(&self.attachments);
        self.input.clear();
        self.attachments.clear();
        self.persist_drafts();
        self.queue_paused = false;
        self.dispatch_prompt(text, files);
    }

    /// Build a composer attachment, creating a small preview texture for images.
    fn push_attachment(&mut self, ctx: &egui::Context, file: crate::paste::PastedFile) {
        if self.attachments.len() >= 8 {
            self.show_toast("К сообщению можно прикрепить до 8 файлов".to_string());
            return;
        }
        self.attach_seq = self.attach_seq.wrapping_add(1);
        let seq = self.attach_seq;
        let tex = file.preview_rgba.as_ref().and_then(|(w, h, rgba)| {
            let (tw, th, trgba) = crate::paste::thumbnail_rgba(*w, *h, rgba, 128);
            if tw == 0 || th == 0 {
                return None;
            }
            let img = egui::ColorImage::from_rgba_unmultiplied([tw as usize, th as usize], &trgba);
            Some(ctx.load_texture(
                format!("drx_attachment_{seq}"),
                img,
                egui::TextureOptions::LINEAR,
            ))
        });
        self.attachments.push(Attachment { file, tex });
        self.play_sfx(crate::sound::Sfx::Click);
    }

    /// Reset the connect-provider dialog fields.
    fn reset_provider_form(&mut self) {
        self.provider_name.clear();
        self.provider_url.clear();
        self.provider_key.clear();
        self.provider_show_key = false;
        self.provider_manual.clear();
        self.provider_models.clear();
        self.provider_fetching = false;
        self.provider_fetch_rx = None;
        self.provider_error = None;
        self.provider_busy = false;
        self.provider_pending_add = false;
        self.provider_confirm_remove = None;
        self.provider_focus = true;
    }

    fn open_provider_dialog(&mut self) {
        self.model_menu_open = false;
        self.model_flyout = false;
        self.model_query.clear();
        self.reset_provider_form();
        self.provider_custom = crate::provider::list_custom();
        self.provider_open = true;
        self.provider_anim = 0.0;
        self.play_sfx(crate::sound::Sfx::Open);
    }

    fn new_chat(&mut self) {
        self.nav_page = NavPage::Home;
        self.page_anim = 0.0;
        self.welcome_anim = 0.0;
        self.play_sfx(crate::sound::Sfx::NewChat);
        let model = self.selected_model_value();

        self.context_open=false;
        self.send(Cmd::NewSession(model));
    }

    // -----------------------------------------------------------------------
    // LUMINA left navigation sidebar + workspace pages (base layer)
    // -----------------------------------------------------------------------

    fn dialog_open(&self) -> bool {
        self.palette_open
            || self.provider_open
            || self.auto_jb_modal_open
            || self.appearance_open
            || self.star_pop
            || self.about_pop
            || self.model_menu_open
            || self.star_chat_open
            || self.warp_open
            || self.sidebar_open
            || self.variant_menu_open
            || self.delete_all_confirm
    }

    fn open_auto_jb_modal(&mut self) {
        self.auto_jb_presets = load_auto_jb_presets();
        self.auto_jb_modal_open = true;
        self.auto_jb_loading = true;
        self.auto_jb_saving = false;
        self.auto_jb_error = None;
        self.auto_jb_content.clear();
        self.auto_jb_default.clear();
        self.auto_jb_custom = false;
        self.auto_jb_max = 750_000;
        self.auto_jb_selected = "default".to_string();
        self.auto_jb_preset_name_open = false;
        self.auto_jb_preset_name.clear();
        self.auto_jb_focus_preset_name = false;
        self.auto_jb_confirm_delete_prompt = false;
        self.auto_jb_confirm_delete_preset = false;
        self.auto_jb_close_after_save = false;
        self.auto_jb_pending_select = None;
        self.auto_jb_preset_menu_open = false;
        self.auto_jb_modal_anim = if self.motion_enabled() { 0.0 } else { 1.0 };
        self.send(Cmd::AutoJbLoadContent);
        self.play_sfx(crate::sound::Sfx::Open);
    }

    fn close_auto_jb_modal(&mut self) {
        if self.auto_jb_saving {
            return;
        }
        self.auto_jb_modal_open = false;
        self.auto_jb_loading = false;
        self.auto_jb_preset_name_open = false;
        self.auto_jb_preset_name.clear();
        self.auto_jb_preset_menu_open = false;
        self.auto_jb_confirm_delete_prompt = false;
        self.auto_jb_confirm_delete_preset = false;
        self.auto_jb_pending_select = None;
        self.auto_jb_close_after_save = false;
        self.auto_jb_error = None;
        self.play_sfx(crate::sound::Sfx::Close);
    }

    /// Persist a named preset (or update the preset with the same name) and
    /// save its content as the active Auto JB instruction set.
    fn auto_jb_save_preset(&mut self) {
        if self.auto_jb_saving || self.auto_jb_loading {
            return;
        }
        let name = self.auto_jb_preset_name.trim().to_string();
        if name.is_empty() {
            return;
        }
        let content = self.auto_jb_content.clone();
        let existing = self
            .auto_jb_presets
            .iter()
            .position(|p| p.name.to_lowercase() == name.to_lowercase());
        let id = existing
            .map(|i| self.auto_jb_presets[i].id.clone())
            .unwrap_or_else(new_auto_jb_preset_id);
        let preset = AutoJbPreset {
            id: id.clone(),
            name,
            content: content.clone(),
        };
        if let Some(i) = existing {
            self.auto_jb_presets[i] = preset;
        } else {
            self.auto_jb_presets.push(preset);
            if self.auto_jb_presets.len() > 25 {
                let drop_n = self.auto_jb_presets.len() - 25;
                self.auto_jb_presets.drain(0..drop_n);
            }
        }
        save_auto_jb_presets(&self.auto_jb_presets);
        self.auto_jb_preset_name.clear();
        self.auto_jb_preset_name_open = false;
        self.auto_jb_pending_select = Some(id);
        self.auto_jb_close_after_save = false;
        self.auto_jb_saving = true;
        self.auto_jb_error = None;
        self.send(Cmd::AutoJbSaveContent {
            content: Some(content),
        });
    }

    /// Save the editor contents using the same follow-up rules as the old
    /// Auto JB dialog: main Save closes the dialog on success.
    fn auto_jb_save_editor(&mut self, close_after: bool) {
        if self.auto_jb_saving || self.auto_jb_loading {
            return;
        }
        if utf16_len(&self.auto_jb_content) > self.auto_jb_max {
            return;
        }
        if close_after {
            self.auto_jb_pending_select = Some(self.auto_jb_selected.clone());
        } else {
            self.auto_jb_pending_select = None;
        }
        self.auto_jb_close_after_save = close_after;
        self.auto_jb_saving = true;
        self.auto_jb_error = None;
        self.send(Cmd::AutoJbSaveContent {
            content: Some(self.auto_jb_content.clone()),
        });
    }

    /// Reset the instruction set to the bundled sheet ("Clear to empty",
    /// "Delete prompt" and choosing "Empty (default)").
    fn auto_jb_reset(&mut self) {
        if self.auto_jb_saving || self.auto_jb_loading {
            return;
        }
        self.auto_jb_pending_select = None;
        self.auto_jb_close_after_save = false;
        self.auto_jb_saving = true;
        self.auto_jb_error = None;
        self.send(Cmd::AutoJbSaveContent { content: None });
    }
    /// Switch the LUMINA workspace page with an entrance transition.
    fn go_page(&mut self, page: NavPage) {
        if self.nav_page != page {
            self.nav_page = page;
            self.page_anim = 0.0;
            if page == NavPage::Home {
                self.welcome_anim = 0.0;
            }
            self.play_sfx(crate::sound::Sfx::Toggle);
        }
    }

    fn render_nav_page(&mut self, ui: &mut egui::Ui) {
        let e = ease_out_cubic(self.page_anim);
        if self.motion_enabled() && e < 1.0 {
            ui.set_opacity(0.5 + 0.5 * e);
        }
        match self.nav_page {
            NavPage::Home => {}
            NavPage::Agents => self.render_agents_page(ui),
            NavPage::Usage => self.render_usage_page(ui),
            NavPage::Skills => self.render_skills_page(ui),
            NavPage::Desktop => self.render_desktop_page(ui),
        }
    }

    fn render_desktop_page(&mut self, ui: &mut egui::Ui) {
        let mut toggle: Option<bool> = None;
        let mut clear_log = false;
        let mut stop_action: Option<bool> = None;
        let mut decision: Option<(String, String)> = None;
        let mut revoke_app: Option<String> = None;
        let now = Instant::now();
        if self
            .desktop_log_at
            .map(|t| now.duration_since(t) >= Duration::from_millis(1200))
            .unwrap_or(true)
        {
            self.desktop_log_at = Some(now);
            self.desktop_log = crate::desktop::read_log(80);
        }
        if self
            .desktop_poll_at
            .map(|t| now.duration_since(t) >= Duration::from_millis(500))
            .unwrap_or(true)
        {
            self.desktop_poll_at = Some(now);
            self.desktop_pending = crate::desktop::read_pending();
            self.desktop_stopped = crate::desktop::stop_requested();
        }
        let state_color = if !self.desktop_enabled {
            text_faint()
        } else if self.desktop_registered {
            success()
        } else {
            warning()
        };
        egui::ScrollArea::vertical()
            .id_salt("drx_page_desktop")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let col_w = (ui.available_width() - 48.0).clamp(300.0, 860.0);
                let x_off = ((ui.available_width() - col_w) * 0.5).max(0.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    ui.add_space(x_off);
                    ui.vertical(|ui| {
                        ui.set_width(col_w);
                        ui.spacing_mut().item_spacing.y = 12.0;
                        ui.add_space(18.0);
                        nav_page_header(
                            ui,
                            col_w,
                            "Рабочий стол и интернет",
                            "Нейросеть управляет окнами по элементам интерфейса, видит экран, кликает, печатает, открывает приложения, ищет в интернете и читает страницы — как в Codex",
                        );
                        ui.add_space(2.0);

                        // ---- Main status card ----
                        egui::Frame::NONE
                            .fill(card())
                            .stroke(Stroke::new(1.0, border()))
                            .corner_radius(14)
                            .inner_margin(egui::Margin::symmetric(18, 16))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    let (dot, _) =
                                        ui.allocate_exact_size(egui::vec2(10.0, 16.0), Sense::hover());
                                    ui.painter().circle_filled(dot.center(), 4.5, state_color);
                                    ui.add_space(2.0);
                                    ui.label(
                                        RichText::new(if self.desktop_enabled {
                                            "Доступ к рабочему столу включён"
                                        } else {
                                            "Доступ к рабочему столу выключен"
                                        })
                                        .size(14.5)
                                        .strong()
                                        .color(text_strong()),
                                    );
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        let label = if self.desktop_enabled {
                                            "Выключить"
                                        } else {
                                            "Включить"
                                        };
                                        let btn = if self.desktop_enabled {
                                            egui::Button::new(
                                                RichText::new(label)
                                                    .size(12.5)
                                                    .strong()
                                                    .color(text_strong()),
                                            )
                                            .fill(card2())
                                            .stroke(Stroke::new(1.0, border()))
                                            .corner_radius(8)
                                        } else {
                                            egui::Button::new(
                                                RichText::new(label)
                                                    .size(12.5)
                                                    .strong()
                                                    .color(on_accent()),
                                            )
                                            .fill(accent())
                                            .stroke(Stroke::NONE)
                                            .corner_radius(8)
                                        };
                                        if ui.add(btn).clicked() {
                                            if self.desktop_enabled {
                                                toggle = Some(false);
                                                self.desktop_confirm = false;
                                            } else {
                                                self.desktop_confirm = true;
                                            }
                                        }
                                    });
                                });
                                ui.add_space(6.0);
                                let status = if !self.desktop_enabled {
                                    "Модель не видит экран и не управляет вводом.".to_string()
                                } else if self.desktop_registered {
                                    format!(
                                        "MCP-сервер desktop-control: {}",
                                        self.desktop_text
                                    )
                                } else {
                                    format!("Ожидание движка · {}", self.desktop_text)
                                };
                                ui.label(RichText::new(status).size(12.5).color(text_muted()));
                                ui.add_space(4.0);
                                ui.label(
                                    RichText::new("Инструменты: дерево элементов окна (UI Automation) со скриншотом и diff, клик по элементу или координатам, ввод текста, клавиши, прокрутка, перетаскивание, запуск и активация окон; плюс поиск в интернете (web_search) и чтение страниц и API (web_fetch).")
                                        .size(12.0)
                                        .color(text_faint()),
                                );
                            });

                        // ---- Emergency stop + pending permission / confirmation ----
                        let pending = self.desktop_pending.clone();
                        let stopped = self.desktop_stopped;
                        if pending.is_some() || stopped || self.desktop_enabled {
                            egui::Frame::NONE
                                .fill(if stopped {
                                    mix(card(), danger(), 0.12)
                                } else if pending.is_some() {
                                    mix(card(), warning(), 0.12)
                                } else {
                                    card()
                                })
                                .stroke(Stroke::new(
                                    1.0,
                                    if stopped {
                                        mix(border(), danger(), 0.55)
                                    } else if pending.is_some() {
                                        mix(border(), warning(), 0.55)
                                    } else {
                                        border()
                                    },
                                ))
                                .corner_radius(14)
                                .inner_margin(egui::Margin::symmetric(18, 14))
                                .show(ui, |ui| {
                                    if stopped {
                                        ui.horizontal(|ui| {
                                            ui.label(
                                                RichText::new("Рабочий стол остановлен")
                                                    .size(13.5)
                                                    .strong()
                                                    .color(text_strong()),
                                            );
                                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                                if ui
                                                    .add(
                                                        egui::Button::new(
                                                            RichText::new("Снять стоп")
                                                                .size(12.5)
                                                                .strong()
                                                                .color(text_strong()),
                                                        )
                                                        .fill(card2())
                                                        .stroke(Stroke::new(1.0, border()))
                                                        .corner_radius(8),
                                                    )
                                                    .clicked()
                                                {
                                                    stop_action = Some(false);
                                                }
                                            });
                                        });
                                        ui.add_space(4.0);
                                        ui.label(
                                            RichText::new("Кнопка «Стоп» нажата: модель не может выполнять действия на рабочем столе, а ожидающие подтверждения отклонены. Снимите стоп, чтобы снова разрешить действия.")
                                                .size(12.5)
                                                .color(text_muted()),
                                        );
                                    } else if let Some(req) = pending {
                                        let is_confirm = req.kind == "confirm";
                                        ui.label(
                                            RichText::new(if is_confirm {
                                                "Требуется подтверждение действия"
                                            } else {
                                                "Запрос доступа к приложению"
                                            })
                                            .size(13.5)
                                            .strong()
                                            .color(text_strong()),
                                        );
                                        ui.add_space(4.0);
                                        if !req.title.is_empty() {
                                            ui.label(
                                                RichText::new(&req.title)
                                                    .size(12.5)
                                                    .strong()
                                                    .color(text_strong()),
                                            );
                                        }
                                        let mut meta = String::new();
                                        if !req.app.is_empty() {
                                            meta.push_str(&format!("Приложение: {}", req.app));
                                        }
                                        if !req.tool.is_empty() {
                                            if !meta.is_empty() {
                                                meta.push_str(" · ");
                                            }
                                            meta.push_str(&format!("Инструмент: {}", req.tool));
                                        }
                                        if !meta.is_empty() {
                                            ui.label(RichText::new(meta).size(12.0).color(text_muted()));
                                        }
                                        if !req.action.is_empty() {
                                            ui.add(
                                                egui::Label::new(
                                                    RichText::new(&req.action)
                                                        .size(12.0)
                                                        .color(text_muted()),
                                                )
                                                .wrap(),
                                            );
                                        }
                                        if !req.detail.is_empty() {
                                            ui.add(
                                                egui::Label::new(
                                                    RichText::new(&req.detail)
                                                        .size(12.0)
                                                        .color(text_faint()),
                                                )
                                                .wrap(),
                                            );
                                        }
                                        if !req.reason.is_empty() {
                                            ui.label(
                                                RichText::new(&req.reason).size(12.0).color(warning()),
                                            );
                                        }
                                        ui.add_space(8.0);
                                        ui.horizontal(|ui| {
                                            let id = req.id.clone();
                                            if ui
                                                .add(
                                                    egui::Button::new(
                                                        RichText::new(if is_confirm {
                                                            "Подтвердить"
                                                        } else {
                                                            "Разрешить один раз"
                                                        })
                                                        .size(12.5)
                                                        .strong()
                                                        .color(on_accent()),
                                                    )
                                                    .fill(accent())
                                                    .stroke(Stroke::NONE)
                                                    .corner_radius(8),
                                                )
                                                .clicked()
                                            {
                                                decision = Some((id.clone(), "once".to_string()));
                                            }
                                            if !is_confirm
                                                && ui
                                                    .add(
                                                        egui::Button::new(
                                                            RichText::new("Всегда разрешать")
                                                                .size(12.5)
                                                                .strong()
                                                                .color(text_strong()),
                                                        )
                                                        .fill(card2())
                                                        .stroke(Stroke::new(1.0, border()))
                                                        .corner_radius(8),
                                                    )
                                                    .clicked()
                                            {
                                                decision = Some((id.clone(), "always".to_string()));
                                            }
                                            if ui
                                                .add(
                                                    egui::Button::new(
                                                        RichText::new("Отклонить").size(12.5),
                                                    )
                                                    .corner_radius(8),
                                                )
                                                .clicked()
                                            {
                                                decision = Some((id.clone(), "deny".to_string()));
                                            }
                                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                                if ui
                                                    .add(
                                                        egui::Button::new(
                                                            RichText::new("Стоп")
                                                                .size(12.5)
                                                                .strong()
                                                                .color(on_accent()),
                                                        )
                                                        .fill(danger())
                                                        .stroke(Stroke::NONE)
                                                        .corner_radius(8),
                                                    )
                                                    .clicked()
                                                {
                                                    stop_action = Some(true);
                                                }
                                            });
                                        });
                                    } else {
                                        ui.horizontal(|ui| {
                                            ui.label(
                                                RichText::new("Аварийный стоп")
                                                    .size(13.5)
                                                    .strong()
                                                    .color(text_strong()),
                                            );
                                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                                if ui
                                                    .add(
                                                        egui::Button::new(
                                                            RichText::new("Стоп")
                                                                .size(12.5)
                                                                .strong()
                                                                .color(on_accent()),
                                                        )
                                                        .fill(danger())
                                                        .stroke(Stroke::NONE)
                                                        .corner_radius(8),
                                                    )
                                                    .clicked()
                                                {
                                                    stop_action = Some(true);
                                                }
                                            });
                                        });
                                        ui.add_space(4.0);
                                        ui.label(
                                            RichText::new("Немедленно запрещает модели любые действия на рабочем столе и отклоняет ожидающие подтверждения. Действует до нажатия «Снять стоп».")
                                                .size(12.5)
                                                .color(text_muted()),
                                        );
                                    }
                                });
                        }

                        // ---- Allowed apps ----
                        let allowed = crate::desktop::allowed_apps();
                        if !allowed.is_empty() {
                            egui::Frame::NONE
                                .fill(card())
                                .stroke(Stroke::new(1.0, border()))
                                .corner_radius(14)
                                .inner_margin(egui::Margin::symmetric(18, 14))
                                .show(ui, |ui| {
                                    ui.label(
                                        RichText::new("Разрешённые приложения")
                                            .size(13.5)
                                            .strong()
                                            .color(text_strong()),
                                    );
                                    ui.add_space(2.0);
                                    ui.label(
                                        RichText::new("Доступ выдаётся по имени exe-файла. Терминалы, сам DR1XXCode, системные процессы и приложения с правами администратора заблокированы всегда.")
                                            .size(12.0)
                                            .color(text_faint()),
                                    );
                                    ui.add_space(6.0);
                                    for app in &allowed {
                                        ui.horizontal(|ui| {
                                            ui.label(
                                                RichText::new(app).size(12.5).color(text_muted()).monospace(),
                                            );
                                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                                if ui
                                                    .add(
                                                        egui::Button::new(RichText::new("Отозвать").size(11.5))
                                                            .frame(false),
                                                    )
                                                    .clicked()
                                                {
                                                    revoke_app = Some(app.clone());
                                                }
                                            });
                                        });
                                    }
                                });
                        }

                        // ---- Confirmation before enabling ----
                        if self.desktop_confirm && !self.desktop_enabled {
                            egui::Frame::NONE
                                .fill(mix(card(), warning(), 0.10))
                                .stroke(Stroke::new(1.0, mix(border(), warning(), 0.5)))
                                .corner_radius(14)
                                .inner_margin(egui::Margin::symmetric(18, 14))
                                .show(ui, |ui| {
                                    ui.label(
                                        RichText::new("Подтвердите доступ")
                                            .size(13.5)
                                            .strong()
                                            .color(text_strong()),
                                    );
                                    ui.add_space(4.0);
                                    ui.label(
                                        RichText::new("Модель сможет видеть изображение экрана, двигать курсор, нажимать кнопки, печатать, читать и менять буфер обмена и запускать приложения на этом компьютере. Каждое действие записывается в журнал. Включайте, только если понимаете, что делает выбранная модель.")
                                            .size(12.5)
                                            .color(text_muted()),
                                    );
                                    ui.add_space(10.0);
                                    ui.horizontal(|ui| {
                                        let on = egui::Button::new(
                                            RichText::new("Включить доступ")
                                                .size(12.5)
                                                .strong()
                                                .color(on_accent()),
                                        )
                                        .fill(accent())
                                        .stroke(Stroke::NONE)
                                        .corner_radius(8);
                                        if ui.add(on).clicked() {
                                            toggle = Some(true);
                                            self.desktop_confirm = false;
                                        }
                                        if ui
                                            .add(
                                                egui::Button::new(
                                                    RichText::new("Отмена").size(12.5),
                                                )
                                                .corner_radius(8),
                                            )
                                            .clicked()
                                        {
                                            self.desktop_confirm = false;
                                        }
                                    });
                                });
                        }

                        // ---- How to use ----
                        egui::Frame::NONE
                            .fill(card())
                            .stroke(Stroke::new(1.0, border()))
                            .corner_radius(14)
                            .inner_margin(egui::Margin::symmetric(18, 14))
                            .show(ui, |ui| {
                                ui.label(
                                    RichText::new("Как пользоваться")
                                        .size(13.5)
                                        .strong()
                                        .color(text_strong()),
                                );
                                ui.add_space(6.0);
                                for (i, tip) in [
                                    "Просто попросите в чате: «посмотри, что у меня на экране», «открой калькулятор и посчитай 128×47», «заполни форму на сайте».",
                                    "Модель сама вызывает инструменты desktop_control_* (состояние окна с деревом элементов → действие по элементу → проверка результата). При первом обращении к приложению появится запрос здесь — разрешите один раз или навсегда; опасные действия (удаление, отправка, установка и т. п.) требуют отдельного подтверждения. Для интернета — web_search и web_fetch. Ничего настраивать в opencode.json не нужно — сервер подключается к движку во время работы.",
                                    "Работает, пока DR1XXCode запущен. Выключите переключатель — движок сразу отключит инструменты, и модель больше не сможет управлять компьютером.",
                                ]
                                .iter()
                                .enumerate()
                                {
                                    ui.horizontal(|ui| {
                                        ui.label(
                                            RichText::new(format!("{}.", i + 1))
                                                .size(12.5)
                                                .strong()
                                                .color(accent()),
                                        );
                                        ui.add(
                                            egui::Label::new(
                                                RichText::new(*tip).size(12.5).color(text_muted()),
                                            )
                                            .wrap(),
                                        );
                                    });
                                }
                                ui.add_space(4.0);
                                ui.label(
                                    RichText::new(format!(
                                        "Настройка: {}/desktop-control.json · журнал: {}/desktop-control.log",
                                        data_dir_display(),
                                        data_dir_display()
                                    ))
                                    .size(11.5)
                                    .color(text_faint()),
                                );
                            });

                        // ---- Activity log ----
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new("Журнал действий")
                                    .size(13.5)
                                    .strong()
                                    .color(text_strong()),
                            );
                            ui.add_space(6.0);
                            ui.label(RichText::new("новые сверху").size(11.5).color(text_faint()));
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if ui
                                    .add(
                                        egui::Button::new(RichText::new("Очистить").size(11.5))
                                            .frame(false),
                                    )
                                    .clicked()
                                {
                                    clear_log = true;
                                }
                                if ui
                                    .add(
                                        egui::Button::new(RichText::new("Обновить").size(11.5))
                                            .frame(false),
                                    )
                                    .clicked()
                                {
                                    self.desktop_log = crate::desktop::read_log(80);
                                    self.desktop_log_at = Some(Instant::now());
                                }
                            });
                        });
                        egui::Frame::NONE
                            .fill(card())
                            .stroke(Stroke::new(1.0, border()))
                            .corner_radius(14)
                            .inner_margin(egui::Margin::symmetric(16, 12))
                            .show(ui, |ui| {
                                ui.set_width((col_w - 34.0).max(200.0));
                                if self.desktop_log.is_empty() {
                                    ui.label(
                                        RichText::new("Пока пусто — здесь появятся действия модели на рабочем столе.")
                                            .size(12.0)
                                            .color(text_faint()),
                                    );
                                } else {
                                    for line in self.desktop_log.iter().rev().take(60) {
                                        ui.add(
                                            egui::Label::new(
                                                RichText::new(line)
                                                    .size(11.0)
                                                    .color(text_muted())
                                                    .monospace(),
                                            )
                                            .wrap(),
                                        );
                                    }
                                }
                            });
                        ui.add_space(18.0);
                    });
                });
            });
        if clear_log {
            crate::desktop::clear_log();
            self.desktop_log.clear();
            self.desktop_log_at = Some(Instant::now());
        }
        if let Some(v) = toggle {
            self.desktop_enabled = v;
            self.desktop_registered = false;
            self.desktop_text = if v {
                "подключение…".to_string()
            } else {
                "выключен".to_string()
            };
            self.desktop_confirm = false;
            crate::desktop::set_enabled(v);
            self.send(Cmd::DesktopSetEnabled(v));
            self.play_sfx(crate::sound::Sfx::Toggle);
        }
        if let Some((id, d)) = decision {
            if crate::desktop::decide_pending(&id, &d) {
                self.desktop_pending = crate::desktop::read_pending();
                self.show_toast(match d.as_str() {
                    "always" => "Приложение разрешено навсегда".to_string(),
                    "once" => "Разрешено один раз".to_string(),
                    _ => "Запрос отклонён".to_string(),
                });
                self.desktop_poll_at = Some(Instant::now());
                self.desktop_log_at = None;
            }
        }
        if let Some(app) = revoke_app {
            if crate::desktop::revoke_app(&app) {
                self.show_toast(format!("Доступ отозван: {app}"));
            }
        }
        if let Some(v) = stop_action {
            if v {
                crate::desktop::request_stop();
                self.desktop_stopped = true;
                self.desktop_pending = None;
                self.show_toast("Рабочий стол: стоп".to_string());
                self.play_sfx(crate::sound::Sfx::Click);
            } else {
                crate::desktop::clear_stop();
                self.desktop_stopped = false;
                self.show_toast("Стоп снят".to_string());
            }
            self.desktop_poll_at = Some(Instant::now());
            self.desktop_log_at = None;
        }
    }


    fn render_usage_page(&mut self, ui: &mut egui::Ui) {
        let mut open_ctx = false;
        let mut open_session = None;
        egui::ScrollArea::vertical()
            .id_salt("drx_page_usage")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let col_w = (ui.available_width() - 48.0).clamp(300.0, 860.0);
                let x_off = ((ui.available_width() - col_w) * 0.5).max(0.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    ui.add_space(x_off);
                    ui.vertical(|ui| {
                        ui.set_width(col_w);
                        ui.spacing_mut().item_spacing.y = 12.0;
                        ui.add_space(18.0);
                        nav_page_header(
                            ui,
                            col_w,
                            "Статистика",
                            "Использование моделей и активность чатов",
                        );
                        ui.add_space(2.0);

                        // ---- Stat tiles ----
                        let total = self.sessions.len();
                        let ok_n = self.sessions.iter().filter(|s| s.outcome == "succeeded").count();
                        let fail_n = self.sessions.iter().filter(|s| s.outcome == "failed").count();
                        let stats = self.stats.clone();
                        let sessions_n = stats
                            .as_ref()
                            .map(|s| s.sessions.max(total as u64))
                            .unwrap_or(total as u64);

                        let steps = stats
                            .as_ref()
                            .map(|st| fmt_group(st.steps))
                            .unwrap_or_else(|| "—".into());
                        let metrics = [
                            ("Чаты", sessions_n.to_string()),
                            ("Завершены", ok_n.to_string()),
                            ("С ошибками", fail_n.to_string()),
                            ("Шаги", steps),
                        ];
                        let (r, _) = ui.allocate_exact_size(egui::vec2(col_w, 72.), Sense::hover());
                        let p = ui.painter();
                        for (i, (label, value)) in metrics.iter().enumerate() {
                            let x = r.left() + i as f32 * col_w * 0.25;
                            if i != 0 {
                                p.vline(x, r.top() + 8. ..=r.bottom() - 8., Stroke::new(1., border()));
                            }
                            p.text(
                                egui::pos2(x + 16., r.top() + 4.),
                                Align2::LEFT_TOP,
                                *label,
                                FontId::proportional(12.),
                                text_faint(),
                            );
                            p.text(
                                egui::pos2(x + 16., r.top() + 26.),
                                Align2::LEFT_TOP,
                                value,
                                font_semibold(22.),
                                text_strong(),
                            );
                        }

                        // ---- Token breakdown (real engine stats) ----
                        {
                            let (r, _) = ui.allocate_exact_size(egui::vec2(col_w, 178.0), Sense::hover());
                            let p = ui.painter().clone();
                            p.rect_filled(r, 14.0, card());
                            p.rect_stroke(r, 14.0, Stroke::new(1.0, border()), egui::StrokeKind::Inside);
                            p.text(
                                egui::pos2(r.left() + 18.0, r.top() + 16.0),
                                Align2::LEFT_TOP,
                                "Расход токенов",
                                font_semibold(12.5),
                                text_strong(),
                            );
                            if let Some(st) = &stats {
                                p.text(
                                    egui::pos2(r.right() - 18.0, r.top() + 18.0),
                                    Align2::RIGHT_TOP,
                                    format!(
                                        "Шаги: {}   ·   Дни активности: {}",
                                        fmt_group(st.steps),
                                        fmt_group(st.active_days)
                                    ),
                                    FontId::proportional(10.5),
                                    meta_gray(),
                                );
                                // Big total on the left
                                p.text(
                                    egui::pos2(r.left() + 18.0, r.top() + 50.0),
                                    Align2::LEFT_TOP,
                                    fmt_tokens_total(st.total()),
                                    font_semibold(26.0),
                                    text_strong(),
                                );
                                p.text(
                                    egui::pos2(r.left() + 18.0, r.top() + 88.0),
                                    Align2::LEFT_TOP,
                                    "токенов за всё время",
                                    FontId::proportional(11.0),
                                    text_muted(),
                                );
                                p.text(
                                    egui::pos2(r.left() + 18.0, r.bottom() - 18.0),
                                    Align2::LEFT_BOTTOM,
                                    format!("Всего: {}", fmt_group(st.total())),
                                    FontId::monospace(11.5),
                                    text_faint(),
                                );
                                // Category breakdown on the right
                                let rows: [(&str, u64, f32); 5] = [
                                    ("Ввод", st.input, 0.95),
                                    ("Вывод", st.output, 0.80),
                                    ("Рассуждения", st.reasoning, 0.66),
                                    ("Кэш · чтение", st.cache_read, 0.50),
                                    ("Кэш · запись", st.cache_write, 0.36),
                                ];
                                let max_v = rows.iter().map(|x| x.1).max().unwrap_or(0).max(1) as f32;
                                let right_w = (r.width() - 236.0 - 36.0).max(140.0);
                                let x0 = r.left() + 236.0;
                                let val_w = 78.0;
                                let tx = x0 + 100.0;
                                let tw_bar = (x0 + right_w - val_w - tx).max(40.0);
                                for (i, (label, val, k)) in rows.iter().enumerate() {
                                    let cy = r.top() + 58.0 + i as f32 * 22.0;
                                    p.text(
                                        egui::pos2(x0, cy),
                                        Align2::LEFT_CENTER,
                                        *label,
                                        FontId::proportional(10.8),
                                        text_muted(),
                                    );
                                    let track_r = egui::Rect::from_min_size(
                                        egui::pos2(tx, cy - 3.0),
                                        egui::vec2(tw_bar, 6.0),
                                    );
                                    p.rect_filled(track_r, 3.0, track());
                                    let fw = tw_bar * (*val as f32 / max_v);
                                    if fw > 0.5 {
                                        p.rect_filled(
                                            egui::Rect::from_min_size(
                                                track_r.min,
                                                egui::vec2(fw.max(3.0), track_r.height()),
                                            ),
                                            3.0,
                                            mix(track(), accent(), *k),
                                        );
                                    }
                                    p.text(
                                        egui::pos2(r.right() - 18.0, cy),
                                        Align2::RIGHT_CENTER,
                                        if *val == 0 {
                                            "—".to_string()
                                        } else {
                                            fmt_tokens_total(*val)
                                        },
                                        FontId::proportional(10.8),
                                        if *val == 0 { text_faint() } else { text_muted() },
                                    );
                                }
                            } else {
                                p.text(
                                    egui::pos2(r.left() + 18.0, r.top() + 50.0),
                                    Align2::LEFT_TOP,
                                    "—",
                                    font_semibold(26.0),
                                    text_faint(),
                                );
                                p.text(
                                    egui::pos2(r.left() + 18.0, r.top() + 88.0),
                                    Align2::LEFT_TOP,
                                    "Токенов за всё время",
                                    FontId::proportional(11.0),
                                    text_muted(),
                                );
                                p.text(
                                    egui::pos2(r.right() - 18.0, r.center().y),
                                    Align2::RIGHT_CENTER,
                                    "Статистика появится, когда движок будет на связи.",
                                    FontId::proportional(11.0),
                                    text_faint(),
                                );
                            }
                        }

                        // ---- Activity (7 days) + context summary ----
                        let left_w = ((col_w - 12.0) * 0.56).floor();
                        let right_w = col_w - 12.0 - left_w;
                        let card_h = 178.0;
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 12.0;
                            // Activity chart
                            let (r, _) = ui.allocate_exact_size(egui::vec2(left_w, card_h), Sense::hover());
                            let p = ui.painter().clone();
                            p.rect_filled(r, 14.0, card());
                            p.rect_stroke(r, 14.0, Stroke::new(1.0, border()), egui::StrokeKind::Inside);
                            p.text(
                                egui::pos2(r.left() + 16.0, r.top() + 14.0),
                                Align2::LEFT_TOP,
                                "Обновления чатов за неделю",
                                font_semibold(12.5),
                                text_strong(),
                            );
                            let today = chrono::Local::now().date_naive();
                            let mut counts = [0_u32; 7];
                            for session in &self.sessions {
                                if let Some(t) = chrono::DateTime::from_timestamp_millis(session.updated as i64)
                                {
                                    let age = (today - t.with_timezone(&chrono::Local).date_naive()).num_days();
                                    if (0..7).contains(&age) {
                                        counts[6 - age as usize] += 1;
                                    }
                                }
                            }
                            p.text(
                                egui::pos2(r.right() - 16., r.top() + 14.),
                                Align2::RIGHT_TOP,
                                plural_ru(counts.iter().sum::<u32>() as usize, "чат", "чата", "чатов"),
                                FontId::proportional(11.),
                                text_faint(),
                            );
                            let max_c = counts.iter().copied().max().unwrap_or(0).max(1) as f32;
                            let names = ["Пн", "Вт", "Ср", "Чт", "Пт", "Сб", "Вс"];
                            let base_y = r.bottom() - 30.0;
                            let chart_top = r.top() + 56.;
                            for k in [0., 0.5] {
                                p.hline(
                                    r.left() + 16. ..=r.right() - 16.,
                                    chart_top + k * (base_y - chart_top),
                                    Stroke::new(1., mix(card(), text_strong(), 0.06)),
                                );
                            }
                            let slot = (r.width() - 32.0) / 7.0;
                            for (i, c) in counts.iter().enumerate() {
                                use chrono::Datelike;
                                let wd = (today.weekday().num_days_from_monday() as usize + i + 1) % 7;
                                let bx = r.left() + 16.0 + slot * i as f32 + slot * 0.5;
                                let bh = ((base_y - chart_top) * (*c as f32 / max_c)).max(if *c > 0 {
                                    4.0
                                } else {
                                    2.0
                                });
                                let br = egui::Rect::from_min_max(
                                    egui::pos2(bx - slot * 0.26, base_y - bh),
                                    egui::pos2(bx + slot * 0.26, base_y),
                                );
                                let is_today = i == 6;
                                p.rect_filled(
                                    br,
                                    5.0,
                                    if *c == 0 {
                                        track()
                                    } else if is_today {
                                        accent()
                                    } else {
                                        mix(card2(), text_muted(), 0.32)
                                    },
                                );
                                p.text(
                                    egui::pos2(bx, base_y + 14.0),
                                    Align2::CENTER_CENTER,
                                    names[wd],
                                    FontId::proportional(10.0),
                                    if is_today { accent() } else { meta_gray() },
                                );
                                if *c > 0 {
                                    p.text(
                                        egui::pos2(bx, base_y - bh - 9.0),
                                        Align2::CENTER_CENTER,
                                        c.to_string(),
                                        FontId::proportional(9.6),
                                        text_muted(),
                                    );
                                }
                            }
                            p.line_segment(
                                [
                                    egui::pos2(r.left() + 16.0, base_y),
                                    egui::pos2(r.right() - 16.0, base_y),
                                ],
                                Stroke::new(1.0, border()),
                            );

                            // Context summary card
                            let (r, _) = ui.allocate_exact_size(egui::vec2(right_w, card_h), Sense::hover());
                            let p = ui.painter().clone();
                            p.rect_filled(r, 14.0, card());
                            p.rect_stroke(r, 14.0, Stroke::new(1.0, border()), egui::StrokeKind::Inside);
                            open_ctx =
                                inspector::summary(ui, r, self.context.as_ref(), self.current_sid.is_some());
                        });

                        // ---- Recent chats ----
                        ui.add_space(2.0);
                        let recent: Vec<SessionItem> = self.sessions.iter().take(6).cloned().collect();
                        let (hr, _) = ui.allocate_exact_size(egui::vec2(col_w, 26.0), Sense::hover());
                        ui.painter().text(
                            egui::pos2(hr.left() + 2.0, hr.center().y),
                            Align2::LEFT_CENTER,
                            "Последние чаты",
                            font_semibold(12.0),
                            text_strong(),
                        );
                        if recent.is_empty() {
                            let (r, _) = ui.allocate_exact_size(egui::vec2(col_w, 44.0), Sense::hover());
                            ui.painter().text(
                                egui::pos2(r.left() + 2.0, r.center().y),
                                Align2::LEFT_CENTER,
                                "Чатов пока нет — начните первый в разделе «Главная».",
                                FontId::proportional(11.5),
                                text_faint(),
                            );
                        }
                        for s in &recent {
                            let (r, resp) = ui.allocate_exact_size(egui::vec2(col_w, 38.0), Sense::click());
                            let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
                            if resp.clicked() {
                                open_session = Some(s.id.clone());
                            }
                            let p = ui.painter().clone();
                            p.rect_filled(
                                r,
                                10.0,
                                if resp.hovered() {
                                    card()
                                } else {
                                    mix(bg(), card(), 0.5)
                                },
                            );
                            let dotc = match s.outcome.as_str() {
                                "failed" => danger(),
                                "succeeded" => success(),
                                _ => text_faint(),
                            };
                            p.circle_filled(egui::pos2(r.left() + 16.0, r.center().y), 3.0, dotc);
                            let title = if s.title.trim().is_empty() {
                                "Без названия".to_string()
                            } else {
                                s.title.trim().to_string()
                            };
                            let mut job = egui::text::LayoutJob::simple_singleline(
                                title,
                                FontId::proportional(12.0),
                                text_strong(),
                            );
                            job.wrap =
                                egui::text::TextWrapping::truncate_at_width((r.width() - 120.0).max(60.0));
                            job.wrap.max_rows = 1;
                            let g = p.layout_job(job);
                            p.galley(
                                egui::pos2(r.left() + 28.0, r.center().y - g.size().y * 0.5),
                                g,
                                text_strong(),
                            );
                            if let Some(date) = fmt_session_date(s.updated) {
                                p.text(
                                    egui::pos2(r.right() - 14.0, r.center().y),
                                    Align2::RIGHT_CENTER,
                                    date,
                                    FontId::proportional(10.2),
                                    meta_gray(),
                                );
                            }
                        }
                        ui.add_space(16.0);
                    });
                });
            });
        if let Some(sid) = open_session {
            self.go_page(NavPage::Home);
            self.send(Cmd::SelectSession(sid));
        }
        if open_ctx {
            if self.nav_page != NavPage::Home {
                self.nav_page = NavPage::Home;
                self.page_anim = 0.0;
                self.welcome_anim = 0.0;
            }
            if !self.context_open {
                self.toggle_context();
            }
        }
    }


    // -----------------------------------------------------------------------
    // Rune top tab strip
    // -----------------------------------------------------------------------

    fn render_top(&mut self, ui: &mut egui::Ui) {
        egui::Panel::top("drx_topbar")
            .exact_size(44.0)
            .resizable(false)
            .show_separator_line(false)
            .frame(egui::Frame::NONE.fill(bg()))
            .show(ui, |ui| {
                // Use the panel's own rect: with the LUMINA left sidebar the
                // top bar starts after it, not at the window origin.
                let bar = ui.max_rect();
                self.work.toolbar = Some(bar);
                if self.current_sid.is_some() || self.nav_page != NavPage::Home || self.work.tabs {
                    ui.painter().hline(bar.x_range(), bar.bottom() - 0.5, Stroke::new(1., border()));
                }
                let bg_resp = ui.interact(bar, ui.id().with("drx_topbar_drag"), Sense::click_and_drag());
                if bg_resp.drag_started() {
                    ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag);
                }
                if bg_resp.double_clicked() {
                    let max = ui.input(|i| i.viewport().maximized.unwrap_or(false));
                    ui.ctx().send_viewport_cmd(egui::ViewportCommand::Maximized(!max));
                }
                let cy = bar.center().y;

                // ---------- Right cluster ----------
                let right = bar.right();
                let ctrl_w = 46.0 * 3.0;
                let win_close =
                    egui::Rect::from_min_size(egui::pos2(right - 46.0, bar.top()), egui::vec2(46.0, 44.0));
                let win_max =
                    egui::Rect::from_min_size(egui::pos2(right - 92.0, bar.top()), egui::vec2(46.0, 44.0));
                let win_min =
                    egui::Rect::from_min_size(egui::pos2(right - 138.0, bar.top()), egui::vec2(46.0, 44.0));
                if self.work.tabs && !self.work.focus && self.nav_page == NavPage::Home {
                    if workspace::toolbar_search(ui, bar) {
                        self.toggle_palette();
                    }
                    let ring = egui::Rect::from_center_size(
                        egui::pos2(right - ctrl_w - 88., cy),
                        egui::vec2(72., 30.),
                    );
                    self.context_ring(ui, ring);
                    if workspace::toolbar_focus(ui, bar) {
                        self.toggle_focus();
                    }
                    let plus_rect = egui::Rect::from_center_size(
                        egui::pos2(ring.left() - 22., cy),
                        egui::vec2(28.0, 28.0),
                    );
                    let tabs_left = bar.left() + 52.0 + if self.dock_star(bar.width()) { 40. } else { 0. };
                    let tabs_right = (plus_rect.left() - 10.0).max(tabs_left + 50.0);

                    // ---------- Session tabs ----------
                    let mut vis = self.tabs.clone();
                    if let Some(cur) = &self.current_sid {
                        if !vis.contains(cur) {
                            vis.push(cur.clone());
                        }
                    }
                    if vis.is_empty() {
                        vis = self.sessions.iter().take(6).map(|s| s.id.clone()).collect();
                    }
                    let mut max_n = (((tabs_right - tabs_left + 6.0) / 68.0).floor() as usize).clamp(1, 10);
                    // LUMINA: with the left sidebar open keep at least ~122 px per
                    // tab so titles stay readable instead of turning into "Бе…".
                    let readable_n = (((tabs_right - tabs_left + 6.0) / 128.0).floor() as usize).max(1);
                    max_n = max_n.min(readable_n);
                    if vis.len() > max_n {
                        let start = vis.len() - max_n;
                        vis = vis[start..].to_vec();
                        if let Some(cur) = &self.current_sid {
                            if !vis.contains(cur) {
                                vis.pop();
                                vis.push(cur.clone());
                            }
                        }
                    }
                    let n = vis.len().max(1) as f32;
                    let gap = 6.0_f32;
                    let tab_w = ((tabs_right - tabs_left - (n - 1.0) * gap) / n).clamp(64.0, 181.0);
                    let mut select: Option<String> = None;
                    let mut close_tab: Option<String> = None;
                    let now_t = ui.input(|i| i.time) as f32;
                    let project_initial = self
                        .project_label()
                        .chars()
                        .next()
                        .map(|c| c.to_uppercase().to_string())
                        .unwrap_or_else(|| "D".to_string());
                    let mut x = tabs_left;
                    for (ti, sid) in vis.iter().enumerate() {
                        let active = self.current_sid.as_deref() == Some(sid.as_str());
                        let title = self
                            .sessions
                            .iter()
                            .find(|s| &s.id == sid)
                            .map(|s| {
                                if s.title.trim().is_empty() {
                                    "Без названия".to_string()
                                } else {
                                    s.title.trim().to_string()
                                }
                            })
                            .unwrap_or_else(|| "Новый чат".to_string());
                        let rect = egui::Rect::from_min_size(egui::pos2(x, cy - 14.0), egui::vec2(tab_w, 28.0));
                        let resp = ui.interact(rect, ui.id().with(("tab", sid.as_str())), Sense::click());
                        let close_rect = egui::Rect::from_min_size(
                            egui::pos2(rect.right() - 24.0, cy - 10.0),
                            egui::vec2(20.0, 20.0),
                        );
                        let close_resp = ui.interact(
                            close_rect,
                            ui.id().with(("tab_close", sid.as_str())),
                            Sense::click(),
                        );
                        let close_hover = close_resp.hovered();
                        let p = ui.painter();
                        if active {
                            p.rect_filled(rect, 7, tab_active_bg());
                        } else if resp.hovered() {
                            p.rect_filled(rect, 7, hover_overlay());
                        }
                        if ti + 1 < vis.len() {
                            let dx = rect.right() + gap * 0.5;
                            p.line_segment(
                                [egui::pos2(dx, cy - 7.0), egui::pos2(dx, cy + 7.0)],
                                Stroke::new(1.0, alpha(border(), 150)),
                            );
                        }
                        let br = egui::Rect::from_min_size(
                            egui::pos2(rect.left() + 6.0, cy - 8.0),
                            egui::vec2(16.0, 16.0),
                        );
                        p.rect_filled(br, 4, badge_bg());
                        p.text(
                            br.center(),
                            Align2::CENTER_CENTER,
                            project_initial.clone(),
                            font_semibold(11.0),
                            Color32::WHITE,
                        );
                        let tcol = if active { text_strong() } else { text_faint() };
                        let tfont = if active {
                            font_semibold(13.0)
                        } else {
                            FontId::new(13.0, FontFamily::Proportional)
                        };
                        let mut job = egui::text::LayoutJob::simple_singleline(title, tfont, tcol);
                        job.wrap =
                            egui::text::TextWrapping::truncate_at_width((rect.width() - 28.0 - 24.0).max(20.0));
                        job.wrap.max_rows = 1;
                        let g = p.layout_job(job);
                        p.galley(egui::pos2(rect.left() + 28.0, cy - g.size().y * 0.5), g, tcol);
                        if close_hover || (!active && resp.hovered()) {
                            if close_hover {
                                p.rect_filled(close_rect.shrink(1.0), 5, hover_overlay());
                            }
                            paint_icon(
                                p,
                                close_rect.center(),
                                Icon::Close,
                                if close_hover { text_strong() } else { text_faint() },
                            );
                        } else if active {
                            let c = close_rect.center();
                            for k in 0..4 {
                                let a = -std::f32::consts::FRAC_PI_2 + k as f32 * std::f32::consts::FRAC_PI_2;
                                let phase = ((now_t * 1.5 + k as f32 * 0.25) % 1.0 + 1.0) % 1.0;
                                let op = 0.28 + 0.72 * (1.0 - phase);
                                let dotc = alpha(text_muted(), (op * 255.0) as u8);
                                p.circle_filled(
                                    egui::pos2(c.x + 3.4 * a.cos(), c.y + 3.4 * a.sin()),
                                    1.25,
                                    dotc,
                                );
                            }
                        }
                        let middle = resp.middle_clicked();
                        if close_resp
                            .on_hover_cursor(egui::CursorIcon::PointingHand)
                            .on_hover_text("Закрыть вкладку")
                            .clicked()
                        {
                            close_tab = Some(sid.clone());
                        } else if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() && !active {
                            select = Some(sid.clone());
                        }
                        if middle {
                            close_tab = Some(sid.clone());
                        }
                        x += tab_w + gap;
                    }
                    if let Some(sid) = close_tab {
                        self.tabs.retain(|t| t != &sid);
                        if self.current_sid.as_deref() == Some(sid.as_str()) {
                            if let Some(next) = self.tabs.last().cloned() {
                                self.send(Cmd::SelectSession(next));
                            }
                        }
                    }
                    if let Some(sid) = select {
                        if self.nav_page != NavPage::Home {
                            self.nav_page = NavPage::Home;
                            self.page_anim = 0.0;
                        }
                        self.welcome_anim = 0.0;
                        self.play_sfx(crate::sound::Sfx::Click);
                        self.send(Cmd::SelectSession(sid));
                    }

                    let r_plus = ui.interact(plus_rect, ui.id().with("top_plus"), Sense::click());
                    if r_plus.hovered() {
                        ui.painter().rect_filled(plus_rect, 7, hover_overlay());
                    }
                    paint_icon(ui.painter(), plus_rect.center(), Icon::Plus, text_muted());
                    if r_plus
                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                        .on_hover_text("Новый чат")
                        .clicked()
                    {
                        self.new_chat();
                    }
                } else {
                    self.title_bar(ui, bar);
                }
                // ---------- Window controls ----------
                ui.painter().line_segment(
                    [
                        egui::pos2(right - ctrl_w + 0.5, cy - 10.0),
                        egui::pos2(right - ctrl_w + 0.5, cy + 10.0),
                    ],
                    Stroke::new(1.0, alpha(border(), 170)),
                );
                let maximized = ui.input(|i| i.viewport().maximized.unwrap_or(false));
                if win_control_at(ui, win_min, WinBtn::Minimize) {
                    ui.ctx().send_viewport_cmd(egui::ViewportCommand::Minimized(true));
                }
                if win_control_at(
                    ui,
                    win_max,
                    if maximized {
                        WinBtn::Restore
                    } else {
                        WinBtn::Maximize
                    },
                ) {
                    ui.ctx()
                        .send_viewport_cmd(egui::ViewportCommand::Maximized(!maximized));
                }
                if win_control_at(ui, win_close, WinBtn::Close) {
                    ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                }
            });
    }


    fn save_v2_settings(&mut self) {
        self.settings = self.settings.clone().normalized();
        let s = self.settings.clone();
        self.send(Cmd::WarpV2SaveSettings(s));
    }


    fn project_label(&self) -> String {
        if let Some(dir) = &self.current_dir {
            let trimmed = dir.trim_end_matches(['\\', '/']);
            if let Some(name) = trimmed.rsplit(['\\', '/']).next() {
                if !name.is_empty() {
                    return name.to_string();
                }
            }
        }
        "DR1XXCode".to_string()
    }

    fn current_title(&self) -> String {
        self.current_sid
            .as_ref()
            .and_then(|sid| self.sessions.iter().find(|s| &s.id == sid))
            .map(|s| {
                if s.title.trim().is_empty() {
                    "Без названия".to_string()
                } else {
                    s.title.trim().to_string()
                }
            })
            .unwrap_or_else(|| "Новый чат".to_string())
    }

    fn context_ring(&mut self, ui: &mut egui::Ui, ring_rect: egui::Rect) {
        let cy = ring_rect.center().y;
        let p = ui.painter().clone();
        // Context ring + token label
        let (frac, label, tip) = if let Some(d) = &self.context {
            if self.current_sid.as_deref() == Some(d.sid.as_str()) {
                let f = if d.limit > 0 {
                    (d.measured as f32 / d.limit as f32).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                let pct_txt = inspector::percent(d.measured, d.limit);
                (
                    f,
                    fmt_short(d.measured),
                    format!(
                        "Контекст: {} из {} токенов ({})\nИз кэша: {:.1}% · Открыть подробности",
                        fmt_group(d.measured),
                        if d.limit_is_estimate {
                            format!("≈ {}", fmt_group(d.limit))
                        } else {
                            fmt_group(d.limit)
                        },
                        pct_txt,
                        d.sess_cache_pct
                    ),
                )
            } else {
                (0.0, "—".to_string(), "Контекст загружается…".to_string())
            }
        } else {
            (0.0, "—".to_string(), "Контекст загружается…".to_string())
        };
        let tip = if self.context_failed {
            "Не удалось обновить контекст. Нажмите, чтобы повторить.".to_owned()
        } else {
            tip
        };
        let ring_resp = ui.interact(ring_rect, ui.scope_id().with("card_ring_btn"), Sense::click());
        if ring_resp.hovered() || ring_resp.has_focus() || self.context_open {
            p.rect_filled(ring_rect, 6.0, hover_overlay());
        }
        let ring_c = egui::pos2(ring_rect.left() + 16.0, cy);
        let radius = 6.25_f32;
        p.circle_stroke(
            ring_c,
            radius,
            Stroke::new(
                1.6,
                if self.context_failed {
                    warning()
                } else {
                    border_strong()
                },
            ),
        );
        if frac > 0.0 {
            let col = if frac > 0.9 { danger() } else { accent() };
            let steps = ((frac * 36.0).ceil() as usize).max(3);
            let start_a = -std::f32::consts::FRAC_PI_2;
            let pts = arc_points(
                ring_c,
                radius,
                start_a,
                start_a + frac * std::f32::consts::TAU,
                steps,
            );
            p.add(egui::Shape::line(pts, Stroke::new(1.5, col)));
        }
        let mut text_rect = ring_rect;
        text_rect.min.x += 30.;
        workspace::line(
            &p,
            text_rect,
            &label,
            FontId::proportional(12.5),
            if ring_resp.hovered() || self.context_open {
                text_strong()
            } else {
                text_muted()
            },
        );
        if ring_resp
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .on_hover_text(tip)
            .clicked()
        {
            self.toggle_context();
        }
    }

    fn render_card(&mut self, ui: &mut egui::Ui) {
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(bg()))
            .show(ui, |ui| {
                if self.nav_page != NavPage::Home {
                    egui::CentralPanel::default()
                        .frame(egui::Frame::NONE.fill(bg()))
                        .show(ui, |ui| {
                            self.render_nav_page(ui);
                        });
                    return;
                }
                if self.context_open && !self.work.focus {
                    let resp = egui::Panel::right("drx_context_drawer")
                        .exact_size((ui.available_width() * 0.40).clamp(332., 400.))
                        .show_separator_line(false)
                        .resizable(false)
                        .frame(egui::Frame::NONE.fill(bg()).inner_margin(egui::Margin {
                            left: 20,
                            right: 20,
                            top: 8,
                            bottom: 12,
                        }))
                        .show(ui, |ui| {
                            self.render_context_drawer(ui);
                        });
                    let pr = resp.response.rect;
                    ui.painter().line_segment(
                        [
                            egui::pos2(pr.left() + 0.5, pr.top() + 4.0),
                            egui::pos2(pr.left() + 0.5, pr.bottom() - 8.0),
                        ],
                        Stroke::new(1.0, mix(bg(), border(), 0.8)),
                    );
                }
                egui::CentralPanel::default()
                    .frame(egui::Frame::NONE.fill(bg()))
                    .show(ui, |ui| {
                        let landing = self.turns.is_empty() && !self.busy;
                        let spare = if landing && self.attachments.is_empty() && self.input.lines().count() <= 2
                        {
                            ((ui.available_height() - 248.) * 0.53 + 16.).max(24.)
                        } else {
                            8.
                        };
                        egui::Panel::bottom("drx_composer_panel")
                            .show_separator_line(false)
                            .resizable(false)
                            .frame(egui::Frame::NONE.fill(bg()).inner_margin(egui::Margin {
                                left: 0,
                                right: 0,
                                top: 4,
                                bottom: 0,
                            }))
                            .show(ui, |ui| {
                                self.render_composer(ui);
                                ui.add_space(spare);
                            });
                        egui::CentralPanel::default()
                            .frame(egui::Frame::NONE.fill(bg()))
                            .show(ui, |ui| {
                                if self.turns.is_empty() && !self.busy {
                                    self.welcome(ui);
                                } else {
                                    self.dissolve(ui);
                                    self.render_chat_scroll(ui);
                                }
                            });
                    });
            });
    }

    // -----------------------------------------------------------------------
    // Chat column
    // -----------------------------------------------------------------------

    fn render_chat_scroll(&mut self, ui: &mut egui::Ui) {
        let busy = self.busy;
        let scroll = egui::ScrollArea::vertical()
            .id_salt(("drx_chat_scroll", &self.current_sid))
            .auto_shrink([false, false])
            .stick_to_bottom(true);

        let turns = std::mem::take(&mut self.turns);
        // Staggered entrance: remember which trailing turns are new since the
        // previous frame so freshly loaded chats cascade in, while live updates
        // to existing turns never re-animate them.
        let keys: Vec<String> = turns.iter().map(|t| t.key.clone()).collect();
        if keys != self.turn_anim_keys {
            let mut same = 0usize;
            while same < keys.len()
                && same < self.turn_anim_keys.len()
                && keys[same] == self.turn_anim_keys[same]
            {
                same += 1;
            }
            self.turn_anim_new = keys.len().saturating_sub(same);
            self.turn_anim_start = Instant::now();
            self.turn_anim_keys = keys;
        }
        let anim_t = self.turn_anim_start.elapsed().as_secs_f32();
        let motion_on = self.motion_enabled();
        let anim_new = self.turn_anim_new;
        let now_ms = crate::warp::now_ms() as f64;
        let stopping = self.stopping.is_some();
        let busy_since_ms = self.busy_since_ms;
        let output = scroll.show(ui, |ui| {
            let full_w = ui.available_width();
            let col_w = full_w.min(Self::CHAT_COLUMN);
            let x_off = ((full_w - col_w) * 0.5).max(0.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                ui.add_space(x_off + 24.0);
                ui.vertical(|ui| {
                    ui.set_width((col_w - 48.0).max(160.0));
                    ui.spacing_mut().item_spacing.y = 0.0;
                    ui.add_space(22.0);

                    let total = turns.len();
                    let new_from = total.saturating_sub(anim_new);
                    let mut cascading = false;
                    for (ti, turn) in turns.iter().enumerate() {
                        let e = if motion_on && ti >= new_from && (new_from > 0 || total == 1) {
                            let lag = (ti - new_from).min(3) as f32 * 0.018;
                            let u = ((anim_t - lag) / 0.18).clamp(0.0, 1.0);
                            if u < 1.0 {
                                cascading = true;
                            }
                            u * u * (3.0 - 2.0 * u)
                        } else {
                            1.0
                        };
                        let live = busy && ti + 1 == total;
                        self.render_turn(ui, turn, e, live, now_ms);
                    }
                    if cascading {
                        ui.ctx().request_repaint_after(Duration::from_millis(16));
                    }
                    if busy {
                        let elapsed = {
                            let turn_start = turns
                                .last()
                                .map(|t| t.created)
                                .filter(|c| *c > 0.0 && now_ms > *c && now_ms - *c < 86_400_000.0)
                                .or_else(|| busy_since_ms.map(|v| v as f64));
                            turn_start
                                .map(|s| fmt_duration_ms(now_ms - s))
                                .unwrap_or_default()
                        };
                        ui.horizontal(|ui| {
                            if motion_on {
                                ui.add(egui::Spinner::new().size(12.).color(accent()));
                            }
                            let label = if stopping {
                                "Останавливаю…".to_string()
                            } else if elapsed.is_empty() {
                                "Модель работает…".to_string()
                            } else {
                                format!("Модель работает… {elapsed}")
                            };
                            ui.label(RichText::new(label).size(12.5).color(text_faint()));
                        });
                    }
                    ui.add_space(28.0);
                    if self.auto_scroll_pending {
                        ui.scroll_to_cursor(Some(Align::Max));
                    }
                });
            });
        });
        self.turns = turns;
        self.auto_scroll_pending = false;
        if output.content_size.y - output.state.clamped_offset().y - output.inner_rect.height() > 56. {
            let r = egui::Rect::from_center_size(
                output.inner_rect.center_bottom() - egui::vec2(0., 24.),
                egui::vec2(128., 32.),
            );
            let resp = ui.interact(r, ui.id().with("to_bottom"), Sense::click());
            ui.painter()
                .rect_filled(r, 12., if resp.hovered() { card2() } else { card() });
            ui.painter()
                .rect_stroke(r, 12., Stroke::new(1., border()), egui::StrokeKind::Inside);
            ui.painter().text(
                r.center(),
                Align2::CENTER_CENTER,
                "К последнему ↓",
                FontId::proportional(12.),
                text_strong(),
            );
            self.auto_scroll_pending = resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked();
        }
    }

    fn render_turn(&mut self, ui: &mut egui::Ui, turn: &Turn, enter: f32, live: bool, now_ms: f64) {
        if enter >= 0.999 {
            self.render_turn_body(ui, turn, live, now_ms);
        } else {
            // Keep the scroll anchor fixed as text arrives.
            ui.scope(|ui| {
                ui.set_opacity(0.2 + 0.8 * enter);
                self.render_turn_body(ui, turn, live, now_ms);
            });
        }
    }

    fn render_turn_body(&mut self, ui: &mut egui::Ui, turn: &Turn, live: bool, now_ms: f64) {
        let width = ui.available_width().max(200.0);
        // User bubble, right-aligned, radius 14/14/4/14, padding 9x13.
        if !turn.user.is_empty() || !turn.user_files.is_empty() {
            let ukey = format!("u:{}", turn.key);
            let total_chars = turn.user.chars().count();
            let expanded = self.expanded_users.contains(&ukey);
            let limit_chars = 900usize;
            let truncated = total_chars > limit_chars && !expanded;
            let shown: String = if truncated {
                format!("{}…", turn.user.chars().take(limit_chars).collect::<String>())
            } else {
                turn.user.clone()
            };
            let max_bubble = (width * 0.78).min(640.0);
            ui.with_layout(Layout::top_down(Align::Max), |ui| {
                egui::Frame::NONE
                    .fill(user_bubble())
                    .corner_radius(14.)
                    .inner_margin(egui::Margin {
                        left: 16,
                        right: 16,
                        top: 10,
                        bottom: 10,
                    })
                    .show(ui, |ui| {
                        let wrap = (max_bubble - 28.0).max(140.0);
                        ui.set_max_width(wrap);
                        if !turn.user.is_empty() {
                            let job = wrapped_job(
                                &shown,
                                FontId::new(14.0, FontFamily::Proportional),
                                text_strong(),
                                wrap,
                                Some(14.0 * 1.55),
                            );
                            ui.add(egui::Label::new(job).selectable(true));
                            if total_chars > limit_chars {
                                let label = if expanded {
                                    "Свернуть сообщение".to_string()
                                } else {
                                    format!("Показать полностью ({total_chars} симв.)")
                                };
                                if ui
                                    .add(
                                        egui::Button::new(RichText::new(label).size(12.0).color(accent()))
                                            .frame(false),
                                    )
                                    .clicked()
                                {
                                    if expanded {
                                        self.expanded_users.remove(&ukey);
                                    } else {
                                        self.expanded_users.insert(ukey.clone());
                                    }
                                }
                            }
                        }
                        if !turn.user_files.is_empty() {
                            if !turn.user.is_empty() {
                                ui.add_space(6.0);
                            }
                            ui.horizontal_wrapped(|ui| {
                                ui.spacing_mut().item_spacing = egui::vec2(6.0, 6.0);
                                for name in &turn.user_files {
                                    let nm: String = if name.chars().count() > 30 {
                                        format!("{}…", name.chars().take(29).collect::<String>())
                                    } else {
                                        name.clone()
                                    };
                                    let g = ui.painter().layout_no_wrap(
                                        nm,
                                        FontId::new(11.5, FontFamily::Proportional),
                                        text_muted(),
                                    );
                                    let (cr, _) = ui.allocate_exact_size(
                                        egui::vec2((g.size().x + 16.0).min(wrap), 22.0),
                                        Sense::hover(),
                                    );
                                    let p = ui.painter();
                                    p.rect_filled(cr, 6.0, mix(card(), accent(), 0.10));
                                    p.rect_stroke(
                                        cr,
                                        6.0,
                                        Stroke::new(1.0, mix(border(), accent(), 0.30)),
                                        egui::StrokeKind::Inside,
                                    );
                                    p.galley(
                                        egui::pos2(cr.left() + 8.0, cr.center().y - g.size().y * 0.5),
                                        g,
                                        text_muted(),
                                    );
                                }
                            });
                        }
                    });
            });
            ui.add_space(8.0);
        }

        // 1) Tools summary row, 2) reasoning row.
        if !turn.tools.is_empty() {
            let key = format!("t:{}", turn.key);
            let open = self.expanded_tools.contains(&key);
            if transcript::activity(ui, width, &turn.tools, open, live, now_ms) {
                if open {
                    self.expanded_tools.remove(&key);
                } else {
                    self.expanded_tools.insert(key.clone());
                }
            }
            if open {
                rune_guide(ui, width, |ui| {
                    for (bi, block) in turn.blocks.iter().enumerate() {
                        match block {
                            TurnBlock::Reasoning(ri) => {
                                if self.work.hide_reasoning {
                                    continue;
                                }
                                if let Some(part) = turn.reasoning.get(*ri) {
                                    let tkey = format!("tt:{}:{}", turn.key, bi);
                                    let topen = self.expanded_thoughts.contains(&tkey);
                                    if rune_thought(ui, part, topen, live, now_ms) {
                                        if topen {
                                            self.expanded_thoughts.remove(&tkey);
                                        } else {
                                            self.expanded_thoughts.insert(tkey);
                                        }
                                    }
                                }
                            }
                            TurnBlock::Tool(ti) => {
                                if let Some(t) = turn.tools.get(*ti) {
                                    let dkey = format!("td:{}:{}", turn.key, bi);
                                    let dopen = self.expanded_tool_details.contains(&dkey);
                                    if rune_tool_row(ui, t, &dkey, dopen) {
                                        if dopen {
                                            self.expanded_tool_details.remove(&dkey);
                                        } else {
                                            self.expanded_tool_details.insert(dkey);
                                        }
                                    }
                                }
                            }
                        }
                    }
                });
                ui.add_space(4.0);
            }
        }
        if !self.work.hide_reasoning && !turn.reasoning.is_empty() {
            let key = format!("r:{}", turn.key);
            let open = self.expanded_reasoning.contains(&key);
            let refs: Vec<&ReasoningView> = turn.reasoning.iter().collect();
            let dur = reasoning_duration(&refs, live, now_ms);
            if rune_reason_row(ui, width, &dur) {
                if open {
                    self.expanded_reasoning.remove(&key);
                } else {
                    self.expanded_reasoning.insert(key.clone());
                }
            }
            if open {
                rune_guide(ui, width, |ui| {
                    for (ri, part) in turn.reasoning.iter().enumerate() {
                        let tkey = format!("rt:{}:{}", turn.key, ri);
                        let topen = self.expanded_thoughts.contains(&tkey);
                        if rune_thought(ui, part, topen, live, now_ms) {
                            if topen {
                                self.expanded_thoughts.remove(&tkey);
                            } else {
                                self.expanded_thoughts.insert(tkey);
                            }
                        }
                    }
                });
                ui.add_space(4.0);
            }
        }

        for (i, (msg, limit, count)) in turn.errors.iter().enumerate() {
            let summary = if *limit {
                "Достигнут лимит модели"
            } else {
                "Ошибка при выполнении"
            };
            let title = if *count > 1 {
                format!("{summary} · ×{count}")
            } else {
                summary.into()
            };
            egui::Frame::NONE
                .fill(mix(bg(), danger(), 0.07))
                .corner_radius(10)
                .inner_margin(egui::Margin::symmetric(12, 6))
                .show(ui, |ui| {
                    ui.set_width((width - 24.).max(120.));
                    egui::CollapsingHeader::new(RichText::new(title).color(err_text_color()).size(13.))
                        .id_salt((&turn.key, i))
                        .show(ui, |ui| {
                            ui.add(
                                egui::Label::new(RichText::new(msg).size(12.5).color(text_muted()))
                                    .selectable(true)
                                    .wrap(),
                            );
                            if *limit && ui.button("Выбрать другую модель").clicked() {
                                self.open_model_picker();
                            }
                        });
                });
            ui.add_space(8.);
        }

        // Final assistant message text.
        if let Some(final_text) = turn.texts.last() {
            if !final_text.is_empty() {
                ui.add_space(4.0);
                render_markdown(ui, final_text);
                ui.add_space(4.0);
            }
        }
        ui.add_space(22.0);
    }

    // -----------------------------------------------------------------------
    // Composer: model selection, prompt templates and send/stop.
    // -----------------------------------------------------------------------

    /// Auto JB pill for the composer footer: label + switch + pencil button.
    /// Returns `(toggle_clicked, edit_clicked)`.
    fn auto_jb_pill_widget(&self, ui: &mut egui::Ui) -> (bool, bool) {
        let enabled = self.auto_jb_enabled;
        let ready = self.auto_jb_ready;
        let busy = self.auto_jb_busy;
        let w = auto_jb_pill_width(ui);
        let (rect, _) = ui.allocate_exact_size(egui::vec2(w, 28.0), Sense::hover());
        let edit_w = 26.0;
        let main_rect = egui::Rect::from_min_max(
            rect.min,
            egui::pos2(rect.right() - edit_w, rect.bottom()),
        );
        let edit_rect = egui::Rect::from_min_max(
            egui::pos2(rect.right() - edit_w, rect.top()),
            rect.max,
        );
        let main_clickable = ready && !busy;
        let main_resp = ui.interact(
            main_rect,
            ui.id().with("drx_autojb_main"),
            if main_clickable { Sense::click() } else { Sense::hover() },
        );
        let edit_resp = ui.interact(
            edit_rect,
            ui.id().with("drx_autojb_edit"),
            if ready { Sense::click() } else { Sense::hover() },
        );
        let p = ui.painter().clone();
        let dim = !ready;
        let fg_main = if enabled { success() } else { text_muted() };
        let fg_main = if dim { mix(card2(), fg_main, 0.48) } else { fg_main };
        let mut fill = if enabled {
            mix(card2(), success(), 0.10)
        } else {
            card2()
        };
        if dim {
            fill = mix(fill, bg(), 0.35);
        }
        let border_col = if enabled && !dim {
            mix(border_strong(), success(), 0.48)
        } else {
            border()
        };
        p.rect_filled(rect, 7.0, fill);
        p.rect_stroke(
            rect,
            7.0,
            Stroke::new(1.0, border_col),
            egui::StrokeKind::Inside,
        );
        if main_clickable && main_resp.hovered() {
            let hov = if is_light() {
                mix(fill, text_strong(), 0.05)
            } else {
                mix(fill, Color32::WHITE, 0.045)
            };
            p.with_clip_rect(main_rect.shrink(1.0))
                .rect_filled(rect.shrink(1.0), 6.0, hov);
        }
        if ready && edit_resp.hovered() {
            let hov = if is_light() {
                mix(fill, text_strong(), 0.05)
            } else {
                mix(fill, Color32::WHITE, 0.045)
            };
            p.with_clip_rect(edit_rect.shrink(1.0))
                .rect_filled(rect.shrink(1.0), 6.0, hov);
        }
        p.line_segment(
            [
                egui::pos2(edit_rect.left(), rect.top() + 1.0),
                egui::pos2(edit_rect.left(), rect.bottom() - 1.0),
            ],
            Stroke::new(1.0, border()),
        );
        let label_g = p.layout_no_wrap("Auto JB".to_string(), font_semibold(11.5), fg_main);
        let text_x = rect.left() + 8.0;
        let cy = rect.center().y;
        p.galley(
            egui::pos2(text_x, cy - label_g.size().y * 0.5),
            label_g.clone(),
            fg_main,
        );
        let sw = egui::Rect::from_min_size(
            egui::pos2(text_x + label_g.size().x + 6.0, cy - 6.5),
            egui::vec2(22.0, 13.0),
        );
        let sw_fill = mix(fill, fg_main, if enabled { 0.26 } else { 0.12 });
        let sw_border = mix(fill, fg_main, if enabled { 0.62 } else { 0.36 });
        p.rect_filled(sw, 6.5, sw_fill);
        p.rect_stroke(
            sw,
            6.5,
            Stroke::new(1.0, sw_border),
            egui::StrokeKind::Inside,
        );
        let thumb_x = if enabled {
            sw.right() - 6.0
        } else {
            sw.left() + 6.0
        };
        p.circle_filled(egui::pos2(thumb_x, cy), 4.5, fg_main);
        let edit_col = if !ready {
            mix(card2(), text_muted(), 0.42)
        } else if edit_resp.hovered() {
            text_strong()
        } else {
            text_muted()
        };
        paint_icon(&p, edit_rect.center(), Icon::Edit, edit_col);
        let main_resp = if main_clickable {
            main_resp
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .on_hover_text(if enabled {
                    "Auto JB AGENTS.md is the active project instruction"
                } else {
                    "Use the workspace AGENTS.md"
                })
        } else {
            main_resp.on_hover_text(if ready {
                "Auto JB: applying…"
            } else {
                "Auto JB is unavailable until the engine is connected"
            })
        };
        let edit_resp = if ready {
            edit_resp
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .on_hover_text("Edit Auto JB instructions")
        } else {
            edit_resp
        };
        (
            main_resp.clicked() && main_clickable,
            edit_resp.clicked() && ready,
        )
    }

    /// Network Shield egress pill (old footer pill): status + masked IP + eye
    /// + quick rotate. Clicking the main area opens the Usage Shield dialog.
    fn egress_pill_widget(
        &self,
        ui: &mut egui::Ui,
        info: &EgressPillInfo,
        show_meta: bool,
    ) -> Option<EgressAction> {
        let (full_w, compact_w) = egress_pill_widths(ui, info);
        let w = if show_meta { full_w } else { compact_w };
        let (rect, _) = ui.allocate_exact_size(egui::vec2(w, 28.0), Sense::hover());
        let rot_w = 28.0;
        let eye_w = if info.has_ip { 28.0 } else { 0.0 };
        let main_rect =
            egui::Rect::from_min_max(rect.min, egui::pos2(rect.right() - eye_w - rot_w, rect.bottom()));
        let eye_rect = if info.has_ip {
            Some(egui::Rect::from_min_max(
                egui::pos2(rect.right() - rot_w - eye_w, rect.top()),
                egui::pos2(rect.right() - rot_w, rect.bottom()),
            ))
        } else {
            None
        };
        let rot_rect = egui::Rect::from_min_max(
            egui::pos2(rect.right() - rot_w, rect.top()),
            rect.max,
        );
        let main_resp = ui.interact(main_rect, ui.id().with("drx_egress_main"), Sense::click());
        let eye_resp = eye_rect.map(|r| {
            ui.interact(r, ui.id().with("drx_egress_eye"), Sense::click())
        });
        let rot_resp = ui.interact(
            rot_rect,
            ui.id().with("drx_egress_rotate"),
            if info.rotating { Sense::hover() } else { Sense::click() },
        );
        let p = ui.painter().clone();
        let tone_col = match info.tone {
            "protected" => success(),
            "armed" => accent(),
            "rotating" => warning(),
            _ => text_faint(),
        };
        let fill = card();
        let group_hover = main_resp.hovered()
            || rot_resp.hovered()
            || eye_resp.as_ref().is_some_and(|r| r.hovered());
        let base_border = match info.tone {
            "protected" => mix(border(), success(), 0.38),
            "rotating" => mix(border(), warning(), 0.55),
            _ => border(),
        };
        let border_col = if matches!(info.tone, "protected" | "rotating") {
            base_border
        } else if group_hover {
            border_strong()
        } else {
            base_border
        };
        p.rect_filled(rect, 8.0, fill);
        p.rect_stroke(
            rect,
            8.0,
            Stroke::new(1.0, border_col),
            egui::StrokeKind::Inside,
        );
        let hover_bg = if is_light() {
            mix(fill, text_strong(), 0.05)
        } else {
            mix(fill, Color32::WHITE, 0.045)
        };
        if main_resp.hovered() {
            p.with_clip_rect(main_rect.shrink(1.0))
                .rect_filled(rect.shrink(1.0), 7.0, hover_bg);
        }
        if rot_resp.hovered() && !info.rotating {
            p.with_clip_rect(rot_rect.shrink(1.0))
                .rect_filled(rect.shrink(1.0), 7.0, hover_bg);
        }
        if let (Some(er), Some(resp)) = (eye_rect, eye_resp.as_ref()) {
            if resp.hovered() {
                p.with_clip_rect(er.shrink(1.0))
                    .rect_filled(rect.shrink(1.0), 7.0, hover_bg);
            }
            let left = er.left();
            p.line_segment(
                [
                    egui::pos2(left, rect.top() + 1.0),
                    egui::pos2(left, rect.bottom() - 1.0),
                ],
                Stroke::new(1.0, border()),
            );
        }
        p.line_segment(
            [
                egui::pos2(rot_rect.left(), rect.top() + 1.0),
                egui::pos2(rot_rect.left(), rect.bottom() - 1.0),
            ],
            Stroke::new(1.0, border()),
        );
        let cy = rect.center().y;
        // Status dot (+ subtle halo for active states).
        let dot = egui::pos2(rect.left() + 13.5, cy);
        p.circle_filled(dot, 3.5, tone_col);
        if info.tone == "protected" || info.tone == "armed" {
            p.circle_stroke(dot, 5.5, Stroke::new(1.6, mix(fill, tone_col, 0.22)));
        }
        let label_col = if main_resp.hovered() { text_strong() } else { text_muted() };
        let label_g = p.layout_no_wrap(info.label.clone(), font_semibold(11.5), label_col);
        p.galley(
            egui::pos2(rect.left() + 23.0, cy - label_g.size().y * 0.5),
            label_g.clone(),
            label_col,
        );
        if show_meta {
            let sep_x = rect.left() + 23.0 + label_g.size().x + 6.0;
            p.line_segment(
                [egui::pos2(sep_x, cy - 6.0), egui::pos2(sep_x, cy + 6.0)],
                Stroke::new(1.0, border()),
            );
            let meta_g = p.layout_no_wrap(
                info.meta.clone(),
                FontId::new(10.5, FontFamily::Monospace),
                text_faint(),
            );
            p.galley(
                egui::pos2(sep_x + 7.0, cy - meta_g.size().y * 0.5),
                meta_g,
                text_faint(),
            );
        }
        if let (Some(er), Some(resp)) = (eye_rect, eye_resp.as_ref()) {
            let col = if resp.hovered() { text_strong() } else { text_muted() };
            paint_icon(
                &p,
                er.center(),
                if self.egress_reveal { Icon::EyeOff } else { Icon::Eye },
                col,
            );
        }
        let rot_col = if info.rotating {
            mix(card(), text_muted(), 0.55)
        } else if rot_resp.hovered() {
            text_strong()
        } else {
            text_muted()
        };
        if info.rotating {
            ui.ctx().request_repaint_after(Duration::from_millis(40));
            let a0 = ui.input(|i| i.time) as f32 * 4.2;
            let pts = arc_points(rot_rect.center(), 5.0, a0, a0 + 4.4, 20);
            p.add(egui::Shape::line(pts, Stroke::new(1.6, rot_col)));
        } else {
            paint_icon(&p, rot_rect.center(), Icon::Refresh, rot_col);
        }

        let main_resp = main_resp
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .on_hover_text("Network Shield & Auto Usage Reset");
        let eye_resp = eye_resp.map(|r| {
            r.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(
                if self.egress_reveal {
                    "Hide IP address"
                } else {
                    "Reveal IP address"
                },
            )
        });
        let rot_resp = if info.rotating {
            rot_resp.on_hover_text("Switching IP…")
        } else {
            rot_resp
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .on_hover_text("Reset usage / Switch IP now")
        };
        if eye_resp.as_ref().is_some_and(|r| r.clicked()) {
            return Some(EgressAction::ToggleReveal);
        }
        if rot_resp.clicked() && !info.rotating {
            return Some(EgressAction::Rotate);
        }
        if main_resp.clicked() {
            return Some(EgressAction::Open);
        }
        None
    }

    fn render_composer(&mut self, ui: &mut egui::Ui) {
        let full_w = ui.available_width();
        let landing = self.turns.is_empty() && !self.busy;
        let col_w = (full_w - 48.0).clamp(220.0, if landing { 720. } else { 760. });
        let x_off = ((full_w - col_w) * 0.5).max(0.0);
        let te_id = egui::Id::new("drx_composer_input").with(&self.current_sid);
        let focused = ui.memory(|m| m.has_focus(te_id));
        if self.variant_menu_open && ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.variant_menu_open = false;
            self.play_sfx(crate::sound::Sfx::Close);
        }
        let mut send_now = false;
        if focused && !self.dialog_open() {
            let enter = ui.input_mut(|i| {
                let mut found = false;
                i.events.retain(|e| {
                    if let egui::Event::Key {
                        key: egui::Key::Enter,
                        pressed: true,
                        modifiers,
                        ..
                    } = e
                    {
                        if !modifiers.shift && !modifiers.alt {
                            found = true;
                            return false;
                        }
                    }
                    true
                });
                found
            });
            if enter {
                send_now = true;
            }
        }
        let variants: Vec<String> = self
            .selected_model()
            .map(|m| m.variants.clone())
            .unwrap_or_default();
        let cur_variant = self.current_variant();
        let mut submit_clicked = false;
        let mut stop_clicked = false;
        let mut model_clicked = false;
        let mut variant_clicked = false;
        let mut attach_clicked = false;
        let mut variant_rect = egui::Rect::NOTHING;
        let mut auto_jb_toggle_clicked = false;
        let mut auto_jb_edit_clicked = false;
        let mut egress_action: Option<EgressAction> = None;
        let mut queue_remove: Option<usize> = None;
        let mut queue_edit: Option<usize> = None;
        let mut queue_resume = false;
        let has_content = !self.input.trim().is_empty() || !self.attachments.is_empty();
        let can_send = has_content && !self.busy;
        let can_queue = has_content && self.busy;

        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            ui.add_space(x_off);
            ui.vertical(|ui| {
                ui.set_width(col_w);

                let focus = if self.motion_enabled() {
                    ui.ctx()
                        .animate_bool_with_time(te_id.with("focus"), focused, 0.14)
                } else {
                    focused as u8 as f32
                };
                let border_col = mix(bg(), text_strong(), 0.13 + 0.105 * focus);
                let form = egui::Frame::NONE
                    .fill(if is_light() { mix(bg(), Color32::WHITE, 0.28) } else { mix(bg(), text_strong(), 0.026) })
                    .stroke(Stroke::new(1.0, border_col))
                    .corner_radius(14.0)
                    .inner_margin(egui::Margin {
                        left: 16,
                        right: 16,
                        top: 16,
                        bottom: 12,
                    })
                    .show(ui, |ui| {
                        ui.set_width((col_w - 34.0).max(180.0));
                        // ---------- Message queue strip
                        if !self.queue.is_empty() {
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new(format!("Очередь · {}", self.queue.len()))
                                        .size(11.5)
                                        .color(text_faint()),
                                );
                                if self.queue_paused {
                                    if ui
                                        .add(
                                            egui::Button::new(
                                                RichText::new("Продолжить").size(11.5).color(accent()),
                                            )
                                            .frame(false),
                                        )
                                        .on_hover_text("Отправить очередь после текущего ответа")
                                        .clicked()
                                    {
                                        queue_resume = true;
                                    }
                                } else if self.busy {
                                    ui.label(
                                        RichText::new("отправятся по очереди")
                                            .size(11.5)
                                            .color(text_faint()),
                                    );
                                }
                            });
                            ui.add_space(4.0);
                            for (i, item) in self.queue.iter().enumerate() {
                                ui.horizontal(|ui| {
                                    ui.add_space(2.0);
                                    let mut preview = item.text.replace('\n', " ");
                                    if preview.trim().is_empty() && !item.names.is_empty() {
                                        preview = item.names.join(", ");
                                    }
                                    if preview.chars().count() > 110 {
                                        preview = format!(
                                            "{}…",
                                            preview.chars().take(109).collect::<String>()
                                        );
                                    }
                                    if !item.names.is_empty() {
                                        preview.push_str(&format!("  [{}]", item.names.join(", ")));
                                    }
                                    let text_w = (ui.available_width() - 58.0).max(60.0);
                                    ui.add_sized(
                                        [text_w, 22.0],
                                        egui::Label::new(
                                            RichText::new(preview).size(12.5).color(text_muted()),
                                        )
                                        .truncate(),
                                    );
                                    if icon_button(ui, Icon::Edit, text_faint(), 24.0, hover_overlay())
                                        .on_hover_text("Изменить")
                                        .clicked()
                                    {
                                        queue_edit = Some(i);
                                    }
                                    if icon_button(ui, Icon::Close, text_faint(), 24.0, hover_overlay())
                                        .on_hover_text("Убрать из очереди")
                                        .clicked()
                                    {
                                        queue_remove = Some(i);
                                    }
                                });
                            }
                            ui.add_space(6.0);
                        }
                        // ---------- Attachments strip (pasted images / dropped files)
                        if !self.attachments.is_empty() {
                            let mut remove_at: Option<usize> = None;
                            ui.horizontal_wrapped(|ui| {
                                ui.spacing_mut().item_spacing = egui::vec2(8.0, 8.0);
                                for (i, att) in self.attachments.iter().enumerate() {
                                    let (rect, _) =
                                        ui.allocate_exact_size(egui::vec2(56.0, 56.0), Sense::hover());
                                    let p = ui.painter().clone();
                                    p.rect_filled(rect, 10.0, card2());
                                    p.rect_stroke(
                                        rect,
                                        10.0,
                                        Stroke::new(1.0, border()),
                                        egui::StrokeKind::Inside,
                                    );
                                    if let Some(tex) = &att.tex {
                                        let ir = rect.shrink(4.0);
                                        let ts = tex.size_vec2();
                                        let scale =
                                            (ir.width() / ts.x.max(1.0)).min(ir.height() / ts.y.max(1.0));
                                        let sz = ts * scale;
                                        let cr = egui::Rect::from_center_size(ir.center(), sz);
                                        let clipped = p.with_clip_rect(rect.shrink(2.0));
                                        clipped.image(
                                            tex.id(),
                                            cr,
                                            egui::Rect::from_min_max(
                                                egui::pos2(0.0, 0.0),
                                                egui::pos2(1.0, 1.0),
                                            ),
                                            Color32::WHITE,
                                        );
                                    } else {
                                        let badge = crate::paste::file_badge(&att.file.name);
                                        p.text(
                                            rect.center(),
                                            Align2::CENTER_CENTER,
                                            badge,
                                            font_semibold(12.0),
                                            accent(),
                                        );
                                    }
                                    let rm = egui::Rect::from_center_size(
                                        egui::pos2(rect.right() - 3.0, rect.top() + 3.0),
                                        egui::vec2(18.0, 18.0),
                                    );
                                    let rm_resp =
                                        ui.interact(rm, ui.id().with(("drx_att_rm", i)), Sense::click());
                                    let p2 = ui.painter().clone();
                                    let hov = rm_resp.hovered();
                                    p2.circle_filled(
                                        rm.center(),
                                        9.0,
                                        if hov { mix(bg(), danger(), 0.30) } else { bg() },
                                    );
                                    p2.circle_stroke(
                                        rm.center(),
                                        8.5,
                                        Stroke::new(1.0, if hov { danger() } else { border_strong() }),
                                    );
                                    paint_icon(
                                        &p2,
                                        rm.center(),
                                        Icon::Close,
                                        if hov { text_strong() } else { text_muted() },
                                    );
                                    if rm_resp
                                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                                        .on_hover_text(format!(
                                            "{} · {}\nУбрать вложение",
                                            att.file.name,
                                            crate::paste::fmt_size(att.file.size_bytes)
                                        ))
                                        .clicked()
                                    {
                                        remove_at = Some(i);
                                    }
                                }
                            });
                            if let Some(i) = remove_at {
                                if i < self.attachments.len() {
                                    self.attachments.remove(i);
                                    self.play_sfx(crate::sound::Sfx::Click);
                                }
                            }
                            ui.add_space(8.0);
                        }
                        let te = egui::TextEdit::multiline(&mut self.input)
                            .id(te_id)
                            .hint_text(
                                RichText::new(if landing { "Опишите задачу…" } else { "Напишите сообщение…" })
                                    .size(14.0)
                                    .color(text_faint()),
                            )
                            .desired_rows(1)
                            .desired_width(f32::INFINITY)
                            .frame(egui::Frame::NONE)
                            .margin(egui::Margin::ZERO)
                            .font(FontId::new(14.0, FontFamily::Proportional))
                            .text_color(text_strong());
                        let resp = egui::ScrollArea::vertical()
                            .id_salt(te_id.with("scroll"))
                            .max_height(132.)
                            .auto_shrink([false, true])
                            .show(ui, |ui| ui.add(te))
                            .inner;
                        if self.focus_composer && !self.dialog_open() {
                            resp.request_focus();
                            self.focus_composer = false;
                        }
                        ui.add_space(if landing { 20.0 } else { 12.0 });
                        let row_w = (col_w - 34.0).max(180.0);
                        let egress_info =
                            egress_pill_info(&self.egress_json, self.egress_reveal, self.egress_rotating);
                        let auto_w = auto_jb_pill_width(ui);
                        let (egress_full_w, egress_compact_w) =
                            egress_pill_widths(ui, &egress_info);
                        let variant_label = cur_variant
                            .as_deref()
                            .map(capitalize)
                            .unwrap_or_else(|| "Стандарт".to_string());
                        let variant_w = if variants.len() > 1 {
                            variant_selector_width(ui, &variant_label)
                        } else {
                            0.0
                        };
                        let variant_slot = if variants.len() > 1 {
                            2.0 + variant_w
                        } else {
                            0.0
                        };
                        let model_name_w = self
                            .selected_model()
                            .map(|m| {
                                measure_ui_text(
                                    ui,
                                    &m.name,
                                    FontId::new(13.0, FontFamily::Proportional),
                                )
                            })
                            .unwrap_or(0.0);
                        let model_slot_total = 30.0 + 38.0;
                        let tail = variant_slot + 2.0 + auto_w + 2.0 + 2.0 + 32.0;
                        let room_full = row_w
                            - model_slot_total
                            - tail
                            - egress_full_w;
                        let show_egress_meta = room_full >= model_name_w.min(240.0);
                        let egress_w = if show_egress_meta {
                            egress_full_w
                        } else {
                            egress_compact_w
                        };
                        let reserved_after =
                            variant_slot + 2.0 + auto_w + 2.0 + egress_w + 2.0 + 32.0;
                        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                            ui.spacing_mut().item_spacing = egui::vec2(2.0, 0.0);
                            if icon_button(ui, Icon::Attach, text_muted(), 28., hover_overlay())
                                .on_hover_text("Прикрепить файлы с компьютера")
                                .clicked()
                            {
                                attach_clicked = true;
                            }
                            let m_resp = model_selector_widget(
                                ui,
                                self.selected_model(),
                                self.model_menu_open,
                                reserved_after,
                            );

                            if m_resp.clicked() {
                                model_clicked = true;
                            }
                            if variants.len() > 1 {
                                let v_resp = variant_selector_widget(
                                    ui,
                                    &variants,
                                    cur_variant.as_deref(),
                                    self.variant_menu_open,
                                );
                                variant_rect = v_resp.rect;
                                if v_resp.clicked() && variants.len() > 1 {
                                    variant_clicked = true;
                                }
                            }
                            let (ajb_main, ajb_edit) = self.auto_jb_pill_widget(ui);
                            if ajb_main {
                                auto_jb_toggle_clicked = true;
                            }
                            if ajb_edit {
                                auto_jb_edit_clicked = true;
                            }
                            if let Some(act) =
                                self.egress_pill_widget(ui, &egress_info, show_egress_meta)
                            {
                                egress_action = Some(act);
                            }
                            // Send / Stop + queue (right aligned)
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                let (rect, resp) =
                                    ui.allocate_exact_size(egui::vec2(32.0, 32.0), Sense::click());
                                let hovered = resp.hovered();
                                let p = ui.painter();
                                if self.busy {
                                    p.rect_filled(
                                        rect,
                                        8.0,
                                        if hovered {
                                            if is_light() {
                                                mix(card2(), text_strong(), 0.08)
                                            } else {
                                                mix(card2(), Color32::WHITE, 0.06)
                                            }
                                        } else {
                                            card2()
                                        },
                                    );
                                    paint_icon(p, rect.center(), Icon::Stop, text_strong());
                                    if resp
                                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                                        .on_hover_text("Остановить")
                                        .clicked()
                                    {
                                        stop_clicked = true;
                                    }
                                } else {
                                    let k = if self.motion_enabled() {
                                        ui.ctx()
                                            .animate_bool_with_time(resp.id.with("ready"), can_send, 0.12)
                                    } else {
                                        can_send as u8 as f32
                                    };
                                    let ready = if hovered { mix(text_strong(), accent(), 0.3) } else { text_strong() };
                                    let bgc = mix(mix(bg(), text_strong(), 0.12), ready, k);
                                    p.rect_filled(rect, 8., bgc);
                                    paint_icon(
                                        p,
                                        rect.center(),
                                        Icon::ArrowUp,
                                        if can_send { bg() } else { text_faint() },
                                    );
                                    if resp
                                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                                        .on_hover_text("Отправить (Enter)")
                                        .clicked()
                                        && can_send
                                    {
                                        submit_clicked = true;
                                    }
                                }
                                if self.busy && can_queue {
                                    let (qrect, qresp) = ui
                                        .allocate_exact_size(egui::vec2(32.0, 32.0), Sense::click());
                                    let qhov = qresp.hovered();
                                    let qp = ui.painter();
                                    qp.rect_filled(
                                        qrect,
                                        8.0,
                                        if qhov {
                                            mix(card2(), accent(), 0.30)
                                        } else {
                                            mix(bg(), text_strong(), 0.08)
                                        },
                                    );
                                    paint_icon(
                                        qp,
                                        qrect.center(),
                                        Icon::ArrowUp,
                                        if qhov { accent() } else { text_strong() },
                                    );
                                    if qresp
                                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                                        .on_hover_text("В очередь (Enter) — отправится после ответа")
                                        .clicked()
                                    {
                                        submit_clicked = true;
                                    }
                                }
                            });
                        });
                    });
                self.composer_rect = form.response.rect;
                if !self.engine_ok && self.pet_started.elapsed() > Duration::from_secs(3) {
                    ui.label(RichText::new(&self.engine_text).size(12.).color(warning()));
                }
                ui.add_space(12.0);
            });
        });

        if auto_jb_toggle_clicked && self.auto_jb_ready && !self.auto_jb_busy {
            let next = !self.auto_jb_enabled;
            self.auto_jb_busy = true;
            self.send(Cmd::AutoJbSetEnabled(next));
            self.play_sfx(crate::sound::Sfx::Toggle);
        }
        if auto_jb_edit_clicked && self.auto_jb_ready && !self.auto_jb_modal_open {
            self.open_auto_jb_modal();
        }
        if let Some(act) = egress_action {
            match act {
                EgressAction::Open => {
                    self.warp_open = true;
                    self.play_sfx(crate::sound::Sfx::Open);
                    self.send_refresh_warp();
                }
                EgressAction::ToggleReveal => {
                    self.egress_reveal = !self.egress_reveal;
                    self.play_sfx(crate::sound::Sfx::Click);
                }
                EgressAction::Rotate => {
                    if !self.egress_rotating && !egress_pill_info(&self.egress_json, false, false).rotating
                    {
                        self.egress_rotating = true;
                        self.send(Cmd::EgressRotate);
                        self.play_sfx(crate::sound::Sfx::Click);
                    }
                }
            }
        }

        // ---------- Dropdown menus (dark, rounded) ----------
        let ctx = ui.ctx().clone();
        let scr = ctx.content_rect();
        let mut close_menus = false;
        if self.variant_menu_open {
            egui::Area::new(egui::Id::new("drx_menu_backdrop"))
                .order(egui::Order::Foreground)
                .fixed_pos(scr.min)
                .show(&ctx, |ui| {
                    let (_, resp) = ui.allocate_exact_size(scr.size(), Sense::click());
                    if resp.clicked() {
                        close_menus = true;
                    }
                });
        }
        if self.variant_menu_open && variant_rect != egui::Rect::NOTHING {
            let cur = self.current_variant();
            let n = variants.len();
            let h = (n as f32 * 36.0 + 12.0).min(300.0);
            let width = 176.0;
            let x = variant_rect
                .left()
                .clamp(8.0, (scr.right() - width - 8.0).max(8.0));
            let y = (variant_rect.top() - h - 12.0).max(70.0);
            let mut chosen: Option<String> = None;
            egui::Area::new(egui::Id::new("drx_variant_menu"))
                .order(egui::Order::Foreground)
                .fixed_pos(egui::pos2(x, y))
                .show(&ctx, |ui| {
                    egui::Frame::NONE
                        .fill(bg())
                        .stroke(Stroke::new(1.0, border()))
                        .corner_radius(14.0)
                        .shadow(egui::epaint::Shadow {
                            offset: [0, 6],
                            blur: 24,
                            spread: 0,
                            color: Color32::from_black_alpha(70),
                        })
                        .inner_margin(egui::Margin::same(6))
                        .show(ui, |ui| {
                            ui.set_width(width - 12.0);
                            for v in &variants {
                                let selected = cur.as_deref() == Some(v.as_str());
                                let (rect, resp) = ui.allocate_exact_size(
                                    egui::vec2(ui.available_width(), 34.0),
                                    Sense::click(),
                                );
                                let p = ui.painter();
                                if selected {
                                    p.rect_filled(rect, 9.0, tab_active_bg());
                                } else if resp.hovered() {
                                    p.rect_filled(rect, 9.0, hover_overlay());
                                }
                                p.text(
                                    egui::pos2(rect.left() + 10.0, rect.center().y),
                                    Align2::LEFT_CENTER,
                                    capitalize(v),
                                    if selected {
                                        font_semibold(13.5)
                                    } else {
                                        FontId::new(13.5, FontFamily::Proportional)
                                    },
                                    text_strong(),
                                );
                                if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                                    chosen = Some(v.clone());
                                }
                            }
                        });
                });
            if let Some(v) = chosen {
                self.variant = Some(v);
                let val = self.selected_model_value();
                self.send(Cmd::SetModel(val));
                self.variant_menu_open = false;
                self.play_sfx(crate::sound::Sfx::Click);
            }
        }
        if close_menus {
            self.variant_menu_open = false;
            self.play_sfx(crate::sound::Sfx::Close);
        }

        if model_clicked {
            if self.model_menu_open {
                self.close_model_picker();
            } else {
                self.variant_menu_open = false;
                self.open_model_picker();
            }
        }
        if variant_clicked {
            if self.variant_menu_open {
                self.variant_menu_open = false;
                self.play_sfx(crate::sound::Sfx::Close);
            } else {
                self.variant_menu_open = true;
                self.model_menu_open = false;
                self.play_sfx(crate::sound::Sfx::Open);
            }
        }
        if attach_clicked {
            let ctx = ui.ctx().clone();
            match crate::paste::pick_files() {
                Ok(paths) => {
                    for path in paths {
                        match crate::paste::read_file(&path) {
                            Ok(f) => {
                                if self.nav_page != NavPage::Home {
                                    self.go_page(NavPage::Home);
                                }
                                self.push_attachment(&ctx, f);
                                self.focus_composer = true;
                            }
                            Err(err) => {
                                self.show_toast(format!("Не удалось прикрепить файл: {err}"));
                            }
                        }
                    }
                }
                Err(err) => self.show_toast(format!("Выбор файлов: {err}")),
            }
            ctx.request_repaint();
        }
        if queue_resume {
            self.queue_paused = false;
            self.play_sfx(crate::sound::Sfx::Toggle);
        }
        if let Some(i) = queue_remove {
            if i < self.queue.len() {
                self.queue.remove(i);
                self.play_sfx(crate::sound::Sfx::Click);
            }
        }
        if let Some(i) = queue_edit {
            if i < self.queue.len() {
                let item = self.queue.remove(i);
                let cur_files = prompt_files_from_attachments(&self.attachments);
                let cur_names: Vec<String> =
                    self.attachments.iter().map(|a| a.file.name.clone()).collect();
                let cur_text = std::mem::take(&mut self.input);
                self.attachments.clear();
                self.input = item.text;
                self.attachments = item
                    .files
                    .iter()
                    .filter_map(|f| attachment_from_file_value(self.egui_ctx.as_ref(), f))
                    .collect();
                if !cur_text.trim().is_empty() || !cur_files.is_empty() {
                    self.queue_seq = self.queue_seq.wrapping_add(1);
                    let id = self.queue_seq;
                    let pos = i.min(self.queue.len());
                    self.queue.insert(
                        pos,
                        QueueItem {
                            id,
                            sid: item.sid,
                            text: cur_text,
                            files: cur_files,
                            names: cur_names,
                        },
                    );
                }
                self.focus_composer = true;
                self.persist_drafts();
                self.play_sfx(crate::sound::Sfx::Click);
            }
        }
        if submit_clicked
            || (send_now && (!self.input.trim().is_empty() || !self.attachments.is_empty()))
        {
            self.submit_prompt();
        }
        // Drag & drop files anywhere over the window.
        if ui.input(|i| !i.raw.hovered_files.is_empty()) {
            let scr = ui.ctx().content_rect();
            let layer = ui.ctx().layer_painter(egui::LayerId::new(
                egui::Order::Foreground,
                egui::Id::new("drx_drop_overlay"),
            ));
            layer.rect_filled(scr, 0.0, Color32::from_black_alpha(120));
            let r = egui::Rect::from_center_size(scr.center(), egui::vec2(380.0, 92.0));
            layer.rect_filled(r, 16.0, card());
            layer.rect_stroke(r, 16.0, Stroke::new(1.5, accent()), egui::StrokeKind::Inside);
            layer.text(
                r.center(),
                Align2::CENTER_CENTER,
                "Отпустите, чтобы прикрепить файл",
                font_semibold(15.0),
                text_strong(),
            );
            ui.ctx().request_repaint();
        }
        if stop_clicked {
            self.request_stop();
        }
    }

    // -----------------------------------------------------------------------
    // Context drawer (opened by the token ring / PanelRight button)
    // -----------------------------------------------------------------------

    // -----------------------------------------------------------------------
    // Left sessions drawer (hamburger / search / clock)
    // -----------------------------------------------------------------------

    fn render_sidebar_drawer(&mut self, ctx: &egui::Context) {
        let screen = ctx.content_rect();
        let height = (screen.height() - 60.0 - 78.0 - 6.0).max(220.0);
        let mut select_sid: Option<String> = None;
        let mut new_chat = false;
        let mut close = false;
        let mut delete_all = false;
        let e = ease_out_cubic(self.sidebar_anim);
        egui::Area::new(egui::Id::new("rune_sidebar"))
            .order(egui::Order::Foreground)
            .fixed_pos(egui::pos2(10.0 - (1.0 - e) * 16.0, 62.0))
            .show(ctx, |ui| {
                ui.set_opacity(e);
                let shadow = egui::epaint::Shadow {
                    offset: [0, 6],
                    blur: 20,
                    spread: 0,
                    color: Color32::from_black_alpha(30),
                };
                egui::Frame::NONE
                    .fill(page_bg())
                    .stroke(Stroke::new(1.0, mix(page_bg(), border(), 0.85)))
                    .corner_radius(16)
                    .shadow(shadow)
                    .inner_margin(egui::Margin::same(12))
                    .show(ui, |ui| {
                        ui.set_width(304.0);
                        ui.set_min_height(height - 26.0);
                        ui.set_max_height(height - 26.0);
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;
                            let btn = egui::Button::new(
                                RichText::new("+  Новый чат").size(13.5).color(on_accent()),
                            )
                            .fill(accent())
                            .stroke(Stroke::NONE)
                            .corner_radius(9);
                            if ui.add_sized(egui::vec2(304.0 - 40.0, 34.0), btn).clicked() {
                                new_chat = true;
                            }
                            if icon_button(ui, Icon::Close, text_muted(), 28.0, card()).clicked() {
                                close = true;
                            }
                        });
                        ui.add_space(8.0);
                        egui::Frame::NONE
                            .fill(card())
                            .stroke(Stroke::new(1.0, border()))
                            .corner_radius(9)
                            .inner_margin(egui::Margin::symmetric(8, 2))
                            .show(ui, |ui| {
                                let te = egui::TextEdit::singleline(&mut self.search)
                                    .id(egui::Id::new("rune_sidebar_search"))
                                    .hint_text(RichText::new("Поиск чатов…").size(13.0).color(text_faint()))
                                    .desired_width(f32::INFINITY)
                                    .frame(egui::Frame::NONE)
                                    .margin(egui::Margin::symmetric(2, 6))
                                    .text_color(text_strong());
                                let r = ui.add(te);
                                if self.focus_search {
                                    r.request_focus();
                                    self.focus_search = false;
                                }
                            });
                        ui.add_space(8.0);
                        let list_h = (height - 26.0 - 34.0 - 8.0 - 38.0 - 8.0 - 6.0 - 1.0 - 6.0 - 100.0).max(100.0);
                        let query = self.search.trim().to_lowercase();
                        let sessions: Vec<SessionItem> = self
                            .sessions
                            .iter()
                            .filter(|s| {
                                if query.is_empty() {
                                    return true;
                                }
                                let t = if s.title.trim().is_empty() {
                                    "Без названия".to_string()
                                } else {
                                    s.title.clone()
                                };
                                t.to_lowercase().contains(&query)
                            })
                            .cloned()
                            .collect();
                        egui::ScrollArea::vertical()
                            .id_salt("rune_sidebar_scroll")
                            .max_height(list_h)
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                if sessions.is_empty() {
                                    ui.add_space(10.0);
                                    ui.label(
                                        RichText::new(if self.sessions_loaded {
                                            "Ничего не найдено."
                                        } else {
                                            "Загрузка чатов…"
                                        })
                                        .size(12.5)
                                        .color(text_faint()),
                                    );
                                }
                                for s in &sessions {
                                    let active = self.current_sid.as_deref() == Some(s.id.as_str());
                                    let title = if s.title.trim().is_empty() {
                                        "Без названия".to_string()
                                    } else {
                                        s.title.trim().to_string()
                                    };
                                    let (rect, resp) = ui.allocate_exact_size(
                                        egui::vec2(ui.available_width(), 36.0),
                                        Sense::click(),
                                    );
                                    let p = ui.painter();
                                    if active {
                                        p.rect_filled(rect, 8, tab_active_bg());
                                    } else if resp.hovered() {
                                        p.rect_filled(rect, 8, card());
                                    }
                                    let dotc = match s.outcome.as_str() {
                                        "failed" => danger(),
                                        "succeeded" => success(),
                                        _ => text_faint(),
                                    };
                                    p.circle_filled(egui::pos2(rect.left() + 12.0, rect.center().y), 3.5, dotc);
                                    let mut job = egui::text::LayoutJob::simple_singleline(
                                        title,
                                        if active {
                                            font_semibold(13.5)
                                        } else {
                                            FontId::new(13.5, FontFamily::Proportional)
                                        },
                                        if active { text_strong() } else { text_muted() },
                                    );
                                    job.wrap = egui::text::TextWrapping::truncate_at_width(
                                        (rect.width() - 24.0 - 44.0).max(40.0),
                                    );
                                    job.wrap.max_rows = 1;
                                    let g = p.layout_job(job);
                                    p.galley(
                                        egui::pos2(rect.left() + 24.0, rect.center().y - g.size().y * 0.5),
                                        g,
                                        text_strong(),
                                    );
                                    if let Some(date) = fmt_session_date(s.updated) {
                                        p.text(
                                            egui::pos2(rect.right() - 8.0, rect.center().y),
                                            Align2::RIGHT_CENTER,
                                            date,
                                            FontId::new(10.5, FontFamily::Proportional),
                                            text_faint(),
                                        );
                                    }
                                    if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                                        select_sid = Some(s.id.clone());
                                    }
                                }
                            });
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                let can_delete = !self.sessions.is_empty() && !self.delete_all_running;
                                let del = egui::Button::new(
                                    RichText::new(if self.delete_all_running {
                                        "Удаление чатов…"
                                    } else {
                                        "Удалить все чаты"
                                    })
                                    .size(11.5)
                                    .color(if can_delete { danger() } else { text_faint() }),
                                )
                                .frame(false);
                                if ui.add_enabled(can_delete, del).clicked() {
                                    delete_all = true;
                                }
                            });
                        });
                        ui.add_space(4.0);
                        let (fr, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 1.0), Sense::hover());
                        ui.painter().rect_filled(fr, 0, border());
                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;
                            let dot = if self.engine_ok { success() } else { danger() };
                            let (r, _) = ui.allocate_exact_size(egui::vec2(8.0, 8.0), Sense::hover());
                            ui.painter().circle_filled(r.center(), 3.5, dot);
                            let txt = if self.engine_text.chars().count() > 38 {
                                format!("{}…", self.engine_text.chars().take(37).collect::<String>())
                            } else {
                                self.engine_text.clone()
                            };
                            ui.label(RichText::new(txt).size(11.0).color(text_faint()));
                        });
                        let v2 = self.v2_status.clone();
                        let used_n = v2.v2.as_ref().map(|v| v.used.len()).unwrap_or(0);
                        let ip = v2
                            .current
                            .as_ref()
                            .map(|c| short_ip(&c.ip))
                            .unwrap_or_else(|| "—".to_string());
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;
                            let dot = if v2.connected {
                                success()
                            } else if v2.busy {
                                warning()
                            } else {
                                text_faint()
                            };
                            let (r, _) = ui.allocate_exact_size(egui::vec2(8.0, 8.0), Sense::hover());
                            ui.painter().circle_filled(r.center(), 3.5, dot);
                            ui.label(
                                RichText::new(format!(
                                    "WARP V2 · {} · {} · IP-журнал {}",
                                    if v2.connected {
                                        "подключён"
                                    } else if v2.busy {
                                        "смена IP…"
                                    } else {
                                        "выкл"
                                    },
                                    ip,
                                    used_n
                                ))
                                .size(11.0)
                                .color(text_faint()),
                            );
                        });
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;
                            let dot = if self.old_status.connected {
                                success()
                            } else if self.old_status.busy {
                                warning()
                            } else {
                                text_faint()
                            };
                            let (r, _) = ui.allocate_exact_size(egui::vec2(8.0, 8.0), Sense::hover());
                            ui.painter().circle_filled(r.center(), 3.5, dot);
                            ui.label(
                                RichText::new("WARP Direct · классический профиль")
                                    .size(11.0)
                                    .color(text_faint()),
                            );
                        });
                    });
            });
        if close || ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.sidebar_open = false;
            self.play_sfx(crate::sound::Sfx::Close);
        }
        if new_chat {
            self.sidebar_open = false;
            self.new_chat();
        }
        if delete_all {
            self.sidebar_open = false;
            self.delete_all_confirm = true;
            self.play_sfx(crate::sound::Sfx::Open);
        }
        if let Some(sid) = select_sid {
            self.send(Cmd::SelectSession(sid));
        }
    }

    /// Confirmation modal for "Удалить все чаты".
    fn render_delete_all_modal(&mut self, ctx: &egui::Context) {
        let screen = ctx.content_rect();
        let mut confirm = false;
        let mut cancel = false;
        egui::Area::new(egui::Id::new("drx_delete_all_backdrop"))
            .order(egui::Order::Foreground)
            .fixed_pos(screen.min)
            .show(ctx, |ui| {
                let (rect, resp) = ui.allocate_exact_size(screen.size(), Sense::click());
                ui.painter().rect_filled(rect, 0.0, Color32::from_black_alpha(110));
                if resp.clicked() {
                    cancel = true;
                }
            });
        egui::Area::new(egui::Id::new("drx_delete_all_modal"))
            .order(egui::Order::Tooltip)
            .anchor(Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
            .show(ctx, |ui| {
                let w = 460.0;
                egui::Frame::NONE
                    .fill(card())
                    .stroke(Stroke::new(1.0, mix(border(), danger(), 0.55)))
                    .corner_radius(16)
                    .shadow(egui::epaint::Shadow {
                        offset: [0, 8],
                        blur: 28,
                        spread: 0,
                        color: Color32::from_black_alpha(60),
                    })
                    .inner_margin(egui::Margin::symmetric(22, 20))
                    .show(ui, |ui| {
                        ui.set_width(w);
                        ui.label(
                            RichText::new("Удалить все чаты?")
                                .size(16.0)
                                .strong()
                                .color(text_strong()),
                        );
                        ui.add_space(8.0);
                        let n = self.sessions.len();
                        ui.add(
                            egui::Label::new(
                                RichText::new(format!(
                                    "Будут безвозвратно удалены все чаты из истории движка{}: сообщения, закрепления, черновики и открытые вкладки. Это действие нельзя отменить.",
                                    if n > 0 {
                                        format!(" ({n} в списке)")
                                    } else {
                                        String::new()
                                    }
                                ))
                                .size(12.5)
                                .color(text_muted()),
                            )
                            .wrap(),
                        );
                        ui.add_space(14.0);
                        ui.horizontal(|ui| {
                            let del = egui::Button::new(
                                RichText::new(if self.delete_all_running {
                                    "Удаление…"
                                } else {
                                    "Удалить все"
                                })
                                .size(12.5)
                                .strong()
                                .color(on_accent()),
                            )
                            .fill(danger())
                            .stroke(Stroke::NONE)
                            .corner_radius(8);
                            if ui.add_enabled(!self.delete_all_running, del).clicked() {
                                confirm = true;
                            }
                            if ui
                                .add(
                                    egui::Button::new(RichText::new("Отмена").size(12.5))
                                        .corner_radius(8),
                                )
                                .clicked()
                            {
                                cancel = true;
                            }
                        });
                    });
            });
        if confirm {
            self.delete_all_confirm = false;
            if !self.delete_all_running {
                self.delete_all_running = true;
                self.busy = false;
                self.stopping = None;
                self.queue.clear();
                self.send(Cmd::DeleteAllSessions);
                self.show_toast("Удаляем все чаты…".to_string());
            }
        } else if cancel || ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.delete_all_confirm = false;
        }
    }

    // -----------------------------------------------------------------------
    // Model picker (command-palette modal)
    // -----------------------------------------------------------------------

/// Styled labeled single-line input for the connect-provider dialog.
fn provider_field(
    ui: &mut egui::Ui,
    x: f32,
    y: f32,
    w: f32,
    label: &str,
    hint: &str,
    value: &mut String,
    password: bool,
    id_salt: &str,
    right_pad: f32,
    request_focus: bool,
) -> (egui::Response, egui::Rect) {
    let p = ui.painter().clone();
    p.text(
        egui::pos2(x, y),
        Align2::LEFT_TOP,
        label,
        font_semibold(11.5),
        text_muted(),
    );
    let fr = egui::Rect::from_min_size(egui::pos2(x, y + 18.0), egui::vec2(w, 34.0));
    let te_id = egui::Id::new(id_salt);
    let focused = ui.memory(|m| m.has_focus(te_id));
    p.rect_filled(fr, 9.0, card());
    p.rect_stroke(
        fr,
        9.0,
        Stroke::new(
            1.0,
            if focused {
                mix(border(), accent(), 0.8)
            } else {
                border_strong()
            },
        ),
        egui::StrokeKind::Inside,
    );
    if focused {
        p.rect_stroke(
            fr.expand(2.0),
            11.0,
            Stroke::new(1.5, alpha(accent(), 46)),
            egui::StrokeKind::Outside,
        );
    }
    let inner = egui::Rect::from_min_max(fr.min + egui::vec2(12.,0.), egui::pos2(fr.right() - right_pad - 8., fr.bottom()));
    let te = egui::TextEdit::singleline(value)
        .id(te_id)
        .frame(egui::Frame::NONE)
        .hint_text(RichText::new(hint).size(12.5).color(text_faint()))
        .font(FontId::new(12.8, FontFamily::Proportional))
        .text_color(text_strong())
        .password(password)
        .margin(egui::Margin::ZERO)
        .vertical_align(egui::Align::Center)
        .desired_width(inner.width());
    let resp = ui.put(inner, te);
    if request_focus {
        resp.request_focus();
    }
    (resp, fr)
}

    /// Pick an entry from the "Instruction set" dropdown inside the Auto JB
    /// dialog: presets are saved to the engine, the default entry resets the
    /// instruction set; the synthetic "custom" entry is a no-op.
    fn auto_jb_choose_selection(&mut self, sel: &str) {
        if self.auto_jb_saving || self.auto_jb_loading {
            return;
        }
        self.auto_jb_confirm_delete_prompt = false;
        self.auto_jb_confirm_delete_preset = false;
        self.auto_jb_preset_menu_open = false;
        if sel == "custom" {
            return;
        }
        if sel == "default" {
            self.auto_jb_reset();
            return;
        }
        let Some(preset) = self.auto_jb_presets.iter().find(|p| p.id == sel).cloned() else {
            return;
        };
        self.auto_jb_pending_select = Some(sel.to_string());
        self.auto_jb_close_after_save = false;
        self.auto_jb_saving = true;
        self.auto_jb_error = None;
        self.send(Cmd::AutoJbSaveContent {
            content: Some(preset.content),
        });
    }

    fn auto_jb_delete_selected_preset(&mut self) {
        let sel = self.auto_jb_selected.clone();
        if sel == "default" || sel == "custom" {
            return;
        }
        self.auto_jb_presets.retain(|p| p.id != sel);
        save_auto_jb_presets(&self.auto_jb_presets);
        self.auto_jb_selected = "custom".to_string();
        self.auto_jb_confirm_delete_preset = false;
    }

    /// "Auto JB instructions" dialog: 1:1 with the old olliEcode modal
    /// (instruction set picker, presets, preset name row, monospace editor,
    /// character counter, error banner and footer actions).
    fn render_auto_jb_modal(&mut self, ctx: &egui::Context) {
        enum Act {
            Choose(String),
            SavePreset,
            Reset,
            Save { close_after: bool },
            DeletePreset,
        }
        let e = ease_out_cubic(self.auto_jb_modal_anim);
        let screen = ctx.content_rect();
        let w = (screen.width() * 0.92).min(820.0).max(360.0);
        let h = (screen.height() * 0.86).min(640.0).max(380.0);
        let mut close = false;
        let mut action: Option<Act> = None;
        let mut select_rect = egui::Rect::NOTHING;
        let mut backdrop_clicked = false;
        let mut backdrop_menu_open = false;

        egui::Area::new(egui::Id::new("drx_autojb_backdrop"))
            .order(egui::Order::Middle)
            .fixed_pos(screen.min)
            .show(ctx, |ui| {
                let (rect, resp) = ui.allocate_exact_size(screen.size(), Sense::click());
                ui.painter().rect_filled(
                    rect,
                    0,
                    Color32::from_black_alpha(
                        (if is_light() { 72. } else { 116. } * e) as u8,
                    ),
                );
                if resp.clicked() {
                    backdrop_clicked = true;
                    backdrop_menu_open = self.auto_jb_preset_menu_open;
                }
            });

        egui::Area::new(egui::Id::new("drx_autojb_modal"))
            .order(egui::Order::Foreground)
            .anchor(Align2::CENTER_CENTER, [0.0, (1.0 - e) * 14.0])
            .show(ctx, |ui| {
                ui.set_opacity(e);
                egui::Frame::NONE
                    .fill(bg())
                    .stroke(Stroke::new(1.0, border()))
                    .corner_radius(16)
                    .shadow(popover_shadow())
                    .inner_margin(egui::Margin::same(0))
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing = egui::vec2(0.0, 0.0);
                        let (full, _) = ui.allocate_exact_size(egui::vec2(w, h), Sense::hover());
                        let p = ui.painter().clone();
                        let header_h = 88.0_f32;
                        let footer_h = 68.0_f32;
                        let header = egui::Rect::from_min_size(full.min, egui::vec2(w, header_h));
                        let footer = egui::Rect::from_min_max(
                            egui::pos2(full.left(), full.bottom() - footer_h),
                            full.max,
                        );
                        let body = egui::Rect::from_min_max(
                            egui::pos2(full.left(), header.bottom()),
                            egui::pos2(full.right(), footer.top()),
                        );

                        // ---- Header: title + description + close button
                        p.text(
                            egui::pos2(header.left() + 22.0, header.top() + 19.0),
                            Align2::LEFT_TOP,
                            "Auto JB instructions",
                            font_semibold(18.0),
                            text_strong(),
                        );
                        let desc_w = (w - 96.0).max(120.0);
                        let desc = p.layout(
                            "These instructions replace the workspace AGENTS.md for every model request while Auto JB is on."
                                .to_string(),
                            FontId::new(12.3, FontFamily::Proportional),
                            text_muted(),
                            desc_w,
                        );
                        p.galley(
                            egui::pos2(header.left() + 22.0, header.top() + 47.0),
                            desc,
                            text_muted(),
                        );
                        let xr = egui::Rect::from_min_size(
                            egui::pos2(header.right() - 22.0 - 30.0, header.top() + 15.0),
                            egui::vec2(30.0, 30.0),
                        );
                        let xresp = ui.interact(
                            xr,
                            ui.id().with("drx_autojb_close"),
                            if self.auto_jb_saving { Sense::hover() } else { Sense::click() },
                        );
                        if xresp.hovered() && !self.auto_jb_saving {
                            p.rect_filled(xr, 8.0, hover_overlay());
                        }
                        paint_icon(
                            &p,
                            xr.center(),
                            Icon::Close,
                            if self.auto_jb_saving {
                                text_faint()
                            } else if xresp.hovered() {
                                text_strong()
                            } else {
                                text_muted()
                            },
                        );
                        if xresp.clicked() && !self.auto_jb_saving {
                            close = true;
                        }
                        p.line_segment(
                            [
                                egui::pos2(full.left(), header.bottom()),
                                egui::pos2(full.right(), header.bottom()),
                            ],
                            Stroke::new(1.0, border()),
                        );
                        let line_y = footer.top();
                        p.line_segment(
                            [egui::pos2(full.left(), line_y), egui::pos2(full.right(), line_y)],
                            Stroke::new(1.0, border()),
                        );

                        // ---- Body
                        let body_inner = body.shrink2(egui::vec2(20.0, 14.0));
                        let inner_w = body_inner.width();
                        let disabled = self.auto_jb_saving || self.auto_jb_loading;
                        let mut cur_y = body_inner.top();

                        if let Some(err) = self.auto_jb_error.clone() {
                            let msg = "Could not update the Auto JB instructions.";
                            let danger_col = danger();
                            let msg_g = p.layout_no_wrap(
                                msg.to_string(),
                                font_semibold(12.0),
                                danger_col,
                            );
                            let detail_g = p.layout(
                                err,
                                FontId::new(12.0, FontFamily::Proportional),
                                danger_col,
                                (inner_w - 28.0).max(80.0),
                            );
                            let bh = 10.0 + msg_g.size().y + 3.0 + detail_g.size().y + 10.0;
                            let br = egui::Rect::from_min_size(
                                egui::pos2(body_inner.left(), cur_y),
                                egui::vec2(inner_w, bh),
                            );
                            p.rect_filled(br, 7.0, alpha(danger_col, if is_light() { 22 } else { 26 }));
                            p.rect_stroke(
                                br,
                                7.0,
                                Stroke::new(1.0, alpha(danger_col, 80)),
                                egui::StrokeKind::Inside,
                            );
                            p.galley(
                                egui::pos2(br.left() + 12.0, br.top() + 10.0),
                                msg_g.clone(),
                                danger_col,
                            );
                            p.galley(
                                egui::pos2(
                                    br.left() + 12.0,
                                    br.top() + 10.0 + msg_g.size().y + 3.0,
                                ),
                                detail_g,
                                danger_col,
                            );
                            cur_y += bh + 10.0;
                        }

                        // ---- Row 1: Instruction set label + select + preset actions
                        let row1_y = cur_y;
                        let has_selected_preset = self.auto_jb_selected != "default"
                            && self.auto_jb_selected != "custom"
                            && self
                                .auto_jb_presets
                                .iter()
                                .any(|p| p.id == self.auto_jb_selected);
                        let delete_label = if self.auto_jb_confirm_delete_preset {
                            "Confirm delete preset"
                        } else {
                            "Delete preset"
                        };
                        let btn_save_preset = "Save as preset";
                        let btn_clear = "Clear";
                        let bw1 = modal_button_width(ui, btn_save_preset);
                        let bw2 = modal_button_width(ui, btn_clear);
                        let bw3 = modal_button_width(ui, delete_label);
                        let gap = 8.0;
                        let right_w = bw1 + gap + bw2 + gap + bw3;
                        let show_label = inner_w >= 660.0;
                        let label = "Instruction set";
                        let label_w = if show_label {
                            measure_ui_text(ui, label, font_semibold(11.5))
                        } else {
                            0.0
                        };
                        let select_x = if show_label {
                            body_inner.left() + label_w + 10.0
                        } else {
                            body_inner.left()
                        };
                        let btn_x0 = body_inner.right() - right_w;
                        let select_w = (btn_x0 - 8.0 - select_x).max(80.0);
                        if show_label {
                            p.text(
                                egui::pos2(body_inner.left(), row1_y + 16.0),
                                Align2::LEFT_CENTER,
                                label,
                                font_semibold(11.5),
                                text_muted(),
                            );
                        }
                        select_rect = egui::Rect::from_min_size(
                            egui::pos2(select_x, row1_y),
                            egui::vec2(select_w, 32.0),
                        );
                        let sel_label = if self.auto_jb_selected == "default" {
                            "Empty (default)".to_string()
                        } else if self.auto_jb_selected == "custom" {
                            "Unsaved edits".to_string()
                        } else {
                            self.auto_jb_presets
                                .iter()
                                .find(|p| p.id == self.auto_jb_selected)
                                .map(|p| p.name.clone())
                                .unwrap_or_else(|| "Unsaved edits".to_string())
                        };
                        let sel_resp = ui.interact(
                            select_rect,
                            ui.id().with("drx_autojb_select"),
                            if disabled { Sense::hover() } else { Sense::click() },
                        );
                        let sel_hover = sel_resp.hovered() && !disabled;
                        p.rect_filled(
                            select_rect,
                            7.0,
                            if sel_hover { mix(card(), accent(), 0.06) } else { card() },
                        );
                        p.rect_stroke(
                            select_rect,
                            7.0,
                            Stroke::new(
                                1.0,
                                if self.auto_jb_preset_menu_open {
                                    mix(border(), accent(), 0.7)
                                } else if sel_hover {
                                    mix(border(), accent(), 0.4)
                                } else {
                                    border_strong()
                                },
                            ),
                            egui::StrokeKind::Inside,
                        );
                        let sel_text_col = if disabled { text_faint() } else { text_strong() };
                        p.text(
                            egui::pos2(select_rect.left() + 10.0, select_rect.center().y),
                            Align2::LEFT_CENTER,
                            sel_label,
                            FontId::new(12.3, FontFamily::Proportional),
                            sel_text_col,
                        );
                        paint_caret(
                            &p,
                            egui::pos2(select_rect.right() - 13.0, select_rect.center().y),
                            if disabled { text_faint() } else { text_muted() },
                        );
                        if sel_resp.clicked() && !disabled {
                            self.auto_jb_preset_menu_open = !self.auto_jb_preset_menu_open;
                            self.auto_jb_confirm_delete_prompt = false;
                            self.auto_jb_confirm_delete_preset = false;
                        }

                        let b1 = egui::Rect::from_min_size(
                            egui::pos2(btn_x0, row1_y + 1.0),
                            egui::vec2(bw1, 30.0),
                        );
                        let b2 = egui::Rect::from_min_size(
                            egui::pos2(b1.right() + gap, b1.top()),
                            egui::vec2(bw2, 30.0),
                        );
                        let b3 = egui::Rect::from_min_size(
                            egui::pos2(b2.right() + gap, b1.top()),
                            egui::vec2(bw3, 30.0),
                        );
                        if modal_button_at(ui, b1, btn_save_preset, false, !disabled, false) {
                            if self.auto_jb_selected != "default" && self.auto_jb_selected != "custom" {
                                if let Some(preset) =
                                    self.auto_jb_presets.iter().find(|p| p.id == self.auto_jb_selected)
                                {
                                    self.auto_jb_preset_name = preset.name.clone();
                                }
                            } else {
                                self.auto_jb_preset_name.clear();
                            }
                            self.auto_jb_preset_name_open = !self.auto_jb_preset_name_open;
                            self.auto_jb_focus_preset_name = self.auto_jb_preset_name_open;
                            self.auto_jb_preset_menu_open = false;
                            self.auto_jb_confirm_delete_prompt = false;
                            self.auto_jb_confirm_delete_preset = false;
                        }
                        if modal_button_at(
                            ui,
                            b2,
                            btn_clear,
                            false,
                            !disabled && !self.auto_jb_content.is_empty(),
                            false,
                        ) {
                            // Local clear only: the next Save sends the empty
                            // content (and shows the engine validation error).
                            self.auto_jb_content.clear();
                            if self.auto_jb_selected != "custom" {
                                self.auto_jb_selected = "custom".to_string();
                            }
                            self.auto_jb_preset_menu_open = false;
                            self.auto_jb_confirm_delete_prompt = false;
                            self.auto_jb_confirm_delete_preset = false;
                        }
                        if modal_button_at(
                            ui,
                            b3,
                            delete_label,
                            false,
                            !disabled && has_selected_preset,
                            self.auto_jb_confirm_delete_preset,
                        ) {
                            if self.auto_jb_confirm_delete_preset {
                                action = Some(Act::DeletePreset);
                            } else {
                                self.auto_jb_confirm_delete_preset = true;
                                self.auto_jb_confirm_delete_prompt = false;
                            }
                        }
                        cur_y += 32.0 + 10.0;

                        // ---- Row 2: preset name input (when "Save as preset" toggled)
                        if self.auto_jb_preset_name_open {
                            let save_w = modal_button_width(ui, "Save");
                            let cancel_w = modal_button_width(ui, "Cancel");
                            let row2_h = 32.0;
                            let input_x = if show_label {
                                body_inner.left() + label_w + 10.0
                            } else {
                                body_inner.left()
                            };
                            let input_w = (inner_w - (input_x - body_inner.left()) - save_w - cancel_w - 16.0)
                                .max(120.0);
                            let input_rect = egui::Rect::from_min_size(
                                egui::pos2(input_x, cur_y),
                                egui::vec2(input_w, row2_h),
                            );
                            let name_id = egui::Id::new("drx_autojb_preset_name");
                            let focused = ui.memory(|m| m.has_focus(name_id));
                            p.rect_filled(input_rect, 7.0, card());
                            p.rect_stroke(
                                input_rect,
                                7.0,
                                Stroke::new(
                                    1.0,
                                    if focused {
                                        mix(border(), accent(), 0.8)
                                    } else {
                                        border_strong()
                                    },
                                ),
                                egui::StrokeKind::Inside,
                            );
                            let te = egui::TextEdit::singleline(&mut self.auto_jb_preset_name)
                                .id(name_id)
                                .frame(egui::Frame::NONE)
                                .hint_text(
                                    RichText::new("Preset name")
                                        .size(12.0)
                                        .color(text_faint()),
                                )
                                .font(FontId::new(12.3, FontFamily::Proportional))
                                .text_color(text_strong())
                                .margin(egui::Margin::same(0))
                                .vertical_align(egui::Align::Center)
                                .char_limit(80)
                                .desired_width(input_rect.width() - 20.0);
                            let inner = egui::Rect::from_min_max(
                                egui::pos2(input_rect.left() + 10.0, input_rect.top()),
                                egui::pos2(input_rect.right() - 10.0, input_rect.bottom()),
                            );
                            let name_resp = ui.put(inner, te);
                            if self.auto_jb_focus_preset_name {
                                name_resp.request_focus();
                                self.auto_jb_focus_preset_name = false;
                            }
                            let name_enter = name_resp.lost_focus()
                                && ui.input(|i| i.key_pressed(egui::Key::Enter));
                            if name_resp.has_focus()
                                && ui.input_mut(|i| {
                                    i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)
                                })
                            {
                                self.auto_jb_preset_name_open = false;
                                self.auto_jb_preset_name.clear();
                                self.auto_jb_confirm_delete_prompt = false;
                                self.auto_jb_confirm_delete_preset = false;
                            }
                            let sb = egui::Rect::from_min_size(
                                egui::pos2(input_rect.right() + 8.0, cur_y + 1.0),
                                egui::vec2(save_w, 30.0),
                            );
                            let cb = egui::Rect::from_min_size(
                                egui::pos2(sb.right() + 8.0, sb.top()),
                                egui::vec2(cancel_w, 30.0),
                            );
                            let can_save = !disabled && !self.auto_jb_preset_name.trim().is_empty();
                            let save_clicked = modal_button_at(ui, sb, "Save", true, can_save, false);
                            let cancel_clicked = modal_button_at(ui, cb, "Cancel", false, !disabled, false);
                            if (name_enter && can_save) || save_clicked {
                                action = Some(Act::SavePreset);
                            } else if cancel_clicked {
                                self.auto_jb_preset_name_open = false;
                                self.auto_jb_preset_name.clear();
                                self.auto_jb_focus_preset_name = false;
                                self.auto_jb_confirm_delete_prompt = false;
                                self.auto_jb_confirm_delete_preset = false;
                            }
                            cur_y += row2_h + 10.0;
                        }

                        // ---- Textarea + counter row
                        let meta_h = 24.0;
                        let editor_h = (body_inner.bottom() - cur_y - meta_h).max(90.0);
                        let editor_rect = egui::Rect::from_min_size(
                            egui::pos2(body_inner.left(), cur_y),
                            egui::vec2(inner_w, editor_h),
                        );
                        let editor_id = egui::Id::new("drx_autojb_textarea");
                        let editor_focused = ui.memory(|m| m.has_focus(editor_id));
                        let editor_bg = if disabled {
                            mix(card(), bg(), 0.35)
                        } else {
                            card()
                        };
                        p.rect_filled(editor_rect, 8.0, editor_bg);
                        p.rect_stroke(
                            editor_rect,
                            8.0,
                            Stroke::new(
                                1.0,
                                if editor_focused {
                                    mix(border(), accent(), 0.8)
                                } else {
                                    border_strong()
                                },
                            ),
                            egui::StrokeKind::Inside,
                        );
                        let text_col = if disabled { text_muted() } else { text_strong() };
                        let mut editor_changed = false;
                        let editor_inner = editor_rect.shrink(1.0);
                        ui.scope_builder(
                            egui::UiBuilder::new()
                                .max_rect(editor_inner)
                                .layout(Layout::top_down(Align::Min)),
                            |ui| {
                                ui.set_clip_rect(editor_inner.intersect(ui.clip_rect()));
                                ui.spacing_mut().item_spacing = egui::vec2(0.0, 0.0);
                                egui::ScrollArea::vertical()
                                    .id_salt("drx_autojb_editor_scroll")
                                    .max_height(editor_inner.height())
                                    .auto_shrink([false, false])
                                    .show(ui, |ui| {
                                        let te = egui::TextEdit::multiline(&mut self.auto_jb_content)
                                            .id(editor_id)
                                            .frame(egui::Frame::NONE)
                                            .font(FontId::new(12.0, FontFamily::Monospace))
                                            .text_color(text_col)
                                            .hint_text(
                                                RichText::new(
                                                    "Paste the instruction set Auto JB should use.",
                                                )
                                                .size(12.0)
                                                .color(text_faint()),
                                            )
                                            .margin(egui::Margin::same(10))
                                            .desired_width(ui.available_width())
                                            .desired_rows(18)
                                            .lock_focus(true)
                                            .interactive(!disabled);
                                        let resp = ui.add(te);
                                        editor_changed = resp.changed();
                                    });
                            },
                        );
                        if editor_changed && self.auto_jb_selected != "custom" {
                            self.auto_jb_selected = "custom".to_string();
                            self.auto_jb_confirm_delete_preset = false;
                        }
                        let count = utf16_len(&self.auto_jb_content);
                        let too_large = count > self.auto_jb_max;
                        let meta_y = editor_rect.bottom() + 8.0;
                        let kind = if self.auto_jb_custom {
                            "Custom"
                        } else {
                            "Empty (default)"
                        };
                        p.text(
                            egui::pos2(body_inner.left(), meta_y),
                            Align2::LEFT_TOP,
                            format!("{kind} · {count} characters"),
                            FontId::new(11.0, FontFamily::Proportional),
                            text_muted(),
                        );
                        if too_large {
                            p.text(
                                egui::pos2(body_inner.right(), meta_y),
                                Align2::RIGHT_TOP,
                                format!("Keep the instructions under {} characters.", self.auto_jb_max),
                                FontId::new(11.0, FontFamily::Proportional),
                                danger(),
                            );
                        }

                        // ---- Footer buttons
                        let fy = footer.top() + (footer_h - 30.0) * 0.5;
                        let save_label = if self.auto_jb_saving { "Saving..." } else { "Save" };
                        let sw = modal_button_width(ui, save_label);
                        let cw = modal_button_width(ui, "Cancel");
                        let save_rect = egui::Rect::from_min_size(
                            egui::pos2(footer.right() - 20.0 - sw, fy),
                            egui::vec2(sw, 30.0),
                        );
                        let cancel_rect = egui::Rect::from_min_size(
                            egui::pos2(save_rect.left() - 8.0 - cw, fy),
                            egui::vec2(cw, 30.0),
                        );
                        let show_delete_prompt = self.auto_jb_custom || has_selected_preset;
                        let mut left_x = footer.left() + 20.0;
                        if show_delete_prompt {
                            let dl = if self.auto_jb_confirm_delete_prompt {
                                "Confirm delete"
                            } else {
                                "Delete prompt"
                            };
                            let dw = modal_button_width(ui, dl);
                            let dr = egui::Rect::from_min_size(
                                egui::pos2(left_x, fy),
                                egui::vec2(dw, 30.0),
                            );
                            if modal_button_at(
                                ui,
                                dr,
                                dl,
                                false,
                                !disabled,
                                self.auto_jb_confirm_delete_prompt,
                            ) {
                                if self.auto_jb_confirm_delete_prompt {
                                    self.auto_jb_confirm_delete_prompt = false;
                                    action = Some(Act::Reset);
                                } else {
                                    self.auto_jb_confirm_delete_prompt = true;
                                    self.auto_jb_confirm_delete_preset = false;
                                }
                            }
                            left_x += dw + 8.0;
                        }
                        let rw = modal_button_width(ui, "Clear to empty");
                        let rr = egui::Rect::from_min_size(
                            egui::pos2(left_x, fy),
                            egui::vec2(rw, 30.0),
                        );
                        if modal_button_at(ui, rr, "Clear to empty", false, !disabled, false) {
                            action = Some(Act::Reset);
                        }
                        if modal_button_at(ui, cancel_rect, "Cancel", false, !self.auto_jb_saving, false) {
                            close = true;
                        }
                        let save_enabled =
                            !self.auto_jb_saving && !self.auto_jb_loading && !too_large;
                        if modal_button_at(ui, save_rect, save_label, true, save_enabled, false) {
                            action = Some(Act::Save { close_after: true });
                        }
                    });
            });

        // ---- Dropdown popup for the instruction set picker
        if self.auto_jb_preset_menu_open && select_rect.is_positive() {
            let mut options: Vec<(String, String)> = Vec::new();
            options.push(("default".to_string(), "Empty (default)".to_string()));
            for preset in &self.auto_jb_presets {
                options.push((preset.id.clone(), preset.name.clone()));
            }
            if self.auto_jb_selected == "custom" {
                options.push(("custom".to_string(), "Unsaved edits".to_string()));
            }
            let menu_w = select_rect.width().max(160.0);
            let mut chosen: Option<String> = None;
            let resp = egui::Area::new(egui::Id::new("drx_autojb_select_menu"))
                .order(egui::Order::Tooltip)
                .fixed_pos(egui::pos2(select_rect.left(), select_rect.bottom() + 4.0))
                .show(ctx, |ui| {
                    egui::Frame::NONE
                        .fill(card())
                        .stroke(Stroke::new(1.0, border_strong()))
                        .corner_radius(9)
                        .shadow(popover_shadow())
                        .inner_margin(egui::Margin::same(4))
                        .show(ui, |ui| {
                            ui.set_width(menu_w - 8.0);
                            ui.spacing_mut().item_spacing = egui::vec2(0.0, 1.0);
                            egui::ScrollArea::vertical()
                                .max_height(236.0)
                                .auto_shrink([false, true])
                                .show(ui, |ui| {
                                    for (id, label) in options.iter() {
                                        let (r, resp) = ui.allocate_exact_size(
                                            egui::vec2(menu_w - 8.0, 30.0),
                                            Sense::click(),
                                        );
                                        let selected = *id == self.auto_jb_selected;
                                        let hov = resp.hovered();
                                        if selected {
                                            ui.painter().rect_filled(
                                                r,
                                                6.0,
                                                mix(card(), accent(), 0.16),
                                            );
                                        } else if hov {
                                            ui.painter().rect_filled(r, 6.0, hover_overlay());
                                        }
                                        ui.painter().text(
                                            egui::pos2(r.left() + 10.0, r.center().y),
                                            Align2::LEFT_CENTER,
                                            label,
                                            FontId::new(12.3, FontFamily::Proportional),
                                            if selected {
                                                text_strong()
                                            } else {
                                                text_muted()
                                            },
                                        );
                                        if selected {
                                            ui.painter().circle_filled(
                                                egui::pos2(r.right() - 11.0, r.center().y),
                                                3.2,
                                                accent(),
                                            );
                                        }
                                        if resp
                                            .on_hover_cursor(egui::CursorIcon::PointingHand)
                                            .clicked()
                                        {
                                            chosen = Some(id.clone());
                                        }
                                    }
                                });
                        });
                });
            let popup_rect = resp.response.rect;
            if let Some(id) = chosen {
                action = Some(Act::Choose(id));
            } else {
                let pointer = ctx.input(|i| i.pointer.interact_pos());
                let clicked = ctx.input(|i| i.pointer.any_click());
                if clicked
                    && pointer.is_some_and(|p| {
                        !popup_rect.contains(p) && !select_rect.contains(p)
                    })
                {
                    self.auto_jb_preset_menu_open = false;
                }
            }
        }

        // ---- Keyboard: Escape closes the dropdown / preset-name row first,
        // then the dialog itself (unless a save is in flight).
        if self.auto_jb_preset_menu_open
            && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
        {
            self.auto_jb_preset_menu_open = false;
        } else if ctx.input(|i| i.key_pressed(egui::Key::Escape)) && !self.auto_jb_saving {
            close = true;
        }

        // ---- Apply deferred actions
        if let Some(act) = action {
            match act {
                Act::Choose(id) => self.auto_jb_choose_selection(&id),
                Act::SavePreset => self.auto_jb_save_preset(),
                Act::Reset => self.auto_jb_reset(),
                Act::Save { close_after } => self.auto_jb_save_editor(close_after),
                Act::DeletePreset => self.auto_jb_delete_selected_preset(),
            }
        } else if (close || backdrop_clicked) && !self.auto_jb_saving {
            // A click on the backdrop only dismisses an open instruction-set
            // menu first; the next backdrop click closes the dialog.
            if !(backdrop_clicked && !close && backdrop_menu_open) {
                self.close_auto_jb_modal();
            }
        }
    }

    /// "Подключить провайдера": Base URL + API key + model list → opencode.json.
    fn render_provider_modal(&mut self, ctx: &egui::Context) {
        let e = ease_out_cubic(self.provider_anim);
        let screen = ctx.content_rect();
        let w = 560.0_f32;
        let custom_list = self.provider_custom.clone();
        let has_custom = !custom_list.is_empty();
        let h = 554.0_f32 + if has_custom { 40.0 } else { 0.0 };

        // Collect the background /models probe result.
        if self.provider_fetching {
            if let Some(rx) = self.provider_fetch_rx.take() {
                match rx.try_recv() {
                    Ok(Ok(ids)) => {
                        self.provider_fetching = false;
                        self.provider_error = None;
                        self.provider_models = ids.into_iter().map(|id| (id, true)).collect();
                    }
                    Ok(Err(err)) => {
                        self.provider_fetching = false;
                        self.provider_error = Some(err);
                    }
                    Err(std::sync::mpsc::TryRecvError::Empty) => {
                        self.provider_fetch_rx = Some(rx);
                        ctx.request_repaint_after(Duration::from_millis(90));
                    }
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                        self.provider_fetching = false;
                        self.provider_error =
                            Some("Не удалось получить список моделей".to_string());
                    }
                }
            } else {
                self.provider_fetching = false;
            }
        }

        let mut close = false;
        egui::Area::new(egui::Id::new("drx_provider_backdrop"))
            .order(egui::Order::Middle)
            .fixed_pos(screen.min)
            .show(ctx, |ui| {
                let (rect, resp) = ui.allocate_exact_size(screen.size(), Sense::click());
                ui.painter()
                    .rect_filled(rect, 0.0, Color32::from_black_alpha((if is_light() { 72. } else { 116. } * e) as u8));
                if resp.clicked() && !self.provider_busy {
                    close = true;
                }
            });

        let mut do_fetch = false;
        let mut do_add = false;
        let mut remove_id: Option<String> = None;
        let manual_ids = crate::provider::parse_manual_models(&self.provider_manual);
        let mut chosen: Vec<String> = self
            .provider_models
            .iter()
            .filter(|(_, c)| *c)
            .map(|(id, _)| id.clone())
            .collect();
        for m in &manual_ids {
            if !chosen.contains(m) {
                chosen.push(m.clone());
            }
        }
        let url_norm = crate::provider::normalize_base_url(&self.provider_url);
        let url_ok = crate::provider::valid_base_url(&url_norm);
        let can_add = url_ok && !chosen.is_empty() && !self.provider_busy;
        let list_sel = self.provider_models.iter().filter(|(_, c)| *c).count();
        let list_total = self.provider_models.len();
        let mut req_focus = self.provider_focus;
        self.provider_focus = false;

        egui::Area::new(egui::Id::new("drx_provider_modal"))
            .order(egui::Order::Foreground)
            .anchor(Align2::CENTER_CENTER, [0.0, (1.0 - e) * 14.0])
            .show(ctx, |ui| {
                ui.set_opacity(e);
                egui::Frame::NONE
                    .fill(bg())
                    .stroke(Stroke::new(1.0, mix(border(), accent(), 0.18)))
                    .corner_radius(18)
                    .shadow(popover_shadow())
                    .inner_margin(egui::Margin::same(0))
                    .show(ui, |ui| {
                        let (rect, _) = ui.allocate_exact_size(egui::vec2(w, h), Sense::hover());
                        let o = rect.min;
                        let fx = o.x + 26.0;
                        let fw = w - 52.0;

                        // ---- Header
                        {
                            let p = ui.painter().clone();
                            p.text(
                                egui::pos2(fx, o.y + 22.0),
                                Align2::LEFT_TOP,
                                "Подключить провайдера",
                                font_semibold(21.0),
                                text_strong(),
                            );
                            let sub_g = p.layout(
                                "OpenAI-совместимый сервер: Base URL и API-ключ. Остальные настройки opencode.json сохраняются.".to_string(),
                                FontId::proportional(11.5),
                                text_muted(),
                                fw,
                            );
                            p.galley(egui::pos2(fx, o.y + 53.0), sub_g, text_muted());
                            let xr = egui::Rect::from_min_size(
                                egui::pos2(o.x + w - 26.0 - 30.0, o.y + 16.0),
                                egui::vec2(30.0, 30.0),
                            );
                            let xresp =
                                ui.interact(xr, ui.id().with("provider_close"), Sense::click());
                            if xresp.hovered() {
                                p.rect_filled(xr, 8.0, hover_overlay());
                            }
                            paint_icon(
                                &p,
                                xr.center(),
                                Icon::Close,
                                if xresp.hovered() {
                                    text_strong()
                                } else {
                                    text_muted()
                                },
                            );
                            if xresp
                                .on_hover_cursor(egui::CursorIcon::PointingHand)
                                .on_hover_text("Закрыть")
                                .clicked()
                                && !self.provider_busy
                            {
                                close = true;
                            }
                        }

                        // ---- Fields: name, base URL, API key
                        let _ = Self::provider_field(
                            ui,
                            fx,
                            o.y + 88.0,
                            fw,
                            "Название",
                            "Например, My Server",
                            &mut self.provider_name,
                            false,
                            "drx_prov_name",
                            0.0,
                            req_focus,
                        );
                        req_focus = false;
                        let _ = Self::provider_field(
                            ui,
                            fx,
                            o.y + 142.0,
                            fw,
                            "Base URL",
                            "https://api.example.com/v1",
                            &mut self.provider_url,
                            false,
                            "drx_prov_url",
                            0.0,
                            false,
                        );
                        let (_, key_rect) = Self::provider_field(
                            ui,
                            fx,
                            o.y + 196.0,
                            fw,
                            "API key",
                            "sk-…  (необязательно для локального сервера)",
                            &mut self.provider_key,
                            !self.provider_show_key,
                            "drx_prov_key",
                            42.0,
                            false,
                        );
                        let eye_rect = egui::Rect::from_center_size(
                            egui::pos2(key_rect.right() - 20.0, key_rect.center().y),
                            egui::vec2(30.0, 30.0),
                        );
                        let eye_resp =
                            ui.interact(eye_rect, ui.id().with("drx_prov_eye"), Sense::click());
                        let p = ui.painter().clone();
                        if eye_resp.hovered() {
                            p.rect_filled(eye_rect, 7.0, hover_overlay());
                        }
                        paint_icon(
                            &p,
                            eye_rect.center(),
                            if self.provider_show_key {
                                Icon::EyeOff
                            } else {
                                Icon::Eye
                            },
                            if eye_resp.hovered() {
                                text_strong()
                            } else {
                                text_muted()
                            },
                        );
                        if eye_resp
                            .on_hover_cursor(egui::CursorIcon::PointingHand)
                            .on_hover_text(if self.provider_show_key {
                                "Скрыть ключ"
                            } else {
                                "Показать ключ"
                            })
                            .clicked()
                        {
                            self.provider_show_key = !self.provider_show_key;
                        }

                        // ---- Already connected custom providers (click twice to remove)
                        let mut y_models = 258.0_f32;
                        if has_custom {
                            let mut cx = fx;
                            for cp in &custom_list {
                                let confirming = self
                                    .provider_confirm_remove
                                    .as_deref()
                                    .map(|id| id == cp.id)
                                    .unwrap_or(false);
                                let label = if confirming {
                                    format!("Удалить «{}»?", cp.name)
                                } else {
                                    cp.name.clone()
                                };
                                let g = ui.painter().layout_no_wrap(
                                    label,
                                    FontId::new(11.5, FontFamily::Proportional),
                                    text_muted(),
                                );
                                let cw = g.size().x + 48.0;
                                if cx + cw > fx + fw + 0.5 {
                                    break;
                                }
                                let cr = egui::Rect::from_min_size(
                                    egui::pos2(cx, o.y + 256.0),
                                    egui::vec2(cw, 28.0),
                                );
                                let resp = ui.interact(
                                    cr,
                                    ui.id().with(("drx_prov_cust", cp.id.as_str())),
                                    Sense::click(),
                                );
                                let resp = resp
                                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                                    .on_hover_text(format!(
                                        "{} — нажмите, чтобы удалить",
                                        cp.base_url
                                    ));
                                let p = ui.painter().clone();
                                let hov = resp.hovered() && !self.provider_busy;
                                p.rect_filled(
                                    cr,
                                    14.0,
                                    if hov {
                                        mix(card2(), danger(), 0.14)
                                    } else {
                                        card2()
                                    },
                                );
                                p.rect_stroke(
                                    cr,
                                    14.0,
                                    Stroke::new(
                                        1.0,
                                        if confirming {
                                            mix(border(), danger(), 0.7)
                                        } else if hov {
                                            mix(border(), danger(), 0.45)
                                        } else {
                                            border()
                                        },
                                    ),
                                    egui::StrokeKind::Inside,
                                );
                                p.galley(
                                    egui::pos2(
                                        cr.left() + 12.0,
                                        cr.center().y - g.size().y * 0.5,
                                    ),
                                    g,
                                    if confirming || hov { danger() } else { text_muted() },
                                );
                                paint_icon(
                                    &p,
                                    egui::pos2(cr.right() - 15.0, cr.center().y),
                                    Icon::Close,
                                    if confirming || hov { danger() } else { text_faint() },
                                );
                                if resp.clicked() && !self.provider_busy {
                                    if confirming {
                                        remove_id = Some(cp.id.clone());
                                        self.provider_confirm_remove = None;
                                    } else {
                                        self.provider_confirm_remove = Some(cp.id.clone());
                                    }
                                }
                                cx += cw + 8.0;
                            }
                            y_models = 298.0;
                        }

                        // ---- Models header + "fetch from /models"
                        let mh_y = o.y + y_models;
                        {
                            let p = ui.painter().clone();
                            p.text(
                                egui::pos2(fx, mh_y + 14.0),
                                Align2::LEFT_CENTER,
                                if list_total == 0 {
                                    "Модели".to_string()
                                } else {
                                    format!("Модели · выбрано {list_sel} из {list_total}")
                                },
                                font_semibold(11.5),
                                text_muted(),
                            );
                        }
                        let fetch_label = if self.provider_fetching {
                            "Загружаю…"
                        } else {
                            "Загрузить модели"
                        };
                        let fetch_enabled = url_ok && !self.provider_fetching && !self.provider_busy;
                        let btn_rect = egui::Rect::from_min_size(
                            egui::pos2(fx + fw - 190.0, mh_y - 1.0),
                            egui::vec2(190.0, 30.0),
                        );
                        ui.scope_builder(
                            egui::UiBuilder::new()
                                .max_rect(btn_rect)
                                .layout(Layout::right_to_left(Align::Center)),
                            |ui| {
                                if soft_button(ui, fetch_label, false, fetch_enabled) {
                                    do_fetch = true;
                                }
                            },
                        );

                        // ---- Model checklist
                        let list_rect = egui::Rect::from_min_size(
                            egui::pos2(fx, mh_y + 34.0),
                            egui::vec2(fw, 128.0),
                        );
                        {
                            let p = ui.painter().clone();
                            p.rect_filled(list_rect, 10.0, card());
                            p.rect_stroke(
                                list_rect,
                                10.0,
                                Stroke::new(1.0, border()),
                                egui::StrokeKind::Inside,
                            );
                            if list_total == 0 {
                                p.text(
                                    list_rect.center(),
                                    Align2::CENTER_CENTER,
                                    if self.provider_fetching {
                                        "Запрашиваю список моделей у сервера…"
                                    } else {
                                        "Загрузите модели с сервера или впишите их id вручную"
                                    },
                                    FontId::proportional(12.0),
                                    text_faint(),
                                );
                            }
                        }
                        if list_total > 0 {
                            ui.scope_builder(
                                egui::UiBuilder::new()
                                    .max_rect(list_rect.shrink(4.0))
                                    .layout(Layout::top_down(Align::Min)),
                                |ui| {
                                    egui::ScrollArea::vertical()
                                        .id_salt("drx_prov_models_scroll")
                                        .auto_shrink([false, false])
                                        .show(ui, |ui| {
                                            ui.spacing_mut().item_spacing = egui::vec2(0.0, 0.0);
                                            for (i, (id, checked)) in
                                                self.provider_models.iter_mut().enumerate()
                                            {
                                                let (row, resp) = ui.allocate_exact_size(
                                                    egui::vec2(ui.available_width(), 28.0),
                                                    Sense::click(),
                                                );
                                                let rp = ui.painter().clone();
                                                if resp.hovered() {
                                                    rp.rect_filled(
                                                        row.shrink2(egui::vec2(2.0, 1.0)),
                                                        6.0,
                                                        hover_overlay(),
                                                    );
                                                }
                                                let cb = egui::Rect::from_center_size(
                                                    egui::pos2(row.left() + 16.0, row.center().y),
                                                    egui::vec2(15.0, 15.0),
                                                );
                                                if *checked {
                                                    rp.rect_filled(cb, 4.0, accent());
                                                    paint_check(&rp, cb.center(), on_accent());
                                                } else {
                                                    rp.rect_filled(cb, 4.0, bg());
                                                    rp.rect_stroke(
                                                        cb,
                                                        4.0,
                                                        Stroke::new(1.0, border_strong()),
                                                        egui::StrokeKind::Inside,
                                                    );
                                                }
                                                rp.text(
                                                    egui::pos2(row.left() + 32.0, row.center().y),
                                                    Align2::LEFT_CENTER,
                                                    id.as_str(),
                                                    FontId::new(12.3, FontFamily::Proportional),
                                                    if *checked {
                                                        text_strong()
                                                    } else {
                                                        text_muted()
                                                    },
                                                );
                                                let resp = resp.on_hover_cursor(
                                                    egui::CursorIcon::PointingHand,
                                                );
                                                if resp.clicked() {
                                                    *checked = !*checked;
                                                }
                                                let _ = i;
                                            }
                                        });
                                },
                            );
                        }

                        // ---- Manual model ids
                        let man_y = mh_y + 34.0 + 128.0 + 10.0;
                        let _ = Self::provider_field(
                            ui,
                            fx,
                            man_y,
                            fw,
                            "ID моделей вручную",
                            "Через запятую: gpt-4o, llama-3.1-70b, qwen2.5-coder",
                            &mut self.provider_manual,
                            false,
                            "drx_prov_manual",
                            0.0,
                            false,
                        );

                        // ---- Footer: error / hint + actions
                        let fy = o.y + h - 58.0;
                        {
                            let p = ui.painter().clone();
                            p.line_segment(
                                [
                                    egui::pos2(o.x + 1.0, fy),
                                    egui::pos2(o.x + w - 1.0, fy),
                                ],
                                Stroke::new(1.0, border()),
                            );
                            if let Some(err) = &self.provider_error {
                                let short: String = err.chars().take(180).collect();
                                let g = p.layout(
                                    short,
                                    FontId::proportional(11.5),
                                    error_red(),
                                    (fw - 230.0).max(140.0),
                                );
                                let gy = fy + 29.0 - g.size().y * 0.5;
                                p.galley(egui::pos2(fx, gy), g, error_red());
                            }

                        }
                        let btn_area = egui::Rect::from_min_size(
                            egui::pos2(o.x + w - 26.0 - 260.0, fy + 13.0),
                            egui::vec2(260.0, 32.0),
                        );
                        ui.scope_builder(
                            egui::UiBuilder::new()
                                .max_rect(btn_area)
                                .layout(Layout::right_to_left(Align::Center)),
                            |ui| {
                                ui.spacing_mut().item_spacing.x = 8.0;
                                let add_label = if self.provider_busy {
                                    "Подключаю…"
                                } else {
                                    "Подключить"
                                };
                                if soft_button(ui, add_label, true, can_add) {
                                    do_add = true;
                                }
                                if soft_button(ui, "Отмена", false, !self.provider_busy) {
                                    close = true;
                                }
                            },
                        );
                    });
            });

        if do_fetch {
            if !url_ok {
                self.provider_error =
                    Some("Укажите Base URL, начинающийся с http:// или https://".to_string());
                self.play_sfx(crate::sound::Sfx::Error);
            } else {
                self.provider_error = None;
                self.provider_models.clear();
                self.provider_fetching = true;
                let key = self.provider_key.trim().to_string();
                let url = url_norm.clone();
                let (tx, rx) = std::sync::mpsc::channel();
                self.provider_fetch_rx = Some(rx);
                std::thread::spawn(move || {
                    let res = crate::provider::fetch_models(&url, &key);
                    let _ = tx.send(res);
                });
                self.play_sfx(crate::sound::Sfx::Click);
                ctx.request_repaint();
            }
        }
        if do_add && can_add {
            self.provider_busy = true;
            self.provider_pending_add = true;
            self.provider_error = None;
            self.provider_confirm_remove = None;
            self.play_sfx(crate::sound::Sfx::Send);
            self.send(Cmd::AddProvider {
                name: self.provider_name.trim().to_string(),
                base_url: url_norm.clone(),
                api_key: self.provider_key.trim().to_string(),
                models: chosen.clone(),
            });
        }
        if let Some(id) = remove_id {
            self.provider_busy = true;
            self.provider_pending_add = false;
            self.provider_error = None;
            self.send(Cmd::RemoveProvider { id });
        }
        if close || (ctx.input(|i| i.key_pressed(egui::Key::Escape)) && !self.provider_busy) {
            self.provider_open = false;
            self.provider_fetching = false;
            self.provider_fetch_rx = None;
            self.provider_busy = false;
            self.play_sfx(crate::sound::Sfx::Close);
        }
    }

    fn render_model_picker(&mut self, ctx: &egui::Context) {
        let screen = ctx.content_rect();
        let modal_w = 640.0_f32.min(screen.width() - 48.);
        // Fit the dialog to its content (capped at 584): short lists no longer
        // leave a tall empty slab under the last row.
        let modal_h = {
            let entries = build_picker_entries(
                &self.models,
                &self.model_query,
                &self.model_favorites,
                &self.model_recent,
            );
            if entries.is_empty() {
                240.0_f32
            } else {
                let mut content_h = 0.0_f32;
                for e in &entries {
                    match e {
                        PickerEntry::Header(_) => content_h += 38.5,
                        PickerEntry::Row { .. } => content_h += 38.0,
                    }
                }
                (content_h + 72.).clamp(220., (screen.height() - 80.).clamp(220., 568.))
            }
        };
        let modal_x = (screen.center().x - modal_w * 0.5).max(8.0);
        let pick_e = ease_out_cubic(self.picker_anim);
        let modal_y = ((screen.height() - modal_h) * 0.42).clamp(16., 96.) + (1.0 - pick_e) * 5.;
        let modal_rect = egui::Rect::from_min_size(egui::pos2(modal_x, modal_y), egui::vec2(modal_w, modal_h));

        let col_bg = bg();
        let col_border = border();
        let col_sep = border();
        let col_active = tab_active_bg();
        let col_text = text_strong();
        let col_muted = text_muted();
        let col_icon = text_muted();
        let col_faint = text_faint();
        // The opening click must not hit a row or the backdrop.
        let armed = !self.model_just_opened;
        self.model_just_opened = false;

        // ---- Backdrop
        let mut dismiss = false;
        egui::Area::new(egui::Id::new("drx_picker_backdrop"))
            .order(egui::Order::Middle)
            .fixed_pos(screen.min)
            .show(ctx, |ui| {
                let (rect, resp) = ui.allocate_exact_size(screen.size(), Sense::click());
                ui.painter().rect_filled(
                    rect,
                    0.0,
                    Color32::from_black_alpha((if is_light() { 72. } else { 116. } * pick_e) as u8),
                );
                if armed && resp.clicked() {
                    dismiss = true;
                }
            });
        if dismiss {
            self.close_model_picker();
            return;
        }

        let mut after_select: Option<(usize, Option<Option<String>>)> = None;
        let mut after_close = false;
        let mut after_toggle_fav: Option<String> = None;
        let mut flyout_target: Option<(egui::Rect, usize)> = None;

        let mut open_provider = false;

        egui::Area::new(egui::Id::new("drx_picker_modal"))
            .order(egui::Order::Foreground)
            .fixed_pos(modal_rect.min)
            .show(ctx, |ui| {
                ui.set_opacity(pick_e);
                egui::Frame::NONE
                    .fill(col_bg)
                    .stroke(Stroke::new(1.0, col_border))
                    .corner_radius(16.0)
                    .shadow(popover_shadow())
                    .inner_margin(egui::Margin::ZERO)
                    .show(ui, |ui| {
                        ui.set_min_size(egui::vec2(modal_w - 2.0, modal_h - 2.0));
                        ui.set_max_size(egui::vec2(modal_w - 2.0, modal_h - 2.0));
                        let base = ui.cursor().min;
                        let at = |x: f32, y: f32| egui::pos2(base.x + x, base.y + y);

                        // ---- Keyboard events (consumed before the search field
                        // so arrows/enter/esc drive the picker, not the caret).
                        let (k_down, k_up, k_left, k_right, k_enter, k_esc, k_ctrl_f) = ui.input_mut(|i| {
                            (
                                i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown),
                                i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp),
                                i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowLeft),
                                i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowRight),
                                i.consume_key(egui::Modifiers::NONE, egui::Key::Enter),
                                i.consume_key(egui::Modifiers::NONE, egui::Key::Escape),
                                i.consume_key(egui::Modifiers::COMMAND, egui::Key::F),
                            )
                        });

                        // ---- Header: search icon, input, "+" and close
                        let header_cy = 26.0_f32;
                        paint_icon(ui.painter(), at(24.0, header_cy), Icon::Search, col_icon);
                        let search_rect = egui::Rect::from_min_max(at(44., 8.), at(modal_w - 92., 44.));
                        let te = egui::TextEdit::singleline(&mut self.model_query)
                            .id(egui::Id::new("drx_picker_search"))
                            .frame(egui::Frame::NONE)
                            .hint_text(egui::RichText::new("Поиск моделей").size(14.5).color(col_faint))
                            .font(egui::FontId::new(14.5, egui::FontFamily::Proportional))
                            .text_color(col_text)
                            .desired_width(f32::INFINITY)
                            .margin(egui::Margin::ZERO)
                            .vertical_align(egui::Align::Center);
                        let te_resp = ui.put(search_rect, te);
                        if self.model_focus_search {
                            te_resp.request_focus();
                            self.model_focus_search = false;
                        }
                        let query_changed = te_resp.changed();

                        let plus_rect =
                            egui::Rect::from_center_size(at(modal_w - 64., header_cy), egui::vec2(32.0, 32.0));
                        let close_rect =
                            egui::Rect::from_center_size(at(modal_w - 28., header_cy), egui::vec2(32.0, 32.0));
                        let plus_resp = ui.interact(plus_rect, ui.id().with("drx_picker_plus"), Sense::click());
                        let close_resp =
                            ui.interact(close_rect, ui.id().with("drx_picker_close"), Sense::click());
                        {
                            let p = ui.painter();
                            if plus_resp.hovered() || plus_resp.has_focus() {
                                p.rect_filled(plus_rect, 6.0, col_active);
                            }
                            if close_resp.hovered() || close_resp.has_focus() {
                                p.rect_filled(close_rect, 6.0, col_active);
                            }
                            paint_icon(p, plus_rect.center(), Icon::Plus, accent());
                            paint_icon(p, close_rect.center(), Icon::Close, col_icon);
                            p.line_segment(
                                [at(-1.0, 52.5), at(modal_w - 1.0, 52.5)],
                                Stroke::new(1.0, col_sep),
                            );
                        }
                        if armed
                            && plus_resp
                                .on_hover_cursor(egui::CursorIcon::PointingHand)
                                .on_hover_text("Подключить провайдера")
                                .clicked()
                        {
                            open_provider = true;
                        }
                        if armed
                            && close_resp
                                .on_hover_cursor(egui::CursorIcon::PointingHand)
                                .on_hover_text("Закрыть")
                                .clicked()
                        {
                            self.close_model_picker();
                        }

                        // ---- Build the visible list
                        let entries = build_picker_entries(
                            &self.models,
                            &self.model_query,
                            &self.model_favorites,
                            &self.model_recent,
                        );
                        let row_keys: Vec<String> = entries
                            .iter()
                            .filter_map(|e| match e {
                                PickerEntry::Row { idx, .. } => Some(model_key(&self.models[*idx])),
                                _ => None,
                            })
                            .collect();
                        if query_changed || (!row_keys.is_empty() && !row_keys.contains(&self.model_active)) {
                            self.model_active = row_keys.first().cloned().unwrap_or_default();
                            self.model_flyout = false;
                            self.model_flyout_idx = 0;
                            self.model_scroll_to = None;
                        }
                        let active_model_idx: Option<usize> = entries.iter().find_map(|e| match e {
                            PickerEntry::Row { idx, .. }
                                if model_key(&self.models[*idx]) == self.model_active =>
                            {
                                Some(*idx)
                            }
                            _ => None,
                        });

                        // ---- Keyboard actions
                        if k_esc {
                            if self.model_flyout {
                                self.model_flyout = false;
                            } else {
                                after_close = true;
                            }
                        }
                        if k_ctrl_f {
                            if let Some(idx) = active_model_idx {
                                after_toggle_fav = Some(model_key(&self.models[idx]));
                            }
                        }
                        if self.model_flyout {
                            if let Some(idx) = active_model_idx {
                                let nvar = self.models[idx].variants.len() + 1;
                                let total = nvar + 1;
                                if self.model_flyout_idx >= total {
                                    self.model_flyout_idx = 0;
                                }
                                if k_down {
                                    self.model_flyout_idx = (self.model_flyout_idx + 1) % total;
                                }
                                if k_up {
                                    self.model_flyout_idx = (self.model_flyout_idx + total - 1) % total;
                                }
                                if k_left {
                                    self.model_flyout = false;
                                }
                                if k_enter && !after_close {
                                    if self.model_flyout_idx < nvar {
                                        let var = if self.model_flyout_idx == 0 {
                                            None
                                        } else {
                                            Some(self.models[idx].variants[self.model_flyout_idx - 1].clone())
                                        };
                                        after_select = Some((idx, Some(var)));
                                        after_close = true;
                                    } else {
                                        after_toggle_fav = Some(model_key(&self.models[idx]));
                                    }
                                }
                            } else {
                                self.model_flyout = false;
                            }
                        } else if !row_keys.is_empty() && !after_close {
                            let cur = row_keys.iter().position(|k| *k == self.model_active).unwrap_or(0);
                            if k_down || k_up {
                                let n = row_keys.len();
                                let next = if k_down { (cur + 1) % n } else { (cur + n - 1) % n };
                                self.model_active = row_keys[next].clone();
                                self.model_flyout = false;
                                self.model_scroll_to = Some(self.model_active.clone());
                            } else if k_right {
                                if let Some(idx) = active_model_idx {
                                    self.model_flyout = true;
                                    self.model_flyout_idx = 0;
                                    if idx == self.model_idx {
                                        if let Some(v) = self.current_variant() {
                                            if let Some(pos) =
                                                self.models[idx].variants.iter().position(|x| *x == v)
                                            {
                                                self.model_flyout_idx = pos + 1;
                                            }
                                        }
                                    }
                                }
                            } else if k_enter {
                                if let Some(idx) = active_model_idx {
                                    after_select = Some((idx, None));
                                    after_close = true;
                                }
                            }
                        }

                        // ---- List (scrollable)
                        let list_rect =
                            egui::Rect::from_min_max(at(0.0, 53.5), at(modal_w - 2.0, modal_h - 2.0));
                        let mut hovered_key: Option<String> = None;
                        let mut clicked_select: Option<usize> = None;
                        let mut clicked_variant: Option<usize> = None;

                        ui.scope_builder(
                            egui::UiBuilder::new()
                                .max_rect(list_rect)
                                .layout(Layout::top_down(Align::Min)),
                            |ui| {
                                ui.set_clip_rect(list_rect.intersect(ui.clip_rect()));
                                ui.style_mut().spacing.scroll.floating = true;
                                ui.style_mut().spacing.scroll.bar_width = 5.0;
                                ui.style_mut().spacing.scroll.bar_inner_margin = 3.0;
                                ui.style_mut().spacing.scroll.bar_outer_margin = 3.0;
                                ui.visuals_mut().widgets.inactive.bg_fill = col_active;
                                ui.visuals_mut().widgets.hovered.bg_fill = mix(col_active, col_text, 0.14);
                                ui.visuals_mut().widgets.active.bg_fill = mix(col_active, col_text, 0.24);
                                egui::ScrollArea::vertical()
                                    .id_salt("drx_picker_scroll")
                                    .auto_shrink([false, false])
                                    .scroll_bar_visibility(
                                        egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded,
                                    )
                                    .show(ui, |ui| {
                                        ui.set_width(modal_w - 2.0);
                                        ui.spacing_mut().item_spacing = egui::vec2(0.0, 0.0);
                                        if entries.is_empty() {
                                            let msg = if self.models.is_empty() {
                                                "Загрузка…"
                                            } else if self.model_query.trim().is_empty() {
                                                "Моделей пока нет"
                                            } else {
                                                "Совпадений нет"
                                            };
                                            ui.add_space(72.0);
                                            let g = ui.painter().layout_no_wrap(
                                                msg.to_string(),
                                                FontId::new(13.0, FontFamily::Proportional),
                                                col_muted,
                                            );
                                            let w = ui.available_width();
                                            ui.painter().galley(
                                                egui::pos2(
                                                    ui.min_rect().left() + (w - g.size().x) * 0.5,
                                                    ui.min_rect().top(),
                                                ),
                                                g,
                                                col_muted,
                                            );
                                            return;
                                        }
                                        let mut first_section = true;
                                        for entry in &entries {
                                            match entry {
                                                PickerEntry::Header(title) => {
                                                    ui.add_space(if first_section { 7.5 } else { 8.0 });
                                                    let (rect, _) = ui.allocate_exact_size(
                                                        egui::vec2(ui.available_width(), 24.0),
                                                        Sense::hover(),
                                                    );
                                                    let p = ui.painter();
                                                    let g = p.layout_no_wrap(
                                                        title.clone(),
                                                        FontId::new(12.0, FontFamily::Proportional),
                                                        col_muted,
                                                    );
                                                    p.galley(
                                                        egui::pos2(
                                                            rect.left() + 36.7,
                                                            rect.center().y - g.size().y * 0.5,
                                                        ),
                                                        g,
                                                        col_muted,
                                                    );
                                                    ui.add_space(7.0);
                                                    first_section = false;
                                                }
                                                PickerEntry::Row { idx, show_provider } => {
                                                    let m = &self.models[*idx];
                                                    let key = model_key(m);
                                                    let (full_rect, _) = ui.allocate_exact_size(
                                                        egui::vec2(ui.available_width(), 36.0),
                                                        Sense::hover(),
                                                    );
                                                    let row_rect = egui::Rect::from_min_size(
                                                        egui::pos2(full_rect.left() + 6.0, full_rect.top()),
                                                        egui::vec2(full_rect.width() - 12.0, 36.0),
                                                    );
                                                    let is_active = key == self.model_active;
                                                    let is_current = *idx == self.model_idx;
                                                    let resp = ui.interact(
                                                        row_rect,
                                                        ui.id().with(("drx_picker_row", *idx)),
                                                        Sense::click(),
                                                    );
                                                    let cy = row_rect.center().y;
                                                    let p = ui.painter().clone();
                                                    if is_active {
                                                        p.rect_filled(row_rect, 6.0, col_active);
                                                        ui.ctx().data_mut(|d| {
                                                            d.insert_temp(
                                                                egui::Id::new("drx_picker_active_row_rect"),
                                                                row_rect,
                                                            );
                                                            d.insert_temp(
                                                                egui::Id::new("drx_picker_active_row_key"),
                                                                key.clone(),
                                                            );
                                                        });
                                                    }
                                                    if is_current {
                                                        paint_check(
                                                            &p,
                                                            egui::pos2(row_rect.left() + 16.0, cy),
                                                            col_text,
                                                        );
                                                    }
                                                    let variant = if is_current {
                                                        self.current_variant()
                                                            .map(|v| capitalize(&v))
                                                            .unwrap_or_else(|| "Стандарт".into())
                                                    } else {
                                                        "Стандарт".into()
                                                    };
                                                    let show_variant = is_active;
                                                    let variant_hit = egui::Rect::from_min_max(
                                                        row_rect.right_top() - egui::vec2(122., 0.),
                                                        row_rect.max,
                                                    );
                                                    let mut right = row_rect.right() - 12.;
                                                    if show_variant {
                                                        let label = variant_hit.shrink2(egui::vec2(8., 0.));
                                                        let label_text = if m.variants.is_empty() {
                                                            "Избранное".into()
                                                        } else {
                                                            variant
                                                        };
                                                        let mut job = egui::text::LayoutJob::simple_singleline(
                                                            label_text,
                                                            FontId::proportional(12.),
                                                            col_muted,
                                                        );
                                                        job.wrap =
                                                            egui::text::TextWrapping::truncate_at_width(88.);
                                                        let g = p.layout_job(job);
                                                        let x = label.right() - 18. - g.size().x;
                                                        p.galley(
                                                            egui::pos2(x, cy - g.size().y * 0.5),
                                                            g,
                                                            col_muted,
                                                        );
                                                        paint_chevron_right(
                                                            &p,
                                                            egui::pos2(label.right() - 5., cy),
                                                            col_muted,
                                                        );
                                                        right = x - 20.;
                                                    }
                                                    if m.free && !m.name.to_lowercase().ends_with(" free") {
                                                        let tag = p.text(
                                                            egui::pos2(right, cy),
                                                            Align2::RIGHT_CENTER,
                                                            "Бесплатно",
                                                            FontId::proportional(11.5),
                                                            col_faint,
                                                        );
                                                        right = tag.left() - 16.;
                                                    }
                                                    let mut label = row_rect;
                                                    label.min.x += 32.;
                                                    label.max.x = right;
                                                    if *show_provider {
                                                        let mut provider = label;
                                                        provider.min.x = right - 120.;
                                                        workspace::line(
                                                            &p,
                                                            provider,
                                                            &m.provider_name,
                                                            FontId::proportional(12.),
                                                            col_faint,
                                                        );
                                                        label.max.x = provider.left() - 12.;
                                                    }
                                                    workspace::line(
                                                        &p,
                                                        label,
                                                        &m.name,
                                                        FontId::proportional(13.),
                                                        col_text,
                                                    );
                                                    let tooltip = format!(
                                                        "{} · {}{}",
                                                        m.provider_name,
                                                        m.name,
                                                        if m.latest { " · Новая" } else { "" }
                                                    );
                                                    let resp = resp
                                                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                                                        .on_hover_text(tooltip);
                                                    if armed && resp.hovered() {
                                                        hovered_key = Some(key.clone());
                                                    }
                                                    if armed && resp.clicked() {
                                                        let pos = ctx.input(|i| i.pointer.interact_pos());
                                                        let in_variant = show_variant
                                                            && pos
                                                                .map(|pt| variant_hit.contains(pt))
                                                                .unwrap_or(false);
                                                        if in_variant {
                                                            clicked_variant = Some(*idx);
                                                        } else {
                                                            clicked_select = Some(*idx);
                                                        }
                                                    }
                                                    if self.model_scroll_to.as_deref() == Some(key.as_str()) {
                                                        ui.scroll_to_rect(row_rect, None);
                                                        self.model_scroll_to = None;
                                                    }
                                                    ui.add_space(2.0);
                                                }
                                            }
                                        }
                                        ui.add_space(10.0);
                                    });
                            },
                        );

                        // ---- Apply mouse interaction
                        if let Some(hk) = hovered_key {
                            if hk != self.model_active {
                                self.model_active = hk;
                                self.model_flyout = false;
                                self.model_flyout_idx = 0;
                            }
                        }
                        if let Some(idx) = clicked_variant {
                            if self.model_flyout {
                                self.model_flyout = false;
                            } else {
                                self.model_flyout = true;
                                self.model_flyout_idx = 0;
                                if idx == self.model_idx {
                                    if let Some(v) = self.current_variant() {
                                        if let Some(pos) =
                                            self.models[idx].variants.iter().position(|x| *x == v)
                                        {
                                            self.model_flyout_idx = pos + 1;
                                        }
                                    }
                                }
                            }
                        } else if let Some(idx) = clicked_select {
                            after_select = Some((idx, None));
                            after_close = true;
                        }

                        // Flyout anchor: the active row's rect (stored while the
                        // row was painted above; only valid when visible).
                        if self.model_flyout && after_select.is_none() && !after_close {
                            if let Some(idx) = active_model_idx {
                                if let Some(r) = ctx.data(|d| {
                                    d.get_temp::<egui::Rect>(egui::Id::new("drx_picker_active_row_rect"))
                                }) {
                                    let row_is_active = ctx
                                        .data(|d| {
                                            d.get_temp::<String>(egui::Id::new("drx_picker_active_row_key"))
                                        })
                                        .map(|k| k == self.model_active)
                                        .unwrap_or(false);
                                    if row_is_active {
                                        flyout_target = Some((r, idx));
                                    }
                                }
                            }
                        }
                    });
            });

        // Store the active row rect each frame from the row painter pass.
        // (Computed inside the loop above through `ctx.data`.)

        if open_provider {
            self.open_provider_dialog();
            return;
        }

        if let Some(k) = after_toggle_fav {
            self.toggle_model_favorite(&k);
        }
        if let Some((idx, variant)) = after_select {
            self.select_model_at(idx, variant);
            self.close_model_picker();
            return;
        }
        if after_close {
            self.close_model_picker();
            return;
        }
        if !self.model_menu_open {
            return;
        }

        // ---- Variant flyout (separate layer so it is never clipped)
        if let Some((row_rect, idx)) = flyout_target {
            let m_variants = self.models[idx].variants.clone();
            let nvar = m_variants.len() + 1; // Default + variants
            let total = nvar + 1; // + Favorite
            if self.model_flyout_idx >= total {
                self.model_flyout_idx = 0;
            }
            let item_h = 30.0_f32;
            let pad = 5.0_f32;
            let div_h = 9.0_f32;
            let fw = 236.0_f32;
            let fh = pad * 2.0 + item_h * total as f32 + div_h;
            let mut fx = row_rect.right() + 6.0;
            if fx + fw > screen.right() - 8.0 {
                fx = screen.right() - fw - 12.;
            }
            let fy = (row_rect.top() - 2.0).clamp(
                modal_rect.top() + 6.0,
                (modal_rect.bottom() - 6.0 - fh).max(modal_rect.top() + 6.0),
            );
            let cur_variant = if idx == self.model_idx {
                self.current_variant()
            } else {
                None
            };
            let fav_key = model_key(&self.models[idx]);
            let is_fav = self.model_favorites.iter().any(|k| *k == fav_key);
            let mut pick_variant: Option<Option<String>> = None;
            let mut toggle_fav = false;
            let mut hover_idx: Option<usize> = None;
            egui::Area::new(egui::Id::new("drx_picker_flyout"))
                .order(egui::Order::Foreground)
                .fixed_pos(egui::pos2(fx, fy))
                .show(ctx, |ui| {
                    egui::Frame::NONE
                        .fill(card())
                        .stroke(Stroke::new(1.0, col_sep))
                        .corner_radius(8.0)
                        .shadow(egui::epaint::Shadow {
                            offset: [0, 10],
                            blur: 28,
                            spread: 0,
                            color: Color32::from_black_alpha(120),
                        })
                        .inner_margin(egui::Margin::same(5))
                        .show(ui, |ui| {
                            ui.set_width(fw - 12.0);
                            ui.spacing_mut().item_spacing = egui::vec2(0.0, 0.0);
                            for vi in 0..nvar {
                                let label = if vi == 0 {
                                    "Стандарт".to_string()
                                } else {
                                    capitalize(&m_variants[vi - 1])
                                };
                                let selected = match &cur_variant {
                                    None => vi == 0,
                                    Some(v) => vi > 0 && m_variants[vi - 1] == *v,
                                };
                                let (r, resp) = ui.allocate_exact_size(
                                    egui::vec2(ui.available_width(), item_h),
                                    Sense::click(),
                                );
                                if resp.hovered() {
                                    hover_idx = Some(vi);
                                }
                                let p = ui.painter();
                                if self.model_flyout_idx == vi {
                                    p.rect_filled(r, 5.0, col_active);
                                }
                                let g = p.layout_no_wrap(
                                    label,
                                    FontId::new(13.0, FontFamily::Proportional),
                                    col_text,
                                );
                                p.galley(
                                    egui::pos2(r.left() + 8.0, r.center().y - g.size().y * 0.5),
                                    g,
                                    col_text,
                                );
                                if selected {
                                    paint_check(p, egui::pos2(r.right() - 13.0, r.center().y), col_text);
                                }
                                if resp.clicked() {
                                    pick_variant = Some(if vi == 0 {
                                        None
                                    } else {
                                        Some(m_variants[vi - 1].clone())
                                    });
                                }
                            }
                            let (dr, _) =
                                ui.allocate_exact_size(egui::vec2(ui.available_width(), div_h), Sense::hover());
                            ui.painter().line_segment(
                                [
                                    egui::pos2(dr.left(), dr.center().y),
                                    egui::pos2(dr.right(), dr.center().y),
                                ],
                                Stroke::new(1.0, col_sep),
                            );
                            let (r, resp) = ui
                                .allocate_exact_size(egui::vec2(ui.available_width(), item_h), Sense::click());
                            if resp.hovered() {
                                hover_idx = Some(nvar);
                            }
                            let p = ui.painter();
                            if self.model_flyout_idx == nvar {
                                p.rect_filled(r, 5.0, col_active);
                            }
                            let label = if is_fav {
                                "Убрать из избранного"
                            } else {
                                "В избранное"
                            };
                            let g = p.layout_no_wrap(
                                label.to_string(),
                                FontId::new(13.0, FontFamily::Proportional),
                                col_text,
                            );
                            p.galley(
                                egui::pos2(r.left() + 8.0, r.center().y - g.size().y * 0.5),
                                g,
                                col_text,
                            );
                            let kg = p.layout_no_wrap(
                                "Ctrl+F".to_string(),
                                FontId::new(10.5, FontFamily::Proportional),
                                col_muted,
                            );
                            let kw = kg.size().x + 10.0;
                            let krect = egui::Rect::from_center_size(
                                egui::pos2(r.right() - 4.0 - kw * 0.5, r.center().y),
                                egui::vec2(kw, 18.0),
                            );
                            p.rect_stroke(
                                krect,
                                4.0,
                                Stroke::new(1.0, border_strong()),
                                egui::StrokeKind::Inside,
                            );
                            p.galley(
                                egui::pos2(
                                    krect.center().x - kg.size().x * 0.5,
                                    krect.center().y - kg.size().y * 0.5,
                                ),
                                kg,
                                col_muted,
                            );
                            if resp.clicked() {
                                toggle_fav = true;
                            }
                        });
                });
            if let Some(v) = pick_variant {
                self.select_model_at(idx, Some(v));
                self.close_model_picker();
            } else if toggle_fav {
                self.toggle_model_favorite(&fav_key);
                self.model_flyout = false;
            } else if let Some(h) = hover_idx {
                self.model_flyout_idx = h;
            }
        }
    }

    fn render_warp_modal(&mut self, ctx: &egui::Context) {
        let screen = ctx.content_rect();
        let e = ease_out_cubic(self.warp_anim);
        let mut close = false;
        egui::Area::new(egui::Id::new("rune_warp_backdrop"))
            .order(egui::Order::Middle)
            .fixed_pos(screen.min)
            .show(ctx, |ui| {
                let (rect, resp) = ui.allocate_exact_size(screen.size(), Sense::click());
                ui.painter()
                    .rect_filled(rect, 0, Color32::from_black_alpha((if is_light() { 72. } else { 116. } * e) as u8));
                if resp.clicked() {
                    close = true;
                }
            });
        let modal_w = 880.0_f32;
        egui::Area::new(egui::Id::new("rune_warp_modal"))
            .order(egui::Order::Foreground)
            .anchor(Align2::CENTER_CENTER, [0.0, (1.0 - e) * 14.0])
            .show(ctx, |ui| {
                ui.set_opacity(e);
                let shadow = egui::epaint::Shadow {
                    offset: [0, 18],
                    blur: 46,
                    spread: 0,
                    color: Color32::from_black_alpha(95),
                };
                egui::Frame::NONE
                    .fill(bg())
                    .stroke(Stroke::new(1.0, border()))
                    .corner_radius(16)
                    .shadow(shadow)
                    .inner_margin(egui::Margin::same(0))
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing = egui::vec2(0.0, 0.0);
                        self.render_shield_modal(ui, modal_w, &mut close);
                    });
            });
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            close = true;
        }
        if close {
            self.warp_open = false;
            self.play_sfx(crate::sound::Sfx::Close);
        }
    }

    /// Shell of the "Usage Shield & Auto-Reset" dialog: fixed header (title,
    /// setup pill, Simple|Advanced switch, close), scrollable body and footer.
    fn render_shield_modal(&mut self, ui: &mut egui::Ui, modal_w: f32, close: &mut bool) {
        let (header_rect, _) = ui.allocate_exact_size(egui::vec2(modal_w, 104.0), Sense::hover());
        self.paint_shield_header(ui, header_rect, close);

        let body_h = 424.0_f32;
        ui.allocate_ui_with_layout(
            egui::vec2(modal_w, body_h),
            Layout::top_down(Align::Min),
            |ui| {
                ui.set_width(modal_w);
                ui.set_height(body_h);
                egui::ScrollArea::vertical()
                    .id_salt("shield_body_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing = egui::vec2(0.0, 0.0);
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing = egui::vec2(0.0, 0.0);
                            ui.add_space(24.0);
                            ui.vertical(|ui| {
                                ui.spacing_mut().item_spacing = egui::vec2(0.0, 0.0);
                                ui.set_width(823.0);
                                ui.add_space(18.0);
                                if self.shield_advanced {
                                    self.render_shield_advanced(ui, 823.0);
                                } else {
                                    self.render_shield_simple(ui, 823.0);
                                }
                                ui.add_space(20.0);
                            });
                        });
                    });
            },
        );

        let (footer_rect, _) =
            ui.allocate_exact_size(egui::vec2(modal_w, 56.0), Sense::hover());
        let p = ui.painter().clone();
        p.line_segment(
            [
                egui::pos2(footer_rect.left() + 1.0, footer_rect.top() + 0.5),
                egui::pos2(footer_rect.right() - 1.0, footer_rect.top() + 0.5),
            ],
            Stroke::new(1.0, border()),
        );
        let note_a = p.layout_no_wrap(
            "Config stored locally in ".to_string(),
            FontId::new(11.6, FontFamily::Proportional),
            shield_text_muted(),
        );
        let note_b = p.layout_no_wrap(
            "DR1XXCode-egress.json".to_string(),
            FontId::new(11.2, FontFamily::Monospace),
            shield_text_body(),
        );
        let ty = footer_rect.center().y - 3.0 - note_a.size().y * 0.5;
        let nx = footer_rect.left() + 17.0;
        p.galley(egui::pos2(nx, ty), note_a.clone(), shield_text_muted());
        p.galley(
            egui::pos2(nx + note_a.size().x + 2.0, ty + 0.5),
            note_b,
            shield_text_body(),
        );

        let done_rect = egui::Rect::from_min_size(
            egui::pos2(
                footer_rect.right() - 15.0 - 56.0,
                footer_rect.center().y - 3.0 - 14.5,
            ),
            egui::vec2(56.0, 29.0),
        );
        let done = shield_btn(
            ui,
            ui.id().with("shield_done"),
            done_rect,
            "Done",
            true,
            true,
            12.5,
        );
        if done
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .clicked()
        {
            *close = true;
        }
    }

    fn paint_shield_header(&mut self, ui: &mut egui::Ui, rect: egui::Rect, close: &mut bool) {
        let p = ui.painter().clone();
        let left = rect.left();
        let top = rect.top();

        let title_g = p.layout_no_wrap(
            "Usage Shield & Auto-Reset".to_string(),
            font_semibold(14.6),
            text_strong(),
        );
        p.galley(
            egui::pos2(left + 16.0, top + 22.6),
            title_g.clone(),
            text_strong(),
        );

        let sel_busy = self.selected_shield_busy();
        let sel_conn = self.selected_shield_connected();
        let pill_label: String = if sel_busy {
            match self.shield_card {
                0 => "Restarting X-VPN…".to_string(),
                1 => "Setting up NoDramaVPN…".to_string(),
                2 => "Setting up WARP Direct…".to_string(),
                3 => "Switching Auto route…".to_string(),
                4 => "Setting up WARP…".to_string(),
                _ => "Shield Off".to_string(),
            }
        } else if sel_conn {
            match self.shield_card {
                0 => "X-VPN Connected".to_string(),
                1 => "NoDramaVPN Connected".to_string(),
                2 => "WARP Direct Connected".to_string(),
                3 => "Auto Connected".to_string(),
                4 => "WARP Connected".to_string(),
                _ => "Shield Off".to_string(),
            }
        } else {
            match self.shield_card {
                0 => "Click to Setup X-VPN".to_string(),
                1 => "Click to Setup NoDramaVPN".to_string(),
                2 => "Click to Setup WARP Direct".to_string(),
                3 => "Click to Setup Auto".to_string(),
                4 => "Click to Setup WARP".to_string(),
                _ => "Shield Off".to_string(),
            }
        };
        let pill_g = p.layout_no_wrap(pill_label, font_semibold(11.8), accent());
        let pill_rect = egui::Rect::from_min_size(
            egui::pos2(left + 16.0 + title_g.size().x + 10.5, top + 19.5),
            egui::vec2(22.5 + pill_g.size().x + 11.0, 26.0),
        );
        let pill_resp = ui.interact(pill_rect, ui.id().with("shield_setup_pill"), Sense::click());
        let pill_hover = pill_resp.hovered();
        p.rect_filled(
            pill_rect,
            13.0,
            if pill_hover {
                mix(shield_pill_bg(), accent(), 0.10)
            } else {
                shield_pill_bg()
            },
        );
        p.rect_stroke(
            pill_rect,
            13.0,
            Stroke::new(1.0, shield_pill_border()),
            egui::StrokeKind::Inside,
        );
        let dot_col = if sel_busy {
            warning()
        } else if sel_conn {
            success()
        } else if self.shield_card == 5 {
            text_faint()
        } else {
            accent()
        };
        p.circle_filled(
            egui::pos2(pill_rect.left() + 13.0, pill_rect.center().y),
            3.0,
            dot_col,
        );
        let ptx = pill_rect.left() + 22.5;
        p.galley(
            egui::pos2(ptx, pill_rect.center().y - pill_g.size().y * 0.5),
            pill_g,
            accent(),
        );
        if pill_resp
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .on_hover_text("Быстрая настройка выбранного режима Shield Mode")
            .clicked()
        {
            if !sel_busy && self.shield_card != 5 {
                if sel_conn {
                    self.shield_advanced = true;
                    self.shield_tab = 1;
                } else {
                    self.connect_selected_shield();
                }
            }
        }

        // ---- Simple | Advanced
        let seg_rect = egui::Rect::from_min_size(
            egui::pos2(pill_rect.right() + 10.7, top + 16.0),
            egui::vec2(137.0, 33.0),
        );
        p.rect_filled(seg_rect, 8.0, shield_card_bg());
        p.rect_stroke(
            seg_rect,
            8.0,
            Stroke::new(1.0, shield_inner_border()),
            egui::StrokeKind::Inside,
        );
        let half = (seg_rect.width() - 4.0) * 0.5;
        let simple_rect = egui::Rect::from_min_size(
            egui::pos2(seg_rect.left() + 2.0, seg_rect.top() + 2.0),
            egui::vec2(half, seg_rect.height() - 4.0),
        );
        let adv_rect = egui::Rect::from_min_size(
            egui::pos2(simple_rect.right(), seg_rect.top() + 2.0),
            egui::vec2(half, seg_rect.height() - 4.0),
        );
        let simple_resp = ui.interact(simple_rect, ui.id().with("shield_seg_simple"), Sense::click());
        let adv_resp = ui.interact(adv_rect, ui.id().with("shield_seg_adv"), Sense::click());
        let active_rect = if self.shield_advanced { adv_rect } else { simple_rect };
        p.rect_filled(active_rect, 6.0, shield_pill_bg());
        let inactive_col = shield_text_muted();
        let sg = p.layout_no_wrap(
            "Simple".to_string(),
            font_semibold(11.0),
            if self.shield_advanced { inactive_col } else { text_strong() },
        );
        let ag = p.layout_no_wrap(
            "Advanced".to_string(),
            font_semibold(11.0),
            if self.shield_advanced { text_strong() } else { inactive_col },
        );
        p.galley(
            egui::pos2(simple_rect.center().x - sg.size().x * 0.5, simple_rect.center().y - sg.size().y * 0.5),
            sg,
            text_strong(),
        );
        p.galley(
            egui::pos2(adv_rect.center().x - ag.size().x * 0.5, adv_rect.center().y - ag.size().y * 0.5),
            ag,
            text_strong(),
        );
        if simple_resp
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .clicked()
        {
            self.shield_advanced = false;
        }
        if adv_resp
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .clicked()
        {
            self.shield_advanced = true;
        }

        // ---- Close X
        let close_rect = egui::Rect::from_min_size(
            egui::pos2(rect.right() - 10.3 - 28.0, top + 9.7),
            egui::vec2(28.0, 28.0),
        );
        let close_resp = ui.interact(close_rect, ui.id().with("shield_close"), Sense::click());
        let close_hover = close_resp.hovered();
        if close_hover {
            p.rect_filled(close_rect, 7.0, hover_overlay());
        }
        paint_icon(
            &p,
            close_rect.center(),
            Icon::Close,
            if close_hover {
                text_strong()
            } else {
                text_muted()
            },
        );
        if close_resp
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .on_hover_text("Закрыть")
            .clicked()
        {
            *close = true;
        }

        // ---- Subtitle
        let subtitle = if self.shield_advanced {
            "Advanced: routing chain, failover order, VPN / WireGuard pools and rotation limits."
        } else {
            "Already set up automatically. When OpenCode hits a usage limit, DR1XXCode resets your limit and continues your chat—while keeping Freebuff safe on a steady connection."
        };
        let sub_col = shield_text_body();
        let mut sub_job = egui::text::LayoutJob::default();
        sub_job.wrap.max_width = 810.0;
        let sub_fmt = egui::TextFormat {
            font_id: FontId::new(13.1, FontFamily::Proportional),
            color: sub_col,
            line_height: Some(20.0),
            ..Default::default()
        };
        sub_job.append(subtitle, 0.0, sub_fmt);
        let sub_g = p.layout_job(sub_job);
        let sub_y = if self.shield_advanced { top + 57.0 } else { top + 53.0 };
        p.galley(egui::pos2(left + 16.0, sub_y), sub_g, sub_col);
    }

    fn selected_shield_busy(&self) -> bool {
        match self.shield_card {
            0 => self.shield.xvpn_busy,
            1 => self.shield.drama_busy.is_some(),
            2 => self.old_status.busy,
            3 | 4 => self.v2_status.busy,
            _ => false,
        }
    }

    fn selected_shield_connected(&self) -> bool {
        match self.shield_card {
            0 => self.shield.xvpn.connected,
            1 => self.shield.drama.connected,
            2 => self.old_status.connected,
            3 | 4 => self.v2_status.connected,
            _ => false,
        }
    }

    fn any_shield_busy(&self) -> bool {
        self.v2_status.busy
            || self.old_status.busy
            || self.shield.xvpn_busy
            || self.shield.drama_busy.is_some()
    }

    fn any_shield_connected(&self) -> bool {
        self.v2_status.connected
            || self.old_status.connected
            || self.shield.xvpn.connected
            || self.shield.drama.connected
    }

    fn select_shield_card(&mut self, card: u8) {
        self.shield_card = card.min(5);
        let mode = shield_mode_for_card(self.shield_card).to_string();
        self.shield.mode = mode.clone();
        self.send(Cmd::ShieldSetMode(mode));
        let name = shield_card_name(self.shield_card);
        if self.shield_card == 5 {
            self.show_toast("Shield выключен — запросы идут напрямую".to_string());
        } else {
            self.show_toast(format!("Выбран режим {name}"));
        }
    }

    fn connect_selected_shield(&mut self) {
        if self.shield_card >= 2 && self.shield_card <= 4 && !self.engine_ok {
            self.show_toast("Движок ещё не готов — подождите пару секунд".to_string());
            return;
        }
        match self.shield_card {
            0 => {
                if self.shield.xvpn.checked
                    && !self.shield.xvpn.installed
                    && !self.shield.xvpn_busy
                {
                    self.show_toast(
                        "X-VPN не установлен. Установите X-VPN из Microsoft Store и повторите."
                            .to_string(),
                    );
                    return;
                }
                self.send(Cmd::ShieldConnectNow);
                self.show_toast("X-VPN: перезапуск на Protocol → TCP…".to_string());
            }
            1 => {
                if self.shield.drama.checked
                    && !self.shield.drama.installed
                    && self.shield.drama_busy.is_none()
                {
                    self.show_toast("NoDramaVPN не установлен на этом ПК.".to_string());
                    return;
                }
                if self.shield.drama.needs_setup && !self.shield.drama.bridge_ready {
                    self.send(Cmd::DramaSetup);
                    self.show_toast(
                        "NoDramaVPN: разовая настройка — подтвердите запрос администратора Windows…"
                            .to_string(),
                    );
                } else {
                    self.send(Cmd::ShieldConnectNow);
                    self.show_toast("NoDramaVPN: подключаюсь…".to_string());
                }
            }
            2 => {
                self.send(Cmd::ShieldConnectNow);
                self.show_toast("WARP Direct: подключаюсь…".to_string());
            }
            3 => {
                self.send(Cmd::ShieldConnectNow);
                self.show_toast("Auto: WARP → WireGuard VPN Pool → прямой маршрут…".to_string());
            }
            4 => {
                self.send(Cmd::ShieldConnectNow);
                self.show_toast("WARP Direct V2: ищу новый чистый IP…".to_string());
            }
            _ => self.show_toast("Shield выключен — выберите режим Shield Mode".to_string()),
        }
    }

    fn reset_now_shield(&mut self) {
        if self.shield_card == 5 {
            self.show_toast("Shield выключен — выберите режим Shield Mode".to_string());
            return;
        }
        if self.shield_card >= 2 && !self.engine_ok {
            self.show_toast("Движок ещё не готов — подождите пару секунд".to_string());
            return;
        }
        self.send(Cmd::ShieldResetNow);
        let msg = match self.shield_card {
            0 => "X-VPN: перезапуск на TCP и продолжение чата…",
            1 => "NoDramaVPN: переподключение и продолжение чата…",
            2 => "WARP Direct: смена IP и сброс лимита…",
            3 => "Auto (WARP + WireGuard): смена маршрута и сброс лимита…",
            _ => "WARP Direct V2: смена IP и сброс лимита…",
        };
        self.show_toast(msg.to_string());
    }

    fn test_connection_shield(&mut self) {
        self.send_refresh_warp();
        let msg = match self.shield_card {
            0 => {
                let st = &self.shield.xvpn;
                if !st.checked {
                    "Тест подключения: проверяю X-VPN…".to_string()
                } else if st.connected {
                    format!(
                        "Тест подключения: X-VPN подключён ({})",
                        st.protocol.clone().unwrap_or_else(|| "TCP".to_string())
                    )
                } else if !st.installed {
                    "Тест подключения: X-VPN не установлен".to_string()
                } else if st.running {
                    "Тест подключения: X-VPN запущен, но не подключён".to_string()
                } else {
                    "Тест подключения: X-VPN не запущен".to_string()
                }
            }
            1 => {
                let st = &self.shield.drama;
                if !st.checked {
                    "Тест подключения: проверяю NoDramaVPN…".to_string()
                } else if st.connected {
                    format!(
                        "Тест подключения: NoDramaVPN подключён ({})",
                        st.protocol.clone().unwrap_or_else(|| "Shadow".to_string())
                    )
                } else if !st.installed {
                    "Тест подключения: NoDramaVPN не установлен".to_string()
                } else if st.needs_setup && !st.bridge_ready {
                    "Тест подключения: NoDramaVPN — нужна настройка помощника".to_string()
                } else if st.connecting {
                    "Тест подключения: NoDramaVPN подключается…".to_string()
                } else if st.running {
                    "Тест подключения: NoDramaVPN запущен, но не подключён".to_string()
                } else {
                    "Тест подключения: NoDramaVPN не запущен".to_string()
                }
            }
            2 => {
                if self.old_status.connected {
                    "Тест подключения: WARP Direct активен".to_string()
                } else {
                    "Тест подключения: WARP Direct не подключён (Setup Needed)".to_string()
                }
            }
            3 => {
                if self.v2_status.connected {
                    "Тест подключения: Auto (WARP + WireGuard) активен".to_string()
                } else {
                    "Тест подключения: Auto не подключён (Setup Needed)".to_string()
                }
            }
            4 => {
                if self.v2_status.connected {
                    "Тест подключения: WARP Direct V2 активен".to_string()
                } else {
                    "Тест подключения: WARP Direct V2 не подключён (Setup Needed)".to_string()
                }
            }
            _ => "Тест подключения: Shield выключен — прямой маршрут".to_string(),
        };
        self.show_toast(msg);
    }

    fn one_click_warp(&mut self) {
        if self.selected_shield_busy() || self.shield_card == 5 {
            return;
        }
        if self.selected_shield_connected() {
            self.send_refresh_warp();
            let name = match self.shield_card {
                0 => "X-VPN",
                1 => "NoDramaVPN",
                2 => "WARP Direct",
                3 => "Auto (WARP + WireGuard)",
                _ => "WARP Direct V2",
            };
            self.show_toast(format!("{name} уже подключён — проверяю соединение…"));
        } else {
            self.connect_selected_shield();
        }
    }

    fn shield_status_hint(&self) -> Option<String> {
        match self.shield_card {
            0 => {
                if self.shield.xvpn_busy {
                    return Some("X-VPN: перезапускаю на Protocol → TCP…".to_string());
                }
                if let Some(err) = self.shield.xvpn_error.as_ref().filter(|e| !e.is_empty()) {
                    return Some(format!("X-VPN: {err}"));
                }
                let st = &self.shield.xvpn;
                if !st.checked {
                    return Some("X-VPN: проверяю…".to_string());
                }
                if !st.installed {
                    return Some("X-VPN не установлен. Установите X-VPN из Microsoft Store, затем нажмите «One-Click Install WARP».".to_string());
                }
                if st.connected {
                    let proto = st.protocol.clone().unwrap_or_else(|| "TCP".to_string());
                    return Some(format!("X-VPN подключён · Protocol → {proto} · при лимите перезапускается на TCP и продолжает чат"));
                }
                if st.running {
                    return Some("X-VPN запущен, но не подключён. Нажмите «Reset Limit Now», чтобы перезапустить его на TCP.".to_string());
                }
                Some("X-VPN не запущен. Нажмите «Reset Limit Now», чтобы запустить и подключить его на TCP.".to_string())
            }
            1 => {
                if let Some(busy) = self.shield.drama_busy.as_deref() {
                    return Some(match busy {
                        "setup" => "NoDramaVPN: настраиваю помощника…",
                        "disconnect" => "NoDramaVPN: отключаю…",
                        _ => "NoDramaVPN: подключаюсь… (может занять до пары минут)",
                    }.to_string());
                }
                if let Some(err) = self.shield.drama_error.as_ref().filter(|e| !e.is_empty()) {
                    return Some(format!("NoDramaVPN: {err}"));
                }
                let st = &self.shield.drama;
                if !st.checked {
                    return Some("NoDramaVPN: проверяю…".to_string());
                }
                if !st.installed {
                    return Some("NoDramaVPN не установлен на этом ПК.".to_string());
                }
                if st.needs_setup && !st.bridge_ready {
                    return Some("NoDramaVPN: нужна разовая настройка помощника (Windows запросит права администратора).".to_string());
                }
                if st.connected {
                    let proto = st.protocol.clone().unwrap_or_else(|| "Shadow".to_string());
                    let loc = st.location.clone().unwrap_or_else(|| "Auto".to_string());
                    return Some(format!("NoDramaVPN подключён · {proto} · локация {loc} · при лимите переподключается и продолжает чат"));
                }
                if st.connecting {
                    return Some("NoDramaVPN: подключается…".to_string());
                }
                Some("NoDramaVPN не подключён. Нажмите «Reset Limit Now», чтобы подключить его (Shadow / OpenVPN TCP, локация Auto).".to_string())
            }
            2 => {
                if self.old_status.busy {
                    Some("WARP Direct: подключаюсь / меняю IP…".to_string())
                } else if self.old_status.connected {
                    Some("WARP Direct подключён · при лимите регистрирует новый WARP и продолжает чат".to_string())
                } else {
                    Some("WARP Direct не подключён. Нажмите «Reset Limit Now» или «One-Click Install WARP».".to_string())
                }
            }
            3 => {
                if self.v2_status.busy {
                    Some("Auto (WARP + WireGuard): WARP → WireGuard VPN Pool → прямой маршрут…".to_string())
                } else if self.v2_status.connected {
                    Some("Auto подключён · Cloudflare WARP + WireGuard first, then automatic failover · при лимите меняет маршрут и продолжает чат".to_string())
                } else {
                    Some("Auto не подключён. Нажмите «Reset Limit Now» или «One-Click Install WARP»: сначала WARP, затем WireGuard VPN Pool, затем прямой маршрут.".to_string())
                }
            }
            4 => {
                if self.v2_status.busy {
                    Some("WARP Direct V2: ищу новый чистый IP…".to_string())
                } else if self.v2_status.connected {
                    Some("WARP Direct V2 подключён · при лимите меняет IP и продолжает чат".to_string())
                } else {
                    Some("WARP Direct V2 не подключён. Нажмите «Reset Limit Now» или «One-Click Install WARP».".to_string())
                }
            }
            _ => Some("Shield выключен · запросы идут напрямую через обычный интернет".to_string()),
        }
    }

    /// Connection summary card shared by Simple and Advanced views.
    fn render_shield_hero(&mut self, ui: &mut egui::Ui, width: f32) {
        let st_v2 = self.v2_status.clone();
        let st_old = self.old_status.clone();
        let st = if self.shield_card == 2 { st_old.clone() } else { st_v2.clone() };
        let busy = self.selected_shield_busy();
        let _connected = self.selected_shield_connected();

        let (hero_rect, _) = ui.allocate_exact_size(egui::vec2(width, 106.0), Sense::hover());
        let p = ui.painter().clone();
        p.rect_filled(hero_rect, 12.0, shield_hero_bg());
        p.rect_stroke(
            hero_rect,
            12.0,
            Stroke::new(1.0, shield_hero_border()),
            egui::StrokeKind::Inside,
        );
        let hx = hero_rect.left();
        let hy = hero_rect.top();
        let label_col = shield_text_muted();
        let soft_col = shield_text_muted();

        p.text(
            egui::pos2(hx + 16.0, hy + 19.5),
            Align2::LEFT_TOP,
            "PRIVACY & CONNECTION",
            font_semibold(11.3),
            label_col,
        );
        let hide_label = if self.mask_ip {
            "Hidden (Active)"
        } else {
            "Visible (Active)"
        };
        let hide_g = p.layout_no_wrap(hide_label.to_string(), font_semibold(15.0), text_strong());
        p.galley(
            egui::pos2(hx + 16.0, hy + 45.5),
            hide_g.clone(),
            text_strong(),
        );
        let main_cy = hy + 45.5 + hide_g.size().y * 0.5;

        let show_txt = if self.mask_ip { "Show IP" } else { "Hide IP" };
        let show_g = p.layout_no_wrap(show_txt.to_string(), font_semibold(11.0), accent());
        let show_x = hx + 16.0 + hide_g.size().x + 10.0;
        let show_y = main_cy - show_g.size().y * 0.5;
        let show_rect = egui::Rect::from_min_size(
            egui::pos2(show_x - 3.0, show_y - 3.0),
            show_g.size() + egui::vec2(6.0, 6.0),
        );
        let show_resp = ui.interact(show_rect, ui.id().with("shield_show_ip"), Sense::click());
        p.galley(egui::pos2(show_x, show_y), show_g.clone(), accent());
        if show_resp.hovered() {
            let y = show_y + show_g.size().y - 0.5;
            p.line_segment(
                [egui::pos2(show_x, y), egui::pos2(show_x + show_g.size().x, y)],
                Stroke::new(1.0, accent()),
            );
        }
        if show_resp
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .on_hover_text("Показать или скрыть IP")
            .clicked()
        {
            self.mask_ip = !self.mask_ip;
        }

        let otp_col = if self.mask_ip { text_strong() } else { shield_text_muted() };
        let otp_g = p.layout_no_wrap("OTP".to_string(), font_semibold(9.8), otp_col);
        let chip_rect = egui::Rect::from_min_size(
            egui::pos2(show_rect.right() + 6.0, main_cy - 9.0),
            egui::vec2(otp_g.size().x + 12.0, 18.0),
        );
        p.rect_filled(
            chip_rect,
            5.0,
            if self.mask_ip { shield_pill_bg() } else { mix(shield_hero_bg(), bg(), 0.35) },
        );
        p.galley(
            egui::pos2(
                chip_rect.center().x - otp_g.size().x * 0.5,
                chip_rect.center().y - otp_g.size().y * 0.5,
            ),
            otp_g,
            otp_col,
        );
        let ua_col = shield_text_muted();
        let ua_g = p.layout_no_wrap("UA".to_string(), font_semibold(10.2), ua_col);
        p.galley(
            egui::pos2(chip_rect.right() + 8.0, main_cy - ua_g.size().y * 0.5),
            ua_g,
            ua_col,
        );

        let verify = match self.shield_card {
            0 => {
                let x = &self.shield.xvpn;
                if !x.checked {
                    "Checking X-VPN…".to_string()
                } else if x.connected {
                    format!("X-VPN connected · Protocol → {}", x.protocol.clone().unwrap_or_else(|| "TCP".to_string()))
                } else if !x.installed {
                    "X-VPN is not installed".to_string()
                } else if x.running {
                    "X-VPN is running · not connected".to_string()
                } else {
                    "X-VPN is not running".to_string()
                }
            }
            1 => {
                let d = &self.shield.drama;
                if !d.checked {
                    "Checking NoDramaVPN…".to_string()
                } else if d.connected {
                    let proto = d.protocol.clone().unwrap_or_else(|| "Shadow".to_string());
                    let loc = d.location.clone().unwrap_or_else(|| "Auto".to_string());
                    format!("NoDramaVPN connected · {proto} · {loc}")
                } else if !d.installed {
                    "NoDramaVPN is not installed".to_string()
                } else if d.needs_setup && !d.bridge_ready {
                    "NoDramaVPN helper needs setup".to_string()
                } else if d.connecting {
                    "NoDramaVPN is connecting…".to_string()
                } else if d.running {
                    "NoDramaVPN is running · not connected".to_string()
                } else {
                    "NoDramaVPN is not running".to_string()
                }
            }
            5 => "Direct connection · Shield paused".to_string(),
            _ => {
                if let Some(c) = st.current.as_ref() {
                    if self.shield_card == 3 {
                        format!("Verified {} ago · {} · WARP + WireGuard", shield_age(c.at), c.ip)
                    } else {
                        format!("Verified {} ago · {}", shield_age(c.at), c.ip)
                    }
                } else if let Some(ip) = st.last_ok.as_ref().and_then(|v| v.get("ip")).and_then(|v| v.as_str()) {
                    format!("Verified earlier · {ip}")
                } else {
                    "Click Test Connection to check right now".to_string()
                }
            }
        };
        p.text(
            egui::pos2(hx + 16.0, hy + 76.0),
            Align2::LEFT_TOP,
            verify,
            FontId::new(11.8, FontFamily::Proportional),
            soft_col,
        );

        let rx = hx + 307.0;
        p.text(
            egui::pos2(rx, hy + 19.5),
            Align2::LEFT_TOP,
            "SHIELD MODE",
            font_semibold(11.3),
            label_col,
        );
        let mode_title = match self.shield_card {
            0 => "Automatic · X-VPN (TCP)",
            1 => "Automatic · NoDramaVPN",
            2 => "Automatic · WARP Direct",
            3 => "Automatic · WARP + WireGuard",
            4 => "Automatic · WARP Direct V2",
            _ => "Shield Off · Direct",
        };
        p.text(
            egui::pos2(rx, hy + 45.0),
            Align2::LEFT_TOP,
            mode_title,
            font_semibold(14.4),
            text_strong(),
        );
        let resets = count_resets_last_hour(&st_v2);
        let mode_word = if self.shield_card == 5 {
            "Shield paused"
        } else if self.settings.auto_on_limit {
            "Auto mode"
        } else {
            "Manual mode"
        };
        let sub_right = if busy {
            format!("Rotating route… · {resets} resets this hour")
        } else {
            format!("{mode_word} · {resets} resets this hour")
        };
        p.text(
            egui::pos2(rx, hy + 74.0),
            Align2::LEFT_TOP,
            sub_right,
            FontId::new(12.0, FontFamily::Proportional),
            soft_col,
        );

        let test_rect = egui::Rect::from_min_size(
            egui::pos2(hx + 552.7, hy + 40.0),
            egui::vec2(124.0, 29.0),
        );
        let reset_rect = egui::Rect::from_min_size(
            egui::pos2(hx + width - 16.3 - 121.4, hy + 41.0),
            egui::vec2(121.4, 29.0),
        );
        let test_resp = shield_btn(
            ui,
            ui.id().with("shield_test_conn"),
            test_rect,
            "Test Connection",
            false,
            true,
            12.2,
        );
        if test_resp
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .on_hover_text("Проверить соединение и статус выбранного режима")
            .clicked()
        {
            self.test_connection_shield();
        }
        let reset_enabled = !busy && self.shield_card != 5 && (self.engine_ok || self.shield_card <= 1);
        let reset_label = if busy { "Resetting…" } else { "Reset Limit Now" };
        let reset_resp = shield_btn(
            ui,
            ui.id().with("shield_reset_now"),
            reset_rect,
            reset_label,
            true,
            reset_enabled,
            12.2,
        );
        if reset_enabled
            && reset_resp
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .on_hover_text("Сбросить лимит выбранным режимом и продолжить чат")
                .clicked()
        {
            self.reset_now_shield();
        }
    }

    /// Simple view: hero, zero-setup banner, Shield Mode cards and the
    /// selected mode details (WARP protocol, auto-restart status, limits).
    fn render_shield_simple(&mut self, ui: &mut egui::Ui, width: f32) {
        self.render_shield_hero(ui, width);

        ui.add_space(14.0);
        let (ban_rect, _) = ui.allocate_exact_size(egui::vec2(width, 52.0), Sense::hover());
        {
            let p = ui.painter().clone();
            p.rect_filled(ban_rect, 10.0, shield_info_bg());
            p.rect_stroke(
                ban_rect,
                10.0,
                Stroke::new(1.0, shield_info_border()),
                egui::StrokeKind::Inside,
            );
            let mut job = egui::text::LayoutJob::default();
            job.wrap.max_width = width - 28.0;
            let body_fmt = egui::TextFormat {
                font_id: FontId::new(12.8, FontFamily::Proportional),
                color: shield_text_body(),
                line_height: Some(20.0),
                ..Default::default()
            };
            let bold_fmt = egui::TextFormat {
                font_id: font_semibold(12.8),
                color: mix(shield_text_body(), text_strong(), 0.65),
                line_height: Some(20.0),
                ..Default::default()
            };
            job.append("Zero setup needed: ", 0.0, bold_fmt);
            job.append(
                "Leave this on Automatic. When OpenCode reaches a free usage limit, DR1XXCode resets your limit and picks up right where your chat stopped. Freebuff stays on one steady connection automatically so your account never gets flagged.",
                0.0,
                body_fmt,
            );
            let g = p.layout_job(job);
            let ty = ban_rect.top() + ((52.0 - g.size().y) * 0.5).max(4.0);
            p.galley(egui::pos2(ban_rect.left() + 14.0, ty), g, shield_text_body());
        }

        // ================= Shield Mode card (2 columns x 4 rows) =================
        ui.add_space(14.0);
        let card_w = 390.0_f32;
        let card_h = 72.0_f32;
        let gap_x = 10.7_f32;
        let gap_y = 10.0_f32;
        let grid_top = 71.0_f32;
        let sc_h = grid_top + 4.0 * card_h + 3.0 * gap_y + 14.0;
        let (sc_rect, _) = ui.allocate_exact_size(egui::vec2(width, sc_h), Sense::hover());
        let mut card_action: Option<u8> = None;
        let mut info_toast: Option<&'static str> = None;
        {
            let p = ui.painter().clone();
            p.rect_filled(sc_rect, 12.0, shield_card_bg());
            p.rect_stroke(
                sc_rect,
                12.0,
                Stroke::new(1.0, shield_inner_border()),
                egui::StrokeKind::Inside,
            );
            p.text(
                egui::pos2(sc_rect.left() + 16.0, sc_rect.top() + 17.5),
                Align2::LEFT_TOP,
                "Shield Mode",
                font_semibold(13.0),
                text_strong(),
            );
            p.text(
                egui::pos2(sc_rect.left() + 16.0, sc_rect.top() + 42.0),
                Align2::LEFT_TOP,
                "Most people never need to change this from Automatic",
                FontId::new(11.7, FontFamily::Proportional),
                shield_text_muted(),
            );

            let oc_rect = egui::Rect::from_min_size(
                egui::pos2(sc_rect.right() - 13.0 - 168.0, sc_rect.top() + 23.0),
                egui::vec2(168.0, 26.0),
            );
            let oc_enabled = !self.any_shield_busy() && self.shield_card != 5;
            let oc_resp = shield_btn(
                ui,
                ui.id().with("shield_oneclick"),
                oc_rect,
                "One-Click Install WARP",
                true,
                oc_enabled,
                11.3,
            );
            if oc_enabled
                && oc_resp
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .on_hover_text("Быстро подключить выбранный режим Shield Mode")
                    .clicked()
            {
                self.one_click_warp();
            }

            let grid_x = sc_rect.left() + 16.0;
            let grid_y = sc_rect.top() + grid_top;
            let defs: [(&str, &str, &str, Option<u8>); 8] = [
                (
                    "X-VPN + Auto Reset",
                    "TCP",
                    "Авто-сброс и перезапуск X-VPN на Protocol → TCP после каждого успешного сброса.",
                    Some(0),
                ),
                (
                    "NoDramaVPN + Auto Reset",
                    "NoDrama",
                    "Авто-сброс и подключение NoDramaVPN (Shadow / OpenVPN TCP, локация Auto) после сброса.",
                    Some(1),
                ),
                (
                    "WARP Direct + Auto Reset",
                    "WARP",
                    "Встроенный Cloudflare WARP через wireproxy: новая регистрация WARP на каждом сбросе.",
                    Some(2),
                ),
                (
                    "Auto (WARP + WireGuard)",
                    "Auto · Best",
                    "Uses Cloudflare WARP + WireGuard first, then automatically fails over to the next route if unavailable or limited.",
                    Some(3),
                ),
                (
                    "WARP Direct V2 + Auto Reset",
                    "V2 · UA",
                    "Новая регистрация WARP, чистый IP и probe-проверка на каждом сбросе. Использованные IP не повторяются.",
                    Some(4),
                ),
                (
                    "Cloudflare WARP",
                    "Not installed",
                    "Fast Cloudflare privacy tunnel. Recommended primary path for smooth OpenCode limits.",
                    None,
                ),
                (
                    "Built-in Backup Shield",
                    "Built-in",
                    "Zero-setup backup privacy circuit whenever WARP or WireGuard are busy.",
                    None,
                ),
                (
                    "Turn Shield Off",
                    "Standard",
                    "Pause routing and connect directly through your normal internet.",
                    Some(5),
                ),
            ];
            for (i, (title, badge, desc, action)) in defs.iter().enumerate() {
                let col = i % 2;
                let row = i / 2;
                let selected = action.map(|a| self.shield_card == a).unwrap_or(false);
                let informational = action.is_none();
                let r = egui::Rect::from_min_size(
                    egui::pos2(
                        grid_x + col as f32 * (card_w + gap_x),
                        grid_y + row as f32 * (card_h + gap_y),
                    ),
                    egui::vec2(card_w, card_h),
                );
                let resp = ui.interact(r, ui.id().with(("shield_grid_card", i)), Sense::click());
                let hovered = resp.hovered();
                let fill = if selected {
                    shield_sel_bg()
                } else if informational {
                    mix(bg(), shield_card_bg(), 0.55)
                } else if hovered {
                    mix(bg(), text_strong(), 0.035)
                } else {
                    bg()
                };
                let stroke = if selected {
                    shield_sel_border()
                } else if informational {
                    mix(shield_inner_border(), bg(), 0.35)
                } else if hovered {
                    shield_pill_border()
                } else {
                    shield_inner_border()
                };
                let p2 = ui.painter().clone();
                p2.rect_filled(r, 10.0, fill);
                p2.rect_stroke(
                    r,
                    10.0,
                    Stroke::new(if selected { 1.5 } else { 1.0 }, stroke),
                    egui::StrokeKind::Inside,
                );
                let title_col = if informational { shield_text_muted() } else { text_strong() };
                let desc_col = if informational { text_faint() } else { shield_text_body() };
                let badge_bg = if selected { shield_pill_bg() } else { shield_card_bg() };
                let badge_txt = if selected { text_strong() } else { shield_text_body() };
                let tg = p2.layout_no_wrap(title.to_string(), font_semibold(12.4), title_col);
                p2.galley(egui::pos2(r.left() + 11.0, r.top() + 9.5), tg, title_col);
                let bg_g = p2.layout_no_wrap(badge.to_string(), font_semibold(9.3), badge_txt);
                let badge_rect = egui::Rect::from_min_size(
                    egui::pos2(r.right() - 10.0 - (bg_g.size().x + 11.0), r.top() + 9.0),
                    egui::vec2(bg_g.size().x + 11.0, 17.0),
                );
                p2.rect_filled(badge_rect, 5.0, badge_bg);
                p2.galley(
                    egui::pos2(
                        badge_rect.center().x - bg_g.size().x * 0.5,
                        badge_rect.center().y - bg_g.size().y * 0.5,
                    ),
                    bg_g,
                    badge_txt,
                );
                let mut job = egui::text::LayoutJob::default();
                job.wrap.max_width = card_w - 22.0;
                let dfmt = egui::TextFormat {
                    font_id: FontId::new(11.0, FontFamily::Proportional),
                    color: desc_col,
                    line_height: Some(14.5),
                    ..Default::default()
                };
                job.append(desc, 0.0, dfmt);
                job.wrap.max_rows = 2;
                let dg = p2.layout_job(job);
                p2.galley(egui::pos2(r.left() + 11.0, r.top() + 37.0), dg, desc_col);

                let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
                let resp = if informational {
                    resp.on_hover_text("Информационная карточка")
                } else if selected {
                    resp.on_hover_text("Выбранный режим Shield Mode")
                } else {
                    resp.on_hover_text("Выбрать этот режим Shield Mode")
                };
                if resp.clicked() {
                    if let Some(a) = action {
                        if !selected {
                            card_action = Some(*a);
                        }
                    } else if i == 5 {
                        info_toast = Some("Внешний Cloudflare WARP не установлен — используйте встроенный WARP Direct.");
                    } else {
                        info_toast = Some("Built-in Backup Shield: Auto (WARP + WireGuard) и WARP Direct V2 встроены и готовы к работе.");
                    }
                }
            }
        }
        if let Some(a) = card_action {
            self.select_shield_card(a);
        }
        if let Some(t) = info_toast {
            self.show_toast(t.to_string());
        }

        if let Some(hint) = self.shield_status_hint() {
            ui.add_space(8.0);
            let hint_col = if self.selected_shield_connected() {
                success()
            } else {
                shield_text_muted()
            };
            ui.label(RichText::new(hint).size(11.5).color(hint_col));
        }

        ui.add_space(12.0);
        match self.shield_card {
            2 | 3 | 4 => {
                self.render_warp_protocol_section(ui, width);
                ui.add_space(12.0);
            }
            _ => {}
        }
        if self.shield_card <= 4 {
            self.render_reset_status_sections(ui, width);
            ui.add_space(12.0);
            self.render_simple_limits(ui, width);
        }
    }

    /// "Протокол WARP" chooser shown for WARP Direct / Auto / V2.
    fn render_warp_protocol_section(&mut self, ui: &mut egui::Ui, width: f32) {
        let (rect, _) = ui.allocate_exact_size(egui::vec2(width, 174.0), Sense::hover());
        let p = ui.painter().clone();
        p.rect_filled(rect, 12.0, shield_card_bg());
        p.rect_stroke(
            rect,
            12.0,
            Stroke::new(1.0, shield_inner_border()),
            egui::StrokeKind::Inside,
        );
        p.text(
            egui::pos2(rect.left() + 16.0, rect.top() + 15.0),
            Align2::LEFT_TOP,
            "Протокол WARP",
            font_semibold(13.0),
            text_strong(),
        );
        p.text(
            egui::pos2(rect.left() + 16.0, rect.top() + 38.0),
            Align2::LEFT_TOP,
            "Выбери, как Cloudflare WARP туннелирует трафик. «Автоматически» следует за последним рабочим протоколом.",
            FontId::new(11.6, FontFamily::Proportional),
            shield_text_muted(),
        );
        let badge_txt = if self.v2_status.connected || self.old_status.connected {
            "WireGuard · UDP"
        } else {
            "Не установлено"
        };
        let badge_g = p.layout_no_wrap(badge_txt.to_string(), font_semibold(9.6), accent());
        let badge_rect = egui::Rect::from_min_size(
            egui::pos2(rect.right() - 16.0 - (badge_g.size().x + 14.0), rect.top() + 15.0),
            egui::vec2(badge_g.size().x + 14.0, 19.0),
        );
        p.rect_filled(badge_rect, 6.0, shield_pill_bg());
        p.galley(
            egui::pos2(badge_rect.center().x - badge_g.size().x * 0.5, badge_rect.center().y - badge_g.size().y * 0.5),
            badge_g,
            accent(),
        );

        let defs: [(&str, &str, &str); 3] = [
            (
                "Автоматически (рекомендуется)",
                "Авто",
                "Использует протокол, который сработал последним. При сбое WARP переключится и запомнит удачный вариант.",
            ),
            (
                "WireGuard (UDP)",
                "UDP",
                "Быстрый UDP-туннель. Лучший выбор, когда сеть пропускает WireGuard и важна задержка.",
            ),
            (
                "MASQUE (HTTP/3)",
                "HTTP/3",
                "Туннель HTTP/3. Полезен в сетях, где WireGuard блокируют или ограничивают.",
            ),
        ];
        let gap = 10.0_f32;
        let cw = (width - 32.0 - 2.0 * gap) / 3.0;
        let cy = rect.top() + 68.0;
        let ch = 76.0_f32;
        for (i, (title, badge, desc)) in defs.iter().enumerate() {
            let r = egui::Rect::from_min_size(
                egui::pos2(rect.left() + 16.0 + i as f32 * (cw + gap), cy),
                egui::vec2(cw, ch),
            );
            let selected = if i == 2 { self.warp_protocol == 2 } else { self.warp_protocol == i as u8 };
            let resp = ui.interact(r, ui.id().with(("shield_proto", i)), Sense::click());
            let p2 = ui.painter().clone();
            p2.rect_filled(r, 9.0, if selected { shield_sel_bg() } else { bg() });
            p2.rect_stroke(
                r,
                9.0,
                Stroke::new(if selected { 1.5 } else { 1.0 }, if selected { shield_sel_border() } else if resp.hovered() { shield_pill_border() } else { shield_inner_border() }),
                egui::StrokeKind::Inside,
            );
            let title_col = if i == 2 { shield_text_muted() } else { text_strong() };
            let dg = {
                let mut job = egui::text::LayoutJob::default();
                job.wrap.max_width = cw - 22.0;
                let tfm = egui::TextFormat {
                    font_id: FontId::new(11.0, FontFamily::Proportional),
                    color: if i == 2 { text_faint() } else { shield_text_body() },
                    line_height: Some(14.2),
                    ..Default::default()
                };
                job.append(desc, 0.0, tfm);
                job.wrap.max_rows = 2;
                p2.layout_job(job)
            };
            let tg = p2.layout(title.to_string(), font_semibold(12.2), title_col, cw - 62.0);
            p2.galley(egui::pos2(r.left() + 10.0, r.top() + 9.0), tg, title_col);
            let bg_g = p2.layout_no_wrap(badge.to_string(), font_semibold(8.8), shield_text_body());
            let br = egui::Rect::from_min_size(
                egui::pos2(r.right() - 8.0 - (bg_g.size().x + 9.0), r.top() + 8.0),
                egui::vec2(bg_g.size().x + 9.0, 16.0),
            );
            p2.rect_filled(br, 4.0, shield_card_bg());
            p2.galley(
                egui::pos2(br.center().x - bg_g.size().x * 0.5, br.center().y - bg_g.size().y * 0.5),
                bg_g,
                shield_text_body(),
            );
            p2.galley(egui::pos2(r.left() + 10.0, r.top() + 40.0), dg, shield_text_body());
            if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                if i <= 1 {
                    self.warp_protocol = i as u8;
                    self.show_toast(format!("WARP Protocol: {}", if i == 0 { "Автоматически (WireGuard UDP)" } else { "WireGuard (UDP)" }));
                } else {
                    self.show_toast("MASQUE (HTTP/3) пока недоступен в этой сборке — используется WireGuard (UDP).".to_string());
                }
            }
        }

        p.text(
            egui::pos2(rect.left() + 16.0, rect.top() + 155.0),
            Align2::LEFT_TOP,
            "WARP Direct использует WireGuard (UDP) через wireproxy · Auto: WARP → WireGuard VPN Pool → Direct",
            FontId::new(10.8, FontFamily::Proportional),
            shield_text_muted(),
        );
        let ref_rect = egui::Rect::from_min_size(
            egui::pos2(rect.right() - 16.0 - 62.0, rect.top() + 151.0),
            egui::vec2(62.0, 22.0),
        );
        let ref_resp = ui.interact(ref_rect, ui.id().with("shield_proto_refresh"), Sense::click());
        p.text(
            egui::pos2(ref_rect.center().x, ref_rect.center().y),
            Align2::CENTER_CENTER,
            "Обновить",
            font_semibold(10.8),
            if ref_resp.hovered() { accent_hover() } else { accent() },
        );
        if ref_resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
            self.send_refresh_warp();
        }
    }

    /// Compact status card for one of the external VPN drivers.
    fn vpn_badge(ui: &mut egui::Ui, txt: &str, col: Color32) {
        egui::Frame::NONE
            .fill(mix(card(), col, 0.16))
            .stroke(Stroke::new(1.0, mix(border(), col, 0.35)))
            .corner_radius(20)
            .inner_margin(egui::Margin::symmetric(8, 3))
            .show(ui, |ui| {
                ui.label(RichText::new(txt).size(11.0).color(mix(text_strong(), col, 0.25)));
            });
    }

    /// Compact auto-restart status cards (X-VPN / NoDramaVPN / WARP Direct).
    fn render_reset_status_sections(&mut self, ui: &mut egui::Ui, width: f32) {
        ui.label(RichText::new("Авто-перезапуск").size(12.8).strong().color(text_strong()));
        ui.add_space(6.0);
        let col_w = (width - 20.0) / 3.0;
        let mut do_x_restart = false;
        let mut do_x_select = false;
        let mut do_d_connect = false;
        let mut do_d_disconnect = false;
        let mut do_d_setup = false;
        let mut do_d_select = false;
        let mut do_w_rotate = false;
        let mut do_w_select = false;
        let mut do_w_disconnect = false;
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 10.0;
            // X-VPN
            ui.allocate_ui_with_layout(egui::vec2(col_w, 0.0), Layout::top_down(Align::Min), |ui| {
                ui.set_width(col_w);
                egui::Frame::NONE
                    .fill(card())
                    .stroke(Stroke::new(1.0, if self.shield_card == 0 { shield_sel_border() } else { border() }))
                    .corner_radius(10)
                    .inner_margin(egui::Margin::same(11))
                    .show(ui, |ui| {
                        ui.set_min_width((col_w - 24.0).max(200.0));
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("Авто-перезапуск X-VPN").size(11.8).strong().color(text_strong()));
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                let x = &self.shield.xvpn;
                                let (txt, col) = if self.shield.xvpn_busy {
                                    ("Перезапуск…", warning())
                                } else if !x.checked {
                                    ("Проверка…", text_faint())
                                } else if !x.installed {
                                    ("Не установлен", text_faint())
                                } else if x.connected {
                                    ("Подключён", success())
                                } else {
                                    ("Не подключён", warning())
                                };
                                Self::vpn_badge(ui, txt, col);
                            });
                        });
                        ui.add_space(3.0);
                        ui.label(RichText::new("Открыть X-VPN, переключить Protocol → TCP, переподключить и свернуть окно после сброса.").size(10.8).color(text_muted()));
                        ui.add_space(6.0);
                        ui.horizontal_wrapped(|ui| {
                            if ui.add_enabled(!self.shield.xvpn_busy, egui::Button::new(RichText::new("Перезапустить TCP").size(11.0))).clicked() {
                                do_x_restart = true;
                            }
                            if ui.add_enabled(self.shield_card != 0, egui::Button::new(RichText::new("Выбрать").size(11.0))).clicked() {
                                do_x_select = true;
                            }
                        });
                        ui.add_space(3.0);
                        ui.label(RichText::new(if self.shield_card == 0 { "Выбран · авто-сброс включён" } else { "Не выбран" }).size(10.2).color(text_faint()));
                    });
            });
            // NoDramaVPN
            ui.allocate_ui_with_layout(egui::vec2(col_w, 0.0), Layout::top_down(Align::Min), |ui| {
                ui.set_width(col_w);
                egui::Frame::NONE
                    .fill(card())
                    .stroke(Stroke::new(1.0, if self.shield_card == 1 { shield_sel_border() } else { border() }))
                    .corner_radius(10)
                    .inner_margin(egui::Margin::same(11))
                    .show(ui, |ui| {
                        ui.set_min_width((col_w - 24.0).max(200.0));
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("Авто-перезапуск NoDramaVPN").size(11.8).strong().color(text_strong()));
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                let d = &self.shield.drama;
                                let (txt, col) = if self.shield.drama_busy.is_some() {
                                    ("Выполняется…", warning())
                                } else if !d.checked {
                                    ("Проверка…", text_faint())
                                } else if !d.installed {
                                    ("Не установлен", text_faint())
                                } else if d.needs_setup && !d.bridge_ready {
                                    ("Нужна настройка", warning())
                                } else if d.connected {
                                    ("Подключён", success())
                                } else {
                                    ("Отключён", text_faint())
                                };
                                Self::vpn_badge(ui, txt, col);
                            });
                        });
                        ui.add_space(3.0);
                        ui.label(RichText::new("Подключить NoDramaVPN (Shadow или OpenVPN TCP, локация Auto) через помощник после сброса.").size(10.8).color(text_muted()));
                        ui.add_space(6.0);
                        ui.horizontal_wrapped(|ui| {
                            let busy = self.shield.drama_busy.is_some();
                            if ui.add_enabled(!busy && self.shield.drama.installed, egui::Button::new(RichText::new("Подключить").size(11.0))).clicked() {
                                do_d_connect = true;
                            }
                            if ui.add_enabled(!busy && (self.shield.drama.connected || self.shield.drama.running), egui::Button::new(RichText::new("Отключить").size(11.0))).clicked() {
                                do_d_disconnect = true;
                            }
                            if ui.add_enabled(!busy && self.shield.drama.installed && self.shield.drama.checked, egui::Button::new(RichText::new("Настроить").size(11.0))).clicked() {
                                do_d_setup = true;
                            }
                            if ui.add_enabled(self.shield_card != 1, egui::Button::new(RichText::new("Выбрать").size(11.0))).clicked() {
                                do_d_select = true;
                            }
                        });
                        ui.add_space(3.0);
                        ui.label(RichText::new(if self.shield_card == 1 { "Выбран · авто-сброс включён" } else { "Не выбран" }).size(10.2).color(text_faint()));
                    });
            });
            // WARP Direct
            ui.allocate_ui_with_layout(egui::vec2(col_w, 0.0), Layout::top_down(Align::Min), |ui| {
                ui.set_width(col_w);
                egui::Frame::NONE
                    .fill(card())
                    .stroke(Stroke::new(1.0, if self.shield_card == 2 { shield_sel_border() } else { border() }))
                    .corner_radius(10)
                    .inner_margin(egui::Margin::same(11))
                    .show(ui, |ui| {
                        ui.set_min_width((col_w - 24.0).max(200.0));
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("Авто-перезапуск WARP Direct").size(11.8).strong().color(text_strong()));
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                let (txt, col) = if self.old_status.busy {
                                    ("Выполняется…", warning())
                                } else if self.old_status.connected {
                                    ("Подключён", success())
                                } else {
                                    ("Не подключён", text_faint())
                                };
                                Self::vpn_badge(ui, txt, col);
                            });
                        });
                        ui.add_space(3.0);
                        ui.label(RichText::new("Новая регистрация WARP через wireproxy и чистый IP на каждом сбросе. WARP Direct V2 доступен выше.").size(10.8).color(text_muted()));
                        ui.add_space(6.0);
                        ui.horizontal_wrapped(|ui| {
                            if ui.add_enabled(!self.old_status.busy, egui::Button::new(RichText::new("Сменить IP").size(11.0))).clicked() {
                                do_w_rotate = true;
                            }
                            if ui.add_enabled(!self.old_status.busy && (self.old_status.connected || self.old_status.busy), egui::Button::new(RichText::new("Отключить").size(11.0))).clicked() {
                                do_w_disconnect = true;
                            }
                            if ui.add_enabled(self.shield_card != 2, egui::Button::new(RichText::new("Выбрать").size(11.0))).clicked() {
                                do_w_select = true;
                            }
                        });
                        ui.add_space(3.0);
                        ui.label(RichText::new(if self.shield_card == 2 { "Выбран · авто-сброс включён" } else { "Не выбран" }).size(10.2).color(text_faint()));
                    });
            });
        });
        if do_x_select {
            self.select_shield_card(0);
        }
        if do_x_restart {
            self.select_shield_card(0);
            self.send(Cmd::ShieldConnectNow);
            self.show_toast("X-VPN: перезапуск на Protocol → TCP…".to_string());
        }
        if do_d_select {
            self.select_shield_card(1);
        }
        if do_d_connect {
            self.select_shield_card(1);
            if self.shield.drama.needs_setup && !self.shield.drama.bridge_ready {
                self.send(Cmd::DramaSetup);
                self.show_toast("NoDramaVPN: разовая настройка — подтвердите запрос администратора Windows…".to_string());
            } else {
                self.send(Cmd::ShieldConnectNow);
                self.show_toast("NoDramaVPN: подключаюсь…".to_string());
            }
        }
        if do_d_disconnect {
            self.send(Cmd::ShieldDisconnect);
        }
        if do_d_setup {
            self.send(Cmd::DramaSetup);
            self.show_toast("NoDramaVPN: разовая настройка — подтвердите запрос администратора Windows…".to_string());
        }
        if do_w_select {
            self.select_shield_card(2);
        }
        if do_w_rotate {
            self.select_shield_card(2);
            self.send(Cmd::WarpOldConnect { new_profile: true });
            self.show_toast("WARP Direct: новая регистрация WARP…".to_string());
        }
        if do_w_disconnect {
            self.send(Cmd::WarpOldDisconnect);
        }
    }

    fn render_simple_limits(&mut self, ui: &mut egui::Ui, width: f32) {
        let resets = self
            .v2_status
            .v2
            .as_ref()
            .map(|v| {
                v.history
                    .iter()
                    .filter(|h| h.get("at").and_then(|x| x.as_u64()).unwrap_or(0) > 0)
                    .count()
            })
            .unwrap_or(0);
        egui::Frame::NONE
            .fill(card())
            .stroke(Stroke::new(1.0, border()))
            .corner_radius(12)
            .inner_margin(egui::Margin::same(14))
            .show(ui, |ui| {
                ui.set_min_width((width - 30.0).max(300.0));
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Лимиты OpenCode").size(13.0).strong().color(text_strong()));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(RichText::new(format!("Записей о смене маршрута: {resets}")).size(11.0).color(text_muted()));
                    });
                });
                ui.label(RichText::new("Auto (WARP + WireGuard) соблюдает лимит ротаций и паузу, чтобы не расходовать WARP-регистрации впустую.").size(11.2).color(text_muted()));
                ui.add_space(6.0);
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new("Max Rotations / Hour").size(11.5).color(text_muted()));
                    ui.add(egui::DragValue::new(&mut self.shield_max_rotations).range(1..=200).speed(1));
                    ui.add_space(14.0);
                    ui.label(RichText::new("Auto Cooldown (sec)").size(11.5).color(text_muted()));
                    ui.add(egui::DragValue::new(&mut self.shield_cooldown).range(0..=300).speed(1));
                    ui.add_space(14.0);
                    for (i, label) in ["Metered AI hosts", "All AI hosts", "Custom hosts"].iter().enumerate() {
                        if ui.selectable_label(self.shield_scope == i, RichText::new(*label).size(11.2)).clicked() {
                            self.shield_scope = i;
                        }
                    }
                });
            });
    }

    /// Advanced view: hero, feature strip, tabs and the selected tab body.
    fn render_shield_advanced(&mut self, ui: &mut egui::Ui, width: f32) {
        self.render_shield_hero(ui, width);
        ui.add_space(10.0);

        // ---- Feature strip
        let mut auto_rot = self.settings.auto_on_limit;
        let mut auto_res = self.settings.auto_resume;
        let mut settings_changed = false;
        egui::Frame::NONE
            .fill(card())
            .stroke(Stroke::new(1.0, border()))
            .corner_radius(10)
            .inner_margin(egui::Margin::symmetric(12, 8))
            .show(ui, |ui| {
                ui.set_min_width((width - 26.0).max(300.0));
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = 18.0;
                    ui.checkbox(&mut self.shield_egress_enabled, RichText::new("Egress Routing").size(11.8).color(text_strong()));
                    if ui.checkbox(&mut auto_rot, RichText::new("Auto-Rotate on Limit").size(11.8).color(text_strong())).changed() {
                        settings_changed = true;
                    }
                    if ui.checkbox(&mut auto_res, RichText::new("Auto-Resume Chat").size(11.8).color(text_strong())).changed() {
                        settings_changed = true;
                    }
                    ui.checkbox(&mut self.shield_rotate_identity, RichText::new("Rotate Wire Identity").size(11.8).color(text_strong()));
                });
            });
        if settings_changed {
            self.settings.auto_on_limit = auto_rot;
            self.settings.auto_resume = auto_res;
            self.send(Cmd::WarpV2SaveSettings(self.settings.clone()));
        }
        ui.add_space(10.0);

        // ---- Tabs
        let wg_count = crate::warp::load_wireguard_pool().len();
        let log_count = self.v2_status.v2.as_ref().map(|v| v.history.len()).unwrap_or(0);
        let tabs = [
            "Overview & Chain".to_string(),
            format!("VPN & SSH ({wg_count})"),
            "Cloudflare Proxy (0)".to_string(),
            "Proxy Pool & Tor (0)".to_string(),
            format!("Activity Log ({log_count})"),
        ];
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = egui::vec2(6.0, 4.0);
            for (i, label) in tabs.iter().enumerate() {
                let active = self.shield_tab == i;
                let btn = egui::Button::new(
                    RichText::new(label)
                        .size(11.8)
                        .color(if active { text_strong() } else { text_muted() }),
                )
                .fill(if active { shield_pill_bg() } else { Color32::TRANSPARENT })
                .stroke(if active {
                    Stroke::new(1.0, shield_sel_border())
                } else {
                    Stroke::NONE
                })
                .corner_radius(8);
                if ui.add(btn).clicked() {
                    self.shield_tab = i;
                }
            }
        });
        ui.add_space(10.0);

        match self.shield_tab {
            0 => self.render_shield_overview(ui, width),
            1 => self.render_shield_vpn_tab(ui, width),
            2 => self.render_shield_proxy_tab(ui, width),
            3 => self.render_shield_pool_tab(ui, width),
            _ => self.render_shield_log_tab(ui, width),
        }
    }

    fn render_shield_overview(&mut self, ui: &mut egui::Ui, width: f32) {
        let wg = crate::warp::load_wireguard_pool();
        let wg_badge = if wg.is_empty() {
            "No .conf added".to_string()
        } else {
            format!("{} .conf", wg.len())
        };
        let defs: Vec<(&str, String, &str, Option<u8>)> = vec![
            ("X-VPN + Auto Reset", "TCP".into(), "Restarts X-VPN on Protocol → TCP after each reset.", Some(0)),
            ("NoDramaVPN + Auto Reset", "NoDrama".into(), "Reconnects NoDramaVPN (Shadow / OpenVPN TCP, Auto).", Some(1)),
            ("WARP Direct + Auto Reset", "WARP".into(), "Classic wireproxy WARP profile with fresh registration.", Some(2)),
            ("Auto (WARP + WireGuard)", "Auto · Best".into(), "Uses Cloudflare WARP + WireGuard first, then automatically fails over to the next route if unavailable or limited.", Some(3)),
            ("WARP Direct V2 + Auto Reset", "V2 · UA".into(), "Fresh WARP IP with probe verification and used-IP ledger.", Some(4)),
            ("WireGuard VPN Pool", wg_badge, "Private WireGuard VPN profiles imported from .conf files.", None),
            ("SSH Dynamic Tunnels", "ssh Ready".into(), "Route via your own SSH server or VPS tunnel.", None),
            ("Cloudflare Worker Proxy", "Not configured".into(), "Route via a Cloudflare Edge Worker relay.", None),
            ("Cloudflare WARP", "Not installed".into(), "Fast Cloudflare WARP privacy tunnel on this PC.", None),
            ("HTTP / SOCKS5 Pool", "Empty pool".into(), "Rotate through custom HTTP / SOCKS5 proxies.", None),
            ("Tor Circuit", "Bundled".into(), "Built-in private Tor routing (no extra install needed).", None),
            ("Direct Egress", "Always ready".into(), "Normal direct internet connection without routing.", Some(5)),
        ];
        let (rect, _) = ui.allocate_exact_size(egui::vec2(width, 54.0), Sense::hover());
        {
            let p = ui.painter().clone();
            p.text(egui::pos2(rect.left(), rect.top()), Align2::LEFT_TOP, "Routing Mode", font_semibold(13.0), text_strong());
            p.text(
                egui::pos2(rect.left(), rect.top() + 22.0),
                Align2::LEFT_TOP,
                "Select how DR1XXCode routes requests. Auto (WARP + WireGuard) works best for avoiding limits.",
                FontId::new(11.6, FontFamily::Proportional),
                shield_text_muted(),
            );
        }
        let gap = 10.0_f32;
        let cw = (width - 2.0 * gap) / 3.0;
        let ch = 82.0_f32;
        let rows = 4.0_f32;
        let (grid_rect, _) = ui.allocate_exact_size(egui::vec2(width, rows * ch + 3.0 * gap), Sense::hover());
        let mut card_action: Option<u8> = None;
        for (i, (title, badge, desc, action)) in defs.iter().enumerate() {
            let col = i % 3;
            let row = i / 3;
            let r = egui::Rect::from_min_size(
                egui::pos2(grid_rect.left() + col as f32 * (cw + gap), grid_rect.top() + row as f32 * (ch + gap)),
                egui::vec2(cw, ch),
            );
            let selected = action.map(|a| self.shield_card == a).unwrap_or(false);
            let informational = action.is_none();
            let resp = ui.interact(r, ui.id().with(("shield_adv_card", i)), Sense::click());
            let p = ui.painter().clone();
            p.rect_filled(
                r,
                10.0,
                if selected {
                    shield_sel_bg()
                } else if informational {
                    mix(bg(), shield_card_bg(), 0.42)
                } else if resp.hovered() {
                    mix(bg(), text_strong(), 0.035)
                } else {
                    bg()
                },
            );
            p.rect_stroke(
                r,
                10.0,
                Stroke::new(
                    if selected { 1.5 } else { 1.0 },
                    if selected {
                        shield_sel_border()
                    } else if resp.hovered() && !informational {
                        shield_pill_border()
                    } else {
                        shield_inner_border()
                    },
                ),
                egui::StrokeKind::Inside,
            );
            let title_col = if informational { shield_text_muted() } else { text_strong() };
            let desc_col = if informational { text_faint() } else { shield_text_body() };
            let tg = p.layout_no_wrap(title.to_string(), font_semibold(11.8), title_col);
            p.galley(egui::pos2(r.left() + 10.0, r.top() + 9.5), tg, title_col);
            let bg_g = p.layout_no_wrap(badge.clone(), font_semibold(8.9), if selected { text_strong() } else { shield_text_body() });
            let badge_rect = egui::Rect::from_min_size(
                egui::pos2(r.right() - 8.0 - (bg_g.size().x + 10.0), r.top() + 8.0),
                egui::vec2(bg_g.size().x + 10.0, 17.0),
            );
            p.rect_filled(badge_rect, 5.0, if selected { shield_pill_bg() } else { shield_card_bg() });
            p.galley(
                egui::pos2(badge_rect.center().x - bg_g.size().x * 0.5, badge_rect.center().y - bg_g.size().y * 0.5),
                bg_g,
                shield_text_body(),
            );
            let mut job = egui::text::LayoutJob::default();
            job.wrap.max_width = cw - 20.0;
            job.append(
                desc,
                0.0,
                egui::TextFormat {
                    font_id: FontId::new(10.6, FontFamily::Proportional),
                    color: desc_col,
                    line_height: Some(14.0),
                    ..Default::default()
                },
            );
            job.wrap.max_rows = 2;
            let dg = p.layout_job(job);
            p.galley(egui::pos2(r.left() + 10.0, r.top() + 38.0), dg, desc_col);
            if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                if let Some(a) = action {
                    card_action = Some(*a);
                } else if i == 5 {
                    self.show_toast(format!(
                        "WireGuard VPN Pool: {}. Положите .conf в {}",
                        if wg.is_empty() { "профилей нет".to_string() } else { format!("профилей: {}", wg.len()) },
                        crate::warp::wireguard_dir().display()
                    ));
                } else {
                    self.show_toast("Этот внешний маршрут не настроен в данной сборке.".to_string());
                }
            }
        }
        if let Some(a) = card_action {
            if self.shield_card != a {
                self.select_shield_card(a);
            }
        }

        ui.add_space(12.0);
        let col_w = (width - 16.0) * 0.5;
        let mut move_up: Option<usize> = None;
        let mut move_down: Option<usize> = None;
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 16.0;
            ui.allocate_ui_with_layout(egui::vec2(col_w, 0.0), Layout::top_down(Align::Min), |ui| {
                ui.set_width(col_w);
                egui::Frame::NONE
                    .fill(card())
                    .stroke(Stroke::new(1.0, border()))
                    .corner_radius(12)
                    .inner_margin(egui::Margin::same(12))
                    .show(ui, |ui| {
                        ui.set_min_width((col_w - 26.0).max(240.0));
                        ui.label(RichText::new("Failover Order").size(12.5).strong().color(text_strong()));
                        ui.label(RichText::new("Auto tries these routes from top to bottom. Use arrows to reorder.").size(10.6).color(text_muted()));
                        ui.add_space(6.0);
                        let n = self.shield_failover.len();
                        for i in 0..n {
                            let id = self.shield_failover[i].clone();
                            egui::Frame::NONE
                                .fill(bg())
                                .stroke(Stroke::new(1.0, shield_inner_border()))
                                .corner_radius(8)
                                .inner_margin(egui::Margin::symmetric(9, 5))
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        let num_g = format!("{}", i + 1);
                                        egui::Frame::NONE
                                            .fill(shield_pill_bg())
                                            .corner_radius(5)
                                            .inner_margin(egui::Margin::symmetric(5, 1))
                                            .show(ui, |ui| {
                                                ui.label(RichText::new(num_g).size(10.0).color(text_muted()));
                                            });
                                        ui.vertical(|ui| {
                                            ui.spacing_mut().item_spacing.y = 0.0;
                                            ui.label(RichText::new(failover_label(&id)).size(11.6).strong().color(text_strong()));
                                            ui.label(RichText::new(failover_sub(&id)).size(9.6).color(text_faint()));
                                        });
                                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                            if ui.add_enabled(i + 1 < n, egui::Button::new(RichText::new("↓").size(12.0)).frame(false)).clicked() {
                                                move_down = Some(i);
                                            }
                                            if ui.add_enabled(i > 0, egui::Button::new(RichText::new("↑").size(12.0)).frame(false)).clicked() {
                                                move_up = Some(i);
                                            }
                                        });
                                    });
                                });
                            ui.add_space(4.0);
                        }
                    });
            });
            ui.allocate_ui_with_layout(egui::vec2(col_w, 0.0), Layout::top_down(Align::Min), |ui| {
                ui.set_width(col_w);
                egui::Frame::NONE
                    .fill(card())
                    .stroke(Stroke::new(1.0, border()))
                    .corner_radius(12)
                    .inner_margin(egui::Margin::same(12))
                    .show(ui, |ui| {
                        ui.set_min_width((col_w - 26.0).max(240.0));
                        ui.label(RichText::new("Metered AI Hosts (opencode.ai, codebuff.com, freebuff.co…)").size(11.4).strong().color(text_strong()));
                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                ui.label(RichText::new("Max Rotations / Hour").size(10.8).color(text_muted()));
                                ui.add(egui::DragValue::new(&mut self.shield_max_rotations).range(1..=200).speed(1));
                            });
                            ui.add_space(16.0);
                            ui.vertical(|ui| {
                                ui.label(RichText::new("Auto Cooldown (sec)").size(10.8).color(text_muted()));
                                ui.add(egui::DragValue::new(&mut self.shield_cooldown).range(0..=300).speed(1));
                            });
                        });
                        ui.add_space(8.0);
                        ui.label(RichText::new("Target Scope").size(10.8).color(text_muted()));
                        ui.horizontal_wrapped(|ui| {
                            for (i, label) in ["Metered AI hosts", "All AI hosts", "Custom hosts"].iter().enumerate() {
                                if ui.selectable_label(self.shield_scope == i, RichText::new(*label).size(11.0)).clicked() {
                                    self.shield_scope = i;
                                }
                            }
                        });
                        ui.add_space(8.0);
                        ui.label(
                            RichText::new(format!(
                                "Active route: {}. Auto failover: WARP → WireGuard VPN Pool → Direct. WireGuard profiles: {}.",
                                shield_card_name(self.shield_card),
                                if wg.is_empty() { "нет .conf".to_string() } else { format!("{}", wg.len()) }
                            ))
                            .size(10.6)
                            .color(shield_text_muted()),
                        );
                    });
            });
        });
        if let Some(i) = move_up {
            if i > 0 && i < self.shield_failover.len() {
                self.shield_failover.swap(i - 1, i);
            }
        }
        if let Some(i) = move_down {
            if i + 1 < self.shield_failover.len() {
                self.shield_failover.swap(i, i + 1);
            }
        }
    }

    fn render_shield_vpn_tab(&mut self, ui: &mut egui::Ui, width: f32) {
        self.render_vpn_advanced(ui, width);
        ui.add_space(10.0);
        let col_w = (width - 16.0) * 0.5;
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 16.0;
            ui.vertical(|ui| {
                ui.set_width(col_w);
                self.render_old_card(ui);
            });
            ui.vertical(|ui| {
                ui.set_width(col_w);
                self.render_v2_card(ui);
            });
        });
        ui.add_space(10.0);

        let st_v2 = self.v2_status.clone();
        let pool = crate::warp::load_wireguard_pool();
        let mut do_auto = false;
        let mut do_cancel = false;
        let mut do_refresh = false;
        egui::Frame::NONE
            .fill(card())
            .stroke(Stroke::new(1.0, if self.shield_card == 3 { shield_sel_border() } else { border() }))
            .corner_radius(14)
            .inner_margin(egui::Margin::same(14))
            .show(ui, |ui| {
                ui.set_min_width((width - 30.0).max(280.0));
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Auto (WARP + WireGuard)").size(16.0).strong().color(text_strong()));
                    ui.label(RichText::new("failover").size(10.5).color(accent()));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        Self::vpn_badge(
                            ui,
                            if st_v2.busy { "Выполняется…" } else if st_v2.connected { "Подключён" } else { "Не подключён" },
                            if st_v2.busy { warning() } else if st_v2.connected { success() } else { text_faint() },
                        );
                    });
                });
                ui.add_space(4.0);
                ui.label(
                    RichText::new("Uses Cloudflare WARP + WireGuard first, then automatically fails over to the next route if unavailable or limited.")
                        .size(12.0)
                        .color(text_muted()),
                );
                ui.add_space(6.0);
                ui.label(
                    RichText::new(format!(
                        "Цепочка: Cloudflare WARP (новый IP + probe) → WireGuard VPN Pool ({}) → прямой маршрут. Профили: {}",
                        if pool.is_empty() { "пусто".to_string() } else { format!("{} .conf", pool.len()) },
                        crate::warp::wireguard_dir().display()
                    ))
                    .size(11.0)
                    .color(text_faint()),
                );
                if st_v2.busy || st_v2.error.is_some() {
                    ui.add_space(6.0);
                    self.render_progress_box(ui, &st_v2, true);
                }
                ui.add_space(8.0);
                ui.horizontal_wrapped(|ui| {
                    if st_v2.busy {
                        if ui.add(egui::Button::new(RichText::new("Остановить").size(12.5).strong()).fill(mix(card2(), warning(), 0.22))).clicked() {
                            do_cancel = true;
                        }
                    } else if ui.add_enabled(self.engine_ok, egui::Button::new(RichText::new("Сменить маршрут").size(12.5).strong())).clicked() {
                        do_auto = true;
                    }
                    if ui.button(RichText::new("Обновить").size(12.5)).clicked() {
                        do_refresh = true;
                    }
                });
                if !pool.is_empty() {
                    ui.add_space(6.0);
                    ui.label(
                        RichText::new(format!("WireGuard VPN Pool: {}", pool.iter().map(|p| p.name.clone()).collect::<Vec<_>>().join(", ")))
                            .size(10.8)
                            .color(shield_text_muted()),
                    );
                }
            });
        if do_cancel {
            self.send(Cmd::WarpV2Cancel);
        }
        if do_refresh {
            self.send_refresh_warp();
        }
        if do_auto {
            self.select_shield_card(3);
            self.send(Cmd::ShieldResetNow);
            self.show_toast("Auto (WARP + WireGuard): смена маршрута…".to_string());
        }
    }

    fn render_shield_proxy_tab(&mut self, ui: &mut egui::Ui, width: f32) {
        let mut do_warp = false;
        egui::Frame::NONE
            .fill(card())
            .stroke(Stroke::new(1.0, border()))
            .corner_radius(12)
            .inner_margin(egui::Margin::same(14))
            .show(ui, |ui| {
                ui.set_min_width((width - 30.0).max(280.0));
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Cloudflare Worker Proxy").size(14.8).strong().color(text_strong()));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        Self::vpn_badge(ui, "Not configured", text_faint());
                    });
                });
                ui.add_space(4.0);
                ui.label(RichText::new("Route via a Cloudflare Edge Worker relay. В этой сборке Worker-релей не настроен; используйте встроенный WARP Direct или Auto.").size(11.8).color(text_muted()));
            });
        ui.add_space(10.0);
        egui::Frame::NONE
            .fill(card())
            .stroke(Stroke::new(1.0, border()))
            .corner_radius(12)
            .inner_margin(egui::Margin::same(14))
            .show(ui, |ui| {
                ui.set_min_width((width - 30.0).max(280.0));
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Cloudflare WARP").size(14.8).strong().color(text_strong()));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        Self::vpn_badge(ui, if self.old_status.connected { "WARP Direct активен" } else { "Built-in wireproxy" }, if self.old_status.connected { success() } else { accent() });
                    });
                });
                ui.add_space(4.0);
                ui.label(RichText::new("Внешний клиент Cloudflare WARP не требуется: встроенный WARP Direct поднимает туннель через wireproxy и сам переключает egress движка.").size(11.8).color(text_muted()));
                ui.add_space(6.0);
                if ui.button(RichText::new("Открыть WARP Direct").size(12.0)).clicked() {
                    do_warp = true;
                }
            });
        if do_warp {
            self.select_shield_card(2);
            self.shield_tab = 1;
        }
    }

    fn render_shield_pool_tab(&mut self, ui: &mut egui::Ui, width: f32) {
        let pool = crate::warp::load_wireguard_pool();
        let mut do_refresh = false;
        egui::Frame::NONE
            .fill(card())
            .stroke(Stroke::new(1.0, border()))
            .corner_radius(12)
            .inner_margin(egui::Margin::same(14))
            .show(ui, |ui| {
                ui.set_min_width((width - 30.0).max(280.0));
                ui.horizontal(|ui| {
                    ui.label(RichText::new("WireGuard VPN Pool").size(14.8).strong().color(text_strong()));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        Self::vpn_badge(
                            ui,
                            if pool.is_empty() { "No .conf added" } else { "Profiles ready" },
                            if pool.is_empty() { text_faint() } else { success() },
                        );
                    });
                });
                ui.add_space(4.0);
                ui.label(RichText::new("Стандартные wg-quick .conf файлы. Auto (WARP + WireGuard) перебирает их, если Cloudflare WARP недоступен или все WARP IP лимитированы.").size(11.8).color(text_muted()));
                ui.add_space(5.0);
                egui::Frame::NONE
                    .fill(code_bg())
                    .stroke(Stroke::new(1.0, border()))
                    .corner_radius(8)
                    .inner_margin(egui::Margin::same(8))
                    .show(ui, |ui| {
                        ui.set_min_width((width - 50.0).max(240.0));
                        ui.label(RichText::new(format!("Папка профилей: {}", crate::warp::wireguard_dir().display())).size(10.8).color(text_muted()));
                        for p in &pool {
                            ui.label(RichText::new(format!("• {} · {} · {}", p.name, p.profile.address, p.profile.endpoint)).size(10.8).color(text_strong()));
                        }
                        if pool.is_empty() {
                            ui.label(RichText::new("Профили не найдены — при отказе WARP Auto перейдёт на прямой маршрут.").size(10.8).color(text_faint()));
                        }
                    });
                ui.add_space(6.0);
                if ui.button(RichText::new("Обновить").size(12.0)).clicked() {
                    do_refresh = true;
                }
            });
        if do_refresh {
            self.send_refresh_warp();
        }
        ui.add_space(10.0);
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 12.0;
            let cw = (width - 12.0) * 0.5;
            ui.allocate_ui_with_layout(egui::vec2(cw, 0.0), Layout::top_down(Align::Min), |ui| {
                ui.set_width(cw);
                egui::Frame::NONE.fill(card()).stroke(Stroke::new(1.0, border())).corner_radius(12).inner_margin(egui::Margin::same(12)).show(ui, |ui| {
                    ui.set_min_width((cw - 26.0).max(220.0));
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("HTTP / SOCKS5 Pool").size(12.8).strong().color(text_strong()));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| { Self::vpn_badge(ui, "Empty pool", text_faint()); });
                    });
                    ui.label(RichText::new("Rotate through custom HTTP / SOCKS5 proxies. Пользовательские прокси не добавлены.").size(11.0).color(text_muted()));
                });
            });
            ui.allocate_ui_with_layout(egui::vec2(cw, 0.0), Layout::top_down(Align::Min), |ui| {
                ui.set_width(cw);
                egui::Frame::NONE.fill(card()).stroke(Stroke::new(1.0, border())).corner_radius(12).inner_margin(egui::Margin::same(12)).show(ui, |ui| {
                    ui.set_min_width((cw - 26.0).max(220.0));
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Tor Circuit").size(12.8).strong().color(text_strong()));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| { Self::vpn_badge(ui, "Bundled", accent()); });
                    });
                    ui.label(RichText::new("Built-in private Tor routing (no extra install needed). Резервный маршрут для будущих конфигураций.").size(11.0).color(text_muted()));
                });
            });
        });
    }

    fn render_shield_log_tab(&mut self, ui: &mut egui::Ui, width: f32) {
        let st_v2 = self.v2_status.clone();
        let v2 = st_v2.v2.clone().unwrap_or_default();
        let mut do_refresh = false;
        egui::Frame::NONE
            .fill(card())
            .stroke(Stroke::new(1.0, border()))
            .corner_radius(12)
            .inner_margin(egui::Margin::same(14))
            .show(ui, |ui| {
                ui.set_min_width((width - 30.0).max(280.0));
                ui.horizontal(|ui| {
                    ui.label(RichText::new(format!("Activity Log ({})", v2.history.len())).size(13.2).strong().color(text_strong()));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.button(RichText::new("Обновить").size(11.5)).clicked() {
                            do_refresh = true;
                        }
                    });
                });
                ui.add_space(6.0);
                if v2.history.is_empty() {
                    ui.label(RichText::new("Пока нет записей о смене маршрута.").size(11.5).color(text_faint()));
                } else {
                    egui::ScrollArea::vertical().id_salt("shield_log_scroll").max_height(210.0).show(ui, |ui| {
                        for h in &v2.history {
                            let ok = h.get("ok").and_then(|v| v.as_bool()).unwrap_or(false);
                            let ip = h.get("ip").and_then(|v| v.as_str()).unwrap_or("—");
                            let note = h.get("note").and_then(|v| v.as_str()).unwrap_or("");
                            let at = h.get("at").and_then(|v| v.as_u64()).unwrap_or(0);
                            ui.horizontal_wrapped(|ui| {
                                ui.label(RichText::new("●").size(9.0).color(if ok { success() } else { warning() }));
                                ui.label(RichText::new(format!("{} · {}", shield_age(at), ip)).monospace().size(10.8).color(text_strong()));
                                ui.label(RichText::new(note).size(10.6).color(text_faint()));
                            });
                        }
                    });
                }
                if let Some(err) = st_v2.error.as_ref().filter(|e| !e.is_empty()) {
                    ui.add_space(6.0);
                    ui.label(RichText::new(format!("Последняя ошибка: {err}")).size(11.0).color(mix(text_strong(), danger(), 0.25)));
                }
            });
        if do_refresh {
            self.send_refresh_warp();
        }
    }

    fn render_vpn_advanced(&mut self, ui: &mut egui::Ui, width: f32) {
        let col_w = (width - 16.0) * 0.5;
        let mut x_action: Option<&'static str> = None;
        let mut d_action: Option<&'static str> = None;
        let x = self.shield.xvpn.clone();
        let d = self.shield.drama.clone();
        let x_busy = self.shield.xvpn_busy;
        let d_busy = self.shield.drama_busy.clone();
        let x_err = self.shield.xvpn_error.clone();
        let d_err = self.shield.drama_error.clone();
        let x_selected = self.shield_card == 0;
        let d_selected = self.shield_card == 1;
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 16.0;
            // ---------------- X-VPN
            ui.vertical(|ui| {
                ui.set_width(col_w);
                egui::Frame::NONE
                    .fill(card())
                    .stroke(Stroke::new(
                        1.0,
                        if x_selected { mix(border(), accent(), 0.45) } else { border() },
                    ))
                    .corner_radius(14)
                    .inner_margin(egui::Margin::same(14))
                    .show(ui, |ui| {
                        ui.set_min_width((ui.available_width() - 2.0).max(240.0));
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("X-VPN").size(17.0).strong().color(text_strong()));
                            ui.label(RichText::new("TCP").size(10.5).color(text_muted()));
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                let (txt, col) = if x_busy {
                                    ("Перезапуск…", warning())
                                } else if !x.checked {
                                    ("Проверка…", text_faint())
                                } else if !x.installed {
                                    ("Не установлен", text_faint())
                                } else if x.connected {
                                    ("Подключён", success())
                                } else if x.running {
                                    ("Не подключён", warning())
                                } else {
                                    ("Не запущен", text_faint())
                                };
                                Self::vpn_badge(ui, txt, col);
                            });
                        });
                        ui.add_space(4.0);
                        ui.label(
                            RichText::new("Перезапускает X-VPN на Protocol → TCP через UI Automation и продолжает чат при лимите бесплатной модели.")
                                .size(12.0)
                                .color(text_muted()),
                        );
                        ui.add_space(8.0);
                        egui::Frame::NONE
                            .fill(code_bg())
                            .stroke(Stroke::new(1.0, border()))
                            .corner_radius(8)
                            .inner_margin(egui::Margin::same(8))
                            .show(ui, |ui| {
                                ui.set_min_width((ui.available_width() - 2.0).max(180.0));
                                ui.label(
                                    RichText::new(format!(
                                        "Установлен: {} · запущен: {} · подключён: {}{}",
                                        if x.checked { if x.installed { "да" } else { "нет" } } else { "?" },
                                        if x.checked { if x.running { "да" } else { "нет" } } else { "?" },
                                        if x.checked { if x.connected { "да" } else { "нет" } } else { "?" },
                                        x.protocol
                                            .as_ref()
                                            .map(|p| format!(" · Protocol: {p}"))
                                            .unwrap_or_default()
                                    ))
                                    .size(11.0)
                                    .color(text_muted()),
                                );
                                for step in x.steps.iter().rev().take(4) {
                                    ui.label(RichText::new(format!("• {step}")).size(10.6).color(text_faint()));
                                }
                            });
                        if let Some(err) = x_err.as_ref().filter(|e| !e.is_empty()) {
                            ui.add_space(4.0);
                            ui.label(RichText::new(format!("Ошибка: {err}")).size(11.5).color(mix(text_strong(), danger(), 0.25)));
                        }
                        ui.add_space(8.0);
                        ui.horizontal_wrapped(|ui| {
                            if ui
                                .add_enabled(!x_busy, egui::Button::new(RichText::new("Перезапустить (TCP)").size(12.8)))
                                .clicked()
                            {
                                x_action = Some("restart");
                            }
                            if ui
                                .add_enabled(!x_busy && self.shield_card != 0, egui::Button::new(RichText::new("Сделать активным").size(12.8)))
                                .clicked()
                            {
                                x_action = Some("select");
                            }
                            if ui.button(RichText::new("Обновить").size(12.8)).clicked() {
                                x_action = Some("refresh");
                            }
                        });
                        ui.add_space(6.0);
                        ui.label(
                            RichText::new("X-VPN: мост %LOCALAPPDATA%\\DR1XXCode\\shield\\ollie-xvpn-bridge.ps1")
                                .size(10.5)
                                .color(text_faint()),
                        );
                    });
            });
            // ---------------- NoDramaVPN
            ui.vertical(|ui| {
                ui.set_width(col_w);
                egui::Frame::NONE
                    .fill(card())
                    .stroke(Stroke::new(
                        1.0,
                        if d_selected { mix(border(), accent(), 0.45) } else { border() },
                    ))
                    .corner_radius(14)
                    .inner_margin(egui::Margin::same(14))
                    .show(ui, |ui| {
                        ui.set_min_width((ui.available_width() - 2.0).max(240.0));
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("NoDramaVPN").size(17.0).strong().color(text_strong()));
                            ui.label(RichText::new("Shadow / OpenVPN TCP").size(10.5).color(text_muted()));
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                let (txt, col) = match d_busy.as_deref() {
                                    Some("connect") => ("Подключаю…", warning()),
                                    Some("disconnect") => ("Отключаю…", warning()),
                                    Some("setup") => ("Настраиваю…", warning()),
                                    _ => {
                                        if !d.checked {
                                            ("Проверка…", text_faint())
                                        } else if !d.installed {
                                            ("Не установлен", text_faint())
                                        } else if d.needs_setup && !d.bridge_ready {
                                            ("Нужна настройка", warning())
                                        } else if d.connected {
                                            ("Подключён", success())
                                        } else if d.connecting {
                                            ("Подключается…", warning())
                                        } else {
                                            ("Отключён", text_faint())
                                        }
                                    }
                                };
                                Self::vpn_badge(ui, txt, col);
                            });
                        });
                        ui.add_space(4.0);
                        ui.label(
                            RichText::new("Подключает NoDramaVPN (Shadow или OpenVPN TCP, локация Auto) через привилегированный помощник и продолжает чат при лимите.")
                                .size(12.0)
                                .color(text_muted()),
                        );
                        ui.add_space(8.0);
                        egui::Frame::NONE
                            .fill(code_bg())
                            .stroke(Stroke::new(1.0, border()))
                            .corner_radius(8)
                            .inner_margin(egui::Margin::same(8))
                            .show(ui, |ui| {
                                ui.set_min_width((ui.available_width() - 2.0).max(180.0));
                                ui.label(
                                    RichText::new(format!(
                                        "Установлен: {} · запущен: {} · подключён: {}{}{}",
                                        if d.checked { if d.installed { "да" } else { "нет" } } else { "?" },
                                        if d.checked { if d.running { "да" } else { "нет" } } else { "?" },
                                        if d.checked { if d.connected { "да" } else { "нет" } } else { "?" },
                                        d.protocol.as_ref().map(|p| format!(" · протокол: {p}")).unwrap_or_default(),
                                        d.server_name.as_ref().map(|s| format!(" · {s}")).unwrap_or_default()
                                    ))
                                    .size(11.0)
                                    .color(text_muted()),
                                );
                                for step in d.steps.iter().rev().take(4) {
                                    ui.label(RichText::new(format!("• {step}")).size(10.6).color(text_faint()));
                                }
                            });
                        if let Some(err) = d_err.as_ref().filter(|e| !e.is_empty()) {
                            ui.add_space(4.0);
                            ui.label(RichText::new(format!("Ошибка: {err}")).size(11.5).color(mix(text_strong(), danger(), 0.25)));
                        }
                        ui.add_space(8.0);
                        ui.horizontal_wrapped(|ui| {
                            let busy = d_busy.is_some();
                            if ui
                                .add_enabled(!busy && d.installed, egui::Button::new(RichText::new("Подключить").size(12.8)))
                                .clicked()
                            {
                                d_action = Some("connect");
                            }
                            if ui
                                .add_enabled(!busy && (d.connected || d.running), egui::Button::new(RichText::new("Отключить").size(12.8)))
                                .clicked()
                            {
                                d_action = Some("disconnect");
                            }
                            if ui
                                .add_enabled(!busy && d.installed && d.checked, egui::Button::new(RichText::new("Настроить").size(12.8)))
                                .on_hover_text("Разовая настройка помощника (запрос прав администратора Windows)")
                                .clicked()
                            {
                                d_action = Some("setup");
                            }
                            if ui.button(RichText::new("Обновить").size(12.8)).clicked() {
                                d_action = Some("refresh");
                            }
                        });
                        ui.add_space(6.0);
                        ui.label(
                            RichText::new("NoDramaVPN: helper 127.0.0.1:47658 · задача OllieEcodeDramaBridge · %LOCALAPPDATA%\\DR1XXCode\\shield")
                                .size(10.5)
                                .color(text_faint()),
                        );
                    });
            });
        });
        if let Some(a) = x_action {
            match a {
                "restart" => {
                    self.shield_card = 0;
                    self.shield.mode = "xvpn".to_string();
                    self.send(Cmd::ShieldSetMode("xvpn".to_string()));
                    self.send(Cmd::ShieldConnectNow);
                    self.show_toast("X-VPN: перезапуск на Protocol → TCP…".to_string());
                }
                "select" => self.select_shield_card(0),
                "refresh" => self.send(Cmd::RefreshWarp),
                _ => {}
            }
        }
        if let Some(a) = d_action {
            match a {
                "connect" => {
                    self.shield_card = 1;
                    self.shield.mode = "nodrama".to_string();
                    self.send(Cmd::ShieldSetMode("nodrama".to_string()));
                    if d.needs_setup && !d.bridge_ready {
                        self.send(Cmd::DramaSetup);
                        self.show_toast("NoDramaVPN: разовая настройка — подтвердите запрос администратора Windows…".to_string());
                    } else {
                        self.send(Cmd::ShieldConnectNow);
                        self.show_toast("NoDramaVPN: подключаюсь…".to_string());
                    }
                }
                "disconnect" => {
                    self.shield_card = 1;
                    self.shield.mode = "nodrama".to_string();
                    self.send(Cmd::ShieldSetMode("nodrama".to_string()));
                    self.send(Cmd::ShieldDisconnect);
                }
                "setup" => {
                    self.send(Cmd::DramaSetup);
                    self.show_toast("NoDramaVPN: разовая настройка — подтвердите запрос администратора Windows…".to_string());
                }
                "refresh" => self.send(Cmd::RefreshWarp),
                _ => {}
            }
        }
    }

    fn render_old_card(&mut self, ui: &mut egui::Ui) {
        let st = self.old_status.clone();
        egui::Frame::NONE
            .fill(card())
            .stroke(Stroke::new(1.0, border()))
            .corner_radius(14)
            .inner_margin(egui::Margin::same(14))
            .show(ui, |ui| {
                ui.set_min_width((ui.available_width() - 2.0).max(240.0));
                ui.horizontal(|ui| {
                    ui.label(RichText::new("WARP Direct").size(17.0).strong().color(text_strong()));
                    ui.label(
                        RichText::new("классический")
                            .size(10.5)
                            .color(text_muted()),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let (txt, col) = if st.busy {
                            ("Выполняется…", warning())
                        } else if st.connected {
                            ("Подключён", success())
                        } else {
                            ("Не подключён", text_faint())
                        };
                        egui::Frame::NONE
                            .fill(mix(card(), col, 0.16))
                            .stroke(Stroke::new(1.0, mix(border(), col, 0.35)))
                            .corner_radius(20)
                            .inner_margin(egui::Margin::symmetric(8, 3))
                            .show(ui, |ui| {
                                ui.label(RichText::new(txt).size(11.0).color(mix(text_strong(), col, 0.25)));
                            });
                    });
                });
                ui.add_space(4.0);
                ui.label(
                    RichText::new("Старое поведение: сохранённый профиль WARP + wireproxy, без probe-проверки. Может переподключиться к тому же IP. Оставлен как есть.")
                        .size(12.0)
                        .color(text_muted()),
                );
                ui.add_space(8.0);
                self.render_warp_identity(ui, &st, false);
                if st.busy || !st.progress.is_empty() || st.error.is_some() {
                    ui.add_space(6.0);
                    self.render_progress_box(ui, &st, false);
                }
                ui.add_space(8.0);
                ui.horizontal_wrapped(|ui| {
                    if ui
                        .add_enabled(
                            !st.busy && !st.connected && self.engine_ok,
                            egui::Button::new(RichText::new("Подключить").size(12.8)),
                        )
                        .clicked()
                    {
                        self.send(Cmd::WarpOldConnect { new_profile: false });
                        self.show_toast("WARP Direct: подключаюсь…".to_string());
                    }
                    if ui
                        .add_enabled(!st.busy && self.engine_ok, egui::Button::new(RichText::new("Сменить IP").size(12.8)))
                        .clicked()
                    {
                        self.send(Cmd::WarpOldConnect { new_profile: true });
                        self.show_toast("WARP Direct: новая регистрация WARP…".to_string());
                    }
                    if ui
                        .add_enabled(
                            (st.connected || st.busy) && self.engine_ok,
                            egui::Button::new(RichText::new("Отключить").size(12.8)),
                        )
                        .clicked()
                    {
                        self.send(Cmd::WarpOldDisconnect);
                    }
                });
                ui.add_space(6.0);
                ui.label(
                    RichText::new(format!(
                        "WARP Direct: профиль и лог в {}, порт 40110+",
                        data_dir_display()
                    ))
                        .size(10.5)
                        .color(text_faint()),
                );
            });
    }

    fn render_v2_card(&mut self, ui: &mut egui::Ui) {
        let st = self.v2_status.clone();
        let v2: V2Status = st.v2.clone().unwrap_or_default();
        let mut settings = self.settings.clone();
        let mut settings_changed = false;
        egui::Frame::NONE
            .fill(card())
            .stroke(Stroke::new(1.0, mix(border(), accent(), 0.35)))
            .corner_radius(14)
            .inner_margin(egui::Margin::same(14))
            .show(ui, |ui| {
                ui.set_min_width((ui.available_width() - 2.0).max(240.0));
                ui.horizontal(|ui| {
                    ui.label(RichText::new("WARP Direct V2").size(17.0).strong().color(text_strong()));
                    egui::Frame::NONE
                        .fill(mix(card(), accent(), 0.20))
                        .corner_radius(8)
                        .inner_margin(egui::Margin::symmetric(6, 2))
                        .show(ui, |ui| {
                            ui.label(RichText::new("v2").size(10.5).strong().color(accent()));
                        });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let (txt, col) = if st.busy {
                            ("Меняю IP…", warning())
                        } else if st.connected {
                            ("Подключён", success())
                        } else {
                            ("Не подключён", text_faint())
                        };
                        egui::Frame::NONE
                            .fill(mix(card(), col, 0.16))
                            .stroke(Stroke::new(1.0, mix(border(), col, 0.35)))
                            .corner_radius(20)
                            .inner_margin(egui::Margin::symmetric(8, 3))
                            .show(ui, |ui| {
                                ui.label(RichText::new(txt).size(11.0).color(mix(text_strong(), col, 0.25)));
                            });
                    });
                });
                ui.add_space(4.0);
                ui.label(
                    RichText::new("Всегда новый IP: регистрация WARP → проверка, что IP не использовался → probe-сессия «IP probe» → маршрут движка. Использованные IP больше не выдаются; при лимите бесплатной модели меняет IP и продолжает чат.")
                        .size(12.0)
                        .color(text_muted()),
                );
                ui.add_space(8.0);
                self.render_warp_identity(ui, &st, true);
                if st.busy || !st.progress.is_empty() || st.error.is_some() {
                    ui.add_space(6.0);
                    self.render_progress_box(ui, &st, true);
                }
                ui.add_space(8.0);
                ui.horizontal_wrapped(|ui| {
                    if st.busy {
                        if ui
                            .add(egui::Button::new(
                                RichText::new("Остановить").size(12.8).strong(),
                            ).fill(mix(card2(), warning(), 0.22)))
                            .clicked()
                        {
                            self.send(Cmd::WarpV2Cancel);
                        }
                    } else if ui
                        .add_enabled(
                            self.engine_ok,
                            egui::Button::new(RichText::new("Сменить IP").size(12.8).strong())
                                .fill(mix(card2(), accent(), 0.38)),
                        )
                        .clicked()
                    {
                        self.send(Cmd::WarpV2Rotate);
                        self.show_toast("WARP Direct V2: ищу новый чистый IP…".to_string());
                    }
                    if ui
                        .add_enabled(
                            (st.connected || st.busy) && self.engine_ok,
                            egui::Button::new(RichText::new("Отключить").size(12.8)),
                        )
                        .clicked()
                    {
                        self.send(Cmd::WarpV2Disconnect);
                    }
                    if ui.button(RichText::new("Обновить").size(12.8)).clicked() {
                        self.send_refresh_warp();
                    }
                });

                ui.add_space(10.0);
                ui.separator();
                ui.add_space(6.0);
                ui.label(RichText::new("Настройки ротации").size(12.5).strong().color(text_strong()));
                ui.add_space(2.0);
                ui.horizontal(|ui| {
                    if ui
                        .add_enabled(
                            !settings.rotate_forever,
                            egui::DragValue::new(&mut settings.attempts).range(1..=50).speed(1),
                        )
                        .changed()
                    {
                        settings_changed = true;
                    }
                    ui.label(
                        RichText::new("попыток на смену IP (по умолчанию 15)")
                            .size(12.0)
                            .color(text_muted()),
                    );
                });
                if ui
                    .checkbox(&mut settings.rotate_forever, RichText::new("Крутить бесконечно, пока не найдётся чистый IP").size(12.3))
                    .changed()
                {
                    settings_changed = true;
                }
                if ui
                    .checkbox(&mut settings.probe, RichText::new("Проверять IP probe-сессией (рекомендуется)").size(12.3))
                    .changed()
                {
                    settings_changed = true;
                }
                if ui
                    .checkbox(&mut settings.auto_resume, RichText::new("Авто-продолжать чат после смены IP").size(12.3))
                    .changed()
                {
                    settings_changed = true;
                }
                if ui
                    .checkbox(&mut settings.auto_on_limit, RichText::new("Авто-ротация при лимите бесплатной модели").size(12.3))
                    .changed()
                {
                    settings_changed = true;
                }
                if settings_changed {
                    self.settings = settings.clone().normalized();
                    self.send(Cmd::WarpV2SaveSettings(self.settings.clone()));
                }

                ui.add_space(8.0);
                ui.separator();
                ui.add_space(6.0);

                // Used IPs
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(format!("Использованные IP: {}", v2.used.len()))
                            .size(12.5)
                            .strong()
                            .color(text_strong()),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui
                            .add_enabled(
                                !st.busy && !v2.used.is_empty(),
                                egui::Button::new(RichText::new("Забыть").size(11.8)),
                            )
                            .on_hover_text("Очистить список: разрешить выдавать эти IP снова")
                            .clicked()
                        {
                            self.send(Cmd::WarpV2ForgetUsed);
                        }
                        if ui
                            .selectable_label(self.show_used, RichText::new("список").size(11.8))
                            .clicked()
                        {
                            self.show_used = !self.show_used;
                        }
                    });
                });
                ui.label(
                    RichText::new("Ротация никогда не выдаёт IP, который уже использовался. Забытые IP можно использовать снова.")
                        .size(11.0)
                        .color(text_faint()),
                );
                if self.show_used {
                    if v2.used.is_empty() {
                        ui.label(RichText::new("Список пуст — все IP считаются чистыми.").size(11.5).color(text_faint()));
                    } else {
                        egui::Frame::NONE
                            .fill(code_bg())
                            .stroke(Stroke::new(1.0, border()))
                            .corner_radius(8)
                            .inner_margin(egui::Margin::same(8))
                            .show(ui, |ui| {
                                egui::ScrollArea::vertical()
                                    .id_salt("used_scroll")
                                    .max_height(150.0)
                                    .show(ui, |ui| {
                                        for u in v2.used.iter().rev() {
                                            ui.horizontal(|ui| {
                                                ui.label(
                                                    RichText::new(&u.ip)
                                                        .monospace()
                                                        .size(11.5)
                                                        .color(text_strong()),
                                                );
                                                ui.label(
                                                    RichText::new(used_reason_label(&u.reason))
                                                        .size(10.8)
                                                        .color(reason_color(&u.reason)),
                                                );
                                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                                    ui.label(
                                                        RichText::new(fmt_time_ms(u.at))
                                                            .size(10.5)
                                                            .color(text_faint()),
                                                    );
                                                });
                                            });
                                        }
                                    });
                            });
                    }
                }

                ui.add_space(8.0);
                // Recent connection changes
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(format!("Последние смены подключения: {}", v2.history.len()))
                            .size(12.5)
                            .strong()
                            .color(text_strong()),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui
                            .selectable_label(self.show_history, RichText::new("история").size(11.8))
                            .clicked()
                        {
                            self.show_history = !self.show_history;
                        }
                    });
                });
                if self.show_history {
                    if v2.history.is_empty() {
                        ui.label(RichText::new("Пока не было смен IP.").size(11.5).color(text_faint()));
                    } else {
                        egui::Frame::NONE
                            .fill(code_bg())
                            .stroke(Stroke::new(1.0, border()))
                            .corner_radius(8)
                            .inner_margin(egui::Margin::same(8))
                            .show(ui, |ui| {
                                egui::ScrollArea::vertical()
                                    .id_salt("history_scroll")
                                    .max_height(170.0)
                                    .show(ui, |ui| {
                                        for h in &v2.history {
                                            let ok = h.get("ok").and_then(|v| v.as_bool()).unwrap_or(false);
                                            let ip = h.get("ip").and_then(|v| v.as_str()).unwrap_or("");
                                            let note = h.get("note").and_then(|v| v.as_str()).unwrap_or("");
                                            let attempt = h.get("attempt").and_then(|v| v.as_u64()).unwrap_or(0);
                                            let at = h.get("at").and_then(|v| v.as_u64()).unwrap_or(0);
                                            ui.horizontal_wrapped(|ui| {
                                                ui.label(
                                                    RichText::new("●")
                                                        .size(10.0)
                                                        .color(if ok { success() } else { warning() }),
                                                );
                                                ui.label(
                                                    RichText::new(format!(
                                                        "попытка {attempt} · {}",
                                                        if ip.is_empty() { "—" } else { ip }
                                                    ))
                                                    .monospace()
                                                    .size(11.0)
                                                    .color(text_muted()),
                                                );
                                                ui.label(
                                                    RichText::new(note.to_string())
                                                        .size(10.8)
                                                        .color(text_faint()),
                                                );
                                            });
                                        }
                                    });
                            });
                    }
                }
                ui.add_space(6.0);
                ui.label(
                    RichText::new(format!(
                        "WARP Direct V2: отдельные профиль, порт 40130+ и список использованных IP в {}",
                        data_dir_display()
                    ))
                        .size(10.5)
                        .color(text_faint()),
                );
            });
    }

    fn render_warp_identity(&self, ui: &mut egui::Ui, st: &CardStatus, is_v2: bool) {
        let current: Option<&CurrentInfo> = st.current.as_ref();
        let last_ip = st
            .last_ok
            .as_ref()
            .and_then(|v| v.get("ip"))
            .and_then(|v| v.as_str())
            .unwrap_or("");
        egui::Frame::NONE
            .fill(code_bg())
            .stroke(Stroke::new(1.0, border()))
            .corner_radius(8)
            .inner_margin(egui::Margin::same(9))
            .show(ui, |ui| {
                ui.set_min_width((ui.available_width() - 2.0).max(200.0));
                if let Some(c) = current {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new("IP").size(11.0).color(text_faint()));
                        ui.label(
                            RichText::new(&c.ip)
                                .monospace()
                                .size(12.0)
                                .strong()
                                .color(text_strong()),
                        );
                    });
                    ui.horizontal_wrapped(|ui| {
                        ui.label(
                            RichText::new(format!(
                                "{} · {} · warp={} · порт {} · {}",
                                c.loc, c.colo, c.warp, c.port, c.endpoint
                            ))
                            .size(11.0)
                            .color(text_muted()),
                        );
                    });
                } else if !last_ip.is_empty() {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new("Последний хороший IP:").size(11.0).color(text_faint()));
                        ui.label(
                            RichText::new(last_ip)
                                .monospace()
                                .size(11.8)
                                .color(text_muted()),
                        );
                    });
                } else {
                    ui.label(
                        RichText::new(if is_v2 {
                            "Чистый IP ещё не выбирался. Нажмите «Сменить IP»."
                        } else {
                            "Профиль WARP ещё не создавался. Нажмите «Подключить»."
                        })
                        .size(12.0)
                        .color(text_muted()),
                    );
                }
                ui.add_space(2.0);
                let reg = st
                    .registered_at
                    .as_deref()
                    .map(fmt_iso)
                    .unwrap_or_else(|| "—".to_string());
                ui.label(
                    RichText::new(format!(
                        "Профиль: {} · зарегистрирован {}",
                        if st.has_profile { "сохранён" } else { "нет" },
                        reg
                    ))
                    .size(10.8)
                    .color(text_faint()),
                );
            });
    }

    fn render_progress_box(&self, ui: &mut egui::Ui, st: &CardStatus, is_v2: bool) {
        if st.busy {
            egui::Frame::NONE
                .fill(mix(bg(), warning(), 0.10))
                .stroke(Stroke::new(1.0, mix(border(), warning(), 0.35)))
                .corner_radius(8)
                .inner_margin(egui::Margin::same(8))
                .show(ui, |ui| {
                    ui.set_min_width((ui.available_width() - 2.0).max(180.0));
                    ui.horizontal_wrapped(|ui| {
                        ui.add(egui::Spinner::new().size(13.0));
                        ui.label(
                            RichText::new(if st.progress.is_empty() {
                                if is_v2 { "WARP Direct V2: смена IP…" } else { "WARP Direct: выполняется…" }.to_string()
                            } else {
                                st.progress.clone()
                            })
                            .size(11.8)
                            .color(mix(text_strong(), warning(), 0.15)),
                        );
                    });
                });
        } else if let Some(err) = &st.error {
            egui::Frame::NONE
                .fill(mix(bg(), danger(), 0.12))
                .stroke(Stroke::new(1.0, mix(border(), danger(), 0.38)))
                .corner_radius(8)
                .inner_margin(egui::Margin::same(8))
                .show(ui, |ui| {
                    ui.set_min_width((ui.available_width() - 2.0).max(180.0));
                    ui.label(
                        RichText::new(format!("Ошибка: {err}"))
                            .size(11.8)
                            .color(mix(text_strong(), danger(), 0.25)),
                    );
                });
        } else if !st.progress.is_empty() {
            egui::Frame::NONE
                .fill(code_bg())
                .corner_radius(8)
                .inner_margin(egui::Margin::same(8))
                .show(ui, |ui| {
                    ui.set_min_width((ui.available_width() - 2.0).max(180.0));
                    ui.label(RichText::new(&st.progress).size(11.5).color(text_muted()));
                });
        }
    }

    // -----------------------------------------------------------------------
    // Toast
    // -----------------------------------------------------------------------

    fn render_toast(&mut self, ctx: &egui::Context) {
        let Some((text, at)) = self.toast.clone() else {
            return;
        };
        if at.elapsed() > Duration::from_secs(6) {
            self.toast = None;
            return;
        }
        let age = at.elapsed().as_secs_f32();
        let fade = if self.motion_enabled() {
            (age / 0.14).min((6. - age) / 0.20).clamp(0., 1.)
        } else {
            1.
        };
        let bottom = if self.dialog_open() || self.work.orbit.is_some() || self.welcome_visible {
            16.
        } else if self.composer_rect.is_positive() {
            ctx.content_rect().bottom() - self.composer_rect.top() + 12.
        } else {
            20.
        };
        if fade < 1. {
            ctx.request_repaint_after(Duration::from_millis(16));
        }
        egui::Area::new(egui::Id::new("toast"))
            .anchor(Align2::CENTER_BOTTOM, egui::vec2(0., -bottom - (1. - fade) * 4.))
            .order(egui::Order::Tooltip)
            .interactable(false)
            .show(ctx, |ui| {
                ui.set_opacity(fade);
                egui::Frame::NONE
                    .fill(if is_light() { text_strong() } else { card2() })
                    .stroke(Stroke::new(
                        1.,
                        if is_light() {
                            text_strong()
                        } else {
                            border_strong()
                        },
                    ))
                    .corner_radius(10)
                    .shadow(egui::epaint::Shadow {
                        offset: [0, 4],
                        blur: 16,
                        spread: 0,
                        color: Color32::from_black_alpha(36),
                    })
                    .inner_margin(egui::Margin::symmetric(16, 9))
                    .show(ui, |ui| {
                        ui.set_max_width(480.0);
                        ui.label(RichText::new(text).size(13.0).color(if is_light() {
                            bg()
                        } else {
                            text_strong()
                        }));
                    });
            });
    }
}

// ---------------------------------------------------------------------------
// Appearance, companion star, about popover and star chat
// ---------------------------------------------------------------------------

const SUGGESTIONS: [(&str, &str, &str); 4] = [
    (
        "Объясни код",
        "Пошаговый разбор фрагмента",
        "Объясни, что делает этот код, и предложи, как его упростить:\n\n",
    ),
    (
        "Найди баг",
        "Логика и краевые случаи",
        "Найди баг в этом коде и предложи исправление:\n\n",
    ),
    (
        "Напиши тесты",
        "Покрыть основные сценарии тестами",
        "Напиши unit-тесты для этого кода:\n\n",
    ),
    (
        "Улучши код",
        "Чище, короче, читаемее",
        "Отрефактори этот код, сохранив поведение:\n\n",
    ),
];

fn suggestion_icon(i: usize) -> Icon {
    match i {
        0 => Icon::Chat,
        1 => Icon::Search,
        2 => Icon::Grid,
        _ => Icon::Edit,
    }
}

fn star_greeting() -> &'static str {
    "Привет! Я звёздочка DR1XXCode. Спросите меня про темы, Usage Shield, WARP или обновления — отвечу локально, без сети."
}

fn star_answer(input: &str, idx: &mut usize) -> String {
    let q = input.to_lowercase();
    let has = |words: &[&str]| words.iter().any(|w| q.contains(w));
    if has(&["привет", "здравств", "хай", "hello", "hi "]) {
        return "Привет! Могу подсказать, где сменить тему, выбрать модель или проверить обновления."
            .to_string();
    }
    if has(&["уме", "можешь", "помощь", "help", "что ты"]) {
        return "Я подсказываю по DR1XXCode: как сменить тему, где включить щит, как работает WARP Direct V2 и когда ждать обновление. Ещё я умею мерцать, если включена анимация."
            .to_string();
    }
    if has(&["цвет звёзд", "цвет звезд", "кристалл", "рубин", "сапфир", "аметист", "оникс"]) {
        return "Нажмите Ctrl+, и выберите «Звёздочка». В разделе цвета можно ввести свой HEX."
            .to_string();
    }
    if has(&["тем", "appearance", "оформлен", "палитр", "цвет"]) {
        return "Нажмите палитру рядом с именем профиля. Наведите курсор на тему для просмотра, нажмите для сохранения."
            .to_string();
    }
    if has(&["обнов", "update", "верси", "github", "релиз"]) {
        return "Откройте «Настройки» → «О программе и обновления». Здесь можно проверить версию и установить обновление."
            .to_string();
    }
    if has(&["shield", "щит", "warp", "лимит", "ip", "vpn", "прокси"]) {
        return "Параметры подключения находятся в «Настройки» → «Usage Shield и WARP»."
            .to_string();
    }
    if has(&["звук", "анимац", "звёздоч", "звездоч", "компаньон"]) {
        return "В настройках есть разделы «Звёздочка», «Звуки» и «Анимация». Открыть их можно сочетанием Ctrl+,"
            .to_string();
    }
    if has(&["модел", "чат", "код", "контекст"]) {
        return "Нажмите название модели под полем ввода. Кнопка «+» в списке моделей открывает подключение провайдера."
            .to_string();
    }
    if has(&["спасибо", "крут", "молод", "класс", "супер"]) {
        return "Рада помочь. Вернуться ко мне можно через поиск по Ctrl+K."
            .to_string();
    }
    if has(&["пока", "до свид", "bye"]) {
        return "До встречи!"
            .to_string();
    }
    const FALLBACK: [&str; 4] = [
        "Хм, интересно! Я пока локальная звёздочка и знаю только DR1XXCode: темы, щит, WARP и обновления.",
        "Запишу это в созвездие. Спросите лучше про «Оформление», «Shield» или обновления.",
        "Сияю в ответ! Попробуйте: «Как сменить тему?»",
        "Чтобы сменить тему, нажмите значок палитры рядом с профилем.",
    ];
    let i = *idx % FALLBACK.len();
    *idx += 1;
    FALLBACK[i].to_string()
}

fn popover_shadow() -> egui::epaint::Shadow {
    egui::epaint::Shadow {
        offset: [0, 8],
        blur: 28,
        spread: 0,
        color: Color32::from_black_alpha(if is_light() { 34 } else { 84 }),
    }
}

fn popover_backdrop(ctx: &egui::Context, id: &'static str) -> bool {
    let screen = ctx.content_rect();
    let mut clicked = false;
    egui::Area::new(egui::Id::new(id))
        .order(egui::Order::Middle)
        .fixed_pos(screen.min)
        .show(ctx, |ui| {
            let (_rect, resp) = ui.allocate_exact_size(screen.size(), Sense::click());
            if resp.clicked() {
                clicked = true;
            }
        });
    clicked
}

/// Row used in the "Звёздочка" dialog: title + wrapped
/// description on the left, a control slot on the right. Returns the full row
/// rect, the control rect and a painter.
#[allow(clippy::too_many_arguments)]
fn star_color_slider(
    ui: &mut egui::Ui,
    p: &egui::Painter,
    rect: egui::Rect,
    id: &str,
    label: &str,
    frac: f32,
    value_text: &str,
    gradient: &dyn Fn(f32) -> Color32,
) -> Option<f32> {
    p.text(
        egui::pos2(rect.left(), rect.center().y),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(11.5),
        text_muted(),
    );
    let track = egui::Rect::from_min_size(
        egui::pos2(rect.left() + 108.0, rect.center().y - 3.0),
        egui::vec2((rect.width() - 108.0 - 56.0).max(40.0), 6.0),
    );
    let resp = ui
        .interact(
            track.expand2(egui::vec2(4.0, 12.0)),
            ui.id().with(id),
            Sense::click_and_drag(),
        )
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    let mut val = frac.clamp(0.0, 1.0);
    if resp.clicked() || resp.dragged() {
        if let Some(pp) = ui.input(|i| i.pointer.interact_pos()) {
            val = ((pp.x - track.left()) / track.width()).clamp(0.0, 1.0);
        }
    }
    p.rect_filled(track, 3.0, gradient(0.5));
    let segs = 44;
    let gx0 = track.left() + 3.0;
    let gx1 = track.right() - 3.0;
    let gw = gx1 - gx0;
    for i in 0..segs {
        let t0 = i as f32 / segs as f32;
        let t1 = (i + 1) as f32 / segs as f32;
        let x0 = gx0 + gw * t0;
        let x1 = (gx0 + gw * t1 + 0.4).min(gx1);
        p.rect_filled(
            egui::Rect::from_min_max(
                egui::pos2(x0, track.top() + 1.0),
                egui::pos2(x1, track.bottom() - 1.0),
            ),
            0.0,
            gradient((t0 + t1) * 0.5),
        );
    }
    let kx = track.left() + track.width() * val;
    let kc = egui::pos2(kx, track.center().y);
    p.circle_filled(kc, 8.5, Color32::from_black_alpha(46));
    p.circle_filled(kc, 7.0, Color32::WHITE);
    p.text(
        egui::pos2(rect.right(), rect.center().y),
        Align2::RIGHT_CENTER,
        value_text,
        FontId::proportional(11.5),
        text_strong(),
    );
    if resp.clicked() || resp.dragged() {
        Some(val)
    } else {
        None
    }
}

fn star_setting_row(
    ui: &mut egui::Ui,
    width: f32,
    title: &str,
    desc: &str,
    ctrl_w: f32,
) -> (egui::Rect, egui::Rect, egui::Painter) {
    let desc_area_w = (width - ctrl_w - 44.0).max(180.0);
    let galley = ui.painter().layout(
        desc.to_string(),
        FontId::proportional(12.),
        text_faint(),
        desc_area_w,
    );
    let row_h = (44. + galley.size().y).max(64.);
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, row_h), Sense::hover());
    let p = ui.painter().clone();
    p.text(
        egui::pos2(rect.left(), rect.top() + 12.),
        Align2::LEFT_TOP,
        title,
        font_semibold(13.),
        text_strong(),
    );
    p.galley(
        egui::pos2(rect.left(), rect.top() + 32.),
        galley,
        text_faint(),
    );
    p.line_segment(
        [
            egui::pos2(rect.left(), rect.bottom() - 0.5),
            egui::pos2(rect.right(), rect.bottom() - 0.5),
        ],
        Stroke::new(1.0, alpha(border(), 130)),
    );
    let ctrl = egui::Rect::from_min_size(
        egui::pos2(rect.right() - ctrl_w, rect.top() + (row_h - 30.0) * 0.5),
        egui::vec2(ctrl_w, 30.0),
    );
    (rect, ctrl, p)
}

fn star_draw_switch(ui: &mut egui::Ui, p: &egui::Painter, ctrl: egui::Rect, id: &str, on: bool) -> bool {
    let sw = egui::Rect::from_min_size(
        egui::pos2(ctrl.right() - 44.0, ctrl.center().y - 11.0),
        egui::vec2(40.0, 22.0),
    );
    let resp = ui
        .interact(ctrl, ui.id().with(id), Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    let motion = ui.data(|d| d.get_temp::<bool>(egui::Id::new("lumina_motion")).unwrap_or(true));
    let k = if motion {
        ui.ctx().animate_bool_with_time(resp.id.with("slide"), on, 0.18)
    } else {
        on as u8 as f32
    };
    p.rect_filled(sw, 11.0, mix(track(), accent(), k));
    p.rect_stroke(
        sw,
        11.0,
        Stroke::new(1.0, if on { accent() } else { border() }),
        egui::StrokeKind::Inside,
    );
    let kx = sw.left() + 11.0 + (sw.width() - 22.0) * k;
    p.circle_filled(
        egui::pos2(kx, sw.center().y),
        8.0,
        mix(text_faint(), on_accent(), k),
    );
    resp.clicked()
}

fn star_draw_select(
    ui: &mut egui::Ui,
    p: &egui::Painter,
    ctrl: egui::Rect,
    id: &str,
    label: &str,
) -> bool {
    let resp = ui
        .interact(ctrl, ui.id().with(id), Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    let hov = resp.hovered();
    p.rect_filled(ctrl, 9.0, if hov { mix(card2(), accent(), 0.10) } else { card2() });
    p.rect_stroke(
        ctrl,
        9.0,
        Stroke::new(
            1.0,
            if hov {
                mix(border(), accent(), 0.55)
            } else {
                border()
            },
        ),
        egui::StrokeKind::Inside,
    );
    p.text(
        egui::pos2(ctrl.left() + 12.0, ctrl.center().y),
        Align2::LEFT_CENTER,
        label,
        font_semibold(11.5),
        text_strong(),
    );
    let cx = ctrl.right() - 15.0;
    let cy = ctrl.center().y;
    p.line_segment(
        [egui::pos2(cx - 4.0, cy - 2.0), egui::pos2(cx, cy + 2.2)],
        Stroke::new(1.5, text_muted()),
    );
    p.line_segment(
        [egui::pos2(cx, cy + 2.2), egui::pos2(cx + 4.0, cy - 2.0)],
        Stroke::new(1.5, text_muted()),
    );
    resp.clicked()
}

fn star_draw_button(
    ui: &mut egui::Ui,
    rect: egui::Rect,
    id: &str,
    label: &str,
    primary: bool,
) -> bool {
    let resp = ui
        .interact(rect, ui.id().with(id), Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    let hov = resp.hovered();
    let p = ui.painter();
    let (fill, txt, stroke) = if primary {
        (
            if hov { accent_hover() } else { accent() },
            on_accent(),
            accent(),
        )
    } else {
        (
            if hov {
                mix(card2(), accent(), 0.14)
            } else {
                card2()
            },
            if hov { text_strong() } else { text_muted() },
            if hov {
                mix(border(), accent(), 0.5)
            } else {
                border()
            },
        )
    };
    p.rect_filled(rect, 9.0, fill);
    if !primary {
        p.rect_stroke(rect, 9.0, Stroke::new(1.0, stroke), egui::StrokeKind::Inside);
    }
    let g = p.layout_no_wrap(label.to_string(), font_semibold(11.5), txt);
    p.galley(
        egui::pos2(
            rect.center().x - g.size().x * 0.5,
            rect.center().y - g.size().y * 0.5,
        ),
        g,
        txt,
    );
    resp.clicked()
}

fn paint_sparkle(p: &egui::Painter, c: egui::Pos2, r: f32, color: Color32) {
    let w = r * 0.28;
    p.add(egui::Shape::convex_polygon(
        vec![
            c + egui::vec2(0.0, -r),
            c + egui::vec2(w, 0.0),
            c + egui::vec2(0.0, r),
            c + egui::vec2(-w, 0.0),
        ],
        color,
        Stroke::NONE,
    ));
    p.add(egui::Shape::convex_polygon(
        vec![
            c + egui::vec2(-r, 0.0),
            c + egui::vec2(0.0, -w),
            c + egui::vec2(r, 0.0),
            c + egui::vec2(0.0, w),
        ],
        color,
        Stroke::NONE,
    ));
}

/// Five-pointed star companion with a tiny face. `phase` drives the sway,
/// bob, blink and twinkle; pass 0.0 for a static pose.
fn paint_star_mascot(
    p: &egui::Painter,
    center: egui::Pos2,
    r: f32,
    phase: f32,
    color: Color32,
    face: bool,
    glow: bool,
) {
    let sway = phase.sin() * r * 0.05;
    let bob = (phase * 1.7).cos() * r * 0.035;
    let c = center + egui::vec2(sway, bob);
    if glow {
        p.circle_filled(c, r * 1.9, alpha(color, 9));
        p.circle_filled(c, r * 1.5, alpha(color, 15));
        p.circle_filled(c, r * 1.18, alpha(color, 22));
    }
    let rot = phase.sin() * 0.09;
    let mut outer = [egui::Pos2::ZERO; 5];
    let mut inner = [egui::Pos2::ZERO; 5];
    for i in 0..5 {
        let a = -std::f32::consts::FRAC_PI_2 + rot + i as f32 * std::f32::consts::TAU / 5.0;
        outer[i] = c + egui::vec2(a.cos(), a.sin()) * r;
        let b = a + std::f32::consts::TAU / 10.0;
        inner[i] = c + egui::vec2(b.cos(), b.sin()) * (r * 0.47);
    }
    let shade = mix(color, bg(), 0.18);
    for i in 0..5 {
        let j = (i + 1) % 5;
        p.add(egui::Shape::convex_polygon(
            vec![c, outer[i], inner[i]],
            color,
            Stroke::NONE,
        ));
        p.add(egui::Shape::convex_polygon(
            vec![c, inner[i], outer[j]],
            shade,
            Stroke::NONE,
        ));
    }
    let hi = mix(color, Color32::WHITE, 0.42);
    p.circle_filled(c + egui::vec2(-r * 0.12, -r * 0.16), r * 0.30, alpha(hi, 70));
    if face && r >= 11.0 {
        let ink = mix(bg(), Color32::BLACK, 0.35);
        let blink = (phase * 0.9).sin() > 0.965;
        let ex = r * 0.21;
        for sx in [-1.0_f32, 1.0] {
            let ec = c + egui::vec2(ex * sx, 0.0);
            if blink {
                p.line_segment(
                    [ec + egui::vec2(-r * 0.07, 0.0), ec + egui::vec2(r * 0.07, 0.0)],
                    Stroke::new((r * 0.055).max(1.2), ink),
                );
            } else {
                p.circle_filled(ec, r * 0.085, ink);
                p.circle_filled(
                    ec + egui::vec2(-r * 0.025, -r * 0.03),
                    r * 0.028,
                    Color32::from_white_alpha(230),
                );
            }
            p.circle_filled(
                c + egui::vec2(r * 0.36 * sx, r * 0.20),
                r * 0.08,
                alpha(mix(color, Color32::from_rgb(0xff, 0x8c, 0xa8), 0.55), 150),
            );
        }
        let smile = arc_points(
            c + egui::vec2(0.0, r * 0.08),
            r * 0.26,
            0.18 * std::f32::consts::PI,
            0.82 * std::f32::consts::PI,
            12,
        );
        p.add(egui::Shape::line(
            smile,
            Stroke::new((r * 0.06).max(1.3), ink),
        ));
    }
}

fn soft_button(ui: &mut egui::Ui, label: &str, primary: bool, enabled: bool) -> bool {
    let g = ui
        .painter()
        .layout_no_wrap(label.to_string(), font_semibold(11.5), text_muted());
    let size = egui::vec2(g.size().x + 24.0, 30.0);
    let (rect, resp) = ui.allocate_exact_size(
        size,
        if enabled { Sense::click() } else { Sense::hover() },
    );
    let resp = if enabled {
        resp.on_hover_cursor(egui::CursorIcon::PointingHand)
    } else {
        resp
    };
    let hov = resp.hovered();
    let (fill, txt, stroke) = if !enabled {
        (mix(card(), bg(), 0.4), text_faint(), border())
    } else if primary {
        (
            if hov { accent_hover() } else { accent() },
            on_accent(),
            accent(),
        )
    } else {
        (
            if hov {
                mix(card2(), accent(), 0.12)
            } else {
                card2()
            },
            if hov { text_strong() } else { text_muted() },
            if hov {
                mix(border(), accent(), 0.5)
            } else {
                border()
            },
        )
    };
    let p = ui.painter();
    p.rect_filled(rect, 9.0, fill);
    if !primary || !enabled {
        p.rect_stroke(rect, 9.0, Stroke::new(1.0, stroke), egui::StrokeKind::Inside);
    }
    p.galley_with_override_text_color(
        egui::pos2(
            rect.center().x - g.size().x * 0.5,
            rect.center().y - g.size().y * 0.5,
        ),
        g,
        txt,
    );
    resp.clicked()
}

fn modal_button_width(ui: &egui::Ui, label: &str) -> f32 {
    (measure_ui_text(ui, label, font_semibold(11.5)) + 24.0).max(46.0)
}

fn modal_button_at(
    ui: &mut egui::Ui,
    rect: egui::Rect,
    label: &str,
    primary: bool,
    enabled: bool,
    danger_style: bool,
) -> bool {
    let resp = ui
        .interact(
            rect,
            ui.id().with((
                "drx_modal_btn",
                label,
                rect.min.x.round() as i32,
                rect.min.y.round() as i32,
            )),
            if enabled { Sense::click() } else { Sense::hover() },
        );
    let resp = if enabled {
        resp.on_hover_cursor(egui::CursorIcon::PointingHand)
    } else {
        resp
    };
    let hov = resp.hovered() && enabled;
    let danger_col = danger();
    let (fill, txt, stroke) = if !enabled {
        (mix(card(), bg(), 0.4), text_faint(), border())
    } else if primary {
        (
            if hov { accent_hover() } else { accent() },
            on_accent(),
            accent(),
        )
    } else if danger_style {
        (
            alpha(danger_col, if hov { 34 } else { 22 }),
            danger_col,
            alpha(danger_col, if hov { 130 } else { 90 }),
        )
    } else {
        (
            if hov {
                mix(card2(), accent(), 0.12)
            } else {
                card2()
            },
            if hov { text_strong() } else { text_muted() },
            if hov {
                mix(border(), accent(), 0.5)
            } else {
                border()
            },
        )
    };
    let g = ui
        .painter()
        .layout_no_wrap(label.to_string(), font_semibold(11.5), txt);
    let p = ui.painter();
    p.rect_filled(rect, 8.0, fill);
    if !primary || !enabled {
        p.rect_stroke(rect, 8.0, Stroke::new(1.0, stroke), egui::StrokeKind::Inside);
    }
    p.galley_with_override_text_color(
        egui::pos2(
            rect.center().x - g.size().x * 0.5,
            rect.center().y - g.size().y * 0.5,
        ),
        g,
        txt,
    );
    resp.clicked() && enabled
}

fn chip_button(ui: &mut egui::Ui, label: &str) -> bool {
    let g = ui
        .painter()
        .layout_no_wrap(label.to_string(), font_semibold(10.5), text_muted());
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(g.size().x + 20.0, 26.0), Sense::click());
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    let hov = resp.hovered();
    let p = ui.painter();
    p.rect_filled(rect, 13.0, if hov { mix(card(), accent(), 0.14) } else { card() });
    p.rect_stroke(
        rect,
        13.0,
        Stroke::new(
            1.0,
            if hov {
                mix(border(), accent(), 0.55)
            } else {
                border()
            },
        ),
        egui::StrokeKind::Inside,
    );
    p.galley(
        egui::pos2(
            rect.center().x - g.size().x * 0.5,
            rect.center().y - g.size().y * 0.5,
        ),
        g,
        if hov { text_strong() } else { text_muted() },
    );
    resp.clicked()
}
impl App {
    // -----------------------------------------------------------------------
    // Star pet: real art + settings from Shield Protocol 2.1
    // -----------------------------------------------------------------------

    fn ensure_star_textures(&mut self, ctx: &egui::Context) {
        if self.prefs.star_pixel { return; }
        if self.star_tex.len() != STAR_COLORS.len() {
            self.star_tex = vec![None; STAR_COLORS.len()];
        }
        for (i, (id, _, _, _)) in STAR_COLORS.iter().enumerate() {
            if *id == self.prefs.star_color && self.star_tex[i].is_none() {
                let rgba = tint_star_rgba(id);
                let img = egui::ColorImage::from_rgba_unmultiplied(
                    [STAR_PET_DIM, STAR_PET_DIM],
                    &rgba,
                );
                let tex = ctx.load_texture(
                    format!("drx_star_{id}"),
                    img,
                    egui::TextureOptions::LINEAR,
                );
                self.star_tex[i] = Some(tex);
            }
        }
        let custom_hex = normalize_hex_color(&self.prefs.star_custom_color)
            .unwrap_or_else(|| STAR_CUSTOM_DEFAULT.to_string());
        let stale = self
            .star_custom_tex
            .as_ref()
            .map(|(h, _)| h != &custom_hex)
            .unwrap_or(true);
        if stale && self.prefs.star_color == "custom" {
            let rgba = tint_star_rgba_custom(&custom_hex);
            let img = egui::ColorImage::from_rgba_unmultiplied(
                [STAR_PET_DIM, STAR_PET_DIM],
                &rgba,
            );
            let tex = ctx.load_texture(
                format!("drx_star_custom_{}", custom_hex.trim_start_matches('#')),
                img,
                egui::TextureOptions::LINEAR,
            );
            self.star_custom_tex = Some((custom_hex, tex));
        }
    }

    fn star_texture(&self, color_id: &str) -> Option<&egui::TextureHandle> {
        if color_id == "custom" {
            return self.star_custom_tex.as_ref().map(|(_, t)| t);
        }
        let idx = STAR_COLORS
            .iter()
            .position(|c| c.0 == color_id)
            .unwrap_or(0);
        self.star_tex.get(idx).and_then(|t| t.as_ref())
    }

    fn pet_rand(&mut self) -> f32 {
        self.pet_rng = self
            .pet_rng
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        ((self.pet_rng >> 40) as u32 as f32) / ((1u32 << 24) as f32)
    }

    fn motion_factor(&self) -> f32 {
        if !self.motion_enabled() {
            return 0.0;
        }
        match self.prefs.motion_style.as_str() {
            "subtle" => 0.72,
            "playful" => 1.32,
            _ => 1.0,
        }
    }

    fn play_sfx(&self, sfx: crate::sound::Sfx) {
        if self.prefs.sounds && self.prefs.sounds_ui && self.prefs.sounds_volume > 0 {
            crate::sound::play(&self.prefs.sounds_pack, sfx, self.prefs.sounds_volume);
        }
    }

    fn play_ui_sound(&self) {
        self.play_sfx(crate::sound::Sfx::Click);
    }

    fn play_pet_sound(&self) {
        if self.prefs.sounds && self.prefs.sounds_pet && self.prefs.sounds_volume > 0 {
            crate::sound::play_pet(
                &self.prefs.sounds_pack,
                &self.pet_emotion,
                self.prefs.sounds_volume,
            );
        }
    }

    /// Pick a Russian phrase from the update's PET_PHRASES table for the
    /// current personality, replace {name}/{theme}/{block} and sign it with a
    /// custom pet name (as formatPetSpeech does in the update).
    fn star_phrase(&mut self, kind: &str, theme: Option<&str>) -> String {
        let root: Value = serde_json::from_str(STAR_PHRASES_JSON).unwrap_or(Value::Null);
        let catalog_key = match self.prefs.star_personality.as_str() {
            "rude" => "rude",
            "tsundere" => "tsundere",
            _ => "playful",
        };
        let mut list = root
            .get(catalog_key)
            .and_then(|c| c.get(kind))
            .and_then(|v| v.as_array())
            .cloned()
            .unwrap_or_default();
        if list.is_empty() && catalog_key != "playful" {
            list = root
                .get(catalog_key)
                .and_then(|c| c.get("default"))
                .and_then(|v| v.as_array())
                .cloned()
                .unwrap_or_default();
        }
        if list.is_empty() {
            list = root
                .get("playful")
                .and_then(|c| c.get(kind).or_else(|| c.get("greeting")))
                .and_then(|v| v.as_array())
                .cloned()
                .unwrap_or_default();
        }
        if list.is_empty() {
            return String::new();
        }
        let mut idx = (self.pet_rand() * list.len() as f32) as usize % list.len();
        let mut pick = list[idx].as_str().unwrap_or("").to_string();
        if list.len() > 1 && pick == self.pet_last_phrase {
            idx = (idx + 1) % list.len();
            pick = list[idx].as_str().unwrap_or("").to_string();
        }
        self.pet_last_phrase = pick.clone();
        let custom = self.prefs.star_name.trim().to_string();
        let name = if custom.is_empty() {
            "Звёздочка".to_string()
        } else {
            custom.clone()
        };
        let had_name = pick.contains("{name}");
        let mut out = pick
            .replace("{name}", &name)
            .replace("{theme}", theme.unwrap_or(""))
            .replace("{block}", "");
        if !custom.is_empty() && !had_name {
            out = format!("{custom}: {out}");
        }
        out
    }

    fn pet_react(&mut self, kind: &str, force: bool, chance: f32, theme: Option<&str>) {
        if !self.prefs.star {
            return;
        }
        let now = Instant::now();
        if !force && now.duration_since(self.pet_last_react) < Duration::from_millis(1300) {
            return;
        }
        self.pet_last_react = now;
        let emotion = match kind {
            "greeting" => "happy",
            "open" | "settings" | "drag" => "happy",
            "close" | "idle" | "night" => "sleepy",
            "theme" | "success" | "love" | "embrace" => "joy",
            "error" | "eventError" | "poke" => "offended",
            "wander" | "flip" | "throw" => "excited",
            _ => "curious",
        };
        self.pet_emotion = if self.prefs.star_personality == "tsundere" && emotion != "sad" {
            "anger".to_string()
        } else {
            emotion.to_string()
        };
        self.pet_emotion_until = Some(now + Duration::from_millis(1400));
        self.pet_pop_at = Some(now);
        // A completed request or a theme change already has its own cue.
        if matches!(kind, "poke" | "love" | "embrace" | "flip" | "drag") {
            self.play_pet_sound();
        }
        let chatt = match self.prefs.star_chattiness.as_str() {
            "quiet" => 0.18,
            "chatty" => 1.75,
            _ => 1.0,
        };
        let say = self.prefs.star_comments
            && (self.prefs.star_chattiness == "chatty" || matches!(kind, "poke" | "love" | "embrace" | "flip" | "drag"))
            && (chance >= 1.0 || self.pet_rand() <= (chance * chatt).clamp(0.0, 1.0));
        if say {
            let text = self.star_phrase(kind, theme);
            if !text.is_empty() {
                self.pet_bubble = Some((text, now));
            }
        }
    }

    fn pet_say(&mut self, text: String) {
        if text.is_empty() {
            return;
        }
        self.pet_bubble = Some((text, Instant::now()));
        self.pet_pop_at = Some(Instant::now());
    }

    fn pet_emotion_aura_mult(&self) -> f32 {
        if !self.prefs.star_mood_glow {
            return 1.0;
        }
        match self.pet_emotion.as_str() {
            "joy" | "love" | "excited" => 1.3,
            "anger" | "offended" => 1.4,
            "sleepy" | "sad" => 0.7,
            "curious" => 1.1,
            _ => 1.0,
        }
    }

    /// Paint the glossy crystal star from the update with optional aura and
    /// animated eyes. `size` is the full image box in points.
    #[allow(clippy::too_many_arguments)]
    fn paint_star_pet(
        &self,
        p: &egui::Painter,
        center: egui::Pos2,
        size: f32,
        phase: f32,
        color_id: &str,
        glow: bool,
        eyes: bool,
        eye_off: egui::Vec2,
        blink: bool,
        aura_mult: f32,
        bob_amp: f32,
        tilt: f32,
    ) {
        let tint = star_color_tint_c(color_id, &self.prefs.star_custom_color);
        if self.prefs.star_pixel {
            orbit::companion(p, center, size, tint, eye_off, blink, tilt);
            if winter::active() && self.prefs.star_hat_auto {
                winter::hat(p, center, size, tilt);
            }
            return;
        }
        let sway = if phase == 0.0 {
            0.0
        } else {
            phase.sin() * size * 0.022
        };
        let bob = if phase == 0.0 {
            0.0
        } else {
            (phase * 1.45).cos() * size * 0.028 * bob_amp
        };
        let c = center + egui::vec2(sway, bob);
        if glow {
            let pulse = if phase == 0.0 {
                0.5
            } else {
                0.5 + 0.5 * (phase * 0.8).sin()
            };
            let am = aura_mult.clamp(0.2, 1.8);
            for j in 0..18 {
                let k = j as f32 / 18.;
                p.circle_filled(
                    c,
                    size * (0.26 + 0.54 * k),
                    alpha(tint, ((1. - k) * am * (5. + pulse)) as u8),
                );
            }
        }
        if let Some(tex) = self.star_texture(color_id) {
            if tilt.abs() < 0.001 {
                let rect = egui::Rect::from_center_size(c, egui::vec2(size, size));
                p.image(
                    tex.id(),
                    rect,
                    egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                    Color32::WHITE,
                );
            } else {
                // Rotated textured quad: lets the pet rest on its side in the
                // hero orbit and lean into its flight path.
                let (sn, cs) = tilt.sin_cos();
                let h = size * 0.5;
                let corner = |dx: f32, dy: f32| c + egui::vec2(dx * cs - dy * sn, dx * sn + dy * cs);
                let mut mesh = egui::Mesh::with_texture(tex.id());
                for (dx, dy, u, v) in [
                    (-h, -h, 0.0_f32, 0.0_f32),
                    (h, -h, 1.0, 0.0),
                    (-h, h, 0.0, 1.0),
                    (h, h, 1.0, 1.0),
                ] {
                    mesh.vertices.push(egui::epaint::Vertex {
                        pos: corner(dx, dy),
                        uv: egui::pos2(u, v),
                        color: Color32::WHITE,
                    });
                }
                mesh.indices.extend_from_slice(&[0, 1, 2, 2, 1, 3]);
                p.add(egui::Shape::mesh(mesh));
            }
        }
        if eyes {
            // Eye geometry from the update's PET_EYE (120x120 viewBox):
            // left cx=48.24, right cx=66.74, cy=63.3, rx=3.95, ry=9.55.
            // Everything rotates with the body so the face stays aligned.
            let k = size / 120.0;
            let (sn, cs) = tilt.sin_cos();
            let rv = |dx: f32, dy: f32| egui::vec2(dx * cs - dy * sn, dx * sn + dy * cs);
            let rp = |vx: f32, vy: f32| c + rv((vx - 60.0) * k, (vy - 60.0) * k);
            let eye_poly = |center: egui::Pos2, rx: f32, ry: f32, fill: Color32| {
                let pts: Vec<egui::Pos2> = (0..20)
                    .map(|i| {
                        let a = i as f32 / 20.0 * std::f32::consts::TAU;
                        center + rv(a.cos() * rx, a.sin() * ry)
                    })
                    .collect();
                p.add(egui::Shape::convex_polygon(pts, fill, Stroke::NONE));
            };
            for cx in [48.24_f32, 66.74_f32] {
                let ec = rp(cx, 63.3);
                if blink {
                    eye_poly(ec, 3.8 * k, 0.75 * k, Color32::from_rgb(0x13, 0x24, 0x6e));
                } else {
                    eye_poly(ec, 3.95 * k, 9.55 * k, Color32::from_rgb(0xee, 0xf4, 0xff));
                    eye_poly(
                        ec + rv(0.0, 3.4 * k),
                        3.2 * k,
                        5.6 * k,
                        Color32::from_rgba_unmultiplied(0xd8, 0xe4, 0xff, 150),
                    );
                    let pc = ec + rv(eye_off.x * 1.55 * k, 0.25 * k + eye_off.y * 3.35 * k);
                    eye_poly(pc, 2.15 * k, 4.55 * k, Color32::from_rgb(0x13, 0x24, 0x6e));
                    eye_poly(
                        pc + rv(-0.72 * k, -2.1 * k),
                        0.72 * k,
                        1.25 * k,
                        Color32::from_rgba_unmultiplied(255, 255, 255, 242),
                    );
                }
            }
        }
        if glow && phase != 0.0 {
            for (i, (fx, fy, r)) in [
                (0.12_f32, 0.16_f32, 3.6_f32),
                (0.88, 0.26, 3.0),
                (0.84, 0.82, 3.4),
            ]
            .iter()
            .enumerate()
            {
                let tw = (phase * 1.3 + i as f32 * 2.1).sin().abs();
                let a = (20.0 + 150.0 * tw) as u8;
                let pos = c + egui::vec2((fx - 0.5) * size, (fy - 0.5) * size);
                paint_sparkle(
                    p,
                    pos,
                    *r * (0.65 + 0.35 * tw),
                    alpha(mix(tint, Color32::WHITE, 0.5), a),
                );
            }
        }
        if winter::active() && self.prefs.star_hat_auto {
            winter::hat(p, c, size, tilt);
        }
    }

    fn pet_blink_active(&self, now: Instant) -> bool {
        self.pet_blink_until.map(|t| now < t).unwrap_or(false)
    }

    fn pet_eye_offset(&self, pointer: Option<egui::Pos2>, center: egui::Pos2, size: f32) -> egui::Vec2 {
        if !self.prefs.star_eyes {
            return egui::Vec2::ZERO;
        }
        let Some(ptr) = pointer else {
            return egui::Vec2::ZERO;
        };
        let d = ptr - center;
        let max_r = size * 0.9;
        let len = d.length();
        if len < 1.0 {
            return egui::Vec2::ZERO;
        }
        let n = (d / len) * (len / max_r).min(1.0);
        egui::vec2(n.x.clamp(-1.0, 1.0), n.y.clamp(-1.0, 1.0))
    }

    /// Sample a star flight at progress `t` (0..=1): quadratic Bézier path with
    /// a gentle upward-right loft plus interpolated star size.
    fn star_flight_sample(
        f: &StarFlight,
        t: f32,
        hero_anchor: Option<(egui::Pos2, f32)>,
        corner_center: egui::Pos2,
        corner_size: f32,
    ) -> (egui::Pos2, f32) {
        let (to, to_size) = if f.to_hero {
            match hero_anchor {
                Some((hc, hs)) => (hc, hs),
                None => (corner_center, corner_size),
            }
        } else {
            (corner_center, corner_size)
        };
        let e = ease_in_out_cubic(t);
        let d = to - f.from;
        let dist = d.length().max(1.0);
        let ctrl = f.from + d * 0.5 + egui::vec2(0.10 * dist, -(0.20 * dist + 26.0)) * f.lift;
        let u = 1.0 - e;
        let pos = egui::pos2(
            u * u * f.from.x + 2.0 * u * e * ctrl.x + e * e * to.x,
            u * u * f.from.y + 2.0 * u * e * ctrl.y + e * e * to.y,
        );
        let size = f.from_size + (to_size - f.from_size) * e;
        // A soft swell mid-flight makes the leap feel weightless.
        (pos, size * (1.0 + 0.07 * (std::f32::consts::PI * e).sin()))
    }

    /// Draw the companion star centred at `center` inside its own overlay.
    #[allow(clippy::too_many_arguments)]
    fn show_star_pet(
        &mut self,
        ctx: &egui::Context,
        center: egui::Pos2,
        size: f32,
        phase: f32,
        blink: bool,
        eye_off: egui::Vec2,
        aura_mult: f32,
        bob_amp: f32,
        opacity: f32,
        sense: Sense,
        id_salt: &str,
        trail: &[(egui::Pos2, f32, Color32)],
        tilt: f32,
    ) -> egui::Response {
        let tex_color = self.prefs.star_color.clone();
        let area = egui::Area::new(egui::Id::new(id_salt))
            .order(egui::Order::Foreground)
            .fixed_pos(center - egui::vec2(size * 0.5, size * 0.5))
            .show(ctx, |ui| {
                let (_, resp) = ui.allocate_exact_size(egui::vec2(size, size), sense);
                let mut p = ui.painter().clone();
                if opacity < 0.999 {
                    p.set_opacity(opacity);
                }
                for (tc, tr, col) in trail {
                    paint_sparkle(&p, *tc, *tr, *col);
                }
                self.paint_star_pet(
                    &p,
                    center,
                    size,
                    phase,
                    &tex_color,
                    true,
                    true,
                    eye_off,
                    blink,
                    aura_mult,
                    bob_amp,
                    tilt,
                );
                resp
            });
        area.inner
    }

    const CHAT_COLUMN: f32 = 808.;

    fn dock_star(&self, width: f32) -> bool {
        self.prefs.star && !self.work.focus && !self.context_open && self.nav_page == NavPage::Home
            && (self.busy || !self.turns.is_empty())
            && width < Self::CHAT_COLUMN + 2. * (star_size_px(&self.prefs.star_size) * 0.56 + 16.)
    }

    fn render_star_pet(&mut self, ctx: &egui::Context) {
        if !self.prefs.star
            || self.work.focus
            || self.nav_page != NavPage::Home
            || self.context_open
            || self.sidebar_open
            || self.about_pop
        {
            self.star_flight = None;
            self.pet_at_hero = false;
            return;
        }
        // Hide the floating pet while modal dialogs are open (the dimmed
        // backdrop covers the app, like an overlay in the update).
        if self.warp_open
            || self.appearance_open
            || self.provider_open
            || self.star_pop
            || self.model_menu_open
            || self.palette_open
            || self.auto_jb_modal_open
            || (self.star_chat_open && !self.pet_at_hero)
        {
            return;
        }
        let screen = ctx.content_rect();
        let now = Instant::now();
        let nav_w = self.nav_width();
        let chatting = self.busy || !self.turns.is_empty();
        let toolbar = self.work.toolbar.unwrap_or(screen);
        let docked = self.dock_star(toolbar.width());
        let size = if docked { 32. } else { star_size_px(&self.prefs.star_size) * 0.56 };
        let top_h = 44.0_f32;
        let bot_h = 12.0_f32;
        let min_x = screen.left() + nav_w + 8.0;
        let max_x = (screen.right() - size - 8.0).max(min_x);
        let min_y = screen.top() + top_h + 8.0;
        let max_y = (screen.bottom() - bot_h - size - 8.0).max(min_y);
        let default_pos = egui::pos2(max_x, max_y);
        // Dodge the composer: if the resting spot overlaps the input box, lift
        // the pet just above it (the spec's auto-move rule).
        let comp_rect = self.composer_rect;
        let dodge_composer = |pos: egui::Pos2| -> egui::Pos2 {
            if comp_rect.width() > 0.0 && comp_rect.height() > 0.0 {
                let r = egui::Rect::from_min_size(pos, egui::vec2(size, size));
                if r.intersects(comp_rect.expand(6.0)) {
                    let above = comp_rect.top() - size - 8.0;
                    if above >= min_y {
                        return egui::pos2(pos.x, above);
                    }
                }
            }
            pos
        };
        let corner_home = if docked {
            self.pet_dragging = false;
            self.pet_wander = None;
            toolbar.left_center() + egui::vec2(if self.work.tabs { 52. } else { 12. }, -size * 0.5)
        } else {
            let p = self.pet_pos.unwrap_or(default_pos);
            let x = if chatting && !self.pet_dragging {
                if p.x < screen.center().x + nav_w * 0.5 { min_x } else { max_x }
            } else {
                p.x.clamp(min_x, max_x)
            };
            dodge_composer(egui::pos2(x, p.y.clamp(min_y, max_y)))
        };
        let corner_center = corner_home + egui::vec2(size * 0.5, size * 0.5);
        let hero_anchor = self.hero_star_anchor;
        let hero_mode = self.welcome_visible && hero_anchor.is_some();
        if hero_mode && self.work.previous_anchor.is_none() && self.pet_pos.is_none() {
            self.pet_at_hero = true;
        }
        if !self.motion_enabled() {
            self.star_flight = None;
            self.pet_flip_at = None;
            self.pet_pop_at = None;
        }
        // Debounce the fly-in so a single empty frame while a session loads
        // never yanks the star out of its corner.
        if hero_mode {
            if self.welcome_since.is_none() {
                self.welcome_since = Some(now);
            }
        } else {
            self.welcome_since = None;
        }
        let hero_ready = hero_mode
            && self
                .welcome_since
                .map(|t| now.duration_since(t) >= Duration::from_millis(120))
                .unwrap_or(false);

        let sample = |this: &Self, now: Instant| -> (egui::Pos2, f32) {
            if let Some(f) = &this.star_flight {
                let t = (now.duration_since(f.started).as_secs_f32() / f.dur).clamp(0.0, 1.0);
                Self::star_flight_sample(f, t, hero_anchor, corner_center, size)
            } else if this.pet_at_hero {
                hero_anchor
                    .or(this.work.previous_anchor)
                    .unwrap_or((corner_center, size))
            } else {
                (corner_center, size)
            }
        };

        // ---- Mode transitions: take off towards the hero orbit / corner home.
        if hero_ready && !self.pet_at_hero {
            let (c, s) = sample(self, now);
            self.star_flight = if self.motion_enabled() {
                if self.prefs.sounds_pet && self.prefs.motion_style == "playful" { self.play_sfx(crate::sound::Sfx::Fly); }
                Some(StarFlight {
                    from: c,
                    from_size: s,
                    to_hero: true,
                    started: now,
                    dur: 0.50,
                    lift: 1.0,
                })
            } else {
                None
            };
            self.pet_at_hero = true;
            self.pet_wander = None;
            self.pet_dragging = false;
            self.pet_drag_moved = false;
            self.pet_bubble = None;
            ctx.request_repaint();
        } else if !hero_mode && self.pet_at_hero {
            let (c, s) = sample(self, now);
            self.star_flight = if self.motion_enabled() {
                if self.prefs.sounds_pet && self.prefs.motion_style == "playful" { self.play_sfx(crate::sound::Sfx::Fly); }
                Some(StarFlight {
                    from: c,
                    from_size: s,
                    to_hero: false,
                    started: now,
                    dur: 0.46,
                    lift: 1.0,
                })
            } else {
                None
            };
            self.pet_at_hero = false;
            self.pet_wander = None;
            self.pet_dragging = false;
            self.pet_drag_moved = false;
            self.pet_bubble = None;
            ctx.request_repaint();
        }

        // ---- Blink timer is shared by both homes.
        if now >= self.pet_next_blink {
            self.pet_blink_until = Some(now + Duration::from_millis(140));
            let d = 2600.0 + self.pet_rand() * 4200.0;
            self.pet_next_blink = now + Duration::from_millis(d as u64);
        }
        let blink = self.pet_blink_active(now);
        let pointer = ctx.input(|i| i.pointer.hover_pos());
        let anim_phase = if self.motion_enabled() {
            ctx.input(|i| i.time) as f32
                * 1.5
                * self.motion_factor()
                * match self.prefs.star_personality.as_str() {
                    "chill" => 0.65,
                    "dramatic" => 1.35,
                    _ => 1.0,
                }
        } else {
            0.0
        };
        if let Some(t) = self.pet_emotion_until {
            if now >= t {
                self.pet_emotion = "happy".to_string();
                self.pet_emotion_until = None;
            }
        }
        let aura_mult = self.pet_emotion_aura_mult();

        // ---- In-flight rendering: gliding star with a sparkling trail.
        if let Some(f) = self.star_flight {
            let raw = now.duration_since(f.started).as_secs_f32() / f.dur;
            if raw < 1.0 {
                let (fc, fs) = Self::star_flight_sample(&f, raw, hero_anchor, corner_center, size);
                let dest_x = if f.to_hero {
                    hero_anchor.map(|(p, _)| p.x).unwrap_or(corner_center.x)
                } else {
                    corner_center.x
                };
                let tilt_f = (dest_x - f.from.x).signum() * 0.24 * (std::f32::consts::PI * raw).sin();
                let mut trail: Vec<(egui::Pos2, f32, Color32)> = Vec::with_capacity(6);
                let trail_col = mix(accent(), Color32::WHITE, 0.45);
                for k in 1..=6 {
                    let tk = raw - 0.034 * k as f32;
                    if tk > 0.0 {
                        let (tc, ts) = Self::star_flight_sample(&f, tk, hero_anchor, corner_center, size);
                        let fade = (1.0 - k as f32 / 7.0).clamp(0.0, 1.0);
                        trail.push((
                            tc + egui::vec2(0.0, -ts * 0.04),
                            ts * (0.045 + 0.075 * fade),
                            alpha(trail_col, (16.0 + 150.0 * fade) as u8),
                        ));
                    }
                }
                let eye_off = self.pet_eye_offset(pointer, fc, fs);
                self.show_star_pet(
                    ctx,
                    fc,
                    fs,
                    anim_phase,
                    blink,
                    eye_off,
                    aura_mult.max(1.1),
                    0.9,
                    1.0,
                    Sense::hover(),
                    "drx_star_flight",
                    &trail,
                    tilt_f,
                );
                ctx.request_repaint_after(Duration::from_millis(16));
                return;
            }
            // Landed: settle with a soft pop and a chime.
            self.star_flight = None;
            if f.to_hero {
                self.pet_wander = None;
                self.pet_bubble = None;
            } else if !docked {
                self.pet_pos = Some(egui::pos2(
                    corner_home.x.clamp(min_x, max_x),
                    corner_home.y.clamp(min_y, max_y),
                ));
                self.pet_next_wander = Some(now + self.pet_wander_delay());
            }
            self.pet_pop_at = Some(now);
            if self.prefs.sounds_pet && self.prefs.motion_style == "playful" { self.play_sfx(crate::sound::Sfx::Land); }
            ctx.request_repaint_after(Duration::from_millis(16));
        }

        // ---- Star resting at the heart of the welcome orbit.
        if self.pet_at_hero {
            if let Some((hc, hs)) = hero_anchor {
                let bloom_a = if self.motion_enabled() {
                    ease_out_cubic(self.welcome_anim)
                } else {
                    1.0
                };
                let opacity = 0.3 + 0.7 * bloom_a;
                let pop_scale = self
                    .pet_pop_at
                    .map(|t| {
                        let e = t.elapsed().as_secs_f32();
                        if e < 0.32 {
                            1.0 + 0.12 * (e / 0.32 * std::f32::consts::PI).sin()
                        } else {
                            1.0
                        }
                    })
                    .unwrap_or(1.0);
                let calm_phase = anim_phase * 0.55;
                if self.pet_pop_at.is_some_and(|t| t.elapsed().as_secs_f32() < 0.32) {
                    ctx.request_repaint_after(Duration::from_millis(16));
                }
                // Tiny breathing keeps the resting star alive without fidgeting.
                let breathe = if self.motion_enabled() && !self.prefs.star_pixel {
                    1.0 + 0.016 * (calm_phase * 1.15).sin()
                } else {
                    1.0
                };
                let drawn = hs * pop_scale * breathe;
                let eye_off = self.pet_eye_offset(pointer, hc, drawn);
                // It rests slightly on its side and rocks very gently.
                let tilt = if self.prefs.star_pixel { 0. } else { -0.17 + (calm_phase * 0.5).sin() * 0.045 };
                let resp = self.show_star_pet(
                    ctx,
                    hc,
                    drawn,
                    calm_phase,
                    blink,
                    eye_off,
                    aura_mult.max(0.9),
                    0.55,
                    opacity,
                    Sense::click(),
                    "drx_star_pet",
                    &[],
                    tilt,
                );
                let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
                if resp.hovered() {
                    resp.clone()
                        .on_hover_text("Звёздочка · нажмите для реакции");
                }
                if resp.clicked() {
                    let now2 = Instant::now();
                    let love = self.pet_rand() < 0.2;
                    self.pet_last_click = Some(now2);
                    self.pet_pop_at = Some(now2);
                    self.pet_burst_at = Some(now2);
                    self.pet_react(if love { "love" } else { "embrace" }, true, 0.55, None);
                    ctx.request_repaint_after(Duration::from_millis(16));
                }
                // Speech bubble pops to the right of the star in the hero.
                self.paint_pet_bubble(
                    ctx,
                    egui::pos2(hc.x - drawn * 0.5, hc.y - drawn * 0.5),
                    drawn,
                    ctx.content_rect(),
                    Instant::now(),
                    true,
                );
                self.paint_pet_burst(ctx, hc, drawn, Instant::now());
            }
            return;
        }

        // ---- Companion resting at its corner home (free pet behaviour).
        let mut pos = corner_home;

        let can_wander = chatting && !docked && !self.busy && !self.pet_dragging
            && self.motion_enabled() && self.prefs.star_wander != "off";
        if !can_wander {
            self.pet_wander = None;
        }
        if self.pet_next_wander.is_none() {
            let delay = self.pet_wander_delay();
            self.pet_next_wander = Some(now + delay);
        }
        if let Some((from, to, start)) = self.pet_wander {
            let dur = 1.55_f32;
            let u = (now.duration_since(start).as_secs_f32() / dur).clamp(0.0, 1.0);
            // Track the current margin even if the window is resized mid-glide.
            let s = u * u * (3.0 - 2.0 * u);
            pos.y = (from.y + (to.y - from.y) * s).clamp(min_y, max_y);
            if u >= 1.0 {
                self.pet_wander = None;
                let d = self.pet_wander_delay();
                self.pet_next_wander = Some(now + d);
            } else {
                ctx.request_repaint_after(Duration::from_millis(16));
            }
        } else if can_wander && self.pet_next_wander.is_some_and(|t| now >= t) {
            let to = egui::pos2(pos.x, (max_y - self.pet_rand() * 180.).max(min_y));
            let far = (to - pos).length() > 60.0;
            if far {
                self.pet_wander = Some((pos, to, now));
                self.pet_next_wander = None;
                self.pet_react("wander", false, 0.5, None);
            } else {
                let d = self.pet_wander_delay();
                self.pet_next_wander = Some(now + d);
            }
        }
        if !docked {
            self.pet_pos = Some(pos);
        }

        // ---- Idle chatter timers
        if now >= self.pet_next_idle {
            let d = 26000.0 + self.pet_rand() * 22000.0;
            self.pet_next_idle = now + Duration::from_millis(d as u64);
            if !self.pet_dragging
                && !self.busy
                && self.input.is_empty()
                && self.pet_wander.is_none()
                && self.prefs.star_chattiness == "chatty"
            {
                self.pet_react("idle", true, 0.85, None);
            }
        }
        self.expire_pet_bubble(now);

        let bob_amp = match self.prefs.star_personality.as_str() {
            "dramatic" => 1.4,
            "chill" => 0.6,
            _ => 1.0,
        } * if self.pet_emotion == "excited" || self.pet_emotion == "joy" {
            1.35
        } else {
            1.0
        };

        // Pop / flip animation offsets
        let pop_scale = self
            .pet_pop_at
            .map(|t| {
                let e = t.elapsed().as_secs_f32();
                if e < 0.28 {
                    1.0 + 0.10 * (e / 0.28 * std::f32::consts::PI).sin()
                } else {
                    1.0
                }
            })
            .unwrap_or(1.0);
        let flip = self.pet_flip_at.and_then(|t| {
            let e = t.elapsed().as_secs_f32();
            if e < 0.55 {
                Some(e / 0.55)
            } else {
                None
            }
        });
        if self.pet_flip_at.is_some() && flip.is_none() {
            self.pet_flip_at = None;
        }
        let flip_jump = flip
            .map(|u| -(u * std::f32::consts::PI).sin() * size * 0.28)
            .unwrap_or(0.0);
        let drawn_size = size * pop_scale;
        let center = egui::pos2(pos.x + size * 0.5, pos.y + size * 0.5 + flip_jump);
        let eye_off = self.pet_eye_offset(pointer, center, drawn_size);

        let area_resp = egui::Area::new(egui::Id::new("drx_star_pet"))
            .order(egui::Order::Foreground)
            .fixed_pos(pos)
            .show(ctx, |ui| {
                let sense = if docked { Sense::click() } else { Sense::click_and_drag() };
                let (_, resp) = ui.allocate_exact_size(egui::vec2(size, size), sense);
                let resp = resp.on_hover_cursor(if docked { egui::CursorIcon::PointingHand } else { egui::CursorIcon::Grab });
                let p = ui.painter().clone();
                let tex_color = self.prefs.star_color.clone();
                self.paint_star_pet(
                    &p,
                    center,
                    drawn_size,
                    anim_phase,
                    &tex_color,
                    true,
                    true,
                    eye_off,
                    blink,
                    aura_mult,
                    bob_amp,
                    flip.unwrap_or(0.) * std::f32::consts::TAU,
                );
                resp
            });
        let resp = area_resp.inner;

        // ---- Drag handling
        if resp.drag_started() {
            if let Some(p) = ctx.input(|i| i.pointer.interact_pos()) {
                self.pet_pointer_off = p - pos;
            }
            self.pet_dragging = true;
            self.pet_drag_moved = false;
            self.pet_wander = None;
        }
        if resp.dragged() {
            if let Some(p) = ctx.input(|i| i.pointer.interact_pos()) {
                let np = p - self.pet_pointer_off;
                let clamped = dodge_composer(egui::pos2(np.x.clamp(min_x, max_x), np.y.clamp(min_y, max_y)));
                if (clamped - pos).length() > 1.0 {
                    self.pet_drag_moved = true;
                }
                self.pet_pos = Some(clamped);
            }
            ctx.request_repaint();
        }
        if resp.drag_stopped() {
            let moved = self.pet_drag_moved;
            self.pet_dragging = false;
            self.pet_drag_moved = false;
            if let Some(np) = self.pet_pos {
                self.prefs.star_x = Some(np.x);
                self.prefs.star_y = Some(np.y);
                save_prefs(&self.prefs);
            }
            if moved {
                self.pet_react("drag", true, 0.9, None);
            }
        }

        // ---- Click / double-click
        if resp.clicked() {
            let now2 = Instant::now();
            let dbl = self
                .pet_last_click
                .map(|t| now2.duration_since(t) < Duration::from_millis(360))
                .unwrap_or(false);
            self.pet_last_click = Some(now2);
            self.pet_burst_at = Some(now2);
            if dbl {
                self.pet_flip_at = Some(now2);
                self.pet_react("flip", true, 1.0, None);
                ctx.request_repaint_after(Duration::from_millis(16));
            } else {
                let love = self.pet_rand() < 0.14;
                self.pet_react(if love { "love" } else { "poke" }, true, 1.0, None);
            }
        }
        if resp.hovered() {
            let tip = if docked {
                "Звёздочка · двойной клик для сальто".to_string()
            } else if self.prefs.star_name.trim().is_empty() {
                "Звёздочка-питомец · перетащите, кликните или дважды кликните".to_string()
            } else {
                format!(
                    "Звёздочка-питомец по имени {} · перетащите или кликните",
                    self.prefs.star_name.trim()
                )
            };
            resp.on_hover_text(tip);
        }

        // ---- Speech bubble + sparkles
        self.paint_pet_bubble(ctx, pos, size, screen, now, false);
        self.paint_pet_burst(ctx, center, drawn_size, now);
    }

    /// Drop an expired speech bubble.
    fn expire_pet_bubble(&mut self, now: Instant) {
        if let Some((_, at)) = &self.pet_bubble {
            if now.duration_since(*at) > Duration::from_millis(4300) {
                self.pet_bubble = None;
            }
        }
    }

    /// Draw the companion's speech bubble next to the star. `anchor` is the
    /// top-left corner of the star bounding box; `side_right` puts the bubble
    /// beside the star (hero orbit) instead of above/below it (corner home).
    fn paint_pet_bubble(
        &mut self,
        ctx: &egui::Context,
        anchor: egui::Pos2,
        size: f32,
        screen: egui::Rect,
        now: Instant,
        side_right: bool,
    ) {
        self.expire_pet_bubble(now);
        let Some((text, at)) = self.pet_bubble.clone() else {
            return;
        };
        let age = now.duration_since(at).as_secs_f32();
        if age >= 4.3 {
            return;
        }
        let fade = if age < 0.18 {
            age / 0.18
        } else if age > 3.9 {
            ((4.3 - age) / 0.4).clamp(0.0, 1.0)
        } else {
            1.0
        };
        let pop = if age < 0.22 {
            1.0 - 0.08 * (1.0 - age / 0.22).powi(2)
        } else {
            1.0
        };
        let max_w = 228.0_f32;
        let galley = ctx.fonts_mut(|f| {
            f.layout(
                text.clone(),
                FontId::proportional(12.5),
                text_strong(),
                max_w - 24.0,
            )
        });
        let bw = (galley.size().x + 24.0).clamp(70.0, max_w);
        let bh = galley.size().y + 18.0;
        let (bx, mut by) = if side_right {
            let bx = (anchor.x + size + 4.0)
                .min((screen.right() - bw - 6.0).max(screen.left() + 6.0))
                .max(screen.left() + 6.0);
            let by = (anchor.y + size * 0.5 - bh * 0.5)
                .clamp(screen.top() + 6.0, (screen.bottom() - bh - 6.0).max(screen.top() + 6.0));
            (bx, by)
        } else {
            // Keep the bubble inside the workspace too — never on the sidebar.
            let work_left=screen.left()+self.nav_width()+6.;
            let bx = (anchor.x + size * 0.5 - bw * 0.5)
                .clamp(work_left, (screen.right() - bw - 6.0).max(work_left));
            let mut by = anchor.y - bh - 6.0;
            if by < screen.top() + 6.0 {
                by = (anchor.y + size + 6.0).min(screen.bottom() - bh - 6.0);
            }
            (bx, by)
        };
        // Never cover the composer: lift the bubble above it if they collide.
        let comp = self.composer_rect.expand(4.0);
        if comp.width() > 0.0
            && comp.height() > 0.0
            && egui::Rect::from_min_size(egui::pos2(bx, by), egui::vec2(bw, bh)).intersects(comp)
        {
            let above = comp.top() - bh - 8.0;
            if above >= screen.top() + 6.0 {
                by = above;
            } else {
                let below = comp.bottom() + 8.0;
                if below + bh <= screen.bottom() - 6.0 {
                    by = below;
                }
            }
        }
        let cx = bx + bw * 0.5;
        let cy = by + bh * 0.5;
        let pos = egui::pos2(cx - bw * 0.5 * pop, cy - bh * 0.5 * pop);
        egui::Area::new(egui::Id::new("drx_star_pet_bubble"))
            .order(egui::Order::Foreground)
            .fixed_pos(pos)
            .interactable(false)
            .show(ctx, |ui| {
                ui.set_opacity(fade);
                ui.set_width(bw * pop);
                egui::Frame::NONE
                    .fill(mix(bg(), card(), 0.30))
                    .stroke(Stroke::new(1.0, mix(border(), accent(), 0.35)))
                    .corner_radius(13)
                    .inner_margin(egui::Margin::symmetric(12, 9))
                    .show(ui, |ui| {
                        ui.set_max_width(max_w - 24.0);
                        ui.add(egui::Label::new(
                            RichText::new(text).size(12.5).color(text_strong()),
                        ));
                    });
            });
        if self.motion_enabled() || age < 0.3 {
            ctx.request_repaint_after(Duration::from_millis(16));
        }
    }

    /// A tiny firework of sparkles around the pet right after a click.
    fn paint_pet_burst(&mut self, ctx: &egui::Context, center: egui::Pos2, size: f32, now: Instant) {
        let Some(at) = self.pet_burst_at else { return };
        let age = now.duration_since(at).as_secs_f32();
        if age >= 0.62 {
            self.pet_burst_at = None;
            return;
        }
        if !self.motion_enabled() {
            self.pet_burst_at = None;
            return;
        }
        let screen = ctx.content_rect();
        let u = (age / 0.62).clamp(0.0, 1.0);
        let e = 1.0 - (1.0 - u).powi(2);
        let cols = [accent(), mix(accent(), Color32::WHITE, 0.45), success()];
        egui::Area::new(egui::Id::new("drx_star_burst"))
            .order(egui::Order::Foreground)
            .fixed_pos(screen.min)
            .interactable(false)
            .show(ctx, |ui| {
                let p = ui.painter();
                let n = 9;
                for i in 0..n {
                    let h = hash01((i as u32).wrapping_mul(17).wrapping_add(3));
                    let h2 = hash01((i as u32).wrapping_mul(29).wrapping_add(11));
                    let ang = i as f32 / n as f32 * std::f32::consts::TAU + h * 0.6 - 0.3;
                    let dist = size * (0.42 + 0.34 * e) * (0.72 + 0.5 * h2);
                    let pos = center + egui::vec2(ang.cos(), ang.sin() * 0.92) * dist;
                    let r = size * 0.055 * (1.0 - u * 0.65) * (0.7 + 0.6 * h);
                    let a = ((1.0 - u).powf(0.7) * 235.0) as u8;
                    paint_sparkle(&p, pos, r.max(1.5), alpha(cols[i % cols.len()], a));
                }
            });
        ctx.request_repaint_after(Duration::from_millis(16));
    }

    fn pet_wander_delay(&mut self) -> Duration {
        if self.prefs.star_wander == "off" {
            return Duration::from_secs(3600);
        }
        let (lo, hi) = match self.prefs.star_personality.as_str() {
            "chill" => (19.0, 36.0),
            "dramatic" => (13.0, 26.0),
            "rude" => (9.0, 19.0),
            _ => (10.0, 21.0),
        };
        let f = match self.prefs.star_wander.as_str() {
            "rare" => 2.4,
            "often" => 0.5,
            _ => 1.0,
        };
        let r = self.pet_rand();
        Duration::from_secs_f32((lo + r * (hi - lo)) * f)
    }

    fn start_update_download(&mut self) {
        if self.update_downloading.is_some() {
            return;
        }
        if let (Some(url), Some(ver)) = (self.update_url.clone(), self.update_latest.clone()) {
            self.update_downloading = Some(0);
            self.update_error = None;
            self.send(Cmd::InstallUpdate { url, version: ver.clone() });
            self.show_toast(format!("Скачиваю DR1XXCode {ver} с GitHub Releases…"));
        } else {
            let msg = "В релизе нет установщика для вашей ОС.".to_string();
            self.update_error = Some(msg.clone());
            self.show_toast(msg);
        }
    }

    fn render_appearance_modal(&mut self, ctx: &egui::Context) {
        let screen = ctx.content_rect();
        let mut close = false;
        let mut hovered_theme = None;
        let e = ease_out_cubic(self.appear_anim);
        egui::Area::new(egui::Id::new("drx_appearance_backdrop"))
            .order(egui::Order::Middle)
            .fixed_pos(screen.min)
            .show(ctx, |ui| {
                let (rect, resp) = ui.allocate_exact_size(screen.size(), Sense::click());
                ui.painter().rect_filled(
                    rect,
                    0.0,
                    Color32::from_black_alpha((if is_light() { 72. } else { 116. } * e) as u8),
                );
                if resp.clicked() {
                    close = true;
                }
            });
        let w = 780.0_f32;
        // Header + scrollable grid of LUMINA themes (3 columns) + footer.
        let h = 604.0_f32.min(screen.height() - 48.);
        let mut pick: Option<usize> = None;
        let mut close_btn = false;
        egui::Area::new(egui::Id::new("drx_appearance_modal"))
            .order(egui::Order::Foreground)
            .anchor(Align2::CENTER_CENTER, [0.0, (1.0 - e) * 5.])
            .show(ctx, |ui| {
                ui.set_opacity(e);
                egui::Frame::NONE
                    .fill(bg())
                    .stroke(Stroke::new(1.0, border()))
                    .corner_radius(18)
                    .shadow(popover_shadow())
                    .inner_margin(egui::Margin::same(0))
                    .show(ui, |ui| {
                        let (rect, _) = ui.allocate_exact_size(egui::vec2(w, h), Sense::hover());
                        let o = rect.min;
                        let p = ui.painter().clone();
                        p.text(
                            egui::pos2(o.x + 26.0, o.y + 24.0),
                            Align2::LEFT_TOP,
                            "Оформление",
                            font_semibold(19.),
                            text_strong(),
                        );
                        p.text(
                            egui::pos2(o.x + 26.0, o.y + 56.),
                            Align2::LEFT_TOP,
                            "Наведите для просмотра, нажмите для выбора.",
                            FontId::proportional(12.5),
                            text_muted(),
                        );
                        let cur = active_theme_label().to_string();
                        p.text(
                            egui::pos2(o.x + w - 68.0, o.y + 36.0),
                            Align2::RIGHT_CENTER,
                            cur,
                            FontId::proportional(11.5),
                            meta_gray(),
                        );
                        let xr = egui::Rect::from_min_size(
                            egui::pos2(o.x + w - 26.0 - 30.0, o.y + 22.0),
                            egui::vec2(30.0, 30.0),
                        );
                        let xresp = ui.interact(xr, ui.id().with("appearance_close"), Sense::click());
                        if xresp.hovered() {
                            p.rect_filled(xr, 8.0, hover_overlay());
                        }
                        paint_icon(
                            &p,
                            xr.center(),
                            Icon::Close,
                            if xresp.hovered() {
                                text_strong()
                            } else {
                                text_muted()
                            },
                        );
                        if xresp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                            close_btn = true;
                        }

                        self.winter_controls(
                            ui,
                            egui::Rect::from_min_size(o + egui::vec2(26., 88.), egui::vec2(w - 52., 60.)),
                        );
                        let list = themes();
                        let active = self.prefs.effective_theme();
                        let gap = 12.0_f32;
                        let cw = 230.0_f32;
                        let ch = 112.0_f32;
                        let grid_rect = egui::Rect::from_min_size(
                            egui::pos2(o.x + 26.0, o.y + 164.0),
                            egui::vec2(w - 40.0, h - 164.0 - 74.0),
                        );
                        ui.scope_builder(
                            egui::UiBuilder::new()
                                .max_rect(grid_rect)
                                .layout(Layout::top_down(Align::Min)),
                            |ui| {
                                ui.set_clip_rect(grid_rect);
                                egui::ScrollArea::vertical()
                                    .id_salt("drx_theme_scroll")
                                    .auto_shrink([false, false])
                                    .show(ui, |ui| {
                                        ui.spacing_mut().item_spacing = egui::vec2(gap, gap);
                                        let rows = (list.len() + 2) / 3;
                                        for row in 0..rows {
                                            ui.horizontal(|ui| {
                                                ui.spacing_mut().item_spacing.x = gap;
                                                for col in 0..3 {
                                                    let i = row * 3 + col;
                                                    if i >= list.len() {
                                                        break;
                                                    }
                                                    let t = &list[i];
                                                    let (r, resp) = ui.allocate_exact_size(
                                                        egui::vec2(cw, ch),
                                                        Sense::click(),
                                                    );
                                                    let p = ui.painter();
                                                    let hov = resp.hovered();
                                                    let sel = t.id == active;
                                                    p.rect_filled(r, 14.0, t.card);
                                                    let stroke_col = if sel {
                                                        t.accent
                                                    } else if hov {
                                                        mix(t.border, t.accent, 0.6)
                                                    } else {
                                                        t.border
                                                    };
                                                    p.rect_stroke(
                                                        r,
                                                        14.0,
                                                        Stroke::new(if sel { 1.8 } else { 1.0 }, stroke_col),
                                                        egui::StrokeKind::Inside,
                                                    );
                                                    // Miniature interface preview in the theme's own tokens.
                                                    let pv = egui::Rect::from_min_size(
                                                        egui::pos2(r.left() + 10.0, r.top() + 10.0),
                                                        egui::vec2(cw - 20.0, 44.0),
                                                    );
                                                    p.rect_filled(pv, 9.0, t.bg);
                                                    p.rect_stroke(
                                                        pv,
                                                        9.0,
                                                        Stroke::new(1.0, mix(t.border, t.bg, 0.35)),
                                                        egui::StrokeKind::Inside,
                                                    );
                                                    let side = egui::Rect::from_min_size(
                                                        pv.min,
                                                        egui::vec2(28.0, pv.height()),
                                                    );
                                                    p.rect_filled(side, 9.0, t.page_bg);
                                                    let blk = egui::Rect::from_min_size(
                                                        egui::pos2(pv.left() + 36.0, pv.top() + 6.0),
                                                        egui::vec2(92.0, 32.0),
                                                    );
                                                    p.rect_filled(blk, 6.0, t.card);
                                                    p.rect_stroke(
                                                        blk,
                                                        6.0,
                                                        Stroke::new(1.0, t.border),
                                                        egui::StrokeKind::Inside,
                                                    );
                                                    p.circle_filled(
                                                        egui::pos2(blk.left() + 11.0, blk.top() + 19.0),
                                                        3.0,
                                                        t.accent,
                                                    );
                                                    p.rect_filled(
                                                        egui::Rect::from_min_size(
                                                            egui::pos2(blk.left() + 19.0, blk.top() + 8.0),
                                                            egui::vec2(46.0, 4.0),
                                                        ),
                                                        2.0,
                                                        t.text_strong,
                                                    );
                                                    p.rect_filled(
                                                        egui::Rect::from_min_size(
                                                            egui::pos2(blk.left() + 19.0, blk.top() + 16.0),
                                                            egui::vec2(30.0, 3.0),
                                                        ),
                                                        1.5,
                                                        t.meta_gray,
                                                    );
                                                    p.rect_filled(
                                                        egui::Rect::from_min_size(
                                                            egui::pos2(blk.left() + 8.0, blk.top() + 25.0),
                                                            egui::vec2(70.0, 2.5),
                                                        ),
                                                        1.25,
                                                        t.text_muted,
                                                    );
                                                    let ub = egui::Rect::from_min_size(
                                                        egui::pos2(pv.right() - 78.0, pv.top() + 8.0),
                                                        egui::vec2(66.0, 10.0),
                                                    );
                                                    p.rect_filled(ub, 5.0, t.user_bubble);
                                                    let ab = egui::Rect::from_min_size(
                                                        egui::pos2(pv.right() - 60.0, pv.top() + 22.0),
                                                        egui::vec2(48.0, 10.0),
                                                    );
                                                    p.rect_filled(ab, 5.0, t.accent);
                                                    p.text(
                                                        egui::pos2(r.left() + 14.0, r.top() + 62.0),
                                                        Align2::LEFT_TOP,
                                                        t.label,
                                                        font_semibold(13.5),
                                                        t.text_strong,
                                                    );
                                                    p.text(
                                                        egui::pos2(r.left() + 14.0, r.top() + 84.0),
                                                        Align2::LEFT_TOP,
                                                        t.tagline,
                                                        FontId::proportional(11.0),
                                                        t.meta_gray,
                                                    );
                                                    if hov {
                                                        hovered_theme = Some(i);
                                                    }
                                                    if sel {
                                                        let cc = egui::pos2(r.right() - 20.0, r.top() + 20.0);
                                                        p.circle_filled(cc, 9.0, t.accent);
                                                        p.line_segment(
                                                            [
                                                                cc + egui::vec2(-4.0, 0.0),
                                                                cc + egui::vec2(-1.0, 3.2),
                                                            ],
                                                            Stroke::new(1.7, t.on_accent),
                                                        );
                                                        p.line_segment(
                                                            [
                                                                cc + egui::vec2(-1.0, 3.2),
                                                                cc + egui::vec2(4.2, -3.0),
                                                            ],
                                                            Stroke::new(1.7, t.on_accent),
                                                        );
                                                    }
                                                    if resp
                                                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                                                        .clicked()
                                                    {
                                                        pick = Some(i);
                                                    }
                                                }
                                            });
                                        }
                                        ui.add_space(4.0);
                                    });
                            },
                        );

                        // Footer
                        let fy = o.y + h - 62.0;
                        p.line_segment(
                            [egui::pos2(o.x + 26.0, fy), egui::pos2(o.x + w - 26.0, fy)],
                            Stroke::new(1.0, border()),
                        );
                        p.text(
                            egui::pos2(o.x + 26.0, o.y + h - 31.0),
                            Align2::LEFT_CENTER,
                            if self.prefs.effective_theme() == winter::ID {
                                format!(
                                    "Обычная тема: {}",
                                    themes()
                                        .iter()
                                        .find(|t| t.id == self.prefs.theme)
                                        .map_or("Carbon Mint", |t| t.label)
                                )
                            } else {
                                format!("{} тем и зимнее оформление", themes().len())
                            },
                            FontId::proportional(11.5),
                            text_faint(),
                        );
                        let br = egui::Rect::from_min_size(
                            egui::pos2(o.x + w - 26.0 - 104.0, o.y + h - 48.0),
                            egui::vec2(104.0, 34.0),
                        );
                        let bresp = ui.interact(br, ui.id().with("appearance_done"), Sense::click());
                        let bh = bresp.hovered();
                        p.rect_filled(br, 10.0, if bh { accent_hover() } else { accent() });
                        let g = p.layout_no_wrap("Готово".to_string(), font_semibold(12.0), on_accent());
                        p.galley(
                            egui::pos2(br.center().x - g.size().x * 0.5, br.center().y - g.size().y * 0.5),
                            g,
                            on_accent(),
                        );
                        if bresp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                            close = true;
                        }
                    });
            });
        let closing = close || close_btn || ctx.input(|i| i.key_pressed(egui::Key::Escape));
        if let Some(i) = pick {
            let t = &themes()[i];
            if t.id != self.prefs.effective_theme() {
                let label = t.label.to_string();
                set_theme(t.id);
                self.prefs.select_base(t.id);
                save_prefs(&self.prefs);
                self.theme_changed = true;
                self.play_sfx(crate::sound::Sfx::Theme);
                self.show_toast(format!("Тема: {}", active_theme_label()));
                if self.prefs.star && self.prefs.star_events {
                    self.pet_react("theme", true, 0.9, Some(&label));
                }
            }
        }
        if closing || hovered_theme.is_none() || pick.is_some() {
            self.work.preview = None;
            self.sync_season();
        } else if let Some(i) = hovered_theme {
            if self.work.preview.map(|v| v.0) != Some(i) {
                self.work.preview = Some((i, Instant::now()));
            }
            if self
                .work
                .preview
                .is_some_and(|(_, at)| at.elapsed() >= Duration::from_millis(280))
                && themes()[i].id != active_theme_id()
            {
                set_theme(themes()[i].id);
                self.theme_changed = true;
            }
        }
        if closing {
            if self.appearance_open {
                self.play_sfx(crate::sound::Sfx::Close);
            }
            self.appearance_open = false;
        }
    }

    fn render_about_popover(&mut self, ctx: &egui::Context) {
        if popover_backdrop(ctx, "drx_about_backdrop") {
            self.about_pop = false;
            self.play_sfx(crate::sound::Sfx::Close);
            return;
        }
        let e = ease_out_cubic(self.about_anim);
        let mut open_repo = false;
        let mut open_releases = false;
        let mut check = false;
        let mut install = false;
        let mut close = false;
        let cover = self.about_cover.get_or_insert_with(|| {
            Self::artwork(ctx, "aurora-cover", include_bytes!("../assets/cover.png"))
        }).id();
        let width = 448.0;
        egui::Area::new(egui::Id::new("drx_about_pop"))
            .order(egui::Order::Foreground)
            .anchor(Align2::CENTER_CENTER, [0.0,(1.0 - e) * 8.0])
            .show(ctx, |ui| {
                ui.set_opacity(e);
                egui::Frame::NONE
                    .fill(card())
                    .stroke(Stroke::new(1.0, border()))
                    .corner_radius(14)
                    .shadow(popover_shadow())
                    .inner_margin(egui::Margin::same(18))
                    .show(ui, |ui| {
                        ui.set_width(width);
                        ui.spacing_mut().item_spacing = egui::vec2(0.0, 8.0);
                        let (header, _) = ui.allocate_exact_size(egui::vec2(width, 32.), Sense::hover());
                        ui.painter().text(header.left_center(), Align2::LEFT_CENTER,
                            "О программе", font_semibold(16.), text_strong());
                        let x = egui::Rect::from_center_size(header.right_center() - egui::vec2(16., 0.), egui::vec2(32., 32.));
                        let resp = ui.interact(x, ui.scope_id().with("about_close"), Sense::click());
                        if resp.hovered() || resp.has_focus() { ui.painter().rect_filled(x, 7., hover_overlay()); }
                        paint_icon(ui.painter(), x.center(), Icon::Close, text_muted());
                        close = resp.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text("Закрыть · Esc").clicked();
                        ui.add(egui::Image::new((cover, egui::vec2(width, width * 5. / 16.)))
                            .corner_radius(10).alt_text("DR1XXCode · Северное сияние"));
                        ui.add_space(4.);
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("DR1XXCode · LUMINA").font(font_semibold(14.)).color(text_strong()));
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                ui.label(RichText::new(format!("Версия {}", crate::updater::APP_VERSION)).size(12.).color(text_faint()));
                            });
                        });
                        ui.label(
                            RichText::new(
                                "Настольный клиент OpenCode для работы с кодом и документами.",
                            )
                            .size(13.0)
                            .color(text_muted()),
                        );
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 8.0;
                            if soft_button(ui, "Исходный код", false, true) {
                                open_repo = true;
                            }
                            if soft_button(ui, "Релизы", false, true) {
                                open_releases = true;
                            }
                        });
                        ui.add_space(4.);
                        let (sep, _) = ui.allocate_exact_size(egui::vec2(width, 1.0), Sense::hover());
                        ui.painter().line_segment(
                            [
                                egui::pos2(sep.left(), sep.center().y),
                                egui::pos2(sep.right(), sep.center().y),
                            ],
                            Stroke::new(1.0, border()),
                        );
                        ui.label(RichText::new("Обновления").font(font_semibold(13.)).color(text_strong()));
                        if let Some(pct) = self.update_downloading {
                            ui.label(
                                RichText::new(format!("Скачиваю установщик… {pct}%"))
                                    .size(12.0)
                                    .color(accent()),
                            );
                            let (bar, _) =
                                ui.allocate_exact_size(egui::vec2(width, 6.0), Sense::hover());
                            let p = ui.painter();
                            p.rect_filled(bar, 3.0, track());
                            let fw = (bar.width() * pct as f32 / 100.0).max(6.0);
                            p.rect_filled(
                                egui::Rect::from_min_size(bar.min, egui::vec2(fw, bar.height())),
                                3.0,
                                accent(),
                            );
                        } else if self.update_checking {
                            ui.horizontal(|ui| {
                                ui.add(egui::Spinner::new().size(12.0));
                                ui.label(
                                    RichText::new("Проверяю GitHub Releases…")
                                        .size(12.0)
                                        .color(text_muted()),
                                );
                            });
                        } else if let Some(v) = self.update_latest.clone() {
                            ui.label(
                                RichText::new(format!("Доступна новая версия v{v}"))
                                    .size(12.5)
                                    .strong()
                                    .color(success()),
                            );
                            if soft_button(ui, "Скачать и установить", true, true) {
                                install = true;
                            }
                        } else if let Some(err) = self.update_error.clone() {
                            ui.label(
                                RichText::new(format!("Не удалось проверить обновления: {err}"))
                                    .size(11.5)
                                    .color(text_faint()),
                            );
                            if soft_button(ui, "Повторить", false, true) {
                                check = true;
                            }
                        } else {
                            ui.label(
                                RichText::new(format!(
                                    "У вас последняя версия · v{}",
                                    crate::updater::APP_VERSION
                                ))
                                .size(12.0)
                                .color(text_muted()),
                            );
                            if soft_button(ui, "Проверить обновления", false, true) {
                                check = true;
                            }
                        }
                    });
            });
        if open_repo {
            open_url(crate::updater::REPO_PAGE);
        }
        if open_releases {
            open_url(crate::updater::RELEASES_PAGE);
        }
        if install {
            self.start_update_download();
        }
        if check {
            self.update_checking = true;
            self.update_error = None;
            self.send(Cmd::CheckUpdate);
        }
        if close || ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.about_pop = false;
            self.play_sfx(crate::sound::Sfx::Close);
        }
    }

    /// "Звёздочка" — full settings dialog with the star art
    /// and all options extracted from Shield Protocol 2.1.
    fn render_star_settings(&mut self, ctx: &egui::Context) {
        let screen = ctx.content_rect();
        let w = 728.0_f32.min(screen.width() - 48.);

        let e = ease_out_cubic(self.star_pop_anim);
        let mut close = false;
        egui::Area::new(egui::Id::new("drx_star_backdrop"))
            .order(egui::Order::Middle)
            .fixed_pos(screen.min)
            .show(ctx, |ui| {
                let (rect, resp) = ui.allocate_exact_size(screen.size(), Sense::click());
                ui.painter().rect_filled(
                    rect,
                    0.0,
                    Color32::from_black_alpha((if is_light() { 72. } else { 116. } * e) as u8),
                );
                if resp.clicked() {
                    close = true;
                }
            });

        let mut np = self.prefs.clone();
        let mut tab = self.star_tab;
        let mut reset = false;
        let mut pick_color: Option<usize> = None;
        let mut test_sound = false;

        let mut volume_dragging = false;
        let mut volume_commit = false;
        let mut hex_input = if self.prefs.star_color == "custom" && !self.star_hex_input.is_empty() {
            self.star_hex_input.clone()
        } else {
            self.prefs.star_custom_color.clone()
        };
        let mut hsv_state = self
            .star_custom_hsv
            .unwrap_or_else(|| hsv_from_hex(&self.prefs.star_custom_color));
        let phase = if self.motion_enabled() {
            ctx.input(|i| i.time) as f32 * 1.5 * self.motion_factor()
        } else {
            0.0
        };
        let preview_tex = self.star_texture(&self.prefs.star_color).cloned();
        let preview_tint = star_color_tint_c(&self.prefs.star_color, &self.prefs.star_custom_color);

        egui::Area::new(egui::Id::new("drx_star_settings"))
            .order(egui::Order::Foreground)
            .anchor(Align2::CENTER_CENTER, [0.0, (1.0 - e) * 5.])
            .show(ctx, |ui| {
                ui.set_opacity(e);
                egui::Frame::NONE
                    .fill(bg())
                    .stroke(Stroke::new(1.0, border()))
                    .corner_radius(16)
                    .shadow(popover_shadow())
                    .inner_margin(egui::Margin::same(0))
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing = egui::vec2(0.0, 0.0);

                        // ---------- Header
                        let (hr, _) = ui.allocate_exact_size(egui::vec2(w, 72.), Sense::hover());
                        let p = ui.painter().clone();
                        let o = hr.min;
                        p.text(
                            egui::pos2(o.x + 26.0, o.y + 24.0),
                            Align2::LEFT_TOP,
                            "Настройки",
                            font_semibold(19.),
                            text_strong(),
                        );
                        let pc = egui::pos2(o.x + w - 98.0, o.y + 36.);
                        let bob = if phase == 0.0 {
                            0.0
                        } else {
                            (phase * 1.4).cos() * 2.5
                        };
                        let pc = pc + egui::vec2(0.0, bob);
                        if np.star_pixel {
                            orbit::companion(&p, pc, 42., preview_tint, egui::Vec2::ZERO, false, 0.);
                        } else if let Some(tex) = &preview_tex {
                            let pr = egui::Rect::from_center_size(pc, egui::vec2(52., 52.));
                            p.image(
                                tex.id(),
                                pr,
                                egui::Rect::from_min_max(
                                    egui::pos2(0.0, 0.0),
                                    egui::pos2(1.0, 1.0),
                                ),
                                Color32::WHITE,
                            );
                        }
                        if winter::active() && np.star_hat_auto {
                            winter::hat(&p, pc, if np.star_pixel {42.} else {52.}, 0.);
                        }
                        let xr = egui::Rect::from_min_size(
                            egui::pos2(o.x + w - 26.0 - 30.0, o.y + 16.0),
                            egui::vec2(30.0, 30.0),
                        );
                        let xresp = ui.interact(xr, ui.id().with("star_settings_close"), Sense::click());
                        if xresp.hovered() {
                            p.rect_filled(xr, 8.0, hover_overlay());
                        }
                        paint_icon(
                            &p,
                            xr.center(),
                            Icon::Close,
                            if xresp.hovered() { text_strong() } else { text_muted() },
                        );
                        if xresp
                            .on_hover_cursor(egui::CursorIcon::PointingHand)
                            .clicked()
                        {
                            close = true;
                        }

                        // ---------- Tabs
                        let (tr, _) = ui.allocate_exact_size(egui::vec2(w, 42.0), Sense::hover());
                        let tp = ui.painter().clone();
                        let tabs: [(&str, f32); 3] =
                            [("Звёздочка", 108.0), ("Звуки", 74.0), ("Анимация", 98.0)];
                        let mut tx = tr.left() + 16.;
                        for (i, (label, tw)) in tabs.iter().enumerate() {
                            let r = egui::Rect::from_min_size(
                                egui::pos2(tx, tr.top() + 4.0),
                                egui::vec2(*tw, 34.0),
                            );
                            let resp = ui
                                .interact(r, ui.id().with(("star_tab", i)), Sense::click())
                                .on_hover_cursor(egui::CursorIcon::PointingHand);
                            let active = tab as usize == i;
                            tp.text(
                                egui::pos2(r.center().x, r.center().y - 1.0),
                                Align2::CENTER_CENTER,
                                *label,
                                FontId::proportional(13.),
                                if active {
                                    text_strong()
                                } else if resp.hovered() {
                                    text_muted()
                                } else {
                                    meta_gray()
                                },
                            );
                            if active {
                                tp.rect_filled(
                                    egui::Rect::from_min_size(
                                        egui::pos2(r.left() + 10.0, tr.bottom() - 2.0),
                                        egui::vec2(r.width() - 20.0, 2.0),
                                    ),
                                    1.0,
                                    accent(),
                                );
                            }
                            if resp.clicked() && !active {
                                self.play_sfx(crate::sound::Sfx::Toggle);
                                tab = i as u8;
                            }
                            tx += tw + 6.0;
                        }
                        tp.line_segment(
                            [
                                egui::pos2(tr.left() + 26.0, tr.bottom() - 0.5),
                                egui::pos2(tr.right() - 26.0, tr.bottom() - 0.5),
                            ],
                            Stroke::new(1.0, border()),
                        );

                        // ---------- Body (scrollable)
                        let body_h = (screen.height() - 230.).clamp(200., 448.);
                        ui.allocate_ui_with_layout(
                            egui::vec2(w, body_h),
                            Layout::top_down(Align::Min),
                            |ui| {
                                ui.set_width(w);
                                ui.set_height(body_h);
                                ui.spacing_mut().item_spacing = egui::vec2(0.0, 0.0);
                                egui::ScrollArea::vertical()
                                    .id_salt(("star_settings_scroll", tab))
                                    .auto_shrink([false, false])
                                    .show(ui, |ui| {
                                        ui.spacing_mut().item_spacing = egui::vec2(0.0, 0.0);
                                        ui.horizontal(|ui| {
                                            ui.spacing_mut().item_spacing = egui::vec2(0.0, 0.0);
                                            ui.add_space(26.0);
                                            ui.vertical(|ui| {
                                                ui.spacing_mut().item_spacing = egui::vec2(0.0, 0.0);
                                                ui.set_width(w - 52.);
                                                ui.add_space(6.0);
                                                let rw = w - 52.;
                                                match tab {
                                                    1 => {
                                                        // ---------------- Sounds
                                                        let (_, ctrl, p) = star_setting_row(
                                                            ui, rw,
                                                            "Звуки",
                                                            "Общий переключатель звуков приложения.",
                                                            74.0,
                                                        );
                                                        if star_draw_switch(ui, &p, ctrl, "snd_master", np.sounds) {
                                                            np.sounds = !np.sounds;
                                                        }
                                                        let (_, ctrl, p) = star_setting_row(
                                                            ui, rw,
                                                            "Звуки интерфейса",
                                                            "Кнопки, панели, отправка и завершение ответа.",
                                                            74.0,
                                                        );
                                                        if star_draw_switch(ui, &p, ctrl, "snd_ui", np.sounds_ui) {
                                                            np.sounds_ui = !np.sounds_ui;
                                                        }
                                                        let (_, ctrl, p) = star_setting_row(
                                                            ui, rw,
                                                            "Звёздочка",
                                                            "Реакции на нажатие и перетаскивание.",
                                                            74.0,
                                                        );
                                                        if star_draw_switch(ui, &p, ctrl, "snd_pet", np.sounds_pet) {
                                                            np.sounds_pet = !np.sounds_pet;
                                                            test_sound = np.sounds_pet;
                                                        }
                                                        let (_, ctrl, p) = star_setting_row(
                                                            ui, rw,
                                                            "Громкость",
                                                            "Общая громкость звуков интерфейса и питомца.",
                                                            226.0,
                                                        );
                                                        let track_rect = egui::Rect::from_min_size(
                                                            egui::pos2(ctrl.left() + 2.0, ctrl.center().y - 2.5),
                                                            egui::vec2(172.0, 5.0),
                                                        );
                                                        let sresp = ui
                                                            .interact(
                                                                egui::Rect::from_min_size(ctrl.min, egui::vec2(178.0, 28.0)),
                                                                ui.id().with("snd_volume"),
                                                                Sense::click_and_drag(),
                                                            )
                                                            .on_hover_cursor(egui::CursorIcon::PointingHand);
                                                        volume_dragging = sresp.dragged();
                                                        volume_commit = sresp.drag_stopped() || sresp.clicked();
                                                        if sresp.has_focus() {
                                                            let delta = ui.input_mut(|i| {
                                                                if i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowLeft) { -5 }
                                                                else if i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowRight) { 5 }
                                                                else { 0 }
                                                            });
                                                            np.sounds_volume = (np.sounds_volume as i32 + delta).clamp(0, 100) as u8;
                                                            volume_commit |= delta != 0;
                                                        }
                                                        if sresp.clicked() || sresp.dragged() || sresp.drag_stopped() {
                                                            if let Some(pp) = ui.input(|i| i.pointer.interact_pos()) {
                                                                let f = ((pp.x - track_rect.left()) / track_rect.width()).clamp(0.0, 1.0);
                                                                np.sounds_volume = (f * 100.0).round() as u8;
                                                            }
                                                        }
                                                        p.rect_filled(track_rect, 2.5, track());
                                                        let fw = track_rect.width() * (np.sounds_volume as f32 / 100.0);
                                                        if fw > 0.5 {
                                                            p.rect_filled(
                                                                egui::Rect::from_min_size(track_rect.min, egui::vec2(fw, track_rect.height())),
                                                                2.5,
                                                                accent(),
                                                            );
                                                        }
                                                        let kx = track_rect.left() + fw;
                                                        p.circle_filled(egui::pos2(kx, track_rect.center().y), 7.0, accent());
                                                        p.text(
                                                            egui::pos2(ctrl.right(), ctrl.center().y),
                                                            Align2::RIGHT_CENTER,
                                                            format!("{}%", np.sounds_volume),
                                                            FontId::proportional(11.5),
                                                            text_muted(),
                                                        );
                                                        let (_, ctrl, p) = star_setting_row(
                                                            ui, rw,
                                                            "Набор звуков",
                                                            "При смене набора прозвучит короткий пример.",
                                                            214.0,
                                                        );
                                                        if star_draw_select(
                                                            ui, &p, ctrl, "snd_pack",
                                                            opt_label(STAR_SOUND_PACKS, &np.sounds_pack),
                                                        ) {
                                                            np.sounds_pack = cycle_opt(STAR_SOUND_PACKS, &np.sounds_pack);
                                                        }
                                                        let (_, ctrl, p) = star_setting_row(
                                                            ui, rw,
                                                            "Проверка",
                                                            "Проиграть короткий пример с текущим набором звуков и громкостью.",
                                                            178.0,
                                                        );
                                                        let brect = egui::Rect::from_min_size(
                                                            egui::pos2(ctrl.right() - 170.0, ctrl.center().y - 14.0),
                                                            egui::vec2(170.0, 28.0),
                                                        );
                                                        if star_draw_button(ui, brect, "snd_test", "Проиграть звук", false) {
                                                            test_sound = true;
                                                        }
                                                        let _ = &p;
                                                    }
                                                    2 => {
                                                        // ---------------- Motion
                                                        let (_, ctrl, p) = star_setting_row(
                                                            ui, rw,
                                                            "Плавные анимации",
                                                            "Мягкие переходы для панелей, карточек, диалогов, кнопок, вкладок и звёздочки.",
                                                            74.0,
                                                        );
                                                        if star_draw_switch(ui, &p, ctrl, "mo_enabled", np.motion) {
                                                            np.motion = !np.motion;
                                                        }
                                                        let (_, ctrl, p) = star_setting_row(
                                                            ui, rw,
                                                            "Характер анимации",
                                                            "«Деликатный» — быстрый и тихий, «Сбалансированный» — по умолчанию, «Игривый» — с лёгким подпрыгиванием.",
                                                            214.0,
                                                        );
                                                        if star_draw_select(
                                                            ui, &p, ctrl, "mo_style",
                                                            opt_label(STAR_MOTION_STYLES, &np.motion_style),
                                                        ) {
                                                            np.motion_style = cycle_opt(STAR_MOTION_STYLES, &np.motion_style);
                                                        }
                                                        let (_, ctrl, p) = star_setting_row(
                                                            ui, rw,
                                                            "Учитывать уменьшение движения",
                                                            "На Windows отключать эффекты, когда в системе выключена анимация.",
                                                            74.0,
                                                        );
                                                        if star_draw_switch(ui, &p, ctrl, "mo_respect", np.motion_respect) {
                                                            np.motion_respect = !np.motion_respect;
                                                        }
                                                    }
                                                    _ => {
                                                        // ---------------- Star pet
                                                        let (_, ctrl, _p) = star_setting_row(
                                                            ui, rw,
                                                            "Имя питомца",
                                                            "Оставьте поле пустым, чтобы вернуть имя по умолчанию.",
                                                            206.0,
                                                        );
                                                        let te = ui.put(
                                                            ctrl,
                                                            egui::TextEdit::singleline(&mut np.star_name)
                                                                .hint_text("Звёздочка")
                                                                .desired_width(206.0)
                                                                .font(FontId::proportional(12.5)),
                                                        );
                                                        if te.changed() {
                                                            let clean: String = np
                                                                .star_name
                                                                .chars()
                                                                .filter(|c| !c.is_control() && *c != '<' && *c != '>')
                                                                .collect();
                                                            np.star_name = clean
                                                                .split_whitespace()
                                                                .collect::<Vec<_>>()
                                                                .join(" ")
                                                                .chars()
                                                                .take(20)
                                                                .collect();
                                                        }
                                                        let (_, ctrl, p) = star_setting_row(
                                                            ui, rw,
                                                            "Показывать звёздочку",
                                                            "В узком чате звёздочка переходит в заголовок.",
                                                            74.0,
                                                        );
                                                        if star_draw_switch(ui, &p, ctrl, "pet_enabled", np.star) {
                                                            np.star = !np.star;
                                                        }
                                                        let (_, ctrl, p) = star_setting_row(ui, rw, "Пиксельный облик",
                                                            "Выключите, чтобы вернуть стеклянный кристалл.", 74.);
                                                        if star_draw_switch(ui, &p, ctrl, "pixel_pet", np.star_pixel) {
                                                            np.star_pixel = !np.star_pixel;
                                                        }
                                                        let (_, ctrl, p) = star_setting_row(
                                                            ui, rw,
                                                            "Размер",
                                                            "Насколько большой звёздочка выглядит на экране.",
                                                            214.0,
                                                        );
                                                        if star_draw_select(
                                                            ui, &p, ctrl, "pet_size",
                                                            opt_label(STAR_SIZES, &np.star_size),
                                                        ) {
                                                            np.star_size = cycle_opt(STAR_SIZES, &np.star_size);
                                                        }
                                                        let (_, ctrl, p) = star_setting_row(
                                                            ui, rw,
                                                            "Цвет",
                                                            "Последний кружок открывает выбор своего цвета.",
                                                            306.0,
                                                        );
                                                        let n_presets = STAR_COLORS.len();
                                                        for ci in 0..=n_presets {
                                                            let cc = egui::pos2(
                                                                ctrl.left() + 14.0 + ci as f32 * 33.0,
                                                                ctrl.center().y,
                                                            );
                                                            let cr = egui::Rect::from_center_size(cc, egui::vec2(28.0, 28.0));
                                                            let is_custom = ci == n_presets;
                                                            let (label, col, selected) = if is_custom {
                                                                (
                                                                    "Свой цвет".to_string(),
                                                                    hex_to_color32(&np.star_custom_color),
                                                                    np.star_color == "custom",
                                                                )
                                                            } else {
                                                                let (cid, label, _theme, glow) = STAR_COLORS[ci];
                                                                (
                                                                    label.to_string(),
                                                                    Color32::from_rgb(
                                                                        (glow >> 16) as u8,
                                                                        (glow >> 8) as u8,
                                                                        glow as u8,
                                                                    ),
                                                                    np.star_color == cid,
                                                                )
                                                            };
                                                            let cresp = ui
                                                                .interact(cr, ui.id().with(("pet_color", ci)), Sense::click())
                                                                .on_hover_cursor(egui::CursorIcon::PointingHand)
                                                                .on_hover_text(label);
                                                            if is_custom {
                                                                for k in 0..28 {
                                                                    let a0 = k as f32 / 28.0 * std::f32::consts::TAU;
                                                                    let a1 = (k as f32 + 1.2) / 28.0 * std::f32::consts::TAU;
                                                                    let (gr, gg, gb) = hsv_to_rgb(k as f32 / 28.0, 0.72, 0.95);
                                                                    p.line_segment(
                                                                        [
                                                                            cc + egui::vec2(a0.cos() * 11.0, a0.sin() * 11.0),
                                                                            cc + egui::vec2(a1.cos() * 11.0, a1.sin() * 11.0),
                                                                        ],
                                                                        Stroke::new(
                                                                            2.6,
                                                                            Color32::from_rgb(
                                                                                (gr * 255.0) as u8,
                                                                                (gg * 255.0) as u8,
                                                                                (gb * 255.0) as u8,
                                                                            ),
                                                                        ),
                                                                    );
                                                                }
                                                                p.circle_filled(cc, 7.6, col);
                                                                p.circle_stroke(
                                                                    cc,
                                                                    7.6,
                                                                    Stroke::new(1.0, alpha(Color32::BLACK, 40)),
                                                                );
                                                            } else {
                                                                p.circle_filled(cc, 10.0, col);
                                                            }
                                                            let ring_r = if is_custom { 14.2 } else { 13.0 };
                                                            if selected {
                                                                p.circle_stroke(cc, ring_r, Stroke::new(1.8, col));
                                                            } else if cresp.hovered() {
                                                                p.circle_stroke(cc, ring_r, Stroke::new(1.2, border_strong()));
                                                            }
                                                            if cresp.clicked() {
                                                                pick_color = Some(ci);
                                                            }
                                                        }
                                                        if np.star_color == "custom" {
                                                            let (ed_rect, _) = ui.allocate_exact_size(
                                                                egui::vec2(rw, 170.0),
                                                                Sense::hover(),
                                                            );
                                                            let ep = ui.painter().clone();
                                                            let card_r = egui::Rect::from_min_size(
                                                                egui::pos2(ed_rect.left() + 4.0, ed_rect.top() + 2.0),
                                                                egui::vec2(rw - 8.0, 162.0),
                                                            );
                                                            ep.rect_filled(card_r, 12.0, card());
                                                            ep.rect_stroke(
                                                                card_r,
                                                                12.0,
                                                                Stroke::new(1.0, border()),
                                                                egui::StrokeKind::Inside,
                                                            );
                                                            // ---- HEX field
                                                            let hex_rect = egui::Rect::from_min_size(
                                                                egui::pos2(card_r.left() + 16.0, card_r.top() + 14.0),
                                                                egui::vec2(108.0, 30.0),
                                                            );
                                                            ep.rect_filled(hex_rect, 8.0, bg());
                                                            ep.rect_stroke(
                                                                hex_rect,
                                                                8.0,
                                                                Stroke::new(1.0, border()),
                                                                egui::StrokeKind::Inside,
                                                            );
                                                            ep.text(
                                                                egui::pos2(hex_rect.left() + 11.0, hex_rect.center().y),
                                                                Align2::LEFT_CENTER,
                                                                "#",
                                                                FontId::proportional(12.0),
                                                                text_faint(),
                                                            );
                                                            let mut hex_field = hex_input
                                                                .trim()
                                                                .trim_start_matches('#')
                                                                .to_string();
                                                            let te_rect = egui::Rect::from_min_max(
                                                                egui::pos2(hex_rect.left() + 21.0, hex_rect.top() + 3.0),
                                                                egui::pos2(hex_rect.right() - 6.0, hex_rect.bottom() - 3.0),
                                                            );
                                                            let te = ui.put(
                                                                te_rect,
                                                                egui::TextEdit::singleline(&mut hex_field)
                                                                    .frame(egui::Frame::NONE)
                                                                    .desired_width(te_rect.width())
                                                                    .font(FontId::proportional(12.5))
                                                                    .char_limit(7),
                                                            );
                                                            if te.changed() {
                                                                let cleaned: String = hex_field
                                                                    .chars()
                                                                    .filter(|c| c.is_ascii_hexdigit() || *c == '#')
                                                                    .take(7)
                                                                    .collect();
                                                                hex_input = format!("#{}", cleaned.trim_start_matches('#'));
                                                                if let Some(norm) = normalize_hex_color(&cleaned) {
                                                                    np.star_custom_color = norm.clone();
                                                                    hsv_state = hsv_from_hex(&norm);
                                                                }
                                                            }
                                                            // ---- Preview + quick palette
                                                            let cur_col = hex_to_color32(&np.star_custom_color);
                                                            let pal_c = egui::pos2(card_r.left() + 146.0, card_r.top() + 29.0);
                                                            ep.circle_filled(pal_c, 10.0, cur_col);
                                                            ep.circle_stroke(pal_c, 11.5, Stroke::new(1.0, border_strong()));
                                                            let mut sw_x = card_r.left() + 172.0;
                                                            for (k, hx) in STAR_CUSTOM_PALETTE.iter().enumerate() {
                                                                let sc = egui::pos2(sw_x, card_r.top() + 29.0);
                                                                let sr = egui::Rect::from_center_size(sc, egui::vec2(22.0, 22.0));
                                                                let sresp = ui
                                                                    .interact(sr, ui.id().with(("custom_swatch", k)), Sense::click())
                                                                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                                                                    .on_hover_text(*hx);
                                                                let col = hex_to_color32(hx);
                                                                ep.circle_filled(sc, 8.0, col);
                                                                let cur = np.star_custom_color.eq_ignore_ascii_case(hx);
                                                                if cur {
                                                                    ep.circle_stroke(sc, 11.0, Stroke::new(1.6, mix(col, Color32::WHITE, 0.4)));
                                                                } else if sresp.hovered() {
                                                                    ep.circle_stroke(sc, 11.0, Stroke::new(1.2, border_strong()));
                                                                }
                                                                if sresp.clicked() {
                                                                    hsv_state = hsv_from_hex(hx);
                                                                    np.star_custom_color = hx.to_string();
                                                                    hex_input = hx.to_string();
                                                                }
                                                                sw_x += 30.0;
                                                            }
                                                            // ---- HSV sliders
                                                            let h_now = hsv_state.0;
                                                            let s_now = hsv_state.1;
                                                            let v_now = hsv_state.2;
                                                            let row_y0 = card_r.top() + 58.0;
                                                            let mut dirty = false;
                                                            let srect = |i: usize| {
                                                                egui::Rect::from_min_size(
                                                                    egui::pos2(card_r.left() + 16.0, row_y0 + i as f32 * 31.0),
                                                                    egui::vec2(card_r.width() - 32.0, 28.0),
                                                                )
                                                            };
                                                            let hue_label = format!("{:.0}°", h_now);
                                                            let hue_grad = |t: f32| {
                                                                let (r, g, b) = hsv_to_rgb(t, s_now.max(0.6), 1.0);
                                                                Color32::from_rgb((r * 255.0) as u8, (g * 255.0) as u8, (b * 255.0) as u8)
                                                            };
                                                            if let Some(f) = star_color_slider(
                                                                ui, &ep, srect(0), "custom_hue", "Тон",
                                                                (h_now / 360.0).clamp(0.0, 1.0), &hue_label, &hue_grad,
                                                            ) {
                                                                hsv_state.0 = (f * 360.0).min(359.9);
                                                                dirty = true;
                                                            }
                                                            let sat_label = format!("{:.0}%", s_now * 100.0);
                                                            let hue_f = h_now / 360.0;
                                                            let sat_grad = move |t: f32| {
                                                                let (r, g, b) = hsv_to_rgb(hue_f, t, v_now.max(0.18));
                                                                Color32::from_rgb((r * 255.0) as u8, (g * 255.0) as u8, (b * 255.0) as u8)
                                                            };
                                                            if let Some(f) = star_color_slider(
                                                                ui, &ep, srect(1), "custom_sat", "Насыщенность",
                                                                s_now, &sat_label, &sat_grad,
                                                            ) {
                                                                hsv_state.1 = f;
                                                                dirty = true;
                                                            }
                                                            let val_label = format!("{:.0}%", v_now * 100.0);
                                                            let hue_f2 = h_now / 360.0;
                                                            let sat_now = s_now;
                                                            let val_grad = move |t: f32| {
                                                                let (r, g, b) = hsv_to_rgb(hue_f2, sat_now, t.max(0.05));
                                                                Color32::from_rgb((r * 255.0) as u8, (g * 255.0) as u8, (b * 255.0) as u8)
                                                            };
                                                            if let Some(f) = star_color_slider(
                                                                ui, &ep, srect(2), "custom_val", "Яркость",
                                                                v_now, &val_label, &val_grad,
                                                            ) {
                                                                hsv_state.2 = f;
                                                                dirty = true;
                                                            }
                                                            if dirty {
                                                                let hex = hex_from_hsv(hsv_state.0, hsv_state.1, hsv_state.2);
                                                                if hex != np.star_custom_color {
                                                                    np.star_custom_color = hex.clone();
                                                                    hex_input = hex;
                                                                }
                                                            }
                                                            // `ui.put` above laid the HEX field out in its own
                                                            // scope, which moved the parent cursor back up to
                                                            // the input; restore it below the whole editor card
                                                            // so the next settings row starts underneath.
                                                            ui.advance_cursor_after_rect(ed_rect);
                                                        }
                                                        let (_, ctrl, p) = star_setting_row(
                                                            ui, rw,
                                                            "Характер",
                                                            "«Игривый» — болтливый, «Спокойный» — реагирует реже, «Драматичный» — ярче выражает эмоции, «Грубиян» и «Цундере» — свои наборы реплик.",
                                                            214.0,
                                                        );
                                                        if star_draw_select(
                                                            ui, &p, ctrl, "pet_personality",
                                                            opt_label(STAR_PERSONALITIES, &np.star_personality),
                                                        ) {
                                                            np.star_personality = cycle_opt(STAR_PERSONALITIES, &np.star_personality);
                                                        }
                                                        let (_, ctrl, p) = star_setting_row(
                                                            ui, rw,
                                                            "Насколько много говорит",
                                                            "В обычном режиме отвечает на нажатия. В болтливом также комментирует события чата.",
                                                            214.0,
                                                        );
                                                        if star_draw_select(
                                                            ui, &p, ctrl, "pet_chattiness",
                                                            opt_label(STAR_CHATTINESS, &np.star_chattiness),
                                                        ) {
                                                            np.star_chattiness = cycle_opt(STAR_CHATTINESS, &np.star_chattiness);
                                                        }
                                                        let (_, ctrl, p) = star_setting_row(
                                                            ui, rw,
                                                            "Как часто гуляет",
                                                            "Как часто звёздочка сама перелетает в другой угол. «Выкл» оставляет её на месте.",
                                                            214.0,
                                                        );
                                                        if star_draw_select(
                                                            ui, &p, ctrl, "pet_wander",
                                                            opt_label(STAR_WANDER_RATES, &np.star_wander),
                                                        ) {
                                                            np.star_wander = cycle_opt(STAR_WANDER_RATES, &np.star_wander);
                                                        }
                                                        let (_, ctrl, p) = star_setting_row(
                                                            ui, rw,
                                                            "Комментировать происходящее",
                                                            "Звёздочка показывает короткие реплики в облачках. Она не использует голос и озвучку.",
                                                            74.0,
                                                        );
                                                        if star_draw_switch(ui, &p, ctrl, "pet_comments", np.star_comments) {
                                                            np.star_comments = !np.star_comments;
                                                        }
                                                        let (_, ctrl, p) = star_setting_row(
                                                            ui, rw,
                                                            "Реагировать на события",
                                                            "Смена темы, панели, переключения и другие события. Выключи, чтобы звёздочка оставалась спокойной.",
                                                            74.0,
                                                        );
                                                        if star_draw_switch(ui, &p, ctrl, "pet_events", np.star_events) {
                                                            np.star_events = !np.star_events;
                                                        }
                                                        let (_, ctrl, p) = star_setting_row(
                                                            ui, rw,
                                                            "Глаза следят за мышью",
                                                            "Звёздочка провожает курсор по всему DR1XXCode.",
                                                            74.0,
                                                        );
                                                        if star_draw_switch(ui, &p, ctrl, "pet_eyes", np.star_eyes) {
                                                            np.star_eyes = !np.star_eyes;
                                                        }
                                                        let (_, ctrl, p) = star_setting_row(
                                                            ui, rw,
                                                            "Свечение настроения",
                                                            "Настроения меняют яркость и пульсацию ауры в цвете самой звезды. Цвет звезды никогда не меняется.",
                                                            74.0,
                                                        );
                                                        if star_draw_switch(ui, &p, ctrl, "pet_mood", np.star_mood_glow) {
                                                            np.star_mood_glow = !np.star_mood_glow;
                                                        }

                                                    }
                                                }
                                                ui.add_space(16.0);
                                            });
                                        });
                                    });
                            },
                        );

                        // ---------- Footer
                        let (fr, _) = ui.allocate_exact_size(egui::vec2(w, 64.0), Sense::hover());
                        let fp = ui.painter().clone();
                        fp.line_segment(
                            [
                                egui::pos2(fr.left() + 1.0, fr.top() + 0.5),
                                egui::pos2(fr.right() - 1.0, fr.top() + 0.5),
                            ],
                            Stroke::new(1.0, border()),
                        );
                        let reset_rect = egui::Rect::from_min_size(
                            egui::pos2(fr.left() + 26.0, fr.center().y - 17.0),
                            egui::vec2(154.0, 34.0),
                        );
                        if star_draw_button(ui, reset_rect, "star_reset_all", "Сбросить настройки", false) {
                            reset = true;
                        }
                        fp.text(
                            egui::pos2(fr.left() + 196.0, fr.center().y),
                            Align2::LEFT_CENTER,
                            "Изменения сохраняются автоматически",
                            FontId::proportional(11.5),
                            text_faint(),
                        );
                        let done_rect = egui::Rect::from_min_size(
                            egui::pos2(fr.right() - 26.0 - 104.0, fr.center().y - 17.0),
                            egui::vec2(104.0, 34.0),
                        );
                        if star_draw_button(ui, done_rect, "star_done", "Готово", true) {
                            close = true;
                        }
                    });
            });

        self.star_tab = tab;
        if reset {
            let keep_vol = self.prefs.sounds_volume;
            let keep_theme = self.prefs.theme.clone();
            let keep_x = self.prefs.star_x;
            let keep_y = self.prefs.star_y;
            let mut d = AppPrefs::default();
            d.star_seasonal = self.prefs.star_seasonal;
            d.winter_always = self.prefs.winter_always;
            d.winter_lights = self.prefs.winter_lights;
            d.star_hat_auto = self.prefs.star_hat_auto;
            d.star_snow_pile = self.prefs.star_snow_pile;
            d.sounds_volume = keep_vol;
            d.theme = keep_theme;
            d.star_x = keep_x;
            d.star_y = keep_y;
            self.prefs = d;
            crate::sound::configure(
                &self.prefs.sounds_pack,
                self.prefs.sounds,
                self.prefs.sounds_volume,
            );
            save_prefs(&self.prefs);
            self.star_hex_input.clear();
            self.star_custom_hsv = None;
            self.pet_say("С чистого листа! Настройки сброшены.".to_string());
            self.play_pet_sound();
            self.show_toast("Настройки звёздочки сброшены".to_string());
        } else {
            if let Some(ci) = pick_color {
                if ci == STAR_COLORS.len() {
                    if self.prefs.star_color != "custom" {
                        np.star_color = "custom".to_string();
                        let toast = format!("Цвет звёздочки: свой · {}", np.star_custom_color.to_uppercase());
                        self.show_toast(toast);
                    }
                } else if let Some((cid, label, theme, _)) = STAR_COLORS.get(ci) {
                    if *cid != self.prefs.star_color {
                        np.star_color = cid.to_string();
                        let theme_label = themes()
                            .iter()
                            .find(|th| th.id == *theme)
                            .map(|th| th.label)
                            .unwrap_or(theme);
                        let toast = if theme.is_empty() {
                            format!("Цвет звёздочки: {label}")
                        } else {
                            format!("Цвет звёздочки: {label} · подходящая тема — {theme_label}")
                        };
                        self.show_toast(toast);
                    }
                }
            }
            let pack_changed = np.sounds_pack != self.prefs.sounds_pack;
            if np != self.prefs || volume_commit {
                let color_changed = np.star_color != self.prefs.star_color
                    || np.star_custom_color != self.prefs.star_custom_color;
                let sound_changed = pack_changed || np.sounds != self.prefs.sounds || volume_commit;
                self.prefs = np;
                if !volume_dragging || volume_commit {
                    save_prefs(&self.prefs);
                    if sound_changed {
                        crate::sound::configure(
                            &self.prefs.sounds_pack,
                            self.prefs.sounds,
                            self.prefs.sounds_volume,
                        );
                    }
                    if !color_changed && !pack_changed && !test_sound {
                        self.play_ui_sound();
                    }
                }
            }
            if self.prefs.star_color == "custom" {
                self.star_hex_input = hex_input.clone();
                self.star_custom_hsv = Some(hsv_state);
            }
            if test_sound || pack_changed {
                if self.prefs.sounds && self.prefs.sounds_volume > 0 {
                    crate::sound::play(
                        &self.prefs.sounds_pack,
                        crate::sound::Sfx::Preview,
                        self.prefs.sounds_volume,
                    );
                } else if test_sound {
                    self.show_toast("Включите звук и увеличьте громкость".into());
                }
            }
        }
        if close || ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.star_pop = false;
            self.play_sfx(crate::sound::Sfx::Close);
            if self.prefs.star && self.prefs.star_events {
                self.pet_react("close", true, 0.7, None);
            }
        }
    }

    #[allow(dead_code)]
    fn render_star_popover(&mut self, ctx: &egui::Context) {
        if popover_backdrop(ctx, "drx_star_backdrop") {
            self.star_pop = false;
            return;
        }
        let w = 332.0_f32;
        let h = 376.0_f32;
        let mut toggle: Option<usize> = None;
        let mut pick_color: Option<usize> = None;
        let mut open_chat = false;
        let mut reset = false;
        let t = ctx.input(|i| i.time) as f32;
        let phase = if self.motion_enabled() { t * 1.5 } else { 0.0 };
        let prefs = self.prefs.clone();
        let star_tint = star_color_tint(&prefs.star_color);
        egui::Area::new(egui::Id::new("drx_star_pop"))
            .order(egui::Order::Foreground)
            .anchor(Align2::LEFT_BOTTOM, [106.0, -58.0])
            .show(ctx, |ui| {
                egui::Frame::NONE
                    .fill(card())
                    .stroke(Stroke::new(1.0, border()))
                    .corner_radius(14)
                    .shadow(popover_shadow())
                    .inner_margin(egui::Margin::same(0))
                    .show(ui, |ui| {
                        let (rect, _) = ui.allocate_exact_size(egui::vec2(w, h), Sense::hover());
                        let o = rect.min;
                        let p = ui.painter().clone();
                        // Header with the companion star.
                        let mc = egui::pos2(o.x + 44.0, o.y + 42.0);
                        if prefs.star {
                            paint_star_mascot(&p, mc, 18.0, phase, star_tint, true, true);
                        } else {
                            paint_star_mascot(&p, mc, 18.0, 0.0, text_faint(), false, false);
                        }
                        p.text(
                            egui::pos2(o.x + 78.0, o.y + 22.0),
                            Align2::LEFT_TOP,
                            "Звёздочка",
                            font_semibold(15.0),
                            text_strong(),
                        );
                        p.text(
                            egui::pos2(o.x + 78.0, o.y + 44.0),
                            Align2::LEFT_TOP,
                            if prefs.star {
                                "Рядом с вами и тихонько мерцает"
                            } else {
                                "Спряталась — включите, чтобы вернуть"
                            },
                            FontId::proportional(11.0),
                            meta_gray(),
                        );
                        let rows: [(&str, &str, bool); 3] = [
                            ("Звёздочка", "Показывать компаньона на главном экране", prefs.star),
                            ("Звуки", "Тихий сигнал при действиях", prefs.sounds),
                            ("Анимация", "Плавное мерцание и покачивание", prefs.motion),
                        ];
                        let ry0 = o.y + 82.0;
                        for (i, (title, desc, on)) in rows.iter().enumerate() {
                            let rr = egui::Rect::from_min_size(
                                egui::pos2(o.x + 12.0, ry0 + i as f32 * 50.0),
                                egui::vec2(w - 24.0, 46.0),
                            );
                            let resp = ui
                                .interact(rr, ui.id().with(("star_row", i)), Sense::click())
                                .on_hover_cursor(egui::CursorIcon::PointingHand);
                            if resp.hovered() {
                                p.rect_filled(rr, 10.0, hover_overlay());
                            }
                            p.text(
                                egui::pos2(rr.left() + 12.0, rr.top() + 8.0),
                                Align2::LEFT_TOP,
                                *title,
                                font_semibold(12.5),
                                text_strong(),
                            );
                            p.text(
                                egui::pos2(rr.left() + 12.0, rr.top() + 25.0),
                                Align2::LEFT_TOP,
                                *desc,
                                FontId::proportional(10.8),
                                text_muted(),
                            );
                            let sw = egui::Rect::from_min_size(
                                egui::pos2(rr.right() - 12.0 - 40.0, rr.center().y - 11.0),
                                egui::vec2(40.0, 22.0),
                            );
                            p.rect_filled(sw, 11.0, if *on { accent() } else { track() });
                            p.rect_stroke(
                                sw,
                                11.0,
                                Stroke::new(1.0, if *on { accent() } else { border() }),
                                egui::StrokeKind::Inside,
                            );
                            let kx = if *on { sw.right() - 11.0 } else { sw.left() + 11.0 };
                            p.circle_filled(
                                egui::pos2(kx, sw.center().y),
                                8.0,
                                if *on { on_accent() } else { text_faint() },
                            );
                            if resp.clicked() {
                                toggle = Some(i);
                            }
                        }
                        // Crystal color picker (Sapphire, Ruby, Diamond, ...).
                        let cur = star_color_entry(&prefs.star_color);
                        p.text(
                            egui::pos2(o.x + 20.0, ry0 + 156.0),
                            Align2::LEFT_CENTER,
                            "Цвет звёздочки",
                            font_semibold(10.5),
                            text_muted(),
                        );
                        p.text(
                            egui::pos2(o.x + w - 20.0, ry0 + 156.0),
                            Align2::RIGHT_CENTER,
                            cur.1,
                            FontId::proportional(10.5),
                            star_tint,
                        );
                        for (ci, (cid, _label, _theme, glow)) in STAR_COLORS.iter().enumerate() {
                            let cc = egui::pos2(o.x + 32.0 + ci as f32 * 36.0, ry0 + 184.0);
                            let cr = egui::Rect::from_center_size(cc, egui::vec2(26.0, 26.0));
                            let cresp = ui
                                .interact(cr, ui.id().with(("star_color", ci)), Sense::click())
                                .on_hover_cursor(egui::CursorIcon::PointingHand);
                            let col = Color32::from_rgb(
                                (*glow >> 16) as u8,
                                (*glow >> 8) as u8,
                                *glow as u8,
                            );
                            p.circle_filled(cc, 10.0, col);
                            if *cid == prefs.star_color {
                                p.circle_stroke(cc, 13.0, Stroke::new(1.8, col));
                            } else if cresp.hovered() {
                                p.circle_stroke(cc, 13.0, Stroke::new(1.2, border_strong()));
                            }
                            if cresp.clicked() {
                                pick_color = Some(ci);
                            }
                        }
                        let dy = ry0 + 150.0 + 54.0;
                        p.line_segment(
                            [
                                egui::pos2(o.x + 18.0, dy),
                                egui::pos2(o.x + w - 18.0, dy),
                            ],
                            Stroke::new(1.0, border()),
                        );
                        let lr = egui::Rect::from_min_size(
                            egui::pos2(o.x + 14.0, dy + 8.0),
                            egui::vec2(190.0, 28.0),
                        );
                        let lresp = ui
                            .interact(lr, ui.id().with("star_open_chat"), Sense::click())
                            .on_hover_cursor(egui::CursorIcon::PointingHand);
                        p.text(
                            egui::pos2(lr.left() + 6.0, lr.center().y),
                            Align2::LEFT_CENTER,
                            "Открыть чат со звёздочкой",
                            font_semibold(11.5),
                            if lresp.hovered() { accent_hover() } else { accent() },
                        );
                        if lresp.clicked() {
                            open_chat = true;
                        }
                        let rr2 = egui::Rect::from_min_size(
                            egui::pos2(o.x + w - 14.0 - 74.0, dy + 8.0),
                            egui::vec2(74.0, 28.0),
                        );
                        let rresp = ui
                            .interact(rr2, ui.id().with("star_reset"), Sense::click())
                            .on_hover_cursor(egui::CursorIcon::PointingHand);
                        p.text(
                            egui::pos2(rr2.right() - 6.0, rr2.center().y),
                            Align2::RIGHT_CENTER,
                            "Сбросить",
                            FontId::proportional(11.0),
                            if rresp.hovered() { text_strong() } else { text_faint() },
                        );
                        if rresp.clicked() {
                            reset = true;
                        }
                        p.text(
                            egui::pos2(o.x + 20.0, o.y + h - 22.0),
                            Align2::LEFT_CENTER,
                            format!(
                                "Настройки: {}\\appearance.json",
                                data_dir_display()
                            ),
                            FontId::proportional(9.8),
                            text_faint(),
                        );
                    });
            });
        if let Some(i) = toggle {
            match i {
                0 => self.prefs.star = !self.prefs.star,
                1 => {
                    self.prefs.sounds = !self.prefs.sounds;
                    crate::sound::configure(&self.prefs.sounds_pack,self.prefs.sounds,self.prefs.sounds_volume);
                }
                _ => self.prefs.motion = !self.prefs.motion,
            }
            save_prefs(&self.prefs);
            if self.prefs.sounds {
                self.play_sfx(crate::sound::Sfx::Star);
            }
        }
        if let Some(ci) = pick_color {
            if let Some((cid, label, theme, _)) = STAR_COLORS.get(ci) {
                if *cid != self.prefs.star_color {
                    self.prefs.star_color = cid.to_string();
                    save_prefs(&self.prefs);
                    if self.prefs.sounds {
                        self.play_sfx(crate::sound::Sfx::Star);
                    }
                    let toast = if theme.is_empty() {
                        format!("Цвет звёздочки: {label}")
                    } else {
                        let theme_label = themes()
                            .iter()
                            .find(|th| th.id == *theme)
                            .map(|th| th.label)
                            .unwrap_or(theme);
                        format!("Цвет звёздочки: {label} · подходящая тема — {theme_label}")
                    };
                    self.show_toast(toast.to_string());
                }
            }
        }
        if reset {
            self.prefs.star = true;
            self.prefs.sounds = true;
            crate::sound::configure(&self.prefs.sounds_pack, true, self.prefs.sounds_volume);
            self.prefs.motion = true;
            self.prefs.star_color = "sapphire".to_string();
            save_prefs(&self.prefs);
            self.show_toast("Звёздочка: настройки сброшены".to_string());
            if self.prefs.sounds {
                self.play_sfx(crate::sound::Sfx::Star);
            }
        }
        if open_chat {
            self.star_pop = false;
            self.star_chat_open = true;
            if self.star_chat_msgs.is_empty() {
                self.star_chat_msgs
                    .push((false, star_greeting().to_string()));
            }
            if self.prefs.sounds {
                self.play_sfx(crate::sound::Sfx::Star);
            }
        }
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.star_pop = false;
        }
    }
    fn star_chat_send(&mut self, text: String) {
        let t = text.trim().to_string();
        if t.is_empty() {
            return;
        }
        self.star_chat_msgs.push((true, t.clone()));
        let reply = star_answer(&t, &mut self.star_reply_idx);
        self.star_chat_msgs.push((false, reply));
        self.star_chat_input.clear();
        if self.prefs.sounds {
            self.play_sfx(crate::sound::Sfx::Star);
        }
    }

    fn render_star_chat(&mut self, ctx: &egui::Context) {
        let mut send_text: Option<String> = None;
        let mut close = false;
        let t = ctx.input(|i| i.time) as f32;
        let phase = if self.motion_enabled() { t * 1.6 * self.motion_factor() } else { 0.0 };
        let motion = self.motion_enabled();
        let e = ease_out_cubic(self.star_chat_anim);
        let star_color_id = self.prefs.star_color.clone();
        let star_handle = self.star_texture(&star_color_id).cloned();
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            close = true;
        }
        egui::Area::new(egui::Id::new("drx_star_chat"))
            .order(egui::Order::Foreground)
            .anchor(Align2::RIGHT_BOTTOM, [-16.0, -60.0 - (1.0 - e) * 10.0])
            .show(ctx, |ui| {
                ui.set_opacity(e);
                egui::Frame::NONE
                    .fill(bg())
                    .stroke(Stroke::new(1.0, border()))
                    .corner_radius(16)
                    .shadow(popover_shadow())
                    .inner_margin(egui::Margin::same(0))
                    .show(ui, |ui| {
                        ui.set_width(348.0);
                        ui.spacing_mut().item_spacing = egui::vec2(0.0, 0.0);

                        // ---- Header
                        let (hr, _) = ui.allocate_exact_size(egui::vec2(348.0, 56.0), Sense::hover());
                        let p = ui.painter().clone();
                        let hr_c = egui::pos2(hr.left() + 30.0, hr.center().y);
                        if self.prefs.star_pixel {
                            orbit::companion(&p, hr_c, 32., star_color_tint_c(&star_color_id, &self.prefs.star_custom_color), egui::Vec2::ZERO, false, 0.);
                        } else if let Some(tex) = &star_handle {
                            let bob = if phase == 0.0 { 0.0 } else { (phase * 1.4).cos() * 1.2 };
                            let pr = egui::Rect::from_center_size(
                                hr_c + egui::vec2(0.0, bob),
                                egui::vec2(36.0, 36.0),
                            );
                            p.image(
                                tex.id(),
                                pr,
                                egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                                Color32::WHITE,
                            );
                        }
                        if winter::active() && self.prefs.star_hat_auto {
                            winter::hat(&p, hr_c, if self.prefs.star_pixel {32.} else {36.}, 0.);
                        }
                        p.text(
                            egui::pos2(hr.left() + 52.0, hr.top() + 12.0),
                            Align2::LEFT_TOP,
                            "Чат со звёздочкой",
                            font_semibold(13.5),
                            text_strong(),
                        );
                        p.text(
                            egui::pos2(hr.left() + 52.0, hr.top() + 32.0),
                            Align2::LEFT_TOP,
                            "локальный компаньон · отвечает без сети",
                            FontId::proportional(10.2),
                            meta_gray(),
                        );
                        let x_rect = egui::Rect::from_min_size(
                            egui::pos2(hr.right() - 40.0, hr.top() + 12.0),
                            egui::vec2(28.0, 28.0),
                        );
                        let xr = ui.interact(x_rect, ui.id().with("star_chat_close"), Sense::click());
                        if xr.hovered() {
                            p.rect_filled(x_rect, 7.0, hover_overlay());
                        }
                        paint_icon(
                            &p,
                            x_rect.center(),
                            Icon::Close,
                            if xr.hovered() { text_strong() } else { text_muted() },
                        );
                        if xr.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                            close = true;
                        }
                        p.line_segment(
                            [
                                egui::pos2(hr.left(), hr.bottom() - 0.5),
                                egui::pos2(hr.right(), hr.bottom() - 0.5),
                            ],
                            Stroke::new(1.0, border()),
                        );

                        // ---- Messages
                        egui::ScrollArea::vertical()
                            .id_salt("drx_star_chat_scroll")
                            .max_height(286.0)
                            .auto_shrink([false, true])
                            .stick_to_bottom(true)
                            .show(ui, |ui| {
                                ui.spacing_mut().item_spacing = egui::vec2(0.0, 8.0);
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 0.0;
                                    ui.add_space(14.0);
                                    ui.vertical(|ui| {
                                        ui.set_width(320.0);
                                        ui.spacing_mut().item_spacing = egui::vec2(0.0, 8.0);
                                        ui.add_space(12.0);
                                        for (from_user, text) in &self.star_chat_msgs {
                                            if *from_user {
                                                ui.with_layout(Layout::right_to_left(Align::TOP), |ui| {
                                                    egui::Frame::NONE
                                                        .fill(mix(card(), accent(), 0.18))
                                                        .stroke(Stroke::new(
                                                            1.0,
                                                            mix(border(), accent(), 0.4),
                                                        ))
                                                        .corner_radius(12)
                                                        .inner_margin(egui::Margin::symmetric(11, 7))
                                                        .show(ui, |ui| {
                                                            ui.set_max_width(226.0);
                                                            ui.add(
                                                                egui::Label::new(
                                                                    RichText::new(text)
                                                                        .size(12.3)
                                                                        .color(text_strong()),
                                                                )
                                                                .wrap(),
                                                            );
                                                        });
                                                });
                                            } else {
                                                ui.with_layout(Layout::left_to_right(Align::TOP), |ui| {
                                                    let (br, _) = ui.allocate_exact_size(
                                                        egui::vec2(22.0, 20.0),
                                                        Sense::hover(),
                                                    );
                                                    if self.prefs.star_pixel {
                                                        orbit::companion(ui.painter(), br.center(), 20., star_color_tint_c(&star_color_id, &self.prefs.star_custom_color), egui::Vec2::ZERO, false, 0.);
                                                    } else if let Some(tex) = &star_handle {
                                                        let pr = egui::Rect::from_center_size(
                                                            br.center(),
                                                            egui::vec2(19.0, 19.0),
                                                        );
                                                        ui.painter().image(
                                                            tex.id(),
                                                            pr,
                                                            egui::Rect::from_min_max(
                                                                egui::pos2(0.0, 0.0),
                                                                egui::pos2(1.0, 1.0),
                                                            ),
                                                            Color32::WHITE,
                                                        );
                                                    }
                                                    egui::Frame::NONE
                                                        .fill(card())
                                                        .stroke(Stroke::new(1.0, border()))
                                                        .corner_radius(12)
                                                        .inner_margin(egui::Margin::symmetric(11, 7))
                                                        .show(ui, |ui| {
                                                            ui.set_max_width(228.0);
                                                            ui.add(
                                                                egui::Label::new(
                                                                    RichText::new(text)
                                                                        .size(12.3)
                                                                        .color(text_muted()),
                                                                )
                                                                .wrap(),
                                                            );
                                                        });
                                                });
                                            }
                                        }
                                        ui.add_space(6.0);
                                    });
                                });
                            });

                        // ---- Quick suggestion chips
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;
                            ui.add_space(12.0);
                            for q in ["Что умеешь?", "Сменить тему", "Обновления?"] {
                                if chip_button(ui, q) {
                                    send_text = Some(q.to_string());
                                }
                            }
                        });
                        ui.add_space(8.0);

                        // ---- Input row
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 8.0;
                            ui.add_space(12.0);
                            let mut enter = false;
                            egui::Frame::NONE
                                .fill(code_bg())
                                .stroke(Stroke::new(1.0, border()))
                                .corner_radius(12)
                                .inner_margin(egui::Margin::symmetric(10, 8))
                                .show(ui, |ui| {
                                    ui.set_width(252.0);
                                    let te = ui.add(
                                        egui::TextEdit::singleline(&mut self.star_chat_input)
                                            .frame(egui::Frame::NONE)
                                            .hint_text("Напишите звёздочке…")
                                            .desired_width(252.0)
                                            .font(FontId::proportional(12.5)),
                                    );
                                    if te.lost_focus()
                                        && ui.input(|i| i.key_pressed(egui::Key::Enter))
                                    {
                                        enter = true;
                                    }
                                });
                            if enter {
                                send_text = Some(self.star_chat_input.clone());
                            }
                            let (sr, sresp) = ui.allocate_exact_size(
                                egui::vec2(34.0, 34.0),
                                Sense::click(),
                            );
                            let sresp = sresp.on_hover_cursor(egui::CursorIcon::PointingHand);
                            let sp = ui.painter();
                            sp.circle_filled(
                                sr.center(),
                                17.0,
                                if sresp.hovered() { accent_hover() } else { accent() },
                            );
                            paint_icon(sp, sr.center(), Icon::ArrowUp, on_accent());
                            if sresp.clicked() {
                                send_text = Some(self.star_chat_input.clone());
                            }
                        });
                        ui.add_space(12.0);
                    });
            });
        if let Some(t) = send_text {
            self.star_chat_send(t);
        }
        if close {
            self.star_chat_open = false;
            self.play_sfx(crate::sound::Sfx::Close);
        }
        let _ = motion;
    }

    // -----------------------------------------------------------------------
    // LUMINA command palette (Ctrl+K / Ctrl+P)
    // -----------------------------------------------------------------------

    fn toggle_palette(&mut self) {
        self.work.settings=false;
        if self.palette_open {
            self.palette_open = false;
            self.play_sfx(crate::sound::Sfx::Close);
        } else {
            self.palette_open = true;
            self.palette_query.clear();
            self.palette_idx = 0;
            self.palette_focus = true;
            self.palette_just_opened = true;
            self.warp_open = false;
            self.appearance_open = false;
            self.model_menu_open = false;
            self.variant_menu_open = false;
            self.star_pop = false;
            self.about_pop = false;
            self.star_chat_open = false;
            self.sidebar_open = false;
            self.play_sfx(crate::sound::Sfx::Open);
        }
    }

    fn render_command_palette(&mut self, ctx: &egui::Context) {
        #[derive(Clone)]
        enum PalAct {
            NewChat,
            DeleteAllChats,
            Page(NavPage),
            Appearance,
            NextTheme,
            Warp,
            StarSettings,
            StarChat,
            About,
            ToggleNav,
            SelectSession(String),
            Settings,
            Tabs,
            Focus,
            Reasoning,
            Model,
            Provider,
            Sound,
            Motion,
            History,
            Prompt(usize),
        }
        let screen = ctx.content_rect();
        let e = ease_out_cubic(self.palette_anim);
        let w = 620.0_f32;
        let just_opened = self.palette_just_opened;
        self.palette_just_opened = false;
        let mut dismiss = false;
        // ---- Dim backdrop
        egui::Area::new(egui::Id::new("drx_palette_backdrop"))
            .order(egui::Order::Middle)
            .fixed_pos(screen.min)
            .show(ctx, |ui| {
                let (rect, resp) = ui.allocate_exact_size(screen.size(), Sense::click());
                ui.painter()
                    .rect_filled(rect, 0.0, Color32::from_black_alpha((96.0 * e) as u8));
                if !just_opened && resp.clicked() {
                    dismiss = true;
                }
            });
        if dismiss {
            self.palette_open = false;
            self.play_sfx(crate::sound::Sfx::Close);
            return;
        }

        // ---- Entries: commands first, then matching chats.
        let q = self.palette_query.trim().to_lowercase();
        let matches = |text: &str| -> bool {
            if q.is_empty() {
                return true;
            }
            q.split_whitespace()
                .all(|part| text.to_lowercase().contains(part))
        };
        let mut rows: Vec<(PalAct, String, String, Icon)> = Vec::new();
        let cur_theme = active_theme_label().to_string();
        let next_theme = {
            let list = themes();
            list[(active_theme_index() + 1) % list.len()].label.to_string()
        };
        let mut commands: Vec<(PalAct, &str, String, Icon)> = vec![
            (PalAct::NewChat, "Новый чат", "Ctrl + N".to_string(), Icon::Plus),
            (
                PalAct::DeleteAllChats,
                "Удалить все чаты",
                "Очистить всю историю без возможности отмены".to_string(),
                Icon::Info,
            ),
            (
                PalAct::Page(NavPage::Home),
                "Вернуться в чат",
                "Текущий диалог".to_string(),
                Icon::Home,
            ),
            (
                PalAct::Page(NavPage::Agents),
                "Агенты",
                "Build и последние задачи".to_string(),
                Icon::Bot,
            ),
            (
                PalAct::Page(NavPage::Usage),
                "Статистика",
                "Активность, токены и контекст".to_string(),
                Icon::Chart,
            ),
            (
                PalAct::Page(NavPage::Skills),
                "Навыки",
                "Шаблоны запросов".to_string(),
                Icon::Sparkles,
            ),
            (
                PalAct::Page(NavPage::Desktop),
                "Рабочий стол и интернет",
                "Доступ модели к экрану, вводу и сети".to_string(),
                Icon::Monitor,
            ),
            (
                PalAct::Appearance,
                "Оформление",
                format!("{} · Темы и Новый год", cur_theme),
                Icon::Palette,
            ),
            (
                PalAct::NextTheme,
                "Сменить тему",
                format!("Следующая: {}", next_theme),
                Icon::Palette,
            ),
            (
                PalAct::Warp,
                "Usage Shield и WARP",
                "Лимиты, щит и подключение".to_string(),
                Icon::Eye,
            ),
            (
                PalAct::StarSettings,
                "Звёздочка",
                "Цвет, размер и поведение".to_string(),
                Icon::Star,
            ),
            (
                PalAct::StarChat,
                "Чат со звёздочкой",
                "Локальный компаньон без сети".to_string(),
                Icon::Chat,
            ),
            (
                PalAct::About,
                "О программе и обновления",
                format!("DR1XXCode v{}", crate::updater::APP_VERSION),
                Icon::Download,
            ),
            (
                PalAct::ToggleNav,
                "Свернуть или развернуть панель",
                "Боковая панель".to_string(),
                Icon::PanelLeft,
            ),
        ];
        if self.work.settings {
            commands.retain(|(act, _, _, _)| {
                matches!(
                    act,
                    PalAct::Appearance | PalAct::StarSettings | PalAct::About | PalAct::Warp | PalAct::StarChat
                )
            });
        } else {
            commands.insert(
                1,
                (PalAct::Settings, "Настройки", "Ctrl + ,".into(), Icon::Settings),
            );
            commands.insert(
                2,
                (
                    PalAct::History,
                    "Все чаты",
                    "История и проекты".into(),
                    Icon::Chat,
                ),
            );
            for (idx, (label, desc, _)) in SUGGESTIONS.iter().enumerate() {
                commands.push((
                    PalAct::Prompt(idx),
                    label,
                    format!("Подсказка · {desc}"),
                    suggestion_icon(idx),
                ));
            }
        }
        commands.extend([
            (
                PalAct::Sound,
                "Звуки",
                "Громкость и набор звуков".into(),
                Icon::Settings,
            ),
            (
                PalAct::Motion,
                "Анимация",
                "Движение интерфейса".into(),
                Icon::Sparkles,
            ),
            (
                PalAct::Model,
                "Выбор модели",
                "Избранные и недавние".into(),
                Icon::Bot,
            ),
            (
                PalAct::Provider,
                "Подключить провайдера",
                "OpenAI-совместимый сервер".into(),
                Icon::Plus,
            ),
            (
                PalAct::Focus,
                if self.work.focus {
                    "Выйти из режима концентрации"
                } else {
                    "Режим концентрации"
                },
                "F11".into(),
                Icon::Focus,
            ),
            (
                PalAct::Tabs,
                "Верхние вкладки",
                if self.work.tabs {
                    "Включены"
                } else {
                    "Выключены"
                }
                .into(),
                Icon::PanelLeft,
            ),
            (
                PalAct::Reasoning,
                "Блоки размышлений",
                if self.work.hide_reasoning {
                    "Скрыты"
                } else {
                    "Видны"
                }
                .into(),
                Icon::Eye,
            ),
        ]);
        for (act, label, sub, icon) in commands {
            if matches(label) || matches(&sub) {
                rows.push((act, label.to_string(), sub, icon));
            }
        }
        for sess in self.sessions.iter().filter(|_| !self.work.settings) {
            let title = if sess.title.trim().is_empty() {
                "Без названия".to_string()
            } else {
                sess.title.trim().to_string()
            };
            let sub = match fmt_session_date(sess.updated) {
                Some(d) => format!("Чат · {}", d),
                None => "Чат".to_string(),
            };
            if q.is_empty() || matches(&title) || matches(&sess.directory) {
                rows.push((PalAct::SelectSession(sess.id.clone()), title, sub, Icon::Chat));
            }
        }

        let n_rows = rows.len();
        if self.palette_idx >= n_rows {
            self.palette_idx = n_rows.saturating_sub(1);
        }
        // ---- Keyboard
        let (k_down, k_up, k_enter, k_esc) = ctx.input_mut(|i| {
            (
                i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown),
                i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp),
                i.consume_key(egui::Modifiers::NONE, egui::Key::Enter),
                i.consume_key(egui::Modifiers::NONE, egui::Key::Escape),
            )
        });
        if k_esc {
            self.focus_composer = true;
            self.palette_open = false;
            self.play_sfx(crate::sound::Sfx::Close);
            return;
        }
        if n_rows > 0 {
            if k_down {
                self.palette_idx = (self.palette_idx + 1) % n_rows;
            }
            if k_up {
                self.palette_idx = (self.palette_idx + n_rows - 1) % n_rows;
            }
        }
        let mut run: Option<PalAct> = None;
        let prev_query = self.palette_query.clone();
        let pos_x = (screen.center().x - w * 0.5).max(8.0);
        let pos_y = (88.0 + (1.0 - e) * 5.).max(8.0);
        egui::Area::new(egui::Id::new("drx_palette"))
            .order(egui::Order::Foreground)
            .fixed_pos(egui::pos2(pos_x, pos_y))
            .show(ctx, |ui| {
                ui.set_opacity(e);
                egui::Frame::NONE
                    .fill(bg())
                    .stroke(Stroke::new(1.0, border()))
                    .corner_radius(16)
                    .shadow(popover_shadow())
                    .inner_margin(egui::Margin::same(0))
                    .show(ui, |ui| {
                        ui.set_width(w);
                        ui.spacing_mut().item_spacing = egui::vec2(0.0, 0.0);
                        // ---- Search row
                        let (sr, _) = ui.allocate_exact_size(egui::vec2(w, 54.0), Sense::hover());
                        let p = ui.painter().clone();
                        paint_icon(
                            &p,
                            egui::pos2(sr.left() + 24.0, sr.center().y),
                            Icon::Search,
                            accent(),
                        );
                        let te_rect = egui::Rect::from_min_max(
                            egui::pos2(sr.left() + 44.0, sr.top() + 10.0),
                            egui::pos2(sr.right() - 76.0, sr.bottom() - 10.0),
                        );
                        let te_resp = ui
                            .scope_builder(
                                egui::UiBuilder::new()
                                    .max_rect(te_rect)
                                    .layout(Layout::left_to_right(Align::Center)),
                                |ui| {
                                    ui.add(
                                        egui::TextEdit::singleline(&mut self.palette_query)
                                            .id(egui::Id::new("drx_palette_input"))
                                            .frame(egui::Frame::NONE)
                                            .margin(egui::Margin::ZERO)
                                            .hint_text(
                                                RichText::new(if self.work.settings {
                                                    "Поиск по настройкам"
                                                } else {
                                                    "Поиск команд и чатов…"
                                                })
                                                .size(14.0)
                                                .color(text_faint()),
                                            )
                                            .desired_width(te_rect.width())
                                            .font(FontId::new(14.0, FontFamily::Proportional))
                                            .text_color(text_strong()),
                                    )
                                },
                            )
                            .inner;
                        if self.palette_focus || just_opened {
                            te_resp.request_focus();
                            self.palette_focus = false;
                        }
                        let chip = egui::Rect::from_min_size(
                            egui::pos2(sr.right() - 66.0, sr.center().y - 11.0),
                            egui::vec2(46.0, 22.0),
                        );
                        p.rect_filled(chip, 6.0, card());
                        p.rect_stroke(chip, 6.0, Stroke::new(1.0, border()), egui::StrokeKind::Inside);
                        p.text(
                            chip.center(),
                            Align2::CENTER_CENTER,
                            "Esc",
                            font_semibold(10.5),
                            text_muted(),
                        );
                        p.line_segment(
                            [
                                egui::pos2(sr.left(), sr.bottom() - 0.5),
                                egui::pos2(sr.right(), sr.bottom() - 0.5),
                            ],
                            Stroke::new(1.0, border()),
                        );
                        // ---- Results
                        ui.advance_cursor_after_rect(sr);
                        ui.add_space(6.);
                        egui::ScrollArea::vertical()
                            .id_salt("drx_palette_scroll")
                            .max_height(346.0)
                            .auto_shrink([false, true])
                            .show(ui, |ui| {
                                ui.spacing_mut().item_spacing = egui::vec2(0.0, 0.0);
                                if rows.is_empty() {
                                    let (er, _) = ui.allocate_exact_size(egui::vec2(w, 96.0), Sense::hover());
                                    ui.painter().text(
                                        er.center(),
                                        Align2::CENTER_CENTER,
                                        "Ничего не найдено",
                                        FontId::proportional(13.0),
                                        text_muted(),
                                    );
                                }
                                for (i, (act, label, sub, icon)) in rows.iter().enumerate() {
                                    let (row, _) = ui.allocate_exact_size(egui::vec2(w, 40.), Sense::hover());
                                    let rr = row.shrink2(egui::vec2(8., 0.));
                                    let resp = ui
                                        .interact(rr, ui.scope_id().with(("command", i)), Sense::click())
                                        .on_hover_cursor(egui::CursorIcon::PointingHand);
                                    let rp = ui.painter();
                                    let selected = i == self.palette_idx;
                                    if selected {
                                        rp.rect_filled(rr, 7., tab_active_bg());
                                    } else if resp.hovered() {
                                        rp.rect_filled(rr, 7., hover_overlay());
                                    }
                                    paint_icon(
                                        rp,
                                        egui::pos2(rr.left() + 26.0, rr.center().y),
                                        *icon,
                                        if selected { accent() } else { text_muted() },
                                    );
                                    if selected && (k_up || k_down) {
                                        resp.scroll_to_me(None);
                                    }
                                    let mut label_area = rr;
                                    label_area.min.x += 46.;
                                    label_area.max.x -= if matches!(act, PalAct::SelectSession(_)) {
                                        112.
                                    } else {
                                        260.
                                    };
                                    workspace::line(
                                        rp,
                                        label_area,
                                        label,
                                        FontId::proportional(13.),
                                        text_strong(),
                                    );
                                    let mut job = egui::text::LayoutJob::simple_singleline(
                                        sub.clone(),
                                        FontId::proportional(12.),
                                        text_faint(),
                                    );
                                    job.wrap = egui::text::TextWrapping::truncate_at_width(
                                        (rr.right() - label_area.right() - 24.).max(1.),
                                    );
                                    let sg = rp.layout_job(job);
                                    rp.galley(
                                        egui::pos2(
                                            rr.right() - 16. - sg.size().x,
                                            rr.center().y - sg.size().y * 0.5,
                                        ),
                                        sg,
                                        text_faint(),
                                    );
                                    if resp.clicked() {
                                        run = Some(act.clone());
                                    }
                                }
                            });
                        // ---- Footer hint
                        let (fr, _) = ui.allocate_exact_size(egui::vec2(w, 34.0), Sense::hover());
                        let fp = ui.painter();
                        fp.line_segment(
                            [
                                egui::pos2(fr.left(), fr.top() + 0.5),
                                egui::pos2(fr.right(), fr.top() + 0.5),
                            ],
                            Stroke::new(1.0, border()),
                        );
                        fp.text(
                            egui::pos2(fr.left() + 16.0, fr.center().y),
                            Align2::LEFT_CENTER,
                            "↑ ↓  Выбор      Enter  Открыть      Esc  Закрыть",
                            FontId::proportional(11.5),
                            text_muted(),
                        );
                        fp.text(
                            egui::pos2(fr.right() - 16.0, fr.center().y),
                            Align2::RIGHT_CENTER,
                            if self.work.settings { "Ctrl+," } else { "Ctrl+K" },
                            FontId::proportional(11.5),
                            meta_gray(),
                        );
                    });
            });
        if self.palette_query != prev_query {
            self.palette_idx = 0;
        }
        if run.is_none() && k_enter && n_rows > 0 {
            run = Some(rows[self.palette_idx.min(n_rows - 1)].0.clone());
        }
        if let Some(act) = run {
            self.palette_open = false;
            match act {
                PalAct::NewChat => self.new_chat(),
                PalAct::DeleteAllChats => {
                    self.delete_all_confirm = true;
                    self.play_sfx(crate::sound::Sfx::Open);
                }
                PalAct::Settings => self.settings(),
                PalAct::Sound | PalAct::Motion => {
                    self.star_tab = if matches!(act, PalAct::Sound) { 1 } else { 2 };
                    self.star_pop = true;
                }
                PalAct::History => self.sidebar_open = true,
                PalAct::Focus => self.toggle_focus(),
                PalAct::Tabs => {
                    self.work.tabs = !self.work.tabs;
                    self.work.save();
                }
                PalAct::Reasoning => {
                    self.work.hide_reasoning = !self.work.hide_reasoning;
                    self.work.save();
                }
                PalAct::Model => self.open_model_picker(),
                PalAct::Provider => self.open_provider_dialog(),
                PalAct::Prompt(i) => {
                    self.go_page(NavPage::Home);
                    self.input.insert_str(0, SUGGESTIONS[i].2);
                    self.focus_composer = true;
                }
                PalAct::Page(p) => self.go_page(p),
                PalAct::Appearance => {
                    self.appearance_open = true;
                    self.play_sfx(crate::sound::Sfx::Open);
                }
                PalAct::NextTheme => {
                    let list = themes();
                    let i = (active_theme_index() + 1) % list.len();
                    let t = &list[i];
                    let label = t.label.to_string();
                    set_theme(t.id);
                    self.prefs.select_base(t.id);
                    save_prefs(&self.prefs);
                    self.theme_changed = true;
                    self.play_sfx(crate::sound::Sfx::Theme);
                    self.show_toast(format!("Тема: {}", active_theme_label()));
                    if self.prefs.star && self.prefs.star_events {
                        self.pet_react("theme", true, 0.9, Some(&label));
                    }
                }
                PalAct::Warp => {
                    self.warp_open = true;
                    self.play_sfx(crate::sound::Sfx::Open);
                    self.send_refresh_warp();
                }
                PalAct::StarSettings => {
                    self.star_tab = 0;
                    self.star_pop = true;
                    self.play_sfx(crate::sound::Sfx::Open);
                    if self.prefs.star && self.prefs.star_events {
                        self.pet_react("settings", true, 0.6, None);
                    }
                }
                PalAct::StarChat => {
                    self.star_chat_open = true;
                    if self.star_chat_msgs.is_empty() {
                        self.star_chat_msgs.push((false, star_greeting().to_string()));
                    }
                    self.play_sfx(crate::sound::Sfx::Open);
                }
                PalAct::About => {
                    self.about_pop = true;
                    self.play_sfx(crate::sound::Sfx::Toggle);
                }
                PalAct::ToggleNav => {
                    self.nav_open = !self.nav_open;
                    self.play_sfx(crate::sound::Sfx::Toggle);
                }
                PalAct::SelectSession(sid) => {
                    let was_home = self.nav_page == NavPage::Home;
                    self.nav_page = NavPage::Home;
                    if !was_home {
                        self.page_anim = 0.0;
                    }
                    self.welcome_anim = 0.0;
                    self.play_sfx(crate::sound::Sfx::Click);
                    self.send(Cmd::SelectSession(sid));
                }
            }
        }
    }


}

// ---------------------------------------------------------------------------
// Usage Shield & Auto-Reset modal helpers
// ---------------------------------------------------------------------------

fn shield_card_for_mode(mode: &str) -> u8 {
    match mode {
        "xvpn" => 0,
        "nodrama" => 1,
        "warp" => 2,
        "auto" => 3,
        "off" => 5,
        _ => 4,
    }
}

fn shield_mode_for_card(card: u8) -> &'static str {
    match card {
        0 => "xvpn",
        1 => "nodrama",
        2 => "warp",
        3 => "auto",
        4 => "warp_v2",
        _ => "off",
    }
}

fn failover_label(id: &str) -> &'static str {
    match id {
        "cloudflare-warp" => "Cloudflare WARP",
        "wireguard" => "WireGuard VPN Pool",
        "warp-direct-v2" => "WARP Direct V2",
        "direct" => "Direct Egress",
        _ => "Route",
    }
}

fn failover_sub(id: &str) -> &'static str {
    match id {
        "cloudflare-warp" => "Fresh WARP registration + probe",
        "wireguard" => "wg-quick .conf from wireguard folder",
        "warp-direct-v2" => "Classic wireproxy WARP profile",
        "direct" => "Normal internet connection",
        _ => "",
    }
}

fn shield_card_name(card: u8) -> &'static str {
    match card {
        0 => "X-VPN + Auto Reset",
        1 => "NoDramaVPN + Auto Reset",
        2 => "WARP Direct + Auto Reset",
        3 => "Auto (WARP + WireGuard)",
        4 => "WARP Direct V2 + Auto Reset",
        _ => "Turn Shield Off",
    }
}

fn shield_hero_bg() -> Color32 {
    card()
}
fn shield_hero_border() -> Color32 {
    border()
}
fn shield_info_bg() -> Color32 {
    mix(bg(), success(), 0.065)
}
fn shield_info_border() -> Color32 {
    mix(border(), success(), 0.18)
}
fn shield_card_bg() -> Color32 {
    card()
}
fn shield_inner_border() -> Color32 {
    border()
}
fn shield_sel_bg() -> Color32 {
    mix(card(), accent(), 0.08)
}
fn shield_sel_border() -> Color32 {
    mix(border(), accent(), 0.7)
}
fn shield_accent_btn() -> Color32 {
    accent()
}
fn shield_btn_text() -> Color32 {
    on_accent()
}
fn shield_pill_bg() -> Color32 {
    card2()
}
fn shield_pill_border() -> Color32 {
    border_strong()
}
fn shield_text_muted() -> Color32 {
    text_muted()
}
fn shield_text_body() -> Color32 {
    text_strong()
}

/// Flat button used inside the Usage Shield dialog.
fn shield_btn(
    ui: &mut egui::Ui,
    id: egui::Id,
    rect: egui::Rect,
    label: &str,
    primary: bool,
    enabled: bool,
    font_size: f32,
) -> egui::Response {
    let resp = ui.interact(rect, id, if enabled { Sense::click() } else { Sense::hover() });
    let hovered = enabled && resp.hovered();
    let (fill, border, txt) = if primary {
        let base = shield_accent_btn();
        let f = if !enabled {
            mix(base, bg(), 0.55)
        } else if hovered {
            accent_hover()
        } else {
            base
        };
        (
            f,
            Color32::TRANSPARENT,
            if enabled {
                shield_btn_text()
            } else {
                mix(shield_btn_text(), base, 0.55)
            },
        )
    } else {
        let base = mix(shield_hero_bg(), bg(), 0.35);
        let f = if hovered {
            if is_light() {
                mix(base, text_strong(), 0.06)
            } else {
                mix(base, Color32::WHITE, 0.05)
            }
        } else {
            base
        };
        (
            f,
            if enabled {
                shield_hero_border()
            } else {
                mix(shield_inner_border(), base, 0.3)
            },
            if enabled { text_strong() } else { text_faint() },
        )
    };
    let p = ui.painter();
    p.rect_filled(rect, 8.0, fill);
    if border != Color32::TRANSPARENT {
        p.rect_stroke(rect, 8.0, Stroke::new(1.0, border), egui::StrokeKind::Inside);
    }
    let g = p.layout_no_wrap(label.to_string(), font_semibold(font_size), txt);
    p.galley(
        egui::pos2(
            rect.center().x - g.size().x * 0.5,
            rect.center().y - g.size().y * 0.5,
        ),
        g,
        txt,
    );
    resp
}

fn shield_now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn shield_age(at_ms: u64) -> String {
    let now = shield_now_ms();
    if at_ms == 0 || at_ms >= now {
        return "just now".to_string();
    }
    let s = (now - at_ms) / 1000;
    if s < 60 {
        "just now".to_string()
    } else if s < 3600 {
        format!("{}m", s / 60)
    } else if s < 86_400 {
        format!("{}h", s / 3600)
    } else {
        format!("{}d", s / 86_400)
    }
}

fn count_resets_last_hour(st: &CardStatus) -> usize {
    let now = shield_now_ms();
    st.v2
        .as_ref()
        .map(|v| {
            v.history
                .iter()
                .filter(|h| {
                    let at = h.get("at").and_then(|x| x.as_u64()).unwrap_or(0);
                    at > 0 && now.saturating_sub(at) <= 3_600_000
                })
                .count()
        })
        .unwrap_or(0)
}

fn short_ip(ip: &str) -> String {
    if ip.chars().count() <= 26 {
        ip.to_string()
    } else {
        let head: String = ip.chars().take(12).collect();
        let tail: String = ip.chars().rev().take(8).collect::<String>().chars().rev().collect();
        format!("{head}…{tail}")
    }
}

fn used_reason_label(reason: &str) -> String {
    if reason == "limit" {
        "лимит".to_string()
    } else if reason == "active" {
        "использован".to_string()
    } else if reason.starts_with("probe") {
        "не прошёл probe".to_string()
    } else {
        reason.chars().take(30).collect()
    }
}

fn reason_color(reason: &str) -> Color32 {
    if reason == "limit" {
        warning()
    } else if reason == "active" {
        accent()
    } else {
        text_faint()
    }
}

fn fmt_time_ms(ms: u64) -> String {
    if ms == 0 {
        return "—".to_string();
    }
    chrono::DateTime::from_timestamp_millis(ms as i64)
        .map(|d| d.format("%d.%m %H:%M UTC").to_string())
        .unwrap_or_else(|| "—".to_string())
}

fn fmt_iso(s: &str) -> String {
    // "2026-12-27T17:36:10.123Z" -> "27.12 17:36 UTC"
    if s.len() >= 16 {
        let date = &s[0..10];
        let time = &s[11..16];
        let parts: Vec<&str> = date.split('-').collect();
        if parts.len() == 3 {
            return format!("{}.{} {} UTC", parts[2], parts[1], time);
        }
    }
    s.to_string()
}

// ---------------------------------------------------------------------------
// Local profile + token formatting (sidebar footer, Statistics page)
// ---------------------------------------------------------------------------

fn os_profile_name() -> String {
    for key in ["USERNAME", "USER", "LOGNAME"] {
        if let Ok(v) = std::env::var(key) {
            let v = v.trim().to_string();
            if !v.is_empty() {
                return v;
            }
        }
    }
    "Пользователь".to_string()
}

fn profile_initials(name: &str) -> String {
    let words: Vec<&str> = name.split_whitespace().filter(|w| !w.is_empty()).collect();
    let mut out = String::new();
    if let Some(first) = words.first() {
        if let Some(ch) = first.chars().next() {
            out.extend(ch.to_uppercase());
        }
        if let Some(second) = words.get(1) {
            if let Some(ch) = second.chars().next() {
                out.extend(ch.to_uppercase());
            }
        } else if out.chars().count() == 1 {
            if let Some(ch) = first.chars().nth(1) {
                out.extend(ch.to_uppercase());
            }
        }
    }
    if out.is_empty() {
        "DR".to_string()
    } else {
        out
    }
}


fn fmt_group(n: u64) -> String {
    let digits = n.to_string();
    let len = digits.len();
    let mut out = String::with_capacity(len + len / 3);
    for (i, ch) in digits.chars().enumerate() {
        if i > 0 && (len - i) % 3 == 0 {
            out.push(' ');
        }
        out.push(ch);
    }
    out
}

fn fmt_dec_ru(v: f64, digits: usize) -> String {
    format!("{:.*}", digits, v).replace('.', ",")
}

/// Russian compact token count: "842", "12,4 тыс.", "12,4 млн", "2,28 млрд".
fn fmt_tokens_total(n: u64) -> String {
    if n < 1_000 {
        return fmt_group(n);
    }
    if n < 1_000_000 {
        let v = n as f64 / 1_000.0;
        return format!("{} тыс.", fmt_dec_ru(v, if v < 100.0 { 1 } else { 0 }));
    }
    if n < 1_000_000_000 {
        let v = n as f64 / 1_000_000.0;
        return format!("{} млн", fmt_dec_ru(v, if v < 100.0 { 1 } else { 0 }));
    }
    let v = n as f64 / 1_000_000_000.0;
    let digits = if v < 10.0 {
        2
    } else if v < 100.0 {
        1
    } else {
        0
    };
    format!("{} млрд", fmt_dec_ru(v, digits))
}


fn stats_breakdown_tip(st: &UsageStats) -> String {
    format!(
        "Ввод: {}\nВывод: {}\nРассуждения: {}\nКэш (чтение): {}\nКэш (запись): {}\nВсего: {} токенов\n\nЧатов: {} · Шагов: {}\nДней активности: {} · Серия: {} дн.",
        fmt_group(st.input),
        fmt_group(st.output),
        fmt_group(st.reasoning),
        fmt_group(st.cache_read),
        fmt_group(st.cache_write),
        fmt_group(st.total()),
        fmt_group(st.sessions),
        fmt_group(st.steps),
        fmt_group(st.active_days),
        fmt_group(st.streak),
    )
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.ensure_frameless();
        self.egui_ctx = Some(ui.ctx().clone());
        self.drain_events();
        // Automation hooks used by isolated integration checks; inert unless
        // the DR1XXCODE_TEST_* variables are explicitly set.
        if !self.test_prompt_sent && self.engine_ok && !self.busy && !self.turns.is_empty() {
            if let Ok(prompt) = std::env::var("DR1XXCODE_TEST_PROMPT") {
                if !prompt.is_empty() {
                    self.test_prompt_sent = true;
                    self.dispatch_prompt(prompt, Vec::new());
                }
            }
        }
        if self.busy && !self.test_queue_added {
            if let Ok(q) = std::env::var("DR1XXCODE_TEST_QUEUE") {
                if !q.is_empty() {
                    self.test_queue_added = true;
                    self.queue_seq = self.queue_seq.wrapping_add(1);
                    let id = self.queue_seq;
                    self.queue.push(QueueItem {
                        id,
                        sid: self.current_sid.clone(),
                        text: q,
                        files: Vec::new(),
                        names: Vec::new(),
                    });
                }
            }
        }
        if self.busy && self.stopping.is_none() {
            if let Ok(ms) = std::env::var("DR1XXCODE_TEST_STOP_MS") {
                if let Ok(ms) = ms.parse::<u64>() {
                    if let Some(since) = self.busy_since_ms {
                        if crate::warp::now_ms().saturating_sub(since) >= ms {
                            self.request_stop();
                        }
                    }
                }
            }
        }
        // Stop watchdog: if the urgent interrupt did not confirm within 7 s,
        // unlock the UI anyway instead of leaving the Stop button dead.
        if let Some(t) = self.stopping {
            if t.elapsed() > Duration::from_secs(7) {
                self.finish_stop(false, "движок не ответил — остановка сброшена в интерфейсе".to_string());
            }
        }
        // Auto-send the next queued message after a natural completion.
        self.flush_queue_if_idle();
        let now = Instant::now();
        // Debounced draft autosave: text and (within budget) attachments are
        // written on every pause in typing and always in on_exit.
        let sig = self.draft_sig();
        if sig != self.drafts_sig && self.last_drafts_save.elapsed() >= Duration::from_millis(700) {
            self.persist_drafts();
        }
        if now.duration_since(self.last_refresh) >= Duration::from_millis(750) {
            self.last_refresh = now;
            if self.work.preview.is_none() {
                self.sync_season();
            }
            self.work.reduced_motion = self.prefs.motion_respect && workspace::reduced_motion();
            self.send_refresh();
        }
        if now.duration_since(self.last_warp_refresh) >= Duration::from_millis(1400) {
            self.last_warp_refresh = now;
            self.send_refresh_warp();
        }
        if let Some((_, at)) = &self.toast {
            if at.elapsed() > Duration::from_secs(6) {
                self.toast = None;
            }
        }
        // Expire loading spinner if context arrived earlier or no session.
        if self.context_loading && self.current_sid.is_none() {
            self.context_loading = false;
        }

        let ctx = ui.ctx().clone();
        // Recomputed every frame by render_composer (Rect::NOTHING on pages
        // without a composer) so the pet only dodges a real input box.
        self.composer_rect = egui::Rect::NOTHING;
        // ---- Rich paste / drag & drop: images & files become attachments.
        // Text paste is native (egui-winit clipboard); when the clipboard holds
        // an image instead of text, egui-winit emits `Event::PasteImage`.
        let pasted_imgs: Vec<std::sync::Arc<egui::ColorImage>> = ctx.input_mut(|i| {
            let mut out = Vec::new();
            i.events.retain(|e| {
                if let egui::Event::PasteImage(img) = e {
                    out.push(img.clone());
                    false
                } else {
                    true
                }
            });
            out
        });
        let modal_busy = self.dialog_open();
        if !pasted_imgs.is_empty() && !modal_busy {
            self.model_menu_open = false;
            for img in pasted_imgs {
                self.paste_seq = self.paste_seq.wrapping_add(1);
                let name = format!("image-{}.png", self.paste_seq);
                match crate::paste::from_color_image(&img, name) {
                    Some(f) => {
                        if self.nav_page != NavPage::Home {
                            self.go_page(NavPage::Home);
                        }
                        self.push_attachment(&ctx, f);
                        self.focus_composer = true;
                    }
                    None => self.show_toast("Не удалось прочитать изображение из буфера".to_string()),
                }
            }
        }
        let dropped_files: Vec<std::path::PathBuf> = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .filter_map(|f| {
                    let p = f.path();
                    if p.as_os_str().is_empty() {
                        None
                    } else {
                        Some(p.to_path_buf())
                    }
                })
                .collect()
        });
        if !dropped_files.is_empty() && !modal_busy {
            self.model_menu_open = false;
            for path in dropped_files {
                match crate::paste::read_file(&path) {
                    Ok(f) => {
                        if self.nav_page != NavPage::Home {
                            self.go_page(NavPage::Home);
                        }
                        self.push_attachment(&ctx, f);
                        self.focus_composer = true;
                    }
                    Err(err) => {
                        self.show_toast(format!("Не удалось прикрепить файл: {err}"));
                    }
                }
            }
        }
        if !self.appearance_open && self.work.preview.take().is_some() {
            self.sync_season();
        }
        if self.theme_changed {
            apply_palette(&ctx);
            self.theme_changed = false;
            ctx.request_repaint();
        }
        ui.data_mut(|d| d.insert_temp(egui::Id::new("lumina_motion"), self.motion_enabled()));
        if self.context_open
            && !self.work.focus
            && self.nav_page == NavPage::Home
            && !self.dialog_open()
            && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
        {
            self.toggle_context();
        }
        if !self.dialog_open() && ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::N)) {
            self.new_chat();
        }
        if !self.dialog_open() && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::F11)) {
            self.toggle_focus();
        }
        if self.work.focus && self.nav_page != NavPage::Home {
            self.work.focus = false;
        }
        if !self.dialog_open() && ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::Comma)) {
            self.settings();
        }
        if (!self.dialog_open() || self.palette_open)
            && ctx.input_mut(|i| {
                i.consume_key(egui::Modifiers::COMMAND, egui::Key::K)
                    || i.consume_key(egui::Modifiers::COMMAND, egui::Key::P)
            })
        {
            self.toggle_palette();
        }
        if !self.turns.is_empty() || self.busy || self.nav_page != NavPage::Home {
            self.work.orbit = None;
        }
        self.ensure_star_textures(&ctx);
        // The landing view sets the anchor again after layout. Keep the last
        // position for the transition to the margin or the compact title bar.
        self.work.previous_anchor = self.hero_star_anchor;
        self.welcome_visible = false;
        self.hero_star_anchor = None;
        // ---- LUMINA motion layer: advance eased 0..1 values ----
        let dt = ctx.input(|i| i.stable_dt).clamp(0.001, 0.05);
        let nav_target = if self.nav_open { 1.0_f32 } else { 0.0_f32 };
        if self.motion_enabled() {
            let speed = 12.0 * (0.72 + 0.28 * self.motion_factor());
            let step = dt * speed / 3.12;
            self.nav_anim += (nav_target - self.nav_anim).clamp(-step, step);
            if (nav_target - self.nav_anim).abs() < 0.003 {
                self.nav_anim = nav_target;
            }
            self.page_anim = (self.page_anim + dt / 0.14).min(1.0);
            self.welcome_anim = (self.welcome_anim + dt / 0.28).min(1.0);
            if self.appearance_open {
                self.appear_anim = (self.appear_anim + dt / 0.20).min(1.0);
            } else {
                self.appear_anim = 0.0;
            }
            advance_anim(&mut self.warp_anim, self.warp_open, dt, 0.20);
            advance_anim(&mut self.star_pop_anim, self.star_pop, dt, 0.20);
            advance_anim(&mut self.about_anim, self.about_pop, dt, 0.16);
            advance_anim(&mut self.star_chat_anim, self.star_chat_open, dt, 0.20);
            advance_anim(&mut self.sidebar_anim, self.sidebar_open, dt, 0.20);
            advance_anim(&mut self.picker_anim, self.model_menu_open, dt, 0.18);
            advance_anim(&mut self.palette_anim, self.palette_open, dt, 0.16);
            advance_anim(&mut self.provider_anim, self.provider_open, dt, 0.18);
            advance_anim(&mut self.auto_jb_modal_anim, self.auto_jb_modal_open, dt, 0.18);
        } else {
            self.nav_anim = nav_target;
            self.page_anim = 1.0;
            self.welcome_anim = 1.0;
            self.appear_anim = if self.appearance_open { 1.0 } else { 0.0 };
            self.warp_anim = if self.warp_open { 1.0 } else { 0.0 };
            self.star_pop_anim = if self.star_pop { 1.0 } else { 0.0 };
            self.about_anim = if self.about_pop { 1.0 } else { 0.0 };
            self.star_chat_anim = if self.star_chat_open { 1.0 } else { 0.0 };
            self.sidebar_anim = if self.sidebar_open { 1.0 } else { 0.0 };
            self.picker_anim = if self.model_menu_open { 1.0 } else { 0.0 };
            self.palette_anim = if self.palette_open { 1.0 } else { 0.0 };
            self.provider_anim = if self.provider_open { 1.0 } else { 0.0 };
            self.auto_jb_modal_anim = if self.auto_jb_modal_open { 1.0 } else { 0.0 };
        }
        let animating = (self.nav_anim - nav_target).abs() > 0.001
            || self.page_anim < 1.0
            || (self.nav_page == NavPage::Home && self.welcome_anim < 1.0)
            || (self.appearance_open && self.appear_anim < 1.0)
            || (self.warp_open && self.warp_anim < 1.0)
            || (self.star_pop && self.star_pop_anim < 1.0)
            || (self.about_pop && self.about_anim < 1.0)
            || (self.star_chat_open && self.star_chat_anim < 1.0)
            || (self.sidebar_open && self.sidebar_anim < 1.0)
            || (self.model_menu_open && self.picker_anim < 1.0)
            || (self.palette_open && self.palette_anim < 1.0)
            || (self.provider_open && self.provider_anim < 1.0)
            || (self.auto_jb_modal_open && self.auto_jb_modal_anim < 1.0);
        // Launch chime once, completion / failure chimes on busy
        // transitions (armed by the worker events drained above).
        if !self.launch_sound_done {
            self.launch_sound_done = true;
            self.play_sfx(crate::sound::Sfx::Launch);
        }
        if self.busy != self.prev_busy {
            if !self.busy {
                let failed = self.turns.last().map(|t| !t.errors.is_empty()).unwrap_or(false);
                if failed {
                    self.play_sfx(crate::sound::Sfx::Error);
                } else {
                    self.play_sfx(crate::sound::Sfx::Done);
                }
                if self.prefs.star && self.prefs.star_events {
                    self.pet_react(if failed { "error" } else { "success" }, true, 0.8, None);
                    if self.motion_enabled() && !failed && !self.turns.is_empty() {
                        self.pet_flip_at = Some(now);
                    }
                }
            }
            self.prev_busy = self.busy;
        }
        if self.prefs.star && !self.pet_greeted && self.pet_started.elapsed() >= Duration::from_millis(1200) {
            self.pet_greeted = true;
            if self.prefs.star_comments
                && self.prefs.star_events
                && self.prefs.star_chattiness == "chatty"
                && self.input.is_empty()
            {
                self.pet_react("greeting", true, 1.0, None);
            }
        }
        // The title bar and transcript share one inset surface. Keep the outer
        // window neutral and leave the full viewport available in focus mode.
        ui.painter().rect_filled(ui.max_rect(), 0, page_bg());
        self.render_nav_sidebar(ui);
        let frame = if self.work.focus {
            egui::Frame::NONE.fill(bg())
        } else {
            egui::Frame::NONE
                .fill(bg())
                .corner_radius(10)
                .stroke(Stroke::new(1., mix(page_bg(), text_strong(), 0.09)))
                .outer_margin(egui::Margin {
                    left: 0,
                    right: 8,
                    top: 8,
                    bottom: 8,
                })
                .inner_margin(4)
        };
        egui::CentralPanel::default().frame(frame).show(ui, |ui| {
            self.render_top(ui);
            self.render_card(ui);
        });
        if self.model_menu_open {
            self.render_model_picker(&ctx);
        }
        if self.provider_open {
            self.render_provider_modal(&ctx);
        }
        if self.auto_jb_modal_open {
            self.render_auto_jb_modal(&ctx);
        }
        if self.sidebar_open {
            self.render_sidebar_drawer(&ctx);
        }
        if self.delete_all_confirm {
            self.render_delete_all_modal(&ctx);
        }
        if self.warp_open {
            self.render_warp_modal(&ctx);
        }
        if self.appearance_open {
            self.render_appearance_modal(&ctx);
        }
        if self.star_pop {
            self.render_star_settings(&ctx);
        }
        if self.about_pop {
            self.render_about_popover(&ctx);
        }
        if self.star_chat_open {
            self.render_star_chat(&ctx);
        }
        if self.palette_open {
            self.render_command_palette(&ctx);
        }
        self.render_star_pet(&ctx);
        if self.shield_visible_sent != self.warp_open {
            self.shield_visible_sent = self.warp_open;
            self.send(Cmd::ShieldVisible(self.warp_open));
        }
        self.render_toast(&ctx);
        // The silent installer has been launched: close so it can replace files.
        if let Some(at) = self.update_launching {
            if at.elapsed() > Duration::from_millis(1600) {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                return;
            }
            ctx.request_repaint_after(Duration::from_millis(100));
        }
        if self.motion_enabled()
            && self.prefs.star
            && !self.work.focus
            && self.nav_page == NavPage::Home
            && !self.dialog_open()
            && !self.welcome_visible
            && (!self.prefs.star_pixel
                || self.pet_flip_at.is_some()
                || self.pet_pop_at.is_some_and(|t| t.elapsed().as_secs_f32() < 0.32))
            && ctx.input(|i| i.focused)
        {
            ctx.request_repaint_after(Duration::from_millis(48));
        }
        if animating {
            ctx.request_repaint_after(Duration::from_millis(16));
        }
        ctx.request_repaint_after(Duration::from_millis(140));
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.persist_drafts();
        let _ = self.backend.tx.send(Cmd::Shutdown);
        // Give the worker a moment to stop our wireproxy tunnels and restore
        // the engine egress route we replaced.
        let _ = self.backend.done.recv_timeout(Duration::from_secs(4));
    }
}
