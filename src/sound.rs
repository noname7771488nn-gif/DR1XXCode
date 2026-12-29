// DR1XXCode LUMINA — synthesized UI sound engine.
//
// Every cue is a short additive-synth motif rendered to 16-bit mono PCM WAV at
// 44.1 kHz and cached in %APPDATA%\DR1XXCode\sounds\<pack>-v<ver>-<vol>\.
// Playback on Windows uses winmm PlaySoundW (async, file based) so the UI never
// blocks; other platforms stay silent. No external crates or audio assets.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// Bump to invalidate cached WAV files after changing the synth recipes.
pub const CUE_VERSION: u32 = 2;
const SAMPLE_RATE: u32 = 44_100;

/// Sound packs shown in "Звёздочка, звуки и анимация" → Звуки.
/// `soft` is a legacy id kept as an alias for `velvet`.
pub const PACKS: &[(&str, &str)] = &[
    ("crystal", "Кристалл"),
    ("velvet", "Бархат"),
    ("bubble", "Пузырьки"),
    ("digital", "Цифровой"),
    ("mechanical", "Механика"),
    ("arcade", "Аркада"),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sfx {
    Launch,
    NewChat,
    Send,
    Done,
    Receive,
    Toggle,
    Open,
    Close,
    Error,
    Theme,
    Star,
    Click,
    Preview,
    /// Soft rising shimmer when the companion star takes off / glides.
    Fly,
    /// Gentle landing chime when the star settles in its new home.
    Land,
}

impl Sfx {
    fn file(self) -> &'static str {
        match self {
            Sfx::Launch => "launch",
            Sfx::NewChat => "new_chat",
            Sfx::Send => "send",
            Sfx::Done => "done",
            Sfx::Receive => "receive",
            Sfx::Toggle => "toggle",
            Sfx::Open => "open",
            Sfx::Close => "close",
            Sfx::Error => "error",
            Sfx::Theme => "theme",
            Sfx::Star => "star",
            Sfx::Click => "click",
            Sfx::Preview => "preview",
            Sfx::Fly => "fly",
            Sfx::Land => "land",
        }
    }
}

/// One synthesized note: start/end frequency (Hz), start offset (ms), length
/// (ms) and gain (0..1). `f1 == 0` keeps the pitch constant.
struct Note {
    f0: f32,
    f1: f32,
    at: f32,
    dur: f32,
    gain: f32,
}

const fn n(f0: f32, f1: f32, at: f32, dur: f32, gain: f32) -> Note {
    Note {
        f0,
        f1,
        at,
        dur,
        gain,
    }
}

const CUE_CLICK: [Note; 1] = [n(1040.0, 0.0, 0.0, 42.0, 0.40)];
const CUE_TOGGLE: [Note; 2] = [
    n(1320.0, 0.0, 0.0, 46.0, 0.46),
    n(1760.0, 0.0, 26.0, 44.0, 0.20),
];
const CUE_OPEN: [Note; 1] = [n(620.0, 930.0, 0.0, 115.0, 0.40)];
const CUE_CLOSE: [Note; 1] = [n(780.0, 470.0, 0.0, 105.0, 0.36)];
const CUE_NEW_CHAT: [Note; 2] = [
    n(880.0, 0.0, 0.0, 85.0, 0.38),
    n(1318.5, 0.0, 72.0, 120.0, 0.34),
];
const CUE_SEND: [Note; 2] = [
    n(520.0, 1040.0, 0.0, 115.0, 0.40),
    n(1040.0, 1560.0, 58.0, 85.0, 0.20),
];
const CUE_RECEIVE: [Note; 2] = [
    n(740.0, 0.0, 0.0, 120.0, 0.34),
    n(987.8, 0.0, 110.0, 180.0, 0.30),
];
const CUE_DONE: [Note; 4] = [
    n(659.3, 0.0, 0.0, 220.0, 0.32),
    n(987.8, 0.0, 70.0, 260.0, 0.28),
    n(1318.5, 0.0, 140.0, 300.0, 0.26),
    n(1975.5, 0.0, 185.0, 320.0, 0.10),
];
const CUE_THEME: [Note; 3] = [
    n(587.3, 0.0, 0.0, 160.0, 0.30),
    n(880.0, 0.0, 70.0, 180.0, 0.28),
    n(1174.7, 0.0, 140.0, 240.0, 0.26),
];
const CUE_ERROR: [Note; 2] = [n(196.0, 0.0, 0.0, 150.0, 0.46), n(155.6, 0.0, 140.0, 200.0, 0.42)];
const CUE_STAR: [Note; 3] = [
    n(1568.0, 0.0, 0.0, 70.0, 0.32),
    n(2093.0, 0.0, 55.0, 90.0, 0.28),
    n(2637.0, 0.0, 110.0, 130.0, 0.24),
];
const CUE_PREVIEW: [Note; 5] = [
    n(523.3, 0.0, 0.0, 170.0, 0.30),
    n(659.3, 0.0, 70.0, 170.0, 0.28),
    n(784.0, 0.0, 140.0, 180.0, 0.26),
    n(1046.5, 0.0, 210.0, 300.0, 0.26),
    n(1568.0, 0.0, 270.0, 320.0, 0.10),
];
// Star flight: a feather-light rising shimmer for take-off / gliding.
const CUE_FLY: [Note; 4] = [
    n(523.3, 1046.5, 0.0, 300.0, 0.22),
    n(784.0, 1568.0, 55.0, 260.0, 0.14),
    n(1318.5, 0.0, 150.0, 180.0, 0.10),
    n(2093.0, 0.0, 215.0, 170.0, 0.07),
];
// Star landing: a mellow two-note settle with a crystal shimmer on top.
const CUE_LAND: [Note; 4] = [
    n(880.0, 0.0, 0.0, 130.0, 0.28),
    n(1174.7, 0.0, 70.0, 190.0, 0.24),
    n(1760.0, 0.0, 135.0, 240.0, 0.12),
    n(2349.3, 0.0, 180.0, 200.0, 0.06),
];
const CUE_LAUNCH: [Note; 5] = [
    n(523.3, 0.0, 0.0, 210.0, 0.28),
    n(659.3, 0.0, 85.0, 240.0, 0.26),
    n(784.0, 0.0, 170.0, 260.0, 0.24),
    n(1046.5, 0.0, 255.0, 360.0, 0.22),
    n(1568.0, 0.0, 330.0, 440.0, 0.08),
];

const PET_JOY: [Note; 3] = [
    n(1046.5, 0.0, 0.0, 80.0, 0.32),
    n(1318.5, 0.0, 65.0, 90.0, 0.30),
    n(1568.0, 0.0, 130.0, 170.0, 0.28),
];
const PET_EXCITED: [Note; 4] = [
    n(1318.5, 0.0, 0.0, 58.0, 0.32),
    n(1568.0, 0.0, 52.0, 60.0, 0.30),
    n(2093.0, 0.0, 104.0, 80.0, 0.28),
    n(2637.0, 0.0, 156.0, 120.0, 0.24),
];
const PET_SLEEPY: [Note; 2] = [
    n(392.0, 0.0, 0.0, 220.0, 0.34),
    n(293.7, 0.0, 170.0, 300.0, 0.28),
];
const PET_OFFENDED: [Note; 2] = [
    n(220.0, 0.0, 0.0, 120.0, 0.42),
    n(164.8, 0.0, 105.0, 170.0, 0.36),
];
const PET_CURIOUS: [Note; 2] = [
    n(740.0, 0.0, 0.0, 90.0, 0.32),
    n(1108.7, 0.0, 78.0, 150.0, 0.28),
];
const PET_HAPPY: [Note; 2] = [
    n(880.0, 0.0, 0.0, 90.0, 0.34),
    n(1318.5, 0.0, 80.0, 140.0, 0.30),
];

fn cue_notes(sfx: Sfx) -> &'static [Note] {
    match sfx {
        Sfx::Click => &CUE_CLICK,
        Sfx::Toggle => &CUE_TOGGLE,
        Sfx::Open => &CUE_OPEN,
        Sfx::Close => &CUE_CLOSE,
        Sfx::NewChat => &CUE_NEW_CHAT,
        Sfx::Send => &CUE_SEND,
        Sfx::Receive => &CUE_RECEIVE,
        Sfx::Done => &CUE_DONE,
        Sfx::Theme => &CUE_THEME,
        Sfx::Error => &CUE_ERROR,
        Sfx::Star => &CUE_STAR,
        Sfx::Preview => &CUE_PREVIEW,
        Sfx::Launch => &CUE_LAUNCH,
        Sfx::Fly => &CUE_FLY,
        Sfx::Land => &CUE_LAND,
    }
}

/// Pet motifs keyed by emotion (see App::pet_emotion).
fn pet_notes(mood: &str) -> (&'static str, &'static [Note]) {
    match mood {
        "joy" | "love" => ("pet_joy", &PET_JOY),
        "excited" => ("pet_excited", &PET_EXCITED),
        "sleepy" | "sad" => ("pet_sleepy", &PET_SLEEPY),
        "offended" | "anger" => ("pet_offended", &PET_OFFENDED),
        "curious" => ("pet_curious", &PET_CURIOUS),
        _ => ("pet_happy", &PET_HAPPY),
    }
}

/// Timbre profile for a pack.
struct Profile {
    root: f32,
    amp: f32,
    /// Additive partial amplitudes for harmonics 1..=4.
    partials: [f32; 4],
    /// How strongly pitch glides are applied (bubble > 1, mechanical < 1).
    glide: f32,
    /// Deterministic noise-click amount (mechanical).
    noise: f32,
    /// Higher = faster decay.
    decay: f32,
    /// Extra upward chirp (bubble).
    chirp: f32,
}

fn profile(pack: &str) -> Profile {
    match pack {
        "velvet" | "soft" => Profile {
            root: 0.80,
            amp: 1.05,
            partials: [1.0, 0.10, 0.03, 0.0],
            glide: 0.75,
            noise: 0.0,
            decay: 3.4,
            chirp: 0.0,
        },
        "bubble" => Profile {
            root: 1.12,
            amp: 0.95,
            partials: [1.0, 0.06, 0.0, 0.0],
            glide: 1.0,
            noise: 0.0,
            decay: 6.2,
            chirp: 1.55,
        },
        "digital" => Profile {
            root: 0.92,
            amp: 0.86,
            partials: [1.0, 0.0, 0.28, 0.10],
            glide: 1.0,
            noise: 0.0,
            decay: 6.4,
            chirp: 0.0,
        },
        "mechanical" => Profile {
            root: 0.74,
            amp: 0.95,
            partials: [1.0, 0.22, 0.34, 0.08],
            glide: 0.35,
            noise: 0.55,
            decay: 8.0,
            chirp: 0.0,
        },
        "arcade" => Profile {
            root: 1.20,
            amp: 0.85,
            partials: [1.0, 0.22, 0.11, 0.05],
            glide: 1.1,
            noise: 0.0,
            decay: 5.6,
            chirp: 0.0,
        },
        // "crystal" and anything unknown.
        _ => Profile {
            root: 1.0,
            amp: 1.0,
            partials: [1.0, 0.34, 0.16, 0.07],
            glide: 1.0,
            noise: 0.0,
            decay: 5.0,
            chirp: 0.0,
        },
    }
}

fn canonical_pack(pack: &str) -> &str {
    match pack {
        "velvet" | "soft" => "velvet",
        "bubble" => "bubble",
        "digital" => "digital",
        "mechanical" => "mechanical",
        "arcade" => "arcade",
        _ => "crystal",
    }
}

fn app_data_dir() -> PathBuf {
    if let Some(d) = std::env::var_os("DR1XXCODE_DATA_DIR") {
        return PathBuf::from(d);
    }
    if let Some(d) = std::env::var_os("APPDATA") {
        return PathBuf::from(d).join("DR1XXCode");
    }
    if let Some(h) = std::env::var_os("HOME") {
        return PathBuf::from(h).join(".config").join("DR1XXCode");
    }
    PathBuf::from(".dr1xxcode")
}

fn cache_dir(pack: &str, volume: u8) -> PathBuf {
    app_data_dir()
        .join("sounds")
        .join(format!("{}-v{}-{}", canonical_pack(pack), CUE_VERSION, volume))
}

fn synth(notes: &[Note], prof: &Profile, volume: u8) -> Vec<i16> {
    let mut end_ms = 0.0_f32;
    for note in notes {
        end_ms = end_ms.max(note.at + note.dur);
    }
    let tail_ms = 25.0_f32;
    let total = ((end_ms + tail_ms) / 1000.0 * SAMPLE_RATE as f32).ceil() as usize;
    let mut buf = vec![0.0_f32; total];
    // Master gain from the 0..100 volume slider (quiet by design).
    let vol = (volume.min(100) as f32 / 100.0).powf(1.6) * 0.92 * prof.amp;

    for (ni, note) in notes.iter().enumerate() {
        let start = (note.at / 1000.0 * SAMPLE_RATE as f32) as usize;
        let dur = (note.dur / 1000.0).max(0.02);
        let len = (dur * SAMPLE_RATE as f32).ceil() as usize;
        let f0 = note.f0 * prof.root;
        let f1 = if note.f1 > 0.0 {
            (note.f1 * prof.root / f0).powf(prof.glide) * f0
        } else {
            f0
        };
        let attack = (0.004_f32).min(dur * 0.25);
        let release = (dur * 0.28).clamp(0.012, 0.09);
        let mut phase = 0.0_f32;
        let mut noise_state: u32 = 0x9e37_79b9u32.wrapping_mul(ni as u32 + 11);
        for i in 0..len {
            let t = i as f32 / SAMPLE_RATE as f32;
            let u = (t / dur).clamp(0.0, 1.0);
            // Exponential frequency glide plus optional pack chirp.
            let mut freq = f0 * (f1 / f0).powf(u);
            if prof.chirp > 0.0 {
                freq *= 1.0 + (prof.chirp - 1.0) * u;
            }
            phase += std::f32::consts::TAU * freq / SAMPLE_RATE as f32;
            if phase > std::f32::consts::TAU * 64.0 {
                phase -= std::f32::consts::TAU * 64.0;
            }
            let mut s = 0.0_f32;
            for (h, amp) in prof.partials.iter().enumerate() {
                if *amp > 0.0 {
                    s += amp * (phase * (h as f32 + 1.0)).sin();
                }
            }
            if prof.noise > 0.0 {
                noise_state = noise_state
                    .wrapping_mul(1664525)
                    .wrapping_add(1013904223);
                let rnd = ((noise_state >> 8) as f32 / 16_777_216.0) * 2.0 - 1.0;
                // Short initial click (about 18 ms) for the mechanical pack.
                let env_noise = (-t * 62.0).exp();
                s += rnd * prof.noise * env_noise * 2.4;
            }
            let env = if t < attack {
                t / attack
            } else {
                (-(t - attack) * prof.decay / dur).exp()
            };
            let rel = ((dur - t) / release).clamp(0.0, 1.0);
            let pos = start + i;
            if pos < buf.len() {
                buf[pos] += s * env * rel * note.gain;
            }
        }
    }

    let mut out = Vec::with_capacity(total);
    for x in buf {
        let shaped = (x * vol).tanh() * 0.86;
        out.push((shaped.clamp(-1.0, 1.0) * 32767.0) as i16);
    }
    out
}

fn write_wav(path: &Path, samples: &[i16]) -> std::io::Result<()> {
    let data_len = (samples.len() * 2) as u32;
    let mut b = Vec::with_capacity(44 + samples.len() * 2);
    b.extend_from_slice(b"RIFF");
    b.extend_from_slice(&(36 + data_len).to_le_bytes());
    b.extend_from_slice(b"WAVE");
    b.extend_from_slice(b"fmt ");
    b.extend_from_slice(&16u32.to_le_bytes());
    b.extend_from_slice(&1u16.to_le_bytes()); // PCM
    b.extend_from_slice(&1u16.to_le_bytes()); // mono
    b.extend_from_slice(&SAMPLE_RATE.to_le_bytes());
    b.extend_from_slice(&(SAMPLE_RATE * 2).to_le_bytes());
    b.extend_from_slice(&2u16.to_le_bytes());
    b.extend_from_slice(&16u16.to_le_bytes());
    b.extend_from_slice(b"data");
    b.extend_from_slice(&data_len.to_le_bytes());
    for s in samples {
        b.extend_from_slice(&s.to_le_bytes());
    }
    std::fs::write(path, b)
}

/// Generate every cue of `pack` for `volume` if the cache folder is missing.
pub fn prewarm(pack: &str, volume: u8) {
    let dir = cache_dir(pack, volume);
    if dir.join(".ok").is_file() {
        return;
    }
    if std::fs::create_dir_all(&dir).is_err() {
        return;
    }
    let prof = profile(pack);
    for sfx in [
        Sfx::Launch,
        Sfx::NewChat,
        Sfx::Send,
        Sfx::Done,
        Sfx::Receive,
        Sfx::Toggle,
        Sfx::Open,
        Sfx::Close,
        Sfx::Error,
        Sfx::Theme,
        Sfx::Star,
        Sfx::Click,
        Sfx::Preview,
        Sfx::Fly,
        Sfx::Land,
    ] {
        let samples = synth(cue_notes(sfx), &prof, volume);
        let _ = write_wav(&dir.join(format!("{}.wav", sfx.file())), &samples);
    }
    for mood in [
        "happy", "joy", "excited", "sleepy", "offended", "curious",
    ] {
        let (name, notes) = pet_notes(mood);
        let samples = synth(notes, &prof, volume);
        let _ = write_wav(&dir.join(format!("{name}.wav")), &samples);
    }
    let _ = std::fs::write(dir.join(".ok"), b"DR1XXCode LUMINA sounds");
}

#[cfg(windows)]
fn play_file(path: &Path) {
    use std::os::windows::ffi::OsStrExt;
    #[link(name = "winmm")]
    extern "system" {
        fn PlaySoundW(psz_sound: *const u16, hmod: *mut core::ffi::c_void, fdw_sound: u32) -> i32;
    }
    const SND_ASYNC: u32 = 0x0001;
    const SND_NODEFAULT: u32 = 0x0002;
    const SND_FILENAME: u32 = 0x0002_0000;
    let wide: Vec<u16> = path
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    unsafe {
        PlaySoundW(
            wide.as_ptr(),
            std::ptr::null_mut(),
            SND_FILENAME | SND_ASYNC | SND_NODEFAULT,
        );
    }
}

static LAST_PLAY: Mutex<Option<std::time::Instant>> = Mutex::new(None);

fn throttle(gap_ms: u64) -> bool {
    let Ok(mut guard) = LAST_PLAY.lock() else {
        return true;
    };
    let now = std::time::Instant::now();
    if let Some(last) = *guard {
        if now.duration_since(last) < std::time::Duration::from_millis(gap_ms) {
            return false;
        }
    }
    *guard = Some(now);
    true
}

/// Play a UI cue. Silent no-op on non-Windows targets or when volume is 0.
pub fn play(pack: &str, sfx: Sfx, volume: u8) {
    if volume == 0 {
        return;
    }
    #[cfg(windows)]
    {
        let gap = match sfx {
            Sfx::Launch | Sfx::Preview => 0,
            Sfx::Error | Sfx::Done => 90,
            _ => 34,
        };
        if gap > 0 && !throttle(gap) {
            return;
        }
        prewarm(pack, volume);
        let file = cache_dir(pack, volume).join(format!("{}.wav", sfx.file()));
        play_file(&file);
    }
    #[cfg(not(windows))]
    {
        let _ = (pack, sfx);
    }
}

/// Play the star companion's motif for a pet emotion ("happy", "joy", ...).
pub fn play_pet(pack: &str, emotion: &str, volume: u8) {
    if volume == 0 {
        return;
    }
    #[cfg(windows)]
    {
        if !throttle(70) {
            return;
        }
        prewarm(pack, volume);
        let (name, _) = pet_notes(emotion);
        let file = cache_dir(pack, volume).join(format!("{name}.wav"));
        play_file(&file);
    }
    #[cfg(not(windows))]
    {
        let _ = (pack, emotion);
    }
}
