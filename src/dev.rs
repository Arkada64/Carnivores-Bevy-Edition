//! Scripted scenarios for checking the game without playing it by hand.
//!
//! `CARNY_SCENARIO=<name> cargo run` starts one of the scenarios below instead
//! of the main menu. A scenario drives the game from code — picks a hunt,
//! raises a weapon, wounds an animal, shoots a flier — waits for it to play
//! out, saves a screenshot to `target/scenario_<name>_<tag>.png`, prints what
//! it found and quits. It exists so the things this port keeps breaking in
//! ways only a pair of eyes used to catch (a menu laid out wrong, a weapon's
//! picture, a flash that never appears, a trail that never lands) can be
//! checked in seconds, and so those checks stay in the repository instead of
//! being written as a throwaway probe and deleted again.
//!
//! Names: `menu`, `console`, `packs`, `hunt`, `binocular`, `fire`, `blood`,
//! `flier`.
//!
//! This is a development tool, not a part of the game: nothing links to it,
//! it is compiled out of release builds, and it is only reachable through the
//! environment variable.

use bevy::input::mouse::MouseMotion;
use bevy::prelude::*;
use bevy::window::{CursorGrabMode, CursorOptions, PrimaryWindow};
use bevy::time::{Real, Virtual};
use bevy::render::view::screenshot::{save_to_disk, Screenshot};

use crate::content;
use crate::game::animals::{Activity, Animal};
use crate::game::binocular::Binoculars;
use crate::game::blood::{self, BloodSpot};
use crate::game::climate::{Climate, Weather};
use crate::game::flash::Flash;
use crate::game::player::{self, Player};
use crate::game::terrain::ActiveTerrain;
use crate::game::weapon;
use crate::game::world;
use crate::game::{armoury, HuntSession};
use crate::states::{HuntSelection, Screen};

/// The scenarios `CARNY_SCENARIO` accepts.
pub const NAMES: [&str; 26] = [
    "menu",
    "options",
    "loading",
    "console",
    "setup",
    "packs",
    "hunt",
    "binocular",
    "fire",
    "sniper",
    "reload",
    "ship",
    "cursor",
    "mp_host",
    "mp_join",
    "mp_body",
    "mp_walk",
    "mp_gun",
    "blood",
    "flier",
    "weather",
    "water",
    "blizzard",
    "sky",
    "scope",
    "pause",
];

/// The scenario named by the environment, if it is one this file knows.
pub fn requested() -> Option<&'static str> {
    let name = std::env::var("CARNY_SCENARIO").ok()?;
    let name = name.trim();
    match NAMES.iter().copied().find(|known| *known == name) {
        Some(name) => Some(name),
        None => {
            eprintln!("unknown CARNY_SCENARIO {name:?}; one of {NAMES:?}");
            None
        }
    }
}

/// Which scenario is running, and how far it has got.
#[derive(Resource)]
pub struct Scenario {
    name: &'static str,
    /// Seconds since the app started.
    t: f32,
    /// The step the script is on.
    stage: u8,
    /// When the current step took its screenshot, so it can wait for it.
    hold: f32,
    /// A camera heading recorded by a step so a later one can compare.
    yaw: f32,
}

impl Scenario {
    pub fn new(name: &'static str) -> Self {
        Self {
            name,
            t: 0.0,
            stage: 0,
            hold: 0.0,
            yaw: 0.0,
        }
    }
}

/// The window and the two resources only a couple of scenarios touch, bundled
/// so the driver stays inside Bevy's system-parameter limit.
#[derive(bevy::ecs::system::SystemParam)]
pub struct Extras<'w, 's> {
    net: Res<'w, crate::game::net::Net>,
    clock: ResMut<'w, Time<Virtual>>,
    climate: ResMut<'w, Climate>,
    binoculars: ResMut<'w, Binoculars>,
    pause: ResMut<'w, crate::game::Pause>,
    cursors: Query<'w, 's, (&'static Window, &'static CursorOptions), With<PrimaryWindow>>,
    views: Query<'w, 's, &'static crate::game::viewmodel::ViewModel>,
    focus: ResMut<'w, crate::ui::hunt_setup::Focus>,
    options: ResMut<'w, crate::game::OptionsMenu>,
}

/// A number from the environment, or `fallback` when it is not one.
fn env_index(name: &str, fallback: usize) -> usize {
    std::env::var(name)
        .ok()
        .and_then(|value| value.trim().parse().ok())
        .unwrap_or(fallback)
}

/// Drives the running scenario. Every step is keyed off wall-clock seconds, so
/// a scenario reads top to bottom as a timeline.
#[allow(clippy::too_many_arguments)]
pub fn drive(
    time: Res<Time<Real>>,
    mut scenario: ResMut<Scenario>,
    mut next: ResMut<NextState<Screen>>,
    mut selection: ResMut<HuntSelection>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut mouse: ResMut<ButtonInput<MouseButton>>,
    mut commands: Commands,
    mut exit: MessageWriter<AppExit>,
    mut camera: Query<&mut Transform, (With<Player>, Without<Animal>)>,
    mut animals: Query<(&mut Animal, &mut Transform), Without<Player>>,
    spots: Query<(&BloodSpot, &GlobalTransform)>,
    flashes: Query<(&Flash, &GlobalTransform)>,
    terrain: Option<Res<ActiveTerrain>>,
    mut session: ResMut<HuntSession>,
    mut motion: MessageWriter<MouseMotion>,
    mut extras: Extras,
) {
    scenario.t += time.delta_secs();
    let ground = |x: f32, z: f32| match terrain.as_ref() {
        Some(terrain) => terrain.height(x, z),
        None => world::terrain_height(x, z),
    };

    // First frame: put the game into the state the scenario needs.
    if scenario.stage == 0 {
        scenario.stage = 1;
        match scenario.name {
            "menu" => {}
            "options" => extras.options.open = true,
            "loading" => next.set(Screen::Loading),
            "console" => {
                pack_revolver(&mut selection);
                next.set(Screen::HuntSetup);
            }
            "setup" => {
                // The console with a chosen quarry in its photo bay, for
                // looking at the portraits: `CARNY_TARGET` is a species index
                // and `CARNY_AREA` an area index.
                pack_revolver(&mut selection);
                selection.area = env_index("CARNY_AREA", 0);
                selection.target = env_index("CARNY_TARGET", 25);
                next.set(Screen::HuntSetup);
            }
            "packs" => next.set(Screen::Packs),
            "reload" => {
                // The double-barrel with a double load: six shells, two at a
                // time, so the action opens after every pair.
                selection.weapons = [false; armoury::MAX_WEAPONS];
                selection.weapons[4] = true;
                selection.weapon = 4;
                selection.equipment[content::DOUBLE_AMMO] = true;
                selection.area = 0;
                selection.target = 0;
                selection.time = 1;
                selection.observer = false;
                selection.tranq = false;
                next.set(Screen::Hunt);
            }
            "blizzard" => {
                pack_revolver(&mut selection);
                selection.area = ice_age_area();
                next.set(Screen::Hunt);
            }
            "sniper" | "scope" => {
                // The scoped rifle on its own: drawing it puts the hunter
                // behind the optic, which is the only view the scope's shot
                // effects are ever seen from.
                selection.weapons = [false; armoury::MAX_WEAPONS];
                selection.weapons[2] = true;
                selection.weapon = 2;
                selection.area = 0;
                selection.target = 0;
                selection.time = 1;
                selection.observer = false;
                selection.tranq = false;
                next.set(Screen::Hunt);
            }
            "binocular" => {
                // A clear animal at 18 m: the scan only reads what is on the
                // reticle, so the scenario puts one there instead of hoping
                // the spawn happens to face quarry.
                selection.area = 0;
                selection.target = 0;
                selection.time = 1;
                selection.observer = false;
                selection.tranq = false;
                next.set(Screen::Hunt);
            }
            _ => {
                pack_revolver(&mut selection);
                next.set(Screen::Hunt);
            }
        }
        return;
    }

    match scenario.name {
        "menu" => {
            if scenario.stage == 1 && scenario.t > 1.2 {
                snap(&mut commands, &mut scenario, "main");
                scenario.stage = 2;
            }
            if scenario.stage == 2 && scenario.t > 1.9 {
                done(&mut exit, &scenario);
            }
        }
        "options" => {
            if scenario.stage == 1 && scenario.t > 1.0 {
                snap(&mut commands, &mut scenario, "options");
                scenario.stage = 2;
            }
            if scenario.stage == 2 && scenario.t > 1.7 {
                done(&mut exit, &scenario);
            }
        }
        "console" => {
            if scenario.stage == 1 && scenario.t > 1.0 {
                snap(&mut commands, &mut scenario, "revolver");
                scenario.stage = 2;
            }
            if scenario.stage == 2 && scenario.t > 1.7 {
                done(&mut exit, &scenario);
            }
        }
        "setup" => {
            // The screen puts its own focus back on the location column when it
            // opens, so the dinosaur column is chosen once it is up.
            if scenario.stage == 1 && scenario.t > 1.0 {
                extras.focus.column = crate::ui::hunt_setup::Column::Dinosaur;
                // The row is the env's, not the selection's: a species the island
                // does not take was already reset out of the selection, and this
                // scenario is also how a locked row gets looked at.
                extras.focus.row = env_index("CARNY_TARGET", selection.target);
                scenario.stage = 2;
            }
            if scenario.stage == 2 && scenario.t > 1.4 {
                snap(&mut commands, &mut scenario, "dino");
                scenario.stage = 3;
            }
            if scenario.stage == 3 && scenario.t > 2.1 {
                done(&mut exit, &scenario);
            }
        }
        "packs" => {
            if scenario.stage == 1 && scenario.t > 1.0 {
                snap(&mut commands, &mut scenario, "empty");
                scenario.stage = 2;
            }
            if scenario.stage == 2 && scenario.t > 1.7 {
                done(&mut exit, &scenario);
            }
        }
        "hunt" => {
            if scenario.stage == 1 && scenario.t > 1.6 {
                keys.press(KeyCode::KeyH);
                scenario.stage = 2;
            }
            if scenario.stage == 2 && scenario.t > 2.5 {
                snap(&mut commands, &mut scenario, "drawn");
                scenario.stage = 3;
            }
            if scenario.stage == 3 && scenario.t > 2.8 {
                if session.weapon_state != weapon::READY {
                    fail(
                        &scenario,
                        &format!("the revolver is at state {} after drawing", session.weapon_state),
                    );
                }
                println!(
                    "SCENARIO hunt: revolver ready, {} rounds in the cylinder",
                    session.ammo[session.weapon]
                );
                scenario.stage = 4;
            }
            if scenario.stage == 4 && scenario.t > 3.4 {
                done(&mut exit, &scenario);
            }
        }
        "fire" => {
            if scenario.stage == 1 && scenario.t > 1.6 {
                keys.press(KeyCode::KeyH);
                scenario.stage = 2;
            }
            if scenario.stage == 2 && scenario.t > 2.5 {
                // The barrel's rest point, to prove the gun takes the kick on
                // the shot rather than a few frames later.
                scenario.hold = extras
                    .views
                    .iter()
                    .find(|view| view.weapon == session.weapon)
                    .map(|view| view.muzzle_now.z)
                    .unwrap_or(0.0);
                // Fire, then stop the clock. A screenshot is read back a
                // frame or two after it is asked for, and the flash only lives
                // for a few frames; holding the world still means the picture
                // shows the flash instead of the frame before it.
                mouse.press(MouseButton::Left);
                extras.clock.pause();
                scenario.stage = 3;
            }
            if scenario.stage == 3 && scenario.t > 2.75 {
                println!(
                    "SCENARIO fire: {} flash(es) alive after the shot, {} smoke puff(s)",
                    flashes.iter().count(),
                    session.smoke_puffs
                );
                if flashes.iter().next().is_none() {
                    fail(&scenario, "the shot drew no flash");
                }
                if session.smoke_puffs == 0 {
                    fail(&scenario, "the shot left no smoke");
                }
                let kick = extras
                    .views
                    .iter()
                    .find(|view| view.weapon == session.weapon)
                    .map(|view| view.muzzle_now.z)
                    .unwrap_or(scenario.hold);
                let moved = (kick - scenario.hold).abs();
                println!(
                    "SCENARIO fire: the muzzle moved {moved:.3} units on the shot"
                );
                if moved < 0.05 {
                    fail(&scenario, "the gun did not recoil on the shot");
                }
                snap(&mut commands, &mut scenario, "flash");
                scenario.stage = 4;
            }
            if scenario.stage == 4 && scenario.t > 2.95 {
                snap(&mut commands, &mut scenario, "hold");
                scenario.stage = 5;
            }
            if scenario.stage == 5 && scenario.t > 3.0 {
                extras.clock.unpause();
                snap(&mut commands, &mut scenario, "after");
                scenario.stage = 6;
            }
            if scenario.stage == 6 && scenario.t > 3.4 {
                // The flash is a few frames, not a smokescreen: a fifth of a
                // second after the shot there must be nothing left over the
                // gun while the fire clip plays out.
                let alive = flashes.iter().count();
                println!("SCENARIO fire: {alive} flash(es) left after the recoil opened");
                if alive != 0 {
                    fail(&scenario, "the flash outlived the recoil");
                }
                snap(&mut commands, &mut scenario, "clear");
                scenario.stage = 7;
            }
            if scenario.stage == 7 && scenario.t > 3.9 {
                println!("SCENARIO fire: {} shots fired", session.shots);
                done(&mut exit, &scenario);
            }
        }
        "binocular" => {
            if scenario.stage == 1 && scenario.t > 1.6 {
                // Put the hunter 18 m from a live animal instead of moving the
                // animal: the herd system owns its animals' positions.
                let nearest = animals
                    .iter()
                    .filter(|(animal, _)| animal.dead.is_none() && animal.flight.is_none())
                    .map(|(animal, transform)| (transform.translation, animal.species))
                    .next();
                if let Some((at, species)) = nearest {
                    if let Ok(mut camera) = camera.single_mut() {
                        let spot = at + Vec3::new(0.0, 0.0, 18.0);
                        camera.translation =
                            Vec3::new(spot.x, ground(spot.x, spot.z) + 1.7, spot.z);
                        camera.look_at(at + Vec3::Y * 0.86, Vec3::Y);
                        println!(
                            "SCENARIO binocular: looking at {} from {:.1} m",
                            content::SPECIES[species].name,
                            camera.translation.distance(at)
                        );
                    }
                }
                scenario.stage = 2;
            }
            if scenario.stage == 2 && scenario.t > 2.2 {
                // Toggle from code: a scenario does not depend on system
                // ordering to see its own injected key.
                extras.binoculars.active = true;
                scenario.stage = 3;
            }
            if scenario.stage == 3 && scenario.t > 2.8 {
                if !extras.binoculars.active {
                    fail(&scenario, "the binoculars did not open");
                }
                match extras.binoculars.scan() {
                    Some(scan) => println!(
                        "SCENARIO binocular: {} at {:.1} m",
                        content::SPECIES[scan.species].name, scan.distance
                    ),
                    None => fail(&scenario, "the binoculars found no animal"),
                }
                snap(&mut commands, &mut scenario, "view");
                scenario.stage = 4;
            }
            if scenario.stage == 4 && scenario.t > 3.5 {
                done(&mut exit, &scenario);
            }
        }
        "pause" => {
            // The weapon drawn, then the pause screen over it: the near pass is
            // drawn after the UI, so a gun held when the player paused used to
            // lie across the menu.
            if scenario.stage == 1 && scenario.t > 1.6 {
                keys.press(KeyCode::KeyH);
                scenario.stage = 2;
            }
            if scenario.stage == 2 && scenario.t > 2.6 {
                extras.pause.active = true;
                scenario.stage = 3;
            }
            if scenario.stage == 3 && scenario.t > 3.2 {
                snap(&mut commands, &mut scenario, "paused");
                scenario.stage = 4;
            }
            if scenario.stage == 4 && scenario.t > 3.8 {
                extras.pause.active = false;
                done(&mut exit, &scenario);
            }
        }
        "scope" => {
            // The optic aimed at the hunter's own boots: the plate is two
            // metres down the view axis, and the ground it looks at is closer
            // than that, so this is where it used to be cut by the terrain.
            if scenario.stage == 1 && scenario.t > 1.6 {
                keys.press(KeyCode::KeyH);
                scenario.stage = 2;
            }
            if scenario.stage == 2 && scenario.t > 2.4 {
                if let Ok(mut camera) = camera.single_mut() {
                    let (yaw, _, _) = camera.rotation.to_euler(EulerRot::YXZ);
                    camera.rotation = Quat::from_euler(EulerRot::YXZ, yaw, -1.30, 0.0);
                }
                scenario.stage = 3;
            }
            if scenario.stage == 3 && scenario.t > 3.0 {
                snap(&mut commands, &mut scenario, "down");
                scenario.stage = 4;
            }
            if scenario.stage == 4 && scenario.t > 3.4 {
                done(&mut exit, &scenario);
            }
        }
        "sniper" => {
            if scenario.stage == 1 && scenario.t > 1.6 {
                keys.press(KeyCode::KeyH);
                scenario.stage = 2;
            }
            if scenario.stage == 2 && scenario.t > 2.4 {
                // The optic, before anything is fired through it.
                snap(&mut commands, &mut scenario, "aim");
                scenario.stage = 3;
            }
            if scenario.stage == 3 && scenario.t > 2.7 {
                mouse.press(MouseButton::Left);
                scenario.stage = 4;
            }
            if scenario.stage == 4 && scenario.t > 2.85 {
                // A scoped shot shows no blast: the bore is under the scope and
                // the plate's ring would cover it. It does leave smoke.
                let blasts = flashes.iter().count();
                println!(
                    "SCENARIO sniper: {blasts} flash(es) and {} smoke puff(s) through the optic",
                    session.smoke_puffs
                );
                if blasts != 0 {
                    fail(&scenario, "the scoped shot drew a muzzle flash");
                }
                if session.smoke_puffs == 0 {
                    fail(&scenario, "the scoped shot left no smoke");
                }
                snap(&mut commands, &mut scenario, "shot");
                scenario.stage = 5;
            }
            if scenario.stage == 5 && scenario.t > 3.05 {
                scenario.stage = 6;
            }
            if scenario.stage == 6 && scenario.t > 3.4 {
                snap(&mut commands, &mut scenario, "rise");
                scenario.stage = 7;
            }
            if scenario.stage == 7 && scenario.t > 3.9 {
                println!(
                    "SCENARIO sniper: state {}, {} round(s) left",
                    session.weapon_state, session.ammo[2]
                );
                done(&mut exit, &scenario);
            }
        }
        "reload" => {
            if scenario.stage == 1 && scenario.t > 1.6 {
                keys.press(KeyCode::KeyH);
                scenario.stage = 2;
            }
            if scenario.stage == 2 && scenario.t > 2.5 {
                mouse.press(MouseButton::Left);
                scenario.stage = 3;
            }
            if scenario.stage == 3 && scenario.t > 2.54 {
                // The blast lives 0.075 s, so this is the only window a
                // scenario can count it in.
                let blasts = flashes.iter().count();
                println!(
                    "SCENARIO reload: {blasts} flash(es) and {} puff(s) on the first shell",
                    session.smoke_puffs
                );
                if blasts == 0 {
                    fail(&scenario, "the double-barrel drew no muzzle flash");
                }
                // A screenshot is read back a frame or two late; hold the
                // world still and take it a beat after the shot, as `fire` does.
                extras.clock.pause();
                scenario.stage = 31;
            }
            if scenario.stage == 31 && scenario.t > 2.8 {
                snap(&mut commands, &mut scenario, "first");
                extras.clock.unpause();
                mouse.release(MouseButton::Left);
                scenario.stage = 4;
            }
            if scenario.stage == 4 && scenario.t > 3.1 {
                mouse.press(MouseButton::Left);
                scenario.stage = 41;
            }
            // The second shell is the other bore: hold that frame too, so the
            // two stills can be compared.
            if scenario.stage == 41 && scenario.t > 3.14 {
                extras.clock.pause();
                scenario.stage = 42;
            }
            if scenario.stage == 42 && scenario.t > 3.4 {
                snap(&mut commands, &mut scenario, "second");
                extras.clock.unpause();
                scenario.stage = 5;
            }
            if scenario.stage == 5 && scenario.t > 3.8 {
                // Both barrels are spent; the hunter still carries ten shells,
                // so the action must be open rather than the gun lowered.
                println!(
                    "SCENARIO reload: state {} after two shells, {} loaded, {} carried",
                    session.weapon_state, session.loaded[4], session.ammo[4]
                );
                if session.weapon_state != weapon::RELOADING {
                    fail(&scenario, "the double-barrel did not reload after two shells");
                }
                if session.ammo[4] != 10 {
                    fail(&scenario, "the double load did not start at twelve shells");
                }
                snap(&mut commands, &mut scenario, "reloading");
                scenario.stage = 6;
            }
            if scenario.stage == 6 && scenario.t > 5.6 {
                println!(
                    "SCENARIO reload: state {} after the reload, {} loaded, {} carried, {} shot(s)",
                    session.weapon_state, session.loaded[4], session.ammo[4], session.shots
                );
                if session.weapon_state != weapon::READY {
                    fail(&scenario, "the gun did not come back up loaded");
                }
                if session.loaded[4] != 2 {
                    fail(&scenario, "the reload did not put two fresh shells in");
                }
                if session.shots != 2 {
                    fail(&scenario, "the reload fired a shell of its own");
                }
                snap(&mut commands, &mut scenario, "loaded");
                scenario.stage = 7;
            }
            if scenario.stage == 7 && scenario.t > 6.0 {
                done(&mut exit, &scenario);
            }
        }
        "ship" => {
            if scenario.stage == 1 && scenario.t > 1.2 {
                // Put a hunted animal in the crosshairs and drop it with one
                // shot, so the transport is called the way a kill calls it.
                let Ok(mut camera) = camera.single_mut() else {
                    return;
                };
                let forward = camera.forward().as_vec3();
                let mut placed = false;
                for (mut animal, mut transform) in &mut animals {
                    if animal.dead.is_some()
                        || animal.species >= content::HUNTABLE
                        || content::is_flier(animal.species)
                    {
                        continue;
                    }
                    let point = camera.translation + forward * 8.0;
                    transform.translation = Vec3::new(point.x, ground(point.x, point.z), point.z);
                    animal.health = 1.0;
                    placed = true;
                    break;
                }
                if !placed {
                    fail(&scenario, "no animal to shoot");
                }
                let look = camera.translation + forward * 8.0;
                camera.look_at(Vec3::new(look.x, look.y - 0.6, look.z), Vec3::Y);
                scenario.stage = 2;
            }
            if scenario.stage == 2 && scenario.t > 2.0 {
                keys.press(KeyCode::KeyH);
                scenario.stage = 3;
            }
            if scenario.stage == 3 && scenario.t > 2.8 {
                // A spooked animal can drift out of the fixed aim line, so the
                // shot follows it wherever it has got to.
                if let Ok(mut camera) = camera.single_mut() {
                    let nearest = animals
                        .iter()
                        .filter(|(animal, _)| {
                            animal.dead.is_none()
                                && animal.species < content::HUNTABLE
                                && !content::is_flier(animal.species)
                        })
                        .map(|(_, transform)| transform.translation)
                        .min_by(|a, b| {
                            a.distance(camera.translation)
                                .total_cmp(&b.distance(camera.translation))
                        });
                    if let Some(at) = nearest {
                        camera.look_at(at + Vec3::Y * 0.9, Vec3::Y);
                    }
                }
                mouse.press(MouseButton::Left);
                scenario.stage = 4;
            }
            if scenario.stage == 4 && scenario.t > 3.4 {
                // The pilot answers on the kill and the hull is a few seconds
                // behind: the acknowledgement is in, and no jet is running yet.
                println!(
                    "SCENARIO ship: {} kill(s), {} acknowledgement(s), {} jet loop(s)",
                    session.kills, session.ship_acknowledged, session.ship_jets
                );
                if session.kills != 1 {
                    fail(&scenario, "the shot did not bring the animal down");
                }
                if session.ship_acknowledged == 0 {
                    fail(&scenario, "the transport did not answer the call");
                }
                if session.ship_jets != 0 {
                    fail(&scenario, "the transport set off before its call had waited");
                }
                snap(&mut commands, &mut scenario, "called");
                scenario.stage = 5;
            }
            if scenario.stage == 5 && session.ship_jets > 0 {
                println!("SCENARIO ship: the transport set off at {:.1}s", scenario.t);
                if scenario.t < crate::game::ship::CALL_DELAY {
                    fail(&scenario, "the transport set off inside its call delay");
                }
                scenario.stage = 6;
            }
            if scenario.stage == 5 && scenario.t > crate::game::ship::CALL_DELAY + 20.0 {
                fail(&scenario, "the transport never set off");
            }
            // The hull then crosses ninety metres to the carcass before its
            // magnet starts paying out: about sixteen seconds at `speed 24`.
            if scenario.stage == 6 && session.ship_magnet > 0 {
                println!(
                    "SCENARIO ship: magnet motor started, {} cue(s) at {:.1}s",
                    session.ship_magnet,
                    scenario.t
                );
                snap(&mut commands, &mut scenario, "magnet");
                scenario.hold = scenario.t;
                scenario.stage = 7;
            }
            if scenario.stage == 6 && scenario.t > 140.0 {
                fail(&scenario, "the transport never lowered its magnet");
            }
            // Once the winch has the body, step back and look up at it: the
            // carcass belongs against the magnet's underside, not floating a
            // body-length under it.
            if scenario.stage == 7 && scenario.t > scenario.hold + 0.6 {
                let carried = animals
                    .iter()
                    .find(|(animal, _)| animal.carried)
                    .map(|(_, transform)| transform.translation)
                    // Wait until it is well off the ground, so the shot is of the
                    // body up against the magnet rather than at the pickup.
                    .filter(|at| at.y - ground(at.x, at.z) > 7.0);
                if let (Some(at), Ok(mut camera)) = (carried, camera.single_mut()) {
                    let back = camera.forward().as_vec3();
                    let eye = at - back * 18.0;
                    // Level with the carcass, for a side-on view of it against
                    // the magnet instead of from underneath the disc.
                    camera.translation = Vec3::new(eye.x, at.y - 0.4, eye.z);
                    // The viewmodel owns the middle of the screen, so the body
                    // is framed off to the side of it.
                    let right = camera.rotation * Vec3::X;
                    camera.look_at(at + right * 4.5, Vec3::Y);
                    scenario.stage = 8;
                }
            }
            if scenario.stage == 7 && scenario.t > scenario.hold + 30.0 {
                fail(&scenario, "the transport never lifted the body");
            }
            if scenario.stage == 8 && scenario.t > scenario.hold + 1.2 {
                snap(&mut commands, &mut scenario, "hoist");
                scenario.hold = scenario.t;
                scenario.stage = 9;
            }
            if scenario.stage == 9 && scenario.t > scenario.hold + 0.4 {
                done(&mut exit, &scenario);
            }
        }
        "loading" => {
            // The reel before a hunt, held: one tip, the animal running, then
            // the prompt. The tip changes on its own, so two frames far enough
            // apart catch two different ones.
            if scenario.stage == 1 && scenario.t > 1.0 {
                snap(&mut commands, &mut scenario, "tip_a");
                scenario.stage = 2;
            }
            if scenario.stage == 2 && scenario.t > 5.6 {
                snap(&mut commands, &mut scenario, "tip_b");
                scenario.stage = 3;
            }
            if scenario.stage == 3 && scenario.t > 6.2 {
                done(&mut exit, &scenario);
            }
        }
        "mp_walk" => {
            if scenario.stage == 1 && scenario.t > 1.8 {
                // A peer walking towards the hunter, held in place so two
                // frames can compare his stride.
                if let Ok(mut camera) = camera.single_mut() {
                    let forward = camera.forward().as_vec3();
                    let at = camera.translation + forward * 6.0;
                    let feet = Vec3::new(at.x, ground(at.x, at.z), at.z);
                    let peer = feet + Vec3::Y * 0.9;
                    let mut sent = feet;
                    sent.y = feet.y;
                    extras.net.feed(crate::game::net::HunterState {
                        position: sent,
                        weapon: 6,
                        raised: true,
                        speed: 4.5,
                        yaw: camera.rotation.to_euler(EulerRot::YXZ).0,
                        ..default()
                    });
                    camera.look_at(peer, Vec3::Y);
                }
                scenario.stage = 2;
            }
            if scenario.stage == 2 && scenario.t > 2.6 {
                snap(&mut commands, &mut scenario, "stride_a");
                scenario.stage = 3;
            }
            if scenario.stage == 3 && scenario.t > 2.9 {
                snap(&mut commands, &mut scenario, "stride_b");
                scenario.stage = 4;
            }
            if scenario.stage == 4 && scenario.t > 3.4 {
                done(&mut exit, &scenario);
            }
        }
        "mp_gun" => {
            if scenario.stage == 1 && scenario.t > 1.8 {
                // A peer with the shotgun up, photographed close enough to see
                // whether the grip is in his hand.
                if let Ok(mut camera) = camera.single_mut() {
                    let forward = camera.forward().as_vec3();
                    let right = camera.rotation * Vec3::X;
                    let at = camera.translation + forward * 3.0;
                    let feet = Vec3::new(at.x, ground(at.x, at.z), at.z);
                    scenario.hold = feet.x;
                    scenario.yaw = feet.z;
                    extras.net.feed(crate::game::net::HunterState {
                        position: feet,
                        weapon: 0,
                        raised: true,
                        // Facing the hunter, so the gun is in view.
                        yaw: camera.rotation.to_euler(EulerRot::YXZ).0 + std::f32::consts::PI,
                        ..default()
                    });
                    // He faces the hunter, so the gun hand is on the side the
                    // hunter reads as his own left; the view comes in from
                    // there, three-quarters on and a little above the fist.
                    let eye = feet + Vec3::Y * 0.95 - forward * 1.4 - right * 1.0;
                    camera.translation = Vec3::new(eye.x, ground(eye.x, eye.z) + 1.0, eye.z);
                    camera.look_at(feet + Vec3::Y * 0.8, Vec3::Y);
                }
                scenario.stage = 2;
            }
            if scenario.stage == 2 && scenario.t > 2.6 {
                if !session.remote_present {
                    fail(&scenario, "the fed peer never appeared");
                }
                snap(&mut commands, &mut scenario, "hand");
                scenario.stage = 3;
            }
            if scenario.stage == 3 && scenario.t > 3.2 {
                // Straight on, so the gun is seen against his body.
                let feet = Vec3::new(
                    scenario.hold,
                    ground(scenario.hold, scenario.yaw),
                    scenario.yaw,
                );
                if let Ok(mut camera) = camera.single_mut() {
                    let forward = camera.forward().as_vec3();
                    let flat = Vec3::new(forward.x, 0.0, forward.z).normalize_or_zero();
                    let eye = feet - flat * 2.0;
                    camera.translation = Vec3::new(eye.x, ground(eye.x, eye.z) + 0.75, eye.z);
                    camera.look_at(feet + Vec3::Y * 0.8, Vec3::Y);
                }
                scenario.stage = 4;
            }
            if scenario.stage == 4 && scenario.t > 3.8 {
                snap(&mut commands, &mut scenario, "front");
                scenario.stage = 5;
            }
            if scenario.stage == 5 && scenario.t > 4.2 {
                // The phone's revolver — the one gun whose near model carries
                // both fists — walking, to see the gun stay in the hand while
                // the arm carrying it holds still.
                let yaw = camera
                    .single()
                    .map(|camera| camera.rotation.to_euler(EulerRot::YXZ).0)
                    .unwrap_or(0.0)
                    + std::f32::consts::PI;
                extras.net.feed(crate::game::net::HunterState {
                    position: Vec3::new(
                        scenario.hold,
                        ground(scenario.hold, scenario.yaw),
                        scenario.yaw,
                    ),
                    weapon: 6,
                    raised: true,
                    speed: 4.5,
                    yaw,
                    ..default()
                });
                scenario.stage = 6;
            }
            if scenario.stage == 6 && scenario.t > 4.9 {
                snap(&mut commands, &mut scenario, "walking");
                scenario.stage = 7;
            }
            if scenario.stage == 7 && scenario.t > 5.3 {
                done(&mut exit, &scenario);
            }
        }
        "mp_body" => {
            if scenario.stage == 1 && scenario.t > 1.8 {
                // Stand a peer in front of the hunter, then kill him.
                if let Ok(camera) = camera.single() {
                    let forward = camera.forward().as_vec3();
                    let at = camera.translation + forward * 6.0;
                    let feet = Vec3::new(at.x, ground(at.x, at.z), at.z);
                    scenario.hold = feet.x;
                    scenario.yaw = feet.z;
                    extras.net.feed(crate::game::net::HunterState {
                        position: feet,
                        yaw: 0.0,
                        weapon: 6,
                        raised: true,
                        ..default()
                    });
                }
                scenario.stage = 2;
            }
            if scenario.stage == 2 && scenario.t > 2.8 {
                if !session.remote_present {
                    fail(&scenario, "the fed peer never appeared");
                }
                snap(&mut commands, &mut scenario, "live");
                // The peer falls where he stood, not at the camera.
                extras.net.feed(crate::game::net::HunterState {
                    position: Vec3::new(
                        scenario.hold,
                        ground(scenario.hold, scenario.yaw),
                        scenario.yaw,
                    ),
                    weapon: 6,
                    dead: true,
                    ..default()
                });
                scenario.stage = 3;
            }
            if scenario.stage == 3 && scenario.t > 3.6 {
                if session.remote_present {
                    fail(&scenario, "the dead peer is still standing");
                }
                if !session.remote_corpse {
                    fail(&scenario, "the dead peer left no body");
                }
                snap(&mut commands, &mut scenario, "body");
                scenario.stage = 4;
            }
            if scenario.stage == 4 && scenario.t > 4.4 {
                done(&mut exit, &scenario);
            }
        }
        "mp_host" => {
            // Stands still where the island spawns him with a gun raised, so a
            // joining hunter has something to look at.
            if scenario.stage == 1 && scenario.t > 2.0 {
                keys.press(KeyCode::KeyH);
                scenario.stage = 2;
            }
            if scenario.stage == 2 && scenario.t > 40.0 {
                done(&mut exit, &scenario);
            }
        }
        "mp_join" => {
            if scenario.stage == 1 && scenario.t > 1.8 {
                // Remember the shared spawn point; the host never moves off it.
                if let Ok(camera) = camera.single() {
                    scenario.hold = camera.translation.x;
                    scenario.yaw = camera.translation.z;
                }
                scenario.stage = 2;
            }
            if scenario.stage == 2 && scenario.t > 2.4 {
                // A three-quarter view of the spawn, so the held gun is not
                // hidden by the body.
                let at = Vec3::new(scenario.hold + 2.6, 0.0, scenario.yaw + 3.6);
                if let Ok(mut camera) = camera.single_mut() {
                    camera.translation = Vec3::new(
                        at.x,
                        ground(at.x, at.z) + 1.75,
                        at.z,
                    );
                    camera.look_at(Vec3::new(scenario.hold, ground(scenario.hold, scenario.yaw) + 0.9, scenario.yaw), Vec3::Y);
                }
                scenario.stage = 3;
            }
            if scenario.stage == 3 && scenario.t > 3.6 {
                if !session.remote_present {
                    fail(&scenario, "the other hunter never appeared");
                }
                snap(&mut commands, &mut scenario, "peer");
                // The other side of him, so the shoulder the gun hangs from is
                // not hidden by his back.
                let at = Vec3::new(scenario.hold - 2.6, 0.0, scenario.yaw - 3.6);
                if let Ok(mut camera) = camera.single_mut() {
                    camera.translation = Vec3::new(at.x, ground(at.x, at.z) + 1.75, at.z);
                    camera.look_at(
                        Vec3::new(
                            scenario.hold,
                            ground(scenario.hold, scenario.yaw) + 0.9,
                            scenario.yaw,
                        ),
                        Vec3::Y,
                    );
                }
                scenario.stage = 4;
            }
            if scenario.stage == 4 && scenario.t > 4.6 {
                snap(&mut commands, &mut scenario, "front");
                scenario.stage = 5;
            }
            if scenario.stage == 5 && scenario.t > 5.4 {
                done(&mut exit, &scenario);
            }
        }
        "cursor" => {
            if scenario.stage == 1 && scenario.t > 1.8 {
                let Ok((window, cursor)) = extras.cursors.single() else {
                    fail(&scenario, "no window to take the pointer from");
                };
                println!(
                    "SCENARIO cursor: focused={} grab={:?} visible={}",
                    window.focused, cursor.grab_mode, cursor.visible
                );
                if !window.focused {
                    fail(&scenario, "the game window never took focus");
                }
                if cursor.grab_mode != CursorGrabMode::Locked || cursor.visible {
                    fail(&scenario, "the hunt did not take the pointer");
                }
                if let Ok(camera) = camera.single() {
                    scenario.yaw = camera.rotation.to_euler(EulerRot::YXZ).0;
                }
                scenario.stage = 2;
            }
            if scenario.stage == 2 && scenario.t > 2.0 {
                // A bare mouse movement, with no button held: the pointer is
                // held by the hunt, so this is what turning the head is.
                motion.write(MouseMotion {
                    delta: Vec2::new(300.0, 0.0),
                });
                scenario.stage = 3;
            }
            if scenario.stage == 3 && scenario.t > 2.6 {
                let Ok(camera) = camera.single() else {
                    fail(&scenario, "no camera to turn");
                };
                let yaw = camera.rotation.to_euler(EulerRot::YXZ).0;
                let turned = (yaw - scenario.yaw).abs();
                println!("SCENARIO cursor: turned {:.2} rad without a button", turned);
                if turned < 0.2 {
                    fail(&scenario, "the mouse moved and the hunter did not turn");
                }
                // The pause overlay is what has to give the pointer back; set
                // it directly so the check does not depend on input order.
                extras.pause.active = true;
                scenario.stage = 4;
            }
            if scenario.stage == 4 && scenario.t > 3.2 {
                let Ok((_, cursor)) = extras.cursors.single() else {
                    fail(&scenario, "the window vanished");
                };
                println!(
                    "SCENARIO cursor: paused={} grab={:?} visible={}",
                    extras.pause.active, cursor.grab_mode, cursor.visible
                );
                if cursor.grab_mode != CursorGrabMode::None || !cursor.visible {
                    fail(&scenario, "the pause screen did not get the pointer back");
                }
                extras.pause.active = false;
                scenario.stage = 5;
            }
            if scenario.stage == 5 && scenario.t > 3.8 {
                let Ok((_, cursor)) = extras.cursors.single() else {
                    fail(&scenario, "the window vanished");
                };
                if cursor.grab_mode != CursorGrabMode::Locked || cursor.visible {
                    fail(&scenario, "the hunt did not take the pointer back");
                }
                done(&mut exit, &scenario);
            }
        }
        "blood" => {
            if scenario.stage == 1 && scenario.t > 1.2 {
                let Ok(mut camera) = camera.single_mut() else {
                    return;
                };
                let forward = camera.forward().as_vec3();
                let mut placed = false;
                for (mut animal, mut transform) in &mut animals {
                    if animal.dead.is_some()
                        || animal.species >= content::HUNTABLE
                        || content::is_flier(animal.species)
                    {
                        continue;
                    }
                    let point = camera.translation + forward * 9.0;
                    transform.translation = Vec3::new(point.x, ground(point.x, point.z), point.z);
                    animal.health = animal.max_health * 0.7;
                    animal.fright = 30.0;
                    animal.activity = Activity::Flee;
                    animal.state_age = 0.0;
                    // The wound is what the hunter's shot would have done; the
                    // trail, not the hit, is what this checks.
                    blood::wound(&mut animal);
                    placed = true;
                    break;
                }
                // Look down the trail rather than at the horizon: a drop lies
                // on the ground, and a hunter following it would be looking
                // at the ground too.
                let look = camera.translation + forward * 13.0;
                camera.look_at(Vec3::new(look.x, ground(look.x, look.z), look.z), Vec3::Y);
                if !placed {
                    fail(&scenario, "no animal to wound on this island");
                }
                scenario.stage = 2;
            }
            if scenario.stage == 2 && scenario.t > 2.9 {
                let marks = spots.iter().count();
                println!("SCENARIO blood: {marks} drops on the ground");
                // Point the camera at the nearest drop so the picture is of
                // the trail and not of whatever hill it fell behind.
                let nearest = spots
                    .iter()
                    .map(|(_, at)| at.translation())
                    .min_by(|a, b| {
                        let from = camera.single().map(|c| c.translation).unwrap_or(Vec3::ZERO);
                        a.distance(from).total_cmp(&b.distance(from))
                    });
                if let (Some(at), Ok(mut camera)) = (nearest, camera.single_mut()) {
                    camera.look_at(at, Vec3::Y);
                }
                if marks == 0 {
                    fail(&scenario, "the wounded animal left no trail");
                }
                snap(&mut commands, &mut scenario, "trail");
                scenario.stage = 3;
            }
            if scenario.stage == 3 && scenario.t > 3.3 {
                // A picture from above the trail, where a crest cannot hide
                // the drops from the eye-level shot.
                let nearest = spots.iter().map(|(_, at)| at.translation()).next();
                if let (Some(at), Ok(mut camera)) = (nearest, camera.single_mut()) {
                    camera.translation = at + Vec3::Y * 6.0;
                    camera.look_at(at, Vec3::Y);
                }
                snap(&mut commands, &mut scenario, "above");
                scenario.stage = 4;
            }
            if scenario.stage == 4 && scenario.t > 3.9 {
                // The fleeing animal should have put its feet down on the way.
                println!(
                    "SCENARIO blood: {} footfalls heard ({} in water)",
                    session.footfalls, session.splash_steps
                );
                if session.footfalls == 0 {
                    fail(&scenario, "the animals make no footsteps");
                }
                // The originals' `FOOTW` clips are splashes, played only when
                // the foot is in water. This hunt is on dry ground, so every
                // step must have landed on the dry family.
                if session.splash_steps > 0 {
                    fail(&scenario, "dry ground played a water footstep");
                }
                done(&mut exit, &scenario);
            }
        }
        "weather" => {
            if scenario.stage == 1 && scenario.t > 1.8 {
                extras.climate.force(Weather::Fog);
                println!("SCENARIO weather: fog, visibility {:.0} m", extras.climate.draw_range().1);
                scenario.stage = 2;
            }
            if scenario.stage == 2 && scenario.t > 2.6 {
                snap(&mut commands, &mut scenario, "fog");
                scenario.stage = 3;
            }
            if scenario.stage == 3 && scenario.t > 2.8 {
                // Swing the wind round before the storm: the fall's slant in
                // the picture should be the wind's direction, not the heading
                // the island happened to open with.
                session.wind_angle += 1.2;
                extras.climate.force(Weather::Storm);
                scenario.stage = 4;
            }
            if scenario.stage == 4 && scenario.t > 4.2 {
                println!(
                    "SCENARIO weather: wind {:.0} degrees at {:.1} m/s, gusting {:.2}, fall at {:.2} of a storm",
                    extras.climate.wind_heading().to_degrees(),
                    extras.climate.wind_speed(),
                    extras.climate.gust(),
                    extras.climate.rain()
                );
                snap(&mut commands, &mut scenario, "storm");
                scenario.stage = 5;
            }
            // A bolt is over in a fifth of a second and a still is read back a
            // frame or two late: hold the clock so the flash is in the picture.
            if scenario.stage == 5 && scenario.t > 4.5 {
                extras.clock.pause();
                extras.climate.strike();
                scenario.stage = 6;
            }
            if scenario.stage == 6 && scenario.t > 4.8 {
                snap(&mut commands, &mut scenario, "bolt");
                extras.clock.unpause();
                scenario.stage = 7;
            }
            if scenario.stage == 7 && scenario.t > 8.2 {
                // The flash at 4.5 s must have been answered: the bang waits
                // for the sound to cross the valley, so it arrives late.
                println!(
                    "SCENARIO weather: {} weathers rolled on a temperate island, {} thunderclaps",
                    extras.climate.weather.label(),
                    session.thunders
                );
                // Only a hunt that has a thunder recording owes a clap; the
                // beds are supplied files and the port ships none of them.
                let has_thunder = std::fs::read_dir("assets/audio/weather")
                    .map(|dir| {
                        dir.flatten().any(|entry| {
                            entry
                                .file_name()
                                .to_str()
                                .is_some_and(|name| name.starts_with("thunder"))
                        })
                    })
                    .unwrap_or(false);
                if has_thunder && session.thunders == 0 {
                    fail(&scenario, "lightning struck and nothing answered it");
                }
                done(&mut exit, &scenario);
            }
        }
        "blizzard" => {
            if scenario.stage == 1 && scenario.t > 2.4 {
                // The Ice Age landing can put the eye inside an evergreen;
                // lift it to open ground so the snow is what fills the picture.
                if let Ok(mut camera) = camera.single_mut() {
                    let at = camera.translation;
                    camera.translation = Vec3::new(at.x, ground(at.x, at.z) + 45.0, at.z);
                    camera.rotation *= Quat::from_rotation_x(-0.5);
                }
                println!(
                    "SCENARIO blizzard: an Ice Age hunt opened in {} (snow {:.2})",
                    extras.climate.weather.label(),
                    extras.climate.snow()
                );
                if !extras.climate.weather.glacial() || extras.climate.snow() <= 0.0 {
                    fail(&scenario, "the Ice Age hunt did not open in snow");
                }
                snap(&mut commands, &mut scenario, "snow");
                scenario.stage = 2;
            }
            if scenario.stage == 2 && scenario.t > 3.4 {
                extras.climate.force(Weather::Blizzard);
                scenario.stage = 3;
            }
            if scenario.stage == 3 && scenario.t > 4.4 {
                if let Ok(mut camera) = camera.single_mut() {
                    let at = camera.translation;
                    camera.translation = Vec3::new(at.x, ground(at.x, at.z) + 45.0, at.z);
                    camera.rotation *= Quat::from_rotation_x(-0.5);
                }
                println!(
                    "SCENARIO blizzard: {} at {:.0} m visibility, ground snow {:.2}",
                    extras.climate.weather.label(),
                    extras.climate.draw_range().1,
                    extras.climate.ground_snow()
                );
                snap(&mut commands, &mut scenario, "blizzard");
                scenario.stage = 4;
            }
            if scenario.stage == 4 && scenario.t > 5.1 {
                done(&mut exit, &scenario);
            }
        }
        "water" => {
            if scenario.stage == 1 && scenario.t > 1.6 {
                let Some(terrain) = terrain.as_ref() else {
                    fail(&scenario, "no terrain loaded")
                };
                // A shoreline: a wet cell with dry ground a few cells back on
                // both axes, so the camera can stand on the bank.
                let limit = terrain.limit();
                let mut shore = None;
                let mut z = -limit;
                'scan: while z < limit {
                    let mut x = -limit;
                    while x < limit {
                        if terrain.is_water(x, z)
                            && !terrain.is_water(x - 12.0, z)
                            && !terrain.is_water(x, z - 12.0)
                        {
                            shore = Some((x, z));
                            break 'scan;
                        }
                        x += 2.0;
                    }
                    z += 2.0;
                }
                let Some((x, z)) = shore else {
                    fail(&scenario, "no shoreline on this map")
                };
                // Step back off the water until the bank is underfoot, then
                // look along it: this is the view the water's edge is judged
                // from.
                let mut eye = Vec3::new(x, 0.0, z);
                for step in 1..12 {
                    let back = step as f32 * 2.0;
                    let at = Vec3::new(x - back, 0.0, z - back);
                    if !terrain.is_water(at.x, at.z) {
                        eye = at;
                    }
                }
                if let Ok(mut camera) = camera.single_mut() {
                    let y = ground(eye.x, eye.z) + 1.4;
                    camera.translation = Vec3::new(eye.x, y, eye.z);
                    camera.look_at(Vec3::new(x, ground(x, z) + 0.1, z), Vec3::Y);
                }
                scenario.stage = 2;
            }
            if scenario.stage == 2 && scenario.t > 2.4 {
                snap(&mut commands, &mut scenario, "shore");
                scenario.stage = 3;
            }
            if scenario.stage == 3 && scenario.t > 2.6 {
                // The same water under a downpour, so the splash rings can be
                // seen sitting on its surface: a ring placed at the height map's
                // reading there opens on the lake's floor, under the sheet.
                extras.climate.force(Weather::Storm);
                scenario.stage = 4;
            }
            if scenario.stage == 4 && scenario.t > 4.6 {
                snap(&mut commands, &mut scenario, "rain");
                scenario.stage = 5;
            }
            if scenario.stage == 5 && scenario.t > 5.1 {
                // The same water at night, where the glitter term is all that
                // lights it: the sun is below the horizon and only the moon and
                // the sky's own grey are left.
                extras.climate.force(Weather::Clear);
                extras.climate.hour = 0.6;
                extras.climate.rate = 0.0;
                scenario.stage = 6;
            }
            if scenario.stage == 6 && scenario.t > 7.0 {
                snap(&mut commands, &mut scenario, "night");
                scenario.stage = 7;
            }
            if scenario.stage == 7 && scenario.t > 7.5 {
                done(&mut exit, &scenario);
            }
        }
        "sky" => {
            // The cloud sheets on their own: a clear sky with cumulus, a second
            // frame two seconds later to show the deck moving, then a front.
            if scenario.stage == 1 && scenario.t > 2.2 {
                extras.climate.force(Weather::Clear);
                if let Ok(mut camera) = camera.single_mut() {
                    let (yaw, _, _) = camera.rotation.to_euler(EulerRot::YXZ);
                    camera.rotation = Quat::from_euler(EulerRot::YXZ, yaw, 0.42, 0.0);
                }
                snap(&mut commands, &mut scenario, "clear");
                scenario.stage = 2;
            }
            if scenario.stage == 2 && scenario.t > 4.2 {
                snap(&mut commands, &mut scenario, "drift");
                scenario.stage = 3;
            }
            if scenario.stage == 3 && scenario.t > 4.5 {
                extras.climate.force(Weather::Storm);
                scenario.stage = 4;
            }
            if scenario.stage == 4 && scenario.t > 5.6 {
                snap(&mut commands, &mut scenario, "storm");
                scenario.stage = 5;
            }
            if scenario.stage == 5 && scenario.t > 6.1 {
                done(&mut exit, &scenario);
            }
        }
        "flier" => {
            if scenario.stage == 1 && scenario.t > 1.2 {
                let Ok(mut camera) = camera.single_mut() else {
                    return;
                };
                let forward = camera.forward().as_vec3();
                let mut placed = false;
                for (mut animal, mut transform) in &mut animals {
                    if animal.dead.is_some() || !content::is_flier(animal.species) {
                        continue;
                    }
                    // Thirty metres overhead and forty out: the height the
                    // fliers actually work at, and high enough that the fall
                    // outlasts the stop that used to cut it short. The camera
                    // looks up at it, or the drop would be off the top of the
                    // frame.
                    let at = camera.translation + forward * 40.0 + Vec3::Y * 30.0;
                    camera.look_at(at, Vec3::Y);
                    transform.translation = at;
                    animal.health = 0.0;
                    animal.dead = Some(player::FLIER_FALL);
                    animal.rest = at;
                    animal.settled = false;
                    animal.fallen = 0.0;
                    placed = true;
                    break;
                }
                if !placed {
                    fail(&scenario, "no flier on this island");
                }
                scenario.stage = 2;
            }
            if scenario.stage == 2 && scenario.t > 2.8 {
                // 1.6 s into a fall from thirty metres: it has to still be in
                // the air, which is where the old stop took it away.
                if !animals
                    .iter()
                    .any(|(animal, _)| animal.dead.is_some() && content::is_flier(animal.species))
                {
                    fail(&scenario, "the flier was taken away in the air");
                }
                snap(&mut commands, &mut scenario, "falling");
                scenario.stage = 3;
            }
            if scenario.stage == 3 && scenario.t > 4.2 {
                // Thirty metres takes 2.5 s: it has landed by now, and a landed
                // flier leaves nothing behind.
                if animals
                    .iter()
                    .any(|(animal, _)| animal.dead.is_some() && content::is_flier(animal.species))
                {
                    fail(&scenario, "the flier never came down");
                }
                done(&mut exit, &scenario);
            }
        }
        _ => {}
    }
}

/// The revolver is the gun every weapon-column check in this session has used:
/// it is the one entry with no painted photo, so it catches a wrong picture and
/// a blank frame in the same run.
/// The first Ice Age island in the area list.
fn ice_age_area() -> usize {
    content::AREAS
        .iter()
        .position(|area| area.origin == "Carnivores: Ice Age")
        .unwrap_or(0)
}

fn pack_revolver(selection: &mut HuntSelection) {
    selection.weapons = [false; armoury::MAX_WEAPONS];
    selection.weapons[6] = true;
    selection.weapon = 6;
    selection.area = 0;
    selection.target = 0;
    selection.time = 1;
    selection.observer = false;
    selection.tranq = false;
}

fn snap(commands: &mut Commands, scenario: &mut Scenario, tag: &str) {
    let path = format!("target/scenario_{}_{}.png", scenario.name, tag);
    println!("SCENARIO {}: {path}", scenario.name);
    commands
        .spawn(Screenshot::primary_window())
        .observe(save_to_disk(path));
}

fn done(exit: &mut MessageWriter<AppExit>, scenario: &Scenario) {
    println!("SCENARIO {} OK", scenario.name);
    exit.write(AppExit::Success);
}

fn fail(scenario: &Scenario, message: &str) -> ! {
    eprintln!("SCENARIO {} FAIL: {message}", scenario.name);
    std::process::exit(1);
}
