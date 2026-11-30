//! Widescreen main menu over a live hunt scene.
//!
//! Behind the menu stands a random original area (see `menu_scene`) with a
//! dinosaur idling close on the right, so the game opens in its own world. The
//! five entries are the original `MENUM.TGA` button plates, hover art included,
//! stacked in a worn stone-and-leather column on the left.

use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::ui_widgets::{Activate, Button, observe};

use crate::states::Screen;
use crate::ui::menu_scene::MenuBackdrop;
use crate::ui::theme;

pub fn spawn(
    mut commands: Commands,
    assets: Res<AssetServer>,
    backdrop: Option<Res<MenuBackdrop>>,
) {
    let place = match backdrop.as_deref() {
        Some(backdrop) => format!(
            "{}  ·  {}",
            backdrop.area.to_uppercase(),
            backdrop.origin.to_uppercase()
        ),
        None => "FMM UV-32".to_string(),
    };

    commands.spawn((
        theme::MenuRoot,
        Node {
            width: percent(100),
            height: percent(100),
            ..default()
        },
        children![
            (
                Node {
                    position_type: PositionType::Absolute,
                    left: px(0),
                    top: px(0),
                    width: px(400),
                    height: percent(100),
                    flex_direction: FlexDirection::Column,
                    padding: UiRect::axes(px(32), px(30)),
                    row_gap: px(8),
                    border: UiRect::right(px(1)),
                    ..default()
                },
                BackgroundColor(Color::srgba(0.055, 0.048, 0.036, 0.94)),
                BorderColor::all(theme::LINE),
                children![
                    theme::kicker("DINOHUNT CORP.  ·  FMM UV-32"),
                    (
                        Text::new("CARNIVORES"),
                        TextFont {
                            font_size: FontSize::Px(43.0),
                            ..default()
                        },
                        TextColor(theme::ACCENT),
                    ),
                    (
                        Text::new("ULTIMATE"),
                        TextFont {
                            font_size: FontSize::Px(16.0),
                            ..default()
                        },
                        TextColor(theme::MUTED),
                    ),
                    theme::divider(),
                    art_entry(&assets, "hunt", MenuAction::Hunt),
                    art_entry(&assets, "options", MenuAction::Options),
                    art_entry(&assets, "trophy", MenuAction::Trophy),
                    art_entry(&assets, "credits", MenuAction::Credits),
                    art_entry(&assets, "quit", MenuAction::Quit),
                    theme::spacer(),
                    (
                        Text::new(
                            "A fan reimplementation of Carnivores and Carnivores 2.\n\
                             Original games by Action Forms and WizardWorks."
                        ),
                        TextFont {
                            font_size: FontSize::Px(10.5),
                            ..default()
                        },
                        TextColor(theme::MUTED),
                    ),
                ],
            ),
            (
                Node {
                    position_type: PositionType::Absolute,
                    right: px(22),
                    bottom: px(16),
                    ..default()
                },
                children![(
                    Text::new(format!("{place}  ·  BUILD 0.1")),
                    TextFont {
                        font_size: FontSize::Px(10.5),
                        ..default()
                    },
                    TextColor(Color::srgba(0.91, 0.86, 0.74, 0.7)),
                )],
            ),
        ],
    ));

    // The menu track is started by `ui::music`, which covers this screen and
    // the hunt setup screen from one place.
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
