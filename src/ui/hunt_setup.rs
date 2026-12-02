//! Hunt setup, built on the Carnivores 2 console.
//!
//! `MENU2.TGA` is the originals' hunt screen: three plates along the top — VIEW,
//! ACCOUNT and INFO — the Dawn / Day / Night switch, the Tranquilizer and
//! Observer Mode switches, four columns (Locations, Dinosaurs, Weapons,
//! Equipment) and the Back and Hunt plates at the foot. The port keeps what the
//! screen does — it labels every choice and every cost — and rebuilds it for a
//! widescreen: the same olive console, bays, switch strip and four lists, drawn
//! with generated plate art, given room to breathe, and with every list
//! scrolling under its own slot so sixteen islands and the whole roster fit at
//! 720p without the console's four-row windows.
//!
//! The words are the originals' own: the item descriptions come from the
//! `MENU/TXT` sheets (`TRANQ.NFO`, `CAMOFLAG.NFO`, `SCENT.NFO`, `DOUBLE.NFO`,
//! `OBSERVE.NFO`, `DAY1..3.NFO`), and the percentages are the ones `Game.cpp`
//! applies to a hunt's score.

use std::collections::HashMap;

use bevy::input::mouse::MouseWheel;
use bevy::picking::Pickable;
use bevy::picking::events::PointerClick;
use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::text::LetterSpacing;
use bevy::ui::{IgnoreScroll, ScrollPosition, UiGlobalTransform};
use bevy::ui_widgets::{Activate, Button, observe};

use crate::content;
use crate::game::progress::{Licence, Profile};
use crate::states::{HuntSelection, Screen};
use crate::ui::theme;

/// The generated olive plate the whole console is cut from.
const CONSOLE: &str = "ui/hunt/console.png";
/// Height of one row of a column, in pixels.
const ROW: f32 = 24.0;
/// The padding above a column's first row, so the scroll can be counted in rows.
const LIST_TOP: f32 = 3.0;
/// The padding below the last row: room for the column's foot strip, which is
/// drawn over the list. A row brought into view has to clear it.
const LIST_BOTTOM: f32 = 24.0;
/// How far one wheel notch scrolls a column.
const NOTCH: f32 = 72.0;

/// The console's colours, from the 1999 screen: a painted olive plate, wells
/// sunk into it, frames raised around them, and pale khaki type.
const PLATE: Color = Color::srgb(0.44, 0.44, 0.28);
const WELL: Color = Color::srgb(0.30, 0.31, 0.19);
const FRAME: Color = Color::srgb(0.55, 0.55, 0.36);
const DARK: Color = Color::srgb(0.20, 0.21, 0.13);
const INK: Color = Color::srgb(0.89, 0.88, 0.70);
const DIM: Color = Color::srgb(0.69, 0.69, 0.51);
/// The painted portraits are 357 × 208.
const PORTRAIT: f32 = 357.0 / 208.0;

/// The four columns the console paints, in its own order.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Column {
    #[default]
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
            Column::Weapon => (0..crate::game::armoury::len())
                .map(|index| (crate::game::armoury::weapon(index).name, None, index))
                .collect(),
            Column::Equipment => content::EQUIPMENT
                .iter()
                .enumerate()
                .map(|(index, equipment)| (equipment.name, Some(equipment.note), index))
                .collect(),
        }
    }
}

/// The licence a column's row stands for. Equipment is never licensed: the
/// console only ever charged points for it, not credits. Neither is a
/// dinosaur: the quarry list is free, and the only gate left on it is the
/// island itself — an Ice Age animal is only hunted on Ice Age ground.
fn licence(kind: Column, index: usize) -> Option<Licence> {
    match kind {
        Column::Location => Some(Licence::Area(index)),
        Column::Dinosaur => None,
        Column::Weapon => Some(Licence::Weapon(index)),
        Column::Equipment => None,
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

pub fn spawn(
    mut commands: Commands,
    assets: Res<AssetServer>,
    profile: Res<Profile>,
    mut selection: ResMut<HuntSelection>,
    mut focus: ResMut<Focus>,
) {
    *focus = Focus::default();
    // A hunt only opens on what the account holds, whatever a previous visit
    // left selected.
    if !profile.holds(Licence::Area(selection.area)) {
        selection.area = 0;
    }
    for index in 0..crate::game::armoury::len() {
        if !profile.holds(Licence::Weapon(index)) {
            selection.weapons[index] = false;
        }
    }
    // Only an Ice Age animal is held to its own islands. The island's grade
    // does not decide what the hunter may pick: the quarry chosen is the
    // quarry hunted.
    let area = selection.area();
    if !area.allows_quarry(selection.target) {
        selection.target = (0..content::HUNTABLE)
            .find(|&species| area.allows_quarry(species))
            .unwrap_or(0);
    }
    if selection.carried().is_empty() {
        selection.weapons[content::STARTER_WEAPON] = true;
        selection.weapon = content::STARTER_WEAPON;
    }

    commands.spawn((
        theme::MenuRoot,
        Node {
            width: percent(100),
            height: percent(100),
            padding: UiRect::all(px(12)),
            flex_direction: FlexDirection::Column,
            ..default()
        },
        BackgroundColor(Color::srgb(0.10, 0.11, 0.07)),
        Pickable::IGNORE,
        children![console(&assets)],
    ));
}

/// The console itself: one olive plate in a heavy frame, with the screen's
/// four bays cut into it.
fn console(assets: &AssetServer) -> impl Bundle {
    (
        Node {
            width: percent(100),
            flex_grow: 1.0,
            flex_basis: px(0),
            flex_direction: FlexDirection::Column,
            border: UiRect::all(px(4)),
            border_radius: BorderRadius::all(px(10)),
            padding: UiRect::all(px(10)),
            row_gap: px(7),
            min_height: px(0),
            overflow: Overflow::clip(),
            ..default()
        },
        ImageNode::new(assets.load(CONSOLE)),
        BackgroundColor(PLATE),
        BorderColor::all(FRAME),
        children![
            bolt(px(2), Val::Auto, px(2), Val::Auto),
            bolt(Val::Auto, px(2), px(2), Val::Auto),
            bolt(px(2), Val::Auto, Val::Auto, px(2)),
            bolt(Val::Auto, px(2), Val::Auto, px(2)),
            // The screen's own layout sits in a definite box, so its rows can
            // divide the height the console has left.
            (
                Node {
                    position_type: PositionType::Absolute,
                    left: px(10),
                    right: px(10),
                    top: px(8),
                    bottom: px(8),
                    flex_direction: FlexDirection::Column,
                    row_gap: px(7),
                    ..default()
                },
                children![rail(), panels(assets), switches(), columns(assets), footer()],
            ),
        ],
    )
}

/// A round bolt at a corner of the frame.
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
        Pickable::IGNORE,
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

/// The thin line along the top of the console: whose hunt this is, and the
/// choices as they stand.
fn rail() -> impl Bundle {
    (
        Node {
            width: percent(100),
            height: px(20),
            justify_content: JustifyContent::SpaceBetween,
            align_items: AlignItems::Center,
            padding: UiRect::horizontal(px(42)),
            ..default()
        },
        children![
            (
                Text::new("DINOHUNT CORP.   ·   HUNT CONFIGURATION"),
                TextFont {
                    font_size: FontSize::Px(9.5),
                    ..default()
                },
                TextColor(DIM),
                LetterSpacing::Px(1.4),
            ),
            (
                Field::Banner,
                Text::new(""),
                TextFont {
                    font_size: FontSize::Px(9.5),
                    ..default()
                },
                TextColor(DIM),
                LetterSpacing::Px(0.6),
            ),
        ],
    )
}

/// The console's three bays: the picture of what is highlighted, the hunt's
/// account, and then the dossier.
fn panels(assets: &AssetServer) -> impl Bundle {
    (
        Node {
            width: percent(100),
            flex_grow: 1.0,
            flex_basis: px(0),
            flex_direction: FlexDirection::Row,
            column_gap: px(8),
            min_height: px(0),
            ..default()
        },
        children![
            bay("VIEW", 0.94, view_body(assets)),
            bay("ACCOUNT", 0.82, account_body()),
            bay("INFO", 1.34, info_body()),
        ],
    )
}

/// A bay of the console: a well with a raised, lettered bar across it.
fn bay(label: &'static str, grow: f32, body: impl Bundle) -> impl Bundle {
    (
        Node {
            flex_grow: grow,
            flex_basis: px(0),
            flex_direction: FlexDirection::Column,
            border: UiRect::all(px(3)),
            border_radius: BorderRadius::all(px(3)),
            min_height: px(0),
            overflow: Overflow::clip(),
            ..default()
        },
        BackgroundColor(WELL),
        BorderColor::all(FRAME),
        children![bar(label), body],
    )
}

/// The lettered bar of a bay.
fn bar(label: &'static str) -> impl Bundle {
    (
        Node {
            width: percent(100),
            height: px(34),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            border: UiRect::bottom(px(2)),
            ..default()
        },
        BackgroundColor(PLATE),
        BorderColor::all(DARK),
        children![(
            Text::new(label),
            TextFont {
                font: FontSource::serif(),
                font_size: FontSize::Px(19.0),
                ..default()
            },
            TextColor(INK),
            LetterSpacing::Px(1.6),
        )],
    )
}

/// The framed picture: the sunken well of the VIEW bay.
fn view_body(assets: &AssetServer) -> impl Bundle {
    (
        Node {
            flex_grow: 1.0,
            padding: UiRect::all(px(10)),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            overflow: Overflow::clip(),
            ..default()
        },
        children![(
            PhotoFrame,
            Node {
                height: percent(100),
                max_height: px(300),
                max_width: percent(100),
                aspect_ratio: Some(PORTRAIT),
                border: UiRect::all(px(2)),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                overflow: Overflow::clip(),
                ..default()
            },
            BackgroundColor(Color::srgb(0.20, 0.21, 0.13)),
            BorderColor::all(DARK),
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

/// What the hunt pays and what it costs — the console's two counters.
fn account_body() -> impl Bundle {
    (
        Node {
            flex_grow: 1.0,
            flex_direction: FlexDirection::Column,
            padding: UiRect::all(px(14)),
            row_gap: px(10),
            ..default()
        },
        children![
            (
                Node {
                    width: percent(100),
                    flex_direction: FlexDirection::Row,
                    column_gap: px(10),
                    ..default()
                },
                children![
                    counter(Field::Credits, "CREDITS"),
                    counter(Field::Factor, "POINTS"),
                ],
            ),
            theme::spacer(),
            (
                Text::new("A licence is bought on the row that needs one."),
                TextFont {
                    font_size: FontSize::Px(9.5),
                    ..default()
                },
                TextColor(Color::srgba(0.69, 0.69, 0.51, 0.75)),
            ),
        ],
    )
}

/// One of the account's counters: a label over a sunken number.
fn counter(field: Field, label: &'static str) -> impl Bundle {
    (
        Node {
            flex_grow: 1.0,
            flex_basis: px(0),
            flex_direction: FlexDirection::Column,
            row_gap: px(4),
            ..default()
        },
        children![
            (
                Text::new(label),
                TextFont {
                    font_size: FontSize::Px(9.0),
                    ..default()
                },
                TextColor(DIM),
                LetterSpacing::Px(1.2),
            ),
            (
                Node {
                    width: percent(100),
                    height: px(48),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    border: UiRect::all(px(2)),
                    ..default()
                },
                BackgroundColor(Color::srgb(0.22, 0.23, 0.14)),
                BorderColor::all(DARK),
                children![(
                    field,
                    Text::new(""),
                    TextFont {
                        font: FontSource::serif(),
                        font_size: FontSize::Px(24.0),
                        ..default()
                    },
                    TextColor(INK),
                )],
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
            padding: UiRect::axes(px(15), px(11)),
            row_gap: px(4),
            overflow: Overflow::clip(),
            ..default()
        },
        children![
            (
                Field::ItemName,
                Text::new(""),
                TextFont {
                    font: FontSource::serif(),
                    font_size: FontSize::Px(23.0),
                    ..default()
                },
                TextColor(INK),
                LetterSpacing::Px(0.4),
            ),
            (
                Field::ItemMeta,
                Text::new(""),
                TextFont {
                    font_size: FontSize::Px(10.0),
                    ..default()
                },
                TextColor(DIM),
            ),
            rule(),
            (
                Field::ItemBlurb,
                Text::new(""),
                TextFont {
                    font: FontSource::serif(),
                    font_size: FontSize::Px(12.5),
                    ..default()
                },
                TextColor(Color::srgba(0.89, 0.88, 0.70, 0.82)),
                Node {
                    max_width: px(760),
                    ..default()
                },
            ),
            theme::spacer(),
            (
                Field::TimeNote,
                Text::new(""),
                TextFont {
                    font_size: FontSize::Px(9.5),
                    ..default()
                },
                TextColor(Color::srgba(0.69, 0.69, 0.51, 0.70)),
            ),
        ],
    )
}

/// A rule drawn into the plate rather than painted on it.
fn rule() -> impl Bundle {
    (
        Node {
            width: percent(100),
            height: px(1),
            margin: UiRect::vertical(px(4)),
            ..default()
        },
        BackgroundColor(Color::srgba(0.20, 0.21, 0.13, 0.85)),
    )
}

/// The strip between the bays and the lists: the hunt's time at the left, the
/// two hunting modes at the right, as the console's own bar.
fn switches() -> impl Bundle {
    (
        Node {
            width: percent(100),
            height: px(34),
            flex_direction: FlexDirection::Row,
            align_items: AlignItems::Center,
            border: UiRect::vertical(px(2)),
            padding: UiRect::horizontal(px(12)),
            ..default()
        },
        BackgroundColor(PLATE),
        BorderColor::all(DARK),
        children![
            tag("DAWN", ToggleKind::Time(0)),
            tag("DAY", ToggleKind::Time(1)),
            tag("NIGHT", ToggleKind::Time(2)),
            theme::spacer(),
            tag("TRANQUILIZER", ToggleKind::Tranq),
            tag("OBSERVER MODE", ToggleKind::Observer),
        ],
    )
}

/// One switch of the strip: a raised plate cut into the bar, its legend carved
/// on it, lit and lifted while it is on.
fn tag(label: &'static str, kind: ToggleKind) -> impl Bundle {
    (
        Button,
        Hovered::default(),
        Toggle(kind),
        Node {
            height: px(28),
            margin: UiRect::vertical(px(3)),
            padding: UiRect::horizontal(px(15)),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            border: UiRect::all(px(2)),
            border_radius: BorderRadius::all(px(3)),
            ..default()
        },
        BackgroundColor(WELL),
        BorderColor::all(DARK),
        children![(
            TagLabel,
            Text::new(label),
            TextFont {
                font: FontSource::serif(),
                font_size: FontSize::Px(11.5),
                ..default()
            },
            TextColor(DIM),
            LetterSpacing::Px(1.0),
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

/// The console's four selection panels, side by side.
fn columns(assets: &AssetServer) -> impl Bundle {
    (
        Node {
            width: percent(100),
            flex_grow: 1.0,
            flex_basis: px(0),
            flex_direction: FlexDirection::Row,
            column_gap: px(8),
            min_height: px(0),
            overflow: Overflow::clip(),
            ..default()
        },
        children![
            column(assets, Column::Location, 1.10),
            column(assets, Column::Dinosaur, 1.04),
            column(assets, Column::Weapon, 0.96),
            column(assets, Column::Equipment, 0.98),
        ],
    )
}

/// A selection panel: a lettered bar, and the list scrolling under it.
fn column(_assets: &AssetServer, kind: Column, grow: f32) -> impl Bundle {
    let rows = kind.rows();
    let count = rows.len();
    (
        ColumnPanel(kind),
        Node {
            flex_grow: grow,
            flex_basis: px(0),
            flex_direction: FlexDirection::Column,
            border: UiRect::all(px(3)),
            border_radius: BorderRadius::all(px(3)),
            min_height: px(0),
            overflow: Overflow::clip(),
            ..default()
        },
        BackgroundColor(WELL),
        BorderColor::all(FRAME),
        Pickable::default(),
        children![
            list_bar(kind, count),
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
                        kind,
                        ..default()
                    },
                    ScrollPosition::default(),
                    Node {
                        width: percent(100),
                        height: percent(100),
                        flex_direction: FlexDirection::Column,
                        // The foot strip is drawn over the list's last 22 px,
                        // so the list ends above it: its last row stays
                        // reachable however long the column gets.
                        padding: UiRect {
                            left: px(2),
                            right: px(11),
                            top: px(LIST_TOP),
                            bottom: px(LIST_BOTTOM),
                        },
                        overflow: Overflow::scroll_y(),
                        ..default()
                    },
                    BackgroundColor(Color::srgba(0.06, 0.07, 0.04, 0.35)),
                    Children::spawn((
                        SpawnIter(
                            rows.into_iter()
                                .map(move |(label, note, index)| choice(kind, index, label, note))
                        ),
                        Spawn(scroll_bar()),
                    )),
                )],
            ),
            (
                Node {
                    position_type: PositionType::Absolute,
                    left: px(2),
                    right: px(2),
                    bottom: px(2),
                    height: px(22),
                    ..default()
                },
                BackgroundColor(Color::srgb(0.30, 0.31, 0.19)),
                Pickable::IGNORE,
            ),
        ],
    )
}

/// The head of a selection panel: a dial, the column's name, and its count.
fn list_bar(kind: Column, count: usize) -> impl Bundle {
    (
        Node {
            width: percent(100),
            height: px(32),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            border: UiRect::bottom(px(2)),
            ..default()
        },
        BackgroundColor(PLATE),
        BorderColor::all(DARK),
        children![
            knob(),
            (
                Text::new(kind.heading()),
                TextFont {
                    font: FontSource::serif(),
                    font_size: FontSize::Px(15.0),
                    ..default()
                },
                TextColor(INK),
                LetterSpacing::Px(1.4),
            ),
            (
                Node {
                    position_type: PositionType::Absolute,
                    right: px(10),
                    top: px(9),
                    ..default()
                },
                children![(
                    Text::new(count.to_string()),
                    TextFont {
                        font_size: FontSize::Px(9.5),
                        ..default()
                    },
                    TextColor(DIM),
                )],
            ),
        ],
    )
}

/// The little dial the console sets into the corner of each list bar.
fn knob() -> impl Bundle {
    (
        Node {
            position_type: PositionType::Absolute,
            left: px(8),
            top: px(7),
            width: px(18),
            height: px(18),
            border: UiRect::all(px(2)),
            border_radius: BorderRadius::all(percent(50)),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..default()
        },
        BackgroundColor(FRAME),
        BorderColor::all(DARK),
        Pickable::IGNORE,
        children![(
            Node {
                width: px(6),
                height: px(6),
                border_radius: BorderRadius::all(percent(50)),
                ..default()
            },
            BackgroundColor(DARK),
        )],
    )
}

/// The slot the console cuts down the right of a list, and the marker in it.
fn scroll_bar() -> impl Bundle {
    (
        IgnoreScroll(BVec2::TRUE),
        Node {
            position_type: PositionType::Absolute,
            right: px(4),
            top: px(4),
            width: px(4),
            height: percent(92),
            border_radius: BorderRadius::all(px(2)),
            ..default()
        },
        BackgroundColor(Color::srgba(0.10, 0.11, 0.06, 0.75)),
        children![(
            ScrollBar,
            Node {
                width: percent(100),
                height: percent(30),
                border_radius: BorderRadius::all(px(2)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.85, 0.84, 0.62, 0.45)),
        )],
    )
}

/// A row of a list: the name, and the cost the console prints beside it.
fn choice(
    kind: Column,
    index: usize,
    label: &'static str,
    note: Option<&'static str>,
) -> impl Bundle {
    (
        Choice { kind, index },
        Pickable::default(),
        observe(
            move |_: On<PointerClick>,
                  mut selection: ResMut<HuntSelection>,
                  mut focus: ResMut<Focus>,
                  mut profile: ResMut<Profile>,
                  mut commands: Commands,
                  assets: Res<AssetServer>| {
                choose(
                    kind,
                    index,
                    &mut selection,
                    &mut focus,
                    &mut profile,
                    &mut commands,
                    &assets,
                );
            },
        ),
        Node {
            width: percent(100),
            height: px(ROW),
            flex_shrink: 0.0,
            justify_content: JustifyContent::SpaceBetween,
            align_items: AlignItems::Center,
            padding: UiRect::horizontal(px(8)),
            column_gap: px(6),
            border: UiRect::left(px(2)),
            ..default()
        },
        BackgroundColor(Color::NONE),
        BorderColor::all(Color::NONE),
        children![
            (
                RowLabel,
                Text::new(label),
                TextFont {
                    font: FontSource::serif(),
                    font_size: FontSize::Px(12.5),
                    ..default()
                },
                TextColor(INK),
            ),
            (
                RowNote,
                Text::new(note.unwrap_or("")),
                TextFont {
                    font_size: FontSize::Px(9.5),
                    ..default()
                },
                TextColor(DIM),
            ),
        ],
    )
}

/// One of the console's two foot plates.
fn foot_plate(label: &'static str, filled: bool) -> impl Bundle {
    (
        Button,
        Hovered::default(),
        PlateButton { filled },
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

/// A foot button that remembers whether it is the filled one.
#[derive(Component, Clone, Copy)]
pub struct PlateButton {
    pub filled: bool,
}

/// Raises a foot plate under the pointer, as the console's own buttons lift.
pub fn paint_buttons(
    mut buttons: Query<(&PlateButton, &Hovered, &mut BackgroundColor, &mut BorderColor)>,
) {
    for (button, hovered, mut background, mut border) in &mut buttons {
        let hot = hovered.get();
        background.0 = if hot {
            if button.filled {
                Color::srgb(0.68, 0.68, 0.45)
            } else {
                Color::srgb(0.60, 0.60, 0.40)
            }
        } else {
            FRAME
        };
        border.set_all(if hot { INK } else { DARK });
    }
}

/// The plates along the bottom: back to the title, and into the hunt.
fn footer() -> impl Bundle {
    (
        Node {
            width: percent(100),
            height: px(50),
            justify_content: JustifyContent::SpaceBetween,
            align_items: AlignItems::Center,
            // The frame's bolts are 30 px across in the corners; the plates
            // sit clear of them rather than under them.
            padding: UiRect::horizontal(px(40)),
            ..default()
        },
        children![
            (
                foot_plate("«   BACK", false),
                observe(|_: On<Activate>, mut next: ResMut<NextState<Screen>>| {
                    next.set(Screen::MainMenu);
                }),
            ),
            (
                Node {
                    flex_grow: 1.0,
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    ..default()
                },
                children![(
                    Field::Summary,
                    Text::new(""),
                    TextFont {
                        font_size: FontSize::Px(10.5),
                        ..default()
                    },
                    TextColor(Color::srgba(0.69, 0.69, 0.51, 0.85)),
                )],
            ),
            (
                foot_plate("HUNT   »", true),
                observe(
                    |_: On<Activate>,
                     mut next: ResMut<NextState<Screen>>,
                     mut profile: ResMut<Profile>| {
                        profile.hunts += 1;
                        profile.save();
                        // The reel runs first; the hunt opens when it is done.
                        next.set(Screen::Loading);
                    },
                ),
            ),
        ],
    )
}

/// Picks a row: what a click on any row of any column does.
fn choose(
    kind: Column,
    index: usize,
    selection: &mut HuntSelection,
    focus: &mut Focus,
    profile: &mut Profile,
    commands: &mut Commands,
    assets: &AssetServer,
) {
    theme::play_click(commands, assets);
    *focus = Focus { column: kind, row: index };
    // A locked row buys its licence on the click that would have chosen it,
    // which is how the phones' shop worked; the account panel shows what is
    // left afterwards.
    let licensed = match licence(kind, index) {
        Some(licence) => profile.holds(licence) || profile.buy(licence),
        None => true,
    };
    if !licensed {
        return;
    }
    match kind {
        Column::Location => {
            selection.area = index;
            // An Ice Age animal is off a Jurassic island's list; anything
            // else stays chosen whatever the island's grade or game.
            let area = selection.area();
            if !area.allows_quarry(selection.target) {
                selection.target = (0..content::HUNTABLE)
                    .find(|&species| area.allows_quarry(species))
                    .unwrap_or(selection.target);
            }
        }
        Column::Dinosaur => {
            if selection.area().allows_quarry(index) {
                selection.target = index;
            }
        }
        // The weapons column is a list a hunter can tick several of: the row
        // ticked last is the one that comes up first.
        Column::Weapon => selection.pack(index),
        Column::Equipment => {
            let on = !selection.equipped(index);
            selection.equipment[index] = on;
        }
    }
}

/// The row under the pointer, worked out from the cursor's own position.
///
/// The lists answer to the pointer through the column they sit in rather than
/// through a widget per row: one hit test for the whole column, so a click
/// cannot be lost between a row and the panel behind it.
#[derive(Resource, Default)]
pub struct Hover {
    pub column: Option<Column>,
    pub row: Option<usize>,
}

pub fn track_hover(
    window: Query<&Window>,
    mut hover: ResMut<Hover>,
    rows: Query<(&Choice, &ComputedNode, &UiGlobalTransform)>,
) {
    let cursor = window.single().ok().and_then(|window| window.cursor_position());
    let mut found = Hover::default();
    if let Some(cursor) = cursor {
        for (choice, computed, transform) in &rows {
            // Hidden rows (a column scrolled off screen) are clipped away, so
            // only the ones actually inside their window can be under it.
            if computed.contains_point(*transform, cursor) {
                found.column = Some(choice.kind);
                found.row = Some(choice.index);
            }
        }
    }
    *hover = found;
}

/// A row of a selection column.
#[derive(Component, Clone, Copy)]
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

/// A column's scroll state; `offset` is in pixels from the top of its content.
#[derive(Component, Default)]
pub struct ScrollList {
    pub offset: f32,
    rows: usize,
    /// Which column this list belongs to, so the wheel can find it.
    kind: Column,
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
    /// The account's credit balance.
    Credits,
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
    profile: Res<Profile>,
    hover: Res<Hover>,
    mut rows: Query<(Entity, &Choice, &mut BackgroundColor, &mut BorderColor), Without<ColumnPanel>>,
    mut labels: Query<(&ChildOf, &mut TextColor), (With<RowLabel>, Without<RowNote>)>,
    mut notes: Query<(&ChildOf, &mut Text, &mut TextColor), (With<RowNote>, Without<RowLabel>)>,
    mut columns: Query<(&ColumnPanel, &mut BorderColor), Without<Choice>>,
) {
    // Selected rows come out accented and carry a bar down their left edge;
    // every other row keeps a faint stripe so the eye can follow a line across
    // the list. A row the account does not hold yet stays dim under its price.
    let mut lit: HashMap<Entity, (bool, bool, bool, Option<String>)> = HashMap::new();
    for (entity, choice, mut background, mut border) in &mut rows {
        let selected = match choice.kind {
            Column::Location => choice.index == selection.area,
            Column::Dinosaur => choice.index == selection.target,
            Column::Weapon => selection.weapons[choice.index],
            Column::Equipment => selection.equipped(choice.index),
        };
        // Every packed weapon is lit; the one that comes up first reads brighter.
        let first = choice.kind == Column::Weapon && choice.index == selection.primary();
        let licence = licence(choice.kind, choice.index);
        let off_island =
            choice.kind == Column::Dinosaur && !selection.area().allows_quarry(choice.index);
        let locked = off_island || licence.is_some_and(|licence| !profile.holds(licence));
        let note = match (choice.kind, licence) {
            (Column::Dinosaur, _) if off_island => Some("not on this island".to_string()),
            (Column::Equipment, _) => Some(
                content::EQUIPMENT[choice.index.min(content::EQUIPMENT.len() - 1)]
                    .note
                    .to_string(),
            ),
            (_, Some(licence)) if locked => Some(licence.cost_label()),
            _ => None,
        };
        let hovered = hover.column == Some(choice.kind) && hover.row == Some(choice.index);
        let stripe = choice.index % 2 == 1;
        background.0 = if locked {
            Color::srgba(0.05, 0.06, 0.03, 0.30)
        } else if first {
            Color::srgba(0.90, 0.88, 0.62, 0.20)
        } else if selected {
            Color::srgba(0.90, 0.88, 0.62, 0.13)
        } else if hovered {
            Color::srgba(0.90, 0.88, 0.62, 0.09)
        } else if stripe {
            Color::srgba(0.0, 0.0, 0.0, 0.06)
        } else {
            Color::NONE
        };
        border.set_all(if selected && !locked {
            INK
        } else if hovered && !locked {
            Color::srgba(0.89, 0.88, 0.70, 0.45)
        } else {
            Color::NONE
        });
        lit.insert(entity, (selected, hovered, locked, note));
    }

    for (parent, mut colour) in &mut labels {
        let (selected, hovered, locked, _) = lit
            .get(&parent.parent())
            .cloned()
            .unwrap_or((false, false, false, None));
        colour.0 = if locked {
            Color::srgba(0.69, 0.69, 0.51, 0.55)
        } else if selected {
            Color::srgb(0.98, 0.97, 0.82)
        } else if hovered {
            INK
        } else {
            Color::srgba(0.89, 0.88, 0.70, 0.92)
        };
    }

    for (parent, mut text, mut colour) in &mut notes {
        let (selected, _, locked, note) = lit
            .get(&parent.parent())
            .cloned()
            .unwrap_or((false, false, false, None));
        let value = note.unwrap_or_default();
        if text.0 != value {
            text.0 = value;
        }
        colour.0 = if selected {
            Color::srgb(0.96, 0.95, 0.78)
        } else if locked {
            Color::srgba(0.88, 0.87, 0.68, 0.70)
        } else {
            Color::srgba(0.69, 0.69, 0.51, 0.90)
        };
    }

    for (panel, mut border) in &mut columns {
        border.set_all(if panel.0 == focus.column {
            INK
        } else {
            FRAME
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
        let         hovered = hovered.get();
        // Each switch is a plate cut into the bar: lit and lifted while on,
        // warmed a step under the pointer, and sunk in the well otherwise.
        background.0 = if on {
            FRAME
        } else if hovered {
            Color::srgb(0.36, 0.37, 0.24)
        } else {
            WELL
        };
        border.set_all(if on {
            INK
        } else if hovered {
            Color::srgb(0.72, 0.72, 0.50)
        } else {
            DARK
        });
        lit.insert(entity, (on, hovered));
    }

    for (parent, mut colour) in &mut labels {
        let (on, hovered) = lit
            .get(&parent.parent())
            .copied()
            .unwrap_or((false, false));
        colour.0 = if on {
            INK
        } else if hovered {
            Color::srgb(0.82, 0.82, 0.62)
        } else {
            DIM
        };
    }
}

/// The wheel scrolls whichever column the pointer is over. With the pointer
/// anywhere else on the console it scrolls the focused column, so a long list
/// can be wheeled through without having to find its slot first.
pub fn scroll(
    mut wheel: MessageReader<MouseWheel>,
    window: Query<&Window>,
    focus: Res<Focus>,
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
    let over = cursor.and_then(|cursor| {
        lists
            .iter()
            .find(|(_, _, computed, transform, _)| computed.contains_point(**transform, cursor))
            .map(|(_, list, _, _, _)| list.kind)
    });
    let target = over.unwrap_or(focus.column);

    for (entity, mut list, computed, transform, mut position) in &mut lists {
        let scale = computed.inverse_scale_factor;
        let size = computed.size() * scale;
        // The layout knows the content's own height; the row count is the
        // fallback for the frame before it has measured anything.
        let content = (computed.content_size.y * scale).max(list.rows as f32 * ROW + 4.0);
        let max = (content - size.y).max(0.0);

        let _ = transform;
        if turned && max > 0.5 && list.kind == target {
            list.offset = (list.offset - notches * NOTCH).clamp(0.0, max);
        }
        // A row the console has just focused has to be on screen: a bay holds
        // more than it can show — thirty-five dinosaurs in a window of a dozen
        // — and the focus can move without the wheel or a click on the row, as
        // the setup scenario does when it is pointed at a species.
        if focus.is_changed() && list.kind == focus.column {
            let top = LIST_TOP + focus.row as f32 * ROW;
            let bottom = top + ROW;
            if top < list.offset {
                list.offset = top;
            } else if bottom > list.offset + size.y - LIST_BOTTOM {
                list.offset = bottom - (size.y - LIST_BOTTOM);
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
                colour.0 = if max > 0.5 {
                    Color::srgba(0.85, 0.84, 0.62, 0.45)
                } else {
                    Color::NONE
                };
            }
        }
    }
}

/// Fills the photo, the account and the dossier from the current selection.
pub fn refresh(
    selection: Res<HuntSelection>,
    focus: Res<Focus>,
    profile: Res<Profile>,
    assets: Res<AssetServer>,
    mut fields: Query<(&Field, &mut Text)>,
    mut photos: Query<(&mut ImageNode, &mut Node, &mut Visibility), With<Photo>>,
    mut frames: Query<&mut Node, (With<PhotoFrame>, Without<Photo>)>,
    mut last: Local<Option<Key>>,
) {
    let key = Key {
        focus: focus.column,
        row: focus.row,
        area: selection.area,
        target: selection.target,
        weapon: selection.weapon,
        weapons: selection.weapons,
        time: selection.time,
        tranq: selection.tranq,
        observer: selection.observer,
        equipment: selection.equipment,
        credits: profile.credits,
        areas: profile.areas,
        weapons_held: profile.weapons,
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
            Some(format!("ui/levels/{}.png", selection.area)),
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
            Some(format!("ui/dino/{}.png", selection.target)),
            PORTRAIT,
        ),
        Column::Weapon => (
            weapon.name.to_string(),
            format!("{}  |  {}", weapon.origin, weapon.ammo_label()),
            weapon.blurb.to_string(),
            Some(format!("ui/weapon/{}.png", selection.primary())),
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
                Some(format!(
                    "ui/equip/{}.png",
                    focus.row.min(content::EQUIPMENT.len() - 1)
                )),
                PORTRAIT,
            )
        }
    };

    // A licence the account does not hold yet says what it costs; the row it
    // sits on is where it is bought.
    let meta = match licence(focus.column, focus.row) {
        Some(licence) if !profile.holds(licence) => format!(
            "{meta}
LICENCE NOT HELD  |  {}  |  click to buy",
            licence.cost_label()
        ),
        _ => meta,
    };

    let packed = content::EQUIPMENT
        .iter()
        .enumerate()
        .filter(|(index, _)| selection.equipped(*index))
        .count();
    let loadout = selection
        .carried()
        .iter()
        .map(|&index| crate::game::armoury::weapon(index).name)
        .collect::<Vec<_>>()
        .join(" + ");
    let summary = format!(
        "{}   |   {}   |   {}   |   {}{}{}",
        area.name,
        target.name,
        loadout,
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
            Field::Credits => format!("{}", profile.credits),
            Field::Banner => format!("{}  |  {}  |  {}", area.name, time.name, target.name),
            Field::TimeNote => {
                if selection.observer {
                    format!("{}  |  {}", time.name, content::OBSERVER.note)
                } else {
                    format!("{}  |  {}", time.name, time.blurb)
                }
            }
        };
    }

    for (mut image, mut node, mut visibility) in &mut photos {
        // A gun with no painting of its own leaves the frame empty rather
        // than showing the picture of a gun it is not.
        match &picture {
            Some(path) => {
                image.image = assets.load(path.clone());
                *visibility = Visibility::Inherited;
            }
            None => *visibility = Visibility::Hidden,
        }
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
    weapons: [bool; crate::game::armoury::MAX_WEAPONS],
    time: usize,
    tranq: bool,
    observer: bool,
    equipment: [bool; content::EQUIPMENT.len()],
    credits: u32,
    areas: [bool; content::AREAS.len()],
    weapons_held: [bool; crate::game::armoury::MAX_WEAPONS],
}
