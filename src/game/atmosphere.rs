//! Haze, draw distance and valley mist.
//!
//! Carnivores 2 draws much farther than the first game but keeps the horizon
//! readable with a coloured haze. The port takes that colour from its own sky —
//! the horizon of whatever hour and weather is running — and repaints the
//! camera's fade, the ground shader's fade and the sea's every frame, so a night
//! hunt fades into night instead of the daylight the area spawned in. On top of
//! the distance fade, low ground carries a thicker mist: the areas are height
//! fields, and the air pooling in their valleys is the closest thing the
//! originals have to volumetric fog.

use bevy::pbr::{DistanceFog, FogFalloff};
use bevy::prelude::*;

use crate::game::climate::Climate;
use crate::game::terrain_material::{TerrainMaterial, TerrainSurface};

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
    /// Haze colour. The hunt keeps it in step with the sky's own horizon; the
    /// menus only need a starting value.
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

/// Keeps the ground's own haze the colour of the sky's horizon: the distance
/// fade and the valley mist have to be repainted as the clock moves, or night
/// falls on a world still fading into daylight.
pub fn tint_ground(
    climate: Res<Climate>,
    surface: Option<Res<TerrainSurface>>,
    mut materials: ResMut<Assets<TerrainMaterial>>,
) {
    let Some(surface) = surface else {
        return;
    };
    let Some(mut material) = materials.get_mut(&surface.0) else {
        return;
    };
    let fog = climate.haze().to_linear();
    material.extension.fog_colour = Vec4::new(fog.red, fog.green, fog.blue, 1.0);
    // Ground fog is the valley mist turned up, so the same number drives both.
    material.extension.params.fog_strength = climate.mist();
    // Ice Age ground carries snow all hunt, and the fall thickens it.
    material.extension.params.snow = climate.ground_snow();
    let snow = Color::srgb(0.90, 0.94, 1.0).to_linear();
    material.extension.snow_colour = Vec4::new(snow.red, snow.green, snow.blue, 1.0);
    // The cloud shadows ride the same drift the dome's clouds do.
    let drift = climate.drift();
    material.extension.cloud = Vec4::new(drift.x, drift.y, climate.cloud_shadow(), 0.0);
}

impl Atmosphere {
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
