//! Data packs: authored additions the port can fetch and switch on without
//! replacing anything.
//!
//! The catalogue in `assets/packs/packs.ini` names each pack, where to fetch
//! it, where it comes from and what it is. The game only ever fetches a pack's
//! own archive into `packs/<id>.zip`, and the files are read straight out of
//! the zip, the way `mobile.rs` reads the phones' APKs, so no unpacked copy of
//! anybody's model is ever written to disk.
//!
//! Installing and switching on are two steps. Installing brings the archive in,
//! along with whatever conversion the port prepared for it; after that the DATA
//! PACKS screen can switch the pack on or off without touching it, and the
//! switches are kept in `packs/enabled.ini`.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;
use std::sync::mpsc::{self, Receiver, TryRecvError};

use bevy::prelude::*;

/// Where an installed pack's archive lives.
pub const FOLDER: &str = "packs";
/// The catalogue the port ships.
const CATALOGUE: &str = "assets/packs/packs.ini";
/// The switches: one catalogue id per line, for the packs that are on.
const SWITCHES: &str = "packs/enabled.ini";

/// One pack from the catalogue.
#[derive(Clone)]
pub struct Pack {
    pub id: String,
    /// The mod's own name, as its author gave it.
    pub name: String,
    pub author: String,
    pub licence: String,
    pub source: String,
    /// The archive the game fetches.
    pub download: String,
    /// The mod's download page beside it: where a fresh mirror link is found
    /// when the catalogue's own has gone stale.
    pub start: String,
    pub summary: String,
}

impl Pack {
    /// What the data packs screen calls it: the mod's name, then "Data Pack".
    pub fn label(&self) -> String {
        format!("{} Data Pack", self.name)
    }

    pub fn archive(&self) -> PathBuf {
        Path::new(FOLDER).join(format!("{}.zip", self.id))
    }

    pub fn installed(&self) -> bool {
        self.archive().is_file()
    }
}

/// A download in flight, polled by [`poll`].
pub struct Download {
    pub id: String,
    pub status: String,
    /// The transfer runs on its own thread; the result arrives here.
    result: Mutex<Receiver<Result<PathBuf, String>>>,
}

/// Every catalogue entry, the fetch that is running, and the switches.
#[derive(Resource, Default)]
pub struct Packs {
    pub packs: Vec<Pack>,
    pub download: Option<Download>,
    /// The ids that are switched on, as `packs/enabled.ini` keeps them.
    enabled: BTreeSet<String>,
}

impl Packs {
    pub fn load() -> Self {
        let packs = std::fs::read_to_string(CATALOGUE)
            .map(|text| parse(&text))
            .unwrap_or_else(|error| {
                warn!("no data pack catalogue ({CATALOGUE}): {error}");
                Vec::new()
            });
        let enabled = std::fs::read_to_string(SWITCHES)
            .map(|text| read_switches(&text))
            .unwrap_or_default();
        Self {
            packs,
            download: None,
            enabled,
        }
    }

    pub fn get(&self, id: &str) -> Option<&Pack> {
        self.packs.iter().find(|pack| pack.id == id)
    }

    /// Whether an installed pack is switched on. A pack that is not installed
    /// is never on, whatever the switch file says.
    pub fn enabled(&self, id: &str) -> bool {
        self.enabled.contains(id) && self.get(id).is_some_and(Pack::installed)
    }

    /// The packs the game should load right now.
    pub fn switched_on(&self) -> impl Iterator<Item = &Pack> {
        self.packs.iter().filter(|pack| self.enabled(&pack.id))
    }
}

/// Reads the switches, one catalogue id per line.
fn read_switches(text: &str) -> BTreeSet<String> {
    text.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .map(|line| line.to_ascii_lowercase())
        .collect()
}

/// The switch file as it is written: a stable order, so a diff of it means
/// something.
fn write_switches(enabled: &BTreeSet<String>) -> String {
    let mut text = String::from(
        "# Data packs switched on, one catalogue id per line.\n\
         # The DATA PACKS screen writes this; a pack that is not listed is off.\n",
    );
    for id in enabled {
        text.push_str(id);
        text.push('\n');
    }
    text
}

fn save_switches(enabled: &BTreeSet<String>) {
    let _ = std::fs::create_dir_all(FOLDER);
    if let Err(error) = std::fs::write(SWITCHES, write_switches(enabled)) {
        warn!("could not write {SWITCHES}: {error}");
    }
}

/// Switches an installed pack on or off and writes the switch down. A pack
/// that is not installed cannot be switched on.
pub fn set_enabled(packs: &mut Packs, id: &str, on: bool) {
    let changed = if on {
        packs.get(id).is_some_and(Pack::installed) && packs.enabled.insert(id.to_string())
    } else {
        packs.enabled.remove(id)
    };
    if !changed {
        return;
    }
    save_switches(&packs.enabled);
    info!("data pack {id} is {}", if on { "on" } else { "off" });
}

/// Reads the catalogue: one `[id]` section per pack.
fn parse(text: &str) -> Vec<Pack> {
    let mut packs: Vec<Pack> = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some(name) = line.strip_prefix('[').and_then(|rest| rest.strip_suffix(']')) {
            packs.push(Pack {
                id: name.trim().to_ascii_lowercase(),
                name: String::new(),
                author: String::new(),
                licence: String::new(),
                source: String::new(),
                download: String::new(),
                start: String::new(),
                summary: String::new(),
            });
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let key = key.trim().to_ascii_lowercase();
        let value = value.trim();
        let Some(pack) = packs.last_mut() else {
            continue;
        };
        match key.as_str() {
            "name" => pack.name = value.to_string(),
            "author" => pack.author = value.to_string(),
            "licence" => pack.licence = value.to_string(),
            "source" => pack.source = value.to_string(),
            "download" => pack.download = value.to_string(),
            "start" => pack.start = value.to_string(),
            "summary" => pack.summary = value.to_string(),
            _ => {}
        }
    }
    packs.retain(|pack| !pack.name.is_empty());
    packs
}

/// Starts fetching a pack's archive into `packs/<id>.zip`. The transfer runs on
/// its own thread; [`poll`] picks the result up.
pub fn start_download(packs: &mut Packs, id: &str) -> bool {
    if packs.download.is_some() {
        return false;
    }
    let Some(pack) = packs.get(id).cloned() else {
        return false;
    };
    let _ = std::fs::create_dir_all(FOLDER);
    let dest = pack.archive();
    let (sender, result) = mpsc::channel();
    let name = pack.label();
    let speaking = name.clone();
    std::thread::spawn(move || {
        let outcome = fetch(&pack, &dest).map(|()| dest.clone());
        let _ = sender.send(outcome.map_err(|error| format!("{speaking}: {error}")));
    });
    packs.download = Some(Download {
        id: id.to_string(),
        status: format!("Fetching {name}…"),
        result: Mutex::new(result),
    });
    true
}

/// Curl, with the headers ModDB expects and no console window.
fn curl(args: &[&str]) -> Result<std::process::Output, String> {
    let mut command = Command::new("curl");
    command.args(["-sSL", "--fail", "--max-time", "900"]);
    command.args(args);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0800_0000);
    }
    command
        .output()
        .map_err(|error| format!("could not run curl ({error})"))
}

/// Fetches one of ModDB's own pages and returns its body.
fn page(url: &str) -> Result<String, String> {
    let output = curl(&["-A", BROWSER, url])?;
    if !output.status.success() {
        return Err(format!("{url}: {}", output.status));
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

/// The mirror the download page currently offers, if it names one.
fn mirror_from(html: &str) -> Option<String> {
    let marker = "https://www.moddb.com/downloads/mirror/";
    let start = html.find(marker)?;
    let rest = &html[start..];
    let end = rest.find('"')?;
    Some(rest[..end].to_string())
}

/// Downloads a pack's archive, trying the catalogue's link first and asking the
/// mod's own page for a fresh mirror if that link has gone stale.
fn fetch(pack: &Pack, dest: &Path) -> Result<(), String> {
    let partial = dest.with_extension("part");
    let saved = |result: Result<std::process::Output, String>| match result {
        Ok(output) if output.status.success() => Ok(()),
        Ok(output) => Err(format!("{}: {}", pack.download, output.status)),
        Err(error) => Err(error),
    };
    let mut link = pack.download.clone();
    let mut outcome = saved(curl(&[
        "-A",
        BROWSER,
        "-e",
        "https://www.moddb.com/",
        "-o",
        &partial.to_string_lossy(),
        &link,
    ]));
    if outcome.is_err() && !pack.start.is_empty() {
        if let Ok(html) = page(&pack.start) {
            if let Some(mirror) = mirror_from(&html) {
                link = mirror;
                outcome = saved(curl(&[
                    "-A",
                    BROWSER,
                    "-e",
                    &pack.start,
                    "-o",
                    &partial.to_string_lossy(),
                    &link,
                ]));
            }
        }
    }
    outcome?;
    std::fs::rename(&partial, dest).map_err(|error| format!("could not store the archive: {error}"))
}

/// What the browser claims to be, so ModDB answers a plain curl like a visitor.
const BROWSER: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) CarnivoresBevyEdition";

/// Removes an installed pack's archive and switches it off with it.
pub fn remove(packs: &mut Packs, id: &str) {
    if let Some(pack) = packs.get(id) {
        if let Err(error) = std::fs::remove_file(pack.archive()) {
            warn!("could not remove {}: {error}", pack.archive().display());
        }
    }
    if packs.enabled.remove(id) {
        save_switches(&packs.enabled);
    }
}

/// Picks up a finished transfer.
pub fn poll(mut packs: ResMut<Packs>) {
    let Some(download) = packs.download.as_ref() else {
        return;
    };
    let outcome = match download.result.lock() {
        Ok(results) => match results.try_recv() {
            Ok(outcome) => Some(outcome),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => {
                Some(Err("the data pack transfer stopped".to_string()))
            }
        },
        Err(_) => None,
    };
    let Some(outcome) = outcome else {
        return;
    };
    let id = packs
        .download
        .as_ref()
        .map(|download| download.id.clone())
        .unwrap_or_default();
    match outcome {
        Ok(_) => {
            info!("data pack {id} is installed");
            // A fresh install comes switched on; the screen can turn it off.
            if packs.enabled.insert(id.clone()) {
                save_switches(&packs.enabled);
            }
        }
        Err(error) => warn!("{error}"),
    }
    packs.download = None;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_switches_round_trip() {
        let read = read_switches("# a comment\n\n  Alpha-Pack \nbeta_pack\n");
        assert_eq!(read.len(), 2);
        assert!(read.contains("alpha-pack"));
        assert!(read.contains("beta_pack"));
        assert_eq!(read_switches(&write_switches(&read)), read);
    }

    #[test]
    fn a_pack_that_is_not_installed_is_never_on() {
        let mut packs = Packs::default();
        packs.enabled.insert("ghost".to_string());
        assert!(!packs.enabled("ghost"));
        assert_eq!(packs.switched_on().count(), 0);
        set_enabled(&mut packs, "ghost", true);
        assert!(!packs.enabled("ghost"));
    }
}

