//! The trophy room's records.
//!
//! `Game.cpp`'s `AddShipTask` files every animal taken: `TrophyRoom.Body[]`
//! keeps 24 of them — the species, the animal's scale, the weapon, the score,
//! the range, the phase the room poses it in and the local date and hour — and
//! `SaveTrophy` writes the lot to `trophy0%d.sav` beside the game when the hunt
//! ends, so the lodge fills up across sessions. `PlaceTrophy` then stands one
//! animal on each of the trophy map's landing cells, which is what the room is
//! built out of.
//!
//! The port keeps the same record, plus what its own hunt adds to a kill (the
//! base value and the hunt's multiplier, whether the shot was a head hit, and
//! which accessories and switches were on), and writes it to
//! `saves/trophy01.sav` as text.

use std::fs;
use std::path::PathBuf;

use bevy::prelude::*;

/// Slots in the room, from `Body[24]` in the original.
pub const SLOTS: usize = 24;

/// One animal taken, as the lodge remembers it.
#[derive(Clone)]
pub struct Trophy {
    pub species: usize,
    /// The hunted animal's own scale, which the room keeps.
    pub scale: f32,
    pub weapon: usize,
    /// What the hunt paid, and the species' value before the hunt's modifiers.
    pub score: u32,
    pub base: u32,
    pub factor: f32,
    pub head: bool,
    /// Metres from the hunter to the animal.
    pub range: f32,
    pub tranq: bool,
    /// Whether the transport was called for the body.
    pub collected: bool,
    pub equipped: [bool; 3],
    /// The kill's local date and hour: year, month, day, hour, minute.
    pub taken: (i64, u32, u32, u32, u32),
}

/// Every record the lodge holds, in the order they were taken.
#[derive(Resource, Default)]
pub struct TrophyRoom {
    pub records: Vec<Trophy>,
}

impl TrophyRoom {
    /// Files a kill in the first free slot, which is what `AddShipTask`'s
    /// `for (t = 0; t < 23; t++)` loop finds. A full room overwrites the last
    /// slot, as the console's loop does when every slot is taken.
    pub fn add(&mut self, trophy: Trophy) -> usize {
        if self.records.len() >= SLOTS {
            self.records[SLOTS - 1] = trophy;
            SLOTS - 1
        } else {
            self.records.push(trophy);
            self.records.len() - 1
        }
    }

    pub fn remove(&mut self, slot: usize) {
        if slot < self.records.len() {
            self.records.remove(slot);
        }
    }

    pub fn save(&self) {
        let path = save_path();
        if let Some(directory) = path.parent() {
            if let Err(error) = fs::create_dir_all(directory) {
                warn!("cannot create {}: {error}", directory.display());
                return;
            }
        }
        let mut text = String::from("carnivores-bevy trophy room 1\n");
        for trophy in &self.records {
            text.push_str(&format!(
                "{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}-{}-{}|{}:{}\n",
                trophy.species,
                trophy.scale,
                trophy.weapon,
                trophy.score,
                trophy.base,
                trophy.factor,
                u8::from(trophy.head),
                trophy.range,
                u8::from(trophy.tranq),
                u8::from(trophy.collected),
                trophy
                    .equipped
                    .iter()
                    .map(|&on| if on { '1' } else { '0' })
                    .collect::<String>(),
                trophy.taken.0,
                trophy.taken.1,
                trophy.taken.2,
                trophy.taken.3,
                trophy.taken.4,
            ));
        }
        if let Err(error) = fs::write(&path, text) {
            warn!("cannot write {}: {error}", path.display());
        }
    }

    pub fn load() -> Self {
        let path = save_path();
        let Ok(text) = fs::read_to_string(&path) else {
            return Self::default();
        };
        let mut room = Self::default();
        // The header carries the format: a room written before the Ice Age
        // pistol was dropped remembers a weapon table two entries longer.
        let mut version = 1u32;
        for line in text.lines() {
            if let Some(rest) = line.strip_prefix("carnivores-bevy trophy room ") {
                version = rest.trim().parse().unwrap_or(1);
                continue;
            }
            if line.is_empty() {
                continue;
            }
            let mut fields = line.split('|');
            let mut next = || fields.next().unwrap_or_default();
            let parse = |value: &str| value.trim().parse::<f32>().unwrap_or(0.0);
            let flag = |value: &str| value.trim() == "1";
            let (Some(species), Some(scale), Some(weapon), Some(score), Some(base)) =
                (next().parse().ok(), next().parse().ok(), next().parse().ok(), next().parse().ok(), next().parse().ok())
            else {
                continue;
            };
            let factor = parse(next());
            let head = flag(next());
            let range = parse(next());
            let tranq = flag(next());
            let collected = flag(next());
            let equipped = next();
            let date = next();
            let time = next();
            let taken = match (parse_date(date), parse_time(time)) {
                (Some(date), Some(time)) => (date.0, date.1, date.2, time.0, time.1),
                _ => (0, 0, 0, 0, 0),
            };
            let mut switches = [false; 3];
            for (index, digit) in equipped.chars().take(3).enumerate() {
                switches[index] = digit == '1';
            }
            let weapon = if version < 2 {
                match weapon {
                    6 => 3,
                    7 => 6,
                    other => other,
                }
            } else {
                weapon
            };
            room.records.push(Trophy {
                species,
                scale,
                weapon,
                score,
                base,
                factor,
                head,
                range,
                tranq,
                collected,
                equipped: switches,
                taken,
            });
        }
        if !room.records.is_empty() {
            info!("trophy room: {} record(s) loaded", room.records.len());
        }
        room
    }
}

/// `SaveTrophy`'s `trophy0%d.sav`, kept out of the repository's way.
fn save_path() -> PathBuf {
    PathBuf::from("saves").join("trophy01.sav")
}

fn parse_date(text: &str) -> Option<(i64, u32, u32)> {
    let mut parts = text.split('-');
    Some((
        parts.next()?.parse().ok()?,
        parts.next()?.parse().ok()?,
        parts.next()?.parse().ok()?,
    ))
}

fn parse_time(text: &str) -> Option<(u32, u32)> {
    let mut parts = text.split(':');
    Some((parts.next()?.parse().ok()?, parts.next()?.parse().ok()?))
}

/// The local date and hour a kill is filed under. `AddShipTask` asks
/// `GetLocalTime`; the port has no timezone data, so this is UTC, as on the
/// score card.
pub fn now() -> (i64, u32, u32, u32, u32) {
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
