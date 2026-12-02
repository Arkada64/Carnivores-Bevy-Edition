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
use crate::game::audio;
use crate::game::dino::{self, Model};
use crate::game::player::Player;
use crate::game::rsc;
use crate::game::supply::{self, SupplyBag};
use crate::game::terrain::{ActiveTerrain, MapKind};
use crate::game::world;
use crate::game::{HuntSession, HuntWorld};

/// `InitShip`: how far out the hull starts and how far above its hovering
/// height it enters. Carnivores 1's own transport (`SHIP.CAR`) starts fifty
/// metres out at the height it will hover at; Carnivores 2's and Ice Age's
/// (`SHIP2A.CAR`, `SHIP2.CAR`) start ninety metres out and four metres higher,
/// and settle down as they arrive. The standoff is walked out on both axes, on
/// whichever side of the hunter is inside the map.
fn arrival(file: &str) -> (f32, f32) {
    match file {
        "SHIP.CAR" => (50.0, 0.0),
        _ => (90.0, 4.0),
    }
}
/// `DeltaY = 2048 + DinoInfo[..].ShDelta * scale`: how far the hull's belly
/// rides above the ground with no body under it. A carcass adds its own height
/// on top, so a tall animal lifts the hull with it instead of standing through
/// the magnet. It is the platform's stowed drop (5.4 m at the hull's scale),
/// the winch's reach and the gap above the body, measured off `SHIP2A.CAR`.
const HOVER: f32 = SCALE * PLATFORM_STOW + REACH + GAP;
/// How far the platform pays out to reach a carcass, in metres.
const REACH: f32 = 5.0;
/// Air left between the platform's underside and the body it picks up.
const GAP: f32 = 0.3;
/// `l = TimeDt * speed / 16` in world units at `speed` 24, in metres a second:
/// one unit of `Ship.speed` is 0.244 m/s.
const SPEED_PER_UNIT: f32 = 0.244;
/// `DeltaFunc(Ship.speed, vspeed, TimeDt / 200)`: the engines spool up by five
/// of those units a second, so a hull leaving its standoff takes nearly five
/// seconds to reach `speed 24`.
const ACCELERATION: f32 = 5.0;
/// How long the transport takes to answer a call, in seconds.
///
/// Neither original waits at all: `AnimateShip` calls `InitShip` on the very
/// frame a carcass is queued, so the hull is already ninety metres out while
/// the body is still falling and the whole lift is over inside half a minute.
/// That reads as a service that was hovering overhead all along. The port gives
/// the call a wait: the pilot answers at once (`AddVoicev` runs in
/// `AddShipTask`, on the kill), and the hull sets off five seconds later — long
/// enough to hear the answer and finish with the body, short enough that the
/// engines start while the hunter is still standing over it.
pub const CALL_DELAY: f32 = 5.0;
/// Seconds the jet takes to come up to its level on the way in. The crossing is
/// fifteen to twenty seconds, so the ramp is over while the hull is still
/// short of the carcass and the distance falloff carries it the rest of the way.
const JET_FADE: f32 = 6.0;
/// `ShipModel.Animation[0].AniTime`: 21 frames at 5 fps.
const WINCH: f32 = 4.2;
/// How long a supply bag takes to fall from the hull to the ground.
const BAG_FALL: f32 = 1.4;
/// Where the stowed platform's underside hangs under the hull, in the hull
/// model's own metres. The clip pays out 7.05 m further by its last frame, which
/// is more than the hull is high — the winch has to stop at the body.
const PLATFORM_STOW: f32 = 2.7;
/// The console doubles every character model on load (`x *= 2; y *= 2;
/// z *= -2`); the hull reads at that size next to the animals.
const SCALE: f32 = 2.0;

/// A kill waiting for the transport. `ShipTask` in the originals is a queue, so
/// two bodies dropped in a row are collected one after the other.
#[derive(Resource, Default)]
pub struct ShipQueue {
    pending: Vec<Call>,
}

/// One call in the queue: what the transport was asked for, how long it still
/// has to wait before setting off, and whether the pilot has answered yet. The
/// clock starts at the kill, not at the front of the queue, so two bodies
/// dropped in a row are each served a minute after their own shot.
struct Call {
    task: ShipTask,
    wait: f32,
    announced: bool,
}



/// What the transport has been called for. A hunt can call it for a carcass or,
/// with Ice Age's supply drop packed, for a bag of ammunition.
pub enum ShipTask {
    Collect { body: Entity, position: Vec3 },
    Supply { position: Vec3 },
}

/// Queues a body for collection. Called from the shot that killed it.
pub fn collect(queue: &mut ShipQueue, body: Entity, position: Vec3) {
    queue.pending.push(Call {
        task: ShipTask::Collect { body, position },
        wait: CALL_DELAY,
        announced: false,
    });
}

/// Queues a supply drop: `resupply.NFO`'s bag, lowered where it is asked for.
pub fn resupply(queue: &mut ShipQueue, position: Vec3) {
    queue.pending.push(Call {
        task: ShipTask::Supply { position },
        wait: CALL_DELAY,
        announced: false,
    });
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
    /// The clip value at which the platform's underside reaches the pickup
    /// height; paying out further would drive it into the ground.
    lower_clip: f32,
    /// Metres from the hull's own origin down to the ground for this body.
    hover: f32,
    /// How much higher than `hover` the hull enters, trimmed off as it settles
    /// over the carcass.
    entry: f32,
    /// `Ship.speed` in the console's units: 0 at rest, 24 flat out.
    speed: f32,
    /// The model corners that ride the winch, measured off the clip's ends.
    platform: Vec<usize>,
    /// The body on the hook, if this run is collecting one.
    body: Option<Entity>,
    /// A supply run: no carcass, a bag of ammunition instead.
    supply: bool,
    /// The bag this run lowered, once it has left the hull.
    dropped: Option<Entity>,
    /// Where that bag started and where it lands.
    bag_from: f32,
    bag_ground: f32,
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
    /// Lowering a supply bag to the ground.
    Drop,
    /// Carrying it home.
    Return,
}

/// Sends the next waiting hull out. One ship at a time, as the console runs it.
#[allow(clippy::too_many_arguments)]
pub fn dispatch(
    time: Res<Time>,
    mut commands: Commands,
    mut queue: ResMut<ShipQueue>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
    mut audio: ResMut<Assets<AudioSource>>,
    mut session: ResMut<HuntSession>,
    player: Query<&Transform, (With<Player>, Without<Ship>, Without<Animal>, Without<SupplyBag>)>,
    ships: Query<(), With<Ship>>,
    bodies: Query<(&Transform, &Animal, Option<&Mesh3d>), Without<Ship>>,
    terrain: Option<Res<ActiveTerrain>>,
) {
    // Every call waits out `CALL_DELAY` before the transport is even considered.
    let dt = time.delta_secs();
    for call in queue.pending.iter_mut() {
        call.wait = (call.wait - dt).max(0.0);
    }
    // The pilot answers at once (`AddVoicev` runs in `AddShipTask`, on the
    // kill). It is the hunter's only confirmation that the transport has his
    // coordinates; the hull is the part that takes its time. The voice plays
    // flat, not from the hull, so it is audible however far out it is.
    if queue.pending.iter().any(|call| !call.announced) {
        let voice = load().and_then(|(model, _, _)| {
            let (_, pcm) = model.sounds.get(3)?;
            Some(audio.add(AudioSource {
                bytes: rsc::pcm_wav(&normalised(pcm)).into(),
            }))
        });
        if let Some(voice) = voice {
            play(&mut commands, &[voice], 0, 1.0);
            session.ship_acknowledged += 1;
        }
        for call in queue.pending.iter_mut() {
            call.announced = true;
        }
    }
    if !ships.is_empty() || queue.pending.is_empty() {
        return;
    }
    // Bodies that are already gone take their call with them.
    queue.pending.retain(|call| match &call.task {
        ShipTask::Collect { body, .. } => bodies.get(*body).is_ok(),
        ShipTask::Supply { .. } => true,
    });
    if queue.pending.is_empty() {
        return;
    }
    // Nothing sets off until its call has waited.
    if queue.pending[0].wait > 0.0 {
        return;
    }
    let call = queue.pending.remove(0).task;

    let Some((model, standoff, entry)) = load() else {
        queue.pending.clear();
        return;
    };
    let platform = platform_corners(&model);
    let lower_clip = lower_clip(&model, &platform);
    let (body, position, supply) = match call {
        ShipTask::Collect { body, position } => (Some(body), position, false),
        ShipTask::Supply { position } => (None, position, true),
    };
    // How tall the carcass is *as it lies*. `Animal::height` is the model's
    // standing height, and a body is drawn in its death pose — usually flat on
    // its side — so hovering for the standing height left the corpse hanging a
    // whole body-length below the magnet. The mesh is the pose actually drawn.
    let body_height = body
        .and_then(|body| bodies.get(body).ok())
        .map(|(_, animal, mesh)| posed_top(&meshes, mesh).unwrap_or(animal.height))
        .unwrap_or(3.0);
    let hover = HOVER + body_height;

    let art = animals::art_from_model(&model, &mut materials, &mut images);
    let built = animals::build_animal_mesh(&art, &mut meshes);
    // The transport's samples are mastered quiet — the pilot's lines peak at a
    // sixth of full scale — and the island's wind buries them. Lift each cue to
    // the same headroom the rest of the game's sounds play at.
    let sounds: Vec<Handle<AudioSource>> = model
        .sounds
        .iter()
        .map(|(_, pcm)| {
            audio.add(AudioSource {
                bytes: rsc::pcm_wav(&normalised(pcm)).into(),
            })
        })
        .collect();

    let hunter = player
        .single()
        .map(|transform| transform.translation)
        .unwrap_or(position);
    // `InitShip` walks both axes out from the hunter, flipping to the other side
    // when that would put the hull off the map.
    let mut home = Vec3::new(
        if hunter.x - standoff < 1.0 {
            hunter.x + standoff
        } else {
            hunter.x - standoff
        },
        hunter.y,
        if hunter.z - standoff < 1.0 {
            hunter.z + standoff
        } else {
            hunter.z - standoff
        },
    );
    home.y = ground(&terrain, home.x, home.z) + hover + entry;
    let target = Vec3::new(
        position.x,
        ground(&terrain, position.x, position.z) + hover,
        position.z,
    );

    let to_target = target - home;
    // The console never aims the hull on the way in: it keeps whatever heading
    // it had (north, when a hunt starts) and `AnimateShip` swings it round to
    // face the carcass, holding the engines until it is within 0.4 rad.
    let _ = to_target;
    let heading = 0.0;

    // `if (Ship.speed>0 && _s==0) AddVoice3d(SoundFX[2])`: the engines spool up
    // as the hull gets under way. It is dispatched a hundred-odd metres out and
    // `audio::gain` puts it near silence there, so the first thing the hunter
    // hears is the jet swelling as the hull comes over, not a jet in his ear.
    play_at(&mut commands, &sounds, 2, 0.55, home, hunter);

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
            lower_clip,
            hover,
            entry,
            speed: 0.0,
            platform,
            body,
            supply,
            dropped: None,
            bag_from: 0.0,
            bag_ground: 0.0,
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
                // Silent until `update_loops` brings it up: a hull a standoff
                // away would otherwise arrive already talking.
                PlaybackSettings::LOOP.with_volume(Volume::Linear(0.0)),
                // The jet follows the hull, so its gain has to follow the
                // hunter as well; `audio::update_loops` rewrites it, and ramps
                // it in over `JET_FADE` so the approach is heard coming.
                audio::SpatialVoice {
                    volume: 0.45,
                    range: audio::SHIP_RANGE,
                    fade_in: JET_FADE,
                    age: 0.0,
                },
                // The child needs a transform of its own to inherit the hull's:
                // without one it has no `GlobalTransform`, so the falloff system
                // never matched it and the mixer played it flat — the jet sat on
                // the hunter's head instead of crossing the island with the ship.
                Transform::default(),
            ));
        });
        session.ship_jets += 1;
    }
}

/// One frame of the flight (`AnimateShip`).
pub fn animate(
    time: Res<Time>,
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
    mut ships: Query<(Entity, &mut Ship, &mut Transform)>,
    mut bodies: Query<(&mut Transform, &mut Animal, Option<&Mesh3d>), Without<Ship>>,
    mut bags: Query<&mut Transform, (With<SupplyBag>, Without<Ship>, Without<Animal>)>,
    terrain: Option<Res<ActiveTerrain>>,
    player: Query<&Transform, (With<Player>, Without<Ship>, Without<Animal>, Without<SupplyBag>)>,
    mut session: ResMut<HuntSession>,
) {
    let dt = time.delta_secs().min(0.1);
    // Every mechanical cue is `AddVoice3d` in the console: it belongs to the
    // hull, not to the hunter's headphones, so it falls off with distance.
    let listener = player.single().map(|at| at.translation).unwrap_or(Vec3::ZERO);
    if dt <= 0.0 {
        return;
    }
    let bob = (time.elapsed_secs() * 1.3).sin() * 0.22;

    for (entity, mut ship, mut transform) in &mut ships {
        let body_exists = ship.body.is_some_and(|body| bodies.contains(body));
        let mut body = ship.body.and_then(|body| bodies.get_mut(body).ok());

        match ship.phase {
            Phase::Inbound => {
                // Over the ground it has to cover, not through the air: it
                // enters `entry` metres high and trims that off as it settles,
                // so the 3D distance would never reach zero.
                let to = Vec3::new(
                    ship.target.x - ship.position.x,
                    0.0,
                    ship.target.z - ship.position.z,
                );
                let distance = to.length();
                // It turns before it comes: the bearing swings round at about a
                // radian and a half a second, and the engines hold until the
                // hull is within `AnimateShip`'s 0.4 rad of its target.
                let facing = steer(&mut ship.heading, bearing(to), dt);
                let step = throttle(&mut ship, distance, facing, dt);
                if step >= distance && facing {
                    ship.position.x = ship.target.x;
                    ship.position.z = ship.target.z;
                    ship.timer = 0.0;
                    ship.clip = 0.0;
                    if ship.supply {
                        // A supply run pays nothing out: the bag drops from
                        // under the hull once the transport is over the spot.
                        let start = ship.target
                            + Vec3::Y
                                * (SCALE * platform_bottom(&ship.model, &ship.platform, 0.0)
                                    - 0.6);
                        ship.bag_from = start.y;
                        ship.bag_ground = ground(&terrain, start.x, start.z);
                        ship.dropped = supply::spawn_bag(
                            &mut commands,
                            &mut meshes,
                            &mut materials,
                            &mut images,
                            start,
                        );
                        ship.phase = Phase::Drop;
                    } else {
                        ship.phase = Phase::Lower;
                        // `AddVoice3d(SoundFX[1])`: the transporter motor. It
                        // runs while the magnet pays out and on into the lift,
                        // so starting it here is what makes the drop audible.
                        play_at(&mut commands, &ship.sounds, 1, 1.0, ship.position, listener);
                        session.ship_magnet += 1;
                    }
                } else if facing && distance > 1e-3 {
                    ship.position += to / distance * step;
                }
                // The hull follows the ground it crosses, the way the console's
                // `AnimateShip` does, instead of holding the altitude it left
                // with: a hill between the two points used to be flown through.
                // `entry` rides on top until the hull is over the carcass, where
                // `InitShip`'s extra height is trimmed off.
                let desired = ground(&terrain, ship.position.x, ship.position.z)
                    + ship.hover
                    + ship.entry;
                ship.position.y += (desired - ship.position.y) * (dt * 3.0).min(1.0);
            }
            Phase::Lower => {
                // The clip's first frame has the platform stowed under the hull
                // and its last has it hanging 7 m down its chains — twice what
                // the hull is high — so the winch stops at the body instead of
                // paying all the way out into the terrain.
                ship.timer += dt;
                ship.clip = ship.timer.min(ship.lower_clip);
                settle(&mut ship, dt);
                if ship.timer >= ship.lower_clip {
                    ship.phase = Phase::Hoist;
                    ship.timer = 0.0;
                    // `AddVoice(SoundFX[4])`: the hook has reached the body,
                    // played flat as the original's `AddVoice` does.
                    play(&mut commands, &ship.sounds, 4, 1.0);
                }
            }
            Phase::Hoist => {
                ship.timer += dt;
                ship.clip = (ship.lower_clip - ship.timer).max(0.0);
                settle(&mut ship, dt);
                if let Some(body) = body.as_mut() {
                    let (transform, animal, mesh) = body;
                    // The body's back rides against the platform's underside, so
                    // it rises glued to the magnet instead of on a hook point
                    // that only the line above it knows about. Its back is the
                    // top of the pose it is drawn in, not the standing animal.
                    let hull = ship.position + Vec3::Y * bob;
                    let bottom = hull.y
                        + SCALE * platform_bottom(&ship.model, &ship.platform, ship.clip);
                    let top = posed_top(&meshes, *mesh).unwrap_or(animal.height);
                    transform.translation = Vec3::new(hull.x, bottom - top, hull.z);
                    // The body swings up onto an even keel under the platform
                    // instead of staying where it fell.
                    transform.rotation =
                        Quat::from_rotation_y(transform.rotation.to_euler(EulerRot::YXZ).0);
                    // The death topple stops writing the transform from here on.
                    animal.carried = true;
                }
                if ship.clip <= 0.0 {
                    ship.phase = Phase::Return;
                    ship.timer = 0.0;
                    // `AddVoice(SoundFX[5])` and `AddVoice3d(SoundFX[2])`: the
                    // body is aboard and the engines come up.
                    play(&mut commands, &ship.sounds, 5, 1.0);
                    play_at(&mut commands, &ship.sounds, 2, 0.9, ship.position, listener);
                }
            }
            Phase::Drop => {
                ship.timer += dt;
                settle(&mut ship, dt);
                // The bag falls the two or three metres to the ground, gaining
                // speed as it goes, and stays there to be picked up.
                if let Some(bag) = ship.dropped {
                    if let Ok(mut bag) = bags.get_mut(bag) {
                        let fall = (ship.timer / BAG_FALL).min(1.0);
                        let eased = fall * fall;
                        bag.translation.y =
                            ship.bag_ground + (ship.bag_from - ship.bag_ground) * (1.0 - eased);
                    }
                }
                if ship.timer >= BAG_FALL {
                    ship.phase = Phase::Return;
                    ship.timer = 0.0;
                    // `AddVoice3d(SoundFX[2])`: the engines come up for home.
                    play_at(&mut commands, &ship.sounds, 2, 0.8, ship.position, listener);
                }
            }
            Phase::Return => {
                let to = ship.home - ship.position;
                let flat = Vec3::new(to.x, 0.0, to.z);
                let distance = flat.length();
                let facing = steer(&mut ship.heading, bearing(flat), dt);
                let step = throttle(&mut ship, distance, facing, dt);
                if step >= distance && facing {
                    // `RemoveCharacter(Ship.cindex)`: the body leaves with the
                    // hull once it is aboard.
                    if let Some(body) = ship.body.filter(|_| body_exists) {
                        commands.entity(body).despawn();
                    }
                    commands.entity(entity).despawn();
                    continue;
                }
                if facing && distance > 1e-3 && to.length() > 1e-3 {
                    ship.position += to.normalize() * step;
                }
                if let Some(body) = body.as_mut() {
                    let (transform, animal, mesh) = body;
                    // Carried on the hull's own magnet: it follows it in x and z
                    // too, instead of being left behind where the body fell.
                    let hull = ship.position + Vec3::Y * bob;
                    let bottom = hull.y
                        + SCALE * platform_bottom(&ship.model, &ship.platform, 0.0);
                    let top = posed_top(&meshes, *mesh).unwrap_or(animal.height);
                    transform.translation = Vec3::new(hull.x, bottom - top, hull.z);
                    animal.carried = true;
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

/// The hull's own clip, with the sounds the console plays alongside it, and how
/// far out and how high this game's transport enters.
fn load() -> Option<(Arc<Model>, f32, f32)> {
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
                    let (standoff, entry) = arrival(file);
                    return Some((model, standoff, entry));
                }
                Err(error) => warn!("{error}"),
            }
        }
    }
    warn!("no transport model; kills will not be collected");
    None
}

/// The corners that ride the winch, found by comparing the clip's two ends: the
/// rest of the hull does not move in `Animation[0]`.
fn platform_corners(model: &Model) -> Vec<usize> {
    let stowed = model.pose(0, 0.0, false);
    let paid_out = model.pose(0, WINCH, false);
    stowed
        .iter()
        .zip(&paid_out)
        .enumerate()
        .filter(|(_, (a, b))| (a[1] - b[1]).abs() > 0.05)
        .map(|(corner, _)| corner)
        .collect()
}

/// The platform's underside for a winch clip, in the hull model's own metres.
fn platform_bottom(model: &Model, platform: &[usize], clip: f32) -> f32 {
    let positions = model.pose(0, clip.clamp(0.0, WINCH), false);
    platform
        .iter()
        .map(|&corner| positions[corner][1])
        .fold(f32::MAX, f32::min)
}

/// The clip value at which the platform's underside sits `GAP` above a body the
/// hull is hovering for. The winch stops there: the clip reaches 7 m down, more
/// than the hull is high, so playing it to the end would bury the magnet.
fn lower_clip(model: &Model, platform: &[usize]) -> f32 {
    let wanted = (GAP - HOVER) / SCALE;
    let (mut low, mut high) = (0.0, WINCH);
    for _ in 0..24 {
        let mid = (low + high) * 0.5;
        if platform_bottom(model, platform, mid) > wanted {
            low = mid;
        } else {
            high = mid;
        }
    }
    (low + high) * 0.5
}

/// How far a body reaches above its own origin, in metres: the highest vertex
/// of the mesh as it is drawn this frame. A carcass is drawn in its death pose —
/// lying flat on its side — so the model's standing height is nowhere near where
/// its back is, and hanging it by that height left it floating under the magnet.
fn posed_top(meshes: &Assets<Mesh>, mesh: Option<&Mesh3d>) -> Option<f32> {
    let positions = meshes.get(&mesh?.0)?.attribute(Mesh::ATTRIBUTE_POSITION)?;
    let bevy::mesh::VertexAttributeValues::Float32x3(values) = positions else {
        return None;
    };
    values
        .iter()
        .map(|vertex| vertex[1])
        .fold(None, |top: Option<f32>, y| Some(top.map_or(y, |best| best.max(y))))
}

/// The bearing that faces `to`, in the hull's own convention.
fn bearing(to: Vec3) -> f32 {
    (-to.x).atan2(-to.z)
}

/// Swings the hull towards `wanted` at the console's rate and says whether it is
/// close enough to fly: `AnimateShip` holds the engines while the bearing is
/// more than 0.4 rad off.
fn steer(heading: &mut f32, wanted: f32, dt: f32) -> bool {
    use std::f32::consts::{PI, TAU};
    let mut diff = wanted - *heading;
    while diff > PI {
        diff -= TAU;
    }
    while diff < -PI {
        diff += TAU;
    }
    // `rspd = Ship.rspeed * TimeDt / 1024` works out at a radian and a half a
    // second, so a hull called from behind takes about two seconds to swing
    // round before it comes.
    let rate = 1.6 * dt;
    if diff.abs() <= rate {
        *heading = wanted;
        diff = 0.0;
    } else {
        *heading += rate.copysign(diff);
        diff -= rate.copysign(diff);
    }
    diff.abs() < 0.4
}

/// One frame of `AnimateShip`'s engine: `vspeed = 1 + L/128` (capped at 24, and
/// 24 whenever it is carrying a body), the engines only push while the hull is
/// pointed at its target, and `Ship.speed` closes on that by `ACCELERATION` a
/// second. Returns the metres this frame covers.
fn throttle(ship: &mut Ship, distance: f32, facing: bool, dt: f32) -> f32 {
    let wanted = if facing {
        (1.0 + distance * 2.0).min(24.0)
    } else {
        0.0
    };
    ship.speed = if wanted > ship.speed {
        (ship.speed + ACCELERATION * dt).min(wanted)
    } else {
        wanted
    };
    ship.speed * SPEED_PER_UNIT * dt
}

/// Keeps the hull over its target and trims `entry` off its height the slow way,
/// as `DeltaFunc(Ship.pos.y, Ship.tgpos.y, ...)` does.
fn settle(ship: &mut Ship, dt: f32) {
    ship.position.x = ship.target.x;
    ship.position.z = ship.target.z;
    ship.position.y += (ship.target.y - ship.position.y) * (dt * 0.7).min(1.0);
}

fn ground(terrain: &Option<Res<ActiveTerrain>>, x: f32, z: f32) -> f32 {
    match terrain.as_ref() {
        Some(terrain) => terrain.height(x, z),
        None => world::terrain_height(x, z),
    }
}

/// Lifts a cue to a common peak so the quiet transport samples are not lost
/// under the wind: the pilot's lines are mastered at about a sixth of full
/// scale, the jet at two thirds.
fn normalised(pcm: &[u8]) -> Vec<u8> {
    let mut peak = 0i32;
    for sample in pcm.chunks_exact(2) {
        let value = i16::from_le_bytes([sample[0], sample[1]]) as i32;
        peak = peak.max(value.abs());
    }
    if peak == 0 || peak >= 30_000 {
        return pcm.to_vec();
    }
    let gain = 30_000.0 / peak as f32;
    let mut lifted = pcm.to_vec();
    for sample in lifted.chunks_exact_mut(2) {
        let value = i16::from_le_bytes([sample[0], sample[1]]) as f32 * gain;
        let value = value.clamp(-32_768.0, 32_767.0) as i16;
        sample.copy_from_slice(&value.to_le_bytes());
    }
    lifted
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

/// One of the hull's own cues, placed at the hull.
fn play_at(
    commands: &mut Commands,
    sounds: &[Handle<AudioSource>],
    index: usize,
    volume: f32,
    at: Vec3,
    listener: Vec3,
) {
    let Some(source) = sounds.get(index).cloned() else {
        return;
    };
    audio::play_at(commands, source, at, volume, audio::SHIP_RANGE, listener);
}
