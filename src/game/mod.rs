pub mod ambience;
pub mod animals;
pub mod atmosphere;
pub mod binocular;
pub mod calls;
pub mod climate;
pub mod dials;
pub mod dino;
pub mod hud;
pub mod minimap;
pub mod pause;
pub mod player;
pub mod rsc;
pub mod ship;
pub mod sky;
pub mod terrain;
pub mod terrain_material;
pub mod trophies;
pub mod trophy;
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
    pub ammo: u32,
    pub cooldown: f32,
    pub shots: u32,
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
    /// Seconds left on the hit-marker flash.
    pub hit_flash: f32,
}

/// Marks everything belonging to the currently loaded hunt so it can be removed
/// in one pass when the player leaves.
#[derive(Component)]
pub struct HuntWorld;

pub struct HuntPlugin;

/// Ends the hunt as soon as a charging carnivore has done its work.
fn hunt_failed(
    session: Res<HuntSession>,
    state: Res<State<Screen>>,
    mut next: ResMut<NextState<Screen>>,
) {
    if session.health <= 0.0 && *state.get() == Screen::Hunt {
        next.set(Screen::Failed);
    }
}

impl Plugin for HuntPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((
            bevy::pbr::MaterialPlugin::<terrain_material::TerrainMaterial>::default(),
            bevy::pbr::MaterialPlugin::<water::WaterMaterial>::default(),
            bevy::pbr::MaterialPlugin::<sky::SkyMaterial>::default(),
            bevy::pbr::MaterialPlugin::<sky::WeatherMaterial>::default(),
        ))
        .init_resource::<Pause>()
        .init_resource::<OptionsMenu>()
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
            .add_systems(Update, pause::escape)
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
            .add_systems(OnEnter(Screen::Hunt), sky::spawn)
            .add_systems(OnEnter(Screen::Hunt), sky::spawn_weather)
            .add_systems(OnExit(Screen::Hunt), world::teardown)
            // The menu backdrop is a real animal, so it lives on the same
            // behaviour and animation code as a hunt's wildlife.
            .add_systems(
                Update,
                (animals::roam_herds, animals::animate_dinos, animals::behave)
                    .run_if(in_state(Screen::MainMenu)),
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
                    water::animate,
                    hunt_failed,
                    animals::roam_herds,
                    animals::animate_dinos,
                    animals::behave,
                    ambience::update,
                    hud::update,
                    hud::readout,
                    dials::drift,
                    dials::toggle,
                    dials::update,
                )
                    .run_if(in_state(Screen::Hunt)),
            )
            // The transport collects a kill over several seconds: it reads the
            // bodies the hunt has already stepped, so it sits in its own set.
            .add_systems(
                Update,
                (
                    (ship::dispatch, ship::animate, trophy::present),
                    (minimap::toggle, minimap::watch, minimap::present, minimap::follow).chain(),
                )
                    .run_if(in_state(Screen::Hunt)),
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
                    .run_if(in_state(Screen::Hunt)),
            )
            // The sky's clock and weather, and the two shaders that draw them.
            .add_systems(
                Update,
                (
                    climate::advance,
                    climate::apply_light,
                    climate::apply_fog,
                    sky::update,
                    sky::update_weather,
                )
                    .run_if(in_state(Screen::Hunt)),
            );

        player::spawn_camera(app);
    }
}
