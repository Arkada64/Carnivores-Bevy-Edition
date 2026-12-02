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
use bevy::render::render_resource::{Extent3d, TextureDataOrder, TextureDimension, TextureFormat};

use crate::content;
use crate::game::terrain::MapKind;
use crate::game::upscaled;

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
    /// Metres per animation step. The PC clips are in sixteenths of a
    /// centimetre, the mobile ones in eighths, so each loader sets it.
    pub(crate) animation_scale: f32,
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

    /// Whether a clip's name says what it is. The phones stub most of theirs as
    /// `<species>_animation_3`, which is a file name, not a role: there is no
    /// `idle` or `walk` in it to look up.
    pub fn named_clip(&self, index: usize) -> bool {
        self.animations
            .get(index)
            .is_some_and(|clip| !clip.name.contains("_animation_"))
    }

    /// How far a clip's vertices travel, averaged, in the clip's own units: a
    /// stride swings the legs the length of a step and an idle moves a hand's
    /// width, so this is what tells a calm clip from a gait when there is no
    /// name to go by.
    pub fn clip_travel(&self, index: usize) -> f32 {
        self.animations.get(index).map_or(0.0, clip_travel)
    }

    /// The calmest clip of a model: the one that moves least. A model whose
    /// clips have no roles to look up used to fall back to clip 0, which in
    /// every phone character table is the walk — so a dino standing still at the
    /// menu trotted on the spot.
    pub fn calm_clip(&self) -> usize {
        calm_clip(&self.animations)
    }

    /// Every clip about as calm as the calmest: a phone character has more than
    /// one still pose (an idle, a sleep) and none of them by name, so a resting
    /// animal rotates through them rather than freezing on one.
    pub fn calm_clips(&self) -> Vec<usize> {
        let calmest = self.calm_clip();
        let limit = self.clip_travel(calmest) * 3.0 + 1.0;
        self.animations
            .iter()
            .enumerate()
            .filter(|(_, clip)| !clip.frames.is_empty())
            .filter(|(index, _)| self.clip_travel(*index) <= limit)
            .map(|(index, _)| index)
            .collect()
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

/// Mean distance a clip's vertices travel, in the clip's own units.
fn clip_travel(clip: &Animation) -> f32 {
    let Some(first) = clip.frames.first() else {
        return 0.0;
    };
    if first.is_empty() {
        return 0.0;
    }
    let mut total = 0.0f64;
    for (vertex, start) in first.iter().enumerate() {
        let mut reach = 0.0f32;
        for frame in &clip.frames {
            let point = frame[vertex];
            let dx = (point[0] - start[0]) as f32;
            let dy = (point[1] - start[1]) as f32;
            let dz = (point[2] - start[2]) as f32;
            reach = reach.max((dx * dx + dy * dy + dz * dz).sqrt());
        }
        total += reach as f64;
    }
    (total / first.len() as f64) as f32
}

/// The clip that moves least. A silence of several still clips is broken by
/// length: a slow idle gives the eye more to read than a two-frame pose.
fn calm_clip(animations: &[Animation]) -> usize {
    let mut best = 0usize;
    let mut best_travel = f32::INFINITY;
    for (index, clip) in animations.iter().enumerate() {
        if clip.frames.is_empty() {
            continue;
        }
        let travel = clip_travel(clip);
        let better = travel < best_travel
            || (travel == best_travel && clip.frames.len() > animations[best].frames.len());
        if better {
            best = index;
            best_travel = travel;
        }
    }
    best
}

/// Loads the model for a species, preferring the current game's data and
/// falling back to the other two games when only they have that animal.
pub fn load(kind: MapKind, species: usize) -> Result<Arc<Model>, String> {
    let info = content::SPECIES
        .get(species)
        .ok_or_else(|| format!("no species {species}"))?;
    // The quarries the phone games carry have no `.CAR` at all: their mesh,
    // clips and skin are read straight out of the APKs.
    if let Some((game, name)) = mobile_species(species) {
        match crate::game::mobile::character(game, name) {
            Ok(character) => {
                let mut model = character.model;
                if let Some(model) = Arc::get_mut(&mut model) {
                    apply_upscaled_mobile(model, game, name);
                }
                debug!(
                    species = %info.name,
                    triangles = model.vertices.len() / 3,
                    animations = model.animations.len(),
                    texture = format!("{}x{}", model.texture_width, model.texture_height),
                    "loaded mobile model"
                );
                return Ok(model);
            }
            Err(error) => warn!("{error}; no CAR file either"),
        }
    }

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
            let mut model = parse(&data)
                .map_err(|error| format!("{} ({}): {error}", path.display(), info.name))?;
            apply_upscaled(&mut model, root, path);
            let model = Arc::new(model);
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

/// Loads one of a game's CAR files by name, preferring the hunt's own game's
/// data and falling back to the others the way [`load`] does. Every game ships
/// its own `HUNTER1.CAR`, so the hunter's body is that game's model.
pub fn load_named(kind: MapKind, candidates: &[&str]) -> Result<Arc<Model>, String> {
    let mut roots = vec![kind, MapKind::Carnivores, MapKind::Carnivores2, MapKind::IceAge];
    roots.dedup();
    for root in roots {
        let root_dir = root.data_root();
        let Ok(entries) = fs::read_dir(Path::new(&root_dir)) else {
            continue;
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
            return load_file(path);
        }
    }
    Err(format!("no CAR file matching {candidates:?}"))
}

/// Loads a specific CAR file, used for the first-person weapon models.
pub fn load_file(path: &Path) -> Result<Arc<Model>, String> {
    let data = fs::read(path).map_err(|error| format!("{}: {error}", path.display()))?;
    let mut model = parse(&data).map_err(|error| format!("{}: {error}", path.display()))?;
    // A weapon model is asked for by path, so the game folder it sits in is the
    // only thing that says whose sheet it is; a file from anywhere else keeps
    // the original art.
    if let Some(game) = game_of(path) {
        apply_upscaled(&mut model, game, path);
    }
    Ok(Arc::new(model))
}

/// Swaps in an upscaled sheet when the experiment folder holds one for this
/// model. The replacement is the same picture at four times the size, and UVs
/// are fractions of the sheet, so nothing else about the model changes.
fn apply_upscaled_mobile(model: &mut Model, game: crate::game::mobile::Game, stem: &str) {
    let Some((pixels, width, height)) = upscaled::mobile_animal(game.folder(), stem) else {
        return;
    };
    model.texture = pixels;
    model.texture_width = width;
    model.texture_height = height;
}

fn apply_upscaled(model: &mut Model, game: MapKind, path: &Path) {
    let Some(stem) = path.file_stem().and_then(|stem| stem.to_str()) else {
        return;
    };
    let Some((pixels, width, height)) = upscaled::animal(game, stem) else {
        return;
    };
    model.texture = pixels;
    model.texture_width = width;
    model.texture_height = height;
}

/// Which game's data a model file was read from, for finding its upscaled
/// sheet. Every game ships its own `HUNTER1.CAR` and its own `WEAPON3.CAR`, so
/// the file's own name is not enough.
fn game_of(path: &Path) -> Option<MapKind> {
    let text = path.to_string_lossy().replace('\\', "/").to_ascii_lowercase();
    [
        MapKind::Carnivores,
        MapKind::Carnivores2,
        MapKind::IceAge,
    ]
    .into_iter()
    .find(|kind| {
        let root = kind.data_root().replace('\\', "/").to_ascii_lowercase();
        text.contains(&root)
    })
}

/// The quarry species the phone games carry, with the asset name its `.cat`
/// table uses. Everything else comes from a PC install.
fn mobile_species(species: usize) -> Option<(crate::game::mobile::Game, &'static str)> {
    use crate::game::mobile::Game;
    match species {
        content::INDRICOTHERIUM => Some((Game::IceAge, "indricothere")),
        content::HYAENODON => Some((Game::IceAge, "hyaenodon")),
        content::DOEDICURUS => Some((Game::IceAge, "doedicurus")),
        content::ANDREWSARCHUS => Some((Game::IceAge, "andrewsarchus")),
        content::TITANIS => Some((Game::IceAge, "titanis")),
        content::AMARGASAURUS => Some((Game::DinosaurHunter, "amargasaurus")),
        content::CARNOTAURUS => Some((Game::DinosaurHunter, "carnotaurus")),
        content::COELOPHYSIS => Some((Game::DinosaurHunter, "coelophysis")),
        content::GIGANTORAPTOR => Some((Game::DinosaurHunter, "gigantoraptor")),
        content::IGUANODON => Some((Game::DinosaurHunter, "iguanodon")),
        content::OVIRAPTOR => Some((Game::DinosaurHunter, "oviraptor")),
        content::TROODON => Some((Game::DinosaurHunter, "troodon")),
        content::UTAHRAPTOR => Some((Game::DinosaurHunter, "utahraptor")),
        content::DILOPHOSAURUS => Some((Game::DinosaurHunter, "dilophosaurus")),
        _ => None,
    }
}

/// Model file per species, in preference order. Species that only exist in
/// Carnivores 2 fall back to the closest Carnivores 1 animal.
fn candidates(species: usize) -> &'static [&'static str] {
    const FILES: [&[&str]; 43] = [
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
        // Ice Age's ten, from its own `HUNTDAT`.
        &["BRONTO.CAR"],
        &["HOG.CAR"],
        &["WOLF.CAR"],
        &["RHINO.CAR"],
        &["DIATR.CAR"],
        &["DEER.CAR"],
        &["SMILO.CAR"],
        &["MAMM.CAR"],
        &["BEAR.CAR"],
        &["BIGFOOT.CAR"],
        // The phone's five Ice Age quarries: no PC file, read from the APK by
        // `mobile_species` above, so there is nothing to fall back to here.
        &[],
        &[],
        &[],
        &[],
        &[],
        // The phone's eight Dinosaur Hunter quarries: likewise read from the
        // APK (`mobile_species`), with no PC file to fall back to.
        &[],
        &[],
        &[],
        &[],
        &[],
        &[],
        &[],
        &[],
        &[],
        // Ambients: the island's own wildlife, all three games' files.
        &["MOSH.CAR"],
        &["GALL.CAR"],
        &["DIMOR2.CAR", "DIMOR.CAR"],
        &["PTERA.CAR", "DIMOR2.CAR"],
        &["DIMET.CAR"],
        &["BRACHI1.CAR", "BRACHI.CAR"],
        // Ice Age's own ambient glider, and the rival hunter the game left in
        // its `HUNTDAT` unused.
        &["ARCHEO.CAR"],
        &["HUNTER1.CAR"],
    ];
    FILES.get(species).copied().unwrap_or(&["PAR2.CAR"])
}

pub(crate) fn parse(data: &[u8]) -> Result<Model, String> {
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

/// The same part, placed by a pose from [`Model::pose`] instead of the bind
/// vertices — a still of a raised weapon, for a prop in the world.
pub fn build_posed_part(model: &Model, corners: &[usize], posed: &[[f32; 3]]) -> Mesh {
    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
    mesh.insert_attribute(
        Mesh::ATTRIBUTE_POSITION,
        corners.iter().map(|&i| posed[i]).collect::<Vec<_>>(),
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

/// A sheet as the port draws it: the colour carried out under its clear texels,
/// and a mip chain behind it.
///
/// The sampler asks for a linear mip filter, but a texture built without a chain
/// has nothing above level 0 to filter down to: a sheet a few metres away then
/// shimmers, and a 4× one shimmers worse than the 256-pixel sheet it came from.
/// Every model sheet — scenery, animals, weapons — is built through here.
pub(crate) fn textured_image(pixels: &[u8], width: u32, height: u32, repeat: bool) -> Image {
    let (width_px, height_px) = (width as usize, height as usize);
    let mut level0 = pixels.to_vec();
    bleed(&mut level0, width_px, height_px);
    let (data, levels) = mip_chain(&level0, width_px, height_px);
    let mut image = Image::new_uninit(
        Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    );
    image.texture_descriptor.mip_level_count = levels;
    image.data_order = TextureDataOrder::MipMajor;
    let address = if repeat {
        ImageAddressMode::Repeat
    } else {
        ImageAddressMode::ClampToEdge
    };
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: address,
        address_mode_v: address,
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        mipmap_filter: ImageFilterMode::Linear,
        ..default()
    });
    image.data = Some(data);
    image
}

fn texture_image(model: &Model, texture: Vec<u8>) -> Image {
    textured_image(&texture, model.texture_width, model.texture_height, false)
}

/// Colour this dark, under a texel that is not solid, is the key rather than
/// art: the games' sheets are keyed on black, and an upscaler's soft edges come
/// out near-black where the source was keyed.
const BLEED_DARK: u32 = 24;

/// Carries the colour of the solid texels out under the clear ones.
///
/// A keyed sheet leaves black behind the alpha, and both the filter at an edge
/// and every level of the mip chain reach into that black, so fronds, teeth and
/// wire fences drew with a dark rim. Only the colour moves: the alpha is left
/// exactly as it was, so nothing that was clear becomes visible, and a solid
/// texel — even a black one, which in these sheets is art — is never touched.
fn bleed(texture: &mut [u8], width: usize, height: usize) {
    if width == 0 || height == 0 || texture.len() < width * height * 4 {
        return;
    }
    let count = width * height;
    let mut colour = vec![[0u8; 3]; count];
    // Texels from the nearest texel that carries a colour of its own. Zero is
    // such a texel and is left exactly as it is.
    let mut distance = vec![u32::MAX; count];
    for at in 0..count {
        let pixel = &texture[at * 4..at * 4 + 4];
        let rgb = [pixel[0], pixel[1], pixel[2]];
        let dark = (rgb[0] as u32 + rgb[1] as u32 + rgb[2] as u32) < BLEED_DARK;
        // Solid, or partly clear but carrying a colour of its own: either way a
        // texel the gutter can start from.
        if pixel[3] == 255 || (pixel[3] > 0 && !dark) {
            colour[at] = rgb;
            distance[at] = 0;
        }
    }
    // Two sweeps of a chamfer: every texel takes the colour of the nearest texel
    // it can reach through the grid, so a wide clear gap fills as surely as a
    // narrow one, and the whole sheet costs a single pass in each direction.
    for y in 0..height {
        for x in 0..width {
            let at = y * width + x;
            if x > 0 {
                relax(&mut colour, &mut distance, at, at - 1, 1);
            }
            if y > 0 {
                relax(&mut colour, &mut distance, at, at - width, 1);
                if x > 0 {
                    relax(&mut colour, &mut distance, at, at - width - 1, 2);
                }
                if x + 1 < width {
                    relax(&mut colour, &mut distance, at, at - width + 1, 2);
                }
            }
        }
    }
    for y in (0..height).rev() {
        for x in (0..width).rev() {
            let at = y * width + x;
            if x + 1 < width {
                relax(&mut colour, &mut distance, at, at + 1, 1);
            }
            if y + 1 < height {
                relax(&mut colour, &mut distance, at, at + width, 1);
                if x + 1 < width {
                    relax(&mut colour, &mut distance, at, at + width + 1, 2);
                }
                if x > 0 {
                    relax(&mut colour, &mut distance, at, at + width - 1, 2);
                }
            }
        }
    }
    for at in 0..count {
        if distance[at] == 0 {
            continue;
        }
        texture[at * 4] = colour[at][0];
        texture[at * 4 + 1] = colour[at][1];
        texture[at * 4 + 2] = colour[at][2];
    }
}

/// Takes the colour of `source` at `at` when that is the nearest one reached so
/// far; the cost is one texel across, two diagonally.
fn relax(colour: &mut [[u8; 3]], distance: &mut [u32], at: usize, source: usize, cost: u32) {
    let reach = distance[source].saturating_add(cost);
    if reach < distance[at] {
        distance[at] = reach;
        colour[at] = colour[source];
    }
}

/// The sheet with its mip chain behind it: each level half the width and height
/// of the one before, down to a single texel.
///
/// A block's colour is averaged by how opaque each texel was, so the clear
/// corners of a cut-out cannot darken it; the alpha is a plain average. The
/// levels are laid one after another in `MipMajor` order, as the ground's array
/// texture is, and the count comes back for the texture descriptor.
fn mip_chain(texture: &[u8], width: usize, height: usize) -> (Vec<u8>, u32) {
    let mut data = texture.to_vec();
    let mut levels = 1u32;
    let (mut width, mut height) = (width.max(1), height.max(1));
    while width > 1 || height > 1 {
        let (down_width, down_height) = ((width / 2).max(1), (height / 2).max(1));
        let base = data.len() - width * height * 4;
        let mut down = vec![0u8; down_width * down_height * 4];
        for y in 0..down_height {
            for x in 0..down_width {
                let mut weight = 0u32;
                let mut alpha = 0u32;
                let mut sum = [0u32; 3];
                let mut plain = [0u32; 3];
                for dy in 0..2 {
                    for dx in 0..2 {
                        let sx = (x * 2 + dx).min(width - 1);
                        let sy = (y * 2 + dy).min(height - 1);
                        let at = base + (sy * width + sx) * 4;
                        let a = data[at + 3] as u32;
                        weight += a;
                        alpha += a;
                        for channel in 0..3 {
                            sum[channel] += data[at + channel] as u32 * a;
                            plain[channel] += data[at + channel] as u32;
                        }
                    }
                }
                let out = (y * down_width + x) * 4;
                for channel in 0..3 {
                    down[out + channel] = if weight > 0 {
                        (sum[channel] / weight) as u8
                    } else {
                        (plain[channel] / 4) as u8
                    };
                }
                down[out + 3] = (alpha / 4) as u8;
            }
        }
        data.extend_from_slice(&down);
        width = down_width;
        height = down_height;
        levels += 1;
    }
    (data, levels)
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


#[cfg(test)]
mod tests {
    use super::*;

    /// One clip of a model whose first vertex travels `reach` steps over it.
    fn clip(name: &str, frames: usize, reach: i16) -> Animation {
        Animation {
            name: name.to_string(),
            fps: 12.0,
            frames: (0..frames)
                .map(|frame| {
                    let step = if frames > 1 {
                        frame as f32 / (frames - 1) as f32
                    } else {
                        0.0
                    };
                    vec![
                        [(reach as f32 * step) as i16, 0, 0],
                        [0, 40, 0],
                        [0, 40, 0],
                    ]
                })
                .collect(),
        }
    }

    /// The phones name their clips `<species>_animation_0` and up, so a standing
    /// animal had no idle to look up and fell back to clip 0 — its walk — and
    /// trotted on the spot.
    #[test]
    fn a_model_without_clip_names_holds_its_calmest_clip() {
        let clips = [
            clip("thing_animation_0", 9, 600),
            clip("thing_animation_1", 5, 4),
            clip("thing_animation_2", 20, 900),
        ];
        assert_eq!(calm_clip(&clips), 1);
        // Between two still poses, the longer one gives the eye more to read.
        let still = [clip("thing_animation_0", 4, 0), clip("thing_animation_1", 6, 0)];
        assert_eq!(calm_clip(&still), 1, "the longer of two still poses");
        assert_eq!(calm_clip(&[]), 0);
    }

    #[test]
    fn a_named_clip_is_not_mistaken_for_a_phone_one() {
        let model_clips = [clip("Bea_walk", 8, 500), clip("Bea_idle", 6, 3)];
        // The rule reads names where there are any; only a phone clip is
        // measured, and this checks the measurement itself.
        assert!(clip_travel(&model_clips[0]) > clip_travel(&model_clips[1]) * 10.0);
    }

    /// A clear texel takes the colour of the solid ones it borders and keeps its
    /// clear alpha, so a filter across the edge no longer finds black.
    #[test]
    fn clear_texels_take_the_colour_around_them() {
        // Red, four clear texels, blue.
        let mut sheet = vec![0u8; 6 * 4];
        sheet[0..4].copy_from_slice(&[200, 40, 10, 255]);
        sheet[20..24].copy_from_slice(&[10, 40, 200, 255]);
        bleed(&mut sheet, 6, 1);

        assert_eq!(&sheet[0..3], &[200, 40, 10], "the solid texel changed");
        assert_eq!(&sheet[20..23], &[10, 40, 200], "the solid texel changed");
        for index in 1..5 {
            assert_eq!(sheet[index * 4 + 3], 0, "texel {index} became visible");
            assert_ne!(&sheet[index * 4..index * 4 + 3], &[0, 0, 0], "texel {index} kept black");
        }
        // The gutter runs red to blue across the clear run.
        assert!(sheet[4] > sheet[6], "near the red side is redder: {sheet:?}");
        assert!(sheet[18] > sheet[16], "near the blue side is bluer: {sheet:?}");
    }

    /// A near-black texel that is not solid is the key as well: the upscaler's
    /// soft edge takes the colour beside it, while a solid black texel — art,
    /// not the key — is left alone.
    #[test]
    fn a_soft_edge_takes_colour_and_solid_black_stays() {
        let mut sheet = vec![0u8; 4 * 4];
        sheet[0..4].copy_from_slice(&[120, 90, 40, 255]);
        sheet[4..8].copy_from_slice(&[6, 4, 2, 120]);
        bleed(&mut sheet, 4, 1);
        assert_eq!(sheet[7], 120, "the soft edge's alpha changed");
        assert_eq!(&sheet[4..7], &[120, 90, 40], "the soft edge kept the key's black");

        let mut art = vec![0u8; 2 * 4];
        art[0..4].copy_from_slice(&[90, 80, 30, 255]);
        art[4..8].copy_from_slice(&[0, 0, 0, 255]);
        bleed(&mut art, 2, 1);
        assert_eq!(&art[4..8], &[0, 0, 0, 255], "a solid black texel was painted over");
    }

    /// A sheet the loader builds carries its whole mip chain, so the sampler's
    /// linear mip filter has something to reach above level 0.
    #[test]
    fn a_built_sheet_carries_its_mip_chain() {
        let model = load_file(std::path::Path::new(crate::game::weapon::data(0).model))
            .unwrap_or_else(|error| panic!("{error}"));
        let image = build_keyed_texture(&model);
        let (mut width, mut height) = (model.texture_width as usize, model.texture_height as usize);
        let (mut texels, mut levels) = (width * height, 1usize);
        while width > 1 || height > 1 {
            width = (width / 2).max(1);
            height = (height / 2).max(1);
            texels += width * height;
            levels += 1;
        }
        assert_eq!(image.texture_descriptor.mip_level_count as usize, levels);
        assert_eq!(image.data.as_ref().map(Vec::len), Some(texels * 4));
    }

    /// A mip averages colour by opacity: a solid texel beside a clear one comes
    /// through at half the alpha, not as half black.
    #[test]
    fn a_mip_keeps_the_colour_of_the_opaque_side() {
        let mut sheet = vec![0u8; 2 * 4];
        sheet[0..4].copy_from_slice(&[220, 30, 20, 255]);
        let (data, levels) = mip_chain(&sheet, 2, 1);
        assert_eq!(levels, 2);
        assert_eq!(&data[8..12], &[220, 30, 20, 127]);
    }

    /// The chain halves the sheet at every level, ends on a single texel, and its
    /// lengths add up to what the renderer expects for a mip-major upload.
    #[test]
    fn the_mip_chain_runs_down_to_one_texel() {
        let mut sheet = vec![0u8; 8 * 4 * 4];
        for pixel in sheet.chunks_exact_mut(4) {
            pixel.copy_from_slice(&[128, 128, 128, 255]);
        }
        let (data, levels) = mip_chain(&sheet, 8, 4);
        assert_eq!(levels, 4, "8x4, 4x2, 2x1, 1x1");
        let texels = 8 * 4 + 4 * 2 + 2 * 1 + 1 * 1;
        assert_eq!(data.len(), texels * 4);
        assert_eq!(&data[data.len() - 4..], &[128, 128, 128, 255]);
    }

    /// The ninth Dinosaur Hunter animal is in the table the hunt menus and the
    /// spawning code read, not merely present in the APK by name.
    #[test]
    fn the_dilophosaurus_is_huntable() {
        assert!(content::DILOPHOSAURUS < content::HUNTABLE);
        assert_eq!(content::SPECIES[content::DILOPHOSAURUS].name, "Dilophosaurus");
        assert!(content::SPECIES[content::DILOPHOSAURUS].points > 0);
        assert_eq!(
            mobile_species(content::DILOPHOSAURUS),
            Some((crate::game::mobile::Game::DinosaurHunter, "dilophosaurus"))
        );
    }

    /// The mobile branch goes through `upscaled::mobile_animal` too, not just
    /// the `.CAR` branch. Run with `CARNY_UPSCALED=mods/upscale/out` after the
    /// sweep has written the phone sheets; the TGA and the `.crt` paths are
    /// both covered.
    #[test]
    #[ignore = "needs CARNY_UPSCALED and mods/upscale/out/mobile"]
    fn the_mobile_upscale_reaches_the_species() {
        for species in [content::DILOPHOSAURUS, content::TITANIS] {
            let model = load(MapKind::IceAge, species)
                .unwrap_or_else(|error| panic!("{}: {error}", content::SPECIES[species].name));
            println!(
                "{}: {}x{} texture",
                content::SPECIES[species].name, model.texture_width, model.texture_height
            );
            assert_eq!(model.texture_width, 1024, "{} kept its 256-pixel sheet", content::SPECIES[species].name);
            assert_eq!(model.texture_height, 1024, "{} kept its 256-pixel sheet", content::SPECIES[species].name);
        }
    }
}
