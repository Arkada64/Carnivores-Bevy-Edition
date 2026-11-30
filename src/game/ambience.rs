//! Area ambience, the way `Hunt.cpp` feeds it to the mixer.
//!
//! Every area RSC carries one background bed per ambient zone plus a handful of
//! one-shots that are scattered around the hunter on a timer. The area's
//! `AmbMap` picks the zone from the camera's position, one entry per four
//! metres — so walking from the shore into the forest changes what you hear.

use std::sync::Arc;

use bevy::audio::{AudioPlayer, AudioSource, PlaybackSettings, Volume};
use bevy::prelude::*;

use crate::game::rsc;
use crate::game::terrain::AreaMap;
use crate::game::HuntWorld;
use crate::game::player::Player;

/// The ambient beds and their scattered sounds for one area.
#[derive(Component)]
pub struct Ambience {
    zones: Vec<Zone>,
    map: Arc<Vec<u8>>,
    cells: usize,
    half: f32,
    /// Zone the hunter was in last frame.
    zone: usize,
    bed: Option<Entity>,
    seed: u64,
}

struct Zone {
    bed: Option<Handle<AudioSource>>,
    volume: f32,
    random: Vec<Scatter>,
}

struct Scatter {
    source: Handle<AudioSource>,
    volume: f32,
    /// Average seconds between plays; the originals roll
    /// `RFreq / 2 + rand(RFreq)`.
    every: f32,
    wait: f32,
}

/// Builds the ambience for a freshly loaded area. Silent when the RSC has no
/// sound blocks.
pub fn spawn(
    commands: &mut Commands,
    audio: &mut Assets<AudioSource>,
    map: &AreaMap,
    ambience: Option<&rsc::Ambience>,
) {
    let Some(ambience) = ambience else {
        return;
    };
    if ambience.loops.is_empty() {
        return;
    }

    let sounds: Vec<Handle<AudioSource>> = ambience
        .sounds
        .iter()
        .map(|pcm| audio.add(AudioSource { bytes: rsc::pcm_wav(pcm).into() }))
        .collect();

    let mut seed = 0x00A3_B1E5u64 ^ (map.number as u64) << 13;
    let zones = ambience
        .loops
        .iter()
        .map(|source| Zone {
            bed: Some(audio.add(AudioSource { bytes: rsc::pcm_wav(&source.pcm).into() })),
            // The mixer scales by 256 in the originals.
            volume: source.volume as f32 / 256.0,
            random: source
                .random
                .iter()
                .filter_map(|entry| {
                    sounds.get(entry.sound).map(|source| {
                        let every = entry.every as f32;
                        Scatter {
                            source: source.clone(),
                            volume: entry.volume as f32 / 256.0,
                            every,
                            wait: every * (0.5 + roll(&mut seed)),
                        }
                    })
                })
                .collect(),
        })
        .collect();

    commands.spawn((
        HuntWorld,
        Ambience {
            zones,
            map: Arc::new(map.ambient_map.clone()),
            cells: map.ambient_cells,
            half: map.half(),
            zone: usize::MAX,
            bed: None,
            seed,
        },
    ));
}

/// Switches the bed when the hunter crosses into another ambient zone and
/// scatters the zone's one-shots on their timers.
pub fn update(
    time: Res<Time>,
    player: Query<&GlobalTransform, With<Player>>,
    mut ambience: Query<&mut Ambience>,
    mut commands: Commands,
) {
    let Ok(player) = player.single() else {
        return;
    };
    let position = player.translation();
    let dt = time.delta_secs();

    for mut ambient in &mut ambience {
        let zone = ambient.zone_at(position.x, position.z);
        if zone != ambient.zone {
            ambient.zone = zone;
            if let Some(bed) = ambient.bed.take() {
                commands.entity(bed).despawn();
            }
            if let Some(held) = ambient.zones.get(zone) {
                if let Some(source) = held.bed.clone() {
                    let bed = commands
                        .spawn((
                            HuntWorld,
                            AudioPlayer::new(source),
                            PlaybackSettings::LOOP
                                .with_volume(Volume::Linear(held.volume)),
                        ))
                        .id();
                    ambient.bed = Some(bed);
                }
            }
        }

        let mut seed = ambient.seed;
        let Some(held) = ambient.zones.get_mut(zone) else {
            ambient.seed = seed;
            continue;
        };
        for scatter in &mut held.random {
            scatter.wait -= dt;
            if scatter.wait > 0.0 {
                continue;
            }
            // `rRand(RFreq)` on top of half the frequency, in seconds.
            scatter.wait = scatter.every * (0.5 + roll(&mut seed));
            commands.spawn((
                HuntWorld,
                AudioPlayer::new(scatter.source.clone()),
                PlaybackSettings::DESPAWN.with_volume(Volume::Linear(scatter.volume)),
            ));
        }
        ambient.seed = seed;
    }
}

impl Ambience {
    /// Which ambient zone covers a world position, using the same 4 m grid as
    /// the playable map.
    fn zone_at(&self, x: f32, z: f32) -> usize {
        if self.map.is_empty() || self.cells == 0 {
            return 0;
        }
        let last = self.cells - 1;
        let i = (((x + self.half) / 4.0).floor().max(0.0) as usize).min(last);
        let j = (((z + self.half) / 4.0).floor().max(0.0) as usize).min(last);
        (self.map[j * self.cells + i] as usize).min(self.zones.len().saturating_sub(1))
    }
}

/// A number in `0..1`, the same xorshift the menu animal uses.
fn roll(seed: &mut u64) -> f32 {
    *seed ^= *seed << 13;
    *seed ^= *seed >> 7;
    *seed ^= *seed << 17;
    (*seed % 1000) as f32 / 1000.0
}
