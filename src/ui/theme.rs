//! Shared painted menu styling, reworked for widescreen screens.
//!
//! The palette is sampled from the original Carnivores menus — dark leather and
//! weathered stone, brass edging and tan lettering — but the layouts are new,
//! built for 16:9 and for the full merged roster instead of the 4:3 originals.

use bevy::audio::{AudioPlayer, PlaybackSettings};
use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::ui_widgets::Button;

use crate::game::OptionsMenu;
use crate::ui::options::OptionsOverlay;

pub const BG: Color = Color::srgb(0.055, 0.050, 0.040);
pub const PANEL: Color = Color::srgba(0.105, 0.095, 0.075, 0.94);
pub const LINE: Color = Color::srgb(0.40, 0.33, 0.21);
pub const ACCENT: Color = Color::srgb(0.85, 0.66, 0.36);
pub const ACCENT_HOVER: Color = Color::srgb(0.96, 0.79, 0.50);
pub const TEXT: Color = Color::srgb(0.91, 0.86, 0.74);
/// The hard shadow the originals cut under their carved lettering.
pub const SHADOW: Color = Color::srgba(0.10, 0.07, 0.04, 0.85);
pub const MUTED: Color = Color::srgb(0.63, 0.57, 0.46);

/// Marks the root of a screen so it can be torn down on state exit.
#[derive(Component)]
pub struct MenuRoot;

/// Full-screen container for a menu screen.
pub fn spacer() -> Node {
    Node {
        flex_grow: 1.0,
        ..default()
    }
}

pub fn divider() -> impl Bundle {
    (
        Node {
            width: percent(100),
            height: px(1),
            margin: UiRect::vertical(px(10)),
            ..default()
        },
        BackgroundColor(LINE),
    )
}

pub fn kicker(text: &str) -> impl Bundle {
    (
        Text::new(text),
        TextFont {
            font_size: FontSize::Px(11.0),
            ..default()
        },
        TextColor(ACCENT),
    )
}

pub fn paragraph(text: &str) -> impl Bundle {
    (
        Text::new(text),
        TextFont {
            font_size: FontSize::Px(15.0),
            ..default()
        },
        TextColor(MUTED),
        Node {
            max_width: px(780),
            ..default()
        },
    )
}

/// A full-window painted backdrop with a dark tint over it.
pub fn backdrop(assets: &AssetServer, path: &'static str, tint: Color) -> impl Bundle {
    (
        Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            height: percent(100),
            ..default()
        },
        ImageNode::new(assets.load(path)),
        children![(
            Node {
                position_type: PositionType::Absolute,
                width: percent(100),
                height: percent(100),
                ..default()
            },
            BackgroundColor(tint),
        )],
    )
}

/// A button painted with a pair of original menu-art images.
#[derive(Component)]
pub struct ArtButton {
    normal: Handle<Image>,
    hover: Handle<Image>,
}

pub fn art_button(
    assets: &AssetServer,
    normal: &'static str,
    hover: &'static str,
    node: Node,
) -> impl Bundle {
    let normal = assets.load(normal);
    let hover = assets.load(hover);
    (
        Button,
        Hovered::default(),
        ArtButton {
            normal: normal.clone(),
            hover,
        },
        ImageNode::new(normal),
        node,
    )
}

/// A wide footer button on the original carved plate, label drawn by us so any
/// action can use the art.
pub fn plate_button(
    assets: &AssetServer,
    label: &'static str,
    color: Color,
    size: f32,
) -> impl Bundle {
    (
        art_button(
            assets,
            "ui/buttons/plate.png",
            "ui/buttons/plate_on.png",
            Node {
                width: px(286),
                height: px(66),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                padding: UiRect::left(px(50)),
                ..default()
            },
        ),
        children![(
            Text::new(label),
            TextFont {
                font_size: FontSize::Px(size),
                ..default()
            },
            TextColor(color),
        )],
    )
}

/// Hovering a painted button swaps in its highlighted artwork.
pub fn hover_art(mut buttons: Query<(&Hovered, &ArtButton, &mut ImageNode)>) {
    for (hovered, art, mut image) in &mut buttons {
        let wanted = if hovered.get() { &art.hover } else { &art.normal };
        if image.image != *wanted {
            image.image = wanted.clone();
        }
    }
}

/// The original menu click sound, played on every painted selection.
pub fn play_click(commands: &mut Commands, assets: &AssetServer) {
    commands.spawn((
        AudioPlayer::new(assets.load("original/c1/SOUNDFX/MENUGO.WAV")),
        PlaybackSettings::DESPAWN,
    ));
}

/// Despawn everything a menu screen spawned, plus any open options overlay.
pub fn cleanup(
    mut commands: Commands,
    roots: Query<Entity, With<MenuRoot>>,
    overlays: Query<Entity, With<OptionsOverlay>>,
    mut options: ResMut<OptionsMenu>,
) {
    for entity in &roots {
        commands.entity(entity).despawn();
    }
    for entity in &overlays {
        commands.entity(entity).despawn();
    }
    options.open = false;
}
