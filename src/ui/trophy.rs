//! The trophy room, painted as a DinoHunt lodge interior.
//!
//! The record system is not ported yet, so the room currently opens on its
//! painted backdrop with an empty ledger and a note on the rebuild.

use bevy::prelude::*;
use bevy::ui_widgets::{Activate, observe};

use crate::states::Screen;
use crate::ui::theme;

pub fn spawn(mut commands: Commands, assets: Res<AssetServer>) {
    commands.spawn((
        theme::MenuRoot,
        Node {
            width: percent(100),
            height: percent(100),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..default()
        },
        BackgroundColor(theme::BG),
        children![
            theme::backdrop(
                &assets,
                "ui/menu/trophy.png",
                Color::srgba(0.03, 0.025, 0.02, 0.55),
            ),
            (
                Node {
                    width: px(720),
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
                        Text::new("TROPHY ROOM"),
                        TextFont {
                            font_size: FontSize::Px(34.0),
                            ..default()
                        },
                        TextColor(theme::ACCENT),
                    ),
                    theme::kicker("DINOHUNT CORP.  ·  RECORD OF THE HUNT"),
                    theme::divider(),
                    (
                        Node {
                            width: percent(100),
                            justify_content: JustifyContent::SpaceEvenly,
                            ..default()
                        },
                        children![
                            ledger("TROPHIES", "0"),
                            ledger("SPECIES", "0 / 11"),
                            ledger("BEST SCORE", "0"),
                        ],
                    ),
                    theme::divider(),
                    (
                        Text::new(
                            "The trophy room is being rebuilt. Once scoring and the record book \
                             are ported, every animal taken on FMM UV-32 will be catalogued here, \
                             with species, weapon and shot recorded."
                        ),
                        TextFont {
                            font_size: FontSize::Px(14.0),
                            ..default()
                        },
                        TextColor(theme::MUTED),
                        Node {
                            max_width: px(600),
                            ..default()
                        },
                    ),
                    (
                        theme::plate_button(&assets, "BACK", theme::TEXT, 16.0),
                        observe(|_: On<Activate>, mut next: ResMut<NextState<Screen>>| {
                            next.set(Screen::MainMenu);
                        }),
                    ),
                ],
            ),
        ],
    ));
}

fn ledger(label: &'static str, value: &'static str) -> impl Bundle {
    (
        Node {
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            row_gap: px(4),
            min_width: px(150),
            ..default()
        },
        children![
            (
                Text::new(label),
                TextFont {
                    font_size: FontSize::Px(10.0),
                    ..default()
                },
                TextColor(theme::MUTED),
            ),
            (
                Text::new(value),
                TextFont {
                    font_size: FontSize::Px(28.0),
                    ..default()
                },
                TextColor(theme::ACCENT),
            ),
        ],
    )
}
