//! The trophy card: the record the console raises after a kill.
//!
//! `Game.cpp` sets `TrophyTime = 20 * 1000` and `TrophyBody` when a hunted
//! animal drops, and `Hunt2.cpp` draws its trophy plate at the foot of the
//! screen for that long — `x0 = VideoCX - W / 2`, `y0 = WinH - H - 12` — with
//! `DrawTrophyText` writing grey labels and cyan values over it, five lines in
//! all: name, weight, weapon and score, range of kill, date and time.
//!
//! That plate is a 210 x 106 stone bitmap painted for a 480-line screen. The
//! port draws its own instead: the console's tablet shape — a bevelled stone
//! frame around a flat blue-grey face — but as a UI panel, so the frame stays
//! sharp at any resolution rather than blurring as the bitmap is stretched into
//! a widescreen frame. The card prints the console's five lines and nothing
//! else: a hunt's modifiers and whether the transport is coming are the port's
//! own accounting, and the kill sheet is not where a hunter wants them.
//!
//! The trophy room prints the same five lines, through [`rows_ui`], on its own
//! plate.

use bevy::prelude::*;

use crate::content;
use crate::game::progress::Profile;
use crate::game::trophies::{Trophy, TrophyRoom};
use crate::game::HuntWorld;

/// `TrophyTime = 20 * 1000`.
const SHOWN: f32 = 20.0;
/// A 16-pixel line of the console's small font at 480 lines, in the port's
/// 720-line space.
const LINE: f32 = 24.0;
/// The plaque is `TrophyPic`'s 210 x 106 at 480 lines, at the port's 720.
const PLATE_W: f32 = 315.0;
const PLATE_H: f32 = 159.0;
/// How much of the plate the frame takes on each side: a two-pixel dark edge
/// and a four-pixel band of lighter stone.
const FRAME: f32 = 6.0;
/// `DrawTrophyText` starts at `x0 + 14, y0 + 18` at 480 lines, which is 21 and
/// 27 in the port's space.
const PAD_X: f32 = 21.0;
/// The console's two inks, straight from `ddTextOut`'s BGR words.
const LABEL: Color = srgb_u8(0xBF, 0xBF, 0xBF);
const VALUE: Color = srgb_u8(0x00, 0xBF, 0xBF);
/// The tablet's stone, sampled from the console's plate and evened out into
/// three flat tones: the dark edge, the lit band and the face.
const EDGE: Color = srgb_u8(0x18, 0x1E, 0x26);
const BAND: Color = srgb_u8(0x53, 0x61, 0x73);
const FACE: Color = srgb_u8(0x2C, 0x35, 0x41);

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
}

/// Marks the card on screen, so a new kill can replace it.
#[derive(Component)]
pub struct TrophyPlate;

/// Files a kill in the room, pays the account for it and raises the plate.
/// Called from the shot.
pub fn record(
    room: &mut TrophyRoom,
    card: &mut TrophyCard,
    profile: &mut Profile,
    trophy: Trophy,
) {
    room.add(trophy.clone());
    room.save();
    // The plate is raised, and the account paid, the moment the animal falls:
    // the console files the trophy there, whether or not the transport is
    // called for the body.
    profile.pay(trophy.score);
    card.rows = core_rows(&trophy);
    card.timer = SHOWN;
    card.fresh = true;
}

/// The console's five lines, as `DrawTrophyText` prints them.
pub fn core_rows(trophy: &Trophy) -> Vec<Row> {
    let info = &content::SPECIES[trophy.species];
    let weapon = crate::game::armoury::weapon(trophy.weapon);
    let (year, month, day, hour, minute) = trophy.taken;

    let weight = if info.mass > 0.0 {
        // `Mass * scale * scale`, the figure the console prints.
        format!("{:.2}T", info.mass * trophy.scale * trophy.scale)
    } else {
        "unknown".to_string()
    };
    let mut arms = Row::one("Weapon: ", weapon.name);
    arms.push("Score: ", trophy.score.to_string());
    let mut stamp = Row::one("Date: ", format!("{day:02}.{month:02}.{year}"));
    stamp.push("Time: ", format!("{hour:02}:{minute:02}"));

    vec![
        Row::one("Name: ", info.name),
        Row::one("Weight: ", weight),
        arms,
        Row::one("Range of kill: ", format!("{:.1}m", trophy.range)),
        stamp,
    ]
}

/// Raises the plate for a fresh record and takes it down when the console would.
pub fn present(
    time: Res<Time>,
    mut commands: Commands,
    mut card: ResMut<TrophyCard>,
    plates: Query<Entity, With<TrophyPlate>>,
) {
    if card.fresh {
        card.fresh = false;
        for entity in &plates {
            commands.entity(entity).despawn();
        }
        if !card.rows.is_empty() {
            spawn(&mut commands, &card.rows);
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

fn spawn(commands: &mut Commands, rows: &[Row]) {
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
        children![plaque(rows)],
    ));
}

/// The plate itself: a stone tablet with the record set inside it.
pub fn plaque(rows: &[Row]) -> impl Bundle {
    (
        Node {
            width: px(PLATE_W),
            height: px(PLATE_H),
            border: UiRect::all(px(2)),
            padding: UiRect::all(px(FRAME - 2.0)),
            border_radius: BorderRadius::all(px(5)),
            ..default()
        },
        BackgroundColor(BAND),
        BorderColor::all(EDGE),
        children![(
            // The face is sunk into the band behind a one-pixel groove, which is
            // what gives the tablet its bevel without a bitmap.
            Node {
                width: percent(100),
                height: percent(100),
                border: UiRect::all(px(1)),
                border_radius: BorderRadius::all(px(3)),
                flex_direction: FlexDirection::Column,
                justify_content: JustifyContent::Center,
                padding: UiRect::axes(px(PAD_X - FRAME), px(6)),
                ..default()
            },
            BackgroundColor(FACE),
            BorderColor::all(EDGE),
            children![rows_ui(rows, 13.0, LINE)],
        )],
    )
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
                        TextColor(VALUE),
                    ),
                ],
            ));
        }
        lines.push((
            Node {
                width: percent(100),
                min_height: px(line),
                column_gap: px(18),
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
            ..default()
        },
        Children::spawn(SpawnIter(lines.into_iter())),
    )
}

impl Row {
    fn one(label: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            cells: vec![Cell {
                label: label.into(),
                value: value.into(),
            }],
        }
    }

    fn push(&mut self, label: impl Into<String>, value: impl Into<String>) {
        self.cells.push(Cell {
            label: label.into(),
            value: value.into(),
        });
    }
}

const fn srgb_u8(r: u8, g: u8, b: u8) -> Color {
    Color::srgb(r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0)
}
