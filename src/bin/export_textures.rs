//! Writes model texture sheets out as PNGs, so an AI upscaler can be tried on
//! them: `cargo run --bin export_textures -- ia <area.rsc> <folder>` leaves
//! `model_0.png`, `model_1.png` and so on for an area's scenery,
//! `cargo run --bin export_textures -- car ia <model.car> <folder>` leaves
//! `model_0.png` for one animal or near weapon model, and
//! `cargo run --bin export_textures -- sheet <texture.tga|.crt> <out.png>`
//! converts one of the phone games' loose sheets. `CARNY_UPSCALED=<folder>`
//! makes the game read the upscaled copies back (see `src/game/upscaled.rs`).
//!
//! This is a tool, not a part of the game, so it walks the file itself rather
//! than sharing the loader: the layout is the same one `src/game/rsc.rs`
//! documents — a short header, the 128 px ground textures, then one block per
//! model of faces, vertices, nodes and its texture sheet, with Carnivores 2 and
//! Ice Age adding a billboard after each and animated models carrying frames.

use std::path::{Path, PathBuf};

use image::{ImageBuffer, Rgba};

/// Model block header, then sixteen more bytes before the faces.
const MODEL_HEADER: usize = 64;
const MODEL_EXTRA: usize = 16;
const FACE_SIZE: usize = 64;
const VERTEX_SIZE: usize = 16;
const NODE_SIZE: usize = 48;
/// The 128×128 RGB555 picture Carnivores 2 and Ice Age follow every model with.
const BILLBOARD_SIZE: usize = 128 * 128 * 2;
const GROUND_TEXTURE: usize = 128 * 128 * 2;
/// Sheet width; the height follows from the block's byte count.
const SHEET_WIDTH: usize = 256;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    // The phone games keep their sheets loose inside the APK: a TGA for most
    // characters and a Tatem `.crt` for a few. `sheet` turns either into the
    // PNG an upscaler can read.
    if args.first().map(String::as_str) == Some("sheet") {
        let (Some(input), Some(out)) = (args.get(1), args.get(2)) else {
            eprintln!("usage: export_textures sheet <texture.tga|.crt> <output.png>");
            std::process::exit(2);
        };
        if let Err(error) = export_sheet(Path::new(input), Path::new(out)) {
            eprintln!("{error}");
            std::process::exit(1);
        }
        return;
    }
    // `car` is the second thing this tool exports: an animal or a near weapon
    // is one `.CAR` per model rather than one RSC per area, and its sheet is
    // the whole of what an upscaler wants.
    if args.first().map(String::as_str) == Some("car") {
        let (Some(game), Some(car), Some(out)) = (args.get(1), args.get(2), args.get(3)) else {
            eprintln!("usage: export_textures car <c1|c2|ia> <model.car> <output folder>");
            std::process::exit(2);
        };
        export_car(game, Path::new(car), Path::new(out));
        return;
    }
    let mut args = args.into_iter();
    let (Some(kind), Some(rsc), Some(out)) = (args.next(), args.next(), args.next()) else {
        eprintln!("usage: export_textures <c1|c2|ia> <area.rsc> <output folder>");
        std::process::exit(2);
    };
    let header = match kind.as_str() {
        "c1" => 32,
        "c2" | "ia" => 80,
        other => {
            eprintln!("unknown game {other:?}; expected c1, c2 or ia");
            std::process::exit(2);
        }
    };

    let data = match std::fs::read(&rsc) {
        Ok(data) => data,
        Err(error) => {
            eprintln!("cannot read {rsc}: {error}");
            std::process::exit(1);
        }
    };
    if data.len() < header {
        eprintln!("{rsc} is shorter than its header");
        std::process::exit(1);
    }

    let textures = u32_at(&data, 0).unwrap_or(0) as usize;
    let models = u32_at(&data, 4).unwrap_or(0) as usize;
    let out = PathBuf::from(&out);
    if let Err(error) = std::fs::create_dir_all(&out) {
        eprintln!("cannot create {}: {error}", out.display());
        std::process::exit(1);
    }

    let mut pos = header + textures * GROUND_TEXTURE;
    let mut written = 0usize;
    for index in 0..models {
        let Some(flags) = u32_at(&data, pos + 28) else {
            eprintln!("model {index} header runs past the end of the file");
            break;
        };
        let Some(vertices) = u32_at(&data, pos + 64) else {
            break;
        };
        let Some(faces) = u32_at(&data, pos + 68) else {
            break;
        };
        let Some(nodes) = u32_at(&data, pos + 72) else {
            break;
        };
        let Some(size) = u32_at(&data, pos + 76) else {
            break;
        };
        let sheet = pos
            + MODEL_HEADER
            + MODEL_EXTRA
            + faces as usize * FACE_SIZE
            + vertices as usize * VERTEX_SIZE
            + nodes as usize * NODE_SIZE;
        let end = sheet + size as usize;
        if end > data.len() {
            eprintln!("model {index} texture runs past the end of the file");
            break;
        }

        let height = size as usize / 2 / SHEET_WIDTH;
        if height > 0 {
            let mut pixels = Vec::with_capacity(SHEET_WIDTH * height * 4);
            for pixel in 0..SHEET_WIDTH * height {
                let value =
                    u16::from_le_bytes([data[sheet + pixel * 2], data[sheet + pixel * 2 + 1]]);
                let r = (((value >> 10) & 0x1f) as u32 * 255 / 31) as u8;
                let g = (((value >> 5) & 0x1f) as u32 * 255 / 31) as u8;
                let b = ((value & 0x1f) as u32 * 255 / 31) as u8;
                // Black is the sheet's key colour; keeping it transparent lets
                // the same picture be upscaled and put straight back.
                let a = if r == 0 && g == 0 && b == 0 { 0 } else { 255 };
                pixels.extend_from_slice(&[r, g, b, a]);
            }
            let Some(image) = ImageBuffer::<Rgba<u8>, _>::from_raw(
                SHEET_WIDTH as u32,
                height as u32,
                pixels,
            ) else {
                continue;
            };
            let path = out.join(format!("model_{index}.png"));
            if let Err(error) = image.save(&path) {
                eprintln!("cannot write {}: {error}", path.display());
                break;
            }
            written += 1;
        }

        pos = end;
        if kind != "c1" {
            pos += BILLBOARD_SIZE;
        }
        // `flags & (1 << 31)`: an animated model carries frames after its
        // billboard — a twenty-byte header and this many vertices a frame.
        if flags & (1 << 31) != 0 {
            let Some(count) = u32_at(&data, pos + 4) else {
                break;
            };
            let Some(frames) = u32_at(&data, pos + 16) else {
                break;
            };
            pos += 20 + frames as usize * 3 * count as usize * 2;
        }
    }

    println!(
        "wrote {written} model sheet(s) from {rsc} into {}",
        out.display()
    );
}

/// A `.CAR`'s own header, then its faces and vertices, then the sheet — the
/// layout `src/game/dino.rs` parses. The sheet is 256 pixels wide and two
/// bytes a pixel in RGB555.
const CAR_HEADER: usize = 52;
const CAR_SHEET_WIDTH: usize = 256;

fn export_car(game: &str, car: &Path, out: &Path) {
    if !matches!(game, "c1" | "c2" | "ia") {
        eprintln!("unknown game {game:?}; expected c1, c2 or ia");
        std::process::exit(2);
    }
    let data = match std::fs::read(car) {
        Ok(data) => data,
        Err(error) => {
            eprintln!("cannot read {}: {error}", car.display());
            std::process::exit(1);
        }
    };
    let faces = u32_at(&data, 0x2C).unwrap_or(0) as usize;
    let vertices = u32_at(&data, 0x28).unwrap_or(0) as usize;
    let size = u32_at(&data, 0x30).unwrap_or(0) as usize;
    let sheet = CAR_HEADER + faces * FACE_SIZE + vertices * VERTEX_SIZE;
    if sheet + size > data.len() {
        eprintln!(
            "{}: the texture sheet runs past the end of the file",
            car.display()
        );
        std::process::exit(1);
    }
    let height = size / 2 / CAR_SHEET_WIDTH;
    if height == 0 {
        eprintln!("{}: no texture sheet", car.display());
        std::process::exit(1);
    }
    if let Err(error) = std::fs::create_dir_all(out) {
        eprintln!("cannot create {}: {error}", out.display());
        std::process::exit(1);
    }
    let mut pixels = Vec::with_capacity(CAR_SHEET_WIDTH * height * 4);
    for pixel in 0..CAR_SHEET_WIDTH * height {
        let value = u16::from_le_bytes([data[sheet + pixel * 2], data[sheet + pixel * 2 + 1]]);
        pixels.push((((value >> 10) & 0x1f) as u32 * 255 / 31) as u8);
        pixels.push((((value >> 5) & 0x1f) as u32 * 255 / 31) as u8);
        pixels.push(((value & 0x1f) as u32 * 255 / 31) as u8);
        // An animal's sheet stays opaque: the loader keys black itself for the
        // faces that ask for it, and the rest of the model paints with black.
        pixels.push(255);
    }
    let Some(image) = ImageBuffer::<Rgba<u8>, _>::from_raw(
        CAR_SHEET_WIDTH as u32,
        height as u32,
        pixels,
    ) else {
        eprintln!("{}: the sheet is not a whole number of rows", car.display());
        std::process::exit(1);
    };
    let path = out.join("model_0.png");
    if let Err(error) = image.save(&path) {
        eprintln!("cannot write {}: {error}", path.display());
        std::process::exit(1);
    }
    println!("wrote one sheet from {} into {}", car.display(), out.display());
}

/// One loose mobile texture as a PNG: a TGA through the image crate, or the
/// `.crt` format `src/game/mobile.rs` reads — a `u16` width and height, a byte
/// naming the texel format (`0x20` RGBA8, `0x18` RGB8), then the texels.
fn export_sheet(input: &Path, out: &Path) -> Result<(), String> {
    let image = if input
        .extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("crt"))
    {
        let data = std::fs::read(input).map_err(|error| format!("{}: {error}", input.display()))?;
        read_crt(&data).map_err(|error| format!("{}: {error}", input.display()))?
    } else {
        image::open(input)
            .map_err(|error| format!("{}: {error}", input.display()))?
            .to_rgba8()
    };
    if let Some(parent) = out.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|error| format!("cannot create {}: {error}", parent.display()))?;
    }
    image
        .save(out)
        .map_err(|error| format!("cannot write {}: {error}", out.display()))?;
    println!(
        "wrote a {}x{} sheet from {} into {}",
        image.width(),
        image.height(),
        input.display(),
        out.display()
    );
    Ok(())
}

fn read_crt(data: &[u8]) -> Result<ImageBuffer<Rgba<u8>, Vec<u8>>, String> {
    if data.len() < 5 {
        return Err("truncated header".to_string());
    }
    let width = u16::from_le_bytes([data[0], data[1]]) as u32;
    let height = u16::from_le_bytes([data[2], data[3]]) as u32;
    let channels = match data[4] {
        0x18 => 3,
        0x20 => 4,
        other => return Err(format!("unknown texel format {other:#04x}")),
    };
    let size = width as usize * height as usize * channels;
    let texels = data
        .get(5..5 + size)
        .ok_or_else(|| "texels are out of bounds".to_string())?;
    let rgba: Vec<u8> = if channels == 4 {
        texels.to_vec()
    } else {
        texels
            .chunks_exact(3)
            .flat_map(|pixel| [pixel[0], pixel[1], pixel[2], 0xff])
            .collect()
    };
    ImageBuffer::from_raw(width, height, rgba)
        .ok_or_else(|| format!("{width}x{height} is not an image"))
}

fn u32_at(data: &[u8], offset: usize) -> Option<u32> {
    let bytes = data.get(offset..offset + 4)?;
    Some(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
}
