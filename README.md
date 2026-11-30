# Open Carnivores

An unofficial, from-scratch reimplementation of the classic *Carnivores* hunting games,
written in Rust on [Bevy](https://bevyengine.org) 0.20.

It merges the islands, animals and weapons of **Carnivores** (1998), **Carnivores 2** (1999)
and **Carnivores: Ice Age** (2001) onto one planet, and reads the games' own data files —
`.CAR` models with their vertex animations, `.3DF` scenery, `AREAS` terrain, textures, sounds
and menu art — instead of recreating them.

Not affiliated with or endorsed by Action Forms, WizardWorks, Infogrames, Tatem Games,
Beatshapers or Digital Dreams Entertainment. *Carnivores* and its assets remain the property
of their owners.

## Goals

1. **Port the originals' behaviour, not an impression of it.** Timings, senses, herding,
   weapon handling, ambience levels and map data come from the games' own files and, where
   available, their released code. A plausible-looking invention that disagrees with the
   original is a bug.
2. **Three games in one shell.** All 16 islands, 11 species and 7 weapons are playable from a
   single front end, and each keeps the behaviour it had in its own game.
3. **The originals' own art and audio.** Menus, portraits, HUD pieces, models, sounds and the
   menu theme are taken from the retail data, converted to formats the port can load — not
   redrawn or imitated.
4. **The retail games stay read-only.** The port reads their data; it never launches,
   installs or modifies their binaries.
5. **A fresh clone plays.** The data folders and the converted art are in the repository, so
   `cargo build` and running the executable is the whole setup.

## Where the port stands

Working today:

- Terrain, scenery, water, sky and fog built from the originals' `AREAS` maps, with their
  object placement, lighting and unit scale.
- A day cycle and weather over that sky. The dome is shader-drawn — gradient, sun and moon,
  stars and volumetric clouds marched between 900 m and 2,100 m — and keyed by each island's
  own cloud sheet, so every area keeps the palette its original art gave it. A hunt's day
  runs dawn to dusk to night in twenty minutes; clear, overcast, rain, snow and storm roll
  through on their own, moving the cloud cover, the haze distance, the light on the ground
  and the sea's glint, and laying rain or snow across the view.
- Animals with the games' own models and vertex animation: herds, wandering, grazing and
  resting behaviour, and the originals' perception test (sight, smell, hearing, wind) driven
  by the `DinoInfo` numbers.
- The originals' attacks: a predator that spots you stops to rear, scream or jump, then charges
  on its own heading — weaving in, skidding past a hard turn, lunging the last few metres — and
  its bite ends the hunt, as one touch does in the console.
- The original weapon handling — raise, fire and lower with first-person view models aimed
  down the sights — plus the ammo strip, health bar and footsteps.
- Carnivores 2's binoculars: its own `BINOCUL.3DF` plate, the `BinocularPower` zoom from 1.5
  to 3.0, and the `ScanLifeForms` readout of whatever is in the reticle; and its dinosaur
  calls, which turn an animal of the called species towards you and spook the rest.
- Carnivores 2's area map on `Tab`: its `MENU/MAPFRAME.TGA` plate with a picture generated from
  the island's own ground textures, one sample per four cells, the console's
  `GenerateMapImage`, and the hunter ringed in green. Because it is built from map data rather
  than painted art, any area that carries textures can show one.
- Per-area ambience: each island's own loop and its scatter sounds.
- Carnivores 2's trophy plate over a kill: its `MENU/TROPHY_G.TGA` frame and the console's
  twenty seconds, printing the name, weight, weapon, range, score and the hour — and rows the
  console never had, for head hits, the tranquilizer, the accessories and the transport.
- The DinoHunt transport: a kill on dry land calls `Ship2a` in from ninety metres out, and it
  winches the body up and carries it home, with the hull's own jet, winch and voice cues.
- The trophy room as a place rather than a picture: the menu opens Carnivores 2's own
  `TROPHY.MAP` lodge, every kill is filed there and stands on the map's landing cells, and
  looking at one prints its record on the console's `TROPHY.TGA` plate. The book is saved to
  `saves/trophy01.sav` and read back at launch.
- Menus painted from the games' art: a live 3D main menu over a real island, where the
  dinosaur walks and idles on the game's own animal AI, its title carved over the plates in the
  originals' lettering; a hunt setup screen in the Carnivores 2 console's arrangement, drawn for
  widescreen; options, credits, pause, the trophy room and the failed-hunt report.
- Menu music: Ice Age's `SOUNDFX/MENUAMB.WAV`, looped across the title and hunt setup screens.

Still open:

- The rest of the original HUD art (the weapon paintings and the ammo strip) instead of
  code-drawn frames, and collisions in the trophy lodge, whose walls are scenery.
- The Carnivores 2 console's radar accessory, whose dots belong on the area map, and the
  night-vision view its night hunts use. Its dawn/day/night switch, tranquilizer, observer
  mode and the rest of the equipment column are wired into the hunt.
- Multiplayer, and a licence for the source.

`PROGRESS.md` is the running record of what has been done and when. `TODO.md` is the backlog,
with the technical notes behind the solved problems.

## Controls

| Input | Action |
| --- | --- |
| `W` `A` `S` `D` | Move |
| Right mouse (hold) | Look |
| `Shift` | Run, only with the weapon lowered and standing |
| `Ctrl` (hold) | Crouch |
| `Space` | Jump |
| Left mouse | Raise the weapon, then fire |
| `H` | Raise / lower the weapon |
| `B` | Binoculars, only with the weapon lowered |
| `+` / `-` (numeric keypad) | More / less magnification while looking through them |
| `Tab` | Area map, only with the weapon lowered and the binoculars down |
| `C` | Sound the selected call |
| `V` | Show the call icon; press again while it is up to pick another call |
| `Caps Lock` | Wind indicator and compass on / off |
| `Esc` | Pause |

## Building

Requires Rust 1.97.1 or newer.

```sh
cargo build --release
target/release/open-carnivores.exe
```

`play.bat` does the same with a debug build.

## Game data

The game reads the original data at runtime from these folders, so a fresh clone runs as-is:

| Folder | Game | Override |
| --- | --- | --- |
| `Carnivores1/HUNTDAT` | Carnivores (1998) | `CARNIVORES_C1_DATA` |
| `extracted/carnivores2/HUNTDAT` | Carnivores 2 (1999) | `CARNIVORES_C2_DATA` |
| `Carnivores_Ice_Age_V2/Carnivores Ice Age/HUNTDAT` | Carnivores: Ice Age (2001) | `CARNIVORES_IA_DATA` |

`assets/` holds the port's own runtime media: converted menu and HUD art, audio and shaders.
The originals' executables, DLLs and installation media are not part of the repository.

`src/bin/` holds the small tools used to unpack the games' archives and convert their art
into `assets/`.

`c1_audio/` is a listening copy of the sounds extracted from the first game's data, kept for
picking and checking audio by ear.

## Licence

The source code's licence is still to be chosen. It does not cover the original game data and
art in this repository, which belongs to the games' owners and is included so the project can
be built and played.
