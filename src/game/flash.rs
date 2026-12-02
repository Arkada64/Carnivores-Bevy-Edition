//! The muzzle blast and the smoke it leaves.
//!
//! The PC originals never drew a flash: `DrawPostObjects` raises the near model
//! and steps its fire clip, and nothing leaves the barrel. The port adds one
//! because the fire clip alone reads as a sound rather than a shot. There is
//! still no tracer — the originals' bullets are instantaneous hitscans, and a
//! streak on screen would be something the games never had.
//!
//! This is the second system. The first pinned a quad to the barrel's rest
//! position, as a child of the weapon model, drawn at the model's own depth.
//! Two things were wrong with it, and both showed worst on the phone's
//! revolver:
//!
//! * The near model's recoil is applied to its *mesh*, not its entity, and the
//!   near model carries a thousand of depth bias so the world can never cover
//!   it. A flare at the rest muzzle was therefore both left behind by the
//!   moving barrel and drawn *behind* it, so it only appeared once the gun had
//!   kicked out of the way — which is exactly the "lag" it looked like.
//! * A single quad in the model's plane could be edge-on, and its scale was
//!   taken from the model's own units, which the revolver's 15× model makes
//!   meaningless.
//!
//! A second lag was not the flash at all: the phones' revolver spends the first
//! five frames of its fire clip standing still before the hammer falls, so the
//! gun sat unmoved for a sixth of a second after the bang and then kicked. That
//! lead-in is skipped (`viewmodel::fire_lead`), so the blast and the recoil now
//! start together.
//!
//! Now the blast lives in camera space, on the camera rather than the gun, and
//! is re-aimed every frame at the barrel's *current* end cap (the muzzle point
//! is followed through the pose in `viewmodel::animate`). It is drawn with more
//! depth bias than the near model, so the gun cannot cover it, and it faces the
//! eye: a billboard at the muzzle. A little smoke follows it out of the barrel —
//! two grey puffs that drift up and towards the eye, growing and fading, subtle
//! enough to be noticed only when the shot is over.

use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::RenderLayers;
use bevy::image::Image;
use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

use crate::game::armoury;
use crate::game::climate::Climate;
use crate::game::player::Player;
use crate::game::viewmodel::{self, ViewModel};
use crate::game::weapon;
use crate::game::{HuntSession, HuntWorld};

/// Seconds the flare is on screen: about four frames at 60 Hz, the length of a
/// muzzle flash on film.
pub const FLASH_TIME: f32 = 0.075;

/// Seconds the smoke hangs in front of the gun.
pub const SMOKE_TIME: f32 = 1.50;

/// Depth bias for the blast and the smoke. The near model draws with 1000 so it
/// always covers the world; anything that comes out of its barrel has to beat
/// that or the barrel covers the flash, which is what the old system did.
const FX_DEPTH: f32 = 4000.0;

/// Smoke inside the optic: the puffs born under the scope's window. The plate is
/// an annulus whose hole is 0.119 m in radius at 2.04 m from the eye, so at
/// three metres the view is a circle about 0.17 m across — the puffs are born
/// under that edge and rise into it.
const SCOPE_PUFFS: u32 = 10;
/// Diameter of one of them at birth, in metres at three metres out. The
/// window's radius there is about 0.15 m, so a puff is a third of it.
const SCOPE_SMOKE: f32 = 0.12;
/// How far below the optic's centre the puffs are born, in camera-space metres
/// at three metres: at the window's bottom edge, so the curl is in view from
/// the first frame and rises from there.
const SCOPE_FLOOR: f32 = -0.17;

/// How long the powder's light shows: a touch longer than the flare, so the
/// last of it washes over the ground after the burst has gone.
const MUZZLE_LIGHT_TIME: f32 = 0.09;
/// The light's peak, in lumens, in the dark. The burst is unlit art — a bright
/// sprite — and this is what tells the eye it is a light rather than a sticker:
/// it reaches the ground, the smoke and the gun.
const MUZZLE_LIGHT: f32 = 1_200_000.0;
/// How fast daylight takes that light away. Squared, so the last of it goes
/// only as the sun sets: at noon a flash lights nothing, at dusk it is already
/// most of the way back.
fn powder_light(climate: &Climate) -> f32 {
    let dark = 1.0 - climate.daylight();
    MUZZLE_LIGHT * dark * dark
}

/// The shared blast and smoke art, built once.
#[derive(Resource)]
pub struct MuzzleArt {
    mesh: Handle<Mesh>,
    /// White-hot core of the flare. A template: every burst takes its own copy
    /// so its alpha can burn out on its own.
    core: StandardMaterial,
    /// The warm, wider sheet around it, likewise a template.
    petal: StandardMaterial,
    /// A template for one puff; every puff gets its own copy so its alpha can
    /// burn down on its own.
    smoke: StandardMaterial,
}

impl FromWorld for MuzzleArt {
    fn from_world(world: &mut World) -> Self {
        let mesh = world.resource_mut::<Assets<Mesh>>().add(quad());
        let flare = world.resource_mut::<Assets<Image>>().add(flare());
        let puff = world.resource_mut::<Assets<Image>>().add(puff());
        let core = StandardMaterial {
            base_color: Color::srgb(1.0, 0.97, 0.88),
            base_color_texture: Some(flare.clone()),
            alpha_mode: AlphaMode::Blend,
            unlit: true,
            cull_mode: None,
            depth_bias: FX_DEPTH,
            ..default()
        };
        let petal = StandardMaterial {
            base_color: Color::srgb(1.0, 0.72, 0.34),
            base_color_texture: Some(flare),
            alpha_mode: AlphaMode::Blend,
            unlit: true,
            cull_mode: None,
            depth_bias: FX_DEPTH,
            ..default()
        };
        let smoke = StandardMaterial {
            base_color: Color::srgba(0.66, 0.65, 0.62, 0.0),
            base_color_texture: Some(puff),
            alpha_mode: AlphaMode::Blend,
            unlit: true,
            cull_mode: None,
            depth_bias: FX_DEPTH,
            ..default()
        };
        Self {
            mesh,
            core,
            petal,
            smoke,
        }
    }
}

/// One layer of a muzzle blast. Two per shot: the core and a wider sheet.
#[derive(Component)]
pub struct Flash {
    life: f32,
    /// Diameter at birth, in metres of camera space.
    size: f32,
    spin: f32,
    /// 0 for the core, 1 for the wide sheet.
    kind: u8,
    /// Its own copy of the flare material, so the burst burns out instead of
    /// vanishing at full brightness.
    material: Handle<StandardMaterial>,
    /// How far the layer turns over the burst's life, in radians: the core and
    /// the wide sheet turn opposite ways, which is what reads as a flicker
    /// across the four frames the flare is up.
    turn: f32,
    /// The near model it came out of, followed so the blast rides the recoil.
    gun: Entity,
    /// Which bore it came out of, either side of the centre line in model
    /// space: a double barrel alternates. Zero for a gun with one barrel.
    bore: f32,
    /// That model's own (unchanging) offset and scale in camera space.
    gun_at: Transform,
}

/// The light a blast throws, at the bore. Not parented to anything: it is lit
/// at where the muzzle was, and lasts a few frames longer than the flare.
#[derive(Component)]
pub struct MuzzleLight {
    life: f32,
    /// Lumens at full, which the burn multiplies down.
    peak: f32,
}

/// One smoke puff, in the world; it does not follow the gun or the eye once
/// born, it only keeps turning to face the hunter. Inside the optic the puffs
/// are the exception: there they are hung on the camera, so the curl rises up
/// the scope's window rather than drifting out of the frame.
#[derive(Component)]
pub struct Smoke {
    age: f32,
    life: f32,
    size: f32,
    /// Metres per second, in world space, or camera space when `local`.
    drift: Vec3,
    /// The puff's own turn, kept as it billboards.
    spin: f32,
    material: Handle<StandardMaterial>,
    /// Hung on the camera rather than born in the world.
    local: bool,
    /// Grey of the puff, which the drift writes each frame.
    tint: Vec3,
    /// How thick it starts out at its brightest.
    opacity: f32,
}

/// Fires the blast and the smoke the frame a shot leaves.
///
/// Watches the shot counter rather than being called by the trigger, and runs
/// after the hunt step, so `ViewModel::muzzle_now` is already the barrel's pose
/// for the frame the gun went off.
pub fn spawn_on_shot(
    mut session: ResMut<HuntSession>,
    mut seen: Local<Option<u32>>,
    // The gun last fired and how many shots it has had, so the double barrel's
    // blast can alternate between its bores rather than sit on the rib.
    mut fired: Local<(usize, u32)>,
    art: Res<MuzzleArt>,
    climate: Res<Climate>,
    views: Query<(Entity, &ViewModel, &Transform, &ChildOf)>,
    camera_at: Query<&GlobalTransform, With<Player>>,
    mut commands: Commands,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let shots = session.shots;
    let previous = *seen;
    *seen = Some(shots);
    let Some(previous) = previous else {
        return;
    };
    // A fresh hunt puts the counter back to zero; that is not a shot.
    if shots <= previous || !armoury::has_muzzle(session.weapon) {
        return;
    }
    let Some((gun, view, gun_at, child)) = views
        .iter()
        .find(|(_, view, _, _)| view.weapon == session.weapon)
    else {
        return;
    };
    let camera = child.parent();

    // A double barrel fires one bore at a time, right then left as its front
    // trigger is the right barrel's: the blast comes out of the bore this shot
    // was in, and the next shot takes the other.
    if fired.0 != session.weapon {
        *fired = (session.weapon, 0);
    }
    let bore = view.bores[(fired.1 % 2) as usize];
    fired.1 += 1;

    // Sized as an angle off the bore, not as a fraction of the barrel's
    // distance: a long gun holds its muzzle half a metre from the eye, and
    // scaling by that reach made its blast half the screen. At 0.11 the core
    // covers about six degrees whichever gun fired it.
    let reach = gun_at.transform_point(view.muzzle_now).length().max(0.08);
    let scale = flash_scale(session.weapon);
    let size = (reach * 0.11 * scale).max(0.015);
    let at = blast_point(view.muzzle_now + Vec3::X * bore, gun_at, size);

    // Through the optic there is no blast to see. The bore sits under the
    // scope, and the plate's black ring covers the screen, so a flare at the
    // muzzle lands on the frame rather than in the window; what a scope does
    // show is the bore's smoke, curling up into the bottom of the view. So a
    // scoped shot leaves smoke and no flash.
    if weapon::scoped(session.weapon, session.weapon_state) {
        session.smoke_puffs += SCOPE_PUFFS;
        for n in 0..SCOPE_PUFFS {
            let h = hash(shots.wrapping_mul(13).wrapping_add(n as u32 * 37));
            let h2 = hash(shots.wrapping_add(n as u32 * 1291 + 7));
            let mut material = art.smoke.clone();
            // Unlike the world's puffs this one keeps its depth: the plate has
            // to be able to cover it, or the curl paints over the frame.
            material.depth_bias = 0.0;
            let material = materials.add(material);
            let size = SCOPE_SMOKE * (0.8 + h2 * 0.5);
            commands.spawn((
                HuntWorld,
                NotShadowCaster,
                // Drawn in the near pass with the plate, which has to mask it.
                RenderLayers::layer(viewmodel::VIEW_LAYER),
                Smoke {
                    // Born a frame or two old, so the curl is already in the
                    // window on the shot's own frame rather than a beat later.
                    age: 0.03 + 0.02 * n as f32,
                    life: 1.1 + h * 0.7,
                    size,
                    // Camera space, so the curl rises up the window whichever
                    // way the hunter is facing while the rifle comes down.
                    drift: Vec3::new((h - 0.5) * 0.14, 0.30 + h2 * 0.18, 0.02),
                    spin: h * std::f32::consts::TAU,
                    material: material.clone(),
                    local: true,
                    tint: Vec3::new(0.68, 0.68, 0.66),
                    opacity: 0.30,
                },
                Mesh3d(art.mesh.clone()),
                MeshMaterial3d(material),
                Visibility::Inherited,
                Transform::from_xyz(
                    (h - 0.5) * 0.26,
                    SCOPE_FLOOR - h2 * 0.09,
                    -3.0 - h * 0.8,
                )
                .with_rotation(Quat::from_rotation_z(h * std::f32::consts::TAU))
                .with_scale(Vec3::splat(size)),
                ChildOf(camera),
            ));
        }
        return;
    }

    // Deterministic variety from the shot number, so two shots never look the
    // same but a replay does.
    let a = hash(shots);
    let b = hash(shots.wrapping_add(101));
    // The core is a small, tight star and the wide sheet a soft, torn one. They
    // turn opposite ways over the burst's life, which is what keeps four frames
    // of the same art from reading as a still.
    let turn = 2.2 + a * 1.4;
    for (kind, spin) in [(0u8, a * std::f32::consts::TAU), (1, b * std::f32::consts::TAU)] {
        let template = if kind == 0 { &art.core } else { &art.petal };
        let material = materials.add(template.clone());
        commands.spawn((
            HuntWorld,
            NotShadowCaster,
            // In the near pass with the gun: the gun is drawn after the world
            // now, and a blast left in the world pass was covered by it.
            RenderLayers::layer(viewmodel::VIEW_LAYER),
            Flash {
                life: FLASH_TIME,
                size,
                spin,
                kind,
                material: material.clone(),
                turn: if kind == 0 { turn } else { -turn * 0.7 },
                gun,
                bore,
                gun_at: *gun_at,
            },
            Mesh3d(art.mesh.clone()),
            MeshMaterial3d(material),
            Visibility::Inherited,
            Transform::from_translation(at),
            ChildOf(camera),
        ));
    }

    // Smoke: one puff off the bore, one a little behind and above it. Pistols
    // make a thin curl, the shotguns a fuller one.
    //
    // It is born in the world, at where the bore was this frame, and stays
    // there: a curl of smoke hangs where the shot went off. Parented to the
    // camera, as it used to be, it rode the hunter's head and looked painted on
    // the lens.
    let eye = camera_at
        .get(camera)
        .cloned()
        .unwrap_or_default();
    // The powder's own light, at the bore. Short, and falling fast: it is the
    // one part of the burst that reaches the ground and the smoke.
    commands.spawn((
        HuntWorld,
        MuzzleLight {
            life: MUZZLE_LIGHT_TIME,
            peak: powder_light(&climate),
        },
        PointLight {
            color: Color::srgb(1.0, 0.72, 0.38),
            // Its system lights it on the first frame it is up.
            intensity: 0.0,
            range: 14.0,
            shadow_maps_enabled: false,
            ..default()
        },
        Transform::from_translation(eye.transform_point(at)),
    ));
    let puffs = if scale > 1.2 { 3 } else { 2 };
    session.smoke_puffs += puffs;
    for n in 0..puffs {
        let h = hash(shots.wrapping_mul(7).wrapping_add(n as u32 * 31));
        let h2 = hash(shots.wrapping_add(n as u32 * 977 + 5));
        let offset = Vec3::new((h - 0.5) * size * 0.35, (h2 - 0.35) * size * 0.30, 0.01);
        let spin = h * std::f32::consts::TAU;
        let mut material = art.smoke.clone();
        material.base_color = Color::srgba(0.66, 0.65, 0.62, 0.0);
        let material = materials.add(material);
        commands.spawn((
            HuntWorld,
            NotShadowCaster,
            Smoke {
                age: 0.0,
                life: SMOKE_TIME * (0.85 + h * 0.4),
                size: size * (1.35 + h2 * 0.5),
                // The drift is the puff rising and drifting the way the air
                // was moving, in world space: it does not carry on with the
                // hunter's stride.
                drift: Vec3::new((h - 0.5) * 0.16, 0.10 + h2 * 0.08, 0.07 + h * 0.06),
                spin,
                material: material.clone(),
                local: false,
                tint: Vec3::new(0.58, 0.57, 0.55),
                opacity: 0.50,
            },
            Mesh3d(art.mesh.clone()),
            MeshMaterial3d(material),
            Visibility::Inherited,
            Transform::from_translation(eye.transform_point(at + offset))
                .with_rotation(eye.rotation() * Quat::from_rotation_z(spin))
                .with_scale(Vec3::splat(size * 0.7)),
        ));
    }
}

/// The bore's position in a pose, in camera space, out past the muzzle's last
/// vertices.
///
/// The near pass tests the gun against itself, so a flare centred on a bore is
/// half swallowed by the barrel it came out of — the solid rib between the
/// double barrel's two bores covered the heart of it outright. Drawn over the
/// gun instead (a pass with its own cleared depth) the burst showed through the
/// metal from any angle where the barrel crossed it. So it stays depth-tested
/// and is pushed out past the tips, where there is nothing left to cover it but
/// the rim it is blooming from.
fn blast_point(muzzle_now: Vec3, gun_at: &Transform, size: f32) -> Vec3 {
    let at = gun_at.transform_point(muzzle_now);
    let forward = at.normalize_or_zero();
    // Out past the tips by a radius and a half, and a hand's width up: the near
    // model's barrels are drawn over the flare wherever they overlap it, so the
    // burst has to clear the rim to be seen, but it stays on the bore's line and
    // touching the metal rather than floating over the gun.
    at + forward * (size * 1.5).max(0.02) + Vec3::Y * size * 0.15
}

/// How big a gun's blast is, relative to the barrel's own reach. The shotguns
/// throw the widest sheet; the pistol and the phone's revolver are the tidiest.
fn flash_scale(weapon: usize) -> f32 {
    match weapon {
        0 => 1.35, // shotgun
        1 => 0.0,  // x-bow: no powder
        2 => 1.00, // scoped rifle
        3 => 0.78, // pistol
        4 => 1.45, // double-barrel
        5 => 1.00, // rifle
        // The revolver sits closest to the eye of the handguns, so its blast
        // would otherwise cover the barrel it came out of.
        6 => 0.62, // revolver
        _ => 0.95, // outside the seven
    }
}

/// How large the burst is at `age` — 0 as it is born, 1 as it goes out — as a
/// multiple of the size the shot was built with.
///
/// It opens over its first fifth, then collapses and burns out. Starting small
/// and blooming is what makes it read as an explosion rather than a decal
/// switched on: the flare is up for four frames, and the first of them should
/// not already be the widest.
fn blast_shape(age: f32) -> f32 {
    let age = age.clamp(0.0, 1.0);
    let open = (age / 0.2).min(1.0);
    (0.8 + 0.45 * open) * (1.0 - age * age)
}

/// Burns the blast down, keeping it on the barrel as the recoil plays.
pub fn burn(
    time: Res<Time>,
    mut commands: Commands,
    mut flashes: Query<(Entity, &mut Flash, &mut Transform)>,
    views: Query<&ViewModel>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let dt = time.delta_secs().min(1.0 / 30.0);
    for (entity, mut flash, mut transform) in &mut flashes {
        flash.life -= dt;
        if flash.life <= 0.0 {
            commands.entity(entity).despawn();
            continue;
        }
        // Ride the gun: the muzzle moves through the fire clip, and the blast
        // stays at the end of the barrel rather than at where it rested.
        if let Ok(view) = views.get(flash.gun) {
            transform.translation =
                blast_point(view.muzzle_now + Vec3::X * flash.bore, &flash.gun_at, flash.size);
        }
        let left = (flash.life / FLASH_TIME).clamp(0.0, 1.0);
        let age = 1.0 - left;
        let envelope = blast_shape(age);
        // Both layers turn over the burst, opposite ways, so the star's points
        // cross the sheet's and the four frames differ.
        transform.rotation = Quat::from_rotation_z(flash.spin + flash.turn * age);
        transform.scale = if flash.kind == 0 {
            Vec3::new(flash.size, flash.size, 1.0) * envelope
        } else {
            // The wide sheet: a flattened star at an angle to the core.
            Vec3::new(flash.size * 1.6, flash.size * 0.68, 1.0) * envelope
        };
        // Burned out rather than cut off: the flare thins as it collapses, and
        // its own copy of the art goes with it when it despawns.
        if let Some(mut material) = materials.get_mut(&flash.material) {
            material.base_color = material.base_color.with_alpha((1.0 - age).powf(0.7));
        }
    }
}

/// A breath of light off the powder, out where the blast is. Its own system
/// because a light is not a mesh: no material, no scale — only intensity, and
/// only for as long as it lasts.
pub fn burn_light(
    time: Res<Time>,
    mut commands: Commands,
    mut lights: Query<(Entity, &mut MuzzleLight, &mut PointLight)>,
) {
    let dt = time.delta_secs().min(1.0 / 30.0);
    for (entity, mut light, mut point) in &mut lights {
        light.life -= dt;
        if light.life <= 0.0 {
            commands.entity(entity).despawn();
            continue;
        }
        let left = (light.life / MUZZLE_LIGHT_TIME).clamp(0.0, 1.0);
        // Down twice as fast as it came: a flash, not a lamp.
        point.intensity = light.peak * left * left;
    }
}

/// A blast out in the world rather than on the hunter's own gun: a poacher's
/// report has to be seen leaving his barrel. The hunter's blast is built in
/// camera space and rides a near model the poacher does not have, so this one is
/// a billboard at the point he fired from.
#[derive(Component)]
pub struct WorldFlash {
    age: f32,
    life: f32,
    size: f32,
    /// The wide sheet is the second of the two layers, as on the hunter's gun.
    wide: bool,
    /// Its own copy of the art, so it thins out as it burns.
    material: Handle<StandardMaterial>,
}

/// Seconds a blast in the world shows. Half again the hunter's own, because it
/// is read at twenty metres rather than across the barrel.
const WORLD_FLASH_TIME: f32 = 0.10;

/// Lays a poacher's blast where he fired it.
pub fn spawn_world_blasts(
    mut commands: Commands,
    mut session: ResMut<HuntSession>,
    art: Option<Res<MuzzleArt>>,
    climate: Res<Climate>,
    camera: Query<&GlobalTransform, With<Player>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let Some(at) = session.poacher_blast.take() else {
        return;
    };
    let Some(art) = art else {
        return;
    };
    let eye = camera.single().map(|at| at.translation()).unwrap_or_default();
    // Facing the hunter: the flare is drawn on a quad, and a quad seen edge-on
    // at twenty metres is a line.
    let mut to_eye = eye - at;
    if to_eye.length_squared() < 1e-6 {
        to_eye = Vec3::NEG_Z;
    }
    let facing = Transform::from_translation(at).looking_to(-to_eye, Vec3::Y);
    for (wide, template) in [(false, &art.core), (true, &art.petal)] {
        let spin = if wide { 0.7 } else { 0.0 };
        let material = materials.add(template.clone());
        commands.spawn((
            HuntWorld,
            NotShadowCaster,
            WorldFlash {
                age: 0.0,
                life: WORLD_FLASH_TIME,
                size: 0.55,
                wide,
                material: material.clone(),
            },
            Mesh3d(art.mesh.clone()),
            MeshMaterial3d(material),
            Visibility::Inherited,
            facing.with_rotation(facing.rotation * Quat::from_rotation_z(spin)),
        ));
    }
    // His powder's light too, seen from twenty metres: what makes a shot across
    // the valley read as a shot rather than a sprite someone pasted in the
    // trees.
    commands.spawn((
        HuntWorld,
        MuzzleLight {
            life: MUZZLE_LIGHT_TIME,
            peak: powder_light(&climate) * 0.7,
        },
        PointLight {
            color: Color::srgb(1.0, 0.70, 0.36),
            intensity: 0.0,
            range: 12.0,
            shadow_maps_enabled: false,
            ..default()
        },
        Transform::from_translation(at),
    ));
}

/// Opens and closes a world blast, then takes it away. It keeps the facing it
/// was spawned with, so it stays turned to the hunter as it burns.
pub fn burn_world(
    time: Res<Time>,
    mut commands: Commands,
    mut flashes: Query<(Entity, &mut WorldFlash, &mut Transform)>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let dt = time.delta_secs().min(1.0 / 30.0);
    for (entity, mut flash, mut transform) in &mut flashes {
        flash.age += dt;
        if flash.age >= flash.life {
            commands.entity(entity).despawn();
            continue;
        }
        let age = (flash.age / flash.life).clamp(0.0, 1.0);
        let envelope = blast_shape(age);
        if let Some(mut material) = materials.get_mut(&flash.material) {
            material.base_color = material.base_color.with_alpha((1.0 - age).powf(0.7));
        }
        transform.scale = if flash.wide {
            Vec3::new(flash.size * 1.6, flash.size * 0.68, 1.0) * envelope
        } else {
            Vec3::new(flash.size, flash.size, 1.0) * envelope
        };
    }
}

/// Lets the smoke drift, grow and fade.
pub fn drift(
    time: Res<Time>,
    mut commands: Commands,
    camera: Query<&GlobalTransform, With<Player>>,
    mut smokes: Query<(Entity, &mut Smoke, &mut Transform)>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let dt = time.delta_secs().min(0.05);
    let facing = camera
        .single()
        .map(|at| at.rotation())
        .unwrap_or(Quat::IDENTITY);
    for (entity, mut smoke, mut transform) in &mut smokes {
        smoke.age += dt;
        if smoke.age >= smoke.life {
            commands.entity(entity).despawn();
            continue;
        }
        let t = (smoke.age / smoke.life).clamp(0.0, 1.0);
        transform.translation += smoke.drift * dt;
        // A puff is a billboard in the world: it keeps facing the hunter from
        // where it was left, rather than travelling with him. One hung on the
        // camera is already facing the eye, and only turns on its own axis.
        transform.rotation = if smoke.local {
            Quat::from_rotation_z(smoke.spin)
        } else {
            facing * Quat::from_rotation_z(smoke.spin)
        };
        transform.scale = Vec3::splat(smoke.size * (0.7 + 1.4 * t));
        // It comes in quickly and leaves slowly: a curl, not a cut.
        let alpha = smoke.opacity * (1.0 - t).powf(0.9) * (smoke.age * 14.0).min(1.0);
        if let Some(mut material) = materials.get_mut(&smoke.material) {
            material.base_color =
                Color::srgba(smoke.tint.x, smoke.tint.y, smoke.tint.z, alpha);
        }
    }
}

/// A quad facing the camera, in camera space.
fn quad() -> Mesh {
    let positions = vec![
        [-0.5, -0.5, 0.0],
        [0.5, -0.5, 0.0],
        [0.5, 0.5, 0.0],
        [-0.5, 0.5, 0.0],
    ];
    let normals = vec![[0.0, 0.0, 1.0]; 4];
    let uvs = vec![[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]];
    let indices = vec![0u32, 1, 2, 0, 2, 3];
    Mesh::new(
        bevy::mesh::PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
    .with_inserted_indices(bevy::mesh::Indices::U32(indices))
}

/// The flare: a white-hot core, a warm halo and four short spikes, soft all the
/// way to the edge and gone before the quad's corners so the square never shows.
fn flare() -> Image {
    const SIZE: u32 = 96;
    let mut data = Vec::with_capacity((SIZE * SIZE * 4) as usize);
    for y in 0..SIZE {
        for x in 0..SIZE {
            let p = Vec2::new(
                (x as f32 + 0.5) / SIZE as f32 - 0.5,
                (y as f32 + 0.5) / SIZE as f32 - 0.5,
            ) * 2.0;
            let radius = p.length();
            let angle = p.y.atan2(p.x);
            // Four spikes, short and rounded: a burst, not a star. Nothing of
            // the quad is left by 0.9 of its half-width, so no edge shows.
            let spikes = (angle * 2.0).cos().abs().powf(16.0);
            let spoke = spikes * smoothstep(0.82, 0.12, radius) * 0.55;
            let core = smoothstep(0.30, 0.0, radius);
            let halo = smoothstep(0.68, 0.02, radius);
            let heat = (core + halo * 0.55 + spoke).min(1.0);
            let edge = smoothstep(0.90, 0.42, radius).powf(1.2);
            let r = 255.0 * edge;
            let g = (175.0 + 80.0 * core) * edge;
            let b = (95.0 + 160.0 * core * core) * edge;
            data.extend_from_slice(&[r as u8, g as u8, b as u8, (heat * edge * 255.0) as u8]);
        }
    }
    Image::new(
        Extent3d {
            width: SIZE,
            height: SIZE,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    )
}

/// A smoke puff: three soft overlapping lobes inside a round falloff. A single
/// gaussian reads as a lens; the lobes give it a curl.
fn puff() -> Image {
    const SIZE: u32 = 64;
    let mut data = Vec::with_capacity((SIZE * SIZE * 4) as usize);
    let lobe = |x: f32, y: f32, cx: f32, cy: f32, s: f32| {
        (-((x - cx) * (x - cx) + (y - cy) * (y - cy)) / (s * s)).exp()
    };
    for y in 0..SIZE {
        for x in 0..SIZE {
            let p = Vec2::new(
                (x as f32 + 0.5) / SIZE as f32 - 0.5,
                (y as f32 + 0.5) / SIZE as f32 - 0.5,
            ) * 2.0;
            let shape = (lobe(p.x, p.y, -0.28, -0.12, 0.52)
                + lobe(p.x, p.y, 0.22, 0.10, 0.58) * 0.9
                + lobe(p.x, p.y, 0.04, -0.36, 0.42) * 0.7)
                .min(1.0);
            // Gone well before the quad's edge: a puff with a square corner
            // reads as a sprite, not as smoke.
            let edge = smoothstep(0.92, 0.22, p.length()).powf(1.4);
            let alpha = (shape * edge * 255.0) as u8;
            data.extend_from_slice(&[255, 255, 255, alpha]);
        }
    }
    Image::new(
        Extent3d {
            width: SIZE,
            height: SIZE,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    )
}

fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// A cheap deterministic hash in 0..1, for shot-to-shot variety.
fn hash(n: u32) -> f32 {
    let mut x = n.wrapping_add(0x9E37_79B9);
    x ^= x >> 16;
    x = x.wrapping_mul(0x85EB_CA6B);
    x ^= x >> 13;
    x = x.wrapping_mul(0xC2B2_AE35);
    x ^= x >> 16;
    (x & 0xffff) as f32 / 65535.0
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Broad daylight buries the powder's light: a gun fired at noon does not
    /// paint the ground, which is the one thing a muzzle flash never does.
    #[test]
    fn sunlight_takes_the_powder_light_away() {
        use crate::game::terrain::MapKind;
        let mut climate = Climate::for_map(MapKind::Carnivores);
        climate.hour = 12.0;
        assert!(powder_light(&climate) < 1.0, "noon {}", powder_light(&climate));
        climate.hour = 21.5;
        assert!(powder_light(&climate) > MUZZLE_LIGHT * 0.9, "night {}", powder_light(&climate));
    }

    #[test]
    fn a_burst_opens_before_it_burns_out() {
        // It is born small, widest about a fifth of the way in, and gone by the
        // end: four frames of a flare that starts at its widest read as a still,
        // which is what the blast used to look like.
        let born = blast_shape(0.0);
        let widest = blast_shape(0.2);
        let going = blast_shape(0.6);
        assert!(born < 0.85 && born > 0.6, "born {born}");
        assert!(widest > 1.15, "widest {widest}");
        assert!(going < widest && going > 0.0, "going {going}");
        assert!(blast_shape(1.0) < 1e-6);
        // And it only shrinks after the open. Sampled across the burst rather
        // than at one point, so a curve with a second hump fails.
        let tail: Vec<f32> = (2..=10).map(|n| blast_shape(n as f32 / 10.0)).collect();
        assert!(tail.windows(2).all(|w| w[1] < w[0]), "{tail:?}");
    }
}
