// DR1XXCode LUMINA — synthesized UI sound engine.
//
// Every cue is a short, soft mallet/bell motif rendered to 16-bit mono PCM
// WAV at 44.1 kHz and cached in %APPDATA%\DR1XXCode\sounds\<pack>-v<ver>-<vol>\.
// Playback on Windows uses winmm PlaySoundW (async, file based) so the UI never
// blocks; other platforms stay silent. No external crates or audio assets.
//
// Sound design notes (v3):
//   * raised-cosine attack and cosine release -> zero slope at both ends, so
//     no clicks or hard starts;
//   * upper partials decay faster than the fundamental -> a glassy "ping"
//     that settles into a warm tone instead of a harsh square-ish buzz;
//   * notes live in the C major pentatonic register (C5..C6) with only a
//     whisper of high shimmer;
//   * a short feedback-free echo tail gives air to crystalline packs;
//   * the mix is peak-safe (no tanh drive) and the master gain follows the
//     volume slider on a gentle curve.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// Bump to invalidate cached WAV files after changing the synth recipes.
pub const CUE_VERSION: u32 = 3;
const SAMPLE_RATE: u32 = 44_100;
const TAU: f32 = std::f32::consts::TAU;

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

// C major pentatonic across C5..C6 (523, 587, 659, 784, 880, 1047, 1319, 1568).
const C5: f32 = 523.25;
const D5: f32 = 587.33;
const E5: f32 = 659.25;
const G5: f32 = 783.99;
const A5: f32 = 880.0;
const C6: f32 = 1046.5;
const E6: f32 = 1318.51;
const G6: f32 = 1567.98;

const CUE_CLICK: [Note; 1] = [n(A5, 0.0, 0.0, 52.0, 0.55)];
const CUE_TOGGLE: [Note; 2] = [
    n(G5, 0.0, 0.0, 64.0, 0.50),
    n(C6, 0.0, 44.0, 110.0, 0.34),
];
const CUE_OPEN: [Note; 1] = [n(C5, E5, 0.0, 140.0, 0.50)];
const CUE_CLOSE: [Note; 1] = [n(E5, 440.0, 0.0, 130.0, 0.46)];
const CUE_NEW_CHAT: [Note; 2] = [
    n(D5, 0.0, 0.0, 120.0, 0.46),
    n(A5, 0.0, 78.0, 200.0, 0.40),
];
const CUE_SEND: [Note; 2] = [
    n(C5, G5, 0.0, 130.0, 0.46),
    n(G5, C6, 62.0, 140.0, 0.26),
];
const CUE_RECEIVE: [Note; 2] = [
    n(E5, 0.0, 0.0, 160.0, 0.42),
    n(A5, 0.0, 100.0, 250.0, 0.36),
];
const CUE_DONE: [Note; 4] = [
    n(C5, 0.0, 0.0, 250.0, 0.40),
    n(E5, 0.0, 68.0, 280.0, 0.36),
    n(G5, 0.0, 136.0, 330.0, 0.34),
    n(C6, 0.0, 204.0, 460.0, 0.26),
];
const CUE_THEME: [Note; 3] = [
    n(440.0, 0.0, 0.0, 190.0, 0.40),
    n(E5, 0.0, 64.0, 220.0, 0.36),
    n(A5, 0.0, 132.0, 300.0, 0.30),
];
const CUE_ERROR: [Note; 2] = [
    n(246.94, 0.0, 0.0, 170.0, 0.52),
    n(196.0, 0.0, 128.0, 260.0, 0.48),
];
const CUE_STAR: [Note; 3] = [
    n(C6, 0.0, 0.0, 120.0, 0.36),
    n(E6, 0.0, 56.0, 170.0, 0.27),
    n(G6, 0.0, 112.0, 250.0, 0.18),
];
const CUE_PREVIEW: [Note; 6] = [
    n(C5, 0.0, 0.0, 190.0, 0.32),
    n(D5, 0.0, 74.0, 190.0, 0.30),
    n(E5, 0.0, 148.0, 200.0, 0.30),
    n(G5, 0.0, 222.0, 240.0, 0.30),
    n(C6, 0.0, 296.0, 380.0, 0.28),
    n(G6, 0.0, 380.0, 360.0, 0.10),
];
// Star flight: a feather-light rising shimmer for take-off / gliding.
const CUE_FLY: [Note; 4] = [
    n(C5, G5, 0.0, 320.0, 0.28),
    n(G5, C6, 54.0, 280.0, 0.18),
    n(E6, 0.0, 150.0, 200.0, 0.09),
    n(G6, 0.0, 210.0, 190.0, 0.05),
];
// Star landing: a mellow two-note settle with a crystal shimmer on top.
const CUE_LAND: [Note; 4] = [
    n(G5, 0.0, 0.0, 150.0, 0.34),
    n(C6, 0.0, 72.0, 220.0, 0.30),
    n(E6, 0.0, 140.0, 280.0, 0.16),
    n(G6, 0.0, 190.0, 220.0, 0.06),
];
const CUE_LAUNCH: [Note; 5] = [
    n(C5, 0.0, 0.0, 240.0, 0.32),
    n(E5, 0.0, 92.0, 270.0, 0.30),
    n(G5, 0.0, 184.0, 300.0, 0.28),
    n(C6, 0.0, 276.0, 420.0, 0.26),
    n(G6, 0.0, 356.0, 460.0, 0.10),
];

const PET_JOY: [Note; 3] = [
    n(G5, 0.0, 0.0, 110.0, 0.38),
    n(C6, 0.0, 74.0, 120.0, 0.34),
    n(E6, 0.0, 148.0, 220.0, 0.30),
];
const PET_EXCITED: [Note; 4] = [
    n(E5, 0.0, 0.0, 80.0, 0.36),
    n(A5, 0.0, 58.0, 90.0, 0.32),
    n(C6, 0.0, 116.0, 110.0, 0.30),
    n(E6, 0.0, 174.0, 190.0, 0.24),
];
const PET_SLEEPY: [Note; 2] = [
    n(329.63, 0.0, 0.0, 300.0, 0.38),
    n(261.63, 0.0, 210.0, 360.0, 0.34),
];
const PET_OFFENDED: [Note; 2] = [
    n(220.0, 0.0, 0.0, 160.0, 0.46),
    n(174.61, 0.0, 130.0, 220.0, 0.40),
];
const PET_CURIOUS: [Note; 2] = [
    n(D5, 0.0, 0.0, 110.0, 0.36),
    n(A5, 0.0, 92.0, 210.0, 0.32),
];
const PET_HAPPY: [Note; 2] = [
    n(E5, 0.0, 0.0, 110.0, 0.38),
    n(G5, 0.0, 88.0, 190.0, 0.33),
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
    /// Additive partial amplitudes for partials 1..=4.
    partials: [f32; 4],
    /// Frequency ratio of each partial (slightly inharmonic = glassy).
    ratios: [f32; 4],
    /// How strongly pitch glides are applied (bubble > 1, mechanical < 1).
    glide: f32,
    /// Deterministic noise transient (mechanical).
    noise: f32,
    /// Higher = faster decay of the body.
    decay: f32,
    /// Extra upward chirp (bubble).
    chirp: f32,
    /// Soft attack / minimum release in milliseconds.
    attack_ms: f32,
    /// Echo time (ms) and wet amount for the small room tail.
    echo_ms: f32,
    echo_mix: f32,
}

fn profile(pack: &str) -> Profile {
    match pack {
        "velvet" | "soft" => Profile {
            root: 0.84,
            amp: 0.95,
            partials: [1.0, 0.16, 0.04, 0.0],
            ratios: [1.0, 2.0, 3.0, 4.0],
            glide: 0.8,
            noise: 0.0,
            decay: 3.0,
            chirp: 0.0,
            attack_ms: 7.0,
            echo_ms: 118.0,
            echo_mix: 0.12,
        },
        "bubble" => Profile {
            root: 1.06,
            amp: 0.86,
            partials: [1.0, 0.08, 0.0, 0.0],
            ratios: [1.0, 2.0, 3.0, 4.0],
            glide: 1.0,
            noise: 0.0,
            decay: 5.2,
            chirp: 1.42,
            attack_ms: 3.0,
            echo_ms: 68.0,
            echo_mix: 0.10,
        },
        "digital" => Profile {
            root: 0.96,
            amp: 0.80,
            partials: [1.0, 0.0, 0.26, 0.08],
            ratios: [1.0, 2.0, 3.0, 4.0],
            glide: 1.0,
            noise: 0.0,
            decay: 5.6,
            chirp: 0.0,
            attack_ms: 2.5,
            echo_ms: 74.0,
            echo_mix: 0.14,
        },
        "mechanical" => Profile {
            root: 0.82,
            amp: 0.82,
            partials: [1.0, 0.22, 0.18, 0.05],
            ratios: [1.0, 2.0, 3.0, 4.0],
            glide: 0.4,
            noise: 0.42,
            decay: 6.4,
            chirp: 0.0,
            attack_ms: 2.0,
            echo_ms: 52.0,
            echo_mix: 0.08,
        },
        "arcade" => Profile {
            root: 1.10,
            amp: 0.78,
            partials: [1.0, 0.20, 0.09, 0.03],
            ratios: [1.0, 2.0, 3.0, 4.0],
            glide: 1.0,
            noise: 0.0,
            decay: 4.8,
            chirp: 0.0,
            attack_ms: 2.5,
            echo_ms: 84.0,
            echo_mix: 0.12,
        },
        // "crystal" and anything unknown.
        _ => Profile {
            root: 1.0,
            amp: 0.92,
            partials: [1.0, 0.28, 0.12, 0.05],
            ratios: [1.0, 2.0, 3.01, 4.2],
            glide: 1.0,
            noise: 0.0,
            decay: 3.6,
            chirp: 0.0,
            attack_ms: 4.5,
            echo_ms: 96.0,
            echo_mix: 0.18,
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
    let sr = SAMPLE_RATE as f32;
    let tail_ms = 30.0 + prof.echo_ms * 2.1;
    let total = ((end_ms + tail_ms) / 1000.0 * sr).ceil() as usize;
    let mut buf = vec![0.0_f32; total];

    for (ni, note) in notes.iter().enumerate() {
        let start = (note.at / 1000.0 * sr).round() as usize;
        let dur = (note.dur / 1000.0).max(0.03);
        let len = (dur * sr).ceil() as usize;
        let f0 = (note.f0 * prof.root).clamp(40.0, 6000.0);
        let f1 = if note.f1 > 0.0 {
            let k = (note.f1 * prof.root / f0).max(0.05);
            f0 * k.powf(prof.glide)
        } else {
            f0
        };
        let attack = (prof.attack_ms / 1000.0).min(dur * 0.35).max(0.0008);
        let release = (dur * 0.42).clamp(0.02, 0.16).min(dur * 0.6);
        let mut phase = 0.0_f32;
        let mut noise_state: u32 = (0x9e37_79b9u32.wrapping_mul(ni as u32 + 7)) | 1;
        let mut noise_lp = 0.0_f32;
        for i in 0..len {
            let t = i as f32 / sr;
            let u = (t / dur).clamp(0.0, 1.0);
            // Exponential pitch glide plus optional pack chirp.
            let mut freq = f0 * (f1 / f0).powf(u);
            if prof.chirp > 0.0 {
                freq *= 1.0 + (prof.chirp - 1.0) * u.powf(0.7);
            }
            phase += TAU * freq / sr;
            let body = (-u * prof.decay).exp();
            let mut s = prof.partials[0] * phase.sin();
            for h in 1..4 {
                let amp = prof.partials[h];
                if amp > 0.0 {
                    // Upper partials die away faster: the note starts glassy
                    // and settles into a pure, warm fundamental.
                    let hd = (-u * prof.decay * (0.35 + 0.45 * h as f32)).exp();
                    s += amp * hd * (phase * prof.ratios[h]).sin();
                }
            }
            s *= body;
            if prof.noise > 0.0 {
                noise_state = noise_state
                    .wrapping_mul(1664525)
                    .wrapping_add(1013904223);
                let rnd = ((noise_state >> 9) as f32 / 4_194_304.0) * 2.0 - 1.0;
                // One-pole low-pass takes the hard edge off the noise tick.
                noise_lp += (rnd - noise_lp) * 0.35;
                let env_noise = (-t * 90.0).exp() * (t / 0.0015).min(1.0);
                s += noise_lp * prof.noise * env_noise * 1.5;
            }
            // Raised-cosine attack and release: zero slope at both ends.
            let att = if t < attack {
                0.5 - 0.5 * (std::f32::consts::PI * t / attack).cos()
            } else {
                1.0
            };
            let rem = dur - t;
            let rel = if rem < release {
                let r = (rem / release).clamp(0.0, 1.0);
                0.5 - 0.5 * (std::f32::consts::PI * r).cos()
            } else {
                1.0
            };
            let pos = start + i;
            if pos < buf.len() {
                buf[pos] += s * att * rel * note.gain;
            }
        }
    }

    // Small room tail: two soft echo taps of the dry signal.
    if prof.echo_mix > 0.0 && prof.echo_ms > 0.0 {
        let d = (prof.echo_ms / 1000.0 * sr).round() as usize;
        let dry = buf.clone();
        for (i, v) in dry.iter().enumerate() {
            if *v == 0.0 {
                continue;
            }
            if i + d < buf.len() {
                buf[i + d] += v * prof.echo_mix;
            }
            let d2 = d * 2;
            if i + d2 < buf.len() {
                buf[i + d2] += v * prof.echo_mix * prof.echo_mix * 0.7;
            }
        }
    }

    // Cosine fade-out over the last 12 ms guards against end clicks.
    let fade = ((0.012 * sr) as usize).min(total);
    for i in 0..fade {
        let g = i as f32 / fade as f32;
        let j = total - 1 - i;
        buf[j] *= 0.5 - 0.5 * (std::f32::consts::PI * g).cos();
    }

    let peak = buf.iter().fold(0.0_f32, |m, x| m.max(x.abs()));
    if peak <= 1e-6 {
        return vec![0; total];
    }
    // Keep quiet cues quiet, only shaving peaks that would otherwise clip.
    let headroom = 0.9 / peak.max(0.85);
    let master = (volume.min(100) as f32 / 100.0).powf(1.55) * 0.82 * prof.amp;
    let gain = headroom * master;
    let mut out = Vec::with_capacity(total);
    for x in buf {
        let v = (x * gain).clamp(-0.97, 0.97);
        out.push((v * 32767.0).round() as i16);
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
    let _ = std::fs::write(dir.join(".ok"), b"DR1XXCode LUMINA sounds v3");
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
