//! Distance falloff for the hunt's positional voices.
//!
//! Bevy's spatial audio pans a voice across the listener's ears and gives it a
//! direction, but it does not attenuate it: `SpatialListener` only supplies the
//! transform the mixer pans against, so a roar 300 m away arrived as loud as
//! one at the hunter's shoulder. The originals hand every one of these voices
//! to DirectSound3D (`AddVoice3dv`), which does attenuate with distance, so the
//! gain is computed here and written into the playback volume.
//!
//! The curve is the port's own reading of `AddVoice3dv`'s rolloff: no change
//! inside [`NEAR`] metres, then a smooth fall to silence at the voice's range.
//! Each kind of voice carries its own range — an ambient scatter is placed
//! within 16 m of the camera, a call answers from up to 400 m, and the
//! transport can be heard across most of an island.
//!
//! Loops cannot bake their gain in at spawn, since the listener moves: they
//! carry a [`SpatialVoice`] and [`update_loops`] rewrites their sink volume
//! every frame.

use bevy::audio::{AudioPlayer, AudioSink, AudioSource, PlaybackSettings, Volume};
use bevy::prelude::*;

use crate::game::player::Player;
use crate::settings::Settings;

/// Inside this radius a voice plays at full volume: the hunter's own boots,
/// a gun beside him and an animal breathing down his neck are not quieter for
/// being at arm's length.
pub const NEAR: f32 = 8.0;

/// The island's ambient scatter, placed within 16 m of the camera.
pub const AMBIENT_RANGE: f32 = 140.0;
/// A species' answer to a call, which can come from the far side of a valley.
pub const CALL_RANGE: f32 = 820.0;
/// The transport's jet and winch. A hull is dispatched a hundred-odd metres out,
/// so the range is short: the engines are barely there until it is coming over,
/// swell as it arrives and fade as it leaves. At 900 m the whole crossing played
/// at one flat level; at 340 m the dispatch cue still arrived at a third of its
/// volume, which made a jet across the island sound like it was on the hunter's
/// head the instant a carcass dropped.
pub const SHIP_RANGE: f32 = 190.0;
/// Gunfire that is not the hunter's own, such as the poacher's shotgun.
pub const GUNSHOT_RANGE: f32 = 420.0;

/// The gain a voice at `distance` plays at, in `0..=1`.
pub fn gain(distance: f32, range: f32) -> f32 {
    let range = range.max(NEAR + 1.0);
    if distance <= NEAR {
        return 1.0;
    }
    let falloff = ((range - distance) / (range - NEAR)).clamp(0.0, 1.0);
    falloff.powf(1.7)
}

/// A looping voice whose volume follows the hunter.
#[derive(Component)]
pub struct SpatialVoice {
    /// The voice's volume when the hunter stands beside it.
    pub volume: f32,
    /// Where it goes silent, in metres.
    pub range: f32,
    /// Seconds it takes to ramp up from silence when the voice starts. Zero
    /// starts it at its distance gain instead.
    pub fade_in: f32,
    /// Seconds this voice has been playing, which the ramp is measured against.
    pub age: f32,
}

/// Spawns a one-shot voice in the world, attenuated for the hunter's position.
///
/// `at` is where the sound is made; the transform is what pans it. Without a
/// transform Bevy plays the voice flat, which is what the hunter's own weapon
/// and footsteps do.
pub fn play_at(
    commands: &mut Commands,
    source: Handle<AudioSource>,
    at: Vec3,
    volume: f32,
    range: f32,
    listener: Vec3,
) -> Entity {
    commands
        .spawn((
            AudioPlayer::new(source),
            PlaybackSettings::DESPAWN
                .with_volume(Volume::Linear(volume * gain(listener.distance(at), range))),
            Transform::from_translation(at),
        ))
        .id()
}

/// The same voice, played faster or slower — which is how a footfall sample is
/// pitched to the animal that made it.
#[allow(clippy::too_many_arguments)]
pub fn play_at_pitch(
    commands: &mut Commands,
    source: Handle<AudioSource>,
    at: Vec3,
    volume: f32,
    range: f32,
    listener: Vec3,
    speed: f32,
) -> Entity {
    commands
        .spawn((
            AudioPlayer::new(source),
            PlaybackSettings::DESPAWN
                .with_volume(Volume::Linear(volume * gain(listener.distance(at), range)))
                .with_speed(speed),
            Transform::from_translation(at),
        ))
        .id()
}

/// Keeps every looping spatial voice's gain in step with the hunter.
///
/// The master volume is multiplied in here rather than left to `GlobalVolume`:
/// that resource is applied when a voice starts and never reaches one already
/// playing, so a loop written by this system would otherwise sit at its spawn
/// level whatever the slider says.
pub fn update_loops(
    time: Res<Time>,
    settings: Res<Settings>,
    player: Query<&Transform, With<Player>>,
    mut voices: Query<(&GlobalTransform, &mut SpatialVoice, &mut AudioSink)>,
) {
    let Ok(listener) = player.single() else {
        return;
    };
    let master = settings.master_volume;
    for (transform, mut voice, mut sink) in &mut voices {
        // A voice that has a ramp is brought up from silence over it. The
        // transport's jet needs one: the hull is dispatched at its standoff,
        // where distance alone still leaves the engines at a third of their
        // level, so the ship was heard the instant it was sent and then hardly
        // grew as it crossed. Ramped, it swells as it comes over.
        voice.age += time.delta_secs();
        let ramp = if voice.fade_in > 0.0 {
            (voice.age / voice.fade_in).clamp(0.0, 1.0)
        } else {
            1.0
        };
        let gain = voice.volume
            * ramp
            * gain(listener.translation.distance(transform.translation()), voice.range)
            * master;
        sink.set_volume(Volume::Linear(gain));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gain_is_full_close_and_silent_past_the_range() {
        assert_eq!(gain(0.0, 100.0), 1.0);
        assert_eq!(gain(NEAR, 100.0), 1.0);
        assert_eq!(gain(100.0, 100.0), 0.0);
        assert_eq!(gain(400.0, 100.0), 0.0);
    }

    #[test]
    fn gain_falls_off_monotonically() {
        let mut last = 1.0;
        for step in 0..=20 {
            let distance = NEAR + step as f32 * 5.0;
            let gain = gain(distance, 120.0);
            assert!(gain <= last, "{gain} rose at {distance} m");
            last = gain;
        }
    }

    #[test]
    fn a_distant_voice_is_quieter_than_a_near_one() {
        assert!(gain(200.0, 400.0) < gain(20.0, 400.0));
    }
}

/// The originals ship two footstep families, and use them for two different
/// things. `HWALK1-3` is a boot landing on dry ground; `FOOTW1-3` ("foot, wet")
/// is the same foot going into water, a splash. Carnivores 2 plays `fxStep`
/// when the bob turns on land and `fxStepW` only when `ONWATER` is set, so the
/// splash belongs underwater and nowhere else.
///
/// The originals only ever play these for the hunter; dinosaur tread is this
/// port's addition, built from the same recordings: the dry boots pitched down
/// for a heavy animal on land, the splash only when the animal is standing in
/// water. Both are chosen per step here.
#[derive(Resource, Default)]
pub struct StepVoices {
    land: Vec<Handle<AudioSource>>,
    splash: Vec<Handle<AudioSource>>,
    next: usize,
}

impl StepVoices {
    pub fn new(land: [Handle<AudioSource>; 3], splash: [Handle<AudioSource>; 3]) -> Self {
        Self {
            land: land.to_vec(),
            splash: splash.to_vec(),
            next: 0,
        }
    }

    /// The next footfall for an animal this tall, and the speed it plays at.
    /// `wet` picks the family: water steps only for a foot in water. None
    /// until the hunt has loaded the clips.
    pub fn step(&mut self, height: f32, wet: bool) -> Option<(Handle<AudioSource>, f32)> {
        let clips = if wet { &self.splash } else { &self.land };
        if clips.is_empty() {
            return None;
        }
        let clip = clips[self.next % clips.len()].clone();
        self.next = self.next.wrapping_add(1);
        // A bigger animal's stride is slower, and so is the sample it lands on.
        let speed = (1.25 - height * 0.10).clamp(0.55, 1.25);
        Some((clip, speed))
    }
}

#[cfg(test)]
mod step_tests {
    #[test]
    fn the_originals_footfalls_are_with_the_assets() {
        for name in ["walk", "splash"] {
            for number in 1..=3 {
                let path = format!("assets/audio/steps/{name}{number}.wav");
                let bytes = std::fs::read(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
                assert_eq!(&bytes[0..4], b"RIFF", "{path} is not a WAV");
            }
        }
    }
}
