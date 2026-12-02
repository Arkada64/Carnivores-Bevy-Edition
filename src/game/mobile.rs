//! The mobile games' own assets, read straight out of their APKs.
//!
//! `carnivores HD.apk` (`Carnivores: Dinosaur Hunter`) and `Ice Age.apk` are
//! the phones' versions of the same hunts, and their `assets/` folder holds
//! Tatem's data in a form the PC games never used:
//!
//! - `.3dn` meshes: a 48-byte header (vertex count, face count, then the name),
//!   16-byte vertices of three `f32` centimetres, then 52-byte faces — three
//!   `u32` corner indices and six `u16` texture coordinates, with the rest of
//!   the record unused.
//! - one `.ani` per clip: a 12-byte header of frames per second, frame count
//!   and vertex count, then absolute vertex positions as `int16` in eighths of
//!   a centimetre. Most characters store them in the mesh's own axes; a few
//!   store them Z-mirrored, and `align_clips_to_mesh` picks the sign from the
//!   rest pose because nothing in the archive says which.
//! - `.cat` clip tables, plain INI, naming the mesh and each clip's file.
//! - 256 x 256 32-bit `.tga` character textures.
//!
//! Nothing is unpacked first: the zip is read where it lies, which is what the
//! retail install already has on disk.
//!
//! The output is the same [`Model`] the `.CAR` loader builds, so a mobile
//! species animates, topples and falls through the same code as a PC one.
//!
//! Ice Age's five phone-only quarries and Dinosaur Hunter's nine extras are
//! named in the species table and hunted (`dino::mobile_species`). Their sheets
//! hide the score behind a `%d` — and the unreleased Dilophosaurus has no sheet
//! at all — so those points are the port's (see `content::SPECIES`).
#![allow(dead_code)]

use std::collections::HashMap;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use bevy::log::warn;
use flate2::read::DeflateDecoder;

use crate::game::dino::{Animation, Model};

/// `Model::animation_scale` for the mobile clips: one step is an eighth of a
/// centimetre, so a step is 0.00125 m.
const ANIMATION_SCALE: f32 = 0.01 / 8.0;
/// Mesh vertices are centimetres, like the PC `.CAR` files.
const VERTEX_SCALE: f32 = 0.01;
const MODEL_HEADER: usize = 48;
const VERTEX_SIZE: usize = 16;
const FACE_SIZE: usize = 52;
const ANIMATION_HEADER: usize = 12;
/// The mobile textures are all 256 px wide, which is what the UVs count in.
const TEXTURE_WIDTH: f32 = 256.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Game {
    /// `Carnivores: Dinosaur Hunter`, the HD mobile game.
    DinosaurHunter,
    /// `Carnivores: Ice Age` on the phone.
    IceAge,
}

impl Game {
    pub fn label(self) -> &'static str {
        match self {
            Game::DinosaurHunter => "Carnivores: Dinosaur Hunter",
            Game::IceAge => "Carnivores: Ice Age",
        }
    }

    /// The folder the upscale tree uses for this game's phone-only sheets:
    /// `dh` for Dinosaur Hunter, `ia` for the phone's Ice Age.
    pub fn folder(self) -> &'static str {
        match self {
            Game::DinosaurHunter => "dh",
            Game::IceAge => "ia",
        }
    }

    /// The APK this game's assets live in. `CARNIVORES_MOBILE_DH` /
    /// `CARNIVORES_MOBILE_IA` point somewhere else, the way the PC roots do.
    fn apk(self) -> PathBuf {
        let (variable, default) = match self {
            Game::DinosaurHunter => ("CARNIVORES_MOBILE_DH", "carnivores HD.apk"),
            Game::IceAge => ("CARNIVORES_MOBILE_IA", "Ice Age.apk"),
        };
        std::env::var_os(variable)
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(default))
    }
}

/// One character as the mobile game ships it: its title, its mesh, its clips.
pub struct Character {
    pub game: Game,
    /// The `.cat`'s own title, e.g. `Amargasaurus`.
    pub title: String,
    /// The asset name, e.g. `amargasaurus`.
    #[allow(dead_code)]
    pub name: String,
    pub model: Arc<Model>,
}

/// Every character the game ships, by asset name.
#[allow(dead_code)]
pub fn characters(game: Game) -> Result<Vec<String>, String> {
    let apk = Archive::open(game)?;
    apk.names_matching("assets/characters/", ".cat")
}

/// Loads one character's mesh, texture and animation clips.
#[allow(dead_code)]
pub fn character(game: Game, name: &str) -> Result<Character, String> {
    let mut apk = Archive::open(game)?;
    let wanted = name.to_ascii_lowercase();
    let table = apk
        .names_matching("assets/characters/", ".cat")?
        .into_iter()
        .find(|entry| entry == &wanted)
        .ok_or_else(|| format!("{} has no character {name}", game.label()))?;
    let cat = apk.read(&format!("assets/characters/{table}.cat"))?;
    let (title, mesh_file, clips) = parse_cat(&cat)?;

    let mesh = apk.read(&format!("assets/models/characters/{mesh_file}"))?;
    let (vertices, faces) = parse_mesh(&mesh)?;

    let stem = stem_of(&mesh_file);
    let image = read_texture(&mut apk, "characters", stem)?;

    let mut animations = Vec::with_capacity(clips.len());
    for clip in clips {
        let data = apk.read(&format!("assets/animations/characters/{clip}.ani"))?;
        animations.push(parse_animation(&data, clip, vertices.len())?);
    }
    align_clips_to_mesh(&vertices, &mut animations);

    let model = assemble(vertices, faces, image, animations)?;
    Ok(Character {
        game,
        title,
        name: wanted,
        model: Arc::new(model),
    })
}

/// One gun as the phones ship it: the near model, its clips in the order the
/// view model plays them — up, fire, down, reload — and their sounds.
pub struct WeaponArt {
    pub model: Arc<Model>,
    /// WAV bytes, one per clip, in `.cat` order.
    pub sounds: [Vec<u8>; 4],
}

/// Loads one weapon's near model, its four clips and their sounds. The PC
/// games keep their weapons in `HUNTDAT/WEAPONS`; the phones' revolver has no
/// PC file at all, so it is read out of the APK the same way the animals are.
pub fn weapon(game: Game, name: &str) -> Result<WeaponArt, String> {
    let mut apk = Archive::open(game)?;
    let cat = apk.read(&format!("assets/characters/{name}.cat"))?;
    let (_, mesh_file, clips) = parse_cat(&cat)?;

    let mesh = apk.read(&format!("assets/models/weapons/{mesh_file}"))?;
    let (vertices, faces) = parse_mesh(&mesh)?;
    let faces = without_baked_flash(faces, &vertices);

    let stem = stem_of(&mesh_file);
    let image = read_texture(&mut apk, "weapons", stem)?;

    let mut animations = Vec::with_capacity(clips.len());
    for clip in &clips {
        let data = apk.read(&format!("assets/animations/weapons/{clip}.ani"))?;
        animations.push(parse_animation(&data, clip.clone(), vertices.len())?);
    }

    let mut sounds = [Vec::new(), Vec::new(), Vec::new(), Vec::new()];
    for (index, sound) in parse_sounds(&cat).iter().enumerate().take(4) {
        let bytes = apk.read(&format!("assets/sounds/weapons/{sound}.wav"))?;
        // The phones ship these as 4-bit IMA ADPCM, which the audio backend
        // cannot decode: it panicked the whole game inside its task pool the
        // moment the revolver fired. Unpack them here, and leave a clip the
        // port cannot read silent rather than fatal.
        match playable_sound(&bytes) {
            Some(wav) => sounds[index] = wav,
            None => warn!("{sound}.wav is in a sound format the port cannot read"),
        }
    }

    let mut model = assemble(vertices, faces, image, animations)?;
    if name == "revolver" {
        c2_hands(&mut model);
    }

    Ok(WeaponArt {
        model: Arc::new(model),
        sounds,
    })
}

/// The phone's revolver carries Ice Age's hunter arms on the same mesh and UV
/// islands the classic pistol does; only the painting differs — pale hands and
/// a white cuff against the classic hunter's gloves and tan sleeve. Both
/// models count their UVs in a 256-pixel space, so the pistol's hand strip can
/// be laid straight over the phone's at twice the resolution.
fn c2_hands(model: &mut Model) {
    /// The hands and forearms' UV island, in the 256-pixel space both models
    /// count in: the two hands at the top, the cuffs running to the bottom.
    const ISLAND: (f32, f32, f32, f32) = (3.0, 62.0, 3.0, 252.0);
    let path = crate::game::weapon::WEAPONS[3].model;
    let pistol = match crate::game::dino::load_file(Path::new(path)) {
        Ok(pistol) => pistol,
        Err(error) => {
            warn!("could not read the classic pistol's hands: {error}");
            return;
        }
    };
    let (sw, sh) = (pistol.texture_width as f32, pistol.texture_height as f32);
    let (dw, dh) = (model.texture_width as f32, model.texture_height as f32);
    if sw == 0.0 || sh == 0.0 || dw == 0.0 || dh == 0.0 {
        return;
    }
    let x0 = (ISLAND.0 * dw / 256.0).floor().max(0.0) as u32;
    let x1 = ((ISLAND.1 * dw / 256.0).ceil() as u32).min(model.texture_width);
    let y0 = (ISLAND.2 * dh / 256.0).floor().max(0.0) as u32;
    let y1 = ((ISLAND.3 * dh / 256.0).ceil() as u32).min(model.texture_height);
    for y in y0..y1 {
        for x in x0..x1 {
            let u = (x as f32 + 0.5) / dw;
            let v = (y as f32 + 0.5) / dh;
            let sx = (u * sw).clamp(0.0, sw - 1.0);
            let sy = (v * sh).clamp(0.0, sh - 1.0);
            let sx0 = sx.floor() as u32;
            let sy0 = sy.floor() as u32;
            let fx = sx - sx0 as f32;
            let fy = sy - sy0 as f32;
            let sx1 = (sx0 + 1).min(pistol.texture_width - 1);
            let sy1 = (sy0 + 1).min(pistol.texture_height - 1);
            let mut pixel = [0u8; 4];
            for channel in 0..4 {
                let at = |px: u32, py: u32| {
                    pistol.texture[((py * pistol.texture_width + px) * 4 + channel) as usize] as f32
                };
                let top = at(sx0, sy0) * (1.0 - fx) + at(sx1, sy0) * fx;
                let bottom = at(sx0, sy1) * (1.0 - fx) + at(sx1, sy1) * fx;
                pixel[channel as usize] = (top * (1.0 - fy) + bottom * fy).round().clamp(0.0, 255.0) as u8;
            }
            let at = ((y * model.texture_width + x) * 4) as usize;
            model.texture[at..at + 4].copy_from_slice(&pixel);
        }
    }
}

/// The phones do not share one Z convention between a mesh and its clips.
/// Most store the clips in the mesh's own axes, but Amargasaurus, Carnotaurus
/// and Gigantoraptor among the quarries store them mirrored. Frame 0 of every
/// clip is compared against the rest mesh and the sign with the smaller error
/// is the model's own: negating all of them, which the port used to do, left
/// Titanis and the other plain models turned round so they walked tail-first.
fn align_clips_to_mesh(vertices: &[[f32; 3]], animations: &mut [Animation]) {
    fn error(vertices: &[[f32; 3]], animations: &[Animation], mirror: bool) -> f64 {
        let scale = ANIMATION_SCALE as f64;
        let mut total = 0.0;
        let mut count = 0usize;
        for animation in animations {
            let Some(frame) = animation.frames.first() else {
                continue;
            };
            if frame.len() != vertices.len() {
                continue;
            }
            for (vertex, pose) in vertices.iter().zip(frame) {
                let x = pose[0] as f64 * scale;
                let y = pose[1] as f64 * scale;
                let z = pose[2] as f64 * scale * if mirror { -1.0 } else { 1.0 };
                total += (vertex[0] as f64 - x).powi(2)
                    + (vertex[1] as f64 - y).powi(2)
                    + (vertex[2] as f64 - z).powi(2);
                count += 1;
            }
        }
        if count == 0 {
            0.0
        } else {
            (total / count as f64).sqrt()
        }
    }

    if animations.is_empty() || vertices.is_empty() {
        return;
    }
    if error(vertices, animations, true) < error(vertices, animations, false) * 0.9 {
        for animation in animations.iter_mut() {
            for frame in animation.frames.iter_mut() {
                for vertex in frame.iter_mut() {
                    vertex[2] = vertex[2].saturating_neg();
                }
            }
        }
    }
}

fn stem_of(file: &str) -> &str {
    file.rsplit_once('.').map_or(file, |(stem, _)| stem)
}

/// A texture beside a model, in whichever of the two the game ships: the
/// animals' 32-bit TGA, or the `.crt` the weapons use — a `u16` width and
/// height, a byte naming the texel format (`0x20` RGBA8, `0x18` RGB8), then the
/// texels.
fn read_texture(apk: &mut Archive, folder: &str, stem: &str) -> Result<image::RgbaImage, String> {
    // Most meshes are named `<name>_model.3dn` and carry the matching skin,
    // but Hyaenodon's mesh is `hyaenodon.3dn` while its skin is
    // `hyaenodon_model.tga`. Try the plain name, then the suffixed one, and
    // report the plain name if neither is there.
    let plain = read_texture_named(apk, folder, stem);
    if plain.is_err() && !stem.ends_with("_model") {
        if let Ok(image) = read_texture_named(apk, folder, &format!("{stem}_model")) {
            return Ok(image);
        }
    }
    plain
}

fn read_texture_named(apk: &mut Archive, folder: &str, stem: &str) -> Result<image::RgbaImage, String> {
    let tga = format!("assets/textures/{folder}/{stem}.tga");
    if let Ok(data) = apk.read(&tga) {
        return image::load_from_memory_with_format(&data, image::ImageFormat::Tga)
            .map_err(|error| format!("{stem}.tga: {error}"))
            .map(|image| image.to_rgba8());
    }
    let pkm = format!("assets/textures/{folder}/{stem}.pkm");
    if let Ok(data) = apk.read(&pkm) {
        return read_pkm(&data).map_err(|error| format!("{stem}.pkm: {error}"));
    }
    let crt = format!("assets/textures/{folder}/{stem}.crt");
    let data = apk.read(&crt)?;
    if data.len() < 4 {
        return Err(format!("{stem}.crt: truncated header"));
    }
    let width = u16::from_le_bytes([data[0], data[1]]) as u32;
    let height = u16::from_le_bytes([data[2], data[3]]) as u32;
    let format = data[4];
    let channels = match format {
        0x18 => 3,
        0x20 => 4,
        other => return Err(format!("{stem}.crt: unknown texel format {other:#04x}")),
    };
    let size = (width as usize) * (height as usize) * channels;
    let texels = data
        .get(5..5 + size)
        .ok_or_else(|| format!("{stem}.crt: texels are out of bounds"))?;
    let rgba: Vec<u8> = if channels == 4 {
        texels.to_vec()
    } else {
        texels
            .chunks_exact(3)
            .flat_map(|pixel| [pixel[0], pixel[1], pixel[2], 0xff])
            .collect()
    };
    image::RgbaImage::from_raw(width, height, rgba)
        .ok_or_else(|| format!("{stem}.crt: {width}x{height} is not an image"))
}

/// ETC1's four modifiers per table code, as the GLES spec gives them.
const ETC1_MODIFIERS: [[i32; 4]; 8] = [
    [2, 8, -2, -8],
    [5, 17, -5, -17],
    [9, 29, -9, -29],
    [13, 42, -13, -42],
    [18, 60, -18, -60],
    [24, 80, -24, -80],
    [33, 106, -33, -106],
    [47, 183, -47, -183],
];

/// One 4x4 ETC1 block, as GLES hands it to the hardware: 64 bits, the two
/// colour bases and the mode bits in the high half, four two-bit indices per
/// pixel in the low half.
fn etc1_block(block: u64, out: &mut [u8; 64]) {
    let flip = (block >> 32) & 1 != 0;
    let differential = (block >> 33) & 1 != 0;
    let table1 = ((block >> 37) & 0x7) as usize;
    let table2 = ((block >> 34) & 0x7) as usize;

    // Five bits of colour to eight, the way the hardware expands them.
    let expand5 = |value: i32| (value << 3) | (value >> 2);
    let expand4 = |value: i32| (value << 4) | value;
    // A three-bit delta is signed.
    let signed3 = |value: i32| if value & 0x4 != 0 { value - 8 } else { value };

    let (base1, base2) = if differential {
        let r = ((block >> 59) & 0x1f) as i32;
        let g = ((block >> 51) & 0x1f) as i32;
        let b = ((block >> 43) & 0x1f) as i32;
        let dr = signed3(((block >> 56) & 0x7) as i32);
        let dg = signed3(((block >> 48) & 0x7) as i32);
        let db = signed3(((block >> 40) & 0x7) as i32);
        (
            [expand5(r), expand5(g), expand5(b)],
            [
                expand5((r + dr).clamp(0, 31)),
                expand5((g + dg).clamp(0, 31)),
                expand5((b + db).clamp(0, 31)),
            ],
        )
    } else {
        (
            [
                expand4(((block >> 60) & 0xf) as i32),
                expand4(((block >> 52) & 0xf) as i32),
                expand4(((block >> 44) & 0xf) as i32),
            ],
            [
                expand4(((block >> 56) & 0xf) as i32),
                expand4(((block >> 48) & 0xf) as i32),
                expand4(((block >> 40) & 0xf) as i32),
            ],
        )
    };

    for y in 0..4 {
        for x in 0..4 {
            // Indices are stored column by column; pixel (0, 0) is the first
            // two bits.
            let bit = (x * 4 + y) * 2;
            let index = ((block >> bit) & 0x3) as usize;
            // Without the flip bit the block is two 2x4 halves side by side,
            // with it two 4x2 halves one above the other.
            let first = if flip { y < 2 } else { x < 2 };
            let (base, table) = if first {
                (base1, table1)
            } else {
                (base2, table2)
            };
            let modifier = ETC1_MODIFIERS[table][index];
            let at = (y * 4 + x) * 4;
            for channel in 0..3 {
                out[at + channel] = (base[channel] + modifier).clamp(0, 255) as u8;
            }
            out[at + 3] = 255;
        }
    }
}

/// A `PKM` texture: the animals the PC games also have ship ETC1 rather than
/// TGA, which is the format a GLES device uploads without decoding. The header
/// is `PKM 10`, the texel format, the size, then the blocks.
fn read_pkm(data: &[u8]) -> Result<image::RgbaImage, String> {
    if data.len() < 16 || &data[0..3] != b"PKM" {
        return Err("not a PKM file".to_string());
    }
    let format = u16::from_be_bytes([data[6], data[7]]);
    if format != 0 {
        return Err(format!("ETC1 format {format} is not RGB"));
    }
    let width = u16::from_be_bytes([data[8], data[9]]) as u32;
    let height = u16::from_be_bytes([data[10], data[11]]) as u32;
    if width == 0 || height == 0 {
        return Err(format!("{width}x{height} is not an image"));
    }
    let mut pixels = vec![0u8; (width * height * 4) as usize];
    let blocks_x = width.div_ceil(4);
    let blocks_y = height.div_ceil(4);
    let mut block = [0u8; 64];
    for by in 0..blocks_y {
        for bx in 0..blocks_x {
            let at = 16 + ((by * blocks_x + bx) * 8) as usize;
            let bytes = data
                .get(at..at + 8)
                .ok_or_else(|| format!("block {bx},{by} is out of bounds"))?;
            etc1_block(u64::from_be_bytes(bytes.try_into().expect("eight bytes")), &mut block);
            for y in 0..4 {
                for x in 0..4 {
                    let px = bx * 4 + x;
                    let py = by * 4 + y;
                    if px >= width || py >= height {
                        continue;
                    }
                    let from = ((y * 4 + x) * 4) as usize;
                    let to = ((py * width + px) * 4) as usize;
                    pixels[to..to + 4].copy_from_slice(&block[from..from + 4]);
                }
            }
        }
    }
    image::RgbaImage::from_raw(width, height, pixels)
        .ok_or_else(|| format!("{width}x{height} is not an image"))
}

/// The `.cat`'s `[sounds]` list, in `sound_id` order.
fn parse_sounds(data: &[u8]) -> Vec<String> {
    let text = String::from_utf8_lossy(data);
    let mut sounds = Vec::new();
    let mut section = String::new();
    for line in text.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            section = line.trim_matches(['[', ']']).to_ascii_lowercase();
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        if section == "sounds" && key.trim().eq_ignore_ascii_case("file") {
            sounds.push(value.trim().trim_matches('"').to_string());
        }
    }
    sounds
}

/// Turns a rest mesh, its texture and its clips into the model the port draws.
/// The phones paint their own muzzle flash into the gun's near model: a pair
/// of triangles collapsed onto the bore that the fire clip opens into a square.
/// The phone draws it with blending; the port's near model is opaque, so all it
/// gave was a hard red rectangle over the barrel — the "square flash". The port
/// makes its own blast in `flash.rs`, so the baked one is left out of the mesh.
fn without_baked_flash(mut faces: Vec<Face>, vertices: &[[f32; 3]]) -> Vec<Face> {
    // Collapsed on the barrel's tip, and nowhere else: the rest of the model's
    // zero-area faces (inside the frame) are left alone.
    let front = vertices
        .iter()
        .map(|vertex| vertex[2])
        .fold(f32::NEG_INFINITY, f32::max);
    if !front.is_finite() {
        return faces;
    }
    let cut = front - front.abs().max(0.2) * 0.15;
    faces.retain(|face| {
        let points = face.corners.map(|corner| vertices[corner as usize]);
        let a = [
            points[1][0] - points[0][0],
            points[1][1] - points[0][1],
            points[1][2] - points[0][2],
        ];
        let b = [
            points[2][0] - points[0][0],
            points[2][1] - points[0][1],
            points[2][2] - points[0][2],
        ];
        let cross = [
            a[1] * b[2] - a[2] * b[1],
            a[2] * b[0] - a[0] * b[2],
            a[0] * b[1] - a[1] * b[0],
        ];
        let area = 0.5 * cross.iter().map(|c| c * c).sum::<f32>().sqrt();
        let at_bore = points.iter().all(|point| point[2] > cut);
        !(area < 1.0e-6 && at_bore)
    });
    faces
}

fn assemble(
    vertices: Vec<[f32; 3]>,
    faces: Vec<Face>,
    image: image::RgbaImage,
    animations: Vec<Animation>,
) -> Result<Model, String> {
    let height = vertices
        .iter()
        .fold(0.0f32, |max, vertex| max.max(vertex[1]));

    let mut model_vertices = Vec::with_capacity(faces.len() * 3);
    let mut source = Vec::with_capacity(faces.len() * 3);
    let mut normals = Vec::with_capacity(faces.len() * 3);
    let mut uvs = Vec::with_capacity(faces.len() * 3);
    for face in faces {
        let points = face.corners.map(|corner| vertices[corner as usize]);
        let a = [points[1][0] - points[0][0], points[1][1] - points[0][1], points[1][2] - points[0][2]];
        let b = [points[2][0] - points[0][0], points[2][1] - points[0][1], points[2][2] - points[0][2]];
        let mut normal = [
            a[1] * b[2] - a[2] * b[1],
            a[2] * b[0] - a[0] * b[2],
            a[0] * b[1] - a[1] * b[0],
        ];
        let length = (normal[0] * normal[0] + normal[1] * normal[1] + normal[2] * normal[2]).sqrt();
        if length > 0.0 {
            normal = [normal[0] / length, normal[1] / length, normal[2] / length];
        }
        for corner in 0..3 {
            model_vertices.push(points[corner]);
            source.push(face.corners[corner]);
            normals.push(normal);
            uvs.push([
                face.uvs[corner][0] as f32 / TEXTURE_WIDTH,
                face.uvs[corner][1] as f32 / TEXTURE_WIDTH,
            ]);
        }
    }

    if model_vertices.is_empty() {
        return Err("mesh has no drawable geometry".to_string());
    }

    let corners = model_vertices.len();
    Ok(Model {
        vertices: model_vertices,
        source,
        normals,
        uvs,
        texture: image.to_vec(),
        texture_width: image.width(),
        texture_height: image.height(),
        animations,
        sounds: Vec::new(),
        height,
        transparent: vec![false; corners],
        cutout: vec![false; corners],
        opacity: false,
        animation_scale: ANIMATION_SCALE,
    })
}

/// A zip archive, read where it lies.
pub(crate) struct Archive {
    file: File,
    entries: HashMap<String, Entry>,
}

struct Entry {
    method: u16,
    compressed: usize,
    size: usize,
    header: usize,
}

impl Archive {
    /// Opens any zip the port reads: a phone's APK, or a data pack's archive.
    pub(crate) fn open_path(path: &Path) -> Result<Self, String> {
        let mut file = File::open(path)
            .map_err(|error| format!("{}: {error}", path.display()))?;
        let directory = read_directory(&mut file)?;
        Ok(Archive {
            file,
            entries: directory,
        })
    }

    pub(crate) fn open(game: Game) -> Result<Self, String> {
        Self::open_path(&game.apk())
    }

    pub(crate) fn names_matching(&self, folder: &str, suffix: &str) -> Result<Vec<String>, String> {
        let mut names: Vec<String> = self
            .entries
            .keys()
            .filter_map(|name| {
                let rest = name.strip_prefix(folder)?;
                if !name.ends_with(suffix) || rest.contains('/') {
                    return None;
                }
                Some(rest.trim_end_matches(suffix).to_ascii_lowercase())
            })
            .collect();
        names.sort();
        Ok(names)
    }

    pub(crate) fn read(&mut self, name: &str) -> Result<Vec<u8>, String> {
        let entry = self
            .entries
            .get(name)
            .ok_or_else(|| format!("{name} is not in the APK"))?;
        self.file
            .seek(SeekFrom::Start(entry.header as u64))
            .map_err(|error| format!("{name}: {error}"))?;
        let mut header = [0u8; 30];
        self.file
            .read_exact(&mut header)
            .map_err(|error| format!("{name}: {error}"))?;
        let name_length = u16::from_le_bytes([header[26], header[27]]) as usize;
        let extra_length = u16::from_le_bytes([header[28], header[29]]) as usize;
        let start = entry.header + 30 + name_length + extra_length;
        self.file
            .seek(SeekFrom::Start(start as u64))
            .map_err(|error| format!("{name}: {error}"))?;
        let mut compressed = vec![0u8; entry.compressed];
        self.file
            .read_exact(&mut compressed)
            .map_err(|error| format!("{name}: {error}"))?;

        match entry.method {
            // Stored.
            0 => Ok(compressed),
            // Deflate.
            8 => {
                let mut data = Vec::with_capacity(entry.size);
                DeflateDecoder::new(&compressed[..])
                    .read_to_end(&mut data)
                    .map_err(|error| format!("{name}: {error}"))?;
                Ok(data)
            }
            method => Err(format!("{name}: unsupported zip method {method}")),
        }
    }
}

/// Walks the archive's central directory, which is the only place the entries'
/// sizes and local header offsets are recorded.
fn read_directory(file: &mut File) -> Result<HashMap<String, Entry>, String> {
    let length = file
        .seek(SeekFrom::End(0))
        .map_err(|error| format!("APK: {error}"))?;
    let tail = length.min(66_000);
    file.seek(SeekFrom::Start(length - tail))
        .map_err(|error| format!("APK: {error}"))?;
    let mut buffer = Vec::with_capacity(tail as usize);
    file.read_to_end(&mut buffer)
        .map_err(|error| format!("APK: {error}"))?;

    let end = (0..buffer.len().saturating_sub(3))
        .rev()
        .find(|&at| buffer[at..at + 4] == [0x50, 0x4b, 0x05, 0x06])
        .ok_or_else(|| "APK: no zip end record".to_string())?;
    let directory_offset =
        u32::from_le_bytes([buffer[end + 16], buffer[end + 17], buffer[end + 18], buffer[end + 19]]);
    let count = u16::from_le_bytes([buffer[end + 10], buffer[end + 11]]) as usize;

    file.seek(SeekFrom::Start(directory_offset as u64))
        .map_err(|error| format!("APK: {error}"))?;
    let mut entries = HashMap::with_capacity(count);
    let mut header = [0u8; 46];
    for _ in 0..count {
        if file.read_exact(&mut header).is_err() {
            break;
        }
        if header[0..4] != [0x50, 0x4b, 0x01, 0x02] {
            break;
        }
        let method = u16::from_le_bytes([header[10], header[11]]);
        let compressed =
            u32::from_le_bytes([header[20], header[21], header[22], header[23]]) as usize;
        let size = u32::from_le_bytes([header[24], header[25], header[26], header[27]]) as usize;
        let name_length = u16::from_le_bytes([header[28], header[29]]) as usize;
        let extra_length = u16::from_le_bytes([header[30], header[31]]) as usize;
        let comment_length = u16::from_le_bytes([header[32], header[33]]) as usize;
        let offset =
            u32::from_le_bytes([header[42], header[43], header[44], header[45]]) as usize;
        let mut name = vec![0u8; name_length];
        if file.read_exact(&mut name).is_err() {
            break;
        }
        let name = String::from_utf8_lossy(&name).into_owned();
        entries.insert(
            name,
            Entry {
                method,
                compressed,
                size,
                header: offset,
            },
        );
        file.seek(SeekFrom::Current((extra_length + comment_length) as i64))
            .map_err(|error| format!("APK: {error}"))?;
    }
    Ok(entries)
}

/// The `.cat` table: the title, the mesh file and the clip files in order.
fn parse_cat(data: &[u8]) -> Result<(String, String, Vec<String>), String> {
    let text = String::from_utf8_lossy(data);
    let mut title = String::new();
    let mut mesh = String::new();
    let mut clips = Vec::new();
    let mut section = String::new();
    for line in text.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            section = line.trim_matches(['[', ']']).to_ascii_lowercase();
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let key = key.trim().to_ascii_lowercase();
        let value = value.trim().trim_matches('"').trim();
        match key.as_str() {
            "title" => title = value.to_string(),
            "model" => mesh = value.to_string(),
            "file" if section == "animations" => clips.push(value.to_string()),
            _ => {}
        }
    }
    if mesh.is_empty() {
        return Err(".cat names no model".to_string());
    }
    Ok((title, mesh, clips))
}

struct Face {
    corners: [u32; 3],
    uvs: [[u16; 2]; 3],
}

/// A `.3dn`'s rest mesh: vertices in metres, faces with their texture corners.
fn parse_mesh(data: &[u8]) -> Result<(Vec<[f32; 3]>, Vec<Face>), String> {
    if data.len() < MODEL_HEADER {
        return Err("truncated .3dn header".to_string());
    }
    let vertex_count = u32_at(data, 0)? as usize;
    let face_count = u32_at(data, 4)? as usize;
    let vertices_start = MODEL_HEADER;
    let faces_start = vertices_start + vertex_count * VERTEX_SIZE;
    if faces_start + face_count * FACE_SIZE > data.len() {
        return Err("geometry is out of bounds".to_string());
    }

    let mut vertices = Vec::with_capacity(vertex_count);
    for vertex in 0..vertex_count {
        let at = vertices_start + vertex * VERTEX_SIZE;
        vertices.push([
            f32_at(data, at)? * VERTEX_SCALE,
            f32_at(data, at + 4)? * VERTEX_SCALE,
            f32_at(data, at + 8)? * VERTEX_SCALE,
        ]);
    }

    let mut faces = Vec::with_capacity(face_count);
    for face in 0..face_count {
        let at = faces_start + face * FACE_SIZE;
        let corners = [u32_at(data, at)?, u32_at(data, at + 4)?, u32_at(data, at + 8)?];
        if corners.iter().any(|&corner| corner as usize >= vertex_count) {
            continue;
        }
        let coords = |offset: usize| -> Result<[u16; 2], String> {
            Ok([
                u16_at(data, at + offset)?,
                u16_at(data, at + offset + 2)?,
            ])
        };
        faces.push(Face {
            corners,
            uvs: [coords(12)?, coords(16)?, coords(20)?],
        });
    }
    Ok((vertices, faces))
}

/// One `.ani`: its rate, its frames, and the same `int16` absolute positions
/// the PC clips store, in whichever Z sign the character was authored with.
fn parse_animation(data: &[u8], name: String, vertex_count: usize) -> Result<Animation, String> {
    if data.len() < ANIMATION_HEADER {
        return Err(format!("{name}: truncated .ani header"));
    }
    let fps = u32_at(data, 0)? as f32;
    let frames = u32_at(data, 4)? as usize;
    let vertices = u32_at(data, 8)? as usize;
    if vertices != vertex_count {
        return Err(format!(
            "{name}: {vertices} animated vertices for a {vertex_count}-vertex mesh"
        ));
    }
    let needed = ANIMATION_HEADER + frames * vertices * 6;
    if needed > data.len() {
        return Err(format!("{name}: frames are out of bounds"));
    }
    let mut poses = Vec::with_capacity(frames);
    let mut at = ANIMATION_HEADER;
    for _ in 0..frames {
        let mut frame = Vec::with_capacity(vertices);
        for _ in 0..vertices {
            frame.push([
                i16::from_le_bytes([data[at], data[at + 1]]),
                i16::from_le_bytes([data[at + 2], data[at + 3]]),
                i16::from_le_bytes([data[at + 4], data[at + 5]]),
            ]);
            at += 6;
        }
        poses.push(frame);
    }
    Ok(Animation {
        name,
        fps: if fps > 0.0 { fps } else { 10.0 },
        frames: poses,
    })
}

fn u32_at(data: &[u8], at: usize) -> Result<u32, String> {
    data.get(at..at + 4)
        .map(|bytes| u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
        .ok_or_else(|| "read past the end of a file".to_string())
}

fn u16_at(data: &[u8], at: usize) -> Result<u16, String> {
    data.get(at..at + 2)
        .map(|bytes| u16::from_le_bytes([bytes[0], bytes[1]]))
        .ok_or_else(|| "read past the end of a file".to_string())
}

fn f32_at(data: &[u8], at: usize) -> Result<f32, String> {
    data.get(at..at + 4)
        .map(|bytes| f32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
        .ok_or_else(|| "read past the end of a file".to_string())
}

/// The step table of IMA ADPCM (`IMA ADPCM` / DVI4), as the WAV specification
/// prints it.
const IMA_STEPS: [i32; 89] = [
    7, 8, 9, 10, 11, 12, 13, 14, 16, 17, 19, 21, 23, 25, 28, 31, 34, 37, 41, 45, 50, 55, 60, 66,
    73, 80, 88, 97, 107, 118, 130, 143, 157, 173, 190, 209, 230, 253, 279, 307, 337, 371, 408,
    449, 494, 544, 598, 658, 724, 796, 876, 963, 1060, 1166, 1282, 1411, 1552, 1707, 1878, 2066,
    2272, 2499, 2749, 3024, 3327, 3660, 4026, 4428, 4871, 5358, 5894, 6484, 7132, 7845, 8630,
    9493, 10442, 11487, 12635, 13899, 15289, 16818, 18500, 20350, 22385, 24623, 27086, 29794,
    32767,
];
const IMA_INDEX: [i32; 16] = [-1, -1, -1, -1, 2, 4, 6, 8, -1, -1, -1, -1, 2, 4, 6, 8];

/// A WAV the audio backend can actually decode.
///
/// The phones' weapon clips are IMA ADPCM (`fmt` tag `0x11`, four bits a
/// sample); everything else is passed through only when it is ordinary 16-bit
/// PCM. Decoding the format here is what keeps `bevy_audio`, which unwraps its
/// decoder's result inside a task pool, from taking the game down with it.
fn playable_sound(data: &[u8]) -> Option<Vec<u8>> {
    if data.len() < 12 || &data[0..4] != b"RIFF" || &data[8..12] != b"WAVE" {
        return None;
    }
    let (format, channels, block_align, bits) = wav_format(data)?;
    match format {
        1 if bits == 16 => Some(data.to_vec()),
        17 if bits == 4 => ima_adpcm(data, channels, block_align),
        _ => None,
    }
}

/// The `fmt ` chunk's format tag, channel count, block alignment and bits.
fn wav_format(data: &[u8]) -> Option<(u16, u16, usize, u16)> {
    let mut at = 12;
    while at + 8 <= data.len() {
        let id = &data[at..at + 4];
        let size = u32::from_le_bytes(data[at + 4..at + 8].try_into().ok()?) as usize;
        if id == b"fmt " && size >= 16 {
            let chunk = data.get(at + 8..at + 8 + size)?;
            let format = u16::from_le_bytes([chunk[0], chunk[1]]);
            let channels = u16::from_le_bytes([chunk[2], chunk[3]]);
            let align = u16::from_le_bytes([chunk[12], chunk[13]]) as usize;
            let bits = u16::from_le_bytes([chunk[14], chunk[15]]);
            return Some((format, channels, align, bits));
        }
        at += 8 + size + (size & 1);
    }
    None
}

/// The bytes of the `data` chunk.
fn wav_data(data: &[u8]) -> Option<&[u8]> {
    let mut at = 12;
    while at + 8 <= data.len() {
        let id = &data[at..at + 4];
        let size = u32::from_le_bytes(data[at + 4..at + 8].try_into().ok()?) as usize;
        if id == b"data" {
            return data.get(at + 8..(at + 8 + size).min(data.len()));
        }
        at += 8 + size + (size & 1);
    }
    None
}

/// Unpacks mono 4-bit IMA ADPCM into 16-bit PCM at the phones' 22 050 Hz.
fn ima_adpcm(data: &[u8], channels: u16, block_align: usize) -> Option<Vec<u8>> {
    if channels != 1 || block_align < 5 {
        return None;
    }
    let payload = wav_data(data)?;
    let mut pcm: Vec<i16> = Vec::with_capacity(payload.len() * 2);
    for block in payload.chunks_exact(block_align) {
        let predictor = i16::from_le_bytes([block[0], block[1]]);
        let mut state = predictor as i32;
        let mut index = block[2].min(88) as usize;
        pcm.push(predictor);
        for &byte in &block[4..] {
            for nibble in [byte & 0x0f, byte >> 4] {
                let step = IMA_STEPS[index];
                let mut diff = step >> 3;
                if nibble & 4 != 0 {
                    diff += step;
                }
                if nibble & 2 != 0 {
                    diff += step >> 1;
                }
                if nibble & 1 != 0 {
                    diff += step >> 2;
                }
                state += if nibble & 8 != 0 { -diff } else { diff };
                state = state.clamp(i16::MIN as i32, i16::MAX as i32);
                index = (index as i32 + IMA_INDEX[nibble as usize]).clamp(0, 88) as usize;
                pcm.push(state as i16);
            }
        }
    }
    let bytes: Vec<u8> = pcm.iter().flat_map(|sample| sample.to_le_bytes()).collect();
    Some(crate::game::rsc::pcm_wav(&bytes))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Individual mode, no flip, every index zero: the left half must come out
    /// as the first base plus table 0's first modifier, the right half as the
    /// second base (black here) plus the same modifier.
    #[test]
    fn a_flat_etc1_block_decodes_to_its_bases() {
        // r1 = 0xF, b1 = 0x8, both bases' other channels zero, table 1 = 0.
        let block: u64 = 0xF000_8000_0000_0000;
        let mut pixels = [0u8; 64];
        etc1_block(block, &mut pixels);
        assert_eq!(&pixels[0..4], &[255, 2, 138, 255]);
        // Pixel 15 is the far corner, in the second half.
        assert_eq!(&pixels[60..64], &[2, 2, 2, 255]);
    }

    /// The differential mode's signed three-bit delta: a base of 30 (expanded
    /// to 247) and a red delta of +1 (expanded to 255) must land on the two
    /// halves and then the modifier on top of each.
    #[test]
    fn a_differential_block_puts_its_delta_on_the_second_half() {
        // Bit 33 is the differential flag; bits 59-63 are the red base and
        // bits 56-58 its signed delta.
        let block: u64 = (1 << 33) | (30 << 59) | (1 << 56);
        let mut pixels = [0u8; 64];
        etc1_block(block, &mut pixels);
        assert_eq!(&pixels[0..4], &[249, 2, 2, 255]);
        assert_eq!(&pixels[60..64], &[255, 2, 2, 255]);
    }

    /// The clips' Z sign is decided from the rest pose, not assumed: a mesh
    /// whose clips already match keeps its frames, and one stored mirrored is
    /// turned to match.
    #[test]
    fn clips_are_turned_to_their_mesh() {
        let vertices = [[0.0, 0.0, 0.0], [0.0, 0.0, 1.0], [-0.5, 0.0, 2.0]];
        let plain = [[0i16, 0, 0], [0, 0, 800], [-400, 0, 1600]];
        let mirrored = [[0i16, 0, 0], [0, 0, -800], [-400, 0, -1600]];

        let mut clips = vec![Animation {
            name: "walk".into(),
            fps: 8.0,
            frames: vec![plain.to_vec()],
        }];
        align_clips_to_mesh(&vertices, &mut clips);
        assert_eq!(clips[0].frames[0], plain.to_vec());

        let mut clips = vec![Animation {
            name: "walk".into(),
            fps: 8.0,
            frames: vec![mirrored.to_vec()],
        }];
        align_clips_to_mesh(&vertices, &mut clips);
        assert_eq!(clips[0].frames[0], plain.to_vec());
    }

    /// The five quarries the phone's Ice Age adds, read the way a hunt reads
    /// them: every one brings its mesh, its skin and its clips.
    #[test]
    #[ignore = "reads Ice Age.apk"]
    fn the_ice_age_quarries_load() {
        for name in [
            "indricothere",
            "hyaenodon",
            "doedicurus",
            "andrewsarchus",
            "titanis",
        ] {
            let character = character(Game::IceAge, name)
                .unwrap_or_else(|error| panic!("{name}: {error}"));
            assert!(
                character.model.vertices.len() >= 3 * 300,
                "{name} has too few triangles"
            );
            assert!(
                !character.model.animations.is_empty(),
                "{name} has no clips"
            );
            println!(
                "{name}: {} triangles, {} clips, {}x{} skin, {:.2} m tall",
                character.model.vertices.len() / 3,
                character.model.animations.len(),
                character.model.texture_width,
                character.model.texture_height,
                character.model.height,
            );
        }
    }

    /// Dinosaur Hunter's nine extras, read the way a hunt reads them: the
    /// eight released species and the unreleased Dilophosaurus, whose model and
    /// clips shipped without a stat sheet.
    #[test]
    #[ignore = "reads carnivores HD.apk"]
    fn the_dinosaur_hunter_exclusives_load() {
        for name in [
            "amargasaurus",
            "carnotaurus",
            "coelophysis",
            "gigantoraptor",
            "iguanodon",
            "oviraptor",
            "troodon",
            "utahraptor",
            "dilophosaurus",
        ] {
            let character = character(Game::DinosaurHunter, name)
                .unwrap_or_else(|error| panic!("{name}: {error}"));
            assert!(
                character.model.vertices.len() >= 3 * 300,
                "{name} has too few triangles"
            );
            assert!(
                !character.model.animations.is_empty(),
                "{name} has no clips"
            );
            println!(
                "{name}: {} triangles, {} clips, {}x{} skin, {:.2} m tall",
                character.model.vertices.len() / 3,
                character.model.animations.len(),
                character.model.texture_width,
                character.model.texture_height,
                character.model.height,
            );
        }
    }

    /// The real thing: one of the APKs' own textures, decoded and written out,
    /// so a wrong index order or flip shows as a scrambled picture rather than
    /// passing a hash.
    #[test]
    #[ignore = "writes target/pkm_check.png for a look"]
    fn pkm_dumps_a_texture() {
        let mut apk = Archive::open(Game::DinosaurHunter).expect("the HD apk");
        let data = apk
            .read("assets/textures/characters/allo.pkm")
            .expect("allo.pkm");
        let image = read_pkm(&data).expect("decoded");
        image.save("target/pkm_check.png").expect("written");
        println!("{}x{}", image.width(), image.height());
    }
}
