use bevy::prelude::*;
use bevy::ui_widgets::{Activate, observe};

use crate::game::controller::Controller;
use crate::game::{HuntWorld, OptionsMenu, Pause};
use crate::states::{HuntSelection, Screen};
use crate::ui::theme;

#[derive(Component)]
pub struct PauseOverlay;

/// Escape drives both overlays so a single press can never do two things at once.
/// Start does the same on a pad, and closes the pause screen it opened, so a
/// controller is never stuck behind an overlay it cannot click.
pub fn escape(
    keys: Res<ButtonInput<KeyCode>>,
    controller: Res<Controller>,
    screen: Res<State<Screen>>,
    mut pause: ResMut<Pause>,
    mut options: ResMut<OptionsMenu>,
) {
    if !keys.just_pressed(KeyCode::Escape) && !controller.pause {
        return;
    }
    if options.open {
        options.open = false;
        return;
    }
    if *screen.get() == Screen::Hunt {
        pause.active = !pause.active;
    }
}

pub fn sync_overlay(
    mut commands: Commands,
    pause: Res<Pause>,
    options: Res<OptionsMenu>,
    selection: Res<HuntSelection>,
    overlays: Query<Entity, With<PauseOverlay>>,
    assets: Res<AssetServer>,
) {
    let visible = pause.active && !options.open;
    if visible && overlays.is_empty() {
        commands.spawn(overlay(&selection, &assets));
    } else if !visible {
        for entity in &overlays {
            commands.entity(entity).despawn();
        }
    }
}

fn overlay(selection: &HuntSelection, assets: &AssetServer) -> impl Bundle {
    (
        PauseOverlay,
        HuntWorld,
        Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            height: percent(100),
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            ..default()
        },
        BackgroundColor(Color::srgba(0.01, 0.015, 0.01, 0.78)),
        children![panel(selection, assets)],
    )
}

fn panel(selection: &HuntSelection, assets: &AssetServer) -> impl Bundle {
    (
        Node {
            width: px(460),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            padding: UiRect::all(px(30)),
            row_gap: px(12),
            border: UiRect::all(px(1)),
            border_radius: BorderRadius::all(px(3)),
            ..default()
        },
        BackgroundColor(theme::PANEL),
        BorderColor::all(theme::LINE),
        children![
            (
                Text::new("HUNT PAUSED"),
                TextFont {
                    font_size: FontSize::Px(32.0),
                    ..default()
                },
                TextColor(theme::ACCENT),
            ),
            (
                Text::new(format!(
                    "{}  //  {}",
                    selection.area().name,
                    selection.target().name
                )),
                TextFont {
                    font_size: FontSize::Px(12.0),
                    ..default()
                },
                TextColor(theme::MUTED),
            ),
            theme::divider(),
            (
                theme::plate_button(assets, "RESUME", theme::ACCENT_HOVER, 17.0),
                observe(|_: On<Activate>, mut pause: ResMut<Pause>| {
                    pause.active = false;
                }),
            ),
            (
                theme::plate_button(assets, "OPTIONS", theme::TEXT, 16.0),
                observe(|_: On<Activate>, mut options: ResMut<OptionsMenu>| {
                    options.open = true;
                }),
            ),
            (
                theme::plate_button(assets, "ABANDON HUNT", theme::TEXT, 16.0),
                observe(
                    |_: On<Activate>,
                     mut next: ResMut<NextState<Screen>>,
                     mut pause: ResMut<Pause>| {
                        pause.active = false;
                        next.set(Screen::MainMenu);
                    },
                ),
            ),
        ],
    )
}
