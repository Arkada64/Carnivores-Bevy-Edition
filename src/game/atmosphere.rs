//! Haze, draw distance and valley mist.
//!
//! Carnivores 2 draws much farther than the first game but keeps the horizon
//! readable with a coloured haze. Each area's own cloud sheet gives that
//! colour, so a snowy island fades into white-grey and a desert one into warm
//! dust. On top of the distance fade, low ground carries a thicker mist: the
//! areas are height fields, and the air pooling in their valleys is the closest
//! thing the originals have to volumetric fog.

use bevy::pbr::{DistanceFog, FogFalloff};
use bevy::prelude::*;

/// How far a hunt draws, in metres. Carnivores 2's islands are 2 km across and
/// its haze does not close in until a few hundred metres out, unlike the first
/// game's tight curtain.
pub const DRAW_START: f32 = 240.0;
pub const DRAW_END: f32 = 1_150.0;
/// Mist thins out above this height, in metres.
pub const MIST_TOP: f32 = 26.0;
/// How much of the haze the deepest valley air carries.
pub const MIST_STRENGTH: f32 = 0.45;

#[derive(Clone, Copy, Debug)]
pub struct Atmosphere {
    /// Haze colour, taken from the area's sky.
    pub colour: Color,
    pub start: f32,
    pub end: f32,
}

impl Default for Atmosphere {
    fn default() -> Self {
        Self {
            colour: Color::srgb(0.62, 0.71, 0.78),
            start: DRAW_START,
            end: DRAW_END,
        }
    }
}

impl Atmosphere {
    /// Averages the area's original cloud sheet into a haze colour and lifts it
    /// toward the horizon, where the original fog is brightest.
    pub fn from_sky(sky: &[u8]) -> Self {
        if sky.len() < 3 {
            return Self::default();
        }
        let mut total = [0.0f32; 3];
        let mut count = 0.0f32;
        for pixel in sky.chunks_exact(3) {
            for channel in 0..3 {
                total[channel] += pixel[channel] as f32 / 255.0;
            }
            count += 1.0;
        }
        if count == 0.0 {
            return Self::default();
        }
        let lift = |value: f32| (value / count * 0.55 + 0.45).clamp(0.0, 1.0);
        Self {
            colour: Color::srgb(lift(total[0]), lift(total[1]), lift(total[2])),
            ..default()
        }
    }

    /// Gives the camera the area's distance haze.
    pub fn apply(&self, commands: &mut Commands, camera: Entity) {
        commands.entity(camera).insert(DistanceFog {
            color: self.colour,
            falloff: FogFalloff::Linear {
                start: self.start,
                end: self.end,
            },
            ..default()
        });
    }
}
