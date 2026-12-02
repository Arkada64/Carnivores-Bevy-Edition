//! Turns the recordings dropped in `Sounds/` into the beds and thunder rolls the
//! game plays, once, offline.
//!
//! The originals ship no weather sound of their own, so the beds are whatever
//! was supplied here. This tool does the boring parts a recording needs before
//! it can loop in a hunt:
//!
//! * trims the silence at each end,
//! * cuts a loop and crossfades its tail into its head, so the seam is not a
//!   click (a recording almost never starts and ends on the same sample),
//! * evens the level, so rain and a blizzard sit together whatever they were
//!   mastered at,
//! * and for thunder, bakes the near, middle and far rolls: distance is a
//!   low-pass and a little pitch, which cannot be done to a playing sound here.
//!
//! Run it with `cargo run --bin bake_weather` — or point it at another folder,
//! `cargo run --bin bake_weather -- D:/Sounds`. It reads `Rain.*`,
//! `Blizzard.*` (or `Snow.*`), `Thunder01.*` and `Thunder02.*` in wav, mp3 or
//! ogg, and writes `assets/audio/weather/*.wav`. A file it cannot find is
//! simply skipped.
//!
//! The snow bed is made from the rain when no `Snow` recording is supplied:
//! the same hiss with the top taken off and the level dropped, which is what
//! snow sounds like against rain on leaves.

use std::path::{Path, PathBuf};

use hound::{SampleFormat, WavSpec, WavWriter};
use rodio::{Decoder, Source};

/// Decoded audio, interleaved.
#[derive(Clone)]
struct Audio {
    samples: Vec<f32>,
    channels: usize,
    rate: u32,
}

impl Audio {
    fn frames(&self) -> usize {
        self.samples.len() / self.channels
    }

    fn seconds(&self) -> f32 {
        self.frames() as f32 / self.rate as f32
    }
}

fn main() {
    if let Err(error) = run() {
        eprintln!("bake_weather: {error}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), String> {
    // The recordings usually sit in the project's `Sounds/`; the argument is
    // for a folder elsewhere on the machine.
    let source = std::env::args()
        .nth(1)
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("Sounds"));
    let source = source.as_path();
    let out = Path::new("assets/audio/weather");
    std::fs::create_dir_all(out).map_err(|e| format!("{}: {e}", out.display()))?;

    // --- beds -------------------------------------------------------------
    let rain = find(source, "rain");
    let mut rain_bed = None;
    if let Some(path) = &rain {
        let audio = level(loop_bed(read(path)?, 24.0, 1.5), 0.10);
        write(&out.join("rain.wav"), &audio)?;
        println!("rain      <- {} ({:.1} s loop)", name(path), audio.seconds());
        rain_bed = Some(audio);
    }

    let blizzard = find(source, "blizzard");
    let mut blizzard_bed = None;
    if let Some(path) = &blizzard {
        let audio = level(loop_bed(read(path)?, 24.0, 1.5), 0.10);
        write(&out.join("blizzard.wav"), &audio)?;
        println!(
            "blizzard  <- {} ({:.1} s loop)",
            name(path),
            audio.seconds()
        );
        blizzard_bed = Some(audio);
    }

    // Snow: the supplied recording if there is one, otherwise the rain with
    // its top taken off and its level down — and with neither, the blizzard
    // itself, muffled and hushed, which is a snowfall's hush.
    let snow = find(source, "snow");
    if let Some(path) = &snow {
        let audio = level(loop_bed(read(path)?, 24.0, 1.5), 0.07);
        write(&out.join("snow.wav"), &audio)?;
        println!("snow      <- {}", name(path));
    } else if let Some((bed, path)) = rain_bed
        .as_ref()
        .map(|bed| (bed, &rain))
        .or_else(|| blizzard_bed.as_ref().map(|bed| (bed, &blizzard)))
    {
        let hush = if rain.is_some() { 2200.0 } else { 900.0 };
        let audio = level(lowpass(bed.clone(), hush, 2), 0.055);
        write(&out.join("snow.wav"), &audio)?;
        println!(
            "snow      <- {} (muffled, hushed)",
            path.as_ref().map_or_else(|| "?".to_string(), |p| name(p))
        );
    }

    // --- thunder ----------------------------------------------------------
    let mut found = 0;
    for (slot, wanted) in ["thunder01", "thunder02"].iter().enumerate() {
        let Some(path) = find(source, wanted) else {
            continue;
        };
        let number = slot + 1;

        // Near: the recording itself, only trimmed and levelled.
        let near = normalise(trim(read(&path)?), 0.95);
        write(&out.join(format!("thunder{number}_near.wav")), &near)?;

        // Middle: the top gone, a shade deeper, softer.
        let mid = normalise(lowpass(pitch(trim(read(&path)?), 0.98), 1500.0, 2), 0.86);
        write(&out.join(format!("thunder{number}_mid.wav")), &mid)?;

        // Far: distance keeps little but the low end, and slows it slightly.
        let far = normalise(lowpass(pitch(trim(read(&path)?), 0.93), 460.0, 3), 0.70);
        write(&out.join(format!("thunder{number}_far.wav")), &far)?;

        println!("thunder{number}  <- {} (+ mid, far)", name(&path));
        found += 1;
    }
    if found == 0 {
        println!("thunder   <- none (drop Sounds/Thunder01.* and Thunder02.*)");
    }
    Ok(())
}

/// The first `Sounds/<name>.<ext>` that exists, case-insensitively.
fn find(dir: &Path, name: &str) -> Option<PathBuf> {
    let entries = std::fs::read_dir(dir).ok()?;
    let mut best: Option<(u8, PathBuf)> = None;
    for entry in entries.flatten() {
        let path = entry.path();
        let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
            continue;
        };
        if !stem.eq_ignore_ascii_case(name) {
            continue;
        }
        let rank = match path.extension().and_then(|e| e.to_str()).unwrap_or("") {
            e if e.eq_ignore_ascii_case("wav") => 0,
            e if e.eq_ignore_ascii_case("ogg") => 1,
            e if e.eq_ignore_ascii_case("mp3") => 2,
            _ => 3,
        };
        if rank < 3 && best.as_ref().is_none_or(|(r, _)| rank < *r) {
            best = Some((rank, path));
        }
    }
    best.map(|(_, path)| path)
}

fn name(path: &Path) -> String {
    path.file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("?")
        .to_string()
}

fn read(path: &Path) -> Result<Audio, String> {
    let file = std::fs::File::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let decoder = Decoder::try_from(file).map_err(|e| format!("{}: {e}", path.display()))?;
    let channels = decoder.channels().get() as usize;
    let rate = decoder.sample_rate().get();
    let samples: Vec<f32> = decoder.collect();
    if samples.is_empty() {
        return Err(format!("{}: decoded to nothing", path.display()));
    }
    Ok(Audio {
        samples,
        channels: channels.max(1),
        rate: rate.max(8000),
    })
}

fn write(path: &Path, audio: &Audio) -> Result<(), String> {
    let spec = WavSpec {
        channels: audio.channels as u16,
        sample_rate: audio.rate,
        bits_per_sample: 16,
        sample_format: SampleFormat::Int,
    };
    let mut writer = WavWriter::create(path, spec).map_err(|e| format!("{}: {e}", path.display()))?;
    for sample in &audio.samples {
        let value = (sample.clamp(-1.0, 1.0) * i16::MAX as f32) as i16;
        writer
            .write_sample(value)
            .map_err(|e| format!("{}: {e}", path.display()))?;
    }
    writer
        .finalize()
        .map_err(|e| format!("{}: {e}", path.display()))
}

/// The recording with the silence at either end taken off, keeping a short pad.
fn trim(audio: Audio) -> Audio {
    let channels = audio.channels;
    let frames = audio.frames();
    let peak = audio.samples.iter().fold(0.0f32, |p, s| p.max(s.abs()));
    if peak <= 1e-5 || frames == 0 {
        return audio;
    }
    let floor = peak * 0.01;
    let loud = |frame: usize| {
        (0..channels).any(|c| audio.samples[frame * channels + c].abs() > floor)
    };
    let first = (0..frames).find(|&f| loud(f)).unwrap_or(0);
    let last = (0..frames).rev().find(|&f| loud(f)).unwrap_or(frames - 1);
    let pad = (audio.rate as usize / 50).max(1);
    let start = first.saturating_sub(pad);
    let end = (last + pad).min(frames - 1);
    Audio {
        samples: audio.samples[start * channels..=(end * channels + channels - 1)].to_vec(),
        channels,
        rate: audio.rate,
    }
}

/// A seamless loop of `seconds` made by playing the recording's tail into its
/// head across `fade` seconds, so the wrap is not a step and not a gap.
fn loop_bed(audio: Audio, seconds: f32, fade: f32) -> Audio {
    let channels = audio.channels;
    let rate = audio.rate;
    let total = audio.frames();
    let mut body = (seconds * rate as f32) as usize;
    let fade = ((fade * rate as f32) as usize).max(1);
    // A recording shorter than the wanted loop plays whole, with the tail
    // folded into its head as far as it reaches.
    if total < body + fade {
        body = total.saturating_sub(fade);
    }
    if body <= fade {
        let mut samples = audio.samples;
        let fade = body.min(samples.len() / channels.max(1));
        for i in 0..fade {
            let t = i as f32 / fade as f32;
            for c in 0..channels {
                samples[i * channels + c] *= t;
            }
        }
        return Audio {
            samples,
            channels,
            rate,
        };
    }
    let mut samples = audio.samples[..body * channels].to_vec();
    // Equal-power blend of the head with the tail that would have followed it.
    for i in 0..fade {
        let t = i as f32 / fade as f32;
        let head = (t * std::f32::consts::FRAC_PI_2).sin();
        let tail = ((1.0 - t) * std::f32::consts::FRAC_PI_2).cos();
        for c in 0..channels {
            samples[i * channels + c] = audio.samples[i * channels + c] * head
                + audio.samples[(body + i) * channels + c] * tail;
        }
    }
    Audio {
        samples,
        channels,
        rate,
    }
}

/// Levels a bed to `target` by the body of the sound rather than its peaks, and
/// eases off whatever the raise pushed over the top.
///
/// A rain recording is rain and droplets: the whole-file RMS sits about thirty
/// decibels under the peaks, so levelling to the RMS either clips the droplets
/// or — with the headroom they need — leaves the bed at −31 dBFS, a whisper
/// under a blizzard that measured −20. The body of the sound is the
/// ninety-fifth percentile of its short-term level, which is what the ear
/// hears, and matching that puts rain and blizzard at the same loudness.
/// Droplets still land above the headroom the raise leaves, so the last
/// decibel or two is eased off with a `tanh` knee: inaudible in rain, and much
/// better than clipping.
fn level(mut audio: Audio, target: f32) -> Audio {
    let channels = audio.channels.max(1);
    let block = ((audio.rate as usize / 50).max(1)) * channels;
    let mut levels: Vec<f32> = audio
        .samples
        .chunks_exact(block)
        .map(|chunk| {
            let sum: f32 = chunk.iter().map(|s| s * s).sum();
            (sum / chunk.len() as f32).sqrt()
        })
        .collect();
    if levels.is_empty() {
        return audio;
    }
    levels.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let body = levels[(levels.len() * 95 / 100).min(levels.len() - 1)];
    if body <= 1e-6 {
        return audio;
    }
    let gain = target / body;
    const KNEE: f32 = 0.6;
    let room = 0.99 - KNEE;
    for sample in &mut audio.samples {
        let scaled = *sample * gain;
        *sample = if scaled > KNEE {
            KNEE + room * ((scaled - KNEE) / room).tanh()
        } else if scaled < -KNEE {
            -(KNEE + room * ((-scaled - KNEE) / room).tanh())
        } else {
            scaled
        };
    }
    audio
}

/// Scales a roll so its RMS sits at `target`, leaving the peak room.
///
/// Thunder keeps this measure: a roll is one loud gesture, and its RMS with the
/// peaks respected is what makes the near clap louder than the far one.
fn normalise(mut audio: Audio, target: f32) -> Audio {
    let sum: f32 = audio.samples.iter().map(|s| s * s).sum();
    let rms = (sum / audio.samples.len().max(1) as f32).sqrt();
    if rms > 1e-6 {
        let gain = (target / rms).min(32.0);
        for sample in &mut audio.samples {
            *sample *= gain;
        }
        // A loud transient must not clip after the lift.
        let peak = audio.samples.iter().fold(0.0f32, |p, s| p.max(s.abs()));
        if peak > 0.98 {
            let scale = 0.98 / peak;
            for sample in &mut audio.samples {
                *sample *= scale;
            }
        }
    }
    audio
}

/// A cascade of one-pole low-passes: distance takes the top off a roll.
fn lowpass(mut audio: Audio, cutoff: f32, poles: u32) -> Audio {
    let alpha = 1.0 - (-2.0 * std::f32::consts::PI * cutoff / audio.rate as f32).exp();
    let channels = audio.channels;
    for _ in 0..poles {
        let mut state = vec![0.0f32; channels];
        for frame in audio.samples.chunks_mut(channels) {
            for (c, sample) in frame.iter_mut().enumerate() {
                state[c] += alpha * (*sample - state[c]);
                *sample = state[c];
            }
        }
    }
    audio
}

/// Linear resampling; below 1.0 plays deeper and longer.
fn pitch(audio: Audio, factor: f32) -> Audio {
    let channels = audio.channels;
    let frames = audio.frames();
    if frames < 2 {
        return audio;
    }
    let out_frames = ((frames as f32) / factor) as usize;
    let mut samples = Vec::with_capacity(out_frames * channels);
    for frame in 0..out_frames {
        let at = frame as f32 * factor;
        let i = (at.floor() as usize).min(frames - 1);
        let t = at - i as f32;
        let j = (i + 1).min(frames - 1);
        for c in 0..channels {
            let a = audio.samples[i * channels + c];
            let b = audio.samples[j * channels + c];
            samples.push(a + (b - a) * t);
        }
    }
    Audio {
        samples,
        channels,
        rate: audio.rate,
    }
}
