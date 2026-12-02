//! The armoury: the seven classic guns the port ships.
//!
//! Everything that lists or draws a weapon asks this module instead of the
//! `static` tables, so the hunt selection, the trophy rows and the HUD have one
//! place to ask what a gun is. The seven keep the same indices everywhere —
//! saves, trophies and network packets all name a gun by its place here.

use crate::content::{self, Weapon};
use crate::game::weapon::{self, WeaponData};

/// How many guns the armoury holds: the seven the port ships.
pub const MAX_WEAPONS: usize = 7;

/// Damage multiplier of the guns the port ships, by armoury index.
const BASE_POWER: [f32; 7] = [1.6, 1.2, 2.5, 0.9, 2.0, 2.0, 1.1];
/// How far each of them carries, in metres. The X-Bow is quiet, shotguns carry
/// across half the island.
const BASE_NOISE: [f32; 7] = [280.0, 110.0, 230.0, 190.0, 300.0, 230.0, 190.0];

/// How many guns the armoury holds.
pub fn len() -> usize {
    content::WEAPONS.len()
}

/// An index clamped to the last gun the armoury holds.
fn slot(index: usize) -> usize {
    index.min(len() - 1)
}

/// The armoury entry.
pub fn weapon(index: usize) -> &'static Weapon {
    &content::WEAPONS[slot(index)]
}

/// The near-model and timing data of an entry.
pub fn data(index: usize) -> &'static WeaponData {
    &weapon::WEAPONS[slot(index)]
}

/// Whether the gun flashes at the muzzle. Every firearm does; the X-Bow
/// launches a bolt.
pub fn has_muzzle(index: usize) -> bool {
    index != 1
}

pub fn power(index: usize) -> f32 {
    BASE_POWER[slot(index)]
}

pub fn noise(index: usize) -> f32 {
    BASE_NOISE[slot(index)]
}
