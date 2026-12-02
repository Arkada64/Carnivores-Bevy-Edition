//! Optional upscaled replacements for the games' own texture sheets.
//!
//! The originals' models carry 256-pixel-wide sheets in five bits a channel,
//! which is why a bush a couple of metres away is blocks of colour. An AI
//! upscaler can make a better job of that than a filter on the GPU can, and
//! this is the hook for trying it: `CARNY_UPSCALED=<folder>` points the scenery
//! loader at a tree of PNGs laid out as `<folder>/<game>/<area>/model_<n>.png`,
//! using the same numbering `export_textures` writes and the same area names
//! the data folders use (`area1`, `trophy`).
//!
//! Animals and near weapon models are the same 256-pixel sheets inside a `.CAR`
//! and follow the same tree one level down: `<folder>/<game>/animal/<stem>/`,
//! where the stem is the model's file name in lower case (`par2`, `weapon3`)
//! and the game is the data folder it was read from — every game ships its own
//! `HUNTER1.CAR`, so the stem alone would be ambiguous.
//!
//! The species only the phone games carry have no `.CAR`, so their sheets sit
//! in a mobile tree of their own: `<folder>/mobile/<dh|ia>/animal/<stem>/`, with
//! `dh` for Dinosaur Hunter and `ia` for the phone's Ice Age. Keeping them out
//! of the PC folders avoids colliding with a same-named `.CAR`.
//!
//! Nothing here is required: a missing file, an unreadable one or a folder that
//! is not there leaves that model with its original texture, so a hunt loads
//! exactly as before with the variable unset, and the folder can hold as many
//! or as few sheets as one cares to compare.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};

use bevy::prelude::*;

use crate::game::terrain::MapKind;

/// Whether the upscaled sheets are wanted. Off until the options screen turns
/// them on, or `CARNY_UPSCALED` names a folder for a one-off comparison.
static ON: AtomicBool = AtomicBool::new(false);
/// Where the tree of sheets lives, set once at startup.
static ROOT: OnceLock<Option<PathBuf>> = OnceLock::new();

/// Points the loaders at the tree of upscaled sheets: the one shipped under the
/// assets folder, unless `CARNY_UPSCALED` names another for a comparison run,
/// which also switches them on by itself.
pub fn set_root(shipped: PathBuf) {
    let from_env = std::env::var_os("CARNY_UPSCALED")
        .map(PathBuf::from)
        .filter(|path| !path.as_os_str().is_empty());
    if from_env.is_some() {
        ON.store(true, Ordering::Relaxed);
    }
    let _ = ROOT.set(Some(from_env.unwrap_or(shipped)));
}

/// The options screen's TEXTURES switch. The loaders read this as the next area
/// or hunt loads its sheets, so a change lands on the next hunt rather than on
/// the one in hand.
pub fn set_enabled(on: bool) {
    ON.store(on, Ordering::Relaxed);
}

/// The folder the sheets are read from, or nothing when they are switched off
/// or no tree was ever named.
fn root() -> Option<&'static PathBuf> {
    if !ON.load(Ordering::Relaxed) {
        return None;
    }
    ROOT.get().and_then(|root| root.as_ref())
}

/// The upscaled sheet for one scenery model of an area: RGBA pixels and their
/// size, or nothing when the folder has no replacement for it.
pub fn model(kind: MapKind, area: &str, index: usize) -> Option<(Vec<u8>, u32, u32)> {
    let path = root()?
        .join(kind.folder())
        .join(area)
        .join(format!("model_{index}.png"));
    read(&path)
}

/// The upscaled sheet for one `.CAR` — an animal or a first-person weapon,
/// which are the same format. `stem` is the model's file name without its
/// extension, in any case.
///
/// The alpha channel is forced opaque: an animal's sheet is keyed by the loader
/// itself (`sfOpacity` faces key their black texels) and the rest of the model
/// needs the black it paints with, so a replacement must not carry cut-outs of
/// its own.
pub fn animal(kind: MapKind, stem: &str) -> Option<(Vec<u8>, u32, u32)> {
    let path = root()?
        .join(kind.folder())
        .join("animal")
        .join(stem.to_ascii_lowercase())
        .join("model_0.png");
    animal_sheet(&path)
}

/// The upscaled sheet for a species the phone games carry. `game` is the
/// mobile folder: `dh` for Dinosaur Hunter, `ia` for the phone's Ice Age.
pub fn mobile_animal(game: &str, stem: &str) -> Option<(Vec<u8>, u32, u32)> {
    let path = root()?
        .join("mobile")
        .join(game)
        .join("animal")
        .join(stem.to_ascii_lowercase())
        .join("model_0.png");
    animal_sheet(&path)
}

fn animal_sheet(path: &Path) -> Option<(Vec<u8>, u32, u32)> {
    let (mut pixels, width, height) = read(path)?;
    for pixel in pixels.chunks_exact_mut(4) {
        pixel[3] = 255;
    }
    Some((pixels, width, height))
}

/// One PNG from the experiment folder as RGBA pixels and their size.
fn read(path: &Path) -> Option<(Vec<u8>, u32, u32)> {
    if !path.is_file() {
        return None;
    }
    let image = match image::open(path) {
        Ok(image) => image.to_rgba8(),
        Err(error) => {
            warn!("cannot read {}: {error}", path.display());
            return None;
        }
    };
    let (width, height) = image.dimensions();
    if width == 0 || height == 0 {
        return None;
    }
    debug!(
        path = %path.display(),
        width,
        height,
        "using an upscaled texture sheet"
    );
    Some((image.into_raw(), width, height))
}
