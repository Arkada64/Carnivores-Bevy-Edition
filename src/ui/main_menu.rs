//! Widescreen main menu over a live hunt scene.
//!
//! Behind the menu stands a random original area (see `menu_scene`) with a
//! dinosaur idling close on the right, so the game opens in its own world. The
//! five entries are the original `MENUM.TGA` button plates, hover art included,
//! stacked in a worn stone-and-leather column on the left under the title.

use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::text::LetterSpacing;
use bevy::ui::widget::TextShadow;
use bevy::ui_widgets::{Activate, Button, observe};

use crate::states::Screen;
use crate::ui::theme;

pub fn spawn(mut commands: Commands, assets: Res<AssetServer>) {
    commands.spawn((
        theme::MenuRoot,
        Node {
            width: percent(100),
            height: percent(100),
            ..default()
        },
        children![(
            Node {
                position_type: PositionType::Absolute,
                left: px(0),
                top: px(0),
                width: px(400),
                height: percent(100),
                flex_direction: FlexDirection::Column,
                padding: UiRect::axes(px(32), px(30)),
                row_gap: px(10),
                border: UiRect::right(px(1)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.055, 0.048, 0.036, 0.94)),
            BorderColor::all(theme::LINE),
            children![
                title(),
                theme::divider(),
                art_entry(&assets, "hunt", MenuAction::Hunt),
                art_entry(&assets, "options", MenuAction::Options),
                art_entry(&assets, "trophy", MenuAction::Trophy),
                packs_entry(&assets),
                art_entry(&assets, "credits", MenuAction::Credits),
                art_entry(&assets, "quit", MenuAction::Quit),
                theme::spacer(),
            ],
        )],
    ));

    // The menu track is started by `ui::music`, which covers this screen and
    // the hunt setup screen from one place.
}

/// The port's title, lettered the way the originals carved theirs into their
/// plates: spaced capitals in a warm bone serif, each with a hard dark shadow
/// under it, the qualifier set small above the wordmark.
fn title() -> impl Bundle {
    (
        Node {
            flex_direction: FlexDirection::Column,
            row_gap: px(2),
            margin: UiRect::bottom(px(4)),
            ..default()
        },
        children![
            (
                Text::new("BEVY EDITION"),
                TextFont {
                    font: FontSource::serif(),
                    font_size: FontSize::Px(15.0),
                    ..default()
                },
                TextColor(theme::ACCENT),
                LetterSpacing::Px(8.0),
                TextShadow {
                    offset: Vec2::new(1.0, 1.5),
                    color: theme::SHADOW,
                },
                Node {
                    margin: UiRect::left(px(2)),
                    ..default()
                },
            ),
            (
                Text::new("CARNIVORES"),
                TextFont {
                    font: FontSource::serif(),
                    font_size: FontSize::Px(44.0),
                    weight: FontWeight::BOLD,
                    ..default()
                },
                TextColor(theme::TEXT),
                LetterSpacing::Px(0.5),
                TextShadow {
                    offset: Vec2::new(2.5, 3.5),
                    color: theme::SHADOW,
                },
            ),
        ],
    )
}

/// The data packs screen has no plate of its own in the original art, so its
/// plate is baked the way the others were: the same blank stone plate with
/// "DATA PACKS" carved into it in the rose-tan lettering and hard shadow the
/// originals used.
fn packs_entry(assets: &AssetServer) -> impl Bundle {
    (
        theme::art_button(
            assets,
            "ui/buttons/packs.png",
            "ui/buttons/packs_on.png",
            Node {
                width: percent(100),
                aspect_ratio: Some(286.0 / 66.0),
                ..default()
            },
        ),
        observe(|_: On<Activate>, mut next: ResMut<NextState<Screen>>| {
            next.set(Screen::Packs);
        }),
    )
}

#[derive(Clone, Copy)]
enum MenuAction {
    Hunt,
    Options,
    Trophy,
    Credits,
    Quit,
}

#[derive(Component)]
pub struct ArtEntry {
    normal: Handle<Image>,
    hover: Handle<Image>,
}

fn art_entry(assets: &AssetServer, name: &str, action: MenuAction) -> impl Bundle {
    let normal = assets.load(format!("ui/buttons/{name}.png"));
    let hover = assets.load(format!("ui/buttons/{name}_on.png"));
    (
        Button,
        Hovered::default(),
        ArtEntry {
            normal: normal.clone(),
            hover,
        },
        ImageNode::new(normal),
        Node {
            width: percent(100),
            aspect_ratio: Some(286.0 / 66.0),
            ..default()
        },
        observe(
            move |_: On<Activate>,
                  mut next: ResMut<NextState<Screen>>,
                  mut options: ResMut<crate::game::OptionsMenu>,
                  mut exit: MessageWriter<AppExit>| {
                match action {
                    MenuAction::Hunt => next.set(Screen::HuntSetup),
                    MenuAction::Options => options.open = true,
                    MenuAction::Trophy => next.set(Screen::Trophy),
                    MenuAction::Credits => next.set(Screen::Credits),
                    MenuAction::Quit => {
                        exit.write(AppExit::Success);
                    }
                }
            },
        ),
    )
}

/// Hovering a plate swaps in the original highlighted artwork.
pub fn hover_entries(mut entries: Query<(&Hovered, &ArtEntry, &mut ImageNode)>) {
    for (hovered, entry, mut image) in &mut entries {
        let wanted = if hovered.get() {
            &entry.hover
        } else {
            &entry.normal
        };
        if image.image != *wanted {
            image.image = wanted.clone();
        }
    }
}
