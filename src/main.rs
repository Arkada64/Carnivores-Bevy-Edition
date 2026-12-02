mod content;
#[cfg(debug_assertions)]
mod dev;
mod game;
mod settings;
mod states;
mod ui;

use bevy::asset::AssetPlugin;
use bevy::prelude::*;
use bevy::window::WindowPlugin;

use states::{HuntSelection, Screen};

fn main() {
    // Run from target/debug too (not just `cargo run`): prefer the project's
    // source assets so shaders load, and fall back to a deployed assets folder.
    let source_assets = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets");
    let asset_path = if source_assets.is_dir() {
        source_assets.to_string_lossy().into_owned()
    } else {
        "assets".to_string()
    };

    #[allow(unused_mut)]
    let mut defaults = DefaultPlugins
        .set(AssetPlugin {
            file_path: asset_path.clone(),
            ..default()
        })
        .set(WindowPlugin {
            primary_window: Some(Window {
                title: "Carnivores: Bevy Edition".into(),
                ..default()
            }),
            ..default()
        });
    // Scenarios are played over and over while a change is being checked, and a
    // theme under every one of them is grating. They play silent: the sounds
    // are still loaded, because a handle for one is taken as an island loads,
    // but `GlobalVolume` is zero for every voice as it starts. The master is
    // zeroed below too, for the loops that outlive their start.
    #[cfg(debug_assertions)]
    if dev::requested().is_some() {
        defaults = defaults.set(bevy::audio::AudioPlugin {
            global_volume: bevy::audio::GlobalVolume::new(bevy::audio::Volume::Linear(0.0)),
            ..default()
        });
    }

    // The upscaled sheets ship beside the assets, switched on from the options
    // screen; `CARNY_UPSCALED` can still point at another tree for a comparison.
    game::upscaled::set_root(std::path::Path::new(&asset_path).join("upscaled"));

    let mut app = App::new();
    app.add_plugins(defaults)
    .insert_resource(ClearColor(ui::theme::BG))
    // `CARNY_MODELS` opens the dev model turntable straight away; everything
    // else starts at the main menu.
    .insert_state(if std::env::var_os("CARNY_MODELS").is_some() {
        Screen::Models
    } else {
        Screen::MainMenu
    })
    .init_resource::<HuntSelection>()
    .add_plugins((settings::SettingsPlugin, ui::UiPlugin, game::HuntPlugin));

    // Development scenarios: `CARNY_SCENARIO=<name>` plays one out from code,
    // saves a picture and quits. Debug builds only.
    #[cfg(debug_assertions)]
    if let Some(name) = dev::requested() {
        app.insert_resource(settings::Settings {
            master_volume: 0.0,
            ..default()
        });
        app.insert_resource(dev::Scenario::new(name));
        app.add_systems(
            Update,
            dev::drive.before(crate::game::player::weapon),
        );
    }

    app.run();
}
