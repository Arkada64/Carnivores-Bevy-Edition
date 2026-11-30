//! Per-weapon timings, sounds and HUD icons, taken from the original CAR files.
//!
//! Each `WEAPON*.CAR` carries three animations (raise, fire, lower) and three
//! PCM sounds in the same order (`SoundFX[0..2]` in `Hunt.cpp`). The durations
//! below are the animations' frame counts over their keyframe rates.

pub struct WeaponData {
    /// Seconds to raise the weapon (animation 0).
    pub draw_time: f32,
    /// Seconds the fire animation blocks the next shot (animation 1).
    pub fire_time: f32,
    /// Seconds to lower the weapon (animation 2).
    pub holster_time: f32,
    pub draw_sound: &'static str,
    pub fire_sound: &'static str,
    pub holster_sound: &'static str,
    /// Original ammo-counter icon and its native pixel size.
    pub bullet: &'static str,
    pub bullet_size: (f32, f32),
    /// First-person model in the original data.
    pub model: &'static str,
    /// Where the view model sits in camera space, in metres. The model's own
    /// origin is the original's near-model origin, so only weapons whose model
    /// was cut off in the port need to move.
    pub near_offset: (f32, f32, f32),
    /// Nudges the view model towards or away from the eye.
    pub near_scale: f32,
}

pub static WEAPONS: [WeaponData; 7] = [
    // Carnivores 2: SHOTGUN.CAR — Sg4_get 9f@20, Sg5_fire 24f@20, Sg4_put 9f@20.
    // C2 models the whole pump-action shotgun instead of C1's cut-down
    // WEAPON1.CAR (326 vertices here against C1's 82), with a full pump
    // animation on firing and its own sounds.
    WeaponData {
        draw_time: 0.450,
        fire_time: 1.200,
        holster_time: 0.450,
        draw_sound: "original/c2/WEAPONS/shotgun_0.wav",
        fire_sound: "original/c2/WEAPONS/shotgun_1.wav",
        holster_sound: "original/c2/WEAPONS/shotgun_2.wav",
        bullet: "ui/hud/bullet2c2.png",
        bullet_size: (9.0, 24.0),
        model: "extracted/carnivores2/HUNTDAT/WEAPONS/SHOTGUN.CAR",
        near_offset: (0.0, 0.0, 0.0),
        near_scale: 1.0,
    },
    // Carnivores 2: X_BOW.CAR — Xb1_get 6f@10, Xb1_shot 15f@10, Xb1_down 7f@10.
    // Same geometry and frames as C1's WEAPON2.CAR, but C2 repainted the
    // texture, so the C2 file is the one to draw.
    WeaponData {
        draw_time: 0.600,
        fire_time: 1.500,
        holster_time: 0.700,
        draw_sound: "original/c1/WEAPONS/xbow_0.wav",
        fire_sound: "original/c1/WEAPONS/xbow_1.wav",
        holster_sound: "original/c1/WEAPONS/xbow_2.wav",
        bullet: "ui/hud/bullet4c2.png",
        bullet_size: (5.0, 69.0),
        model: "extracted/carnivores2/HUNTDAT/WEAPONS/X_BOW.CAR",
        // The stock's open end used to show just above the bottom edge; the
        // original frames it out of sight, so drop and enlarge the bow a touch.
        near_offset: (0.0, -0.035, 0.0),
        near_scale: 1.06,
    },
    // WEAPON3.CAR — O_get 11f@40, O_shot 15f@20, O_down 12f@40.
    WeaponData {
        draw_time: 0.275,
        fire_time: 0.750,
        holster_time: 0.300,
        draw_sound: "original/c1/WEAPONS/sniper_0.wav",
        fire_sound: "original/c1/WEAPONS/sniper_1.wav",
        holster_sound: "original/c1/WEAPONS/sniper_2.wav",
        bullet: "ui/hud/bullet3.png",
        bullet_size: (6.0, 32.0),
        model: "Carnivores1/HUNTDAT/WEAPON3.CAR",
        near_offset: (0.0, 0.0, 0.0),
        near_scale: 1.0,
    },
    // Carnivores 2: PISTOL.CAR — Pl2_get 9f@20, Pl2_fire 6f@20, Pl2_put 7f@20.
    WeaponData {
        draw_time: 0.450,
        fire_time: 0.300,
        holster_time: 0.350,
        draw_sound: "original/c2/WEAPONS/pistol_0.wav",
        fire_sound: "original/c2/WEAPONS/pistol_1.wav",
        holster_sound: "original/c2/WEAPONS/pistol_2.wav",
        bullet: "ui/hud/bullet1c2.png",
        bullet_size: (6.0, 21.0),
        model: "extracted/carnivores2/HUNTDAT/WEAPONS/PISTOL.CAR",
        near_offset: (0.0, 0.0, 0.0),
        near_scale: 1.0,
    },
    // DBSGUN.CAR — Db5_get 9f@20, Db5_fire 6f@20, Db5_put 9f@20.
    WeaponData {
        draw_time: 0.450,
        fire_time: 0.300,
        holster_time: 0.450,
        draw_sound: "original/c2/WEAPONS/dbsgun_0.wav",
        fire_sound: "original/c2/WEAPONS/dbsgun_1.wav",
        holster_sound: "original/c2/WEAPONS/dbsgun_2.wav",
        bullet: "ui/hud/bullet2c2.png",
        bullet_size: (9.0, 24.0),
        model: "extracted/carnivores2/HUNTDAT/WEAPONS/DBSGUN.CAR",
        near_offset: (0.0, 0.0, 0.0),
        near_scale: 1.0,
    },
    // RIFLE.CAR — Rf2_get 9f@20, Rf2_fire 6f@20, Rf2_put 9f@20.
    WeaponData {
        draw_time: 0.450,
        fire_time: 0.300,
        holster_time: 0.450,
        draw_sound: "original/c2/WEAPONS/rifle_0.wav",
        fire_sound: "original/c2/WEAPONS/rifle_1.wav",
        holster_sound: "original/c2/WEAPONS/rifle_2.wav",
        bullet: "ui/hud/bullet3c2.png",
        bullet_size: (6.0, 32.0),
        model: "extracted/carnivores2/HUNTDAT/WEAPONS/RIFLE.CAR",
        near_offset: (0.0, 0.0, 0.0),
        near_scale: 1.0,
    },
    // Carnivores: Ice Age: PISTOL.CAR — Pl2_get 9f@20, Pl2_fire 6f@20,
    // Pl2_put 7f@20. Ice Age reuses Carnivores 2's pistol rig — same 460
    // vertices, same four animations — and repaints it for its own hunter, in
    // blue steel with a fur-trimmed glove. The sounds embedded in the CAR are
    // byte for byte the ones C2 ships, so the three samples are the same.
    WeaponData {
        draw_time: 0.450,
        fire_time: 0.300,
        holster_time: 0.350,
        draw_sound: "original/c2/WEAPONS/pistol_0.wav",
        fire_sound: "original/c2/WEAPONS/pistol_1.wav",
        holster_sound: "original/c2/WEAPONS/pistol_2.wav",
        // Ice Age's BULLET1.TGA, the same ammo icon C2 uses.
        bullet: "ui/hud/bullet1c2.png",
        bullet_size: (6.0, 21.0),
        model: "Carnivores_Ice_Age_V2/Carnivores Ice Age/HUNTDAT/WEAPONS/PISTOL.CAR",
        near_offset: (0.0, 0.0, 0.0),
        near_scale: 1.0,
    },
];

pub fn data(index: usize) -> &'static WeaponData {
    &WEAPONS[index.min(WEAPONS.len() - 1)]
}

/// Weapon phases, matching `TWeapon::state` in the originals.
pub const HOLSTERED: u8 = 0;
pub const DRAWING: u8 = 1;
pub const READY: u8 = 2;
pub const LOWERING: u8 = 3;

/// Whether the view is looking through the scoped rifle.
///
/// The originals raise `OPTICMODE` the moment the rifle starts to come up and
/// drop it the moment it starts to go down, so the magnification covers the
/// whole draw and aim, and ends before the rifle leaves the frame.
pub fn scoped(weapon: usize, state: u8) -> bool {
    weapon == 2 && (state == DRAWING || state == READY)
}
