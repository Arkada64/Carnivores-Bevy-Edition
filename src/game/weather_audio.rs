//! The weather you can hear.
//!
//! The data packs carry the animals' calls and the hunter's boots but no
//! weather, so the beds are recordings: `rain`, `snow` and `blizzard` loop
//! from `assets/audio/weather`, and thunder plays as one of three baked rolls
//! per recording — near, middle and far. `cargo run --bin bake_weather` cuts
//! the loops and the rolls from whatever is dropped in `Sounds/` (or a folder
//! given as its argument). Nothing is
//! fabricated at runtime — a missing bed is simply silent, so a hunt works
//! before anyone has supplied the sounds.
//!
//! The three beds loop and their gains follow the climate, so a front arriving
//! brings the sound up with the rain rather than cutting it in. Thunder is a
//! one-shot fired a little after the flash, the way a bang follows lightning:
//! most strikes are across the valley rather than overhead, so the wait is
//! the distance over the speed of sound and what arrives has lost its top,
//! its level and a little of its pitch.
//!
//! The wind also has a say: facing into it is louder than turning away, so a
//! blizzard's howl comes and goes as the hunter turns. The heading is the
//! climate's own wind — the same one the fall slants with and the animals'
//! noses read.

use bevy::audio::{AudioPlayer, AudioSink, AudioSource, PlaybackSettings, Volume};
use bevy::prelude::*;

use crate::game::climate::Climate;
use crate::game::player::Player;
use crate::game::{HuntSession, HuntWorld};
use crate::settings::Settings;

/// One of the looping beds and how loud it is being played now.
#[derive(Component, Clone, Copy)]
pub struct Bed {
    kind: Kind,
    level: f32,
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Rain,
    Snow,
    Blizzard,
}

/// The loaded beds and the thunder's pending roll.
#[derive(Resource, Default)]
pub struct WeatherAudio {
    rain: Option<Handle<AudioSource>>,
    snow: Option<Handle<AudioSource>>,
    blizzard: Option<Handle<AudioSource>>,
    /// One entry per thunder recording, each with its near, middle and far
    /// rolls (`bake_weather` writes them). Distance is baked, not filtered
    /// live: what reaches the ear is quieter and has lost its top.
    thunder: Vec<Vec<Handle<AudioSource>>>,
    /// Seconds before the next bang, if a flash has just happened.
    strike_in: f32,
    /// How loud that bang will be, set when the bolt fires.
    strike_gain: f32,
    /// Which roll a distant strike gets: 0 near, 1 middle, 2 far.
    strike_band: usize,
    /// How far away the strike is, 0 to 1, for the playback speed.
    strike_away: f32,
    /// Seconds before another bolt may be answered.
    cooldown: f32,
    roll: u32,
}

impl WeatherAudio {
    fn unit(&mut self) -> f32 {
        self.roll = self.roll.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (self.roll >> 8) as f32 / (1u32 << 24) as f32
    }
}

/// The file a bed is in, whichever of the supported formats it was saved as.
/// None until someone drops a recording in.
fn find(assets: &AssetServer, name: &str) -> Option<Handle<AudioSource>> {
    ["wav", "ogg", "mp3"].iter().find_map(|extension| {
        let path = format!("audio/weather/{name}.{extension}");
        if std::path::Path::new("assets").join(&path).is_file() {
            Some(assets.load(path))
        } else {
            None
        }
    })
}

/// Finds the beds and starts them silent, once per hunt. A bed with no file is
/// left out entirely, so the hunt is quiet rather than noisy with a missing
/// asset.
pub fn spawn(mut commands: Commands, assets: Res<AssetServer>, mut weather: ResMut<WeatherAudio>) {
    weather.rain = find(&assets, "rain");
    weather.snow = find(&assets, "snow");
    weather.blizzard = find(&assets, "blizzard");
    // Each recording has a near, mid and far roll. A lone `thunder` file is
    // still accepted: distance then only lowers and slows it.
    let mut thunder = Vec::new();
    for number in 1..=2 {
        let rolls: Vec<Handle<AudioSource>> = ["near", "mid", "far"]
            .iter()
            .filter_map(|band| find(&assets, &format!("thunder{number}_{band}")))
            .collect();
        if !rolls.is_empty() {
            thunder.push(rolls);
        }
    }
    if thunder.is_empty() {
        if let Some(plain) = find(&assets, "thunder") {
            thunder.push(vec![plain]);
        }
    }
    weather.thunder = thunder;
    weather.cooldown = 0.0;
    weather.strike_in = 0.0;

    let beds = [
        (Kind::Rain, weather.rain.clone(), "rain"),
        (Kind::Snow, weather.snow.clone(), "snow"),
        (Kind::Blizzard, weather.blizzard.clone(), "blizzard"),
    ];
    let mut found = Vec::new();
    for (kind, source, name) in beds {
        let Some(source) = source else {
            continue;
        };
        found.push(name);
        commands.spawn((
            HuntWorld,
            Bed { kind, level: 0.0 },
            AudioPlayer::new(source),
            PlaybackSettings::LOOP.with_volume(Volume::Linear(0.0)),
        ));
    }
    if found.is_empty() {
        info!("weather beds: none in assets/audio/weather; a dry hunt is silent");
    } else {
        info!("weather beds: {}", found.join(", "));
    }
}

/// How much a bed has to be lifted for the level it was baked at, so the three
/// sit together.
///
/// The gains in `update` are the mix, worked out by ear, so whatever level the
/// tool baked a recording at is taken back out here: each bed is brought to
/// 0.09 RMS, whole file, and only then mixed. Measured on the beds in
/// `assets/audio/weather`, that is 0.075 for the rain, 0.045 for the snow,
/// 0.060 for the blizzard — the numbers differ because `bake_weather` levels a
/// bed by the body of its sound and eases the peaks off, and rain is all
/// droplets where a blizzard is a wash. 0.09 rather than 0.10 leaves the rain's
/// limited peaks, which sit at 0.99, that last decibel of headroom.
fn trim(kind: Kind) -> f32 {
    const BED: f32 = 0.09;
    match kind {
        Kind::Snow => BED / 0.045,
        Kind::Rain => BED / 0.075,
        Kind::Blizzard => BED / 0.060,
    }
}

/// Keeps each bed's gain on the weather, and answers lightning with thunder.
pub fn update(
    time: Res<Time>,
    climate: Res<Climate>,
    settings: Res<Settings>,
    mut weather: ResMut<WeatherAudio>,
    mut session: ResMut<HuntSession>,
    player: Query<&Transform, With<Player>>,
    mut beds: Query<(&mut Bed, &mut AudioSink)>,
    mut commands: Commands,
) {
    let dt = time.delta_secs();
    // Facing into the wind is louder; turning away puts the weather behind the
    // hunter's shoulder, where it belongs.
    let forward = player
        .single()
        .map(|transform| transform.forward().as_vec3())
        .unwrap_or(Vec3::NEG_Z);
    let wind = climate.wind_vector();
    let facing = if wind.length_squared() > 0.25 {
        forward.dot(wind.normalize()).clamp(-1.0, 1.0)
    } else {
        0.0
    };
    let into_wind = 1.0 + 0.30 * facing;

    let gale = ((climate.wind_boost() - 1.0) / 0.7).clamp(0.0, 1.0);
    let target = |kind: Kind| match kind {
        Kind::Rain => climate.rain() * 0.75,
        Kind::Snow => climate.snow() * 0.55,
        // A gale is a wall of noise; at full wick it buried the animals' calls
        // and the boots, so it sits well under the rain. It is a blizzard's
        // howl, though, and strong wind alone is not a blizzard: a thunderstorm
        // dials 1.4, which used to put the howl under a temperate rain.
        Kind::Blizzard => {
            if climate.snow() > 0.0 {
                gale * 0.52
            } else {
                0.0
            }
        }
    };

    for (mut bed, mut sink) in &mut beds {
        let want = (target(bed.kind) * trim(bed.kind) * into_wind).clamp(0.0, 6.0);
        // Ease, so a front swells in instead of switching on.
        let k = (1.0 - (-dt / 0.7).exp()).clamp(0.0, 1.0);
        bed.level += (want - bed.level) * k;
        // The bed's own level, the master under it: `GlobalVolume` only reaches
        // a voice as it starts, and this one loops.
        sink.set_volume(Volume::Linear(bed.level * settings.master_volume));
    }

    // A bolt is answered after the sound has had time to cross the valley; the
    // further away it struck, the longer the wait and the softer the roll.
    weather.cooldown = (weather.cooldown - dt).max(0.0);
    if climate.lightning() > 0.9 && weather.cooldown <= 0.0 {
        weather.cooldown = 2.6;
        // Most strikes are somewhere off in the valley rather than overhead,
        // so the roll is biased away: the flash lights the cloud sheet long
        // before the sound arrives, and arrives thin when it does.
        let away = 0.30 + 0.70 * weather.unit().sqrt();
        weather.strike_away = away;
        // Sound crosses the valley at about 340 m/s; a storm 400 m off takes
        // a little over a second, one at the far end of the island several.
        weather.strike_in = 0.30 + away * 5.0;
        // Air and distance take most of a far roll's body.
        weather.strike_gain = 0.95 - away * 0.62;
        weather.strike_band = if away < 0.35 {
            0
        } else if away < 0.68 {
            1
        } else {
            2
        };
    }
    if weather.strike_in > 0.0 {
        weather.strike_in -= dt;
        if weather.strike_in <= 0.0 {
            let pick = (weather.unit() * weather.thunder.len() as f32) as usize;
            let rolls = weather.thunder.get(pick.min(weather.thunder.len().saturating_sub(1)));
            let bang = rolls.and_then(|rolls| {
                let band = weather.strike_band.min(rolls.len().saturating_sub(1));
                rolls.get(band).cloned()
            });
            if let Some(bang) = bang {
                let gain = weather.strike_gain;
                // A far roll also arrives a shade deeper: distance slows the
                // crack and keeps the rumble.
                let speed = 1.0 - weather.strike_away * 0.09;
                commands.spawn((
                    HuntWorld,
                    AudioPlayer::new(bang),
                    PlaybackSettings::DESPAWN
                        .with_volume(Volume::Linear(gain))
                        .with_speed(speed),
                ));
                session.thunders += 1;
            }
        }
    }
}

/// Loads both footstep families the originals ship, once per hunt: `HWALK` for
/// a boot on dry ground, `FOOTW` for the same foot in water.
pub fn load_steps(mut commands: Commands, assets: Res<AssetServer>) {
    let land = [
        assets.load("audio/steps/walk1.wav"),
        assets.load("audio/steps/walk2.wav"),
        assets.load("audio/steps/walk3.wav"),
    ];
    let splash = [
        assets.load("audio/steps/splash1.wav"),
        assets.load("audio/steps/splash2.wav"),
        assets.load("audio/steps/splash3.wav"),
    ];
    commands.insert_resource(crate::game::audio::StepVoices::new(land, splash));
}
