//! The trophy plate: the card the console raises after a kill.
//!
//! `Game.cpp` sets `TrophyTime = 20 * 1000` and `TrophyBody` when a hunted
//! animal drops, and `Hunt2.cpp` draws `MENU/TROPHY_G.TGA` at the foot of the
//! screen for that long — `x0 = VideoCX - W / 2`, `y0 = WinH - H - 12` — with
//! `DrawTrophyText` writing the name, weight, weapon, score, range and the date
//! and time over it in two columns of grey labels and cyan values.
//!
//! This keeps that card and its layout, but not its fixed five lines: the
//! record is a list of rows of cells, so the port can print what the console
//! never had — a tranquilizer's quarter, an accessory's percentage, a head hit,
//! whether the transport is on its way — and the plate grows to fit. It is
//! nine-sliced for that reason, so the stone border stays the size it was
//! painted while the middle stretches. The trophy room prints the same rows, in
//! the console's own five-line form, on `MENU/TROPHY.TGA`.

use bevy::prelude::*;
use bevy::sprite::{BorderRect, SliceScaleMode, TextureSlicer};
use bevy::ui::widget::NodeImageMode;

use crate::content;
use crate::game::trophies::{Trophy, TrophyRoom};
use crate::game::HuntWorld;

/// `TrophyTime = 20 * 1000`.
const SHOWN: f32 = 20.0;
/// A 16-pixel line of the console's small font, in the port's 720-line space.
const LINE: f32 = 24.0;
/// `DrawTrophyText` starts at `x0 + 16, y0 + 18`.
const PAD_X: f32 = 24.0;
const PAD_Y: f32 = 26.0;
/// The plate is 210 x 106 at the original 480 lines. The port's record runs
/// longer than the console's five lines, so the plate is wider than the
/// console's and grows downwards as rows are added.
const PLATE_W: f32 = 370.0;
const PLATE_H: f32 = 159.0;
/// The console's two inks, straight from `STTextOut`'s BGR words.
const LABEL: Color = Color::srgb(0.75, 0.75, 0.75);
const VALUE: Color = srgb_u8(0x00, 0xBF, 0xBF);

/// The card on screen, and the record it prints.
#[derive(Resource, Default)]
pub struct TrophyCard {
    rows: Vec<Row>,
    /// Seconds left on the plate.
    timer: f32,
    /// A record arrived and the plate has not been built for it yet.
    fresh: bool,
}

/// One line of the plate: one or more label-and-value cells side by side, the
/// way `DrawTrophyText` pairs weight with length and date with time.
pub struct Row {
    cells: Vec<Cell>,
}

struct Cell {
    label: String,
    value: String,
    tint: Tint,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tint {
    /// The console's cyan.
    Value,
    /// Points on the hunter's side, such as the tranquilizer's quarter.
    Good,
    /// Points given up for an accessory.
    Cost,
    /// A remark, such as the transport being called.
    Note,
}

/// Marks the card on screen, so a new kill can replace it.
#[derive(Component)]
pub struct TrophyPlate;

/// Files a kill in the room and raises the plate for it. Called from the shot.
pub fn record(room: &mut TrophyRoom, card: &mut TrophyCard, trophy: Trophy) {
    room.add(trophy.clone());
    room.save();
    card.rows = rows(&trophy);
    card.timer = SHOWN;
    card.fresh = true;
}

/// The console's five lines, as `DrawTrophyText` prints them.
pub fn core_rows(trophy: &Trophy) -> Vec<Row> {
    let info = &content::SPECIES[trophy.species];
    let weapon = &content::WEAPONS[trophy.weapon];
    let mut rows = Vec::with_capacity(5);

    rows.push(Row::one("Name: ", info.name, Tint::Value));
    if info.mass > 0.0 {
        let mut size = Row::one("Weight: ", format!("{:.2}T", info.mass), Tint::Value);
        size.push("Danger: ", danger(info), Tint::Value);
        rows.push(size);
    }
    let mut facts = Row::one("Weapon: ", weapon.name, Tint::Value);
    facts.push("Range of kill: ", format!("{:.1}m", trophy.range), Tint::Value);
    rows.push(facts);
    let mut score = Row::one("Score: ", trophy.score.to_string(), Tint::Value);
    // The console prints the score alone; the port's hunt multiplies it, so the
    // plate shows the sum as well as the result.
    score.push(
        "Base: ",
        format!("{} x{:.2}", trophy.base, trophy.factor),
        Tint::Note,
    );
    rows.push(score);
    let (year, month, day, hour, minute) = trophy.taken;
    let mut stamp = Row::one("Date: ", format!("{day:02}.{month:02}.{year}"), Tint::Note);
    stamp.push("Time: ", format!("{hour:02}:{minute:02}"), Tint::Note);
    rows.push(stamp);

    rows
}

/// The whole card: the console's lines and what the port's hunt adds to them.
pub fn rows(trophy: &Trophy) -> Vec<Row> {
    let mut rows = core_rows(trophy);

    if trophy.head {
        rows.push(Row::one("Head shot: ", "x2", Tint::Good));
    }
    if trophy.tranq {
        rows.push(Row::one(
            "Tranquilizer: ",
            format!("+{}%", percent_mark(content::TRANQUILIZER.score)),
            Tint::Good,
        ));
    }
    for (index, equipment) in content::EQUIPMENT.iter().enumerate() {
        if !trophy.equipped.get(index).copied().unwrap_or(false) {
            continue;
        }
        let tint = if equipment.score < 1.0 {
            Tint::Cost
        } else {
            Tint::Note
        };
        rows.push(Row::one(
            format!("{}: ", equipment.name),
            equipment.note,
            tint,
        ));
    }
    rows.push(Row::one(
        "Transport: ",
        if trophy.collected {
            "called".to_string()
        } else if trophy.tranq {
            "not called, drug used".to_string()
        } else {
            "not called".to_string()
        },
        Tint::Note,
    ));

    rows
}

/// Raises the plate for a fresh record and takes it down when the console would.
pub fn present(
    time: Res<Time>,
    mut commands: Commands,
    assets: Res<AssetServer>,
    mut card: ResMut<TrophyCard>,
    plates: Query<Entity, With<TrophyPlate>>,
) {
    if card.fresh {
        card.fresh = false;
        for entity in &plates {
            commands.entity(entity).despawn();
        }
        if !card.rows.is_empty() {
            spawn(&mut commands, &assets, &card.rows);
        }
    }

    if card.timer > 0.0 {
        card.timer = (card.timer - time.delta_secs()).max(0.0);
        if card.timer == 0.0 {
            for entity in &plates {
                commands.entity(entity).despawn();
            }
        }
    }
}

fn spawn(commands: &mut Commands, assets: &AssetServer, rows: &[Row]) {
    commands.spawn((
        HuntWorld,
        TrophyPlate,
        Node {
            position_type: PositionType::Absolute,
            // `y0 = WinH - H - 12`, and the plate is centred on `VideoCX`.
            bottom: Val::Vh(12.0 * 100.0 / 720.0),
            width: percent(100),
            justify_content: JustifyContent::Center,
            ..default()
        },
        children![(
            // The plate itself, sized to the record; the image is a layer
            // behind the text rather than the text's own box, so the padding
            // stays inside the painted frame.
            Node {
                width: px(PLATE_W),
                min_height: px(PLATE_H),
                ..default()
            },
            children![
                (
                    ImageNode {
                        image: assets.load("ui/hud/trophy_g.png"),
                        image_mode: NodeImageMode::Sliced(TextureSlicer {
                            border: BorderRect::all(12.0),
                            center_scale_mode: SliceScaleMode::Stretch,
                            sides_scale_mode: SliceScaleMode::Stretch,
                            max_corner_scale: 2.0,
                        }),
                        ..default()
                    },
                    Node {
                        position_type: PositionType::Absolute,
                        left: px(0),
                        top: px(0),
                        width: percent(100),
                        height: percent(100),
                        ..default()
                    },
                ),
                (
                    Node {
                        width: percent(100),
                        flex_direction: FlexDirection::Column,
                        justify_content: JustifyContent::Center,
                        row_gap: px(2),
                        padding: UiRect::axes(px(PAD_X), px(PAD_Y)),
                        ..default()
                    },
                    children![rows_ui(rows, 12.0, LINE)],
                ),
            ],
        )],
    ));
}

/// The record as a column of lines, so the score card and the trophy room print
/// the same thing with their own type sizes.
pub fn rows_ui(rows: &[Row], font: f32, line: f32) -> impl Bundle {
    let mut lines = Vec::with_capacity(rows.len());
    for row in rows {
        let mut cells = Vec::with_capacity(row.cells.len());
        for cell in &row.cells {
            cells.push((
                Node {
                    column_gap: px(4),
                    ..default()
                },
                children![
                    (
                        Text::new(cell.label.clone()),
                        TextFont {
                            font_size: FontSize::Px(font),
                            ..default()
                        },
                        TextColor(LABEL),
                    ),
                    (
                        Text::new(cell.value.clone()),
                        TextFont {
                            font_size: FontSize::Px(font),
                            ..default()
                        },
                        TextColor(tint(cell.tint)),
                    ),
                ],
            ));
        }
        lines.push((
            Node {
                width: percent(100),
                min_height: px(line),
                column_gap: px(16),
                flex_wrap: FlexWrap::Wrap,
                align_items: AlignItems::Center,
                ..default()
            },
            Children::spawn(SpawnIter(cells.into_iter())),
        ));
    }
    (
        Node {
            width: percent(100),
            flex_direction: FlexDirection::Column,
            row_gap: px(2),
            ..default()
        },
        Children::spawn(SpawnIter(lines.into_iter())),
    )
}

fn danger(info: &content::Species) -> &'static str {
    match info.danger {
        content::Danger::Harmless => "Harmless",
        content::Danger::DangerousIfWounded => "Dangerous if wounded",
        content::Danger::ExtremelyDangerous => "Extremely dangerous",
    }
}

impl Row {
    fn one(label: impl Into<String>, value: impl Into<String>, tint: Tint) -> Self {
        Self {
            cells: vec![Cell {
                label: label.into(),
                value: value.into(),
                tint,
            }],
        }
    }

    fn push(&mut self, label: impl Into<String>, value: impl Into<String>, tint: Tint) {
        self.cells.push(Cell {
            label: label.into(),
            value: value.into(),
            tint,
        });
    }
}

fn tint(tint: Tint) -> Color {
    match tint {
        Tint::Value => VALUE,
        Tint::Good => Color::srgb(0.52, 0.83, 0.49),
        Tint::Cost => Color::srgb(0.87, 0.52, 0.44),
        Tint::Note => Color::srgb(0.66, 0.66, 0.62),
    }
}

fn percent_mark(factor: f32) -> u32 {
    ((factor - 1.0) * 100.0).round().abs() as u32
}

const fn srgb_u8(r: u8, g: u8, b: u8) -> Color {
    Color::srgb(r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0)
}
