//! The hunter's account: the credits earned on the islands and the licences
//! they buy.
//!
//! The phones' games are the only ones of the three that charged for a hunt:
//! `scoring_en.html` hands a new hunter fifty credits and sells every area, animal
//! and weapon before it can be used, and the strings file carries the words for
//! it (`STR_CREDITS`, `STR_COST`, `STR_LICENSE_COST`). Those prices live in the
//! game's own code, so nothing readable has them; the port draws its own curve
//! from the content it has, and says so where each price is worked out.
//!
//! The port sells islands and weapons, not animals: every dinosaur is free to
//! hunt, and the only thing that keeps one off a list is its own era — an Ice
//! Age animal stays on Ice Age ground (see `content::Area::allows_quarry`).
//!
//! The PC games never charged: Carnivores and Carnivores 2 open every island to
//! every hunter. The port keeps the phones' idea — a career that starts on one
//! island and grows — and pays for it out of the trophies, so the money a hunt
//! makes is the points the same kill would have scored.

use std::fs;
use std::path::PathBuf;

use bevy::prelude::*;

use crate::content;

/// Credits the account is paid for every point a trophy scores.
pub const CREDITS_PER_POINT: u32 = 10;

/// One thing that can be licensed: an island or a weapon.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Licence {
    Area(usize),
    Weapon(usize),
}

impl Licence {
    /// What the licence costs, in credits.
    ///
    /// Islands climb with the game they came from and the grade their own
    /// manual gives them — Carnivores' tour is the first leg, so its expert
    /// island is cheaper than an Ice Age novice one. The Carnivores 2 and Ice
    /// Age islands have no stated grade in the files the port reads, so they
    /// rank by where they sit in their game's list, which is the order the
    /// console offered them in.
    pub fn price(self) -> u32 {
        match self {
            Licence::Area(index) => {
                let area = &content::AREAS[index.min(content::AREAS.len() - 1)];
                let game = match area.origin {
                    "Carnivores" => 1,
                    "Carnivores 2" => 2,
                    _ => 3,
                };
                let grade = match area.difficulty {
                    Some(content::Difficulty::Novice) => 1,
                    Some(content::Difficulty::Advanced) => 2,
                    Some(content::Difficulty::Expert) => 3,
                    // Ungraded: the port ranks it by its place in its own
                    // game's list, which is the order the console offered.
                    None => {
                        let first = content::AREAS
                            .iter()
                            .position(|other| other.origin == area.origin)
                            .unwrap_or(0);
                        let span = content::AREAS
                            .iter()
                            .filter(|other| other.origin == area.origin)
                            .count()
                            .saturating_sub(1)
                            .max(1);
                        1 + (index.saturating_sub(first) * 2 / span) as u32
                    }
                };
                100 * game * grade
            }
            Licence::Weapon(index) => {
                let power = crate::game::armoury::power(index);
                (power * power * 120.0).round() as u32
            }
        }
    }

    /// The line the account prints for something not yet licensed.
    pub fn cost_label(self) -> String {
        format!("{} CR", self.price())
    }
}

/// Credits, licences and the career behind them, kept across sessions in
/// `saves/profile.sav`.
#[derive(Resource)]
pub struct Profile {
    pub credits: u32,
    /// Every credit ever paid in.
    pub earned: u32,
    /// Hunts that have been flown.
    pub hunts: u32,
    pub areas: [bool; content::AREAS.len()],
    pub weapons: [bool; crate::game::armoury::MAX_WEAPONS],
}

impl Default for Profile {
    /// A new hunter: Carnivores' first island and the 9mm pistol. The shotgun
    /// beside it is the first licence bought; every animal is free.
    fn default() -> Self {
        let mut areas = [false; content::AREAS.len()];
        areas[0] = true;
        let mut weapons = [false; crate::game::armoury::MAX_WEAPONS];
        weapons[content::STARTER_WEAPON] = true;
        Self {
            credits: 0,
            earned: 0,
            hunts: 0,
            areas,
            weapons,
        }
    }
}

impl Profile {
    pub fn holds(&self, licence: Licence) -> bool {
        match licence {
            Licence::Area(index) => self.areas.get(index).copied().unwrap_or(false),
            Licence::Weapon(index) => self.weapons.get(index).copied().unwrap_or(false),
        }
    }

    fn grant(&mut self, licence: Licence) {
        match licence {
            Licence::Area(index) => {
                if let Some(slot) = self.areas.get_mut(index) {
                    *slot = true;
                }
            }
            Licence::Weapon(index) => {
                if let Some(slot) = self.weapons.get_mut(index) {
                    *slot = true;
                }
            }
        }
    }

    /// Buys a licence if the account can pay for it. Returns whether the
    /// hunter now holds it.
    pub fn buy(&mut self, licence: Licence) -> bool {
        if self.holds(licence) {
            return true;
        }
        let price = licence.price();
        if self.credits < price {
            return false;
        }
        self.credits -= price;
        self.grant(licence);
        self.save();
        true
    }

    /// Pays out a trophy: the points it scored, at the account's rate.
    pub fn pay(&mut self, points: u32) {
        let credits = points * CREDITS_PER_POINT;
        self.credits += credits;
        self.earned += credits;
        self.save();
    }

    pub fn save(&self) {
        let path = save_path();
        if let Some(directory) = path.parent() {
            if let Err(error) = fs::create_dir_all(directory) {
                warn!("cannot create {}: {error}", directory.display());
                return;
            }
        }
        // Version 5 dropped the `species` line: animals are no longer licensed,
        // so a save has nothing to remember about them.
        let text = format!(
            "carnivores-bevy profile 1\ncredits {}\nearned {}\nhunts {}\nareas {}\nweapons {}\nversion 5\n",
            self.credits,
            self.earned,
            self.hunts,
            bits(&self.areas),
            bits(&self.weapons),
        );
        if let Err(error) = fs::write(&path, text) {
            warn!("cannot write {}: {error}", path.display());
        }
    }

    pub fn load() -> Self {
        let path = save_path();
        let Ok(text) = fs::read_to_string(&path) else {
            return Self::default();
        };
        let mut profile = Self::default();
        let mut version = 0u32;
        for line in text.lines().skip(1) {
            let Some((key, value)) = line.split_once(' ') else {
                continue;
            };
            let value = value.trim();
            match key {
                "credits" => profile.credits = value.parse().unwrap_or(0),
                "earned" => profile.earned = value.parse().unwrap_or(0),
                "hunts" => profile.hunts = value.parse().unwrap_or(0),
                "areas" => read_bits(value, &mut profile.areas),
                "weapons" => read_bits(value, &mut profile.weapons),
                // Version 2's `skins` line is ignored: packs only add guns now,
                // so there is no skin left for a save to remember.
                "version" => version = value.parse().unwrap_or(0),
                _ => {}
            }
        }
        // A saved account can never lose the licences a new one starts with.
        let starter = Self::default();
        for (saved, fresh) in profile.areas.iter_mut().zip(starter.areas) {
            *saved |= fresh;
        }
        // Before version 2 the shotgun, not the pistol, was what every account
        // started with, so a save from then holds it without ever buying it.
        if version < 2 {
            profile.weapons[0] = false;
        }
        // Version 4 dropped Ice Age's pistol: it was Carnivores 2's pistol
        // rig repainted, so it duplicated the 9mm, and it left the weapons
        // column with two pistols in it. Its licence becomes the 9mm's, and
        // the phone's revolver, which came after it, moves down a place.
        if version < 4 {
            let mut remapped = [false; crate::game::armoury::MAX_WEAPONS];
            for (index, &held) in profile.weapons.iter().enumerate() {
                let to = match index {
                    6 => 3,
                    7 => 6,
                    other => other,
                };
                if let Some(slot) = remapped.get_mut(to) {
                    *slot |= held;
                }
            }
            profile.weapons = remapped;
        }
        for (saved, fresh) in profile.weapons.iter_mut().zip(starter.weapons) {
            *saved |= fresh;
        }
        info!(
            "profile: {} credits, {} earned over {} hunt(s)",
            profile.credits, profile.earned, profile.hunts
        );
        profile
    }
}

/// `0101`-style licence flags, one character per entry.
fn bits<const N: usize>(flags: &[bool; N]) -> String {
    flags.iter().map(|&on| if on { '1' } else { '0' }).collect()
}

fn read_bits<const N: usize>(text: &str, flags: &mut [bool; N]) {
    for (slot, digit) in flags.iter_mut().zip(text.chars()) {
        *slot = digit == '1';
    }
}

fn save_path() -> PathBuf {
    PathBuf::from("saves").join("profile.sav")
}

/// The Konami code: the arrows, B, A, Enter.
///
/// A testing shortcut, not a part of the hunt: it grants every licence the
/// armoury and the two lists hold and writes the account back, so a fresh
/// profile can be taken straight to whatever is being looked at.
const KONAMI: [KeyCode; 11] = [
    KeyCode::ArrowUp,
    KeyCode::ArrowUp,
    KeyCode::ArrowDown,
    KeyCode::ArrowDown,
    KeyCode::ArrowLeft,
    KeyCode::ArrowRight,
    KeyCode::ArrowLeft,
    KeyCode::ArrowRight,
    KeyCode::KeyB,
    KeyCode::KeyA,
    KeyCode::Enter,
];

/// How far into the code the last keypress got.
#[derive(Resource, Default)]
pub struct Konami(usize);

impl Profile {
    /// Grants every island and gun, and saves.
    pub fn unlock_all(&mut self) {
        self.areas.fill(true);
        let guns = crate::game::armoury::len().min(self.weapons.len());
        self.weapons[..guns].fill(true);
        self.save();
    }
}

/// Watches for the code on any screen and unlocks the account when it lands.
pub fn konami(
    keys: Res<ButtonInput<KeyCode>>,
    mut code: ResMut<Konami>,
    mut profile: ResMut<Profile>,
) {
    for key in keys.get_just_pressed() {
        if *key == KONAMI[code.0] {
            code.0 += 1;
            if code.0 == KONAMI.len() {
                code.0 = 0;
                profile.unlock_all();
                info!("konami: every licence granted");
            }
        } else {
            // A wrong key only restarts the code if it is the first one.
            code.0 = usize::from(*key == KONAMI[0]);
        }
    }
}
