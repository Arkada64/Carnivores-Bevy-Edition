//! Hunt setup, built on the Carnivores 2 console.
//!
//! `MENU2.TGA` is the originals' hunt screen: three plates along the top — VIEW,
//! ACCOUNT and INFO — the Dawn / Day / Night switch, the Tranquilizer and
//! Observer Mode switches, four columns (Locations, Dinosaurs, Weapons,
//! Equipment) and the Back and Hunt plates at the foot. The port keeps that
//! arrangement, because it is what the screen is for: a place that labels every
//! choice and every cost. It is laid out for 16:9 on the port's own painted
//! planning table instead of the 4:3 console, and the columns scroll, so all
//! sixteen islands and the whole roster fit without the console's four rows.
//!
//! The words are the originals' own: the item descriptions come from the
//! `MENU/TXT` sheets (`TRANQ.NFO`, `CAMOFLAG.NFO`, `SCENT.NFO`, `DOUBLE.NFO`,
//! `OBSERVE.NFO`, `DAY1..3.NFO`), and the percentages are the ones `Game.cpp`
//! applies to a hunt's score.

use std::collections::HashMap;

use bevy::input::mouse::MouseWheel;
use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::ui::{IgnoreScroll, ScrollPosition, UiGlobalTransform};
use bevy::ui_widgets::{Activate, Button, observe};

use crate::content;
use crate::states::{HuntSelection, Screen};
use crate::ui::theme;

/// The port's painted planning table: a leather map under brass corner mounts.
const TABLE: &str = "ui/menu/hunt.png";
/// Height of one row of a column, in pixels.
const ROW: f32 = 23.0;
/// How far one wheel notch scrolls a column.
const NOTCH: f32 = 52.0;
/// The painted portraits are 357 × 208.
const PORTRAIT: f32 = 357.0 / 208.0;

/// The four columns the console paints, in its own order.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Column {
    Location,
    Dinosaur,
    Weapon,
    Equipment,
}

impl Column {
    fn heading(self) -> &'static str {
        match self {
            Column::Location => "LOCATIONS",
            Column::Dinosaur => "DINOSAURS",
            Column::Weapon => "WEAPONS",
            Column::Equipment => "EQUIPMENT",
        }
    }

    /// The rows of the column: the label, the cost the console prints beside
    /// it, and the index of the choice it stands for.
    fn rows(self) -> Vec<(&'static str, Option<&'static str>, usize)> {
        match self {
            Column::Location => content::AREAS
                .iter()
                .enumerate()
                .map(|(index, area)| (area.name, None, index))
                .collect(),
            Column::Dinosaur => content::SPECIES
                .iter()
                .take(content::HUNTABLE)
                .enumerate()
                .map(|(index, species)| (species.name, None, index))
                .collect(),
            Column::Weapon => content::WEAPONS
                .iter()
                .enumerate()
                .map(|(index, weapon)| (weapon.name, None, index))
                .collect(),
            Column::Equipment => content::EQUIPMENT
                .iter()
                .enumerate()
                .map(|(index, equipment)| (equipment.name, Some(equipment.note), index))
                .collect(),
        }
    }
}

/// Which column, and which of its rows, the photo and the dossier describe.
#[derive(Resource, Debug)]
pub struct Focus {
    pub column: Column,
    pub row: usize,
}

impl Default for Focus {
    fn default() -> Self {
        Self {
            column: Column::Location,
            row: 0,
        }
    }
}

pub fn spawn(mut commands: Commands, assets: Res<AssetServer>, mut focus: ResMut<Focus>) {
    *focus = Focus::default();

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
                    padding: UiRect::axes(px(26), px(16)),
                    row_gap: px(8),
                    ..default()
                },
                children![
                    header(),
                    panels(&assets),
                    switches(),
                    columns(),
                    footer(&assets)
                ],
            ),
        ],
    ));
}

/// Kicker, title and the hunt as it stands, over a rule.
fn header() -> impl Bundle {
    (
        Node {
            width: percent(100),
            flex_direction: FlexDirection::Column,
            row_gap: px(1),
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
                        Field::Banner,
                        Text::new(""),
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
                    width: percent(100),
                    justify_content: JustifyContent::SpaceBetween,
                    align_items: AlignItems::FlexEnd,
                    ..default()
                },
                children![
                    (
                        Text::new("HUNT SETUP"),
                        TextFont {
                            font_size: FontSize::Px(27.0),
                            ..default()
                        },
                        TextColor(theme::ACCENT),
                    ),
                    (
                        Text::new("FMM UV-32  |  BUILD 0.1"),
                        TextFont {
                            font_size: FontSize::Px(10.0),
                            ..default()
                        },
                        TextColor(theme::MUTED),
                    ),
                ],
            ),
            theme::divider(),
        ],
    )
}

/// The console's three plates: the picture of what is highlighted, the hunt's
/// account, and the description of the highlighted item.
fn panels(assets: &AssetServer) -> impl Bundle {
    (
        Node {
            width: percent(100),
            flex_grow: 1.15,
            flex_basis: px(0),
            flex_direction: FlexDirection::Row,
            column_gap: px(12),
            min_height: px(170),
            ..default()
        },
        children![
            panel("VIEW", 0.92, view_body(assets)),
            panel("ACCOUNT", 0.72, account_body()),
            panel("INFO", 1.5, info_body()),
        ],
    )
}

/// A plate over a panel, as the console stacks them.
fn panel(label: &'static str, grow: f32, body: impl Bundle) -> impl Bundle {
    (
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
        children![plate(label), body],
    )
}

fn plate(label: &'static str) -> impl Bundle {
    (
        Node {
            width: percent(100),
            padding: UiRect::axes(px(10), px(4)),
            align_items: AlignItems::Center,
            ..default()
        },
        BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.3)),
        children![(
            Text::new(label),
            TextFont {
                font_size: FontSize::Px(10.0),
                ..default()
            },
            TextColor(theme::ACCENT),
        )],
    )
}

/// The framed photo: the frame takes the shape of whatever it is showing, so
/// there is no letterboxing inside it.
fn view_body(assets: &AssetServer) -> impl Bundle {
    (
        Node {
            flex_grow: 1.0,
            padding: UiRect::all(px(8)),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            overflow: Overflow::clip(),
            ..default()
        },
        children![(
            PhotoFrame,
            Node {
                height: percent(100),
                max_height: px(230),
                aspect_ratio: Some(PORTRAIT),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                padding: UiRect::all(px(6)),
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
        )],
    )
}

/// What the hunt pays and what it costs, line by line — the console's account.
fn account_body() -> impl Bundle {
    (
        Node {
            flex_grow: 1.0,
            flex_direction: FlexDirection::Column,
            padding: UiRect::axes(px(10), px(8)),
            row_gap: px(4),
            ..default()
        },
        children![
            (
                Field::Factor,
                Text::new(""),
                TextFont {
                    font_size: FontSize::Px(22.0),
                    ..default()
                },
                TextColor(theme::ACCENT_HOVER),
            ),
            (
                Text::new("POINTS AWARDED"),
                TextFont {
                    font_size: FontSize::Px(8.5),
                    ..default()
                },
                TextColor(theme::MUTED),
            ),
            theme::divider(),
            account_row("TRANQUILIZER", AccountRow::Tranquilizer),
            account_row("CAMOUFLAGE", AccountRow::Camouflage),
            account_row("COVER SCENT", AccountRow::CoverScent),
            account_row("DOUBLE AMMO", AccountRow::DoubleAmmo),
            account_row("OBSERVER", AccountRow::Observer),
            theme::spacer(),
            (
                Text::new("A head hit doubles the points."),
                TextFont {
                    font_size: FontSize::Px(9.0),
                    ..default()
                },
                TextColor(theme::MUTED),
            ),
        ],
    )
}

fn account_row(label: &'static str, row: AccountRow) -> impl Bundle {
    (
        Node {
            width: percent(100),
            justify_content: JustifyContent::SpaceBetween,
            column_gap: px(6),
            ..default()
        },
        children![
            (
                Text::new(label),
                TextFont {
                    font_size: FontSize::Px(9.5),
                    ..default()
                },
                TextColor(theme::MUTED),
            ),
            (
                row,
                Text::new("off"),
                TextFont {
                    font_size: FontSize::Px(9.5),
                    ..default()
                },
                TextColor(theme::MUTED),
            ),
        ],
    )
}

/// The dossier: the name, the line of facts and the description.
fn info_body() -> impl Bundle {
    (
        Node {
            flex_grow: 1.0,
            flex_direction: FlexDirection::Column,
            padding: UiRect::axes(px(14), px(10)),
            row_gap: px(4),
            overflow: Overflow::clip(),
            ..default()
        },
        children![
            (
                Field::ItemName,
                Text::new(""),
                TextFont {
                    font_size: FontSize::Px(22.0),
                    ..default()
                },
                TextColor(theme::ACCENT_HOVER),
            ),
            (
                Field::ItemMeta,
                Text::new(""),
                TextFont {
                    font_size: FontSize::Px(11.0),
                    ..default()
                },
                TextColor(theme::ACCENT),
            ),
            theme::divider(),
            (
                Field::ItemBlurb,
                Text::new(""),
                TextFont {
                    font_size: FontSize::Px(12.0),
                    ..default()
                },
                TextColor(theme::MUTED),
                Node {
                    max_width: px(720),
                    ..default()
                },
            ),
            theme::spacer(),
            theme::divider(),
            // The console's note on the chosen hunting time (`DAY1..3.NFO`).
            (
                Field::TimeNote,
                Text::new(""),
                TextFont {
                    font_size: FontSize::Px(10.0),
                    ..default()
                },
                TextColor(Color::srgba(0.91, 0.86, 0.74, 0.55)),
            ),
        ],
    )
}

/// The console's switch strip: Dawn / Day / Night at the left, the two hunting
/// modes at the right.
fn switches() -> impl Bundle {
    (
        Node {
            width: percent(100),
            height: px(30),
            flex_direction: FlexDirection::Row,
            align_items: AlignItems::Center,
            column_gap: px(6),
            ..default()
        },
        children![
            theme::kicker("HUNT TIME"),
            tag("DAWN", ToggleKind::Time(0)),
            tag("DAY", ToggleKind::Time(1)),
            tag("NIGHT", ToggleKind::Time(2)),
            theme::spacer(),
            tag("TRANQUILIZER", ToggleKind::Tranq),
            tag("OBSERVER MODE", ToggleKind::Observer),
        ],
    )
}

/// One switch of the strip: a bordered tag, lit while it is on.
fn tag(label: &'static str, kind: ToggleKind) -> impl Bundle {
    (
        Button,
        Hovered::default(),
        Toggle(kind),
        Node {
            height: percent(100),
            min_width: px(86),
            padding: UiRect::horizontal(px(10)),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            border: UiRect::all(px(1)),
            border_radius: BorderRadius::all(px(2)),
            ..default()
        },
        BackgroundColor(Color::NONE),
        BorderColor::all(theme::LINE),
        children![(
            TagLabel,
            Text::new(label),
            TextFont {
                font_size: FontSize::Px(11.0),
                ..default()
            },
            TextColor(theme::MUTED),
        )],
        observe(
            move |_: On<Activate>,
                  mut selection: ResMut<HuntSelection>,
                  mut commands: Commands,
                  assets: Res<AssetServer>| {
                theme::play_click(&mut commands, &assets);
                match kind {
                    ToggleKind::Time(index) => selection.time = index,
                    ToggleKind::Tranq => selection.tranq = !selection.tranq,
                    ToggleKind::Observer => selection.observer = !selection.observer,
                }
            },
        ),
    )
}

/// The four choice columns, side by side as the console paints them.
fn columns() -> impl Bundle {
    (
        Node {
            width: percent(100),
            flex_grow: 1.5,
            flex_basis: px(0),
            flex_direction: FlexDirection::Row,
            column_gap: px(10),
            min_height: px(150),
            ..default()
        },
        children![
            column(Column::Location, 1.1),
            column(Column::Dinosaur, 1.0),
            column(Column::Weapon, 0.95),
            column(Column::Equipment, 1.0),
        ],
    )
}

/// A column: a heading plate over a list that scrolls under it.
fn column(kind: Column, grow: f32) -> impl Bundle {
    let rows = kind.rows();
    let count = rows.len();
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
            plate(kind.heading()),
            (
                Node {
                    flex_grow: 1.0,
                    flex_basis: px(0),
                    min_height: px(0),
                    ..default()
                },
                children![(
                    ScrollList {
                        offset: 0.0,
                        rows: count,
                        ..default()
                    },
                    ScrollPosition::default(),
                    Node {
                        width: percent(100),
                        height: percent(100),
                        flex_direction: FlexDirection::Column,
                        padding: UiRect::all(px(2)),
                        overflow: Overflow::scroll_y(),
                        ..default()
                    },
                    Children::spawn((
                        SpawnIter(
                            rows.into_iter()
                                .map(move |(label, note, index)| choice(kind, index, label, note))
                        ),
                        Spawn(scroll_bar()),
                    )),
                )],
            ),
        ],
    )
}

/// The mark that shows where a column is scrolled to. It is pinned to the
/// column rather than the content, so `IgnoreScroll` keeps it in place.
fn scroll_bar() -> impl Bundle {
    (
        IgnoreScroll(BVec2::TRUE),
        Node {
            position_type: PositionType::Absolute,
            right: px(3),
            top: px(3),
            width: px(2),
            height: percent(94),
            ..default()
        },
        BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.05)),
        children![(
            ScrollBar,
            Node {
                width: percent(100),
                height: percent(30),
                ..default()
            },
            BackgroundColor(theme::LINE),
        )],
    )
}

/// A row of a column: the label, and the cost the console prints beside it.
fn choice(
    kind: Column,
    index: usize,
    label: &'static str,
    note: Option<&'static str>,
) -> impl Bundle {
    (
        Button,
        Hovered::default(),
        Choice { kind, index },
        Node {
            width: percent(100),
            height: px(ROW),
            flex_shrink: 0.0,
            justify_content: JustifyContent::SpaceBetween,
            align_items: AlignItems::Center,
            padding: UiRect::horizontal(px(7)),
            column_gap: px(6),
            ..default()
        },
        BackgroundColor(Color::NONE),
        children![
            (
                RowLabel,
                Text::new(label),
                TextFont {
                    font_size: FontSize::Px(11.5),
                    ..default()
                },
                TextColor(theme::TEXT),
            ),
            (
                RowNote,
                Text::new(note.unwrap_or("")),
                TextFont {
                    font_size: FontSize::Px(9.5),
                    ..default()
                },
                TextColor(theme::MUTED),
            ),
        ],
        observe(
            move |_: On<Activate>,
                  mut selection: ResMut<HuntSelection>,
                  mut focus: ResMut<Focus>,
                  mut commands: Commands,
                  assets: Res<AssetServer>| {
                theme::play_click(&mut commands, &assets);
                *focus = Focus { column: kind, row: index };
                match kind {
                    Column::Location => selection.area = index,
                    Column::Dinosaur => selection.target = index,
                    Column::Weapon => selection.weapon = index,
                    Column::Equipment => {
                        let on = !selection.equipped(index);
                        selection.equipment[index] = on;
                    }
                }
            },
        ),
    )
}

/// A footer plate, cut down from the console's full-size carved bar so the
/// 4:3 art fits a 16:9 screen's foot.
fn small_plate(assets: &AssetServer, label: &'static str, colour: Color) -> impl Bundle {
    (
        theme::art_button(
            assets,
            "ui/buttons/plate.png",
            "ui/buttons/plate_on.png",
            Node {
                width: px(196),
                height: px(49),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                padding: UiRect::left(px(31)),
                ..default()
            },
        ),
        children![(
            Text::new(label),
            TextFont {
                font_size: FontSize::Px(17.0),
                ..default()
            },
            TextColor(colour),
        )],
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
                small_plate(assets, "BACK", theme::TEXT),
                observe(|_: On<Activate>, mut next: ResMut<NextState<Screen>>| {
                    next.set(Screen::MainMenu);
                }),
            ),
            (
                Field::Summary,
                Text::new(""),
                TextFont {
                    font_size: FontSize::Px(11.5),
                    ..default()
                },
                TextColor(theme::MUTED),
            ),
            (
                small_plate(assets, "HUNT", theme::ACCENT_HOVER),
                observe(|_: On<Activate>, mut next: ResMut<NextState<Screen>>| {
                    next.set(Screen::Hunt);
                }),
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

/// The label inside a row, lit with its row.
#[derive(Component)]
pub struct RowLabel;

/// The cost printed at the right of a row (equipment only).
#[derive(Component)]
pub struct RowNote;

/// A whole selection column, edged in the accent while it drives the dossier.
#[derive(Component)]
pub struct ColumnPanel(pub Column);

/// One switch of the strip, and which setting it stands for.
#[derive(Component, Clone, Copy)]
pub struct Toggle(pub ToggleKind);

/// The label inside a switch tag.
#[derive(Component)]
pub struct TagLabel;

/// What a switch of the strip sets.
#[derive(Clone, Copy)]
pub enum ToggleKind {
    Time(usize),
    Tranq,
    Observer,
}

/// A line of the account panel.
#[derive(Component, Clone, Copy)]
pub enum AccountRow {
    Tranquilizer,
    Camouflage,
    CoverScent,
    DoubleAmmo,
    Observer,
}

/// A column's scroll state; `offset` is in pixels from the top of its content.
#[derive(Component, Default)]
pub struct ScrollList {
    pub offset: f32,
    rows: usize,
    /// The last bar size and position written, so a still column does not
    /// relayout the UI every frame.
    bar: f32,
    bar_top: f32,
}

/// The moving part of a column's scroll bar.
#[derive(Component)]
pub struct ScrollBar;

/// The text fields the panels fill in.
#[derive(Component, Clone, Copy)]
pub enum Field {
    ItemName,
    ItemMeta,
    ItemBlurb,
    Summary,
    /// The points multiplier, big, in the account panel.
    Factor,
    /// The area and time, in the header.
    Banner,
    /// The chosen time's own note, at the foot of the dossier.
    TimeNote,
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
    mut labels: Query<(&ChildOf, &mut TextColor), (With<RowLabel>, Without<RowNote>)>,
    mut notes: Query<(&ChildOf, &mut TextColor), (With<RowNote>, Without<RowLabel>)>,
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
            Column::Equipment => selection.equipped(choice.index),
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

    for (parent, mut colour) in &mut notes {
        let (selected, _) = lit
            .get(&parent.parent())
            .copied()
            .unwrap_or((false, false));
        colour.0 = if selected {
            theme::ACCENT
        } else {
            theme::MUTED
        };
    }

    for (panel, mut border) in &mut columns {
        border.set_all(if panel.0 == focus.column {
            theme::ACCENT
        } else {
            theme::LINE
        });
    }
}

/// Lights the switches that are on, and dims the ones that are not.
pub fn paint_toggles(
    selection: Res<HuntSelection>,
    mut tags: Query<(Entity, &Toggle, &Hovered, &mut BackgroundColor, &mut BorderColor)>,
    mut labels: Query<(&ChildOf, &mut TextColor), With<TagLabel>>,
) {
    let mut lit: HashMap<Entity, (bool, bool)> = HashMap::new();
    for (entity, toggle, hovered, mut background, mut border) in &mut tags {
        let on = match toggle.0 {
            ToggleKind::Time(index) => selection.time == index,
            ToggleKind::Tranq => selection.tranq,
            ToggleKind::Observer => selection.observer,
        };
        let hovered = hovered.get();
        background.0 = if on {
            Color::srgba(0.85, 0.66, 0.36, 0.22)
        } else if hovered {
            Color::srgba(0.91, 0.86, 0.74, 0.07)
        } else {
            Color::NONE
        };
        border.set_all(if on {
            theme::ACCENT
        } else if hovered {
            theme::TEXT
        } else {
            theme::LINE
        });
        lit.insert(entity, (on, hovered));
    }

    for (parent, mut colour) in &mut labels {
        let (on, hovered) = lit
            .get(&parent.parent())
            .copied()
            .unwrap_or((false, false));
        colour.0 = if on {
            theme::ACCENT_HOVER
        } else if hovered {
            theme::TEXT
        } else {
            theme::MUTED
        };
    }
}

/// The wheel scrolls whichever column the pointer is over.
pub fn scroll(
    mut wheel: MessageReader<MouseWheel>,
    window: Query<&Window>,
    mut lists: Query<(
        Entity,
        &mut ScrollList,
        &ComputedNode,
        &UiGlobalTransform,
        &mut ScrollPosition,
    )>,
    mut bars: Query<(&ChildOf, &mut Node, &mut BackgroundColor), With<ScrollBar>>,
) {
    let mut notches = 0.0;
    let mut turned = false;
    for event in wheel.read() {
        if event.y != 0.0 {
            notches += event.y;
            turned = true;
        }
    }
    let cursor = window.single().ok().and_then(|window| window.cursor_position());

    for (entity, mut list, computed, transform, mut position) in &mut lists {
        let scale = computed.inverse_scale_factor;
        let size = computed.size() * scale;
        // The layout knows the content's own height; the row count is the
        // fallback for the frame before it has measured anything.
        let content = (computed.content_size.y * scale).max(list.rows as f32 * ROW + 4.0);
        let max = (content - size.y).max(0.0);

        if turned && max > 0.5 {
            if let Some(cursor) = cursor {
                if computed.contains_point(*transform, cursor) {
                    list.offset = (list.offset - notches * NOTCH).clamp(0.0, max);
                }
            }
        }
        list.offset = list.offset.clamp(0.0, max);
        if (position.0.y - list.offset).abs() > 0.01 {
            position.0.y = list.offset;
        }

        let ratio = (size.y / content).clamp(0.06, 1.0);
        let travel = if max > 0.5 {
            (list.offset / max) * (1.0 - ratio) * 100.0
        } else {
            0.0
        };
        if (list.bar - ratio).abs() > 0.001 || (list.bar_top - travel).abs() > 0.05 {
            list.bar = ratio;
            list.bar_top = travel;
            for (parent, mut node, mut colour) in &mut bars {
                if parent.parent() != entity {
                    continue;
                }
                node.height = percent(ratio * 100.0);
                node.top = percent(travel);
                colour.0 = if max > 0.5 { theme::LINE } else { Color::NONE };
            }
        }
    }
}

/// Fills the photo, the account and the dossier from the current selection.
pub fn refresh(
    selection: Res<HuntSelection>,
    focus: Res<Focus>,
    assets: Res<AssetServer>,
    mut fields: Query<(&Field, &mut Text), Without<AccountRow>>,
    mut account: Query<(&AccountRow, &mut Text, &mut TextColor), Without<Field>>,
    mut photos: Query<(&mut ImageNode, &mut Node), With<Photo>>,
    mut frames: Query<&mut Node, (With<PhotoFrame>, Without<Photo>)>,
    mut last: Local<Option<Key>>,
) {
    let key = Key {
        focus: focus.column,
        row: focus.row,
        area: selection.area,
        target: selection.target,
        weapon: selection.weapon,
        time: selection.time,
        tranq: selection.tranq,
        observer: selection.observer,
        equipment: selection.equipment,
    };
    if *last == Some(key) {
        return;
    }
    *last = Some(key);

    let area = selection.area();
    let target = selection.target();
    let weapon = selection.weapon();
    let time = selection.time();

    let (name, meta, blurb, picture, ratio) = match focus.column {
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
            PORTRAIT,
        ),
        Column::Weapon => (
            weapon.name.to_string(),
            format!("{}  |  {}", weapon.origin, weapon.ammo_label()),
            weapon.blurb.to_string(),
            format!("ui/weapon/{}.png", selection.weapon),
            PORTRAIT,
        ),
        Column::Equipment => {
            let equipment = &content::EQUIPMENT[focus.row.min(content::EQUIPMENT.len() - 1)];
            (
                equipment.name.to_string(),
                format!(
                    "{}  |  {}",
                    equipment.kind,
                    if selection.equipped(focus.row) {
                        format!("packed {}", equipment.note)
                    } else {
                        "not packed".to_string()
                    }
                ),
                equipment.blurb.to_string(),
                format!("ui/equip/{}.png", focus.row.min(content::EQUIPMENT.len() - 1)),
                PORTRAIT,
            )
        }
    };

    let packed = content::EQUIPMENT
        .iter()
        .enumerate()
        .filter(|(index, _)| selection.equipped(*index))
        .count();
    let summary = format!(
        "{}   |   {}   |   {}   |   {}{}{}",
        area.name,
        target.name,
        weapon.name,
        time.name,
        if packed > 0 {
            format!("  |  {packed} accessor{}", if packed == 1 { "y" } else { "ies" })
        } else {
            String::new()
        },
        if selection.tranq { "  |  TRANQ" } else { "" },
    );

    for (field, mut text) in &mut fields {
        text.0 = match field {
            Field::ItemName => name.clone(),
            Field::ItemMeta => meta.clone(),
            Field::ItemBlurb => blurb.clone(),
            Field::Summary => summary.clone(),
            Field::Factor => {
                if selection.observer {
                    "NO POINTS".to_string()
                } else {
                    format!("x{:.2}", selection.score_factor())
                }
            }
            Field::Banner => format!("{}  |  {}  |  {}", area.name, time.name, target.name),
            Field::TimeNote => format!("{}  |  {}", time.name, time.blurb),
        };
    }

    for (row, mut text, mut colour) in &mut account {
        let (on, note) = match row {
            AccountRow::Tranquilizer => (selection.tranq, content::TRANQUILIZER.note),
            AccountRow::Camouflage => (
                selection.equipped(content::CAMOUFLAGE),
                content::EQUIPMENT[content::CAMOUFLAGE].note,
            ),
            AccountRow::CoverScent => (
                selection.equipped(content::COVER_SCENT),
                content::EQUIPMENT[content::COVER_SCENT].note,
            ),
            AccountRow::DoubleAmmo => (
                selection.equipped(content::DOUBLE_AMMO),
                content::EQUIPMENT[content::DOUBLE_AMMO].note,
            ),
            AccountRow::Observer => (selection.observer, content::OBSERVER.note),
        };
        let value = if on { note } else { "off" };
        if text.0 != value {
            text.0 = value.to_string();
        }
        colour.0 = if on { theme::ACCENT } else { theme::MUTED };
    }

    for (mut image, mut node) in &mut photos {
        image.image = assets.load(picture.clone());
        node.aspect_ratio = Some(ratio);
    }
    for mut frame in &mut frames {
        frame.aspect_ratio = Some(ratio);
    }
}

/// Everything the panels show, so `refresh` can tell when it has to redraw.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Key {
    focus: Column,
    row: usize,
    area: usize,
    target: usize,
    weapon: usize,
    time: usize,
    tranq: bool,
    observer: bool,
    equipment: [bool; 3],
}
