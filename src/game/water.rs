//! Sea surface.
//!
//! Carnivores marks water per map cell (`fmWater`, flag bit 0x80) and draws a
//! separate animated surface over those cells at the height the height map
//! gives them; the ground mesh underneath is just the sea bed. This port does
//! the same: one grid across the area, lifted to each water cell's own height,
//! shaded by the water shader. Because the height map stores the sea bed as
//! zero, depth comes from a shoreline distance field, which is what gives the
//! shader its pale shallows, dark deep water and foam line.

use bevy::asset::RenderAssetUsages;
use bevy::light::NotShadowCaster;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::pbr::{ExtendedMaterial, MaterialExtension};
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, Extent3d, ShaderType, TextureDimension, TextureFormat};
use bevy::shader::ShaderRef;

use crate::game::terrain::AreaMap;
use crate::game::HuntWorld;

/// Deepest water the shader distinguishes, in metres.
pub const MAX_DEPTH: f32 = 32.0;
/// Lift of the surface over the height it is drawn at, so it clears the ground.
const LIFT: f32 = 0.12;
/// Spacing of the sea grid, in metres.
const STEP: f32 = 8.0;

#[derive(ShaderType, Clone, Copy, Debug, Default)]
pub struct WaterParams {
    pub half: f32,
    pub cells: f32,
    /// Seconds, advanced every frame so the swells move.
    pub time: f32,
    /// Sea level, in metres.
    pub level: f32,
    pub fog_start: f32,
    pub fog_end: f32,
    pub pad0: f32,
    pub pad1: f32,
    /// xyz = the sun (or moon) the swell glints with, w = its strength.
    pub sun: Vec4,
    pub fog_colour: Vec4,
}

#[derive(Asset, AsBindGroup, Reflect, Debug, Clone, Default)]
pub struct WaterExtension {
    /// Water mask and depth per cell: red is depth, green marks water.
    #[texture(110)]
    #[sampler(111)]
    pub cells: Option<Handle<Image>>,
    #[uniform(112)]
    #[reflect(ignore)]
    pub params: WaterParams,
}

impl MaterialExtension for WaterExtension {
    fn fragment_shader() -> ShaderRef {
        "shaders/water.wesl".into()
    }
}

pub type WaterMaterial = ExtendedMaterial<StandardMaterial, WaterExtension>;

/// The live sea material, so the swell clock can be advanced each frame.
#[derive(Resource)]
pub struct WaterSurface(pub Handle<WaterMaterial>);

/// The sea for one area, baked from its map.
struct Sea {
    /// Red is depth over [`MAX_DEPTH`], green marks water.
    cells: Vec<u8>,
    /// Level the flat part of the surface sits at.
    level: f32,
}

impl Sea {
    fn bake(map: &AreaMap) -> Option<Self> {
        let cells = map.cells;
        let index = |i: usize, j: usize| j * cells + i;

        let mut heights: Vec<f32> = Vec::new();
        for j in 0..cells {
            for i in 0..cells {
                if map.is_water(i, j) {
                    heights.push(map.height_at(i, j));
                }
            }
        }
        if heights.is_empty() {
            return None;
        }
        heights.sort_by(|a, b| a.total_cmp(b));
        let level = heights[heights.len() / 2];

        // How far each water cell is from dry land, in cells.
        let mut distance = vec![u16::MAX; cells * cells];
        let mut queue = std::collections::VecDeque::new();
        for j in 0..cells {
            for i in 0..cells {
                if !map.is_water(i, j) {
                    distance[index(i, j)] = 0;
                    queue.push_back(index(i, j));
                }
            }
        }
        while let Some(cell) = queue.pop_front() {
            let i = cell % cells;
            let j = cell / cells;
            let next = distance[cell].saturating_add(1);
            let mut visit = |x: usize, y: usize, queue: &mut std::collections::VecDeque<usize>| {
                let target = index(x, y);
                if next < distance[target] {
                    distance[target] = next;
                    queue.push_back(target);
                }
            };
            if i > 0 {
                visit(i - 1, j, &mut queue);
            }
            if i + 1 < cells {
                visit(i + 1, j, &mut queue);
            }
            if j > 0 {
                visit(i, j - 1, &mut queue);
            }
            if j + 1 < cells {
                visit(i, j + 1, &mut queue);
            }
        }

        let mut bytes = Vec::with_capacity(cells * cells * 4);
        for j in 0..cells {
            for i in 0..cells {
                let water = map.is_water(i, j);
                let depth = if water {
                    distance[index(i, j)] as f32 * crate::game::terrain::CELL_SIZE
                } else {
                    0.0
                };
                let encoded = ((depth / MAX_DEPTH).clamp(0.0, 1.0) * 255.0).round() as u8;
                bytes.extend_from_slice(&[encoded, if water { 255 } else { 0 }, 0, 255]);
            }
        }

        Some(Self { cells: bytes, level })
    }

    fn is_water(&self, map: &AreaMap, i: usize, j: usize) -> bool {
        let cells = map.cells;
        self.cells[(j.min(cells - 1) * cells + i.min(cells - 1)) * 4 + 1] != 0
    }
}

/// Spawns the sea for one area.
pub fn spawn(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<WaterMaterial>,
    images: &mut Assets<Image>,
    map: &AreaMap,
    fog: (Color, f32, f32),
) {
    let Some(sea) = Sea::bake(map) else {
        return;
    };
    let (fog_colour, fog_start, fog_end) = fog;
    let linear = fog_colour.to_linear();
    let material = materials.add(WaterMaterial {
        base: StandardMaterial {
            base_color: Color::WHITE,
            unlit: true,
            alpha_mode: AlphaMode::Blend,
            cull_mode: None,
            // Win the pixel where the flat ground under the sea meets the surface.
            depth_bias: -1.0,
            perceptual_roughness: 0.1,
            ..default()
        },
        extension: WaterExtension {
            cells: Some(images.add(cell_image(map, &sea))),
            params: WaterParams {
                half: map.half(),
                cells: map.cells as f32,
                time: 0.0,
                level: sea.level,
                fog_start,
                fog_end,
                pad0: 0.0,
                pad1: 0.0,
                sun: Vec4::new(-0.55, 0.72, 0.42, 1.0).normalize(),
                fog_colour: Vec4::new(linear.red, linear.green, linear.blue, 1.0),
            },
        },
    });

    commands.spawn((
        HuntWorld,
        Mesh3d(meshes.add(sea_mesh(map, &sea))),
        MeshMaterial3d(material.clone()),
        Transform::IDENTITY,
        NotShadowCaster,
    ));
    commands.insert_resource(WaterSurface(material));
}

/// Advances the sea's swell clock.
pub fn animate(
    time: Res<Time>,
    climate: Res<crate::game::climate::Climate>,
    surface: Option<Res<WaterSurface>>,
    mut materials: ResMut<Assets<WaterMaterial>>,
) {
    let Some(surface) = surface else {
        return;
    };
    if let Some(mut material) = materials.get_mut(&surface.0) {
        material.extension.params.time = time.elapsed_secs();
        // The glint follows the sun across the sky, and the moon after it.
        material.extension.params.sun = climate.glint();
    }
}

fn cell_image(map: &AreaMap, sea: &Sea) -> Image {
    Image::new(
        Extent3d {
            width: map.cells as u32,
            height: map.cells as u32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        sea.cells.clone(),
        TextureFormat::Rgba8Unorm,
        RenderAssetUsages::default(),
    )
}

/// A grid across the area, lifted to the height of every water cell it covers.
///
/// Dry cells borrow the sea level instead of their own ground height, so the
/// surface stays flat right up to the beach instead of climbing the dunes.
fn sea_mesh(map: &AreaMap, sea: &Sea) -> Mesh {
    let half = map.half();
    // Run well past the coast so the open sea reaches the haze, not a cut edge.
    let extent = half + 400.0;
    let count = ((extent * 2.0 / STEP).ceil() as usize).max(2);
    let cell = |value: f32| {
        ((value + half) / crate::game::terrain::CELL_SIZE).floor().max(0.0) as usize
    };

    let mut positions = Vec::with_capacity((count + 1) * (count + 1));
    for z in 0..=count {
        for x in 0..=count {
            let px = -extent + x as f32 * STEP;
            let pz = -extent + z as f32 * STEP;
            let inside = px.abs() <= half && pz.abs() <= half;
            let height = if inside && sea.is_water(map, cell(px), cell(pz)) {
                map.height(px, pz)
            } else {
                sea.level
            };
            positions.push([px, height + LIFT, pz]);
        }
    }

    let mut indices = Vec::with_capacity(count * count * 6);
    for z in 0..count {
        for x in 0..count {
            let i = (z * (count + 1) + x) as u32;
            let right = i + 1;
            let down = i + (count + 1) as u32;
            let down_right = down + 1;
            indices.extend_from_slice(&[i, down, right, right, down, down_right]);
        }
    }

    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_indices(Indices::U32(indices));
    mesh
}
