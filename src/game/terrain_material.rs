//! Terrain material: blends the original ground textures per fragment.
//!
//! The whole area is a single mesh. A small RGBA8 index texture stores the two
//! texture indices of every 4 m cell, and a second stores its flags. The
//! fragment shader samples the current cell plus up to four neighbours from a
//! texture array and crossfades them over a two-metre band, so snow and dirt
//! (or any other pair of original textures) meet in a gradient instead of on a
//! hard cell boundary.

use bevy::pbr::{ExtendedMaterial, MaterialExtension};
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, ShaderType};
use bevy::shader::ShaderRef;

#[derive(ShaderType, Clone, Copy, Debug, Default)]
pub struct TerrainParams {
    /// Half the terrain extent in metres (world x/z to cell conversion).
    pub half: f32,
    /// Width of the crossfade in metres on each side of a cell edge.
    pub blend_width: f32,
    /// Number of cells along one axis.
    pub cells: f32,
    /// Non-zero for Carnivores 1's two-textures-per-cell diagonal split.
    pub c1: u32,
    /// Height, in metres, above which the valley mist has thinned out.
    pub fog_top: f32,
    /// How thick the mist is at sea level, 0..1.
    pub fog_strength: f32,
    /// How much snow lies on the ground, 0..1.
    pub snow: f32,
    /// Padding: the uniform is sized in 16-byte steps.
    pub pad: f32,
}

#[derive(Asset, AsBindGroup, Reflect, Debug, Clone, Default)]
pub struct TerrainExtension {
    #[texture(100, dimension = "2d_array")]
    #[sampler(101)]
    pub ground: Option<Handle<Image>>,
    #[texture(102, sample_type = "u_int")]
    pub indices: Option<Handle<Image>>,
    #[texture(103, sample_type = "u_int")]
    pub flags: Option<Handle<Image>>,
    #[uniform(104)]
    #[reflect(ignore)]
    pub params: TerrainParams,
    /// Per-cell average ground colour with a mip chain for the wide fade.
    #[texture(105)]
    #[sampler(106)]
    pub cell_colours: Option<Handle<Image>>,
    /// Linear haze colour the low ground fades into.
    #[uniform(107)]
    #[reflect(ignore)]
    pub fog_colour: Vec4,
    /// Linear colour of settled snow, for the Ice Age ground.
    #[uniform(108)]
    #[reflect(ignore)]
    pub snow_colour: Vec4,
    /// Cloud shadows: xy = metres the cloud field has drifted, z = how strongly
    /// it darkens the ground, w spare.
    #[uniform(109)]
    #[reflect(ignore)]
    pub cloud: Vec4,
}

impl MaterialExtension for TerrainExtension {
    fn fragment_shader() -> ShaderRef {
        "shaders/terrain.wesl".into()
    }
}

pub type TerrainMaterial = ExtendedMaterial<StandardMaterial, TerrainExtension>;

/// The live ground material, so the haze it fades into can follow the sky's own
/// horizon instead of the colour the area spawned with.
#[derive(Resource)]
pub struct TerrainSurface(pub Handle<TerrainMaterial>);
