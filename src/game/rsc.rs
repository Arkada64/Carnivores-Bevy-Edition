//! Original scenery from the area RSC files.
//!
//! After the 128×128 ground textures every RSC stores its 3DF models (the
//! trees, rocks, bushes and landmarks), then the 256×256 sky textures. The
//! area `.MAP` object map says which model sits on which 4 m cell, and its
//! flags give the model's rotation.
//!
//! Models are combined into one mesh per model so an area with thousands of
//! plants still costs one draw call per model instead of one per plant.

use std::fs;

use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;

use crate::game::terrain::{self, AreaMap, CELL_SIZE, MapKind};
use crate::game::upscaled;

const MODEL_HEADER: usize = 64;
const FACE_SIZE: usize = 64;
const VERTEX_SIZE: usize = 16;
const NODE_SIZE: usize = 48;
const BILLBOARD_SIZE: usize = 128 * 128 * 2;
const SKY_SIZE: usize = 256 * 256 * 2;
/// Original 3DF units are centimetres. Every game doubles the model
/// coordinates at load and reflects Z (x, y, z -> 2x, 2y, -2z) — see
/// `LoadModel` in the original `Resources.cpp`, which Carnivores, Carnivores 2
/// and Ice Age all share.
const C1_MODEL_SCALE: f32 = 0.015625;
const C2_MODEL_SCALE: f32 = 0.015625;
const FACE_OPACITY: u16 = 0x0004;

pub struct PropFace {
    pub indices: [u32; 3],
    pub uvs: [[f32; 2]; 3],
    pub flags: u16,
}

pub struct PropModel {
    pub vertices: Vec<[f32; 3]>,
    pub faces: Vec<PropFace>,
    /// RGBA8 texture, 256 px wide.
    pub texture: Vec<u8>,
    pub texture_width: u32,
    pub texture_height: u32,
    pub flags: u32,
}

pub struct Scenery {
    pub models: Vec<PropModel>,
    /// Original day cloud sheet, 256×256 RGB8.
    /// The area's original cloud sheet, still parsed out of the RSC. The port
    /// draws its own sky, so nothing reads it; it is kept so the loader keeps
    /// walking the same entries.
    #[allow(dead_code)]
    pub sky: Vec<u8>,
    /// The area's ambient beds and scattered sounds, when the file has them.
    pub ambience: Option<Ambience>,
}

impl Scenery {
    pub fn empty() -> Self {
        Self {
            models: Vec::new(),
            sky: Vec::new(),
            ambience: None,
        }
    }
}

/// One background bed, `Ambient[n]` in the originals' `Resources.cpp`.
pub struct AmbientLoop {
    /// Raw 22 050 Hz 16-bit mono PCM.
    pub pcm: Vec<u8>,
    /// Mixer volume, 0..256 like the originals.
    pub volume: u16,
    /// Sounds scattered over the bed while it plays.
    pub random: Vec<RandomSound>,
}

/// One `TRD` entry: a one-shot that turns up every so often.
pub struct RandomSound {
    /// Index into [`Ambience::sounds`].
    pub sound: usize,
    pub volume: u16,
    /// Seconds between plays, on average: the originals roll
    /// `RFreq / 2 + rand(RFreq)`.
    pub every: u16,
}

pub struct Ambience {
    pub loops: Vec<AmbientLoop>,
    /// `RandSound[]`: the one-shots the beds scatter around the hunter.
    pub sounds: Vec<Vec<u8>>,
}

/// Wraps the RSC's raw PCM in a WAV header so the audio engine can play it.
pub fn pcm_wav(pcm: &[u8]) -> Vec<u8> {
    const RATE: u32 = 22_050;
    let mut wav = Vec::with_capacity(pcm.len() + 44);
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&((36 + pcm.len()) as u32).to_le_bytes());
    wav.extend_from_slice(b"WAVEfmt ");
    wav.extend_from_slice(&16u32.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes());
    wav.extend_from_slice(&RATE.to_le_bytes());
    wav.extend_from_slice(&(RATE * 2).to_le_bytes());
    wav.extend_from_slice(&2u16.to_le_bytes());
    wav.extend_from_slice(&16u16.to_le_bytes());
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&(pcm.len() as u32).to_le_bytes());
    wav.extend_from_slice(pcm);
    wav
}

pub fn load(kind: MapKind, number: u8) -> Result<Scenery, String> {
    let (_, rsc_path) = terrain::find_area_files(kind, number)?;
    read(
        kind,
        rsc_path,
        &format!("{} area {number}", kind.label()),
        &format!("area{number}"),
    )
}

/// The scenery of an area the originals named rather than numbered, such as the
/// trophy room's lodge.
pub fn load_named(kind: MapKind, name: &str) -> Result<Scenery, String> {
    let (_, rsc_path) = terrain::find_named_files(kind, name)?;
    read(
        kind,
        rsc_path,
        &format!("{} {name}", kind.label()),
        &name.to_ascii_lowercase(),
    )
}

/// `area` is the folder an upscaled sheet for this area would sit in, named the
/// way the data folders are (`area1`, `trophy`).
fn read(
    kind: MapKind,
    rsc_path: Option<std::path::PathBuf>,
    which: &str,
    area: &str,
) -> Result<Scenery, String> {
    let path = rsc_path.ok_or_else(|| format!("no RSC for {which}"))?;
    let data = fs::read(&path).map_err(|error| format!("cannot read {}: {error}", path.display()))?;
    parse(kind, &data, area).map_err(|error| format!("{}: {error}", path.display()))
}

fn parse(kind: MapKind, data: &[u8], area: &str) -> Result<Scenery, String> {
    let header = kind.rsc_header();
    if data.len() < header {
        return Err("truncated RSC header".to_string());
    }
    let texture_count = u32_at(data, 0)? as usize;
    let model_count = u32_at(data, 4)? as usize;

    let mut pos = header + texture_count * 128 * 128 * 2;
    let mut models = Vec::with_capacity(model_count);

    for index in 0..model_count {
        if pos + MODEL_HEADER > data.len() {
            return Err(format!("model {index} header is out of bounds"));
        }
        let flags = u32_at(data, pos + 28)?;
        let vert_count = u32_at(data, pos + 64)? as usize;
        let face_count = u32_at(data, pos + 68)? as usize;
        let node_count = u32_at(data, pos + 72)? as usize;
        let texture_size = u32_at(data, pos + 76)? as usize;
        pos += MODEL_HEADER + 16;

        let faces_start = pos;
        let vertices_start = faces_start + face_count * FACE_SIZE;
        let nodes_start = vertices_start + vert_count * VERTEX_SIZE;
        let texture_start = nodes_start + node_count * NODE_SIZE;
        let texture_end = texture_start + texture_size;
        if texture_end > data.len() {
            return Err(format!("model {index} geometry is out of bounds"));
        }

        let mut vertices = Vec::with_capacity(vert_count);
        for vertex in 0..vert_count {
            let at = vertices_start + vertex * VERTEX_SIZE;
            vertices.push([f32_at(data, at)?, f32_at(data, at + 4)?, f32_at(data, at + 8)?]);
        }

        let width = 256u32;
        let height = (texture_size / 2 / width as usize) as u32;
        let mut faces = Vec::with_capacity(face_count);
        for face in 0..face_count {
            let at = faces_start + face * FACE_SIZE;
            let indices = [u32_at(data, at)?, u32_at(data, at + 4)?, u32_at(data, at + 8)?];
            if indices.iter().any(|&value| value as usize >= vert_count) {
                continue;
            }
            let flags = u16::from_le_bytes([data[at + 36], data[at + 37]]);
            let mut uvs = [[0.0; 2]; 3];
            for (corner, &(u_offset, v_offset)) in
                [(12, 24), (16, 28), (20, 32)].iter().enumerate()
            {
                let u = i32_at(data, at + u_offset)?;
                let v = i32_at(data, at + v_offset)?;
                uvs[corner] = [
                    u as f32 / width as f32,
                    v as f32 / height.max(1) as f32,
                ];
            }
            faces.push(PropFace { indices, uvs, flags });
        }

        let mut texture = Vec::with_capacity(width as usize * height as usize * 4);
        if height > 0 {
            for pixel in 0..(width as usize * height as usize) {
                let value = u16::from_le_bytes([
                    data[texture_start + pixel * 2],
                    data[texture_start + pixel * 2 + 1],
                ]);
                let r = (((value >> 10) & 0x1f) as u32 * 255 / 31) as u8;
                let g = (((value >> 5) & 0x1f) as u32 * 255 / 31) as u8;
                let b = ((value & 0x1f) as u32 * 255 / 31) as u8;
                // Cut-outs are colour-keyed on black (the face opacity flag
                // says whether the face uses the key at all).
                let a = if r == 0 && g == 0 && b == 0 { 0 } else { 255 };
                texture.extend_from_slice(&[r, g, b, a]);
            }
        }

        // An upscaled sheet, when the experiment folder holds one, replaces the
        // original at its own resolution: UVs are fractions of the sheet, so a
        // larger picture needs no change anywhere else.
        let (texture, texture_width, texture_height) =
            match upscaled::model(kind, area, index) {
                Some((pixels, width, height)) => (pixels, width, height),
                None => (texture, width, height),
            };

        models.push(PropModel {
            vertices,
            faces,
            texture,
            texture_width,
            texture_height,
            flags,
        });

        pos = texture_end;
        if kind != MapKind::Carnivores {
            pos += BILLBOARD_SIZE;
        }
        if flags & (1 << 31) != 0 {
            if pos + 20 > data.len() {
                return Err(format!("model {index} animation is out of bounds"));
            }
            let vc1 = u32_at(data, pos + 4)? as usize;
            let frames = u32_at(data, pos + 16)? as usize;
            pos += 20 + frames * 3 * vc1 * 2;
        }
    }

    let sky = match kind {
        MapKind::Carnivores => decode_sky(data, pos)?,
        MapKind::Carnivores2 | MapKind::IceAge => {
            // The day sheet follows the dawn sheet.
            decode_sky(data, pos + SKY_SIZE)?
        }
    };

    // The sound blocks come after every sky sheet, and how many sheets a file
    // has varies, so the chain is found by walking forward until it lands on
    // the end of the file.
    let ambience = parse_ambience(data, pos);

    Ok(Scenery {
        models,
        sky,
        ambience,
    })
}

/// Finds the `RandSound` and `Ambient` blocks after the sky sheets.
fn parse_ambience(data: &[u8], start: usize) -> Option<Ambience> {
    for at in start..data.len().saturating_sub(8) {
        if let Some(found) = ambience_at(data, at) {
            return Some(found);
        }
    }
    None
}

fn ambience_at(data: &[u8], at: usize) -> Option<Ambience> {
    let mut pos = at;

    let count = u32_at(data, pos).ok()? as usize;
    pos += 4;
    if count > 64 {
        return None;
    }
    let mut sounds = Vec::with_capacity(count);
    for _ in 0..count {
        let length = u32_at(data, pos).ok()? as usize;
        pos += 4;
        if length == 0 || length > 3_000_000 || length % 2 != 0 {
            return None;
        }
        let end = pos.checked_add(length)?;
        sounds.push(data.get(pos..end)?.to_vec());
        pos = end;
    }

    let count = u32_at(data, pos).ok()? as usize;
    pos += 4;
    if !(1..=16).contains(&count) {
        return None;
    }
    let mut loops = Vec::with_capacity(count);
    for _ in 0..count {
        let length = u32_at(data, pos).ok()? as usize;
        pos += 4;
        if length == 0 || length > 3_000_000 || length % 2 != 0 {
            return None;
        }
        let end = pos.checked_add(length)?;
        let pcm = data.get(pos..end)?.to_vec();
        pos = end;

        // `rdata[16]`: RNumber, RVolume, RFreq and a spare word each.
        let rdata = data.get(pos..pos + 256)?;
        pos += 256;
        let random_count = u32_at(data, pos).ok()? as usize;
        pos += 4;
        let volume = u32_at(data, pos).ok()? as usize;
        pos += 4;
        if random_count > 16 || volume > 4096 {
            return None;
        }

        let mut random = Vec::with_capacity(random_count);
        for entry in 0..random_count {
            let base = entry * 16;
            let word = |offset: usize| {
                i32::from_le_bytes([
                    rdata[base + offset],
                    rdata[base + offset + 1],
                    rdata[base + offset + 2],
                    rdata[base + offset + 3],
                ])
            };
            let sound = word(0);
            if sound < 0 || sound as usize >= sounds.len() {
                return None;
            }
            random.push(RandomSound {
                sound: sound as usize,
                volume: word(4).clamp(0, 4096) as u16,
                every: word(8).clamp(1, 3600) as u16,
            });
        }
        loops.push(AmbientLoop {
            pcm,
            volume: volume as u16,
            random,
        });
    }

    // The chain has to account for the rest of the file, bar a short tail.
    if data.len().saturating_sub(pos) > 8000 {
        return None;
    }
    info!(
        "ambience: {} beds, {} scattered sounds",
        loops.len(),
        sounds.len()
    );
    Some(Ambience { loops, sounds })
}

fn decode_sky(data: &[u8], offset: usize) -> Result<Vec<u8>, String> {
    if offset + SKY_SIZE > data.len() {
        return Err("sky texture is out of bounds".to_string());
    }
    let mut pixels = Vec::with_capacity(256 * 256 * 3);
    for pixel in 0..256 * 256 {
        let value =
            u16::from_le_bytes([data[offset + pixel * 2], data[offset + pixel * 2 + 1]]);
        pixels.push((((value >> 10) & 0x1f) as u32 * 255 / 31) as u8);
        pixels.push((((value >> 5) & 0x1f) as u32 * 255 / 31) as u8);
        pixels.push(((value & 0x1f) as u32 * 255 / 31) as u8);
    }
    Ok(pixels)
}

#[derive(Default)]
struct PropBuilder {
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    uvs: Vec<[f32; 2]>,
    indices: Vec<u32>,
}

/// Places exactly the objects the area's authors placed in its object map, in
/// the original's own model mix. Every instance shares its model's mesh, so the
/// layout costs transforms rather than duplicated geometry.
/// One mesh per scenery model, in metres, shared by every instance of it.
pub struct PropMesh {
    pub model: usize,
    /// True when the model's faces colour-key black; needs an alpha mask.
    pub cutout: bool,
    pub mesh: Mesh,
}

/// One placed plant, rock or tree. Instances share their model's mesh, so a
/// large scatter costs transforms instead of duplicated geometry.
pub struct PropInstance {
    pub model: usize,
    pub transform: Transform,
    pub cast_shadow: bool,
}

pub struct Placement {
    pub meshes: Vec<PropMesh>,
    pub instances: Vec<PropInstance>,
}

pub fn build_props(map: &AreaMap, scenery: &Scenery, center: Vec3, radius: f32) -> Placement {
    let started = std::time::Instant::now();
    let (scale, flip_z) = match map.kind {
        MapKind::Carnivores => (C1_MODEL_SCALE, true),
        MapKind::Carnivores2 | MapKind::IceAge => (C2_MODEL_SCALE, true),
    };
    let cells = map.cells;
    let half = map.half();
    let radius_squared = radius * radius;

    let usable = |index: usize| {
        scenery
            .models
            .get(index)
            .is_some_and(|model| !model.faces.is_empty() && !model.texture.is_empty())
    };
    let mut meshes = Vec::new();
    let mut vertices = 0usize;
    for (index, model) in scenery.models.iter().enumerate() {
        if !usable(index) {
            continue;
        }
        let mut builder = PropBuilder::default();
        for face in &model.faces {
            let mut points = [Vec3::ZERO; 3];
            for corner in 0..3 {
                let vertex = Vec3::from(model.vertices[face.indices[corner] as usize]) * scale;
                points[corner] = if flip_z {
                    Vec3::new(vertex.x, vertex.y, -vertex.z)
                } else {
                    vertex
                };
            }
            let normal = (points[1] - points[0])
                .cross(points[2] - points[0])
                .normalize_or_zero();
            let base = builder.positions.len() as u32;
            for corner in 0..3 {
                builder.positions.push(points[corner].to_array());
                builder.normals.push(normal.to_array());
                builder.uvs.push(face.uvs[corner]);
            }
            builder
                .indices
                .extend_from_slice(&[base, base + 1, base + 2]);
        }
        if builder.indices.is_empty() {
            continue;
        }
        vertices += builder.positions.len();
        let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
        mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, builder.positions);
        mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, builder.normals);
        mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, builder.uvs);
        mesh.insert_indices(Indices::U32(builder.indices));
        meshes.push(PropMesh {
            model: index,
            cutout: model.faces.iter().any(|face| face.flags & FACE_OPACITY != 0),
            mesh,
        });
    }

    let mut instances = Vec::new();
    for j in 0..cells {
        for i in 0..cells {
            let cell = j * cells + i;
            let x = (i as f32 + 0.5) * CELL_SIZE - half;
            let z = (j as f32 + 0.5) * CELL_SIZE - half;
            if (x - center.x).powi(2) + (z - center.z).powi(2) > radius_squared {
                continue;
            }
            let object = map.object_map[cell];
            if object >= 254 || !usable(object as usize) {
                continue;
            }
            let model = &scenery.models[object as usize];
            // A prop stands on its own origin at the height of the cell's
            // centre, so on a slope it leaves a gap under its downhill side
            // and cuts into the uphill one. Sink every ground-fitted prop a
            // few centimetres, and a little more where the ground is steep:
            // the gap is buried and nothing else moves enough to see. Things
            // the map places at a height of their own (a bridge deck, a pier)
            // keep their y.
            let y = if model.flags & (1 << 2) != 0 {
                map.object_heights[cell] as f32 * map.kind.height_scale()
            } else {
                let slope = (map.height(x + CELL_SIZE, z) - map.height(x - CELL_SIZE, z))
                    .abs()
                    .max((map.height(x, z + CELL_SIZE) - map.height(x, z - CELL_SIZE)).abs())
                    * 0.5;
                map.height(x, z) - (0.06 + (slope * 0.5).min(0.12))
            };
            let yaw = match map.kind {
                MapKind::Carnivores => {
                    ((map.cell_flags[cell] >> 2) & 7) as f32 * std::f32::consts::TAU / 8.0
                }
                MapKind::Carnivores2 | MapKind::IceAge => {
                    ((map.cell_flags[cell] >> 2) & 3) as f32 * std::f32::consts::FRAC_PI_2
                }
            };
            instances.push(PropInstance {
                model: object as usize,
                transform: Transform::from_translation(Vec3::new(x, y, z))
                    .with_rotation(Quat::from_rotation_y(yaw)),
                cast_shadow: true,
            });
        }
    }

    info!(
        "placed {} scenery instances in {:.0} ms ({} model meshes, {} vertices, {:.0} m radius)",
        instances.len(),
        started.elapsed().as_secs_f32() * 1000.0,
        meshes.len(),
        vertices,
        radius
    );
    Placement { meshes, instances }
}


fn u32_at(data: &[u8], offset: usize) -> Result<u32, String> {
    if offset + 4 > data.len() {
        return Err("read past end of RSC".to_string());
    }
    Ok(u32::from_le_bytes([
        data[offset],
        data[offset + 1],
        data[offset + 2],
        data[offset + 3],
    ]))
}

fn i32_at(data: &[u8], offset: usize) -> Result<i32, String> {
    Ok(u32_at(data, offset)? as i32)
}

fn f32_at(data: &[u8], offset: usize) -> Result<f32, String> {
    Ok(f32::from_bits(u32_at(data, offset)?))
}
