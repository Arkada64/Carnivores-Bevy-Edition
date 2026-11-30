use bevy::audio::{AudioPlayer, PlaybackSettings, Volume};
use bevy::input::mouse::AccumulatedMouseMotion;
use bevy::prelude::*;
use bevy::window::PrimaryWindow;

use crate::content;
use crate::game::animals::Animal;
use crate::game::binocular::Binoculars;
use crate::game::terrain::ActiveTerrain;
use crate::game::ship;
use crate::game::trophies;
use crate::game::trophy;
use crate::game::weapon;
use crate::game::world;
use crate::game::{HuntSession, OptionsMenu, Pause};
use crate::settings::Settings;
use crate::states::HuntSelection;

/// How far a shot can connect, in metres.
const RANGE: f32 = 320.0;
/// How long a body waits for the transport before it is cleared anyway. The
/// ship takes a minute at most; this only covers a model that will not load.
const WAITING_FOR_SHIP: f32 = 600.0;
/// Damage multiplier for each weapon in `content::WEAPONS`.
const WEAPON_POWER: [f32; 7] = [1.6, 1.2, 2.5, 0.9, 2.0, 2.0, 0.9];

/// Eye height in original world units: `HeadY` is 220 standing and 110 crouched,
/// and the port counts 128 units to the metre, so 1.72 m and 0.86 m.
const HEAD_STAND: f32 = 220.0;
const HEAD_CROUCH: f32 = 110.0;
const UNITS_PER_METRE: f32 = 128.0;
/// Original caps: 0.3 and 0.7 world units per millisecond.
const WALK_SPEED: f32 = 2.4;
const RUN_SPEED: f32 = 5.6;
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
    app.world_mut().spawn((
        Player::default(),
        Camera3d::default(),
        Projection::from(PerspectiveProjection {
            fov,
            // The originals clip at 16 world units (6.25 cm); that is what cuts
            // the near-model stock off and leaves the weapon in view.
            near: 16.0 / 256.0,
            far: 9_000.0,
            ..default()
        }),
        Transform::from_xyz(0.0, 16.0, 28.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));
}

pub fn apply_fov(
    settings: Res<Settings>,
    selection: Res<HuntSelection>,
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
    if weapon::scoped(selection.weapon, session.weapon_state) {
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
    motion: Res<AccumulatedMouseMotion>,
    mouse: Res<ButtonInput<MouseButton>>,
    settings: Res<Settings>,
    pause: Res<Pause>,
    options: Res<OptionsMenu>,
    mut camera: Query<&mut Transform, With<Player>>,
) {
    if pause.active || options.open || !mouse.pressed(MouseButton::Right) {
        return;
    }
    if motion.delta == Vec2::ZERO {
        return;
    }
    let Ok(mut transform) = camera.single_mut() else {
        return;
    };

    let sensitivity = 0.0022 * settings.sensitivity;
    let (yaw, pitch, roll) = transform.rotation.to_euler(EulerRot::YXZ);
    let yaw = yaw - motion.delta.x * sensitivity;
    let pitch = (pitch - motion.delta.y * sensitivity).clamp(-1.5, 1.5);
    transform.rotation = Quat::from_euler(EulerRot::YXZ, yaw, pitch, roll);
}

pub fn movement(
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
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

    // `if (KeyboardState[KeyMap.fkCrouch] & 128) KeyFlags += kfDown`. Carnivores
    // and Carnivores 2 hold the crouch, Ice Age made it a toggle; the port keeps
    // the held crouch, like `Shift` for the run.
    player.crouched = keys.pressed(KeyCode::ControlLeft) || keys.pressed(KeyCode::ControlRight);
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
    let running = keys.pressed(KeyCode::ShiftLeft)
        && !player.crouched
        && session.weapon_state == weapon::HOLSTERED;
    let speed = if running { RUN_SPEED } else { WALK_SPEED };
    let target = direction.normalize_or_zero() * speed;

    let change = target - player.velocity;
    let rate = if direction == Vec3::ZERO {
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

    if player.grounded && keys.just_pressed(KeyCode::Space) {
        player.vertical = JUMP_SPEED;
        player.grounded = false;
    }
    if !player.grounded {
        player.vertical -= GRAVITY * dt;
        position.y += player.vertical * dt;
    }

    if position.y <= ground + eye_height {
        position.y = ground + eye_height;
        // `if (YSpeed < -600)` plays a step sample on a hard landing. Our speeds
        // are twice the original's world units per millisecond, so is the
        // threshold, and only a real fall counts - not walking over a slope.
        if !player.grounded && player.vertical < -2.0 * 600.0 / 256.0 {
            player.landing = -player.vertical;
        }
        player.vertical = 0.0;
        player.grounded = true;
    } else {
        player.grounded = false;
    }

    if player.grounded {
        position.y = ground + eye_height;
    }

    // The original bob is `stepdy = min(1, |V| + |S|) * sin(RealTime/80) * 22`
    // world units, where the speeds are units per millisecond (256 to the
    // metre) and the bob is added straight to the camera's Y. One 0.5 s cycle
    // is one footfall, and a step sample plays as the bob turns downward.
    // Walk and run caps are 0.3 and 0.7 world units per millisecond, which is
    // 0.125 units/ms per m/s of our speed.
    let planar = player.velocity.length();
    let units = (planar * 0.125).min(0.7);
    let stepdy = (time.elapsed_secs() * 1000.0 / 80.0).sin() * (22.0 / 256.0) * units;
    player.stepdd = player.step_delta;
    player.step_delta = stepdy - player.stepdy;
    player.stepdy = stepdy;
    position.y += stepdy;

    transform.translation = position;
}

/// Original `HWALK1-3` footsteps. The originals fire a sample when the head bob
/// turns from rising to falling (`d < 0 && stepdd >= 0`), so the sound is locked
/// to the same 0.5 s cycle as the view motion, at volume `24 + VSpeed*50` of 255.
pub fn footsteps(
    pause: Res<Pause>,
    options: Res<OptionsMenu>,
    mut player: Query<&mut Player>,
    mut next_step: Local<usize>,
    mut commands: Commands,
    assets: Res<AssetServer>,
) {
    if pause.active || options.open {
        return;
    }
    let Ok(mut player) = player.single_mut() else {
        return;
    };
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
    let path = format!("audio/steps/walk{}.wav", *next_step + 1);
    *next_step = (*next_step + 1) % 3;
    let volume = if stepped { 24.0 + units * 50.0 } else { 64.0 } / 255.0;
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
    pause: Res<Pause>,
    options: Res<OptionsMenu>,
    selection: Res<HuntSelection>,
    mut session: ResMut<HuntSession>,
    mut ships: ResMut<ship::ShipQueue>,
    mut card: ResMut<trophy::TrophyCard>,
    mut room: ResMut<trophies::TrophyRoom>,
    camera: Query<&Transform, With<Player>>,
    mut animals: Query<(Entity, &mut Animal, &Transform)>,
    mut commands: Commands,
    assets: Res<AssetServer>,
) {
    let dt = time.delta_secs();
    let data = weapon::data(selection.weapon);

    session.weapon_time = (session.weapon_time - dt).max(0.0);
    session.hit_flash = (session.hit_flash - dt).max(0.0);

    if session.weapon_state == weapon::DRAWING && session.weapon_time <= 0.0 {
        session.weapon_state = weapon::READY;
    }
    if session.weapon_state == weapon::LOWERING && session.weapon_time <= 0.0 {
        session.weapon_state = weapon::HOLSTERED;
    }
    if session.weapon_state == weapon::READY
        && session.weapon_time <= 0.0
        && session.ammo == 0
    {
        session.weapon_state = weapon::LOWERING;
        session.weapon_time = data.holster_time;
        play(&mut commands, &assets, data.holster_sound, 0.8);
    }

    if pause.active || options.open {
        return;
    }

    // Observer Mode carries no weapon at all: the originals issue binoculars and
    // the area map and nothing else (`OBSERVE.NFO`).
    if session.observer {
        return;
    }

    if keys.just_pressed(KeyCode::KeyH) {
        match session.weapon_state {
            weapon::HOLSTERED if session.ammo > 0 => {
                session.weapon_state = weapon::DRAWING;
                session.weapon_time = data.draw_time;
                play(&mut commands, &assets, data.draw_sound, 0.8);
            }
            weapon::READY => {
                session.weapon_state = weapon::LOWERING;
                session.weapon_time = data.holster_time;
                play(&mut commands, &assets, data.holster_sound, 0.8);
            }
            _ => {}
        }
        return;
    }

    if !mouse.just_pressed(MouseButton::Left) {
        return;
    }

    if session.weapon_state == weapon::HOLSTERED {
        if session.ammo > 0 {
            session.weapon_state = weapon::DRAWING;
            session.weapon_time = data.draw_time;
            play(&mut commands, &assets, data.draw_sound, 0.8);
        }
        return;
    }

    if session.weapon_state != weapon::READY
        || session.weapon_time > 0.0
        || session.ammo == 0
    {
        return;
    }

    session.ammo -= 1;
    session.shots += 1;
    session.weapon_time = data.fire_time;
    play(&mut commands, &assets, data.fire_sound, 0.9);

    let Ok(camera) = camera.single() else {
        return;
    };
    let origin = camera.translation;
    let direction = camera.forward().as_vec3();

    // Hits are tested against a body and a head sphere per animal. The nearest
    // sphere along the shot wins, and a head hit does double damage and points.
    let mut best: Option<(Entity, f32, bool)> = None;
    for (entity, animal, transform) in &animals {
        if animal.dead.is_some() {
            continue;
        }
        let scale = animal.scale;
        let body = transform.translation + Vec3::Y * 1.6 * scale;
        let head = transform.translation + Vec3::Y * 3.0 * scale;
        for (center, radius, is_head) in [(body, 1.35 * scale, false), (head, 0.62 * scale, true)] {
            let along = (center - origin).dot(direction);
            if !(0.0..=RANGE).contains(&along) {
                continue;
            }
            if (origin + direction * along).distance(center) > radius {
                continue;
            }
            if best.is_none_or(|(_, nearest, _)| along < nearest) {
                best = Some((entity, along, is_head));
            }
        }
    }

    let Some((target, range, on_head)) = best else {
        return;
    };
    session.hit_flash = 0.35;
    let damage = WEAPON_POWER[selection.weapon] * if on_head { 2.0 } else { 1.0 };

    for (entity, mut animal, transform) in &mut animals {
        if entity != target {
            continue;
        }
        animal.health -= damage;
        animal.alert = 1.0;
        if animal.health <= 0.0 && animal.dead.is_none() {
            // Ambient wildlife dies, but it is not quarry: no kill, no score.
            let points = content::SPECIES[animal.species].points;
            let quarry = points > 0 && !session.observer;
            // `AddShipTask`: the transport is called for quarry that fell to a
            // bullet, and never for a tranquilized animal. Such a body waits
            // where it fell until the ship has it aboard; everything else is
            // carted off after the fall.
            if quarry && !session.tranq {
                ship::collect(&mut ships, entity, transform.translation);
                animal.dead = Some(WAITING_FOR_SHIP);
            } else {
                animal.dead = Some(if session.tranq { 45.0 } else { 1.1 });
            }
            if quarry {
                session.kills += 1;
                // `Game.cpp`: a head hit doubles, the tranquilizer adds a
                // quarter, every accessory takes its own percentage off.
                let share = if on_head { 2.0 } else { 1.0 } * session.score_factor;
                let paid = (points as f32 * share).round() as u32;
                session.score += paid;
                // The console raises its trophy plate here (`TrophyTime`), and
                // the port's plate also prints the modifiers it never had.
                trophy::record(
                    &mut room,
                    &mut card,
                    trophies::Trophy {
                        species: animal.species,
                        scale: animal.scale,
                        weapon: selection.weapon,
                        score: paid,
                        base: points,
                        factor: session.score_factor,
                        head: on_head,
                        range,
                        tranq: session.tranq,
                        collected: !session.tranq,
                        equipped: selection.equipment,
                        taken: trophies::now(),
                    },
                );
            }
        }
        break;
    }
}

fn play(commands: &mut Commands, assets: &AssetServer, path: &'static str, volume: f32) {
    commands.spawn((
        AudioPlayer::new(assets.load(path)),
        PlaybackSettings::DESPAWN.with_volume(Volume::Linear(volume)),
    ));
}
