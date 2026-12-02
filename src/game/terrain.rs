//! Original area loading for all three games.
//!
//! * Carnivores 1: 512×512 cells, 4 m cells, heights in quarter metres, two
//!   textures per cell split along the cell diagonal, light values 0..64.
//! * Carnivores 2 / Ice Age: 1024×1024 cells, 4 m cells, heights in half
//!   metres, one texture per cell, light values 0..255.
//!
//! Ground textures live in the matching `.RSC` file as 128×128 RGB555 images,
//! one full texture per cell. The whole area is one shared-vertex mesh; the
//! per-cell texture indices live in small data textures that the terrain
//! shader reads, so adjacent textures can crossfade instead of meeting on a
//! hard cell edge. The light map is baked into vertex colours, so real
//! lighting adds to the original shading instead of replacing it.

use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use std::time::Instant;

use bevy::asset::RenderAssetUsages;
use bevy::image::{ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor};
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use bevy::render::render_resource::{
    Extent3d, TextureDataOrder, TextureDimension, TextureFormat, TextureViewDescriptor,
    TextureViewDimension,
};

pub const TEXTURE_SIZE: usize = 128;
/// One map cell is 256 world units and the original engine's height scale
/// makes a world unit 1/128 m (`HeadY = 220` units is a 1.7 m eye height), so a
/// cell is 2 m — not the 4 m the old port assumed.
pub const CELL_SIZE: f32 = 2.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MapKind {
    Carnivores,
    Carnivores2,
    IceAge,
}

impl MapKind {
    pub fn label(self) -> &'static str {
        match self {
            MapKind::Carnivores => "Carnivores",
            MapKind::Carnivores2 => "Carnivores 2",
            MapKind::IceAge => "Carnivores: Ice Age",
        }
    }

    fn map_size(self) -> usize {
        match self {
            MapKind::Carnivores => 512,
            MapKind::Carnivores2 | MapKind::IceAge => 1024,
        }
    }

    pub(crate) fn height_scale(self) -> f32 {
        match self {
            MapKind::Carnivores => 0.25,
            MapKind::Carnivores2 | MapKind::IceAge => 0.5,
        }
    }

    /// The short folder name the packaged layout and the `CARNY_UPSCALED` tree
    /// use for this game.
    pub(crate) fn folder(self) -> &'static str {
        match self {
            MapKind::Carnivores => "c1",
            MapKind::Carnivores2 => "c2",
            MapKind::IceAge => "ia",
        }
    }

    pub(crate) fn rsc_header(self) -> usize {
        match self {
            MapKind::Carnivores => 32,
            MapKind::Carnivores2 | MapKind::IceAge => 80,
        }
    }

    pub(crate) fn data_root(self) -> String {
        let (variable, folder, default) = match self {
            MapKind::Carnivores => ("CARNIVORES_C1_DATA", "c1", "Carnivores1/HUNTDAT"),
            MapKind::Carnivores2 => ("CARNIVORES_C2_DATA", "c2", "extracted/carnivores2/HUNTDAT"),
            MapKind::IceAge => (
                "CARNIVORES_IA_DATA",
                "ia",
                "Carnivores_Ice_Age_V2/Carnivores Ice Age/HUNTDAT",
            ),
        };
        if let Ok(value) = std::env::var(variable) {
            return value;
        }
        // A packaged build carries its data beside the game, the way a
        // Carnivores mod ships its own folder: `data/<game>/HUNTDAT`. That is
        // `package.bat`'s layout, and it wins over the retail folders so a
        // standalone download runs on a machine that has no install at all.
        let packaged = std::path::Path::new("data").join(folder).join("HUNTDAT");
        if packaged.is_dir() {
            return packaged.to_string_lossy().into_owned();
        }
        default.to_string()
    }
}

/// One area's heightfield, light map, texture indices and ground textures.
pub struct AreaMap {
    pub kind: MapKind,
    /// Area number within its game (1-based file number).
    pub number: u8,
    pub cells: usize,
    pub heights: Vec<u8>,
    pub lightmap: Vec<u8>,
    pub tex1: Vec<u16>,
    pub tex2: Vec<u16>,
    /// Per-cell placement/direction flags. Carnivores 1 stores one byte per
    /// cell, Carnivores 2 and Ice Age a 16-bit word; both use bits 0-1 for the
    /// ground texture rotation and (C1) bit 6 to reverse the diagonal split.
    pub cell_flags: Vec<u16>,
    /// RSC model index per cell, or 254 (spawn) / 255 (nothing).
    pub object_map: Vec<u8>,
    /// Height map used by objects with the place-user flag.
    pub object_heights: Vec<u8>,
    /// Carnivores 1's second height map (`HMap2`): the sea bed on water cells
    /// and `HMap + 48` on dry ones. Empty for the later games, which mark water
    /// by height instead.
    pub sea_floors: Vec<u8>,
    /// Which ambient sound set each 4 m cell belongs to (`AmbMap`).
    pub ambient_map: Vec<u8>,
    /// Edge length of `ambient_map` in cells.
    pub ambient_cells: usize,
    /// 128×128 RGBA8 ground textures, in RSC order.
    pub textures: Vec<Vec<u8>>,
    pub source: PathBuf,
}

impl AreaMap {
    pub fn half(&self) -> f32 {
        self.cells as f32 * CELL_SIZE * 0.5
    }

    pub fn height_at(&self, i: usize, j: usize) -> f32 {
        let i = i.min(self.cells - 1);
        let j = j.min(self.cells - 1);
        self.heights[j * self.cells + i] as f32 * self.kind.height_scale()
    }

    pub fn height(&self, x: f32, z: f32) -> f32 {
        surface_height(
            &self.heights,
            self.cells,
            self.kind.height_scale(),
            self.half(),
            x,
            z,
        )
    }

    /// Baked light as a neutral multiplier for the terrain material.
    fn shade_at(&self, i: usize, j: usize) -> f32 {
        let i = i.min(self.cells - 1);
        let j = j.min(self.cells - 1);
        let light = self.lightmap[j * self.cells + i] as f32;
        match self.kind {
            // 0 is fully lit and 64 is fully shadowed.
            MapKind::Carnivores => {
                let bright = 1.0 - (light / 64.0).min(1.0);
                0.35 + 0.70 * bright
            }
            _ => 0.30 + 0.75 * (light / 255.0).powf(2.0),
        }
    }

    /// Whether a cell is under water, the way the originals decide it:
    /// Carnivores 1 compares the two height maps (`HMap2 != HMap + 48`), while
    /// Carnivores 2 and Ice Age store the sea bed as height zero.
    pub fn is_water(&self, i: usize, j: usize) -> bool {
        let index = j.min(self.cells - 1) * self.cells + i.min(self.cells - 1);
        match self.kind {
            MapKind::Carnivores if self.sea_floors.len() == self.heights.len() => {
                self.sea_floors[index] != self.heights[index].wrapping_add(48)
            }
            _ => self.heights[index] == 0,
        }
    }

    /// Whether the ground at this world position is under water.
    pub fn is_wet(&self, x: f32, z: f32) -> bool {
        let half = self.half();
        let i = (((x + half) / CELL_SIZE).floor().max(0.0) as usize).min(self.cells - 1);
        let j = (((z + half) / CELL_SIZE).floor().max(0.0) as usize).min(self.cells - 1);
        self.is_water(i, j)
    }

    pub fn terrain(&self) -> ActiveTerrain {
        let mut water = vec![0u64; (self.cells * self.cells).div_ceil(64)];
        for j in 0..self.cells {
            for i in 0..self.cells {
                if self.is_water(i, j) {
                    let index = j * self.cells + i;
                    water[index / 64] |= 1 << (index % 64);
                }
            }
        }
        ActiveTerrain {
            heights: self.heights.clone(),
            cells: self.cells,
            height_scale: self.kind.height_scale(),
            water,
        }
    }
}

/// Heightfield available to gameplay systems while a hunt is running.
#[derive(Resource)]
pub struct ActiveTerrain {
    heights: Vec<u8>,
    cells: usize,
    height_scale: f32,
    /// One bit per cell: set where the map is under water.
    water: Vec<u64>,
}

impl ActiveTerrain {
    pub fn limit(&self) -> f32 {
        self.cells as f32 * CELL_SIZE * 0.5 - 4.0
    }

    /// Whether the ground at this point is under water.
    pub fn is_water(&self, x: f32, z: f32) -> bool {
        let half = self.cells as f32 * CELL_SIZE * 0.5;
        let i = (((x + half) / CELL_SIZE).floor().max(0.0) as usize).min(self.cells - 1);
        let j = (((z + half) / CELL_SIZE).floor().max(0.0) as usize).min(self.cells - 1);
        let index = j * self.cells + i;
        self.water
            .get(index / 64)
            .is_some_and(|bits| bits & (1 << (index % 64)) != 0)
    }

    pub fn height(&self, x: f32, z: f32) -> f32 {
        surface_height(
            &self.heights,
            self.cells,
            self.height_scale,
            self.cells as f32 * CELL_SIZE * 0.5,
            x,
            z,
        )
    }
}

/// Height of the drawn surface at a world point, on the same triangles the
/// terrain mesh is built from.
///
/// A cell is not a bilinear patch in the mesh: [`build_terrain_chunks`] splits
/// it along the `b`–`c` diagonal, where `b` is (i, j + 1) and `c` is
/// (i + 1, j). Sampling the four corners as an average instead reports a
/// different height wherever `h00 + h11 != h01 + h10`, by up to half the fold
/// across the cell. Scenery sits at cell centres, right on the diagonal where
/// the two disagree most, which is why trees and bushes floated or sank into
/// the hillside. Everything that has to stand on the ground asks this.
fn surface_height(
    heights: &[u8],
    cells: usize,
    scale: f32,
    half: f32,
    x: f32,
    z: f32,
) -> f32 {
    let fx = ((x + half) / CELL_SIZE).clamp(0.0, (cells - 1) as f32);
    let fz = ((z + half) / CELL_SIZE).clamp(0.0, (cells - 1) as f32);
    let i0 = fx.floor() as usize;
    let j0 = fz.floor() as usize;
    let i1 = (i0 + 1).min(cells - 1);
    let j1 = (j0 + 1).min(cells - 1);
    let tx = fx - i0 as f32;
    let tz = fz - j0 as f32;

    let at = |i: usize, j: usize| heights[j * cells + i] as f32 * scale;
    let (h00, h10, h01, h11) = (at(i0, j0), at(i1, j0), at(i0, j1), at(i1, j1));
    if tx + tz <= 1.0 {
        // The triangle through (i, j), (i, j + 1) and (i + 1, j).
        h00 + (h10 - h00) * tx + (h01 - h00) * tz
    } else {
        // The other one, through (i + 1, j), (i, j + 1) and (i + 1, j + 1).
        h11 + (h01 - h11) * (1.0 - tx) + (h10 - h11) * (1.0 - tz)
    }
}

pub fn load(kind: MapKind, number: u8) -> Result<AreaMap, String> {
    read_map(kind, number, &format!("area{number}"))
}

/// An area the originals named instead of numbering — `AREAS/TROPHY.MAP`, the
/// lodge the trophy room stands in.
pub fn load_named(kind: MapKind, name: &str) -> Result<AreaMap, String> {
    read_map(kind, 0, name)
}

fn read_map(kind: MapKind, number: u8, name: &str) -> Result<AreaMap, String> {
    let started = Instant::now();
    let (map_path, rsc_path) = find_files(kind, name)?;
    let data =
        fs::read(&map_path).map_err(|error| format!("cannot read {}: {error}", map_path.display()))?;

    let cells = kind.map_size();
    let count = cells * cells;
    let expected = match kind {
        MapKind::Carnivores => 0x220000,
        MapKind::Carnivores2 | MapKind::IceAge => 0xD80000,
    };
    if data.len() < expected {
        return Err(format!(
            "{} is {} bytes, expected at least {expected}",
            map_path.display(),
            data.len()
        ));
    }

    let (heights, tex1, tex2, cell_flags, lightmap, object_map, object_heights, sea_floors) =
        match kind {
        MapKind::Carnivores => (
            data[0..count].to_vec(),
            data[0x40000..0x40000 + count]
                .iter()
                .map(|&value| value as u16)
                .collect(),
            data[0x80000..0x80000 + count]
                .iter()
                .map(|&value| value as u16)
                .collect(),
            data[0x100000..0x100000 + count]
                .iter()
                .map(|&value| value as u16)
                .collect(),
            data[0x140000..0x140000 + count].to_vec(),
            data[0xC0000..0xC0000 + count].to_vec(),
            data[0x1C0000..0x1C0000 + count].to_vec(),
            data[0x180000..0x180000 + count].to_vec(),
        ),
        MapKind::Carnivores2 | MapKind::IceAge => (
            data[0..count].to_vec(),
            words(&data, 0x100000, count),
            Vec::new(),
            words(&data, 0x600000, count),
            data[0x900000..0x900000 + count].to_vec(),
            data[0x500000..0x500000 + count].to_vec(),
            data[0xC00000..0xC00000 + count].to_vec(),
            Vec::new(),
        ),
    };

    let textures = match rsc_path {
        Some(path) => match fs::read(&path) {
            Ok(bytes) => match parse_textures(&bytes, kind.rsc_header()) {
                Ok(textures) => textures,
                Err(error) => {
                    warn!("ignoring textures in {}: {error}", path.display());
                    Vec::new()
                }
            },
            Err(error) => {
                warn!("cannot read {}: {error}", path.display());
                Vec::new()
            }
        },
        None => Vec::new(),
    };

    // The ambient zone map is the last thing in the file after the fog map.
    let (ambient_map, ambient_cells) = match kind {
        MapKind::Carnivores => (data.get(0x210000..0x220000).unwrap_or(&[]).to_vec(), 256),
        MapKind::Carnivores2 | MapKind::IceAge => {
            (data.get(0xD40000..0xD80000).unwrap_or(&[]).to_vec(), 512)
        }
    };

    info!(
        "loaded {} area {number} from {} ({} textures, {:.0} ms)",
        kind.label(),
        map_path.display(),
        textures.len(),
        started.elapsed().as_secs_f32() * 1000.0
    );

    Ok(AreaMap {
        kind,
        number,
        cells,
        heights,
        lightmap,
        tex1,
        tex2,
        cell_flags,
        object_map,
        object_heights,
        sea_floors,
        ambient_map,
        ambient_cells,
        textures,
        source: map_path,
    })
}

pub(crate) fn find_area_files(
    kind: MapKind,
    number: u8,
) -> Result<(PathBuf, Option<PathBuf>), String> {
    find_files(kind, &format!("area{number}"))
}

pub(crate) fn find_named_files(
    kind: MapKind,
    name: &str,
) -> Result<(PathBuf, Option<PathBuf>), String> {
    find_files(kind, name)
}

fn find_files(kind: MapKind, wanted: &str) -> Result<(PathBuf, Option<PathBuf>), String> {
    let directory = PathBuf::from(kind.data_root()).join("AREAS");
    let wanted = wanted.to_ascii_lowercase();
    let mut map = None;
    let mut rsc = None;

    let entries = fs::read_dir(&directory)
        .map_err(|error| format!("cannot list {}: {error}", directory.display()))?;
    for entry in entries.flatten() {
        let path = entry.path();
        let stem = path
            .file_stem()
            .and_then(|value| value.to_str())
            .unwrap_or_default()
            .to_ascii_lowercase();
        if stem != wanted {
            continue;
        }
        let extension = path
            .extension()
            .and_then(|value| value.to_str())
            .unwrap_or_default()
            .to_ascii_lowercase();
        match extension.as_str() {
            "map" => map = Some(path),
            "rsc" => rsc = Some(path),
            _ => {}
        }
    }

    map.map(|path| (path, rsc)).ok_or_else(|| {
        format!(
            "no {wanted}.map for {} in {}",
            kind.label(),
            directory.display()
        )
    })
}

fn words(data: &[u8], offset: usize, count: usize) -> Vec<u16> {
    data[offset..offset + count * 2]
        .chunks_exact(2)
        .map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
        .collect()
}

fn parse_textures(data: &[u8], header: usize) -> Result<Vec<Vec<u8>>, String> {
    if data.len() < header {
        return Err("RSC header is truncated".to_string());
    }
    let count = u32::from_le_bytes([data[0], data[1], data[2], data[3]]) as usize;
    let per_texture = TEXTURE_SIZE * TEXTURE_SIZE * 2;
    let needed = header + count * per_texture;
    if data.len() < needed {
        return Err(format!(
            "RSC holds {} bytes, needs {needed} for {count} textures",
            data.len()
        ));
    }

    let mut textures = Vec::with_capacity(count);
    for index in 0..count {
        let start = header + index * per_texture;
        let raw = &data[start..start + per_texture];
        let mut rgba = Vec::with_capacity(TEXTURE_SIZE * TEXTURE_SIZE * 4);
        for pair in raw.chunks_exact(2) {
            let value = u16::from_le_bytes([pair[0], pair[1]]);
            let r = (((value >> 10) & 0x1f) as u32 * 255 / 31) as u8;
            let g = (((value >> 5) & 0x1f) as u32 * 255 / 31) as u8;
            let b = ((value & 0x1f) as u32 * 255 / 31) as u8;
            rgba.extend_from_slice(&[r, g, b, 255]);
        }
        textures.push(rgba);
    }
    Ok(textures)
}

const MIN_SPAWN_HEIGHT: f32 = 3.0;
const MAX_SPAWN_HEIGHT: f32 = 70.0;
const MAX_SPAWN_RELIEF: f32 = 2.0;

/// Largest height difference between a cell and anything within two cells
/// (8 m), i.e. how uneven the ground under the player's feet is.
fn local_relief(map: &AreaMap, i: usize, j: usize) -> f32 {
    let height = map.height_at(i, j);
    let mut relief: f32 = 0.0;
    for dj in -2i32..=2 {
        for di in -2i32..=2 {
            let x = (i as i32 + di).clamp(0, map.cells as i32 - 1) as usize;
            let z = (j as i32 + dj).clamp(0, map.cells as i32 - 1) as usize;
            relief = relief.max((map.height_at(x, z) - height).abs());
        }
    }
    relief
}

fn pick_in(map: &AreaMap, from: usize, to: usize, step: usize) -> Option<(usize, usize)> {
    let mut best: Option<(f32, usize, usize)> = None;
    for j in (from..to).step_by(step) {
        for i in (from..to).step_by(step) {
            let height = map.height_at(i, j);
            if height < MIN_SPAWN_HEIGHT || height > MAX_SPAWN_HEIGHT {
                continue;
            }
            let relief = local_relief(map, i, j);
            if relief > MAX_SPAWN_RELIEF {
                continue;
            }
            let score = relief * 4.0 + (height - 18.0).abs() * 0.05;
            if best.is_none_or(|(best_score, _, _)| score < best_score) {
                best = Some((score, i, j));
            }
        }
    }
    best.map(|(_, i, j)| (i, j))
}

fn fallback_pick(map: &AreaMap) -> (usize, usize) {
    let mut best = (f32::MAX, map.cells / 2, map.cells / 2);
    for j in (8..map.cells - 8).step_by(16) {
        for i in (8..map.cells - 8).step_by(16) {
            let height = map.height_at(i, j);
            let relief = local_relief(map, i, j);
            let deep_water = if height < 1.0 {
                (1.0 - height) * 50.0
            } else {
                0.0
            };
            let score = relief * 2.0 + deep_water + (height - 18.0).abs() * 0.02;
            if score < best.0 {
                best = (score, i, j);
            }
        }
    }
    (best.1, best.2)
}

/// A flat, dry, walkable starting point plus the direction of the highest peak.
///
/// The originals do not choose this: `CreateTMap` collects the cells the area's
/// authors flagged 254 in the object map into `LandingList`, and `PlaceHunter`
/// drops the hunter on one of them (`timeGetTime() % LandingList.PCount`).
/// Those cells are the ones kept clear of props, so a hunt never opens inside a
/// building or under a bridge.
pub fn find_spawn(map: &AreaMap) -> (Vec3, Vec3) {
    let (i, j) = landing_cell(map).unwrap_or_else(|| {
        let centre = map.cells / 2;
        let span = map.cells / 4;
        pick_in(map, centre - span, centre + span, 4)
            .or_else(|| pick_in(map, 8, map.cells - 8, 8))
            .unwrap_or_else(|| fallback_pick(map))
    });

    let position = Vec3::new(
        i as f32 * CELL_SIZE - map.half(),
        map.height_at(i, j),
        j as f32 * CELL_SIZE - map.half(),
    );

    let mut peak = (0.0f32, 0usize, 0usize);
    for j in (0..map.cells).step_by(16) {
        for i in (0..map.cells).step_by(16) {
            let height = map.height_at(i, j);
            if height > peak.0 {
                peak = (height, i, j);
            }
        }
    }
    let peak_position = Vec3::new(
        peak.1 as f32 * CELL_SIZE - map.half(),
        0.0,
        peak.2 as f32 * CELL_SIZE - map.half(),
    );

    let mut forward = peak_position - position;
    forward.y = 0.0;
    if forward.length_squared() < 100.0 {
        forward = Vec3::NEG_Z;
    }
    (position, forward.normalize())
}

/// One of the map's landing cells, picked by the area so a hunt always opens the
/// same way. The originals roll a fresh one every time.
/// Every cell the area's authors flagged 254, in map order. The trophy room's
/// are its mounting points: `PlaceTrophy` stands one record on each.
pub fn landing_cells(map: &AreaMap) -> Vec<(usize, usize)> {
    let mut landings = Vec::new();
    for j in 0..map.cells {
        for i in 0..map.cells {
            if map.object_map[j * map.cells + i] == 254 {
                landings.push((i, j));
            }
        }
    }
    landings
}

fn landing_cell(map: &AreaMap) -> Option<(usize, usize)> {
    let landings = landing_cells(map);
    if landings.is_empty() {
        return None;
    }
    let mut seed = (map.number as u64)
        .wrapping_mul(0x9E37_79B9_7F4A_7C15)
        .wrapping_add(map.cells as u64 + 0x51_00C1);
    seed ^= seed >> 29;
    seed = seed.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    Some(landings[(seed >> 32) as usize % landings.len()])
}

#[derive(Default)]
struct TerrainBuilder {
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    colors: Vec<[f32; 4]>,
    uvs: Vec<[f32; 2]>,
    indices: Vec<u32>,
    lookup: HashMap<(u32, u32), u32>,
}

impl TerrainBuilder {
    fn vertex(&mut self, map: &AreaMap, i: usize, j: usize) -> u32 {
        let key = (i as u32, j as u32);
        if let Some(&index) = self.lookup.get(&key) {
            return index;
        }

        let index = self.positions.len() as u32;
        let height = map.height_at(i, j);
        let left = map.height_at(i.saturating_sub(1), j);
        let right = map.height_at(i + 1, j);
        let back = map.height_at(i, j.saturating_sub(1));
        let front = map.height_at(i, j + 1);
        let normal = Vec3::new(
            -(right - left) / (2.0 * CELL_SIZE),
            1.0,
            -(front - back) / (2.0 * CELL_SIZE),
        )
        .normalize();

        let x = i as f32 * CELL_SIZE - map.half();
        let z = j as f32 * CELL_SIZE - map.half();
        let shade = map.shade_at(i, j);

        self.positions.push([x, height, z]);
        self.normals.push([normal.x, normal.y, normal.z]);
        self.colors.push([shade, shade, shade, 1.0]);
        // The shader derives tiled UVs from the world position, but keep the
        // standard mesh layout valid for the material pipeline.
        self.uvs.push([x / CELL_SIZE, z / CELL_SIZE]);
        self.lookup.insert(key, index);
        index
    }

    fn triangle(&mut self, map: &AreaMap, corners: [(usize, usize); 3]) {
        let a = self.vertex(map, corners[0].0, corners[0].1);
        let b = self.vertex(map, corners[1].0, corners[1].1);
        let c = self.vertex(map, corners[2].0, corners[2].1);
        self.indices.extend_from_slice(&[a, b, c]);
    }

    fn into_mesh(self) -> Mesh {
        let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
        mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, self.positions);
        mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, self.normals);
        mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, self.colors);
        mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, self.uvs);
        mesh.insert_indices(Indices::U32(self.indices));
        mesh
    }
}

/// Cells along one side of a terrain chunk. The later games are 1024 cells
/// across, so 64-cell chunks cut an island into 256 pieces of 128 m: small
/// enough that the frustum drops most of the ground behind the hunter, large
/// enough that the extra draw calls are lost in the noise.
pub const TERRAIN_CHUNK: usize = 64;

/// The area's ground as one shared-vertex mesh per chunk, in world space so
/// each chunk carries its own bounds and is culled on its own. Neighbouring
/// chunks each build their own copy of the shared border vertices, so the
/// surface meets without a seam; per-cell texture lookups and the diagonal
/// split for Carnivores 1 happen in the terrain shader.
pub fn build_terrain_chunks(map: &AreaMap, chunk: usize) -> Vec<Mesh> {
    let started = Instant::now();
    let cells = map.cells;
    let chunk = chunk.max(1);
    let mut meshes = Vec::new();
    let mut vertices = 0usize;

    let mut j0 = 0;
    while j0 < cells {
        let j1 = (j0 + chunk).min(cells);
        let mut i0 = 0;
        while i0 < cells {
            let i1 = (i0 + chunk).min(cells);
            let mut builder = TerrainBuilder::default();
            for j in j0..j1 {
                for i in i0..i1 {
                    // Cells are split along the b-c diagonal, matching the original.
                    builder.triangle(map, [(i, j), (i, j + 1), (i + 1, j)]);
                    builder.triangle(map, [(i + 1, j), (i, j + 1), (i + 1, j + 1)]);
                }
            }
            vertices += builder.positions.len();
            meshes.push(builder.into_mesh());
            i0 = i1;
        }
        j0 = j1;
    }

    info!(
        "built terrain for {} in {:.0} ms ({} chunks, {} triangles, {} vertices)",
        map.source.display(),
        started.elapsed().as_secs_f32() * 1000.0,
        meshes.len(),
        cells * cells * 2,
        vertices
    );
    meshes
}

/// All ground textures as one mipmapped array texture, one layer per original
/// texture index. The shader rotates the sampling UV per cell from its flags,
/// so the original quarter-turn rotation is kept without extra array layers.
pub fn build_texture_array(map: &AreaMap) -> Option<Image> {
    let layers = map.textures.len();
    if layers == 0 {
        return None;
    }
    let (size, _) = texture_extent();
    let size = size as usize;

    let mut levels: Vec<Vec<Vec<u8>>> = vec![map.textures.clone()];
    let mut width = size;
    let mut height = size;
    while width > 1 || height > 1 {
        let next_width = (width / 2).max(1);
        let next_height = (height / 2).max(1);
        let previous = levels.last().expect("mip level exists");
        let mut next = Vec::with_capacity(layers);
        for pixels in previous {
            let mut down = vec![0u8; next_width * next_height * 4];
            for y in 0..next_height {
                for x in 0..next_width {
                    let mut sum = [0u32; 4];
                    for dy in 0..2 {
                        for dx in 0..2 {
                            let sx = (x * 2 + dx).min(width - 1);
                            let sy = (y * 2 + dy).min(height - 1);
                            let offset = (sy * width + sx) * 4;
                            for channel in 0..4 {
                                sum[channel] += pixels[offset + channel] as u32;
                            }
                        }
                    }
                    let offset = (y * next_width + x) * 4;
                    for channel in 0..4 {
                        down[offset + channel] = (sum[channel] / 4) as u8;
                    }
                }
            }
            next.push(down);
        }
        levels.push(next);
        width = next_width;
        height = next_height;
    }

    // Array texture data is mip-major: every layer of level 0, then every layer
    // of level 1, and so on.
    let mut data = Vec::new();
    for level in &levels {
        for pixels in level {
            data.extend_from_slice(pixels);
        }
    }

    let mut image = Image::new_uninit(
        Extent3d {
            width: size as u32,
            height: size as u32,
            depth_or_array_layers: layers as u32,
        },
        TextureDimension::D2,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    );
    image.texture_descriptor.mip_level_count = levels.len() as u32;
    image.data_order = TextureDataOrder::MipMajor;
    image.texture_view_descriptor = Some(TextureViewDescriptor {
        dimension: Some(TextureViewDimension::D2Array),
        ..default()
    });
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::Repeat,
        mipmap_filter: ImageFilterMode::Linear,
        ..default()
    });
    image.data = Some(data);
    Some(image)
}

/// Two Rgba8Uint data textures: per cell the primary and secondary texture
/// index, and the cell flags (rotation and reverse split).
pub fn build_index_maps(map: &AreaMap) -> (Image, Image) {
    let cells = map.cells;
    let count = map.textures.len().max(1);
    let mut indices = Vec::with_capacity(cells * cells * 4);
    let mut flags = Vec::with_capacity(cells * cells * 4);

    for cell in 0..cells * cells {
        let first = (map.tex1[cell] as usize).min(count - 1) as u16;
        let second = if map.tex2.is_empty() {
            first
        } else {
            (map.tex2[cell] as usize).min(count - 1) as u16
        };
        indices.extend_from_slice(&[
            first as u8,
            (first >> 8) as u8,
            second as u8,
            (second >> 8) as u8,
        ]);
        let cell_flags = map.cell_flags[cell];
        flags.extend_from_slice(&[
            cell_flags as u8,
            (cell_flags >> 8) as u8,
            0,
            0,
        ]);
    }

    (data_image(cells, indices), data_image(cells, flags))
}

/// Average linear colour of every cell, with a full mip chain. The terrain
/// shader samples a low mip for a wide colour fade and the base level as the
/// cell's own average, so texture detail can be kept while its colour shifts
/// over many cells.
pub fn build_cell_colours(map: &AreaMap) -> Image {
    let cells = map.cells;
    let count = map.textures.len().max(1);
    let averages: Vec<[f32; 3]> = map
        .textures
        .iter()
        .map(|pixels| average_linear(pixels))
        .collect();

    let mut base: Vec<[f32; 3]> = Vec::with_capacity(cells * cells);
    for cell in 0..cells * cells {
        let first = (map.tex1[cell] as usize).min(count - 1);
        let mut colour = averages.get(first).copied().unwrap_or([0.0; 3]);
        if map.kind == MapKind::Carnivores {
            let second = if map.tex2.is_empty() {
                first
            } else {
                (map.tex2[cell] as usize).min(count - 1)
            };
            if let Some(other) = averages.get(second) {
                for channel in 0..3 {
                    colour[channel] = (colour[channel] + other[channel]) * 0.5;
                }
            }
        }
        base.push(colour);
    }

    let mut levels = vec![base];
    let mut width = cells;
    while width > 1 && levels.len() < 6 {
        let next_width = width / 2;
        let previous = levels.last().expect("mip level exists");
        let mut next = Vec::with_capacity(next_width * next_width);
        for y in 0..next_width {
            for x in 0..next_width {
                let mut sum = [0.0f32; 3];
                for dy in 0..2 {
                    for dx in 0..2 {
                        let pixel = previous[(y * 2 + dy) * width + x * 2 + dx];
                        for channel in 0..3 {
                            sum[channel] += pixel[channel];
                        }
                    }
                }
                next.push([
                    sum[0] * 0.25,
                    sum[1] * 0.25,
                    sum[2] * 0.25,
                ]);
            }
        }
        levels.push(next);
        width = next_width;
    }

    let mut data = Vec::new();
    for level in &levels {
        for colour in level {
            for channel in 0..3 {
                data.push((colour[channel].clamp(0.0, 1.0) * 255.0).round() as u8);
            }
            data.push(255);
        }
    }

    let mut image = Image::new_uninit(
        Extent3d {
            width: cells as u32,
            height: cells as u32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        TextureFormat::Rgba8Unorm,
        RenderAssetUsages::default(),
    );
    image.texture_descriptor.mip_level_count = levels.len() as u32;
    image.data_order = TextureDataOrder::MipMajor;
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::ClampToEdge,
        address_mode_v: ImageAddressMode::ClampToEdge,
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        mipmap_filter: ImageFilterMode::Linear,
        ..default()
    });
    image.data = Some(data);
    image
}

fn average_linear(pixels: &[u8]) -> [f32; 3] {
    let mut total = [0.0f32; 3];
    for pixel in pixels.chunks_exact(4) {
        for channel in 0..3 {
            total[channel] += srgb_to_linear(pixel[channel]);
        }
    }
    let count = (pixels.len() / 4).max(1) as f32;
    [
        total[0] / count,
        total[1] / count,
        total[2] / count,
    ]
}

fn srgb_to_linear(value: u8) -> f32 {
    let value = value as f32 / 255.0;
    if value <= 0.04045 {
        value / 12.92
    } else {
        ((value + 0.055) / 1.055).powf(2.4)
    }
}

fn data_image(cells: usize, data: Vec<u8>) -> Image {
    Image::new(
        Extent3d {
            width: cells as u32,
            height: cells as u32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8Uint,
        RenderAssetUsages::default(),
    )
}

/// Texture dimensions are fixed for every original RSC.
pub fn texture_extent() -> (u32, u32) {
    (TEXTURE_SIZE as u32, TEXTURE_SIZE as u32)
}
