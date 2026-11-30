//! Hunt setup, built for this port in the style of the Carnivores 2 console.
//!
//! The originals' hunt screen is a painted 4:3 console: a photo panel, an info
//! panel and three columns of choices, with carved plates in the corners. This
//! screen keeps that arrangement — it is the shape a DinoHunt client would use —
//! but lays it out on the port's own widescreen planning table, in the same
//! leather-and-brass palette as the rest of the menus. The painted island,
//! dinosaur and weapon art is the originals'; everything else is drawn here.

use std::collections::HashMap;

use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::ui_widgets::{Activate, Button, observe};

use crate::content;
use crate::states::{HuntSelection, Screen};
use crate::ui::theme;

/// The port's painted planning table: a leather map under brass corner mounts.
const TABLE: &str = "ui/menu/hunt.png";

/// The three columns that hold a real choice. The console paints a fourth
/// equipment column; this port has no equipment to list in it yet.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Column {
    Location,
    Dinosaur,
    Weapon,
}

impl Column {
    fn heading(self) -> &'static str {
        match self {
            Column::Location => "LOCATION",
            Column::Dinosaur => "DINOSAUR",
            Column::Weapon => "WEAPON",
        }
    }
}

/// Which column the photo and the dossier are describing.
#[derive(Resource, Debug)]
pub struct Focus(pub Column);

impl Default for Focus {
    fn default() -> Self {
        Focus(Column::Location)
    }
}

pub fn spawn(mut commands: Commands, assets: Res<AssetServer>, mut focus: ResMut<Focus>) {
    focus.0 = Column::Location;

    commands.spawn((
        theme::MenuRoot,
        Node {
            width: percent(100),
            height: percent(100),
            ..default()
        },
        ImageNode::new(assets.load(TABLE)),
        BackgroundColor(theme::BG),
        children![
            // Darkens the table's painted centre just enough for text to sit on.
            (
                Node {
                    position_type: PositionType::Absolute,
                    width: percent(100),
                    height: percent(100),
                    ..default()
                },
                BackgroundColor(Color::srgba(0.030, 0.028, 0.022, 0.45)),
            ),
            (
                Node {
                    position_type: PositionType::Absolute,
                    width: percent(100),
                    height: percent(100),
                    flex_direction: FlexDirection::Column,
                    padding: UiRect::axes(px(34), px(22)),
                    row_gap: px(12),
                    ..default()
                },
                children![header(), band(&assets), columns(), footer(&assets)],
            ),
        ],
    ));
}

/// Kicker, title and the client's own stamp, over a rule.
fn header() -> impl Bundle {
    (
        Node {
            width: percent(100),
            flex_direction: FlexDirection::Column,
            row_gap: px(3),
            ..default()
        },
        children![
            (
                Node {
                    width: percent(100),
                    justify_content: JustifyContent::SpaceBetween,
                    align_items: AlignItems::Center,
                    ..default()
                },
                children![
                    theme::kicker("DINOHUNT CORP.  |  HUNT CONFIGURATION"),
                    (
                        Text::new("FMM UV-32  |  BUILD 0.1"),
                        TextFont {
                            font_size: FontSize::Px(10.5),
                            ..default()
                        },
                        TextColor(theme::MUTED),
                    ),
                ],
            ),
            (
                Text::new("HUNT SETUP"),
                TextFont {
                    font_size: FontSize::Px(34.0),
                    ..default()
                },
                TextColor(theme::ACCENT),
            ),
            theme::divider(),
        ],
    )
}

/// The photo of the focused choice, and the dossier that describes it.
fn band(assets: &AssetServer) -> impl Bundle {
    (
        Node {
            width: percent(100),
            flex_grow: 1.0,
            flex_basis: px(0),
            flex_direction: FlexDirection::Row,
            column_gap: px(18),
            min_height: px(180),
            ..default()
        },
        children![
            (
                // The console's framed photo panel: the frame takes the shape of
                // whatever it is showing, so no letterboxing inside it.
                PhotoFrame,
                Node {
                    height: percent(100),
                    // The painted portraits are small, so they are never blown up
                    // past their own detail.
                    max_height: px(250),
                    align_self: AlignSelf::Center,
                    aspect_ratio: Some(1.0),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    padding: UiRect::all(px(7)),
                    border: UiRect::all(px(1)),
                    overflow: Overflow::clip(),
                    ..default()
                },
                BackgroundColor(Color::srgb(0.075, 0.068, 0.052)),
                BorderColor::all(theme::LINE),
                children![(
                    Photo,
                    ImageNode::new(assets.load("ui/levels/0.png")),
                    Node {
                        height: percent(100),
                        aspect_ratio: Some(1.0),
                        ..default()
                    },
                )],
            ),
            (
                // The console's info panel, as a dossier sheet.
                Node {
                    height: percent(100),
                    flex_grow: 1.0,
                    flex_direction: FlexDirection::Column,
                    padding: UiRect::axes(px(16), px(12)),
                    row_gap: px(6),
                    min_height: px(200),
                    border: UiRect::all(px(1)),
                    overflow: Overflow::clip(),
                    ..default()
                },
                BackgroundColor(theme::PANEL),
                BorderColor::all(theme::LINE),
                children![
                    (
                        Field::ItemName,
                        Text::new(""),
                        TextFont {
                            font_size: FontSize::Px(26.0),
                            ..default()
                        },
                        TextColor(theme::ACCENT_HOVER),
                    ),
                    (
                        Field::ItemMeta,
                        Text::new(""),
                        TextFont {
                            font_size: FontSize::Px(11.5),
                            ..default()
                        },
                        TextColor(theme::ACCENT),
                    ),
                    theme::divider(),
                    (
                        Field::ItemBlurb,
                        Text::new(""),
                        TextFont {
                            font_size: FontSize::Px(12.5),
                            ..default()
                        },
                        TextColor(theme::MUTED),
                        Node {
                            max_width: px(640),
                            ..default()
                        },
                    ),
                    theme::spacer(),
                    brief(),
                ],
            ),
        ],
    )
}

/// The three choice columns, side by side as the console paints them.
fn columns() -> impl Bundle {
    (
        Node {
            width: percent(100),
            flex_grow: 1.0,
            flex_basis: px(0),
            flex_direction: FlexDirection::Row,
            column_gap: px(14),
            min_height: px(170),
            ..default()
        },
        children![
            column(
                Column::Location,
                1.15,
                9.5,
                content::AREAS
                    .iter()
                    .enumerate()
                    .map(|(index, area)| (area.name, index))
                    .collect::<Vec<_>>()
            ),
            column(
                Column::Dinosaur,
                1.0,
                10.0,
                content::SPECIES
                    .iter()
                    .take(content::HUNTABLE)
                    .enumerate()
                    .map(|(index, species)| (species.name, index))
                    .collect::<Vec<_>>()
            ),
            column(
                Column::Weapon,
                0.8,
                10.5,
                content::WEAPONS
                    .iter()
                    .enumerate()
                    .map(|(index, weapon)| (weapon.name, index))
                    .collect::<Vec<_>>()
            ),
        ],
    )
}

/// One of the console's list columns: a heading over a row per choice.
fn column(kind: Column, grow: f32, font: f32, rows: Vec<(&'static str, usize)>) -> impl Bundle {
    (
        ColumnPanel(kind),
        Node {
            flex_grow: grow,
            flex_basis: px(0),
            flex_direction: FlexDirection::Column,
            border: UiRect::all(px(1)),
            overflow: Overflow::clip(),
            ..default()
        },
        BackgroundColor(theme::PANEL),
        BorderColor::all(theme::LINE),
        children![
            (
                Node {
                    width: percent(100),
                    padding: UiRect::axes(px(10), px(5)),
                    ..default()
                },
                BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.28)),
                children![(
                    Text::new(kind.heading()),
                    TextFont {
                        font_size: FontSize::Px(10.0),
                        ..default()
                    },
                    TextColor(theme::ACCENT),
                )],
            ),
            (
                Node {
                    width: percent(100),
                    flex_grow: 1.0,
                    flex_direction: FlexDirection::Column,
                    padding: UiRect::all(px(3)),
                    overflow: Overflow::clip(),
                    ..default()
                },
                Children::spawn(SpawnIter(
                    rows.into_iter()
                        .map(move |(label, index)| choice(kind, index, label, font))
                )),
            ),
        ],
    )
}

/// A row of a selection column.
fn choice(kind: Column, index: usize, label: &'static str, font: f32) -> impl Bundle {
    (
        Button,
        Hovered::default(),
        Choice { kind, index },
        Node {
            width: percent(100),
            flex_grow: 1.0,
            flex_basis: px(0),
            justify_content: JustifyContent::FlexStart,
            align_items: AlignItems::Center,
            padding: UiRect::horizontal(px(8)),
            ..default()
        },
        BackgroundColor(Color::NONE),
        children![(
            RowLabel,
            Text::new(label),
            TextFont {
                font_size: FontSize::Px(font),
                ..default()
            },
            TextColor(theme::TEXT),
        )],
        observe(
            move |_: On<Activate>,
                  mut selection: ResMut<HuntSelection>,
                  mut focus: ResMut<Focus>,
                  mut commands: Commands,
                  assets: Res<AssetServer>| {
                theme::play_click(&mut commands, &assets);
                focus.0 = kind;
                match kind {
                    Column::Location => selection.area = index,
                    Column::Dinosaur => selection.target = index,
                    Column::Weapon => selection.weapon = index,
                }
            },
        ),
    )
}

/// The plates along the bottom: back to the title, and into the hunt.
fn footer(assets: &AssetServer) -> impl Bundle {
    (
        Node {
            width: percent(100),
            justify_content: JustifyContent::SpaceBetween,
            align_items: AlignItems::Center,
            ..default()
        },
        children![
            (
                theme::plate_button(assets, "BACK", theme::TEXT, 19.0),
                observe(|_: On<Activate>, mut next: ResMut<NextState<Screen>>| {
                    next.set(Screen::MainMenu);
                }),
            ),
            (
                Field::Summary,
                Text::new(""),
                TextFont {
                    font_size: FontSize::Px(12.0),
                    ..default()
                },
                TextColor(theme::MUTED),
            ),
            (
                theme::plate_button(assets, "HUNT", theme::ACCENT_HOVER, 19.0),
                observe(|_: On<Activate>, mut next: ResMut<NextState<Screen>>| {
                    next.set(Screen::Hunt);
                }),
            ),
        ],
    )
}

/// The hunt as it stands, pinned to the foot of the dossier.
fn brief() -> impl Bundle {
    (
        Node {
            width: percent(100),
            flex_direction: FlexDirection::Column,
            row_gap: px(2),
            ..default()
        },
        children![
            theme::kicker("HUNT BRIEF"),
            theme::divider(),
            brief_line("LOCATION", Brief::Location),
            brief_line("TARGET", Brief::Target),
            brief_line("WEAPON", Brief::Weapon),
        ],
    )
}

fn brief_line(label: &'static str, field: Brief) -> impl Bundle {
    (
        Node {
            width: percent(100),
            flex_direction: FlexDirection::Row,
            column_gap: px(10),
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
                Node {
                    width: px(78),
                    ..default()
                },
            ),
            (
                field,
                Text::new(""),
                TextFont {
                    font_size: FontSize::Px(12.0),
                    ..default()
                },
                TextColor(theme::TEXT),
            ),
        ],
    )
}

/// A row of a selection column.
#[derive(Component)]
pub struct Choice {
    kind: Column,
    index: usize,
}

/// The label inside a choice row, lit with its row.
#[derive(Component)]
pub struct RowLabel;

/// A whole selection column, edged in the accent while it drives the dossier.
#[derive(Component)]
pub struct ColumnPanel(pub Column);

#[derive(Component, Clone, Copy)]
pub enum Field {
    ItemName,
    ItemMeta,
    ItemBlurb,
    Summary,
}

/// A line of the brief at the foot of the dossier.
#[derive(Component, Clone, Copy)]
pub enum Brief {
    Location,
    Target,
    Weapon,
}

#[derive(Component)]
pub struct Photo;

/// The frame around the photo, shaped like the picture it holds.
#[derive(Component)]
pub struct PhotoFrame;

/// Marks the chosen row, lights the hovered one, and edges the focused column.
pub fn paint_choices(
    selection: Res<HuntSelection>,
    focus: Res<Focus>,
    mut rows: Query<(Entity, &Choice, &Hovered, &mut BackgroundColor)>,
    mut labels: Query<(&ChildOf, &mut TextColor), With<RowLabel>>,
    mut columns: Query<(&ColumnPanel, &mut BorderColor)>,
) {
    // Selected rows come out accented, hovered ones get a lighter wash, and the
    // label follows its row so the list reads at a glance.
    let mut lit: HashMap<Entity, (bool, bool)> = HashMap::new();
    for (entity, choice, hovered, mut background) in &mut rows {
        let selected = match choice.kind {
            Column::Location => choice.index == selection.area,
            Column::Dinosaur => choice.index == selection.target,
            Column::Weapon => choice.index == selection.weapon,
        };
        let hovered = hovered.get();
        background.0 = if selected {
            Color::srgba(0.85, 0.66, 0.36, 0.26)
        } else if hovered {
            Color::srgba(0.91, 0.86, 0.74, 0.09)
        } else {
            Color::NONE
        };
        lit.insert(entity, (selected, hovered));
    }

    for (parent, mut colour) in &mut labels {
        let (selected, hovered) = lit
            .get(&parent.parent())
            .copied()
            .unwrap_or((false, false));
        colour.0 = if selected {
            theme::ACCENT_HOVER
        } else if hovered {
            theme::TEXT
        } else {
            Color::srgba(0.91, 0.86, 0.74, 0.82)
        };
    }

    for (panel, mut border) in &mut columns {
        border.set_all(if panel.0 == focus.0 {
            theme::ACCENT
        } else {
            theme::LINE
        });
    }
}

/// Fills the photo, the dossier and the summary from the column last picked.
pub fn refresh(
    selection: Res<HuntSelection>,
    focus: Res<Focus>,
    assets: Res<AssetServer>,
    mut fields: Query<(&Field, &mut Text)>,
    mut brief: Query<(&Brief, &mut Text), Without<Field>>,
    mut photos: Query<(&mut ImageNode, &mut Node), With<Photo>>,
    mut frames: Query<&mut Node, (With<PhotoFrame>, Without<Photo>)>,
    mut last: Local<Option<(Column, usize, usize, usize)>>,
) {
    let area = selection.area();
    let target = selection.target();
    let weapon = selection.weapon();

    let (name, meta, blurb, picture, ratio) = match focus.0 {
        Column::Location => (
            area.name.to_string(),
            match area.difficulty {
                Some(difficulty) => format!("{}  |  {}", area.origin, difficulty.label()),
                None => area.origin.to_string(),
            },
            area.blurb.to_string(),
            format!("ui/levels/{}.png", selection.area),
            1.0,
        ),
        Column::Dinosaur => (
            target.name.to_string(),
            match target.mass {
                0.0 => format!(
                    "{}  |  {}  |  {} pts  |  {}",
                    target.origin,
                    target.diet.label(),
                    target.points,
                    target.danger.label()
                ),
                mass => format!(
                    "{}  |  {}  |  {} pts  |  {}  |  {:.2} T",
                    target.origin,
                    target.diet.label(),
                    target.points,
                    target.danger.label(),
                    mass
                ),
            },
            target.blurb.to_string(),
            format!("ui/dino/{}.png", selection.target),
            357.0 / 208.0,
        ),
        Column::Weapon => (
            weapon.name.to_string(),
            format!("{}  |  {}", weapon.origin, weapon.ammo_label()),
            weapon.blurb.to_string(),
            format!("ui/weapon/{}.png", selection.weapon),
            357.0 / 208.0,
        ),
    };

    for (field, mut text) in &mut fields {
        text.0 = match field {
            Field::ItemName => name.clone(),
            Field::ItemMeta => meta.clone(),
            Field::ItemBlurb => blurb.clone(),
            Field::Summary => format!(
                "{}   |   {}   |   {}",
                area.name, target.name, weapon.name
            ),
        };
    }

    for (line, mut text) in &mut brief {
        text.0 = match line {
            Brief::Location => match area.difficulty {
                Some(difficulty) => format!("{}  |  {}", area.name, difficulty.label()),
                None => area.name.to_string(),
            },
            Brief::Target => format!("{}  |  {} pts", target.name, target.points),
            Brief::Weapon => format!("{}  |  {}", weapon.name, weapon.ammo_label()),
        };
    }

    let key = (focus.0, selection.area, selection.target, selection.weapon);
    if *last == Some(key) {
        return;
    }
    *last = Some(key);

    for (mut image, mut node) in &mut photos {
        image.image = assets.load(picture.clone());
        node.aspect_ratio = Some(ratio);
    }
    for mut frame in &mut frames {
        frame.aspect_ratio = Some(ratio);
    }
}
