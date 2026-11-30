mod content;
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

    let mut app = App::new();
    app.add_plugins(
        DefaultPlugins
            .set(AssetPlugin {
                file_path: asset_path,
                ..default()
            })
            .set(WindowPlugin {
                primary_window: Some(Window {
                    title: "Open Carnivores".into(),
                    ..default()
                }),
                ..default()
            }),
    )
    .insert_resource(ClearColor(ui::theme::BG))
    .init_state::<Screen>()
    .init_resource::<HuntSelection>()
    .add_plugins((settings::SettingsPlugin, ui::UiPlugin, game::HuntPlugin));

    app.run();
}
