use bevy::audio::{AudioPlayer, PlaybackSettings, Volume};
use bevy::input::mouse::AccumulatedMouseMotion;
use bevy::window::PrimaryWindow;
use bevy::prelude::*;

use crate::content;
use crate::states::Screen;
use crate::game::animals::Animal;
use crate::game::binocular::Binoculars;
use crate::game::blood;
use crate::game::controller::{self, Controller};
use crate::game::terrain::ActiveTerrain;
use crate::game::ship;
use crate::game::progress;
use crate::game::trophies;
use crate::game::trophy;
use crate::game::weapon;
use crate::game::HuntWorld;
use crate::game::world;
use bevy::camera::visibility::RenderLayers;
use bevy::camera::ClearColorConfig;
use bevy::ui::IsDefaultUiCamera;

use crate::game::viewmodel;
use crate::game::{HuntSession, OptionsMenu, Pause};
use crate::settings::Settings;
use crate::states::HuntSelection;

/// How far a shot can connect, in metres.
const RANGE: f32 = 320.0;
/// How long a body waits for the transport before it is cleared anyway. The
/// ship takes half a minute at most; this only covers a model that will not load.
const WAITING_FOR_SHIP: f32 = 600.0;
/// Damage multiplier for each weapon, as the armoury gives it.
/// The three records a kill writes to, grouped so the hunter's system stays
/// inside Bevy's parameter limit.
#[derive(bevy::ecs::system::SystemParam)]
pub struct Account<'w> {
    card: ResMut<'w, trophy::TrophyCard>,
    room: ResMut<'w, trophies::TrophyRoom>,
    profile: ResMut<'w, progress::Profile>,
}

/// Which sphere of an animal a shot went into.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Zone {
    /// The bulk of it: ordinary damage.
    Body,
    /// The head: double damage and double points.
    Head,
    /// One of the species' target zones: a kill whatever the weapon.
    Vital,
}
/// Seconds a killed animal holds its last pose before it is cleared. Long
/// enough for the longest death clip in the three games (`Ct_die2`, 31 frames
/// at 10 fps) to play out.
pub const CORPSE_HOLD: f32 = 3.4;
/// Seconds a shot ambient's body lies where it fell. The originals cleared it
/// as soon as the fall was over, which gave no time to walk over and look at
/// the animal; the port's upscaled models want a longer look than that.
pub const AMBIENT_CORPSE_HOLD: f32 = 60.0;
/// A shot flier drops out of the sky and is taken away on landing; this is the
/// long stop for one that somehow never reaches the ground.
///
/// It has to outlast the fall, or the body is taken away in the air: a
/// Pteranodon works up to forty metres, which is nearly three seconds of drop,
/// and the stop used to be 1.6 s, so a flier shot high up disappeared several
/// metres above the ground — just as it looked like it was about to land.
pub const FLIER_FALL: f32 = 6.0;

/// Eye height in original world units: `HeadY` is 220 standing and 110 crouched,
/// and the port counts 128 units to the metre, so 1.72 m and 0.86 m.
const HEAD_STAND: f32 = 220.0;
const HEAD_CROUCH: f32 = 110.0;
pub const UNITS_PER_METRE: f32 = 128.0;
/// Original caps: 0.3 and 0.7 world units per millisecond.
const WALK_SPEED: f32 = 2.4;
const RUN_SPEED: f32 = 5.6;
/// A crouched hunter creeps at half his walk. The originals only halve `HeadY`,
/// which leaves the crouch a change of view and nothing else; a slower stride
/// is what makes sneaking worth doing, so the port slows the pace with the head.
const CROUCH_SPEED: f32 = WALK_SPEED * 0.5;
/// How far the ground may drop under a step without the hunter leaving it, in
/// metres. Walking a crest or down a slope dropped him a few centimetres every
/// frame, which read as airborne: the footfall was skipped (`footsteps` returns
/// in the air) and the bob stuttered.
const STEP_DOWN: f32 = 0.5;
/// One footfall is one bob cycle, and the original's is `sin(RealTime / 80)`
/// with `RealTime` in milliseconds: 0.5027 s at a walk. The bob's phase is
/// walked out of that at [`WALK_SPEED`], so a crouched walk takes twice as long
/// per step instead of twice as many steps per metre.
const STEP_PERIOD: f32 = std::f32::consts::TAU * 0.08;
/// The original ramps 4 units/ms² (about 31 m/s²) and decays at half that.
const ACCELERATION: f32 = 30.0;
const DECELERATION: f32 = 16.0;
/// `YSpeed -= DeltaT * 3000` world units/s².
const GRAVITY: f32 = 23.4;
/// A jump starts around 6 units/s upward in the original.
const JUMP_SPEED: f32 = 6.3;
/// The originals' optic projection: `CameraW *= 3` fixes the horizontal
/// half-angle tangent at `1 / (1.25 * 3)`, and `CameraH = CameraW` makes the
/// vertical FOV follow the frame shape. The scope is a fixed optic, so it does
/// not follow the field-of-view setting; the whole frame, scope plate included,
/// is magnified and the plate covers the viewport as it does in the original.
const OPTIC_HALF_WIDTH_TANGENT: f32 = 1.0 / (1.25 * 3.0);

/// The player is the first-person camera itself.
#[derive(Component)]
pub struct Player {
    /// Horizontal velocity in m/s.
    pub velocity: Vec3,
    /// Vertical velocity in m/s, positive upwards.
    pub vertical: f32,
    pub grounded: bool,
    /// The current vertical head bob in metres (`stepdy` in the original).
    pub stepdy: f32,
    /// How far through the next footfall the bob is, in radians. Advanced by
    /// the distance walked rather than by the clock (see [`STEP_PERIOD`]).
    pub step_phase: f32,
    /// Last frame's change in the bob, and the one before it (`stepdd`).
    pub step_delta: f32,
    pub stepdd: f32,
    /// Downward speed of the last landing in m/s, read by the step sounds.
    pub landing: f32,
    /// Eye height above the feet in original world units (`HeadY`), which
    /// eases between 220 standing and 110 crouched.
    pub head: f32,
    /// Whether the crouch key is down this frame.
    pub crouched: bool,
}

impl Default for Player {
    fn default() -> Self {
        Self {
            velocity: Vec3::ZERO,
            vertical: 0.0,
            grounded: true,
            stepdy: 0.0,
            step_phase: 0.0,
            step_delta: 0.0,
            stepdd: 0.0,
            landing: 0.0,
            head: HEAD_STAND,
            crouched: false,
        }
    }
}

/// Creates the player camera while the plugin is built, not at `Startup`: the
/// first state transition (into the main menu) runs before startup systems, and
/// the menu needs the camera to aim at its backdrop.
pub fn spawn_camera(app: &mut App) {
    let fov = app
        .world()
        .get_resource::<Settings>()
        .map_or(77.0, |settings| settings.fov)
        .to_radians();
    let projection = Projection::from(PerspectiveProjection {
        fov,
        // The originals clip at 16 world units (6.25 cm); that is what cuts
        // the near-model stock off and leaves the weapon in view.
        near: 16.0 / 256.0,
        far: 9_000.0,
        ..default()
    });
    let world = app.world_mut();
    let hunter = world
        .spawn((
            Player::default(),
            Camera3d::default(),
            // The HUD belongs to this camera: without the marker, the near-model
            // camera below — which comes later in the frame — would be taken for
            // the default one and draw it.
            IsDefaultUiCamera,
            // Everything the island voices is heard from the hunter's own ears:
            // an animal that answers a call is panned and falls off with
            // distance.
            bevy::audio::SpatialListener::new(1.0),
            projection.clone(),
            Transform::from_xyz(0.0, 16.0, 28.0).looking_at(Vec3::ZERO, Vec3::Y),
        ))
        .id();
    // The near-model pass. The originals drew the weapon with the Z buffer off
    // (`Hardware_ZBuffer(FALSE)`), which a `depth_bias` cannot stand in for here:
    // the scoped rifle's plate sits two metres down the view axis, so aiming
    // steeply down put it under the terrain and the ground cut the ring away.
    // A second camera over the same view clears its own depth, so the weapon is
    // never tested against the world — only against itself, which is what the
    // model pass wants.
    world.spawn((
        NearCamera,
        Camera {
            order: 1,
            clear_color: ClearColorConfig::None,
            ..default()
        },
        Camera3d::default(),
        RenderLayers::layer(viewmodel::VIEW_LAYER),
        projection.clone(),
        Transform::IDENTITY,
        ChildOf(hunter),
    ));
}

/// The camera the near models are drawn with, a child of the hunter's own.
#[derive(Component)]
pub struct NearCamera;

/// Puts the near pass away while a menu is up.
///
/// The weapon is drawn by a camera that comes after the UI's, so the pause
/// screen used to have the revolver lying across it. The eye camera keeps
/// drawing the world and the HUD behind the menu; only the near pass stops.
pub fn hide_near_camera(
    pause: Res<Pause>,
    options: Res<OptionsMenu>,
    mut camera: Query<&mut Camera, With<NearCamera>>,
) {
    let wanted = !(pause.active || options.open);
    for mut camera in &mut camera {
        if camera.is_active != wanted {
            camera.is_active = wanted;
        }
    }
}

/// Keeps that pass on the hunter's optics: the scope narrows the camera's field
/// three times over, and the plate has to be magnified by the same lens it
/// frames.
pub fn sync_near_projection(
    hunter: Query<&Projection, (With<Player>, Without<NearCamera>)>,
    mut near: Query<&mut Projection, With<NearCamera>>,
) {
    let Ok(projection) = hunter.single() else {
        return;
    };
    for mut near in &mut near {
        *near = projection.clone();
    }
}

pub fn apply_fov(
    settings: Res<Settings>,
    session: Res<HuntSession>,
    binoculars: Res<Binoculars>,
    windows: Query<&Window, With<PrimaryWindow>>,
    mut camera: Query<&mut Projection, With<Player>>,
) {
    let Ok(mut projection) = camera.single_mut() else {
        return;
    };
    let Projection::Perspective(perspective) = projection.as_mut() else {
        return;
    };
    let mut fov = settings.fov.to_radians();
    if weapon::scoped(session.weapon, session.weapon_state) {
        let aspect = windows
            .single()
            .map(|window| window.width() / window.height().max(1.0))
            .unwrap_or(16.0 / 9.0)
            .max(0.1);
        fov = 2.0 * (OPTIC_HALF_WIDTH_TANGENT / aspect).atan();
    } else if binoculars.active {
        // `if (BINMODE) { CameraW *= BinocularPower; CameraH *= BinocularPower; }`:
        // the whole projection narrows, so everything on screen grows by the
        // power the plate is set to.
        let half = (settings.fov.to_radians() * 0.5).tan() / binoculars.power;
        fov = 2.0 * half.atan();
    }
    if (perspective.fov - fov).abs() > 1e-4 {
        perspective.fov = fov;
    }
}

pub fn look(
    time: Res<Time>,
    motion: Res<AccumulatedMouseMotion>,
    controller: Res<Controller>,
    settings: Res<Settings>,
    pause: Res<Pause>,
    options: Res<OptionsMenu>,
    session: Res<HuntSession>,
    windows: Query<&Window, With<PrimaryWindow>>,
    mut camera: Query<&mut Transform, With<Player>>,
) {
    if pause.active || options.open || session.health <= 0.0 {
        return;
    }
    // Raw device motion is delivered even to an unfocused window, so looking
    // while the player is alt-tabbed would spin the hunter on his own.
    if windows.single().is_ok_and(|window| !window.focused) {
        return;
    }

    let sensitivity = 0.0022 * settings.sensitivity;
    let mut yaw_delta = 0.0;
    let mut pitch_delta = 0.0;
    // The hunt owns the pointer (`cursor::grab`), so bare movement turns the
    // hunter, the way the originals' exclusive mouse did; a stick is a rate
    // control and needs no button either.
    yaw_delta -= motion.delta.x * sensitivity;
    pitch_delta -= motion.delta.y * sensitivity;
    if controller.look_axis != Vec2::ZERO {
        let rate = if controller.aim {
            controller::AIM_LOOK_RATE
        } else {
            controller::LOOK_RATE
        };
        // Squaring the deflection leaves the middle of the stick for fine
        // aiming and keeps the edge for a fast turn.
        let curve = |value: f32| value * value.abs();
        let dt = time.delta_secs().min(0.05);
        yaw_delta -= curve(controller.look_axis.x) * rate * dt * settings.sensitivity;
        pitch_delta -= curve(controller.look_axis.y) * rate * dt * settings.sensitivity;
    }
    if yaw_delta == 0.0 && pitch_delta == 0.0 {
        return;
    }
    let Ok(mut transform) = camera.single_mut() else {
        return;
    };

    let (yaw, pitch, roll) = transform.rotation.to_euler(EulerRot::YXZ);
    let yaw = yaw + yaw_delta;
    let pitch = (pitch + pitch_delta).clamp(-1.5, 1.5);
    transform.rotation = Quat::from_euler(EulerRot::YXZ, yaw, pitch, roll);
}

/// The hunter's own body, as `AddDeadBody` lays it down for the animal to feed
/// on: the game's own `HUNTER1.CAR`. Each of the three games drew its hunter
/// differently, so the body is the map's own.
/// The hunter's body laid at the kill, playing that game's own clip.
#[derive(Component)]
pub struct DeathBody {
    model: std::sync::Arc<crate::game::dino::Model>,
    parts: Vec<(Handle<Mesh>, Vec<usize>)>,
    animation: usize,
    phase: f32,
    looping: bool,
}

/// The clip the hunter's body plays: the Ice Age hunter carries one animation
/// per animal that eats him (`Hr_bront`, `Hr_wolf`...), and every hunter model
/// carries its own death fall (`Hr_dead1`).
pub(crate) fn body_clip(
    model: &crate::game::dino::Model,
    killer: Option<usize>,
) -> (usize, bool) {
    let eaten = killer.and_then(|species| {
        const CLIPS: [&str; 10] = [
            "bront", "hog", "wolf", "rhino", "diatr", "deer", "smilo", "mamm", "bear", "bfoot",
        ];
        CLIPS.get(species.checked_sub(11)?).copied()
    });
    if let Some(name) = eaten {
        if let Some(index) = model.find_animation(&[name]) {
            return (index, true);
        }
    }
    (
        model.find_animation(&["dead1", "dead2"]).unwrap_or(0),
        false,
    )
}

pub fn death_body(
    mut commands: Commands,
    session: Res<HuntSession>,
    selection: Res<crate::states::HuntSelection>,
    terrain: Option<Res<crate::game::terrain::ActiveTerrain>>,
    existing: Query<(), (With<DeathBody>, Without<crate::game::net::RemoteCorpse>)>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
) {
    if session.health > 0.0 || !existing.is_empty() {
        return;
    }
    let kind = selection
        .map_area()
        .map(|(kind, _)| kind)
        .unwrap_or(crate::game::terrain::MapKind::Carnivores);
    let Ok(model) = crate::game::dino::load_named(kind, &["HUNTER1.CAR"]) else {
        return;
    };
    // The body point is the killer's ground position; settle it on the
    // terrain so a slope does not leave it buried.
    let mut at = session.death_at;
    if let Some(terrain) = terrain.as_ref() {
        at.y = terrain.height(at.x, at.z) + 0.05;
    }
    // `Characters[ChCount].alpha = CameraAlpha`: the body is laid facing the
    // animal that brought it down, its head towards the killer's mouth.
    let toward = (session.death_from - session.death_at).normalize_or_zero();
    let heading = if toward == Vec3::ZERO {
        0.0
    } else {
        (-toward.x).atan2(-toward.z)
    };
    let animation = body_clip(&model, session.killer_species).0;
    info!(
        animation,
        clip = %model.animations.get(animation).map(|clip| clip.name.as_str()).unwrap_or("?"),
        kind = ?kind,
        "death body spawned"
    );
    lay_body(
        &mut commands,
        kind,
        at,
        heading,
        session.killer_species,
        &mut meshes,
        &mut materials,
        &mut images,
    );
}

/// Lays a hunter's body down with the map's own `HUNTER1.CAR` and its death
/// clip: the local hunter's death uses it, and so does a remote hunter's.
#[allow(clippy::too_many_arguments)]
pub(crate) fn lay_body(
    commands: &mut Commands,
    kind: crate::game::terrain::MapKind,
    at: Vec3,
    heading: f32,
    killer: Option<usize>,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    images: &mut Assets<Image>,
) -> Option<Entity> {
    let model = crate::game::dino::load_named(kind, &["HUNTER1.CAR"]).ok()?;
    let art = crate::game::animals::art_from_model(&model, materials, images);
    let mesh = crate::game::animals::build_animal_mesh(&art, meshes);
    let (animation, looping) = body_clip(&model, killer);
    Some(
        commands
            .spawn((
                crate::game::HuntWorld,
                DeathBody {
                    model: art.model.clone(),
                    parts: mesh.parts.clone(),
                    animation,
                    phase: 0.0,
                    looping,
                },
                Mesh3d(mesh.mesh),
                MeshMaterial3d(mesh.material),
                // No pitch: the death clip's poses are absolute and already lay
                // the body out, so only the facing turn is applied here.
                Transform::from_translation(at).with_rotation(Quat::from_rotation_y(heading)),
            ))
            .id(),
    )
}

/// Poses the body: the Ice Age eater clips loop while the animal feeds, the
/// death fall plays once and holds its last frame.
pub fn death_body_anim(
    time: Res<Time>,
    mut bodies: Query<&mut DeathBody>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    for mut body in &mut bodies {
        body.phase += time.delta_secs();
        let positions = body.model.pose(body.animation, body.phase, body.looping);
        for (handle, corners) in &body.parts {
            if let Some(mut mesh) = meshes.get_mut(handle) {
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

/// The death turn: the camera circles the spot where the hunter fell while the
/// animal that killed him feeds, and stays there until he leaves. The originals
/// never cut away from a death.
pub fn death_camera(
    time: Res<Time>,
    mut session: ResMut<HuntSession>,
    mut next: ResMut<NextState<Screen>>,
    terrain: Option<Res<crate::game::terrain::ActiveTerrain>>,
    mut camera: Query<&mut Transform, With<Player>>,
) {
    if session.health > 0.0 {
        return;
    }
    session.death_time += time.delta_secs();
    // `ProcessDemoMovement`: 824 units out from the body, 1424 for the
    // Tyrannosaurus, turning a radian every 1224 ms around it.
    let base = if session.killer_species == Some(content::TYRANNOSAURUS_REX) {
        1424.0
    } else {
        824.0
    } / 128.0;
    let centre = session.death_at;
    let angle = session.death_time * (1.0 / 1.224);
    let Ok(mut transform) = camera.single_mut() else {
        return;
    };
    let mut at = centre + Vec3::new(angle.sin() * base, 1.0, -angle.cos() * base);
    // The orbit stays a metre over whatever ground is under it, as the demo
    // camera does, so a hillside cannot swallow it.
    if let Some(terrain) = terrain.as_ref() {
        at.y = terrain.height(at.x, at.z) + 1.2;
    }
    transform.translation = at;
    // `ProcessDemoMovement` aims 400 units below the body point, so the camera
    // looks down on it from a metre up rather than over it.
    transform.look_at(centre + Vec3::Y * 0.5, Vec3::Y);
    // Twelve seconds in, the console halts by itself if the hunter has not
    // taken the way out.
    if session.death_time > 12.0 {
        next.set(Screen::MainMenu);
    }
}

pub fn movement(
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    controller: Res<Controller>,
    pause: Res<Pause>,
    options: Res<OptionsMenu>,
    session: Res<HuntSession>,
    terrain: Option<Res<ActiveTerrain>>,
    mut camera: Query<(&mut Transform, &mut Player)>,
) {
    if pause.active || options.open {
        return;
    }
    let Ok((mut transform, mut player)) = camera.single_mut() else {
        return;
    };
    let dt = time.delta_secs().min(0.05);

    let (yaw, _, _) = transform.rotation.to_euler(EulerRot::YXZ);
    let forward = Vec3::new(-yaw.sin(), 0.0, -yaw.cos());
    let right = Vec3::new(-forward.z, 0.0, forward.x);

    let mut direction = Vec3::ZERO;
    if keys.pressed(KeyCode::KeyW) {
        direction += forward;
    }
    if keys.pressed(KeyCode::KeyS) {
        direction -= forward;
    }
    if keys.pressed(KeyCode::KeyD) {
        direction += right;
    }
    if keys.pressed(KeyCode::KeyA) {
        direction -= right;
    }

    // The pad walks the same way, and keeps the stick's analog travel: half a
    // stick is half a walk, which is the one thing a keyboard cannot do.
    let (heading, throttle) = if direction != Vec3::ZERO {
        (direction.normalize(), 1.0)
    } else {
        let stick = controller.move_axis;
        let axis = forward * stick.y + right * stick.x;
        (axis.normalize_or_zero(), stick.length().min(1.0))
    };

    // `if (KeyboardState[KeyMap.fkCrouch] & 128) KeyFlags += kfDown`. Carnivores
    // and Carnivores 2 hold the crouch, Ice Age made it a toggle; the port keeps
    // the held crouch, like `Shift` for the run.
    player.crouched = keys.pressed(KeyCode::ControlLeft)
        || keys.pressed(KeyCode::ControlRight)
        || controller.crouch;
    // `HeadY` eases towards 110 or 220 at `DeltaT * (60 + distance * 5)` units
    // per second, so the crouch takes about a fifth of a second either way.
    let head_target = if player.crouched { HEAD_CROUCH } else { HEAD_STAND };
    let head_rate = 60.0 + (player.head - head_target).abs() * 5.0;
    player.head = if player.head < head_target {
        (player.head + head_rate * dt).min(head_target)
    } else {
        (player.head - head_rate * dt).max(head_target)
    };
    let eye_height = player.head / UNITS_PER_METRE;

    // The originals only allow the fast run with the weapon lowered, and not at
    // all crouched (`if (RunMode && HeadY == 220 && Weapon.state == 0)`).
    let running = (keys.pressed(KeyCode::ShiftLeft) || controller.run)
        && !player.crouched
        && session.weapon_state == weapon::HOLSTERED;
    let speed = if running {
        RUN_SPEED
    } else if player.crouched {
        CROUCH_SPEED
    } else {
        WALK_SPEED
    };
    let target = heading * speed * throttle;

    let change = target - player.velocity;
    let rate = if heading == Vec3::ZERO {
        DECELERATION
    } else {
        ACCELERATION
    };
    let step = rate * dt;
    if change.length() > step {
        player.velocity += change.normalize() * step;
    } else {
        player.velocity = target;
    }
    player.velocity.y = 0.0;

    let limit = terrain
        .as_ref()
        .map(|terrain| terrain.limit())
        .unwrap_or(world::WORLD_HALF - 4.0);
    let mut position = transform.translation;
    // The bob is a view offset, not a change in where the feet are: undo last
    // frame's bob before resolving the ground, or the camera reads as airborne
    // every time the bob rises and the player lands again each step.
    position.y -= player.stepdy;
    position.x = (position.x + player.velocity.x * dt).clamp(-limit, limit);
    position.z = (position.z + player.velocity.z * dt).clamp(-limit, limit);

    let ground = terrain
        .as_ref()
        .map(|terrain| terrain.height(position.x, position.z))
        .unwrap_or_else(|| world::terrain_height(position.x, position.z));

    if player.grounded && (keys.just_pressed(KeyCode::Space) || controller.jump) {
        player.vertical = JUMP_SPEED;
        player.grounded = false;
    }
    if !player.grounded {
        player.vertical -= GRAVITY * dt;
        position.y += player.vertical * dt;
    }

    let footing = ground + eye_height;
    if position.y <= footing {
        position.y = footing;
        // `if (YSpeed < -600)` plays a step sample on a hard landing. Our speeds
        // are twice the original's world units per millisecond, so is the
        // threshold, and only a real fall counts - not walking over a slope.
        if !player.grounded && player.vertical < -2.0 * 600.0 / 256.0 {
            player.landing = -player.vertical;
        }
        player.vertical = 0.0;
        player.grounded = true;
    } else if player.grounded && position.y - footing <= STEP_DOWN {
        // A step down, not a fall. Following the slope straight away keeps the
        // hunter on the ground over a crest or a hill's shoulder, where he used
        // to hang in the air for a frame and lose the footfall that would have
        // played on it.
        position.y = footing;
        player.vertical = 0.0;
    } else {
        player.grounded = false;
    }

    // The original bob is `stepdy = min(1, |V| + |S|) * sin(RealTime/80) * 22`
    // world units, where the speeds are units per millisecond (256 to the
    // metre) and the bob is added straight to the camera's Y. One 0.5 s cycle
    // is one footfall, and a step sample plays as the bob turns downward.
    // Walk and run caps are 0.3 and 0.7 world units per millisecond, which is
    // 0.125 units/ms per m/s of our speed.
    let planar = player.velocity.length();
    let units = (planar * 0.125).min(0.7);
    // A footfall is a distance, not a time: the phase advances per metre
    // walked, at the cadence the original's clock gave a walk. Driven by the
    // clock instead, half the speed meant twice the steps per metre, and a
    // crouched hunter pattered.
    let cadence = std::f32::consts::TAU / (WALK_SPEED * STEP_PERIOD);
    player.step_phase =
        (player.step_phase + planar * dt * cadence).rem_euclid(std::f32::consts::TAU);
    let stepdy = player.step_phase.sin() * (22.0 / 256.0) * units;
    player.stepdd = player.step_delta;
    player.step_delta = stepdy - player.stepdy;
    player.stepdy = stepdy;
    position.y += stepdy;

    transform.translation = position;
}

/// Original `HWALK1-3` footsteps, or `FOOTW1-3` splashes when standing in
/// water. The originals fire a sample when the head bob turns from rising to
/// falling (`d < 0 && stepdd >= 0`), so the sound is locked to the same 0.5 s
/// cycle as the view motion, at volume `24 + VSpeed*50` of 255 on land and
/// `64 + VSpeed*30` in water.
pub fn footsteps(
    pause: Res<Pause>,
    options: Res<OptionsMenu>,
    mut player: Query<(&mut Player, &Transform)>,
    mut next_step: Local<usize>,
    mut commands: Commands,
    assets: Res<AssetServer>,
    terrain: Option<Res<ActiveTerrain>>,
) {
    if pause.active || options.open {
        return;
    }
    let Ok((mut player, transform)) = player.single_mut() else {
        return;
    };
    // `ONWATER` in the original: the ground under the hunter is a water cell,
    // so the foot goes into water and the splash plays instead of the boots.
    let wet = terrain
        .as_ref()
        .is_some_and(|terrain| terrain.is_water(transform.translation.x, transform.translation.z));
    let landing = std::mem::take(&mut player.landing);
    if !player.grounded {
        return;
    }

    let planar = player.velocity.length();
    let units = (planar * 0.125).min(0.7);
    let stepped = player.step_delta < 0.0 && player.stepdd >= 0.0;
    if !stepped && landing < 2.34 {
        return;
    }

    // The original picks `fxStep[RealTime % 3]`; a rotating pick is the same
    // variety without depending on a millisecond clock.
    let family = if wet { "splash" } else { "walk" };
    let path = format!("audio/steps/{family}{}.wav", *next_step + 1);
    *next_step = (*next_step + 1) % 3;
    let volume = if wet {
        (64.0 + units * 30.0) / 255.0
    } else if stepped {
        (24.0 + units * 50.0) / 255.0
    } else {
        64.0 / 255.0
    };
    commands.spawn((
        AudioPlayer::new(assets.load(path)),
        PlaybackSettings::DESPAWN.with_volume(Volume::Linear(volume)),
    ));
}

/// Weapon raising, firing and lowering, with the original CAR timings and
/// sounds. Hits resolve exactly as before.
pub fn weapon(
    time: Res<Time>,
    mouse: Res<ButtonInput<MouseButton>>,
    keys: Res<ButtonInput<KeyCode>>,
    controller: Res<Controller>,
    pause: Res<Pause>,
    options: Res<OptionsMenu>,
    selection: Res<HuntSelection>,
    mut session: ResMut<HuntSession>,
    mut ships: ResMut<ship::ShipQueue>,
    mut account: Account,
    audio: Res<weapon::WeaponAudio>,
    camera: Query<(Entity, &Transform), With<Player>>,
    mut animals: Query<(Entity, &mut Animal, &Transform)>,
    mut commands: Commands,
    assets: Res<AssetServer>,
) {
    let dt = time.delta_secs();

    session.weapon_time = (session.weapon_time - dt).max(0.0);
    session.hit_flash = (session.hit_flash - dt).max(0.0);

    if session.weapon_state == weapon::DRAWING && session.weapon_time <= 0.0 {
        session.weapon_state = weapon::READY;
        // A gun comes up loaded: a full magazine, or what is left of the
        // hunter's rounds if that is less.
        if session.loaded[session.weapon] == 0 {
            let in_hand = session.weapon;
            let magazine = weapon::data(in_hand).magazine;
            session.loaded[in_hand] = magazine.min(session.ammo[in_hand]);
        }
    }
    if session.weapon_state == weapon::RELOADING && session.weapon_time <= 0.0 {
        session.weapon_state = weapon::READY;
        let in_hand = session.weapon;
        let magazine = weapon::data(in_hand).magazine;
        session.loaded[in_hand] = magazine.min(session.ammo[in_hand]);
    }
    if session.weapon_state == weapon::LOWERING && session.weapon_time <= 0.0 {
        session.weapon_state = weapon::HOLSTERED;
        // A weapon asked for while the last one came down: `DrawWeapon` waits
        // for the holster to finish, then raises the new one.
        if let Some(next) = session.pending.take() {
            if session.ammo[next] > 0 {
                session.weapon = next;
                session.weapon_state = weapon::DRAWING;
                session.weapon_time = weapon::data(next).draw_time;
                play_gun(&mut commands, &assets, &audio, next, weapon::UP, 0.8);
            }
        }
    }

    let data = weapon::data(session.weapon);
    let ammo = session.ammo[session.weapon];

    if session.weapon_state == weapon::READY && session.weapon_time <= 0.0 {
        if ammo == 0 {
            session.weapon_state = weapon::LOWERING;
            session.weapon_time = data.holster_time;
            play_gun(&mut commands, &assets, &audio, session.weapon, weapon::DOWN, 0.8);
        } else if session.loaded[session.weapon] == 0 {
            // The magazine is spent but the hunter still carries rounds: work
            // the action (the reload clip) before the next shot. `RES.TXT`'s
            // `reload` is 2 on the double-barrel, so it stops after every pair;
            // every other gun's magazine is its full `shots`.
            if data.reload_time > 0.0 {
                session.weapon_state = weapon::RELOADING;
                session.weapon_time = data.reload_time;
                play_gun(&mut commands, &assets, &audio, session.weapon, weapon::RELOAD, 0.8);
            } else {
                let in_hand = session.weapon;
                session.loaded[in_hand] = data.magazine.min(ammo);
            }
        }
    }

    if pause.active || options.open {
        return;
    }

    // Observer Mode carries no weapon at all: the originals issue binoculars and
    // the area map and nothing else (`OBSERVE.NFO`).
    if session.observer {
        return;
    }

    // The number keys draw a packed weapon, as they do in the originals: digit
    // `n` is armoury entry `n`, the same order the weapons column lists, and a
    // weapon left behind stays behind. Ten keys, because the armoury packs ten
    // weapons: a pack gun used to be drawable when the hunt opened and never
    // again once holstered, since `0` and `9` were not read.
    for (slot, digit) in [
        KeyCode::Digit1,
        KeyCode::Digit2,
        KeyCode::Digit3,
        KeyCode::Digit4,
        KeyCode::Digit5,
        KeyCode::Digit6,
        KeyCode::Digit7,
        KeyCode::Digit8,
        KeyCode::Digit9,
        KeyCode::Digit0,
    ]
    .into_iter()
    .enumerate()
    {
        if keys.just_pressed(digit) && selection.weapons.get(slot).copied().unwrap_or(false) {
            draw(&mut commands, &assets, &audio, &mut session, slot);
            return;
        }
    }

    if keys.just_pressed(KeyCode::KeyH) || controller.holster {
        match session.weapon_state {
            weapon::HOLSTERED if ammo > 0 => {
                session.weapon_state = weapon::DRAWING;
                session.weapon_time = data.draw_time;
                play_gun(&mut commands, &assets, &audio, session.weapon, weapon::UP, 0.8);
            }
            weapon::READY => {
                session.weapon_state = weapon::LOWERING;
                session.weapon_time = data.holster_time;
                play_gun(&mut commands, &assets, &audio, session.weapon, weapon::DOWN, 0.8);
            }
            _ => {}
        }
        return;
    }

    let triggered = controller.fire;
    if !mouse.just_pressed(MouseButton::Left) && !triggered {
        return;
    }

    if session.weapon_state == weapon::HOLSTERED {
        if ammo > 0 {
            session.weapon_state = weapon::DRAWING;
            session.weapon_time = data.draw_time;
            play_gun(&mut commands, &assets, &audio, session.weapon, weapon::UP, 0.8);
        }
        return;
    }

    if session.weapon_state != weapon::READY
        || session.weapon_time > 0.0
        || ammo == 0
        || session.loaded[session.weapon] == 0
    {
        return;
    }

    let in_hand = session.weapon;
    session.ammo[in_hand] = ammo - 1;
    session.loaded[in_hand] = session.loaded[in_hand].saturating_sub(1);
    session.shots += 1;
    session.weapon_time = data.fire_time;
    play_gun(&mut commands, &assets, &audio, session.weapon, weapon::FIRE, 0.9);
    // A report that carries comes back; `weapon::echoes` says which guns have a
    // tail and how far behind the shot it arrives.
    for (delay, gain) in weapon::echoes(in_hand) {
        commands.spawn((
            HuntWorld,
            Echo {
                left: *delay,
                path: data.fire_sound,
                volume: *gain,
            },
        ));
    }

    let Ok((_, camera)) = camera.single() else {
        return;
    };
    let origin = camera.translation;
    let mut direction = camera.forward().as_vec3();
    // Only a shot pulled on the pad is helped: the mouse is already as steady
    // as the player's hand.
    if triggered {
        let centers = animals
            .iter()
            .filter(|(_, animal, _)| animal.dead.is_none())
            .flat_map(|(_, animal, transform)| {
                let scale = animal.scale;
                [
                    transform.translation + Vec3::Y * 1.6 * scale,
                    transform.translation + Vec3::Y * 3.0 * scale,
                ]
            });
        direction = controller::assist(origin, direction, centers);
    }

    // Hits are tested against the species' target zones first, then a head and a
    // body sphere. A head hit does double damage and points; a target zone is a
    // kill whatever the weapon and the species, which is what the manual's
    // "target-zone" note on each animal is for. Zones sit inside the body
    // sphere, so only the first sphere of an animal that the shot threads counts.
    let enters = |center: Vec3, radius: f32| -> Option<f32> {
        let along = (center - origin).dot(direction);
        if !(0.0..=RANGE).contains(&along) {
            return None;
        }
        ((origin + direction * along).distance(center) <= radius).then_some(along)
    };
    let mut best: Option<(Entity, f32, Zone)> = None;
    for (entity, animal, transform) in &animals {
        if animal.dead.is_some() {
            continue;
        }
        let scale = animal.scale;
        let mut hit: Option<(f32, Zone)> = None;
        for zone in content::target_zones(animal.species) {
            // The zones are given in the animal's own axes, so a shot at the
            // back has to follow the way it is facing.
            let center =
                transform.translation + transform.rotation * Vec3::from_array(zone.at) * scale;
            if let Some(along) = enters(center, zone.radius * scale) {
                hit = Some((along, Zone::Vital));
                break;
            }
        }
        if hit.is_none() {
            let head = transform.translation + Vec3::Y * 3.0 * scale;
            hit = enters(head, 0.62 * scale).map(|along| (along, Zone::Head));
        }
        if hit.is_none() {
            let body = transform.translation + Vec3::Y * 1.6 * scale;
            hit = enters(body, 1.35 * scale).map(|along| (along, Zone::Body));
        }
        if let Some((along, zone)) = hit {
            if best.is_none_or(|(_, nearest, _)| along < nearest) {
                best = Some((entity, along, zone));
            }
        }
    }

    let Some((target, range, zone)) = best else {
        return;
    };
    session.hit_flash = 0.35;
    let on_head = zone == Zone::Head;
    let damage = match zone {
        // More than any animal has: the shot reached a target zone.
        Zone::Vital => f32::INFINITY,
        Zone::Head => crate::game::armoury::power(session.weapon) * 2.0,
        Zone::Body => crate::game::armoury::power(session.weapon),
    };

    for (entity, mut animal, transform) in &mut animals {
        if entity != target {
            continue;
        }
        animal.health -= damage;
        animal.alert = 1.0;
        // A wound that does not put it down leaves a trail: the hunter can
        // follow the drops to where the animal finally falls.
        blood::wound(&mut animal);
        if animal.health <= 0.0 && animal.dead.is_none() {
            // Ambient wildlife dies, but it is not quarry: no kill, no score.
            // A poacher is quarry of a different kind: the service pays for
            // him, and no transport is called for a man.
            let points = content::SPECIES[animal.species].points;
            let poacher = animal.species == content::POACHER;
            let quarry = points > 0 && !session.observer && !poacher;
            // `AddShipTask`: the transport is called for quarry that fell to a
            // bullet, and never for a tranquilized animal. Such a body waits
            // where it fell until the ship has it aboard; everything else is
            // carted off after the fall.
            if quarry && !session.tranq {
                ship::collect(&mut ships, entity, transform.translation);
                animal.dead = Some(WAITING_FOR_SHIP);
            } else {
                // A tranquilized animal lies asleep for three quarters of a
                // minute; a killed one holds its death clip's last frame long
                // enough for the fall to play out, then goes. A flier has no
                // body to leave: it drops and is gone almost at once.
                animal.dead = Some(if session.tranq {
                    45.0
                } else if content::is_flier(animal.species) {
                    FLIER_FALL
                } else {
                    AMBIENT_CORPSE_HOLD
                });
            }
            animal.asleep = session.tranq;
            if quarry {
                session.kills += 1;
                // `Game.cpp`: a head hit doubles, the tranquilizer adds a
                // quarter, every accessory takes its own percentage off.
                let share = if on_head { 2.0 } else { 1.0 } * session.score_factor;
                let paid = (points as f32 * share).round() as u32;
                session.score += paid;
                // The console raises its trophy plate here (`TrophyTime`); the
                // port draws its own plaque but prints the same five lines.
                trophy::record(
                    &mut account.room,
                    &mut account.card,
                    &mut account.profile,
                    trophies::Trophy {
                        species: animal.species,
                        scale: animal.scale,
                        weapon: session.weapon,
                        score: paid,
                        base: points,
                        factor: session.score_factor,
                        head: on_head,
                        range,
                        tranq: session.tranq,
                        collected: !session.tranq,
                        equipped: selection.saved_equipment(),
                        taken: trophies::now(),
                    },
                );
            }
            if poacher && !session.observer {
                session.kills += 1;
                let paid = (points as f32 * session.score_factor).round() as u32;
                session.score += paid;
                account.profile.pay(paid);
            }
        }
        break;
    }
}

/// Puts a packed weapon in hand. A weapon already up comes down first and the
/// next one rises when it is out of the way; an empty weapon is not raised.
fn draw(
    commands: &mut Commands,
    assets: &AssetServer,
    audio: &weapon::WeaponAudio,
    session: &mut HuntSession,
    index: usize,
) {
    if session.ammo[index] == 0 {
        return;
    }
    if index == session.weapon {
        // Its own key while it is down raises it again.
        if session.weapon_state == weapon::HOLSTERED {
            session.weapon_state = weapon::DRAWING;
            session.weapon_time = weapon::data(index).draw_time;
            play_gun(commands, assets, audio, index, weapon::UP, 0.8);
        }
        return;
    }
    match session.weapon_state {
        weapon::READY | weapon::DRAWING => {
            session.pending = Some(index);
            session.weapon_state = weapon::LOWERING;
            session.weapon_time = weapon::data(session.weapon).holster_time;
            play_gun(
                commands,
                assets,
                audio,
                session.weapon,
                weapon::DOWN,
                0.8,
            );
        }
        weapon::LOWERING => session.pending = Some(index),
        _ => {
            session.weapon = index;
            session.weapon_state = weapon::DRAWING;
            session.weapon_time = weapon::data(index).draw_time;
            play_gun(commands, assets, audio, index, weapon::UP, 0.8);
        }
    }
}

/// A gunshot's delayed return: the same sample, played again a beat later. The
/// entity is the timer, so a hunt's teardown takes it with the rest of the hunt.
#[derive(Component)]
pub struct Echo {
    /// Seconds left before it plays.
    left: f32,
    path: &'static str,
    volume: f32,
}

/// Plays a report's returns as their clocks come round.
pub fn echoes(
    time: Res<Time>,
    mut commands: Commands,
    assets: Res<AssetServer>,
    mut pending: Query<(Entity, &mut Echo)>,
) {
    for (entity, mut echo) in &mut pending {
        echo.left -= time.delta_secs();
        if echo.left > 0.0 {
            continue;
        }
        play(&mut commands, &assets, echo.path, echo.volume);
        commands.entity(entity).despawn();
    }
}

/// A gun's own sound: the phones' models carry theirs in memory, the PC guns
/// load them by path.
fn play_gun(
    commands: &mut Commands,
    assets: &AssetServer,
    audio: &weapon::WeaponAudio,
    gun: usize,
    phase: u8,
    volume: f32,
) {
    if let Some(handle) = audio.get(gun, phase) {
        commands.spawn((
            AudioPlayer::new(handle),
            PlaybackSettings::DESPAWN.with_volume(Volume::Linear(volume)),
        ));
        return;
    }
    let data = weapon::data(gun);
    let path = match phase {
        weapon::UP => data.draw_sound,
        weapon::DOWN => data.holster_sound,
        weapon::RELOAD => data.reload_sound,
        _ => data.fire_sound,
    };
    play(commands, assets, path, volume);
}

fn play(commands: &mut Commands, assets: &AssetServer, path: &'static str, volume: f32) {
    // A phone gun whose APK would not load has no fallback sound; an empty
    // path must never reach the asset server.
    if path.is_empty() {
        return;
    }
    commands.spawn((
        AudioPlayer::new(assets.load(path)),
        PlaybackSettings::DESPAWN.with_volume(Volume::Linear(volume)),
    ));
}
