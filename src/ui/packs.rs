//! The data packs screen, laid out like the hunt console: the catalogue in a
//! scrollable column down the left, and the pack it points at filling the right
//! — what it is, where it comes from, how the port handles it, and the button
//! that fetches or removes it.
//!
//! A pack's archive is fetched into `packs/` and read where it lies; nothing is
//! ever copied out of it.

use bevy::prelude::*;
use bevy::text::LetterSpacing;
use bevy::ui_widgets::{Activate, Button, observe};

use crate::game::packs::{self, Packs};
use crate::states::Screen;
use crate::ui::theme;

/// The generated olive plate the hunt console is cut from, so the two screens
/// look like the same machine.
const CONSOLE: &str = "ui/hunt/console.png";
const PLATE: Color = Color::srgb(0.44, 0.44, 0.28);
const WELL: Color = Color::srgb(0.30, 0.31, 0.19);
const FRAME: Color = Color::srgb(0.55, 0.55, 0.36);
const DARK: Color = Color::srgb(0.20, 0.21, 0.13);
const INK: Color = Color::srgb(0.89, 0.88, 0.70);
const DIM: Color = Color::srgb(0.69, 0.69, 0.51);
const ROW: f32 = 42.0;
const NOTCH: f32 = 44.0;
/// Room the corner bolts take out of the plate's edges, so no label runs under
/// one: the bolts are 30 px across, sitting 2 px in.
const CLEAR: f32 = 34.0;
/// Every button on the screen is cut to this width, so the foot plate and a
/// pack's own action read as the same part.
const PLATE_W: f32 = 196.0;

/// Which pack the right-hand panel describes.
#[derive(Resource, Default)]
pub struct PackFocus(pub usize);

/// One pack row, by its place in the catalogue.
#[derive(Component)]
pub struct PackRow(pub usize);

/// The right-hand panel that belongs to one pack.
#[derive(Component)]
pub struct PackDetail(pub usize);

/// A scrolling pane: the catalogue, or a pack's own description.
#[derive(Component, Default)]
pub struct PackList {
    offset: f32,
}

/// The screen's own status line: a fetch in flight, or what is installed.
#[derive(Component)]
pub struct Status;

/// A pack's installed state, on its row.
#[derive(Component)]
pub struct PackStatus(pub String);

/// The label inside a pack's get/remove button.
#[derive(Component)]
pub struct PackAction(pub String);

/// A pack's switch plate; hidden until the pack is installed.
#[derive(Component)]
pub struct PackSwitch(pub String);

/// The label inside a pack's enable/disable button.
#[derive(Component)]
pub struct PackToggle(pub String);

pub fn spawn(
    mut commands: Commands,
    assets: Res<AssetServer>,
    packs: Res<Packs>,
    mut focus: ResMut<PackFocus>,
) {
    if focus.0 >= packs.packs.len() {
        focus.0 = 0;
    }

    // The catalogue column: one plate per pack, scrolling under its frame.
    let catalogue = commands
        .spawn((
            PackList::default(),
            ScrollPosition::default(),
            Node {
                width: percent(100),
                height: percent(100),
                flex_direction: FlexDirection::Column,
                overflow: Overflow::scroll_y(),
                padding: UiRect::axes(px(4), px(4)),
                row_gap: px(2),
                ..default()
            },
        ))
        .id();

    if packs.packs.is_empty() {
        let line = commands
            .spawn((
                Text::new("No content packs are catalogued."),
                TextFont {
                    font: FontSource::serif(),
                    font_size: FontSize::Px(12.5),
                    ..default()
                },
                TextColor(DIM),
                Node {
                    padding: UiRect::axes(px(10), px(8)),
                    ..default()
                },
            ))
            .id();
        commands.entity(catalogue).add_children(&[line]);
    }

    for (index, pack) in packs.packs.iter().enumerate() {
        let installed = pack.installed();
        let enabled = packs.enabled(&pack.id);
        let row = commands
            .spawn((
                Button,
                PackRow(index),
                Node {
                    width: percent(100),
                    height: px(ROW),
                    flex_shrink: 0.0,
                    justify_content: JustifyContent::SpaceBetween,
                    align_items: AlignItems::Center,
                    padding: UiRect::horizontal(px(10)),
                    border: UiRect::left(px(2)),
                    ..default()
                },
                BackgroundColor(Color::NONE),
                BorderColor::all(Color::NONE),
                children![
                    (
                        Text::new(pack.label()),
                        TextFont {
                            font: FontSource::serif(),
                            font_size: FontSize::Px(13.5),
                            ..default()
                        },
                        TextColor(INK),
                    ),
                    (
                        PackStatus(pack.id.clone()),
                        Text::new(if enabled {
                            "INSTALLED"
                        } else if installed {
                            "DISABLED"
                        } else {
                            "NOT HERE"
                        }),
                        TextFont {
                            font_size: FontSize::Px(9.0),
                            ..default()
                        },
                        TextColor(if enabled { theme::ACCENT } else { DIM }),
                    ),
                ],
                observe(
                    move |_: On<Activate>, mut focus: ResMut<PackFocus>| {
                        focus.0 = index;
                    },
                ),
            ))
            .id();
        commands.entity(catalogue).add_children(&[row]);
    }

    let list_area = commands
        .spawn((
            Node {
                width: px(430),
                height: percent(100),
                flex_direction: FlexDirection::Column,
                border: UiRect::all(px(3)),
                border_radius: BorderRadius::all(px(3)),
                min_height: px(0),
                overflow: Overflow::clip(),
                ..default()
            },
            BackgroundColor(WELL),
            BorderColor::all(FRAME),
        ))
        .id();
    commands.entity(list_area).add_children(&[catalogue]);

    // One detail panel per pack; only the focused one is shown.
    let mut details = Vec::new();
    for (index, pack) in packs.packs.iter().enumerate() {
        let indoor = index == focus.0;
        let enabled = packs.enabled(&pack.id);
        let ported = format!(
            "The archive is read straight out of packs/{}.zip — nothing is unpacked or written \
             anywhere, and no file of the mod's is copied beside it.",
            pack.id
        );
        let meta = format!(
            "{}   ·   {}   ·   {}",
            pack.author,
            pack.licence,
            if enabled {
                "in packs/, switched on"
            } else if pack.installed() {
                "in packs/, switched off"
            } else {
                "not fetched"
            }
        );

        let action_id = pack.id.clone();
        let download_id = pack.id.clone();
        let toggle_id = pack.id.clone();
        let toggle_label = pack.id.clone();
        let switch_id = pack.id.clone();
        let installed = pack.installed();

        // The description scrolls between the title and the buttons, so a long
        // dossier can never push the buttons out of the panel.
        let description = commands
            .spawn((
                PackList::default(),
                ScrollPosition::default(),
                Node {
                    width: percent(100),
                    flex_grow: 1.0,
                    flex_basis: px(0),
                    min_height: px(0),
                    flex_direction: FlexDirection::Column,
                    row_gap: px(6),
                    overflow: Overflow::scroll_y(),
                    padding: UiRect::right(px(8)),
                    ..default()
                },
                children![
                    (
                        Text::new(pack.summary.clone()),
                        TextFont {
                            font_size: FontSize::Px(12.5),
                            ..default()
                        },
                        TextColor(INK),
                    ),
                    (
                        Text::new("HOW IT IS PORTED"),
                        TextFont {
                            font_size: FontSize::Px(9.0),
                            ..default()
                        },
                        TextColor(DIM),
                        LetterSpacing::Px(1.2),
                    ),
                    (
                        Text::new(ported),
                        TextFont {
                            font_size: FontSize::Px(12.0),
                            ..default()
                        },
                        TextColor(INK),
                    ),
                    (
                        Text::new(format!("FROM  {}", pack.source)),
                        TextFont {
                            font_size: FontSize::Px(9.5),
                            ..default()
                        },
                        TextColor(DIM),
                    ),
                ],
            ))
            .id();

        let buttons = commands
            .spawn((
                Node {
                    width: percent(100),
                    height: px(42),
                    flex_shrink: 0.0,
                    column_gap: px(8),
                    align_items: AlignItems::Center,
                    ..default()
                },
                children![
                    (
                        Button,
                        PackSwitch(toggle_id),
                        Visibility::Inherited,
                        Node {
                            width: px(PLATE_W),
                            height: px(34),
                            justify_content: JustifyContent::Center,
                            align_items: AlignItems::Center,
                            border: UiRect::all(px(2)),
                            border_radius: BorderRadius::all(px(3)),
                            ..default()
                        },
                        BackgroundColor(FRAME),
                        BorderColor::all(DARK),
                        children![(
                            PackToggle(toggle_label),
                            Text::new(if enabled {
                                "DISABLE PACK"
                            } else {
                                "ENABLE PACK"
                            }),
                            TextFont {
                                font: FontSource::serif(),
                                font_size: FontSize::Px(16.0),
                                ..default()
                            },
                            TextColor(INK),
                            LetterSpacing::Px(1.6),
                        )],
                        observe(move |_: On<Activate>, mut packs: ResMut<Packs>| {
                            let id = switch_id.clone();
                            let on = packs.enabled(&id);
                            packs::set_enabled(&mut packs, &id, !on);
                        }),
                    ),
                    (
                        Button,
                        Node {
                            width: px(PLATE_W),
                            height: px(34),
                            justify_content: JustifyContent::Center,
                            align_items: AlignItems::Center,
                            border: UiRect::all(px(2)),
                            border_radius: BorderRadius::all(px(3)),
                            ..default()
                        },
                        BackgroundColor(FRAME),
                        BorderColor::all(DARK),
                        children![(
                            PackAction(action_id),
                            Text::new(if installed { "REMOVE PACK" } else { "GET PACK" }),
                            TextFont {
                                font: FontSource::serif(),
                                font_size: FontSize::Px(16.0),
                                ..default()
                            },
                            TextColor(INK),
                            LetterSpacing::Px(1.6),
                        )],
                        observe(move |_: On<Activate>, mut packs: ResMut<Packs>| {
                            let id = download_id.clone();
                            let Some(pack) = packs.get(&id) else {
                                return;
                            };
                            if pack.installed() {
                                packs::remove(&mut packs, &id);
                            } else {
                                packs::start_download(&mut packs, &id);
                            }
                        }),
                    ),
                ],
            ))
            .id();

        let title = commands
            .spawn((
                Text::new(pack.label()),
                TextFont {
                    font: FontSource::serif(),
                    font_size: FontSize::Px(24.0),
                    ..default()
                },
                TextColor(INK),
                LetterSpacing::Px(0.4),
            ))
            .id();
        let facts = commands
            .spawn((
                Text::new(meta),
                TextFont {
                    font_size: FontSize::Px(10.5),
                    ..default()
                },
                TextColor(DIM),
            ))
            .id();
        let top_rule = commands.spawn(rule()).id();
        let foot_rule = commands.spawn(rule()).id();

        let panel = commands
            .spawn((
                PackDetail(index),
                if indoor {
                    Visibility::Inherited
                } else {
                    Visibility::Hidden
                },
                Node {
                    width: percent(100),
                    height: percent(100),
                    min_height: px(0),
                    flex_direction: FlexDirection::Column,
                    padding: UiRect::axes(px(18), px(14)),
                    row_gap: px(7),
                    overflow: Overflow::clip(),
                    ..default()
                },
                BackgroundColor(WELL),
            ))
            .id();
        commands
            .entity(panel)
            .add_children(&[title, facts, top_rule, description, foot_rule, buttons]);
        details.push(panel);
    }

    if details.is_empty() {
        let empty = commands
            .spawn((
                Node {
                    width: percent(100),
                    height: percent(100),
                    flex_direction: FlexDirection::Column,
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    padding: UiRect::all(px(30)),
                    row_gap: px(10),
                    ..default()
                },
                BackgroundColor(WELL),
                children![
                    (
                        Text::new("NOTHING CATALOGUED"),
                        TextFont {
                            font: FontSource::serif(),
                            font_size: FontSize::Px(22.0),
                            ..default()
                        },
                        TextColor(DIM),
                        LetterSpacing::Px(1.4),
                    ),
                    (
                        Text::new(
                            "A data pack is a mod's own archive, fetched into packs/ and read \
                             where it lies: nothing is unpacked, and no file is copied out \
                             beside it.",
                        ),
                        TextFont {
                            font_size: FontSize::Px(12.5),
                            ..default()
                        },
                        TextColor(DIM),
                        Node {
                            max_width: px(560),
                            ..default()
                        },
                    ),
                ],
            ))
            .id();
        details.push(empty);
    }

    let detail_area = commands
        .spawn((
            Node {
                flex_grow: 1.0,
                flex_basis: px(0),
                min_height: px(0),
                flex_direction: FlexDirection::Column,
                border: UiRect::all(px(3)),
                border_radius: BorderRadius::all(px(3)),
                overflow: Overflow::clip(),
                ..default()
            },
            BorderColor::all(FRAME),
        ))
        .id();
    commands.entity(detail_area).add_children(&details);

    let body = commands
        .spawn((
            Node {
                width: percent(100),
                flex_grow: 1.0,
                flex_basis: px(0),
                min_height: px(0),
                flex_direction: FlexDirection::Row,
                column_gap: px(10),
                ..default()
            },
        ))
        .id();
    // With nothing catalogued there is no catalogue to show: the empty state
    // takes the whole body instead of leaving a blank column beside it. The
    // column has to be despawned rather than just left out — an unparented UI
    // node still lays itself out, across the whole window.
    if packs.packs.is_empty() {
        commands.entity(list_area).despawn();
        commands.entity(body).add_children(&[detail_area]);
    } else {
        commands.entity(body).add_children(&[list_area, detail_area]);
    }

    let header = commands
        .spawn((
            Node {
                width: percent(100),
                height: px(48),
                flex_shrink: 0.0,
                padding: UiRect::horizontal(px(CLEAR)),
                justify_content: JustifyContent::SpaceBetween,
                align_items: AlignItems::Center,
                ..default()
            },
            children![
                (
                    Text::new("DATA PACKS"),
                    TextFont {
                        font: FontSource::serif(),
                        font_size: FontSize::Px(26.0),
                        ..default()
                    },
                    TextColor(INK),
                    LetterSpacing::Px(1.0),
                ),
                theme::kicker("DINOHUNT CORP.  ·  ADDITIONS ONLY"),
            ],
        ))
        .id();

    let footer = commands
        .spawn((
            Node {
                width: percent(100),
                height: px(56),
                flex_shrink: 0.0,
                padding: UiRect::horizontal(px(CLEAR)),
                justify_content: JustifyContent::SpaceBetween,
                align_items: AlignItems::Center,
                ..default()
            },
            children![
                (
                    foot_plate("«   BACK"),
                    observe(|_: On<Activate>, mut next: ResMut<NextState<Screen>>| {
                        next.set(Screen::MainMenu);
                    }),
                ),
                (
                    Status,
                    Text::new(""),
                    TextFont {
                        font_size: FontSize::Px(10.5),
                        ..default()
                    },
                    TextColor(DIM),
                ),
            ],
        ))
        .id();

    let console = commands
        .spawn((
            Node {
                width: percent(100),
                height: percent(100),
                flex_direction: FlexDirection::Column,
                padding: UiRect::all(px(16)),
                row_gap: px(10),
                border: UiRect::all(px(4)),
                border_radius: BorderRadius::all(px(10)),
                overflow: Overflow::clip(),
                ..default()
            },
            ImageNode::new(assets.load(CONSOLE)),
            BackgroundColor(PLATE),
            BorderColor::all(FRAME),
        ))
        .id();
    let corners = [
        commands
            .spawn(bolt(px(2), Val::Auto, px(2), Val::Auto))
            .id(),
        commands
            .spawn(bolt(Val::Auto, px(2), px(2), Val::Auto))
            .id(),
        commands
            .spawn(bolt(px(2), Val::Auto, Val::Auto, px(2)))
            .id(),
        commands
            .spawn(bolt(Val::Auto, px(2), Val::Auto, px(2)))
            .id(),
    ];
    commands
        .entity(console)
        .add_children(&corners)
        .add_children(&[header, body, footer]);

    let root = commands
        .spawn((
            theme::MenuRoot,
            Node {
                width: percent(100),
                height: percent(100),
                padding: UiRect::all(px(12)),
                flex_direction: FlexDirection::Column,
                ..default()
            },
            BackgroundColor(Color::srgb(0.10, 0.11, 0.07)),
        ))
        .id();
    commands.entity(root).add_children(&[console]);
}

/// A round bolt at a corner of the console frame, as the hunt screen cuts them.
fn bolt(left: Val, right: Val, top: Val, bottom: Val) -> impl Bundle {
    (
        Node {
            position_type: PositionType::Absolute,
            left,
            right,
            top,
            bottom,
            width: px(30),
            height: px(30),
            border: UiRect::all(px(2)),
            border_radius: BorderRadius::all(percent(50)),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..default()
        },
        BackgroundColor(FRAME),
        BorderColor::all(DARK),
        children![(
            Node {
                width: px(10),
                height: px(10),
                border_radius: BorderRadius::all(percent(50)),
                ..default()
            },
            BackgroundColor(DARK),
        )],
    )
}

/// One of the console's foot plates.
fn foot_plate(label: &'static str) -> impl Bundle {
    (
        Button,
        Node {
            width: px(196),
            height: px(34),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            border: UiRect::all(px(2)),
            border_radius: BorderRadius::all(px(3)),
            ..default()
        },
        BackgroundColor(FRAME),
        BorderColor::all(DARK),
        children![(
            Text::new(label),
            TextFont {
                font: FontSource::serif(),
                font_size: FontSize::Px(16.0),
                ..default()
            },
            TextColor(INK),
            LetterSpacing::Px(1.6),
        )],
    )
}

/// A hairline the width of its panel.
fn rule() -> impl Bundle {
    (
        Node {
            width: percent(100),
            height: px(1),
            flex_shrink: 0.0,
            ..default()
        },
        BackgroundColor(Color::srgb(0.20, 0.21, 0.13)),
    )
}

/// The wheel scrolls the pane it is over: the catalogue, or the description
/// beside it.
pub fn scroll(
    mut wheel: MessageReader<bevy::input::mouse::MouseWheel>,
    window: Query<&Window>,
    mut panes: Query<(
        &mut PackList,
        &ComputedNode,
        &UiGlobalTransform,
        &mut ScrollPosition,
    )>,
) {
    let mut notches = 0.0;
    for event in wheel.read() {
        if event.y != 0.0 {
            notches += event.y;
        }
    }
    let cursor = window.single().ok().and_then(|window| window.cursor_position());
    let Some(cursor) = cursor else {
        return;
    };
    for (mut pane, computed, transform, mut position) in &mut panes {
        let scale = computed.inverse_scale_factor;
        let height = computed.size().y * scale;
        let content = computed.content_size().y * scale;
        let max = (content - height).max(0.0);
        // Only the pane under the pointer takes the wheel.
        if computed.contains_point(*transform, cursor) {
            if notches != 0.0 && max > 0.5 {
                pane.offset = (pane.offset - notches * NOTCH).clamp(0.0, max);
            }
        }
        pane.offset = pane.offset.clamp(0.0, max);
        if (position.0.y - pane.offset).abs() > 0.01 {
            position.0.y = pane.offset;
        }
    }
}

/// Lights the row the panel is describing.
pub fn paint_rows(
    focus: Res<PackFocus>,
    mut rows: Query<(&PackRow, &mut BackgroundColor, &mut BorderColor)>,
) {
    for (row, mut background, mut border) in &mut rows {
        let chosen = row.0 == focus.0;
        background.0 = if chosen {
            Color::srgba(0.90, 0.88, 0.62, 0.14)
        } else {
            Color::NONE
        };
        border.set_all(if chosen { INK } else { Color::NONE });
    }
}

/// Shows the panel that belongs to the focused row.
pub fn show_detail(
    focus: Res<PackFocus>,
    mut panels: Query<(&PackDetail, &mut Visibility)>,
) {
    let focus = focus.0;
    for (panel, mut visibility) in &mut panels {
        let wanted = if panel.0 == focus {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        if *visibility != wanted {
            *visibility = wanted;
        }
    }
}

/// Keeps the row labels honest: installed and switched state, the buttons and
/// the fetch's progress.
pub fn refresh(
    packs: Res<Packs>,
    mut states: Query<(&mut Text, &mut TextColor, &PackStatus)>,
    mut actions: Query<
        (&mut Text, &PackAction),
        (Without<PackStatus>, Without<Status>, Without<PackToggle>),
    >,
    mut toggles: Query<
        (&mut Text, &PackToggle),
        (Without<PackStatus>, Without<Status>, Without<PackAction>),
    >,
    mut plates: Query<(&mut Visibility, &PackSwitch)>,
    mut lines: Query<
        &mut Text,
        (
            With<Status>,
            Without<PackStatus>,
            Without<PackAction>,
            Without<PackToggle>,
        ),
    >,
) {
    for (mut text, mut colour, pack) in &mut states {
        let installed = packs
            .get(&pack.0)
            .map(|pack| pack.installed())
            .unwrap_or(false);
        let enabled = packs.enabled(&pack.0);
        let wanted = if enabled {
            "INSTALLED"
        } else if installed {
            "DISABLED"
        } else {
            "NOT HERE"
        };
        if text.0 != wanted {
            text.0 = wanted.to_string();
        }
        let tint = if enabled { theme::ACCENT } else { DIM };
        if colour.0 != tint {
            colour.0 = tint;
        }
    }

    for (mut text, pack) in &mut actions {
        let installed = packs
            .get(&pack.0)
            .map(|pack| pack.installed())
            .unwrap_or(false);
        let fetching = packs
            .download
            .as_ref()
            .is_some_and(|download| download.id == pack.0);
        let wanted = if fetching {
            "FETCHING…"
        } else if installed {
            "REMOVE PACK"
        } else {
            "GET PACK"
        };
        if text.0 != wanted {
            text.0 = wanted.to_string();
        }
    }

    for (mut text, pack) in &mut toggles {
        let installed = packs
            .get(&pack.0)
            .map(|pack| pack.installed())
            .unwrap_or(false);
        let wanted = if installed && packs.enabled(&pack.0) {
            "DISABLE PACK"
        } else {
            "ENABLE PACK"
        };
        if text.0 != wanted {
            text.0 = wanted.to_string();
        }
    }

    for (mut visibility, pack) in &mut plates {
        let installed = packs
            .get(&pack.0)
            .map(|pack| pack.installed())
            .unwrap_or(false);
        let wanted = if installed {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        if *visibility != wanted {
            *visibility = wanted;
        }
    }

    if let Ok(mut text) = lines.single_mut() {
        let installed = packs.packs.iter().filter(|pack| pack.installed()).count();
        let on = packs.switched_on().count();
        let wanted = match (&packs.download, installed) {
            (Some(download), _) => download.status.clone(),
            // The empty state says it in the middle of the screen; the foot
            // line stays quiet rather than repeating it in the corner.
            (None, _) if packs.packs.is_empty() => String::new(),
            (None, 0) => "No data packs installed yet.".to_string(),
            (None, count) => format!("{count} data pack(s) in packs/, {on} switched on."),
        };
        if text.0 != wanted {
            text.0 = wanted;
        }
    }
}
