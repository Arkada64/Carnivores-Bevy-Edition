//! Per-weapon timings, sounds and HUD icons, taken from the original CAR files.
//!
//! Each `WEAPON*.CAR` carries three animations (raise, fire, lower) and three
//! PCM sounds in the same order (`SoundFX[0..2]` in `Hunt.cpp`). The durations
//! below are the animations' frame counts over their keyframe rates.

use bevy::audio::AudioSource;
use bevy::prelude::*;

pub struct WeaponData {
    /// Seconds to raise the weapon (animation 0).
    pub draw_time: f32,
    /// Seconds the fire animation blocks the next shot (animation 1).
    pub fire_time: f32,
    /// Seconds to lower the weapon (animation 2).
    pub holster_time: f32,
    /// Rounds a full load puts in the gun: `RES.TXT`'s `shots`. The gun reloads
    /// when this many have been fired, and Double Ammo carries a second load.
    pub magazine: u32,
    /// Seconds the reload clip takes (animation 3), from its frame count. Zero
    /// where the model has no reload clip, so the gun simply fires on.
    pub reload_time: f32,
    pub draw_sound: &'static str,
    pub fire_sound: &'static str,
    pub holster_sound: &'static str,
    pub reload_sound: &'static str,
    /// Original ammo-counter icon and its native pixel size.
    pub bullet: &'static str,
    pub bullet_size: (f32, f32),
    /// First-person model in the original data.
    pub model: &'static str,
    /// A gun that exists only on the phones, as the asset name `mobile.rs`
    /// reads out of the APK. Its model and sounds come from there instead of
    /// `model` and the three sound paths.
    pub mobile: Option<&'static str>,
    /// Where the view model sits in camera space, in metres. The model's own
    /// origin is the original's near-model origin, so only weapons whose model
    /// was cut off in the port need to move.
    pub near_offset: (f32, f32, f32),
    /// Nudges the view model towards or away from the eye.
    pub near_scale: f32,
    /// How much of the idle breathing sway this gun takes. The originals' own
    /// guns use the two-axis tremor; a phone or pack gun whose own sway is not
    /// in the data stays still.
    pub sway: f32,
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
        // `RES.TXT`: shots = 7. The pump reload is `Sg5_rld`, 20 frames at 15.
        magazine: 7,
        reload_time: 1.333,
        draw_sound: "original/c2/WEAPONS/shotgun_0.wav",
        fire_sound: "original/c2/WEAPONS/shotgun_1.wav",
        holster_sound: "original/c2/WEAPONS/shotgun_2.wav",
        reload_sound: "original/c2/WEAPONS/shotgun_3.wav",
        bullet: "ui/hud/bullet2c2.png",
        bullet_size: (9.0, 24.0),
        model: "extracted/carnivores2/HUNTDAT/WEAPONS/SHOTGUN.CAR",
        mobile: None,
        near_offset: (0.0, 0.0, 0.0),
        near_scale: 1.0,
        sway: 1.0,
    },
    // Carnivores 2: X_BOW.CAR — Xb1_get 6f@10, Xb1_shot 15f@10, Xb1_down 7f@10.
    // Same geometry and frames as C1's WEAPON2.CAR, but C2 repainted the
    // texture, so the C2 file is the one to draw.
    WeaponData {
        draw_time: 0.600,
        fire_time: 1.500,
        holster_time: 0.700,
        // `RES.TXT`: shots = 6, and `X_BOW.CAR` has no reload clip at all — its
        // six bolts are one quiver, so it never stops to load.
        magazine: 6,
        reload_time: 0.0,
        draw_sound: "original/c1/WEAPONS/xbow_0.wav",
        fire_sound: "original/c1/WEAPONS/xbow_1.wav",
        holster_sound: "original/c1/WEAPONS/xbow_2.wav",
        reload_sound: "",
        bullet: "ui/hud/bullet4c2.png",
        bullet_size: (5.0, 69.0),
        model: "extracted/carnivores2/HUNTDAT/WEAPONS/X_BOW.CAR",
        mobile: None,
        // The stock's open end used to show just above the bottom edge; the
        // original frames it out of sight, so drop and enlarge the bow a touch.
        near_offset: (0.0, -0.035, 0.0),
        near_scale: 1.06,
        sway: 1.0,
    },
    // WEAPON3.CAR — O_get 11f@40, O_shot 15f@20, O_down 12f@40.
    WeaponData {
        draw_time: 0.275,
        fire_time: 0.750,
        holster_time: 0.300,
        // `RES.TXT`: shots = 7. `O_rld` is 15 frames at 20; C1 shipped no
        // fourth sample, so the bolt is worked in silence.
        magazine: 7,
        reload_time: 0.750,
        draw_sound: "original/c1/WEAPONS/sniper_0.wav",
        fire_sound: "original/c1/WEAPONS/sniper_1.wav",
        holster_sound: "original/c1/WEAPONS/sniper_2.wav",
        reload_sound: "",
        bullet: "ui/hud/bullet3.png",
        bullet_size: (6.0, 32.0),
        model: "Carnivores1/HUNTDAT/WEAPON3.CAR",
        mobile: None,
        near_offset: (0.0, 0.0, 0.0),
        near_scale: 1.0,
        sway: 1.0,
    },
    // Carnivores 2: PISTOL.CAR — Pl2_get 9f@20, Pl2_fire 6f@20, Pl2_put 7f@20.
    WeaponData {
        draw_time: 0.450,
        fire_time: 0.300,
        holster_time: 0.350,
        // `RES.TXT`: shots = 8. `Pl3_rld` is 26 frames at 12.
        magazine: 8,
        reload_time: 2.167,
        draw_sound: "original/c2/WEAPONS/pistol_0.wav",
        fire_sound: "original/c2/WEAPONS/pistol_1.wav",
        holster_sound: "original/c2/WEAPONS/pistol_2.wav",
        reload_sound: "original/c2/WEAPONS/pistol_3.wav",
        bullet: "ui/hud/bullet1c2.png",
        bullet_size: (6.0, 21.0),
        model: "extracted/carnivores2/HUNTDAT/WEAPONS/PISTOL.CAR",
        mobile: None,
        near_offset: (0.0, 0.0, 0.0),
        near_scale: 1.0,
        sway: 1.0,
    },
    // DBSGUN.CAR — Db5_get 9f@20, Db5_fire 6f@20, Db5_put 9f@20.
    WeaponData {
        draw_time: 0.450,
        fire_time: 0.300,
        holster_time: 0.450,
        // `RES.TXT`: six shells, but `reload = 2` — the action opens after every
        // pair. `Db5_rld` is 23 frames at 16.
        magazine: 2,
        reload_time: 1.438,
        draw_sound: "original/c2/WEAPONS/dbsgun_0.wav",
        fire_sound: "original/c2/WEAPONS/dbsgun_1.wav",
        holster_sound: "original/c2/WEAPONS/dbsgun_2.wav",
        reload_sound: "original/c2/WEAPONS/dbsgun_3.wav",
        bullet: "ui/hud/bullet2c2.png",
        bullet_size: (9.0, 24.0),
        model: "extracted/carnivores2/HUNTDAT/WEAPONS/DBSGUN.CAR",
        mobile: None,
        near_offset: (0.0, 0.0, 0.0),
        near_scale: 1.0,
        sway: 1.0,
    },
    // RIFLE.CAR — Rf2_get 9f@20, Rf2_fire 6f@20, Rf2_put 9f@20.
    WeaponData {
        draw_time: 0.450,
        fire_time: 0.300,
        holster_time: 0.450,
        // `RES.TXT`: shots = 7. `Rf2_rld` is 20 frames at 15.
        magazine: 7,
        reload_time: 1.333,
        draw_sound: "original/c2/WEAPONS/rifle_0.wav",
        fire_sound: "original/c2/WEAPONS/rifle_1.wav",
        holster_sound: "original/c2/WEAPONS/rifle_2.wav",
        reload_sound: "original/c2/WEAPONS/rifle_3.wav",
        bullet: "ui/hud/bullet3c2.png",
        bullet_size: (6.0, 32.0),
        model: "extracted/carnivores2/HUNTDAT/WEAPONS/RIFLE.CAR",
        mobile: None,
        near_offset: (0.0, 0.0, 0.0),
        near_scale: 1.0,
        sway: 1.0,
    },
    // The phones' Ice Age ships a revolver the PC game never had: its own
    // `revolver.3dn`, a 512 x 512 `.crt` texture and four clips - up 7 frames at
    // 15, fire 20 at 30, down 6 at 15, reload 11 at 6 - with a WAV for each.
    // Six rounds is the cylinder's count: the phones keep their ammunition in
    // code the APK does not carry.
    WeaponData {
        draw_time: 0.470,
        fire_time: 0.670,
        holster_time: 0.400,
        // Six in the cylinder; the phone's reload clip is 11 frames at 6.
        magazine: 6,
        reload_time: 1.833,
        draw_sound: "",
        fire_sound: "",
        holster_sound: "",
        reload_sound: "",
        // Six pistol rounds in the cylinder, so the strip is the pistol's own
        // cartridge (`BULLET1.TGA`) rather than a shotgun's shell.
        bullet: "ui/hud/bullet1c2.png",
        bullet_size: (6.0, 21.0),
        model: "",
        mobile: Some("revolver"),
        near_offset: (0.0, -0.012, 0.0),
        near_scale: 0.065,
        sway: 0.0,
    },
];

pub fn data(index: usize) -> &'static WeaponData {
    crate::game::armoury::data(index)
}

/// The phases a mobile gun's own clips and sounds are indexed by, in the order
/// its `.cat` lists them: `up`, `fire`, `down`, `reload`.
pub const UP: u8 = 0;
pub const FIRE: u8 = 1;
pub const DOWN: u8 = 2;
pub const RELOAD: u8 = 3;

/// Guns the phones ship keep their sounds inside the APK, so they are added as
/// in-memory sources rather than loaded from a path.
#[derive(Resource, Default)]
pub struct WeaponAudio {
    sounds: Vec<Option<[Handle<AudioSource>; 4]>>,
}

impl WeaponAudio {
    pub fn store(&mut self, weapon: usize, sounds: [Handle<AudioSource>; 4]) {
        if self.sounds.len() <= weapon {
            self.sounds.resize_with(weapon + 1, || None);
        }
        self.sounds[weapon] = Some(sounds);
    }

    pub fn get(&self, weapon: usize, phase: u8) -> Option<Handle<AudioSource>> {
        self.sounds
            .get(weapon)?
            .as_ref()
            .map(|set| set[phase.min(3) as usize].clone())
    }
}

/// Weapon phases, matching `TWeapon::state` in the originals.
pub const HOLSTERED: u8 = 0;
pub const DRAWING: u8 = 1;
pub const READY: u8 = 2;
pub const LOWERING: u8 = 3;
/// The reload clip is playing; the gun cannot fire until it ends.
pub const RELOADING: u8 = 4;

/// Whether the view is looking through the scoped rifle.
///
/// The originals raise `OPTICMODE` the moment the rifle starts to come up and
/// drop it the moment it starts to go down, so the magnification covers the
/// whole draw and aim, and ends before the rifle leaves the frame.
pub fn scoped(weapon: usize, state: u8) -> bool {
    weapon == 2 && (state == DRAWING || state == READY)
}

/// Delayed copies of a gun's report: how long after the shot each one plays, and
/// how loud it is against the original.
///
/// Only the scoped rifle has any. Its report is the shortest in the game — C1's
/// `sniper_1.wav` runs 0.35 s where the two shotguns run 0.5 to 0.7 — and the
/// same sample at the same gain read as a dry crack beside them. C2 and Ice Age
/// carry a sniper sample of their own inside `SNIPER.CAR`, and it measures
/// identically to C1's (0.35 s, same RMS), so there is no fuller take in the
/// games to use. The rifle that carries across an island gets its report back
/// off the treeline instead, twice, quieter and a beat apart. The samples are
/// still the original's; the returns are the port's own addition, like the
/// muzzle blast.
pub fn echoes(gun: usize) -> &'static [(f32, f32)] {
    match gun {
        2 => &[(0.18, 0.35), (0.42, 0.15)],
        _ => &[],
    }
}
