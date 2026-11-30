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
//! painted while the middle stretches.

use bevy::prelude::*;
use bevy::sprite::{BorderRect, SliceScaleMode, TextureSlicer};
use bevy::ui::widget::NodeImageMode;

use crate::content;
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

/// One kill, ready to print.
pub struct Kill {
    pub species: usize,
    pub weapon: usize,
    /// What the hunt paid for it, and the species' own value before modifiers.
    pub score: u32,
    pub base: u32,
    /// The shot took the head, which doubles the points.
    pub head: bool,
    /// Metres from the hunter to the animal.
    pub range: f32,
    /// The hunt's modifier stack (`HuntSelection::score_factor`).
    pub factor: f32,
    pub tranq: bool,
    /// Whether the transport was called for the body.
    pub collected: bool,
    pub equipped: [bool; 3],
}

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

pub struct Cell {
    label: String,
    value: String,
    tint: Tint,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Tint {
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

/// Builds the record for one kill and raises the plate. Called from the shot.
pub fn record(card: &mut TrophyCard, kill: Kill) {
    let info = &content::SPECIES[kill.species];
    let weapon = &content::WEAPONS[kill.weapon];
    let (year, month, day, hour, minute) = wall_clock();

    let mut rows = Vec::with_capacity(10);
    rows.push(Row::one("Name: ", info.name, Tint::Value));
    let mut facts = Row::one("Weapon: ", weapon.name, Tint::Value);
    facts.push("Range of kill: ", format!("{:.1}m", kill.range), Tint::Value);
    rows.push(facts);
    if info.mass > 0.0 {
        let mut size = Row::one("Weight: ", format!("{:.2}T", info.mass), Tint::Value);
        size.push(
            "Danger: ",
            match info.danger {
                content::Danger::Harmless => "Harmless".to_string(),
                content::Danger::DangerousIfWounded => "Dangerous if wounded".to_string(),
                content::Danger::ExtremelyDangerous => "Extremely dangerous".to_string(),
            },
            Tint::Value,
        );
        rows.push(size);
    }
    // The console prints the score alone; the port's hunt multiplies it, so the
    // plate shows the sum as well as the result.
    let mut score = Row::one("Score: ", kill.score.to_string(), Tint::Good);
    score.push(
        "Base: ",
        format!("{} x{:.2}", kill.base, kill.factor),
        Tint::Note,
    );
    rows.push(score);
    let mut stamp = Row::one(
        "Date: ",
        format!("{day:02}.{month:02}.{year}"),
        Tint::Note,
    );
    stamp.push("Time: ", format!("{hour:02}:{minute:02}"), Tint::Note);
    rows.push(stamp);

    // What the console never had. Each one is the same kind of row, so a later
    // addition is one more line rather than a new layout.
    if kill.head {
        rows.push(Row::one("Head shot: ", "x2", Tint::Good));
    }
    if kill.tranq {
        rows.push(Row::one(
            "Tranquilizer: ",
            format!("+{}%", percent_mark(content::TRANQUILIZER.score)),
            Tint::Good,
        ));
    }
    for (index, equipment) in content::EQUIPMENT.iter().enumerate() {
        if !kill.equipped.get(index).copied().unwrap_or(false) {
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
        if kill.collected {
            "called".to_string()
        } else if kill.tranq {
            "not called, drug used".to_string()
        } else {
            "not called".to_string()
        },
        Tint::Note,
    ));

    card.rows = rows;
    card.timer = SHOWN;
    card.fresh = true;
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
    // `DrawTrophyText` lays its lines out from the top of the plate down, so the
    // plate grows with the record instead of overlapping the last line.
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
                            font_size: FontSize::Px(12.0),
                            ..default()
                        },
                        TextColor(LABEL),
                    ),
                    (
                        Text::new(cell.value.clone()),
                        TextFont {
                            font_size: FontSize::Px(12.0),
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
                min_height: px(LINE),
                column_gap: px(16),
                flex_wrap: FlexWrap::Wrap,
                align_items: AlignItems::Center,
                ..default()
            },
            Children::spawn(SpawnIter(cells.into_iter())),
        ));
    }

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
                    Children::spawn(SpawnIter(lines.into_iter())),
                ),
            ],
        )],
    ));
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

/// The date and hour of the kill. `AddShipTask` stamps `GetLocalTime`, which
/// the port cannot reach without a timezone database, so this is UTC.
fn wall_clock() -> (i64, u32, u32, u32, u32) {
    let seconds = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|elapsed| elapsed.as_secs() as i64)
        .unwrap_or(0);
    let days = seconds.div_euclid(86_400);
    let of_day = seconds.rem_euclid(86_400);

    // Howard Hinnant's `civil_from_days`: days since 1970 to a calendar date.
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let year = yoe + era * 400 + i64::from(month <= 2);

    (
        year,
        month,
        day,
        (of_day / 3600) as u32,
        ((of_day % 3600) / 60) as u32,
    )
}

const fn srgb_u8(r: u8, g: u8, b: u8) -> Color {
    Color::srgb(r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0)
}
