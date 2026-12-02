//! Options, painted as a DinoHunt field terminal: a stone panel over the frozen
//! screen, with the original menu arrow buttons for the value controls.

use bevy::prelude::*;
use bevy::ui_widgets::{Activate, observe};

use crate::game::OptionsMenu;
use crate::settings::Settings;
use crate::ui::theme;

#[derive(Component)]
pub struct OptionsOverlay;

#[derive(Component, Clone, Copy)]
pub enum SettingLabel {
    Volume,
    Music,
    Sensitivity,
    Fov,
    Textures,
}

pub fn sync_overlay(
    mut commands: Commands,
    options: Res<OptionsMenu>,
    overlays: Query<Entity, With<OptionsOverlay>>,
    assets: Res<AssetServer>,
) {
    if options.open {
        if overlays.is_empty() {
            commands.spawn(overlay(&assets));
        }
    } else {
        for entity in &overlays {
            commands.entity(entity).despawn();
        }
    }
}

fn overlay(assets: &AssetServer) -> impl Bundle {
    (
        OptionsOverlay,
        Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            height: percent(100),
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            ..default()
        },
        BackgroundColor(Color::srgba(0.01, 0.015, 0.01, 0.78)),
        children![panel(assets)],
    )
}

fn panel(assets: &AssetServer) -> impl Bundle {
    (
        Node {
            width: px(840),
            flex_direction: FlexDirection::Column,
            padding: UiRect::all(px(28)),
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
                        Text::new("OPTIONS"),
                        TextFont {
                            font_size: FontSize::Px(32.0),
                            ..default()
                        },
                        TextColor(theme::ACCENT),
                    ),
                    theme::kicker("DINOHUNT CORP.  ·  FIELD TERMINAL"),
                ],
            ),
            theme::divider(),
            volume_row(assets),
            music_row(assets),
            sensitivity_row(assets),
            fov_row(assets),
            textures_row(assets),
            theme::divider(),
            (
                Node {
                    width: percent(100),
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::SpaceBetween,
                    column_gap: px(16),
                    ..default()
                },
                children![
                    (
                        Text::new(
                            "Changes apply immediately and last for this session; textures load with the next hunt.",
                        ),
                        TextFont {
                            font_size: FontSize::Px(11.0),
                            ..default()
                        },
                        TextColor(theme::MUTED),
                        Node {
                            flex_grow: 1.0,
                            ..default()
                        },
                    ),
                    (
                        theme::plate_button(assets, "BACK", theme::TEXT, 16.0),
                        observe(|_: On<Activate>, mut options: ResMut<OptionsMenu>| {
                            options.open = false;
                        }),
                    ),
                ],
            ),
        ],
    )
}

fn row() -> Node {
    Node {
        width: percent(100),
        min_height: px(38),
        align_items: AlignItems::Center,
        justify_content: JustifyContent::SpaceBetween,
        ..default()
    }
}

fn controls() -> Node {
    Node {
        align_items: AlignItems::Center,
        column_gap: px(10),
        ..default()
    }
}

fn label(text: &'static str) -> impl Bundle {
    (
        Text::new(text),
        TextFont {
            font_size: FontSize::Px(14.0),
            ..default()
        },
        TextColor(theme::TEXT),
    )
}

/// An original menu arrow plate, cropped from `LOC_OFF.TGA`/`LOC_ON.TGA`.
fn arrow(assets: &AssetServer, next: bool) -> impl Bundle {
    let (normal, hover) = if next {
        ("ui/buttons/next.png", "ui/buttons/next_on.png")
    } else {
        ("ui/buttons/prev.png", "ui/buttons/prev_on.png")
    };
    theme::art_button(
        assets,
        normal,
        hover,
        Node {
            width: px(36),
            height: px(34),
            ..default()
        },
    )
}

fn value(text: &str, which: SettingLabel) -> impl Bundle {
    (
        which,
        Text::new(text),
        TextFont {
            font_size: FontSize::Px(16.0),
            ..default()
        },
        TextColor(theme::ACCENT),
        Node {
            min_width: px(84),
            justify_content: JustifyContent::Center,
            ..default()
        },
    )
}

fn volume_row(assets: &AssetServer) -> impl Bundle {
    (
        row(),
        children![
            label("MASTER VOLUME"),
            (
                controls(),
                children![
                    (
                        arrow(assets, false),
                        observe(|_: On<Activate>, mut settings: ResMut<Settings>| {
                            settings.adjust_volume(-0.1);
                        }),
                    ),
                    value("80%", SettingLabel::Volume),
                    (
                        arrow(assets, true),
                        observe(|_: On<Activate>, mut settings: ResMut<Settings>| {
                            settings.adjust_volume(0.1);
                        }),
                    ),
                ],
            ),
        ],
    )
}

fn music_row(assets: &AssetServer) -> impl Bundle {
    (
        row(),
        children![
            label("MUSIC VOLUME"),
            (
                controls(),
                children![
                    (
                        arrow(assets, false),
                        observe(|_: On<Activate>, mut settings: ResMut<Settings>| {
                            settings.adjust_music(-0.1);
                        }),
                    ),
                    value("80%", SettingLabel::Music),
                    (
                        arrow(assets, true),
                        observe(|_: On<Activate>, mut settings: ResMut<Settings>| {
                            settings.adjust_music(0.1);
                        }),
                    ),
                ],
            ),
        ],
    )
}

fn sensitivity_row(assets: &AssetServer) -> impl Bundle {
    (
        row(),
        children![
            label("MOUSE SENSITIVITY"),
            (
                controls(),
                children![
                    (
                        arrow(assets, false),
                        observe(|_: On<Activate>, mut settings: ResMut<Settings>| {
                            settings.adjust_sensitivity(-0.1);
                        }),
                    ),
                    value("1.00x", SettingLabel::Sensitivity),
                    (
                        arrow(assets, true),
                        observe(|_: On<Activate>, mut settings: ResMut<Settings>| {
                            settings.adjust_sensitivity(0.1);
                        }),
                    ),
                ],
            ),
        ],
    )
}

fn fov_row(assets: &AssetServer) -> impl Bundle {
    (
        row(),
        children![
            label("FIELD OF VIEW"),
            (
                controls(),
                children![
                    (
                        arrow(assets, false),
                        observe(|_: On<Activate>, mut settings: ResMut<Settings>| {
                            settings.adjust_fov(-5.0);
                        }),
                    ),
                    value("90 deg", SettingLabel::Fov),
                    (
                        arrow(assets, true),
                        observe(|_: On<Activate>, mut settings: ResMut<Settings>| {
                            settings.adjust_fov(5.0);
                        }),
                    ),
                ],
            ),
        ],
    )
}

pub fn refresh(settings: Res<Settings>, mut labels: Query<(&SettingLabel, &mut Text)>) {
    for (which, mut text) in &mut labels {
        text.0 = match which {
            SettingLabel::Volume => format!("{:.0}%", settings.master_volume * 100.0),
            SettingLabel::Music => format!("{:.0}%", settings.music_volume * 100.0),
            SettingLabel::Sensitivity => format!("{:.2}x", settings.sensitivity),
            SettingLabel::Fov => format!("{:.0} deg", settings.fov),
            SettingLabel::Textures => {
                if settings.upscaled {
                    "UPSCALED".to_string()
                } else {
                    "ORIGINAL".to_string()
                }
            }
        };
    }
}

/// The upscaled texture sheets on or off: the left arrow is the games' own
/// art, the right the port's replacements. They are read as an area or a hunt
/// loads, so the choice lands on the next hunt.
fn textures_row(assets: &AssetServer) -> impl Bundle {
    (
        row(),
        children![
            label("TEXTURES"),
            (
                controls(),
                children![
                    (
                        arrow(assets, false),
                        observe(|_: On<Activate>, mut settings: ResMut<Settings>| {
                            settings.upscaled = false;
                        }),
                    ),
                    value("ORIGINAL", SettingLabel::Textures),
                    (
                        arrow(assets, true),
                        observe(|_: On<Activate>, mut settings: ResMut<Settings>| {
                            settings.upscaled = true;
                        }),
                    ),
                ],
            ),
        ],
    )
}
