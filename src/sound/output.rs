//! WASAPI via CPAL. Device management and synthesis are confined to one worker.
//! The output callback only reads prepared PCM and mixes into CPAL's own buffer.
use super::*;
use cpal::{
    traits::{DeviceTrait, HostTrait, StreamTrait},
    FromSample, SampleFormat, SizedSample,
};
use crossbeam_queue::ArrayQueue;
use std::{
    collections::HashMap,
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc::{sync_channel, SyncSender},
        Arc, OnceLock,
    },
    time::{Duration, Instant},
};

enum Command {
    Warm(&'static str),
    Stop,
    Cue {
        pack: &'static str,
        id: &'static str,
        notes: &'static [Note],
        gain: f32,
        at: Instant,
    },
}

fn post(cmd: Command) {
    static TX: OnceLock<SyncSender<Command>> = OnceLock::new();
    if matches!(cmd, Command::Stop) && TX.get().is_none() {
        return;
    }
    let tx = TX.get_or_init(|| {
        let (tx, rx) = sync_channel(32);
        let _ = std::thread::Builder::new()
            .name("ui-audio".into())
            .spawn(move || {
                let mut player = None;
                let mut last: Option<(&str, Instant)> = None;
                while let Ok(cmd) = rx.recv() {
                    if matches!(cmd, Command::Stop) {
                        player = None;
                        last = None;
                        continue;
                    }
                    if player
                        .as_ref()
                        .is_none_or(|out: &Output| out.failed.load(Ordering::Relaxed))
                    {
                        player = Output::open().ok();
                    }
                    let Some(out) = &mut player else { continue };
                    match cmd {
                        Command::Warm(pack) => {
                            for sfx in [
                                Sfx::Launch,
                                Sfx::Open,
                                Sfx::Close,
                                Sfx::Click,
                                Sfx::Toggle,
                                Sfx::Send,
                                Sfx::Done,
                            ] {
                                out.samples(pack, sfx.key(), cue_notes(sfx));
                            }
                        }
                        Command::Cue {
                            pack,
                            id,
                            notes,
                            gain,
                            at,
                        } => {
                            if last.is_some_and(|(prev, t)| {
                                prev == id && at.saturating_duration_since(t) < Duration::from_millis(36)
                            }) {
                                continue;
                            }
                            let samples = out.samples(pack, id, notes);
                            if at.elapsed() > Duration::from_millis(120)
                                && !matches!(id, "error" | "done" | "preview" | "launch")
                            {
                                continue;
                            }
                            last = Some((id, at));
                            let _ = out.pending.push(Voice {
                                samples,
                                pos: 0,
                                gain,
                            });
                        }
                        Command::Stop => unreachable!(),
                    }
                }
            });
        tx
    });
    let _ = tx.try_send(cmd);
}

pub(super) fn configure(pack: &'static str, enabled: bool, volume: u8) {
    post(if enabled && volume > 0 {
        Command::Warm(pack)
    } else {
        Command::Stop
    });
}

pub(super) fn play(pack: &'static str, id: &'static str, notes: &'static [Note], volume: u8) {
    if volume == 0 {
        return;
    }
    let gain = (volume.min(100) as f32 / 100.).powf(1.55);
    post(Command::Cue {
        pack,
        id,
        notes,
        gain,
        at: Instant::now(),
    });
}

struct Voice {
    samples: Arc<[f32]>,
    pos: usize,
    gain: f32,
}

#[derive(Default)]
struct Mixer {
    voices: [Option<Voice>; 6],
}

impl Mixer {
    fn render<T: SizedSample + FromSample<f32>>(
        &mut self,
        pending: &ArrayQueue<Voice>,
        data: &mut [T],
        channels: usize,
    ) {
        // A full pool drops excess clicks, never queues them behind long sounds.
        for _ in 0..pending.capacity() {
            let Some(voice) = pending.pop() else { break };
            if let Some(empty) = self.voices.iter_mut().find(|v| v.is_none()) {
                *empty = Some(voice);
            }
        }
        if self.voices.iter().all(Option::is_none) {
            data.fill(T::EQUILIBRIUM);
            return;
        }
        for frame in data.chunks_exact_mut(channels) {
            let mut sum = 0.;
            for slot in &mut self.voices {
                let Some(v) = slot else { continue };
                sum += v.samples[v.pos] * v.gain;
                v.pos += 1;
                if v.pos == v.samples.len() {
                    *slot = None;
                }
            }
            frame.fill(T::EQUILIBRIUM);
            frame[..channels.min(2)].fill(T::from_sample(sum.clamp(-0.97, 0.97)));
        }
    }
}

struct Output {
    // Drop the stream before the sample bank so the audio callback never has
    // to free the underlying sample storage.
    _stream: cpal::Stream,
    pending: Arc<ArrayQueue<Voice>>,
    failed: Arc<AtomicBool>,
    rate: u32,
    bank: HashMap<(&'static str, &'static str), Arc<[f32]>>,
}

impl Output {
    fn samples(&mut self, pack: &'static str, id: &'static str, notes: &'static [Note]) -> Arc<[f32]> {
        self.bank
            .entry((pack, id))
            .or_insert_with(|| synth(notes, &profile(pack), self.rate).into())
            .clone()
    }

    fn open() -> Result<Self, Box<dyn std::error::Error>> {
        let device = cpal::default_host()
            .default_output_device()
            .ok_or("no output device")?;
        let config = device.default_output_config()?;
        match config.sample_format() {
            SampleFormat::F32 => Self::start::<f32>(&device, &config.config()),
            SampleFormat::I16 => Self::start::<i16>(&device, &config.config()),
            SampleFormat::I32 => Self::start::<i32>(&device, &config.config()),
            SampleFormat::U16 => Self::start::<u16>(&device, &config.config()),
            _ => Err("unsupported sample format".into()),
        }
    }

    fn start<T: SizedSample + FromSample<f32>>(
        device: &cpal::Device,
        cfg: &cpal::StreamConfig,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        let failed = Arc::new(AtomicBool::new(false));
        let flag = failed.clone();
        let pending = Arc::new(ArrayQueue::new(12));
        let queue = pending.clone();
        let channels = cfg.channels as usize;
        let mut mixer = Mixer::default();
        let stream = device.build_output_stream(
            cfg,
            move |data: &mut [T], _| mixer.render(&queue, data, channels),
            move |_| flag.store(true, Ordering::Relaxed),
            None,
        )?;
        stream.play()?;
        Ok(Self {
            _stream: stream,
            pending,
            failed,
            rate: cfg.sample_rate.0,
            bank: HashMap::new(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn overlapping_clicks_keep_the_previous_release() {
        let mut mixer = Mixer::default();
        let queue = ArrayQueue::new(2);
        let play = || {
            assert!(queue
                .push(Voice {
                    samples: Arc::from([0.4, 0.2, 0.1]),
                    pos: 0,
                    gain: 0.5
                })
                .is_ok())
        };
        play();
        let mut first = [0_f32; 2];
        mixer.render(&queue, &mut first, 2);
        assert_eq!(first, [0.2, 0.2]);
        play();
        let mut rest = [0_f32; 4];
        mixer.render(&queue, &mut rest, 1);
        assert_eq!(rest, [0.3, 0.15, 0.05, 0.]);
    }

    #[test]
    #[ignore = "requires a Windows output device; sends silence only"]
    fn silent_device_smoke() {
        let mut out = Output::open().expect("default audio device");
        let clip = out.samples("crystal", "click", &CUE_CLICK);
        let mut times = Vec::new();
        for _ in 0..24 {
            let at = Instant::now();
            assert!(out
                .pending
                .push(Voice {
                    samples: clip.clone(),
                    pos: 0,
                    gain: 0.
                })
                .is_ok());
            while !out.pending.is_empty() && at.elapsed() < Duration::from_secs(1) {
                std::thread::sleep(Duration::from_millis(1));
            }
            assert!(out.pending.is_empty() && !out.failed.load(Ordering::Relaxed));
            times.push(at.elapsed().as_micros());
        }
        times.sort_unstable();
        println!(
            "audio: {} Hz, 24 silent submissions, callback pickup median {} us, max {} us",
            out.rate, times[12], times[23]
        );
    }
}
