//! Credits, painted as a DinoHunt briefing sheet over the island painting.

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
                "ui/menu/main.png",
                Color::srgba(0.02, 0.02, 0.016, 0.74),
            ),
            (
                Node {
                    width: px(900),
                    flex_direction: FlexDirection::Column,
                    padding: UiRect::all(px(30)),
                    row_gap: px(10),
                    border: UiRect::all(px(1)),
                    border_radius: BorderRadius::all(px(3)),
                    ..default()
                },
                BackgroundColor(theme::PANEL),
                BorderColor::all(theme::LINE),
                children![
                    (
                        Node {
                            width: percent(100),
                            align_items: AlignItems::FlexEnd,
                            justify_content: JustifyContent::SpaceBetween,
                            ..default()
                        },
                        children![
                            (
                                Text::new("CREDITS"),
                                TextFont {
                                    font_size: FontSize::Px(32.0),
                                    ..default()
                                },
                                TextColor(theme::ACCENT),
                            ),
                            theme::kicker("DINOHUNT CORP.  ·  FIELD MANUAL"),
                        ],
                    ),
                    theme::divider(),
                    block(),
                    theme::divider(),
                    (
                        Node {
                            width: percent(100),
                            justify_content: JustifyContent::FlexEnd,
                            ..default()
                        },
                        children![(
                            theme::plate_button(&assets, "BACK", theme::TEXT, 16.0),
                            observe(|_: On<Activate>, mut next: ResMut<NextState<Screen>>| {
                                next.set(Screen::MainMenu);
                            }),
                        )],
                    ),
                ],
            ),
        ],
    ));
}

fn block() -> impl Bundle {
    (
        Node {
            flex_direction: FlexDirection::Column,
            row_gap: px(12),
            max_width: px(820),
            ..default()
        },
        children![
            theme::kicker("ABOUT THIS BUILD"),
            (
                Text::new(
                    "Open Carnivores is a from-scratch reimplementation of Carnivores (1998) \
                     and Carnivores 2 (1999) on the Bevy engine. The two games' islands, species \
                     and weapons are being merged into a single planet, with deeper animal \
                     behaviour, real ballistics and multiplayer planned on top."
                ),
                TextFont {
                    font_size: FontSize::Px(15.0),
                    ..default()
                },
                TextColor(theme::TEXT),
                Node {
                    max_width: px(800),
                    ..default()
                },
            ),
            theme::paragraph(
                "Area names, species stats and weapon descriptions in the menus are transcribed \
                 from the original games' documentation. Original models, textures and sounds are \
                 not part of this repository: they are imported from the player's own game files."
            ),
            theme::paragraph(
                "Carnivores and Carnivores 2 were created by Action Forms and published by \
                 WizardWorks. This is an unofficial fan project with no affiliation."
            ),
            theme::divider(),
            theme::kicker("CURRENT STATE"),
            theme::paragraph(
                "Menus, hunt configuration and a first-person hunt are playable. Every area's \
                 terrain, scenery and skybox are imported from the original games, and the \
                 animals use their original animated models."
            ),
        ],
    )
}
