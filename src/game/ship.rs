//! The DinoHunt transport that collects a kill.
//!
//! `AddShipTask` in the originals' `Game.cpp` queues the body when a hunted
//! animal drops, unless it was tranquilized or fell somewhere the transport
//! cannot lift from. `AnimateShip` then runs the flight: `InitShip` puts the
//! hull ninety metres from the hunter — out past his view — and it crosses to
//! the carcass at `speed 24`, hovers, spools its winch out (`Animation[0]`),
//! reels it back in with the body on the hook, and flies home. The body is
//! removed once it is aboard, which is `RemoveCharacter(Ship.cindex)`.
//!
//! The hull, the winch clip and the six cues are `Ship2a`'s: `Jet3` under way,
//! `Transporter4` on the winch, `Jetengineson3-3` on the way home, and the three
//! `Shipvoice` lines for the acknowledgement and the two ends of the lift.

use std::path::Path;
use std::sync::Arc;

use bevy::audio::{AudioPlayer, AudioSource, PlaybackSettings, Volume};
use bevy::prelude::*;

use crate::game::animals::{self, Animal};
use crate::game::dino::{self, Model};
use crate::game::player::Player;
use crate::game::rsc;
use crate::game::terrain::{ActiveTerrain, MapKind};
use crate::game::world;
use crate::game::HuntWorld;

/// `InitShip`: the hull starts ninety metres from the hunter, on whichever side
/// is inside the map.
const STANDOFF: f32 = 90.0;
/// `DeltaY = 2048 + DinoInfo[..].ShDelta * scale`: about eight metres up, plus
/// enough to clear the canopy and hang the body clear of the ground.
const HOVER: f32 = 10.5;
/// The extra 1024 units the console adds on the way in.
const APPROACH: f32 = 4.0;
/// `l = TimeDt * speed / 16` in world units at `speed` 24, in metres a second.
const SPEED: f32 = 24.0 * 0.244;
/// `ShipModel.Animation[0].AniTime`: 21 frames at 5 fps.
const WINCH: f32 = 4.2;
/// `Ship.pos.y - 650 - (DeltaY - 2048)`: where the hook hangs under the hull.
const HOOK: f32 = 6.5;
/// The console doubles every character model on load (`x *= 2; y *= 2;
/// z *= -2`); the hull reads at that size next to the animals.
const SCALE: f32 = 2.0;

/// A kill waiting for the transport. `ShipTask` in the originals is a queue, so
/// two bodies dropped in a row are collected one after the other.
#[derive(Resource, Default)]
pub struct ShipQueue {
    pending: Vec<ShipCall>,
}

struct ShipCall {
    body: Entity,
    position: Vec3,
}

/// Queues a body for collection. Called from the shot that killed it.
pub fn collect(queue: &mut ShipQueue, body: Entity, position: Vec3) {
    queue.pending.push(ShipCall { body, position });
}

#[derive(Component)]
pub struct Ship {
    phase: Phase,
    /// Seconds spent in the current phase.
    timer: f32,
    /// Where the hull is. The bob is added on the way out to the transform, so
    /// it never feeds back into the flight.
    position: Vec3,
    /// Where it came from, and where the carcass lies.
    home: Vec3,
    target: Vec3,
    heading: f32,
    /// Seconds into the winch clip, run forward to lower and back to hoist.
    clip: f32,
    /// The body on the hook.
    body: Entity,
    model: Arc<Model>,
    parts: Vec<(Handle<Mesh>, Vec<usize>)>,
    sounds: Vec<Handle<AudioSource>>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Phase {
    /// Crossing to the carcass.
    Inbound,
    /// Spooling the winch out over it.
    Lower,
    /// Reeling the body up to the hook.
    Hoist,
    /// Carrying it home.
    Return,
}

/// Sends the next waiting hull out. One ship at a time, as the console runs it.
#[allow(clippy::too_many_arguments)]
pub fn dispatch(
    mut commands: Commands,
    mut queue: ResMut<ShipQueue>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
    mut audio: ResMut<Assets<AudioSource>>,
    player: Query<&Transform, (With<Player>, Without<Ship>)>,
    ships: Query<(), With<Ship>>,
    bodies: Query<&Transform, (With<Animal>, Without<Ship>)>,
    terrain: Option<Res<ActiveTerrain>>,
) {
    if !ships.is_empty() || queue.pending.is_empty() {
        return;
    }
    // Bodies that are already gone take their call with them.
    queue.pending.retain(|call| bodies.get(call.body).is_ok());
    if queue.pending.is_empty() {
        return;
    }
    let call = queue.pending.remove(0);

    let Some(model) = load() else {
        queue.pending.clear();
        return;
    };
    let art = animals::art_from_model(&model, &mut materials, &mut images);
    let built = animals::build_animal_mesh(&art, &mut meshes);
    let sounds: Vec<Handle<AudioSource>> = model
        .sounds
        .iter()
        .map(|(_, pcm)| audio.add(AudioSource { bytes: rsc::pcm_wav(pcm).into() }))
        .collect();

    let hunter = player
        .single()
        .map(|transform| transform.translation)
        .unwrap_or(call.position);
    // `InitShip` walks both axes out ninety metres, flipping to the other side
    // when that would put the hull off the map.
    let mut home = Vec3::new(
        if hunter.x - STANDOFF < 1.0 {
            hunter.x + STANDOFF
        } else {
            hunter.x - STANDOFF
        },
        hunter.y,
        if hunter.z - STANDOFF < 1.0 {
            hunter.z + STANDOFF
        } else {
            hunter.z - STANDOFF
        },
    );
    home.y = ground(&terrain, home.x, home.z) + HOVER + APPROACH;
    let target = Vec3::new(
        call.position.x,
        ground(&terrain, call.position.x, call.position.z) + HOVER,
        call.position.z,
    );

    let to_target = target - home;
    let heading = (-to_target.x).atan2(-to_target.z);

    // `AddVoicev(ShipModel.SoundFX[3])` on dispatch: the pilot answers.
    play(&mut commands, &sounds, 3, 0.8);

    let mut entity = commands.spawn((
        HuntWorld,
        Ship {
            phase: Phase::Inbound,
            timer: 0.0,
            position: home,
            home,
            target,
            heading,
            clip: 0.0,
            body: call.body,
            model,
            parts: built.parts.clone(),
            sounds: sounds.clone(),
        },
        Transform::from_translation(home)
            .with_rotation(Quat::from_rotation_y(heading))
            .with_scale(Vec3::splat(SCALE)),
        Visibility::default(),
    ));
    entity.insert((
        Mesh3d(built.mesh.clone()),
        MeshMaterial3d(built.material.clone()),
    ));
    if let Some((material, mesh)) = built.cutout {
        entity.with_children(|parent| {
            parent.spawn((Mesh3d(mesh), MeshMaterial3d(material)));
        });
    }
    // `SetAmbient3d(ShipModel.SoundFX[0])`: the jet follows the hull.
    if let Some(jet) = sounds.first().cloned() {
        entity.with_children(|parent| {
            parent.spawn((
                AudioPlayer::new(jet),
                PlaybackSettings::LOOP.with_volume(Volume::Linear(0.45)),
            ));
        });
    }
}

/// One frame of the flight (`AnimateShip`).
pub fn animate(
    time: Res<Time>,
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut ships: Query<(Entity, &mut Ship, &mut Transform)>,
    mut bodies: Query<&mut Transform, (With<Animal>, Without<Ship>)>,
    terrain: Option<Res<ActiveTerrain>>,
) {
    let dt = time.delta_secs().min(0.1);
    if dt <= 0.0 {
        return;
    }
    let bob = (time.elapsed_secs() * 1.3).sin() * 0.22;

    for (entity, mut ship, mut transform) in &mut ships {
        let body_exists = bodies.contains(ship.body);
        let mut body = if body_exists {
            bodies.get_mut(ship.body).ok()
        } else {
            None
        };
        let step = SPEED * dt;

        match ship.phase {
            Phase::Inbound => {
                let to = ship.target - ship.position;
                let distance = to.length();
                if step >= distance {
                    ship.position = ship.target;
                    ship.phase = Phase::Lower;
                    ship.timer = 0.0;
                    ship.clip = 0.0;
                    // `AddVoice3d(SoundFX[1])`: the winch starts paying out.
                    play(&mut commands, &ship.sounds, 1, 0.8);
                } else {
                    ship.position += to / distance * step;
                    ship.heading = (-to.x).atan2(-to.z);
                }
            }
            Phase::Lower => {
                // The clip's first frame has the platform hanging out on its
                // chains and its last has it stowed, so paying out is the clip
                // run backwards and reeling in is the clip run forwards.
                ship.timer += dt;
                ship.clip = (WINCH - ship.timer).max(0.0);
                ship.position = ship.target;
                if ship.timer >= WINCH {
                    ship.phase = Phase::Hoist;
                    ship.timer = 0.0;
                    // `AddVoicev(SoundFX[4])`: the hook has reached the body.
                    play(&mut commands, &ship.sounds, 4, 0.9);
                }
            }
            Phase::Hoist => {
                ship.timer += dt;
                ship.clip = ship.timer;
                ship.position = ship.target;
                if let Some(body) = body.as_mut() {
                    let foot = ground(&terrain, body.translation.x, body.translation.z);
                    let hook = ship.position.y - HOOK;
                    let share = (ship.timer / WINCH).clamp(0.0, 1.0);
                    body.translation.y = foot + (hook - foot) * share;
                    // The body swings up onto an even keel under the hook
                    // instead of staying where it fell.
                    body.rotation = Quat::from_rotation_y(body.rotation.to_euler(EulerRot::YXZ).0);
                }
                if ship.timer >= WINCH {
                    ship.phase = Phase::Return;
                    ship.timer = 0.0;
                    // `AddVoicev(SoundFX[5])` and `AddVoice3d(SoundFX[2])`: the
                    // body is aboard and the engines come up.
                    play(&mut commands, &ship.sounds, 5, 0.9);
                    let to = ship.home - ship.position;
                    if to.length_squared() > 1.0 {
                        ship.heading = (-to.x).atan2(-to.z);
                    }
                }
            }
            Phase::Return => {
                let to = ship.home - ship.position;
                let distance = to.length();
                if step >= distance {
                    // `RemoveCharacter(Ship.cindex)`: the body leaves with the
                    // hull once it is aboard.
                    if body_exists {
                        commands.entity(ship.body).despawn();
                    }
                    commands.entity(entity).despawn();
                    continue;
                }
                ship.position += to / distance * step;
                if distance > 0.5 {
                    ship.heading = (-to.x).atan2(-to.z);
                }
                if let Some(body) = body.as_mut() {
                    body.translation = ship.position - Vec3::Y * HOOK;
                }
            }
        }

        transform.translation = ship.position + Vec3::Y * bob;
        transform.rotation = Quat::from_rotation_y(ship.heading);

        // `Animation[0]` is the winch: forward on the way down, backward on the
        // way up, exactly as `AnimateShip` runs `FTime` in both directions.
        let positions = ship.model.pose(0, ship.clip.clamp(0.0, WINCH), false);
        for (mesh, corners) in &ship.parts {
            if let Some(mut mesh) = meshes.get_mut(mesh) {
                mesh.insert_attribute(
                    Mesh::ATTRIBUTE_POSITION,
                    corners
                        .iter()
                        .map(|&corner| positions[corner])
                        .collect::<Vec<_>>(),
                );
            }
        }
    }
}

/// The hull's own clip, with the sounds the console plays alongside it.
fn load() -> Option<Arc<Model>> {
    const FILES: [&str; 3] = ["SHIP2A.CAR", "SHIP2.CAR", "SHIP.CAR"];
    let roots = [MapKind::Carnivores2, MapKind::Carnivores, MapKind::IceAge];
    for kind in roots {
        let root = kind.data_root();
        for file in FILES {
            let path = Path::new(&root).join(file);
            if !path.is_file() {
                continue;
            }
            match dino::load_file(&path) {
                Ok(model) => {
                    info!(
                        file,
                        clips = model.animations.len(),
                        sounds = model.sounds.len(),
                        "loaded the transport"
                    );
                    return Some(model);
                }
                Err(error) => warn!("{error}"),
            }
        }
    }
    warn!("no transport model; kills will not be collected");
    None
}

fn ground(terrain: &Option<Res<ActiveTerrain>>, x: f32, z: f32) -> f32 {
    match terrain.as_ref() {
        Some(terrain) => terrain.height(x, z),
        None => world::terrain_height(x, z),
    }
}

fn play(commands: &mut Commands, sounds: &[Handle<AudioSource>], index: usize, volume: f32) {
    let Some(source) = sounds.get(index).cloned() else {
        return;
    };
    commands.spawn((
        AudioPlayer::new(source),
        PlaybackSettings::DESPAWN.with_volume(Volume::Linear(volume)),
    ));
}
