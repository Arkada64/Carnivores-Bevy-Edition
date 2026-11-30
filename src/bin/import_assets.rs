//! Converts original Carnivores assets into formats the Bevy asset server loads.
//!
//! Bevy has no TGA loader, so the menus' 16-bit TGAs are expanded to PNG. WAV
//! files are already supported and are copied alongside them.
//!
//! ```text
//! cargo run --bin import_assets
//! cargo run --bin import_assets -- --out assets/original
//! ```
//!
//! Sources are read in place; the originals are never modified. Output lands in
//! `assets/original/<c1|c2|ia>/` mirroring each game's HUNTDAT layout.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};

use image::ImageFormat;

struct Source {
    name: &'static str,
    root: &'static str,
}

const SOURCES: [Source; 3] = [
    Source {
        name: "c1",
        root: "Carnivores1/HUNTDAT",
    },
    Source {
        name: "c2",
        root: "extracted/carnivores2/HUNTDAT",
    },
    Source {
        name: "ia",
        root: "Carnivores_Ice_Age_V2/Carnivores Ice Age/HUNTDAT",
    },
];

#[derive(Default)]
struct Stats {
    tga: usize,
    wav: usize,
    copied: usize,
    failed: usize,
}

fn main() {
    let mut output = PathBuf::from("assets/original");
    let mut args = env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "-o" | "--out" => {
                if let Some(value) = args.next() {
                    output = PathBuf::from(value);
                } else {
                    eprintln!("error: --out needs a directory");
                    std::process::exit(1);
                }
            }
            "-h" | "--help" => {
                println!("usage: import_assets [--out DIR]");
                return;
            }
            other => {
                eprintln!("error: unknown option '{other}'");
                std::process::exit(1);
            }
        }
    }

    let mut total = Stats::default();
    for source in &SOURCES {
        let root = Path::new(source.root);
        if !root.is_dir() {
            println!("{}: skipped ({} not found)", source.name, source.root);
            continue;
        }
        let stats = convert_source(root, &output.join(source.name));
        println!(
            "{}: {} TGA -> PNG, {} WAV copied, {} other files copied, {} failed",
            source.name, stats.tga, stats.wav, stats.copied, stats.failed
        );
        total.tga += stats.tga;
        total.wav += stats.wav;
        total.copied += stats.copied;
        total.failed += stats.failed;
    }

    println!(
        "\nDone: {} textures converted, {} sounds ready, {} failures",
        total.tga, total.wav, total.failed
    );
    println!("Output: {}", output.display());
}

fn convert_source(root: &Path, destination: &Path) -> Stats {
    let mut stats = Stats::default();
    let mut files = Vec::new();
    if let Err(error) = collect(root, &mut files) {
        eprintln!("  cannot walk {}: {error}", root.display());
        stats.failed += 1;
        return stats;
    }

    for path in files {
        let extension = path
            .extension()
            .and_then(|value| value.to_str())
            .unwrap_or_default()
            .to_ascii_lowercase();
        let Ok(relative) = path.strip_prefix(root) else {
            continue;
        };

        match extension.as_str() {
            "tga" => {
                let target = destination.join(relative).with_extension("png");
                if let Err(error) = convert_tga(&path, &target) {
                    eprintln!("  {}: {error}", path.display());
                    stats.failed += 1;
                } else {
                    stats.tga += 1;
                }
            }
            "wav" => {
                let target = destination.join(relative);
                if let Err(error) = copy_file(&path, &target) {
                    eprintln!("  {}: {error}", path.display());
                    stats.failed += 1;
                } else {
                    stats.wav += 1;
                }
            }
            // Text metadata is useful while building the content database.
            "txt" | "txm" | "txu" | "nfo" => {
                let target = destination.join(relative);
                match copy_file(&path, &target) {
                    Ok(()) => stats.copied += 1,
                    Err(error) => {
                        eprintln!("  {}: {error}", path.display());
                        stats.failed += 1;
                    }
                }
            }
            _ => {}
        }
    }

    stats
}

fn convert_tga(source: &Path, destination: &Path) -> Result<(), String> {
    let bytes = fs::read(source).map_err(|error| error.to_string())?;
    let image = image::load_from_memory_with_format(&bytes, ImageFormat::Tga)
        .map_err(|error| format!("TGA decode failed: {error}"))?;
    if let Some(parent) = destination.parent() {
        fs::create_dir_all(parent).map_err(|error| error.to_string())?;
    }
    image
        .save_with_format(destination, ImageFormat::Png)
        .map_err(|error| format!("PNG write failed: {error}"))
}

fn copy_file(source: &Path, destination: &Path) -> Result<(), String> {
    if let Some(parent) = destination.parent() {
        fs::create_dir_all(parent).map_err(|error| error.to_string())?;
    }
    fs::copy(source, destination)
        .map(|_| ())
        .map_err(|error| error.to_string())
}

fn collect(directory: &Path, files: &mut Vec<PathBuf>) -> std::io::Result<()> {
    for entry in fs::read_dir(directory)? {
        let path = entry?.path();
        if path.is_dir() {
            collect(&path, files)?;
        } else {
            files.push(path);
        }
    }
    Ok(())
}
