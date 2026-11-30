//! Carnivores 2's dinosaur calls.
//!
//! The hunter carries a call for each species the hunt allows, one at a time.
//! `ChangeCall` cycles it and shows its icon in the top-right corner for
//! `ChCallTime = 2048` ms; `MakeCall` plays one of the species' three samples
//! at full volume, then:
//!
//! ```c
//! if (DinoInfo[AI_to_CIndex[TargetCall]].DangerCall)
//!   if (cptr->AI<10) { cptr->State=2; cptr->AfraidTime = (10+rRand(5))*1024; }
//! if (cptr->AI!=TargetCall) continue;
//! if (cptr->AfraidTime) continue;
//! if (cptr->State) continue;
//! if (d < ctViewR * 400) {
//!   cptr->tgx = PlayerX + siRand(1800);
//!   cptr->tgz = PlayerZ + siRand(1800);
//! }
//! ```
//!
//! A predator's call spooks the harmless wildlife; a call of an animal's own
//! species — as long as it is calm and standing — turns it towards the hunter
//! and, two to four seconds later, it calls back. `CallLockTime` holds the
//! device quiet for three seconds after every use.

use bevy::audio::{AudioPlayer, PlaybackSettings, Volume};
use bevy::prelude::*;

use crate::content;
use crate::game::animals::{Activity, Animal, Herds};
use crate::game::player::Player;
use crate::game::{HuntSession, OptionsMenu, Pause};

/// `ChCallTime = 2048`.
const ICON_TIME: f32 = 2.048;
/// `CallLockTime = 1024*3`.
const LOCK_TIME: f32 = 3.0;
/// `answtime = 2000 + rRand(2000)`.
const ANSWER_MIN: f32 = 2.0;
const ANSWER_SPREAD: f32 = 2.0;
/// `d < ctViewR * 400`, where the view reaches `ctViewR * 256`.
const CALL_RANGE: f32 = 400.0;
/// `siRand(1800)` is 1800 world units, or 14 metres.
const LURE_RADIUS: f32 = 14.0;
/// `AfraidTime = (10 + rRand(5)) * 1024`.
const SCARE_MIN: f32 = 10.0;
const SCARE_SPREAD: f32 = 5.0;
/// `fxCall[10][3]`: three samples per species, cycled on every call.
const SAMPLES: usize = 3;
/// The herd ignores its wander timer for this long after being called.
const LURE_TIME: f32 = 12.0;

/// The species a call belongs to, as the originals number their sounds and
/// icons: C2's `_RES.TXT` dinosaur table (`ai` 10 upwards) with `call%d`, where
/// `%d` is `ai - 9`. Species the port shares with C2 map onto it; the ones only
/// Carnivores has, and the harmless ambients, have no call of their own.
fn call_number(species: usize) -> Option<u8> {
    Some(match species {
        0 => 1,  // Parasaurolophus
        2 => 2,  // Ankylosaurus
        3 => 3,  // Stegosaurus
        6 => 4,  // Allosaurus
        4 => 5,  // Chasmosaurus
        7 => 6,  // Velociraptor
        8 => 7,  // Spinosaurus
        9 => 8,  // Ceratosaurus
        10 => 9, // Tyrannosaurus Rex
        _ => return None,
    })
}

/// `MANUALLY` picks the icon of a species' call, for the HUD.
pub fn icon_path(species: usize) -> Option<String> {
    call_number(species).map(|number| format!("original/c2/MENU/PICS/CALL{number}.png"))
}

struct Answer {
    time: f32,
    species: usize,
}

#[derive(Resource)]
pub struct Calls {
    /// Species the hunt carries calls for, as `content::SPECIES` indices.
    species: Vec<usize>,
    current: usize,
    /// Seconds left on the icon, `ChCallTime`.
    shown: f32,
    /// Seconds until the device sounds again, `CallLockTime`.
    lock: f32,
    /// The animal that answered, and when it will.
    answer: Option<Answer>,
    next: usize,
    seed: u64,
}

impl Default for Calls {
    fn default() -> Self {
        Self {
            species: Vec::new(),
            current: 0,
            shown: 0.0,
            lock: 0.0,
            answer: None,
            next: 0,
            seed: 0x00CA_11C2,
        }
    }
}

impl Calls {
    /// The species the device is set to.
    pub fn current(&self) -> Option<usize> {
        self.species.get(self.current).copied()
    }

    /// `ChCallTime`: whether the icon is still up.
    pub fn icon_shown(&self) -> bool {
        self.shown > 0.0
    }
}

/// Collects the calls a hunt carries once its animals exist.
pub fn prepare(animals: Query<&Animal>, mut calls: ResMut<Calls>) {
    if !calls.species.is_empty() {
        return;
    }
    if animals.iter().next().is_none() {
        return;
    }
    let mut found: Vec<usize> = animals
        .iter()
        .map(|animal| animal.species)
        .filter(|&species| call_number(species).is_some())
        .collect();
    found.sort_unstable();
    found.dedup();
    calls.species = found;
}

/// `ChangeCall`: the first press only shows which call is selected; presses
/// while the icon is up move on to the next species, as the original does.
pub fn change(
    keys: Res<ButtonInput<KeyCode>>,
    pause: Res<Pause>,
    options: Res<OptionsMenu>,
    mut calls: ResMut<Calls>,
) {
    if pause.active || options.open || !keys.just_pressed(KeyCode::KeyV) {
        return;
    }
    if calls.species.is_empty() {
        return;
    }
    if calls.shown > 0.0 {
        calls.current = (calls.current + 1) % calls.species.len();
    }
    calls.shown = ICON_TIME;
}

pub fn make(
    keys: Res<ButtonInput<KeyCode>>,
    pause: Res<Pause>,
    options: Res<OptionsMenu>,
    session: Res<HuntSession>,
    camera: Query<&Transform, With<Player>>,
    mut calls: ResMut<Calls>,
    mut animals: Query<(&mut Animal, &Transform)>,
    mut herds: ResMut<Herds>,
    mut commands: Commands,
    assets: Res<AssetServer>,
) {
    if pause.active || options.open || !keys.just_pressed(KeyCode::KeyC) {
        return;
    }
    if session.health <= 0.0 || calls.lock > 0.0 {
        return;
    }
    let Some(species) = calls.current() else {
        return;
    };
    let Some(number) = call_number(species) else {
        return;
    };
    let Ok(camera) = camera.single() else {
        return;
    };

    calls.lock = LOCK_TIME;
    calls.next = (calls.next + 1) % SAMPLES;
    play(&mut commands, &assets, number, calls.next);

    let dangerous = content::SPECIES[species].danger != content::Danger::Harmless;
    let hunter = camera.translation;
    let mut seed = calls.seed;
    let mut answer: Option<(f32, usize)> = None;

    for (mut animal, transform) in &mut animals {
        if animal.dead.is_some() {
            continue;
        }
        // A predator's call spooks the harmless wildlife.
        if dangerous && animal.species >= content::HUNTABLE {
            animal.fright = animal
                .fright
                .max(SCARE_MIN + unit(&mut seed) * SCARE_SPREAD);
            animal.activity = Activity::Flee;
            animal.state_age = 0.0;
            continue;
        }
        if animal.species != species || animal.fright > 0.0 || animal.activity != Activity::Idle {
            continue;
        }
        let distance = transform.translation.distance(hunter);
        if distance > CALL_RANGE {
            continue;
        }
        if let Some(herd) = herds.groups.get_mut(animal.herd) {
            herd.target = hunter.xz()
                + Vec2::new(
                    LURE_RADIUS * unit(&mut seed),
                    LURE_RADIUS * unit(&mut seed),
                );
            herd.resting = false;
            herd.timer = LURE_TIME;
        }
        // `if (rRand(128) > 32)`: three times in four the nearest animal
        // answers, two to four seconds later.
        if unit(&mut seed) > 0.25 && answer.is_none_or(|(nearest, _)| distance < nearest) {
            answer = Some((distance, animal.species));
        }
    }

    if let Some((_, species)) = answer {
        calls.answer = Some(Answer {
            time: ANSWER_MIN + unit(&mut seed) * ANSWER_SPREAD,
            species,
        });
    }
    calls.seed = seed;
}

/// `ChCallTime`/`CallLockTime` count down, and an answering animal calls back.
pub fn tick(
    time: Res<Time>,
    pause: Res<Pause>,
    mut calls: ResMut<Calls>,
    mut commands: Commands,
    assets: Res<AssetServer>,
) {
    let dt = time.delta_secs();
    calls.shown = (calls.shown - dt).max(0.0);
    calls.lock = (calls.lock - dt).max(0.0);
    if pause.active {
        return;
    }
    let Some(answer) = calls.answer.as_mut() else {
        return;
    };
    answer.time -= dt;
    if answer.time > 0.0 {
        return;
    }
    let species = answer.species;
    calls.answer = None;
    // `rRand(128) % 3`: any of the species' three samples.
    let mut seed = calls.seed;
    let variant = (unit(&mut seed) * 3.0) as usize % SAMPLES;
    calls.seed = seed;
    if let Some(number) = call_number(species) {
        play(&mut commands, &assets, number, variant);
    }
}

/// `AddVoicev(..., 256)`: the call plays at full volume.
fn play(commands: &mut Commands, assets: &AssetServer, number: u8, variant: usize) {
    let letter = ["A", "B", "C"][variant % SAMPLES];
    let path = format!("original/c2/SOUNDFX/CALLS/CALL{number}_{letter}.wav");
    commands.spawn((
        AudioPlayer::new(assets.load(path)),
        PlaybackSettings::DESPAWN.with_volume(Volume::Linear(1.0)),
    ));
}

/// A value between 0 and 1 from the resource's own generator.
fn unit(seed: &mut u64) -> f32 {
    *seed ^= *seed << 13;
    *seed ^= *seed >> 7;
    *seed ^= *seed << 17;
    (*seed >> 40) as f32 / (1u64 << 24) as f32
}
