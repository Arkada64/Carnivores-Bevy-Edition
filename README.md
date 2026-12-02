# Carnivores: Bevy Edition

An unofficial, from-scratch reimplementation of the classic *Carnivores* hunting games,
written in Rust on [Bevy](https://bevyengine.org) 0.20. The title says what it is. (It was
called *Turan Choks* — the captain of the survey ship, and the first island's own name — and
*Open Carnivores* before that, until another port turned out to have that name.)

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
2. **Three games in one shell.** All 16 islands, 35 quarries and 7 weapons are playable from a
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
- A sky of the port's own, and a day cycle and weather under it. The dome is shader-drawn and
  takes nothing from the games' cloud sheets: the climate works the colours out from the sun's
  elevation (a blue zenith, a haze that warms into an afterglow on the sun's side, an amber
  face at the horizon, a navy night) and from the weather's grey, and the shader turns them
  into a gradient with a horizon band, sun and moon discs of real angular size, stars and two
  sheets of cloud at 1,250 m and 2,700 m. The same dome hangs over the hunt, the menu backdrop
  and the lodge. A hunt's day runs dawn to dusk to night in twenty minutes, and the weather
  follows the island: the Jurassic islands get clear skies, rain, thunderstorms with sheet
  lightning and ground fog, while Ice Age is under snow for the whole hunt, thickening into
  snow fog and then a blizzard. A front moves the cloud cover, the haze, the light, the
  ground's cloud shadows and the sea's glint, and falls around the hunter as real drops and
  flakes — each drop sized and slowed by its own diameter, slanted by the wind, and leaving a
  ring where it meets the ground; snow drifting and swaying in a log-normal spread of crystal
  sizes, with a blizzard's sixteen-metre wind carrying both sideways. A fair-weather sky builds
  cumulus with carved, lit crowns; a front flattens the same shader into stratus. The wind is one vector that veers and
  gusts through the hunt, so the slant moves, the clouds drift with it and a gust thickens the
  fall. The dials' vane is turned by that same heading, so it swings as the weather shifts
  instead of standing where the island opened; the cloud decks ride a stretched drift so they
  visibly cross the sky, while the shadows under them keep the surface rate. The weather is audible too: a rain bed, the hush of snow, a blizzard's gale and thunder
  a moment after the flash, all louder walking into the wind. The beds are the originals' own
  recordings: `cargo run --bin bake_weather -- <folder>` reads the folder the games ship them in
  (`Sounds/`, or e.g. `D:/Sounds`) and cuts them into seamless loops, and bakes each thunder
  recording into near, middle and far rolls. Most strikes are across the valley, so the
  roll arrives after the flash has gone — the further the strike the longer the wait, the quieter
  it is and the less of its crack survives.
- Animals with the games' own models and vertex animation: herds, wandering, grazing and
  resting behaviour, and the originals' perception test (sight, smell, hearing, wind) driven
  by the `DinoInfo` numbers — and shortened by the weather, so fog blinds them, rain washes
  their scent away and a blizzard covers a stalk. Their tread is audible: the originals' dry
  `HWALK1-3` boots, one per stride, pitched down for a bigger animal — and the `FOOTW1-3`
  splashes only for a foot that goes into water, the way Carnivores 2 plays them.
- The originals' attacks: a predator that spots you stops to rear, scream or jump, then charges
  on its own heading — weaving in, skidding past a hard turn, lunging the last few metres — and
  its bite ends the hunt, as one touch does in the console.
- The original weapon handling — raise, fire and lower with first-person view models aimed
  down the sights — plus the ammo strip, health bar and footsteps. Every shot throws a muzzle
  blast and a short curl of smoke off the barrel, sized to the gun and drawn over it, so the
  flash reads on the frame the trigger is pulled rather than after the recoil. The phone's
  revolver has no PC model of its own, so it is drawn on the classic pistol's arms: the same
  mesh and UV layout, painted with the classic hunter's gloves and sleeve. Each gun loads a
  magazine of the size `_RES.TXT` gives it and plays its own reload clip when that is spent;
  Double Ammo carries a second magazine, and the double-barrel opens after every two shells.
  The strip draws the gun's own cartridge and never more rounds than it loads, so the revolver
  shows pistol rounds rather than shells and the double-barrel shows the two that are in it;
  the revolver's armoury painting is the port's own (`assets/ui/weapon/6.png`), on the same
  plate as the six the games ship.
  Several weapons can be packed for one hunt, as the console's weapons column allows, each with
  its own rounds; the number keys draw them.
- The originals' aim points: each species' target zones as its own manual lists them (head,
  neck and back on a Parasaurolophus, the eye alone on a T-Rex), where one shot drops the animal
  where it stands and a shot anywhere else only wounds it. A body falls on the model's own death
  clip, and a tranquilized one sleeps on its sleep clip.
- A hunter's career: every trophy pays credits — ten per point it scores — and the hunt screen
  sells licences for islands and weapons, starting from Carnivores' first island and the 9mm
  pistol, the shotgun being the first licence bought. Dinosaurs are free to hunt on any island;
  the only gate left is the era, so an Ice Age animal stays on Ice Age ground. The account and
  the licences are kept in `saves/profile.sav`.
- Carnivores 2's binoculars: its own `BINOCUL.3DF` plate, the `BinocularPower` zoom from 1.5
  to 3.0, and the `ScanLifeForms` readout of whatever is in the reticle, with its name,
  weight and range; and its dinosaur calls, which turn an animal of the called species
  towards you and spook the rest.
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
  widescreen; options with master and music volume (both start at 80%), mouse sensitivity and
  field of view, credits, pause, the trophy room and the failed-hunt report.
- Menu music: Ice Age's `SOUNDFX/MENUAMB.WAV`, looped across the title and hunt setup screens.

Still open:

- The rest of the original HUD art (the weapon paintings and the ammo strip) instead of
  code-drawn frames, and collisions in the trophy lodge, whose walls are scenery.
- The night-vision view Carnivores 2's night hunts use, and the console's 100-credit
  budget. Its dawn/day/night switch, tranquilizer and observer mode are in, and the
  equipment column carries both games' sets: camouflage, radar, cover scent, the double
  load and Ice Age's supply drop.
- Multiplayer. The stack is settled (matchbox WebRTC with a
  self-hosted signaling server and join codes); `TODO.md` has the plan.

`PROGRESS.md` is the running record of what has been done and when. `TODO.md` is the backlog,
with the technical notes behind the solved problems.

## Controls

| Input | Action |
| --- | --- |
| `W` `A` `S` `D` | Move |
| Mouse | Look — the hunt captures the pointer; `Esc` gives it back |
| `Shift` | Run, only with the weapon lowered and standing |
| `Ctrl` (hold) | Crouch |
| `Space` | Jump |
| Left mouse | Raise the weapon, then fire |
| `H` | Raise / lower the weapon |
| `1` – `9`, `0` | Draw a packed weapon; `1` is the top of the weapons column |
| `G` | Call in Ice Age's supply drop, once per hunt, if it was packed |
| `B` | Binoculars, only with the weapon lowered |
| `+` / `-` (numeric keypad) | More / less magnification while looking through them |
| `Tab` | Area map, only with the weapon lowered and the binoculars down |
| `C` | Sound the selected call |
| `V` | Show the call icon; press again while it is up to pick another call |
| `Caps Lock` | Wind indicator and compass on / off |
| `Esc` | Pause |

A gamepad works at the same time as the keyboard, on the Xbox layout:

| Pad | Action |
| --- | --- |
| Left stick | Move, as slowly as you push it |
| Right stick | Look |
| Right trigger | Raise the weapon, then fire |
| Left trigger (hold) | Steady aim: the stick turns more slowly |
| Left bumper | Run, with the same guards as `Shift` |
| `B` (hold) | Crouch |
| `A` | Jump |
| `X` | Raise / lower the weapon |
| `Y` | Binoculars |
| Right bumper | Sound the selected call |
| D-pad right | Next call |
| Back / View | Area map |
| Start / Menu | Pause |

A shot pulled on the right trigger is bent up to 2° towards an animal under the crosshair, because a stick wobbles where a mouse does not; mouse shots are never adjusted.

## Multiplayer (first pass)

Two hunters can share an island over a direct UDP link — no server, no account, no lobby.
One machine hosts, the other joins, and both open a hunt as usual:

```sh
CARNY_NET=host:7000 ./target/debug/carnivores-bevy.exe
CARNY_NET=join:192.168.1.4:7000 ./target/debug/carnivores-bevy.exe
```

The host listens on every interface of the port given, so a LAN needs nothing but the
port and the host's address; a firewall may ask once. Starting without `CARNY_NET` is
single-player and none of the link runs. This pass carries the hunters, not the hunt: each
game runs its own animals, weather and score, so both players should pick the same area
before they join. What crosses the link is where a hunter stands, which way he looks, which
gun is in his hands and whether he is alive — a joining hunter appears as the map's own
`HUNTER1.CAR` with his gun in his hand. That gun is the weapon's near model with the arm cut
away, gripped where a fist takes it and carried along his forward. When he dies his model goes
and the same hunter body the local death leaves is laid at the spot. The `mp_host`, `mp_join` and
`mp_body` scenarios check the link and that presentation; `mp_join` needs an `mp_host`
already running.

## Building

Requires Rust 1.97.1 or newer.

```sh
cargo build --release
target/release/carnivores-bevy.exe
```

`play.bat` does the same with a debug build. `package.bat` builds the standalone folder a
release ships as; see *Releases* below.

## Checking it

Debug builds carry a scenario runner that drives the game through a few scripted inputs and
photographs what comes out, so a change can be looked at without hunting by hand:

```sh
CARNY_SCENARIO=fire ./target/debug/carnivores-bevy.exe
```

Each run prints `SCENARIO <name> OK`, writes `target/scenario_<name>_*.png` and exits 0; a check
that fails says what went wrong and exits 1. `menu`, `console`, `packs`, `loading` and `hunt` step through
the front end (`loading` holds the reel before a hunt and photographs two of its tips); `fire` fires the revolver and holds the clock so the muzzle flash is in the
picture; `reload` spends both barrels of a double-loaded shotgun and checks the action opens
and comes back with two fresh shells; `ship` drops a hunted animal, checks the pilot answers at once and that the hull waits out
`ship::CALL_DELAY` before setting off, then follows the magnet and photographs the carcass on the hook; `water` stands on the first
shoreline it can find and photographs the sea's edge, then the same water under a downpour, then
at half past midnight; `cursor` checks the hunt takes the pointer, that bare mouse
movement turns the hunter, and that pausing gives the pointer back; `mp_body` feeds a peer
into the world, checks he is drawn, then kills him and checks his model is gone and the
death body is there; `mp_walk` photographs a walking peer mid-stride; `mp_gun` photographs the
shotgun and the phone revolver in a peer's hand, standing and walking; `mp_host` and `mp_join`
are the two halves of a real link, run in two processes; `blood` wounds an animal and photographs the drops it leaves behind; `flier` follows a
bird down; `weather` photographs fog, a thunderstorm and a held lightning flash; `sky` photographs
the cloud sheets on a clear day, twice two seconds apart so the drift can be compared, then a front;
`scope` draws the sniper and aims it at the hunter's own boots, where the optic's plate used to be cut
by the ground;
`pause` draws a weapon and opens the pause screen over it, so the near pass is held off the menu;
`blizzard` opens an Ice Age hunt and photographs its snow and then its blizzard. `CARNY_MENU_SPECIES=<index>` pins the dinosaur the menu backdrop puts in front of the camera, which it
otherwise picks at random; `setup` takes `CARNY_AREA` and `CARNY_TARGET` for the console's photo bay.
The runner is compiled out of release builds.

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

## Data packs

The main menu carries a **DATA PACKS** screen, fed by `assets/packs/packs.ini`, where a mod the
port knows can be fetched and kept without changing anything already in the game. Nothing a pack
carries can replace, repaint or stand in for an original gun, and the classic near models are
always the ones drawn.

The game fetches a pack from ModDB with `curl` into `packs/<id>.zip` and reads its files straight
out of that zip, the way the phones' APKs are read, so nothing is unpacked and no copy of the
author's work is written beside it. `packs/` is gitignored. The fetch sends the browser headers
ModDB expects, and if the catalogue's mirror link has gone stale it asks the mod's own start page
for a fresh one.

Installing and switching on are separate. A pack is switched on the moment it arrives, and the
screen's on/off plate turns it off and on again without fetching or converting anything; the
switches are kept in `packs/enabled.ini`, one catalogue id per line, and a pack that is not
switched on is not loaded. Removing a pack clears its switch with it. The screen's row says
INSTALLED, DISABLED or NOT HERE, so the difference between a pack that is absent and one that is
merely off is never hidden.

No pack is catalogued at the moment. The two that used to be here only offered skins — repainted
near models over the guns the port already ships — and those skins broke the sight lines, the
alignments and the weapon animations they were meant to improve, so they were withdrawn with the
skin system itself. The phone's revolver, which had no PC file at all and used to be hidden under
one of those skins, is read from `Ice Age.apk` directly and needs no pack. The pack-gun support
went with them: the armoury is the seven classic guns, fixed at indices 0–6, and no catalogue
entry can append to it.

## Menu art

The hunt console's olive plate is generated art (`assets/ui/hunt/console.png`), processed down to
a fine grain and painted in the console's own colour. No art from the original games is used for
the menus: the frames, bays, dials and rules are drawn in UI nodes, and the only retail art the
screen shows is the island photograph, the dinosaur portrait and the weapon picture.

## Releases

The repository holds code only — the games' data stays out of git, so no single file comes
near GitHub's 100 MB per-file limit and a clone stays a few megabytes. A release is a
packaged folder instead, the way a *Carnivores* mod ships its own data:

```text
dist/CarnivoresBevyEdition/
  carnivores-bevy.exe
  assets/            the port's converted art, audio and shaders
  data/c1/HUNTDAT/   Carnivores (1998)
  data/c2/HUNTDAT/   Carnivores 2 (1999)
  data/ia/HUNTDAT/   Carnivores: Ice Age (2001)
```

`package.bat` assembles that folder — running `import_assets` first if the converted art is
missing — and zips it to `dist/CarnivoresBevyEdition.zip`, roughly 300 MB. That is well inside the 2 GB
per-asset limit on a GitHub release, which is what makes a standalone download possible; the
repo itself never grows. The game looks for `data/<game>/HUNTDAT` beside itself before
falling back to the retail folders, so the packaged folder runs on a machine that has never
had a *Carnivores* install, and dropping a mod's own `data/` tree in its place works the same
way.

## Acknowledgements

`README.md`, the TODO and the code's comments cite the published work behind each technique.
The drop-size and fall-speed distributions, the ground splashes and the cumulus-versus-stratus
split were adopted from [bevy_elements](https://github.com/bevy-coven/bevy_elements) (MIT OR
Apache-2.0, © C. Thomas Brittain), whose notes describe them; no code from it is vendored or
copied, and the port's own implementations are in `src/game/precip.rs`,
`assets/shaders/precip.wesl` and `assets/shaders/sky.wesl`.

## Upscaled art

The games' model sheets are 256 pixels wide in five bits a channel, which is why foliage a couple
of metres away is blocks of colour. The port ships both sets. `assets/upscaled` holds a 4×
Real-ESRGAN replacement for every sheet the sweep reached — 429 files, 380 MB — and OPTIONS →
TEXTURES chooses between it and the games' own art: ORIGINAL to start with, the right arrow for
UPSCALED. An area reads its sheets as it loads, so the choice lands on the next hunt rather than
on the one in hand. Any sheet the tree does not hold keeps its original, so a partial sweep is a
partial improvement.

```sh
# 1. write an area's scenery sheets out as PNGs: model_0.png, model_1.png, ...
cargo run --bin export_textures -- ia "Carnivores_Ice_Age_V2/Carnivores Ice Age/HUNTDAT/AREAS/area1.rsc" mods/upscale/src/ia/area1

# or an animal's: a .CAR holds its model sheets, which land in the animal tree
cargo run --bin export_textures -- car c1 "Carnivores1/HUNTDAT/ALLO.CAR" mods/upscale/src/c1/animal/allo

# a phone-only species has no .CAR: pull its loose sheet from the APK and convert it
unzip -p "Ice Age.apk" assets/textures/characters/hyaenodon_model.tga > /tmp/hyaenodon.tga
cargo run --bin export_textures -- sheet /tmp/hyaenodon.tga mods/upscale/src/mobile/ia/animal/hyaenodon/model_0.png

# 2. upscale them — any 4× model will do; this is Real-ESRGAN's ncnn build, the engine Upscayl uses
mods/upscaler/realesrgan-ncnn-vulkan.exe -i mods/upscale/src/ia/area1 -o mods/upscale/out/ia/area1 -n realesrgan-x4plus -f png

# 3. play with them: OPTIONS -> TEXTURES, right arrow for UPSCALED. A run can also start with
# them on by naming a folder, which is how a fresh sweep is looked at before it is copied into
# place; the variable overrides the tree the switch reads.
CARNY_UPSCALED=mods/upscale/out ./target/debug/carnivores-bevy.exe

# 4. ship a fresh sweep: the switch reads the tree under the assets folder, which package.bat
# already carries into dist
cp -r mods/upscale/out assets/upscaled
```

The folder tree is `<game>/<area>` for scenery and `<game>/animal/<stem>` for an animal's `.CAR`
(`c1`, `c2`, `ia`; `area1`, `trophy`, `allo`), and files are numbered as `export_textures` writes
them. An animal's stem is its file name, matched without case, and only that animal's art is
replaced — the same `.CAR` on another island is the same file. The species only the phone games
carry have no `.CAR`: their loose TGA or `.crt` sheets live under
`mobile/<dh|ia>/animal/<stem>/model_0.png`, and `export_textures sheet` turns either format into
the PNG the upscaler needs. `mods/` is gitignored, so neither the tool nor its output is
committed; the copy the game reads is `assets/upscaled`, which is part of the release.

`mods/upscale/sweep.sh` does the whole set: every huntable area's RSC, every `.CAR` under the
three games' `HUNTDAT` folders and the phone games' loose character sheets, skipping the trophy
room and anything already upscaled. On this machine it wrote 429 sheets into 96 folders — c1 97
(79 scenery, 18 animals), c2 167 (148 + 19), ia 151 (133 + 18), and the phone-only species 14
(`mobile/dh` 9, `mobile/ia` 5) — 30 MB of source sheets and 378 MB of 4× PNGs. The `hunt`,
`fire`, `ship` and `blizzard` scenarios pass with the folder mounted and load only the current
area's sheets. The ignored `the_mobile_upscale_reaches_the_species` test loads Dilophosaurus and
Titanis at 1024 pixels through the mobile hook.

Every sheet the port draws — scenery, animals, weapons — is built with its colour carried out
under the clear texels and a full mip chain behind it. The keyed cut-outs leave black behind their
alpha, and without the bleed both the filter at an edge and the mip chain pulled that black into
fronds, teeth and wire fences; with no chain a large sheet had nothing to filter down to and
shimmered at distance.

Ground textures are not covered yet: they tile once per 2 m cell, and an upscaler that does not
know that leaves a seam at every edge. The menu backdrop's art and the HUD are still the
originals' 256-pixel sheets.

## Licence

The port's own source is **MIT** — see [`LICENSE`](LICENSE) and `Cargo.toml`'s `license = "MIT"`.
The copyright line names "the Carnivores: Bevy Edition contributors"; put your own name there if
you are the one publishing it.

That licence covers the code, not the original game data and art, which belongs to the games'
owners: the packaged release carries it so the game runs on its own, while the repository keeps
it out of git.

Downloaded mods go one step further out. `mods/` (gitignored) holds the *Improved Carnivores 2
and Ice Age Weapons* pack from ModDB: that page marks it **Proprietary**, the archive itself
carries no licence, credit or permission text, and so its models and textures stay
TheTyrianKnight's work — the port reads them from wherever the player puts them, they are never
committed, and bundling them would need his written permission first, plus whatever the games'
owners say about their game-derived geometry.
