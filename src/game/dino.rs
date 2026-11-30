//! Original dinosaur models from the `.CAR` files.
//!
//! A CAR is the animated version of the 3DF scenery format: a 52-byte header,
//! 64-byte triangle records, 16-byte vertices, a 256-pixel-wide RGB555
//! texture, then one block per animation. Each animation stores absolute vertex
//! positions as `int16` in 1/16 cm, so the engine can swap poses without a
//! skeleton. Standalone CAR files use centimetres in every game; only the 3DF
//! models embedded in an RSC are doubled and Z-reflected for Carnivores 2.

use std::fs;
use std::path::Path;
use std::sync::Arc;

use bevy::asset::RenderAssetUsages;
use bevy::image::{ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor};
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

use crate::content;
use crate::game::terrain::MapKind;

const HEADER_SIZE: usize = 52;
const FACE_SIZE: usize = 64;
const VERTEX_SIZE: usize = 16;
/// Animation coordinates are fixed point with sixteen steps per centimetre.
const ANIMATION_STEPS: f32 = 16.0;
/// `sfOpacity` and `sfTransparent` from the original `TFace::Flags`.
const FACE_OPACITY: u16 = 4;
const FACE_TRANSPARENT: u16 = 8;

pub struct Animation {
    pub name: String,
    /// Playback rate in frames per second.
    pub fps: f32,
    pub frames: Vec<Vec<[i16; 3]>>,
}

pub struct Model {
    /// One entry per triangle corner, already in metres.
    pub vertices: Vec<[f32; 3]>,
    /// CAR vertex index for each entry in `vertices`.
    pub source: Vec<u32>,
    pub normals: Vec<[f32; 3]>,
    pub uvs: Vec<[f32; 2]>,
    /// RGBA8 texture.
    pub texture: Vec<u8>,
    pub texture_width: u32,
    pub texture_height: u32,
    pub animations: Vec<Animation>,
    /// The CAR's sound effects, by name, as 16-bit PCM: `LoadCharacterInfo`
    /// stores them after the animations and the console plays them by index.
    pub sounds: Vec<(String, Vec<u8>)>,
    pub height: f32,
    /// One entry per triangle corner: the original draws these faces at 44 %
    /// alpha (`sfTransparent`, blended instead of textured).
    pub transparent: Vec<bool>,
    /// One entry per triangle corner: the face carries `sfOpacity`, so it is
    /// drawn with the black texels keyed out. Other faces keep their black
    /// pixels — several models paint real detail in black.
    pub cutout: Vec<bool>,
    /// Whether any face carries `sfOpacity`.
    pub opacity: bool,
    animation_scale: f32,
}

impl Model {
    pub fn find_animation(&self, needles: &[&str]) -> Option<usize> {
        for needle in needles {
            if let Some(index) = self
                .animations
                .iter()
                .position(|animation| animation.name.to_ascii_lowercase().contains(needle))
            {
                return Some(index);
            }
        }
        None
    }

    /// Index of the clip whose name ends with `suffix`, ignoring case. The
    /// flight clips are `Dim_fly` / `Dim_fly1`, where a plain substring search
    /// for "fly" would pick the glide.
    pub fn find_ending(&self, suffix: &str) -> Option<usize> {
        let suffix = suffix.to_ascii_lowercase();
        self.animations
            .iter()
            .position(|animation| animation.name.to_ascii_lowercase().ends_with(&suffix))
    }

    /// Vertices for `animation` at `seconds`, interpolated between frames.
    pub fn pose(&self, animation: usize, seconds: f32, looping: bool) -> Vec<[f32; 3]> {
        let Some(animation) = self.animations.get(animation) else {
            return self.vertices.clone();
        };
        let frames = animation.frames.len();
        if frames == 0 {
            return self.vertices.clone();
        }

        let ticks = (seconds.max(0.0) * animation.fps).max(0.0);
        let (first, second, blend) = if looping {
            let first = (ticks as usize) % frames;
            (first, (first + 1) % frames, ticks.fract())
        } else {
            let last = frames - 1;
            let first = (ticks as usize).min(last);
            (first, (first + 1).min(last), ticks.fract())
        };
        let a = &animation.frames[first];
        let b = &animation.frames[second];

        self.source
            .iter()
            .map(|&index| {
                let index = index as usize;
                let (a, b) = (a[index], b[index]);
                let scale = self.animation_scale;
                [
                    (a[0] as f32 + (b[0] - a[0]) as f32 * blend) * scale,
                    (a[1] as f32 + (b[1] - a[1]) as f32 * blend) * scale,
                    (a[2] as f32 + (b[2] - a[2]) as f32 * blend) * scale,
                ]
            })
            .collect()
    }
}

/// Loads the model for a species, preferring the current game's data and
/// falling back to the other two games when only they have that animal.
pub fn load(kind: MapKind, species: usize) -> Result<Arc<Model>, String> {
    let info = content::SPECIES
        .get(species)
        .ok_or_else(|| format!("no species {species}"))?;
    let candidates = candidates(species);
    let mut roots = vec![kind, MapKind::Carnivores, MapKind::Carnivores2, MapKind::IceAge];
    roots.dedup();

    for root in roots {
        let root_dir = root.data_root();
        let directory = Path::new(&root_dir);
        let entries = match fs::read_dir(directory) {
            Ok(entries) => entries,
            Err(_) => continue,
        };
        let files: Vec<_> = entries.flatten().map(|entry| entry.path()).collect();
        for candidate in candidates {
            let Some(path) = files.iter().find(|path| {
                path.file_name()
                    .and_then(|name| name.to_str())
                    .is_some_and(|name| name.eq_ignore_ascii_case(candidate))
            }) else {
                continue;
            };
            let data = fs::read(path).map_err(|error| format!("{}: {error}", path.display()))?;
            let model = parse(&data)
                .map(Arc::new)
                .map_err(|error| format!("{} ({}): {error}", path.display(), info.name))?;
            debug!(
                species = %info.name,
                triangles = model.vertices.len() / 3,
                animations = model.animations.len(),
                "loaded CAR model"
            );
            return Ok(model);
        }
    }

    Err(format!("no CAR model for {}", info.name))
}

/// Loads a specific CAR file, used for the first-person weapon models.
pub fn load_file(path: &Path) -> Result<Arc<Model>, String> {
    let data = fs::read(path).map_err(|error| format!("{}: {error}", path.display()))?;
    parse(&data)
        .map(Arc::new)
        .map_err(|error| format!("{}: {error}", path.display()))
}

/// Model file per species, in preference order. Species that only exist in
/// Carnivores 2 fall back to the closest Carnivores 1 animal.
fn candidates(species: usize) -> &'static [&'static str] {
    const FILES: [&[&str]; 17] = [
        &["PAR2.CAR"],
        &["PACH.CAR"],
        &["ANKYLO1.CAR", "STEGO.CAR"],
        &["STEGO.CAR"],
        &["CHASMOSA.CAR", "TRICER.CAR"],
        &["TRICER.CAR"],
        &["ALLO.CAR"],
        &["VELO2.CAR"],
        &["SPINO.CAR", "ALLO.CAR"],
        &["CERATO1.CAR", "ALLO.CAR"],
        &["TIREX.CAR"],
        // Ambients: the island's own wildlife, all three games' files.
        &["MOSH.CAR"],
        &["GALL.CAR"],
        &["DIMOR2.CAR", "DIMOR.CAR"],
        &["PTERA.CAR", "DIMOR2.CAR"],
        &["DIMET.CAR"],
        &["BRACHI1.CAR", "BRACHI.CAR"],
    ];
    FILES.get(species).copied().unwrap_or(&["PAR2.CAR"])
}

fn parse(data: &[u8]) -> Result<Model, String> {
    if data.len() < HEADER_SIZE {
        return Err("truncated CAR header".to_string());
    }
    let animations = u32_at(data, 0x20)? as usize;
    let sounds = u32_at(data, 0x24)? as usize;
    let vertex_count = u32_at(data, 0x28)? as usize;
    let face_count = u32_at(data, 0x2C)? as usize;
    let texture_size = u32_at(data, 0x30)? as usize;

    let faces_start = HEADER_SIZE;
    let vertices_start = faces_start + face_count * FACE_SIZE;
    let texture_start = vertices_start + vertex_count * VERTEX_SIZE;
    let texture_end = texture_start + texture_size;
    if texture_end > data.len() {
        return Err("geometry is out of bounds".to_string());
    }

    let scale = 0.01;
    let mut rest = Vec::with_capacity(vertex_count);
    for vertex in 0..vertex_count {
        let at = vertices_start + vertex * VERTEX_SIZE;
        rest.push([
            f32_at(data, at)? * scale,
            f32_at(data, at + 4)? * scale,
            f32_at(data, at + 8)? * scale,
        ]);
    }
    let height = rest.iter().fold(0.0f32, |max, vertex| max.max(vertex[1]));

    let width = 256usize;
    let texture_height = (texture_size / 2 / width) as u32;
    let mut texture = Vec::with_capacity(width * texture_height as usize * 4);
    for pixel in 0..(width as usize * texture_height as usize) {
        let value = u16::from_le_bytes([
            data[texture_start + pixel * 2],
            data[texture_start + pixel * 2 + 1],
        ]);
        texture.push((((value >> 10) & 0x1f) as u32 * 255 / 31) as u8);
        texture.push((((value >> 5) & 0x1f) as u32 * 255 / 31) as u8);
        texture.push(((value & 0x1f) as u32 * 255 / 31) as u8);
        // `GenerateAlphaFlags` only keys texel 0 for models that use the
        // opacity flag; everything else stays fully opaque.
        texture.push(255);
    }

    let mut vertices = Vec::with_capacity(face_count * 3);
    let mut source = Vec::with_capacity(face_count * 3);
    let mut normals = Vec::with_capacity(face_count * 3);
    let mut uvs = Vec::with_capacity(face_count * 3);
            let mut transparent = Vec::with_capacity(face_count * 3);
        let mut cutout = Vec::with_capacity(face_count * 3);
        let mut indices = Vec::with_capacity(face_count * 3);
        let mut opacity = false;

    for face in 0..face_count {
        let at = faces_start + face * FACE_SIZE;
        let corners = [u32_at(data, at)?, u32_at(data, at + 4)?, u32_at(data, at + 8)?];
        if corners.iter().any(|&corner| corner as usize >= vertex_count) {
            continue;
        }
        // `TFace` is v1,v2,v3, then tax,tbx,tcx and tay,tby,tcy, then flags.
        let u = [
            i32_at(data, at + 12)?,
            i32_at(data, at + 16)?,
            i32_at(data, at + 20)?,
        ];
        let v = [
            i32_at(data, at + 24)?,
            i32_at(data, at + 28)?,
            i32_at(data, at + 32)?,
        ];
        let flags = u16_at(data, at + 36)?;
        let keyed = flags & FACE_OPACITY != 0;
        opacity |= keyed;
        let see_through = flags & FACE_TRANSPARENT != 0;

        let points = corners.map(|corner| Vec3::from(rest[corner as usize]));
        let normal = (points[1] - points[0])
            .cross(points[2] - points[0])
            .normalize_or_zero();
        let base = vertices.len() as u32;
        for corner in 0..3 {
            vertices.push(points[corner].to_array());
            source.push(corners[corner]);
            normals.push(normal.to_array());
            transparent.push(see_through);
            cutout.push(keyed);
            uvs.push([
                u[corner] as f32 / width as f32,
                v[corner] as f32 / texture_height.max(1) as f32,
            ]);
            indices.push(base + corner as u32);
        }
    }

    let mut position = texture_end;
    let mut clips = Vec::with_capacity(animations);
    for index in 0..animations {
        if position + 40 > data.len() {
            return Err(format!("animation {index} header is out of bounds"));
        }
        let name = String::from_utf8_lossy(&data[position..position + 32])
            .trim_end_matches('\0')
            .trim()
            .to_string();
        let fps = u32_at(data, position + 32)? as f32;
        let frames = u32_at(data, position + 36)? as usize;
        position += 40;
        let needed = frames * vertex_count * 6;
        if position + needed > data.len() {
            return Err(format!("animation {index} frames are out of bounds"));
        }
        let mut poses = Vec::with_capacity(frames);
        for _ in 0..frames {
            let mut frame = Vec::with_capacity(vertex_count);
            for _ in 0..vertex_count {
                frame.push([
                    i16::from_le_bytes([data[position], data[position + 1]]),
                    i16::from_le_bytes([data[position + 2], data[position + 3]]),
                    i16::from_le_bytes([data[position + 4], data[position + 5]]),
                ]);
                position += 6;
            }
            poses.push(frame);
        }
        clips.push(Animation {
            name,
            fps: if fps > 0.0 { fps } else { 10.0 },
            frames: poses,
        });
    }

    // Sound blocks follow the animations: a 32-byte name, a byte length and
    // that much PCM. A truncated tail is dropped rather than discarding a
    // perfectly good model — only the transport's cues are read from here.
    let mut clips_sound = Vec::new();
    for _ in 0..sounds {
        let Some(header) = data.get(position..position + 36) else {
            break;
        };
        let name = String::from_utf8_lossy(&header[..32])
            .trim_end_matches('\0')
            .trim()
            .to_string();
        let length =
            u32::from_le_bytes([header[32], header[33], header[34], header[35]]) as usize;
        let Some(pcm) = data.get(position + 36..position + 36 + length) else {
            break;
        };
        clips_sound.push((name, pcm.to_vec()));
        position += 36 + length;
    }

    if vertices.is_empty() || texture_height == 0 {
        return Err("model has no drawable geometry".to_string());
    }

    Ok(Model {
        vertices,
        source,
        normals,
        uvs,
        texture,
        texture_width: width as u32,
        texture_height,
        animations: clips,
        sounds: clips_sound,
        height,
        transparent,
        cutout,
        opacity,
        animation_scale: scale / ANIMATION_STEPS,
    })
}

/// Corners of the solid surface: every face without `sfOpacity`.
pub fn plain_corners(model: &Model) -> Vec<usize> {
    (0..model.vertices.len())
        .filter(|&corner| !model.cutout[corner])
        .collect()
}

/// Corners of the faces that need the keyed texture.
pub fn cutout_corners(model: &Model) -> Vec<usize> {
    (0..model.vertices.len())
        .filter(|&corner| model.cutout[corner])
        .collect()
}

/// Builds a mesh from a subset of the model's triangle corners, used to split
/// the first-person weapon into its opaque and see-through faces.
pub fn build_mesh_part(model: &Model, corners: &[usize]) -> Mesh {
    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
    mesh.insert_attribute(
        Mesh::ATTRIBUTE_POSITION,
        corners.iter().map(|&i| model.vertices[i]).collect::<Vec<_>>(),
    );
    mesh.insert_attribute(
        Mesh::ATTRIBUTE_NORMAL,
        corners.iter().map(|&i| model.normals[i]).collect::<Vec<_>>(),
    );
    mesh.insert_attribute(
        Mesh::ATTRIBUTE_UV_0,
        corners.iter().map(|&i| model.uvs[i]).collect::<Vec<_>>(),
    );
    mesh.insert_indices(Indices::U32((0..corners.len() as u32).collect()));
    mesh
}

/// The plain texture: every face is fully opaque, black included.
pub fn build_texture(model: &Model) -> Image {
    texture_image(model, model.texture.clone())
}

/// The texture for `sfOpacity` faces, with black texels keyed out. The
/// originals use it to cut shapes — teeth, fronds, tool edges — out of a flat
/// quad, and only those faces get it: on the same model the solid surface keeps
/// its black pixels, which is why keying the whole texture punched holes in the
/// T-Rex and the Spinosaurus.
pub fn build_keyed_texture(model: &Model) -> Image {
    let mut texture = model.texture.clone();
    for pixel in texture.chunks_exact_mut(4) {
        if pixel[0] == 0 && pixel[1] == 0 && pixel[2] == 0 {
            pixel[3] = 0;
        }
    }
    texture_image(model, texture)
}

fn texture_image(model: &Model, texture: Vec<u8>) -> Image {
    let mut image = Image::new(
        Extent3d {
            width: model.texture_width,
            height: model.texture_height,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        texture,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    );
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::ClampToEdge,
        address_mode_v: ImageAddressMode::ClampToEdge,
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        mipmap_filter: ImageFilterMode::Linear,
        ..default()
    });
    image
}

fn u16_at(data: &[u8], offset: usize) -> Result<u16, String> {
    if offset + 2 > data.len() {
        return Err("read past end of CAR".to_string());
    }
    Ok(u16::from_le_bytes([data[offset], data[offset + 1]]))
}

fn u32_at(data: &[u8], offset: usize) -> Result<u32, String> {
    if offset + 4 > data.len() {
        return Err("read past end of CAR".to_string());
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
