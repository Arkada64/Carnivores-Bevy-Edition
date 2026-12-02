pub mod credits;
pub mod game_over;
pub mod hunt_setup;
pub mod loading;
pub mod main_menu;
pub mod menu_scene;
pub mod models;
pub mod music;
pub mod options;
pub mod packs;
pub mod theme;
pub mod trophy;

use bevy::prelude::*;

use crate::states::Screen;

pub struct UiPlugin;

impl Plugin for UiPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<hunt_setup::Focus>();
        app.init_resource::<hunt_setup::Hover>();
        app.init_resource::<crate::game::progress::Konami>();
        app.init_resource::<packs::PackFocus>();
        app.init_resource::<models::Viewer>();
        app.init_resource::<models::Saved>();
        app.add_systems(Update, crate::game::progress::konami);
        app.add_systems(
            Update,
            (
                main_menu::hover_entries,
                theme::hover_art,
                menu_scene::animate.run_if(in_state(Screen::MainMenu)),
                hunt_setup::track_hover.run_if(in_state(Screen::HuntSetup)),
                hunt_setup::paint_choices.run_if(in_state(Screen::HuntSetup)),
                hunt_setup::paint_toggles.run_if(in_state(Screen::HuntSetup)),
                hunt_setup::paint_buttons.run_if(in_state(Screen::HuntSetup)),
                hunt_setup::scroll.run_if(in_state(Screen::HuntSetup)),
                options::sync_overlay,
            ),
        )
            // The scene chooses the area, so it runs before the menu labels it.
            .add_systems(
                OnEnter(Screen::MainMenu),
                (menu_scene::setup, main_menu::spawn).chain(),
            )
            .add_systems(OnEnter(Screen::HuntSetup), hunt_setup::spawn)
            // Carnivores: Ice Age's menu track plays over both menu screens.
            .add_systems(Update, music::follow)
            .add_systems(OnEnter(Screen::MainMenu), music::start)
            .add_systems(OnExit(Screen::MainMenu), music::stop)
            .add_systems(OnEnter(Screen::HuntSetup), music::start)
            .add_systems(OnExit(Screen::HuntSetup), music::stop)
            // The trophy room is an ordinary hunt world without a hunt: the
            // hunt's own look and walk systems drive it.
            .add_systems(OnEnter(Screen::Trophy), trophy::setup)
            .add_systems(
                Update,
                (trophy::select, trophy::paint, trophy::keys)
                    .chain()
                    .run_if(in_state(Screen::Trophy)),
            )
            .add_systems(
                Update,
                (crate::game::player::look, crate::game::player::movement)
                    .run_if(in_state(Screen::Trophy)),
            )
            .add_systems(
                OnExit(Screen::Trophy),
                (crate::game::world::teardown, trophy::save, theme::cleanup),
            )
            .add_systems(OnEnter(Screen::Credits), credits::spawn)
            .add_systems(OnEnter(Screen::Failed), game_over::spawn)
            .add_systems(
                Update,
                hunt_setup::refresh.run_if(in_state(Screen::HuntSetup)),
            )
            .add_systems(Update, options::refresh)
            // The backdrop is an ordinary world, so the hunt teardown applies.
            .add_systems(
                OnExit(Screen::MainMenu),
                (crate::game::world::teardown, theme::cleanup),
            )
            .add_systems(OnExit(Screen::HuntSetup), theme::cleanup)
            .add_systems(OnExit(Screen::Credits), theme::cleanup)
            .add_systems(OnExit(Screen::Failed), theme::cleanup)
            // The dev turntable: only reachable through `CARNY_MODELS`.
            .add_systems(OnEnter(Screen::Models), models::setup)
            .add_systems(
                Update,
                (models::present, models::animate, models::keys)
                    .chain()
                    .run_if(in_state(Screen::Models)),
            )
            .add_systems(OnExit(Screen::Models), models::teardown)
            .add_systems(OnEnter(Screen::Packs), packs::spawn)
            .add_systems(
                Update,
                (
                    packs::paint_rows,
                    packs::show_detail,
                    packs::scroll,
                    packs::refresh,
                )
                    .run_if(in_state(Screen::Packs)),
            )
            // The reel before a hunt: black, the animal run, and the hints.
            .add_systems(OnEnter(Screen::Loading), loading::setup)
            .add_systems(Update, loading::animate.run_if(in_state(Screen::Loading)))
            .add_systems(OnExit(Screen::Loading), loading::teardown)
            // The data packs screen keeps the menu track playing.
            .add_systems(OnEnter(Screen::Packs), music::start)
            .add_systems(OnExit(Screen::Packs), music::stop)
            .add_systems(OnExit(Screen::Packs), theme::cleanup);
    }
}
