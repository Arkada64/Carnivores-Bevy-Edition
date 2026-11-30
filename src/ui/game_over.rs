//! End-of-hunt casualty report, painted over the island the hunter was lost on.

use bevy::prelude::*;
use bevy::ui_widgets::{Activate, observe};

use crate::game::HuntSession;
use crate::states::Screen;
use crate::ui::theme;

pub fn spawn(mut commands: Commands, session: Res<HuntSession>, assets: Res<AssetServer>) {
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
                "ui/menu/hunt.png",
                Color::srgba(0.20, 0.03, 0.02, 0.74),
            ),
            (
                Node {
                    width: px(800),
                    flex_direction: FlexDirection::Column,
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
                        Text::new("HUNT FAILED"),
                        TextFont {
                            font_size: FontSize::Px(46.0),
                            ..default()
                        },
                        TextColor(Color::srgb(0.86, 0.35, 0.25)),
                    ),
                    theme::kicker("DINOHUNT CORPORATION  //  CASUALTY REPORT"),
                    theme::divider(),
                    theme::paragraph(
                        "The hunter did not return from the island. The Corporation has \
                         recovered the licence tag and closed the contract."
                    ),
                    (
                        Text::new(format!(
                            "Score: {:04}    Trophies: {} of {}",
                            session.score, session.kills, session.herd
                        )),
                        TextFont {
                            font_size: FontSize::Px(17.0),
                            ..default()
                        },
                        TextColor(theme::TEXT),
                    ),
                    theme::divider(),
                    (
                        Node {
                            width: percent(100),
                            justify_content: JustifyContent::FlexEnd,
                            ..default()
                        },
                        children![(
                            theme::plate_button(&assets, "RETURN TO BASE", theme::ACCENT_HOVER, 16.0),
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
