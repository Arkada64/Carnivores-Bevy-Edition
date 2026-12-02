pub mod ambience;
pub mod animals;
pub mod armoury;
pub mod atmosphere;
pub mod audio;
pub mod weather_audio;
pub mod blood;
pub mod binocular;
pub mod calls;
pub mod climate;
pub mod controller;
pub mod cursor;
pub mod dials;
pub mod dino;
pub mod flash;
pub mod hud;
pub mod minimap;
pub mod mobile;
pub mod net;
pub mod progress;
pub mod packs;
pub mod pause;
pub mod player;
pub mod precip;
pub mod rsc;
pub mod ship;
pub mod sky;
pub mod supply;
pub mod terrain;
pub mod terrain_material;
pub mod trophies;
pub mod trophy;
pub mod upscaled;
pub mod viewmodel;
pub mod water;
pub mod weapon;
pub mod world;

use bevy::prelude::*;

use crate::states::Screen;

/// The pause overlay is separate from [`Screen`] so pausing never unloads a hunt.
#[derive(Resource, Default)]
pub struct Pause {
    pub active: bool,
}

/// Options is an overlay for the same reason: it can be opened from the main
/// menu or from a paused hunt, and closing it returns to whatever was underneath.
#[derive(Resource, Default)]
pub struct OptionsMenu {
    pub open: bool,
}

/// Health the hunter starts every hunt with.
pub const MAX_HEALTH: f32 = 100.0;

#[derive(Resource, Default)]
pub struct HuntSession {
    pub health: f32,
    /// Rounds left in each packed weapon, by armoury index: every weapon packed
    /// for the hunt keeps its own clip.
    pub ammo: [u32; armoury::MAX_WEAPONS],
    /// Rounds left in the loaded magazine, by armoury index: `ammo` is what is
    /// carried, this is what is in the gun until it is reloaded.
    pub loaded: [u32; armoury::MAX_WEAPONS],
    /// The weapon in hand, an armoury index.
    pub weapon: usize,
    /// A weapon the hunter asked for while the one in hand was still coming
    /// down; it rises once the holster animation is over.
    pub pending: Option<usize>,
    pub cooldown: f32,
    pub shots: u32,
    /// Dinosaur footfalls played this hunt, for the scenario runner.
    pub footfalls: u32,
    /// Of those, the ones taken in water. A dry hunt must leave this at zero.
    pub splash_steps: u32,
    /// Thunderclaps answered to lightning this hunt, for the scenario runner.
    pub thunders: u32,
    /// Smoke puffs put out at the muzzle this hunt, for the scenario runner.
    pub smoke_puffs: u32,
    /// Where a poacher's gun went off this frame, waiting for the flash to be
    /// laid there: his blast is in the world, not in the hunter's hands.
    pub poacher_blast: Option<Vec3>,
    /// Transport cues played this hunt, for the scenario runner: the pilot's
    /// "coordinates received", the magnet motor starting, and jet loops.
    pub ship_acknowledged: u32,
    pub ship_magnet: u32,
    pub ship_jets: u32,
    /// A networked hunter is standing in this world, for the scenario runner.
    pub remote_present: bool,
    /// The remote hunter's death body is lying in this world.
    pub remote_corpse: bool,
    /// Weapon phase: 0 holstered, 1 drawing, 2 ready, 3 lowering.
    pub weapon_state: u8,
    /// Seconds left on the current weapon animation.
    pub weapon_time: f32,
    /// Wind heading in radians, set when the hunt loads.
    pub wind_angle: f32,
    /// Wind strength, `Wind.speed` in the originals: the scent model scales
    /// every smell reading by it.
    pub wind_speed: f32,
    pub score: u32,
    pub kills: u32,
    pub herd: u32,
    /// Multiplier on the points each kill pays: the tranquilizer adds a quarter,
    /// camouflage and cover scent take their own percentages off, and Observer
    /// Mode pays nothing at all.
    pub score_factor: f32,
    /// Observer Mode: the hunter carries no weapon and kills nothing.
    pub observer: bool,
    /// The tranquilizer is loaded: a hit puts the animal down instead of
    /// sending it away as a trophy.
    pub tranq: bool,
    /// Ice Age's supply drop is packed and still to be called in.
    pub supply: bool,
    /// The drop has been called: `resupply.NFO` allows one per hunt.
    pub supply_used: bool,
    /// Seconds left on the hit-marker flash.
    pub hit_flash: f32,
    /// Where the hunter fell, which the death camera circles.
    pub death_at: Vec3,
    /// Where the animal that killed him stood.
    pub death_from: Vec3,
    /// Seconds since he fell.
    pub death_time: f32,
    /// The species that killed him, for the slab's line.
    pub killer_species: Option<usize>,
}

/// Marks everything belonging to the currently loaded hunt so it can be removed
/// in one pass when the player leaves.
#[derive(Component)]
pub struct HuntWorld;

/// The hunt's own step: behaviour, movement, weapons, the HUD. The animal
/// systems in it are also registered for the menu's backdrop, so a system that
/// has to read what they wrote orders itself after this set rather than after
/// a function that exists twice in the schedule.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct HuntStep;

pub struct HuntPlugin;


impl Plugin for HuntPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(packs::Packs::load());
        app.add_systems(Update, packs::poll);
        app.add_plugins((
            bevy::pbr::MaterialPlugin::<terrain_material::TerrainMaterial>::default(),
            bevy::pbr::MaterialPlugin::<water::WaterMaterial>::default(),
            bevy::pbr::MaterialPlugin::<sky::SkyMaterial>::default(),
            bevy::pbr::MaterialPlugin::<precip::FallMaterial>::default(),
        ))
        .add_plugins(net::plugin)
        .init_resource::<Pause>()
        .init_resource::<OptionsMenu>()
        .init_resource::<controller::Controller>()
        .init_resource::<HuntSession>()
        .init_resource::<animals::Herds>()
        .init_resource::<dials::Dials>()
        .init_resource::<binocular::Binoculars>()
        .init_resource::<calls::Calls>()
        .init_resource::<climate::Climate>()
        .init_resource::<ship::ShipQueue>()
        .init_resource::<minimap::MapImage>()
        .init_resource::<minimap::MapScreen>()
        .init_resource::<trophy::TrophyCard>()
        .insert_resource(trophies::TrophyRoom::load())
        .insert_resource(progress::Profile::load())
        .init_resource::<weapon::WeaponAudio>()
        .init_resource::<audio::StepVoices>()
        .init_resource::<weather_audio::WeatherAudio>()
        .init_resource::<blood::BloodArt>()
        .init_resource::<flash::MuzzleArt>()
            .add_systems(Update, controller::poll)
            .add_systems(
                Update,
                (
                    flash::spawn_on_shot
                        .after(HuntStep)
                        .run_if(in_state(Screen::Hunt)),
                    flash::spawn_world_blasts,
                ),
            )
            .add_systems(Update, pause::escape.after(controller::poll))
            .add_systems(Update, cursor::grab)
            .add_systems(
                OnEnter(Screen::Hunt),
                (
                    world::setup,
                    hud::spawn,
                    viewmodel::spawn,
                    dials::spawn,
                ),
            )
            .add_systems(OnEnter(Screen::Hunt), binocular::spawn)
            // The loading reel now waits for the hunter's space bar and roars
            // him onto the island, so the hunt must not hold him again.
            .add_systems(OnEnter(Screen::Hunt), sky::spawn)
            .add_systems(OnEnter(Screen::Hunt), precip::spawn)
            .add_systems(OnEnter(Screen::Hunt), weather_audio::spawn)
            .add_systems(OnEnter(Screen::Hunt), weather_audio::load_steps)
            .add_systems(OnExit(Screen::Hunt), world::teardown)
            // The menu backdrop is a real animal, so it lives on the same
            // behaviour and animation code as a hunt's wildlife.
            .add_systems(
                Update,
                (animals::roam_herds, animals::animate_dinos, animals::behave)
                    .run_if(in_state(Screen::MainMenu)),
            )
            // A shot's returns are their own small system: the hunt's main
            // tuple is already as long as Bevy takes.
            .add_systems(
                Update,
                (
                    player::echoes
                        .run_if(in_state(Screen::Hunt))
                        .after(controller::poll),
                    player::sync_near_projection.after(player::apply_fov),
                    player::hide_near_camera,
                ),
            )
            .add_systems(
                Update,
                (
                    pause::sync_overlay,
                    hud::crisp_ammo,
                    player::apply_fov,
                    player::look,
                    player::movement,
                    player::weapon,
                    player::footsteps,
                    viewmodel::animate,
                    audio::update_loops,
                    weather_audio::update,
                    animals::roam_herds,
                    animals::poacher_strikes,
                    animals::animate_dinos,
                    animals::behave,
                    ambience::update,
                    hud::update,
                    hud::readout,
                    dials::drift,
                    dials::toggle,
                    dials::update,
                )
                    .run_if(in_state(Screen::Hunt))
                    .after(controller::poll)
                    .in_set(HuntStep),
            )
            // Wounds and muzzle flashes belong to what just happened in the
            // hunt, so they step after the animals have moved.
            .add_systems(
                Update,
                (
                    blood::drip,
                    blood::fade,
                    flash::burn,
                    flash::burn_light,
                    flash::burn_world,
                    flash::drift,
                )
                    .run_if(in_state(Screen::Hunt))
                    .after(HuntStep),
            )
            // The death is not an end: the camera turns over the kill while the
            // animal feeds, and the slab is the only way out.
            .add_systems(
                PostUpdate,
                (
                    player::death_camera,
                    player::death_body,
                    player::death_body_anim,
                    hud::death_box,
                )
                    .run_if(in_state(Screen::Hunt)),
            )
            // The transport collects a kill over several seconds: it reads the
            // bodies the hunt has already stepped, so it sits in its own set.
            .add_systems(
                Update,
                (
                    (ship::dispatch, ship::animate, trophy::present),
                    (
                        minimap::toggle,
                        minimap::watch,
                        minimap::present,
                        minimap::follow,
                        minimap::radar,
                        supply::call,
                        supply::pickup,
                    )
                        .chain(),
                )
                    .run_if(in_state(Screen::Hunt))
                    .after(controller::poll),
            )
            // The binoculars and the calls each keep their own state, so they
            // run as their own set rather than in the tuple above.
            .add_systems(
                Update,
                (
                    binocular::toggle,
                    binocular::zoom,
                    binocular::update,
                    binocular::scan,
                    calls::prepare,
                    calls::change,
                    calls::make,
                    calls::tick,
                )
                    .run_if(in_state(Screen::Hunt))
                    .after(controller::poll),
            )
            // The sky's clock and weather, and the two shaders that draw them.
            .add_systems(
                Update,
                (
                    climate::advance,
                    climate::apply_light,
                    precip::update,
                )
                    .run_if(in_state(Screen::Hunt)),
            )
            // The dome is hung on every 3D view — a hunt, the menu backdrop, the
            // lodge — so the sky, the haze and the sea are kept in step with the
            // clock wherever the hunter is.
            .add_systems(
                Update,
                (
                    sky::update,
                    climate::apply_fog,
                    atmosphere::tint_ground,
                    water::animate,
                ),
            );

        player::spawn_camera(app);
    }
}
