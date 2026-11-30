# TODO

## The attack (30 November)

- [x] A predator that spots the hunter stops, turns and shows its own see, scream or jump
      before charging; charges along its own heading with the console's speed and weave; skids
      past a hard turn; lunges the last few metres. Its bite ends the hunt.
- [ ] The kill is not played out: the console drops the hunter's body (`AddDeadBody`, `HUNT_EAT`),
      turns the view to it through `DemoPoint` and has the animal eat before the report. The port
      goes straight to the failed-hunt screen.
- [ ] A predator that loses the hunter wanders off; the console's `State` also has it circle the
      last place it saw him while `AfraidTime` runs down.
- [ ] The bite's height test uses the camera at 1.7 m where the console used the hunter's feet,
      so a hunter on a steep slope is bitten from slightly further above or below than he should
      be.

## The area map (30 November)

- [x] `Tab` raises Carnivores 2's `MENU/MAPFRAME.TGA` with a picture built from the area's
      own ground textures — `GenerateMapImage` and `DrawHMap`, marker included — so it works
      on any map that carries textures.
- [ ] Sea is drawn by tinting a water cell's own texture; the console samples a separate
      water list (`WaterList`, its `DataD` mip). Only shows where a map's water cells hold a
      bed texture.
- [ ] `RadarMode`'s animal dots are missing: there is no radar equipment item in the port.
- [ ] The map covers the compass and health bar under it at present; the console drew the
      map before `ShowControlElements` as well, so this may be right — worth a capture to
      compare.

## Reported from play (30 November)

- [x] A dinosaur could stand still through a walk cycle: the clip came
      from the activity alone, and `Wander` outlived the walk by a metre.
      The clip now follows the ground covered (`Animal::gait`).
- [x] Abandoning a hunt crashed the menu with `Resource does not exist`:
      `world::teardown` removed `Herds`, which the menu's own setup and
      behaviour systems require. Teardown empties it instead.
- [x] Water stood up out of ponds. Each body now keeps one surface level (the
      middle of its own cells) and dry cells borrow the nearest body's level, so
      shoreline triangles cannot slope from a hill lake down to the sea.
- [ ] Water depth is still a shore-distance field rather than a sea bed, so open
      water in a small pond reads as shallow. C2 and Ice Age store the bed as
      zero; Carnivores 1's `HMap2` has the real bed and could feed the shader.
- [ ] Compare a handful of Carnivores 1 lakes against original captures: the
      body's median level is a good guess at the surface, not the authored one.
- [x] Clouds drew as flat horizontal sheets: the cloud noise took the slab's own
      height as its vertical coordinate. It is sampled in world space now, with
      the vertical stretched so the puffs read as volumes.
- [ ] The horizon band of the cloud layer still compresses into streaks at low
      view angles; worth a distance-based fade if it bothers.
- [x] The wind vane drew inside out (front-face culling on a model wound the
      other way) and was sized from its width alone. Both dials draw both faces
      now and the vane uses its larger horizontal extent.
- [ ] Check the dials' size and placement against Carnivores 2 captures; the
      vane reads as a ring with an arrow at present, which may be too wide.
- [x] Revolver: Ice Age's `PISTOL.CAR` and its `Weapon*.TGA` painting both load
      (`ui/weapon/6.png`), verified in game and in the hunt setup screen.
- [ ] The HUD and menu art under `assets/ui/**` is not produced by
      `import_assets`; portraits, land pictures, ammo icons and button plates
      come from an export that lives outside the source-only repository.

## The transport (30 November)

- [x] A kill on dry land is collected by `Ship2a`; the body waits for it instead of
      being carted off.
- [ ] The hull flies a straight line from its standoff to the carcass, as the
      console's `DeltaFunc` on `Ship.pos.y` did, so a kill in a valley can put it
      through a ridge on the way in.
- [ ] Its sounds are mixed flat: the port has no spatial audio, so the jet does not
      pan as the hull crosses. `AddVoice3d` in the console did.
- [x] The console files the trophy and its score at the kill (`AddShipTask`) and shows
      a `TrophyTime` note for twenty seconds; the port raises its plate on the same
      twenty-second timer, with rows for the modifiers the console never printed.
- [x] Nothing keeps the records: the plate is a notice, and the trophy room still opens
      on an empty book, so a hunt's trophies are gone when the hunt ends. The room now
      files every kill in Carnivores 2's own `TROPHY.MAP`, hangs it on a landing cell and
      saves the book to `saves/trophy01.sav`.
- [ ] The lodge has no collisions: its walls are scenery, so the hunter can walk through
      them and out of the building. The console's map carries its own collision data.
- [ ] The room is silent: `TROPHY.RSC`'s ambient beds are not played there.
- [ ] The room opens in the middle of the hall rather than on `PlaceHunter`'s cell (76, 70),
      which stands against an inner partition and fills half the frame with stone.
- [ ] The binos and the calls still work while a body is being collected, but nothing
      stops the hunter shooting a second animal during the lift: the queue holds it
      and the next hull is called when this one is home.

## Hunt setup (30 November)

- [ ] Radar is in the console's equipment column (-30%) but the port has no
      area-map HUD for it to turn on, so it is left out of the list until a map
      screen exists; the equipment icons skip `EQUIP2` for the same reason.
- [ ] Night hunts open at 21:30 and rely on the port's moonlight: the originals
      switch on a green night-vision view, which the port does not have.
- [ ] Dawn and Night change animal behaviour in the originals (small herbivores
      sleep at night, carnivores are tamer at dawn and bolder at night). Only the
      clock follows the switch so far.
- [ ] Tranquilized animals lie where they fall for 45 s. They are filed in the trophy
      room like any other kill, as the port pays points for the drug, where the console
      skipped the whole record (`if (!Tranq)`).
- [ ] The ACCOUNT plate shows the hunt's point multiplier rather than a points
      balance: the port has no credits economy to spend or earn yet.

## Scenery density (solved)

The original source (publicly released Action Forms code) settles it: there is
no runtime scatter — every plant is one object cell — but `LoadModel` in
`Resources.cpp` doubles every scenery vertex and reflects Z:

    gVertex[v].x *= 2;  y *= 2;  z *= -2;

Our C1 path was using 1 cm units with no reflection, so every tree and bush was
half the original's size; that is what made the maps read as barren. C1 now uses
the same 2×/Z-reflected transform as C2 and Ice Age. Area 1 is still the
authored 9,881 objects across its 8 models (`bush1b`, `bush6a`, `bush7a`,
`tree4b`, `tree5a`, `bush2c`, `bush3c`, `Bush5b` per AREA1.PRJ), now at full
scale.

- [x] Confirm the object map is the only placement source (source + webcarnivores).
- [x] Remove procedural scatter and cross-area model borrowing.
- [x] Apply the original 2×/Z-flip transform to C1 models.
- [x] Fix the world units: `HeadY = 220` units is the 1.7 m eye height, so one
      world unit is 1/128 m and a map cell is **2 m**, not 4 m. The port was
      rendering every island twice as wide as the original, spreading the same
      objects over 4× the ground. `CELL_SIZE` is now 2.0 and the model scale is
      the source's 2 × 1/128 m per raw unit (0.015625).
- [x] Terrain blend width is one cell (2 m) instead of 24 m, so the original
      ground texture detail is visible again.
- [ ] Compare C1/C2 areas against original gameplay captures for placement height
      (`ofPLACEGROUND` uses `GrRad`, we sample the cell centre) and lightmap
      shading on props (the original multiplies by the cell lightmap; we don't).
- [x] Wind indicator and compass: the originals' own `COMPAS.3DF` and
      `WIND.CAR` near models, placed and rotated as `DrawPostObjects` does,
      toggled with Caps Lock (`src/game/dials.rs`).
- [ ] The rest of the HUD: the ammo strip, health bar and optic cross are still
      code-drawn (`RenderHealthBar`, `WEPPIC` and `Render_Cross` in
      `Render3DFX.cpp`). The binocular overlay (`BINOCUL.3DF`) has no port yet,
      so only the optic rifle drops the dials today.
- [x] Replace the 4:3 menu chain with new widescreen menus in the painted
      style: a 16:9 main menu painting and a single hunt-setup planning table
      listing all 16 islands, 11 species and 6 weapons, with map, portrait and
      weapon previews. Area maps come from the original `LANDPIC` art for C1 and
      generated survey maps for C2/Ice Age. That table's backdrop carries the hunt
      setup screen today, laid out in the Carnivores 2 console's arrangement — see
      *Hunt setup screen* below.
- [x] Dress the menus with the games' own art: the five `MENUM` button plates
      (normal + glow hover) drive the main menu, all 11 species use the original
      portraits (C2 `PICS/DINO*.TGA`, C1 for Pachycephalosaurus and Triceratops),
      all 6 weapons use the C2 `WEAPON*.TGA` paintings, and every one of the 16
      islands shows the game's own preview image (`LANDPIC/AREA*.BMP` for C1,
      `PICS/AREA*.TGA` for C2 and Ice Age) instead of a generated survey map.
- [ ] The main menu's title asks the system for a serif (`FontSource::serif()` with
      `system_font_discovery`) so no font ships with the port; a machine with no serif
      draws an empty space there. A bundled face would make it the same everywhere.
- [x] Paint the remaining screens: Options is a DinoHunt field terminal using
      the original arrow buttons from `LOC_OFF.TGA`, Pause and Credits sit on the
      carved plate buttons, and the hunt-failed casualty report uses the same
      sheet. The trophy room has since become a real place — see *The trophy
      room* in `PROGRESS.md` — instead of a painted backdrop.

## Menu audio

`Interface.cpp` loads exactly one menu track — `SOUNDFX/MENUAMB.WAV` — and plays
it as the menu ambient at 240/255. C1 has no music track in its data (reviews
note the lack of music).

The menus now play a different track: **Ice Age's** `SOUNDFX/MENUAMB.WAV`, the
93-second menu theme from the third game, looped across the title screen and the
hunt setup screen by `ui::music`. The C1 ambient loop that used to play on the
title screen was removed so only one track is ever playing.

- [x] Pick the remembered theme and wire it: Ice Age's `MENUAMB.WAV`.
- [ ] Give the track a volume setting in Options; it is currently a fixed
      multiplier (`THEME_VOLUME` in `src/ui/music.rs`).
- [ ] Decide whether hunts should have music, or only ambience as they do now.
- [ ] Rebuild the remaining C1 screens from their original art (Options,
      Trophy, PAUSE).

## Hunt setup screen

The setup screen keeps the Carnivores 2 console's arrangement — a framed photo, an info panel
and three columns of choices, with the corner plates for back and hunt — but is drawn here for
16:9 in the port's own palette over the painted planning table (`ui/menu/hunt.png`), so
nothing is letterboxed (`src/ui/hunt_setup.rs`). What the console offered and the port has no
mechanic for is still to build:

- [ ] Time of day: dawn / day / night (and maybe noon, which C2 also had) as a real choice,
      wired to `Climate.hour` — needs light and sky presets per area, and the animals'
      day/night behaviour from the area data.
- [ ] Tranquilizer: a dart that puts a target to sleep for observation, and the
      scoring rule that goes with it.
- [ ] Observer mode: a free camera with the weapon disabled.
- [ ] Equipment column: camouflage, calls and whatever else the originals list,
      once those systems exist. There is no column for it yet rather than an empty one.
- [ ] Views beyond the console: a hunt map, the hunt account and an info sheet were tabs on
      the original screen; none of them has a panel in the port.

## Binoculars and calls

- [ ] The binoculars' weight line is blank for Pachycephalosaurus and Triceratops:
      the `Mass` figures come from C2's `_RES.TXT`, and those two only appear in
      the first game, whose dinosaur table has not been read yet.
- [ ] `MapMode` (the hunt map overlay) and `ObservMode`/`TrophyMode` guards are
      still missing; the originals close the binoculars and refuse calls in them.
- [ ] A call's answer is played flat; C2 positions it at the animal with
      `AddVoice3d`. The port has no spatial audio yet.
- [ ] C2 lets a hunt carry several species at once (`TargetDino`), so its call
      list is chosen in the console. Here it is whatever the island spawned.

## Player and movement

- [x] Crouch on Ctrl, held as in the first two games: `HeadY` eases 220 -> 110 units (1.72 m ->
      0.86 m) and the run is refused crouched.
- [ ] Ice Age turned the crouch into a toggle (`ToggleCrouchMode`); add a toggle key if that is
      preferred, since the port's other movement keys are held.
- [ ] Under water forces the crouched head height in all three games (`| (UNDERWATER)`); it waits
      for swimming, which the port has none of.
- [ ] Crouching changes nothing about what animals notice. Nothing in the originals ties stance
      to perception, so this is a lift and a run change only.
- [ ] The field-of-view option is the port's own; the originals' options only had `OptViewR`,
      their draw distance. Its default is the originals' projection (61.9 degrees vertical);
      deciding whether to drop the option entirely is still open.

## Weapons

The armoury is C2's six weapons plus Ice Age's revolver (`src/game/weapon.rs`).
Ice Age's other five weapons (`SHOTGUN.CAR`, `DBSGUN.CAR`, `X_BOW.CAR`,
`RIFLE.CAR`, `SNIPER.CAR`) are the same rigs as C2's with their own textures and
sounds, so they can be added the way the revolver was if the duplicates are
wanted.

- [ ] C1's own `WEAPON1-6.CAR` models (smaller, differently painted) for hunts on
      the six Carnivores islands, if the games should not share one armoury.
- [ ] Reload: every weapon CAR except the X-Bow carries a fourth "reload"
      animation and sound (e.g. `Pl3_rld` 26f@12) that the port never plays, so a
      hunt spends one magazine and the weapon has to come down.

## Sky, weather and the day cycle

The sky is now a shader-drawn dome (`assets/shaders/sky.wesl`) with a raymarched cloud slab, and
`src/game/climate.rs` runs the clock and the weather over it. What is left is what the originals
never had, so everything here has to be art-directed rather than ported.

- [x] Gradient sky, sun and moon discs, stars, and volumetric clouds between 900 m and 2,100 m,
      keyed by each island's own cloud-sheet colour.
- [x] A twenty-minute day (dawn, day, dusk, night) driving the key light, the fill light, the
      ambient light, the haze colour and the sea's glint.
- [x] Clear, overcast, rain, snow and storm presets that roll on their own and move the cloud
      cover, the draw distance, the light and the precipitation.
- [ ] The console's painted DAWN/DAY/NIGHT buttons went with `MENU2.TGA`, and they never had a
      mechanic. A real time-of-day choice is still wanted (see *Hunt setup screen*): the clock is
      `Climate.hour`, so a choice would set dawn ≈ 06:00, day ≈ 12:00, night ≈ 23:00 before
      the hunt starts.
- [ ] Storms have no lightning. A flash wants a light pulse plus a brightening of the cloud
      layer; nothing in the originals to copy, so it needs its own pass.
- [ ] C2's console has a `Clouds shadow` toggle (`Game.cpp:730`, `SwitchMode("Clouds shadow",
      Clouds)`), so the originals could darken the ground under cloud. The port has no cloud
      shadows: the cloud slab is only drawn in the sky shader, never sampled by the terrain or
      the props.
- [ ] Snow does not settle: the terrain keeps its own texture whatever the weather.
- [ ] Rain does not mark the sea surface (no rings, no roughening) and there is no wet sheen on
      the ground.

## Buildings, bridges and object placement

Ravaren's Bridge's deck was missing because every prop standing on a water cell was dropped;
`spawn_scenery` no longer filters by water, and a sweep of all sixteen areas (`rsc::build_props`
against each `.MAP`'s object map) shows every authored object placed for every model.

- [x] Objects over water are placed: bridge planks, piers, wrecks.
- [x] Hunts open on the map's own landing cells (`OMap == 254`), as `PlaceHunter` does, so the
      hunter never starts inside a building or under a bridge.
- [ ] `PlaceHunter` rolls a landing cell at random on every hunt (`timeGetTime() %
      LandingList.PCount`); the port picks one per area so a hunt is reproducible. Seed it per
      hunt if that variety is wanted.
- [ ] `ofPLACEGROUND` objects should use `GetObjectH(x, y, GrRad)` — the lowest ground within the
      object's own `GrRad` radius, plus 15 units — so a trunk on a slope is buried rather than
      floating. `GrRad` lives in the object-info table the port does not parse, so the cell
      centre's ground height is used instead.
- [ ] Faces flagged `sfTransparent` (glass, some water surfaces) are drawn opaque; only
      `sfOpacity`, the black colour-key cut-outs, is handled.
- [ ] The originals swap distant objects for pre-rendered sprites (`LoadBMPModel` /
      `RenderBMPModel`); the port always draws the 3D model.
- [ ] C2 and Ice Age store a per-object bitmap model, and `ofNOBMP` marks objects that have none.
      Nothing in the port reads it, which is only visible in how far away the swap happens.

## Performance and chunking

The whole area used to be one terrain mesh; it is now built as 64-cell (128 m) chunks, one
entity each, so the frustum drops whatever ground is out of view instead of every frame
submitting the whole heightfield (2,097,152 triangles and 1,051,000 vertices on a 1024-cell map).

- [x] `terrain::build_terrain_chunks`: 256 chunks on C2/Ice Age maps, 64 on Carnivores 1 maps,
      each with its own bounds. The mesh build also got faster (380 ms → 247 ms for AREA2).
- [ ] Chunking has no measured gain yet, because the game is not geometry-bound in either
      profile. Dev build (`opt-level 1`): 12.25 ms before, 12.22 ms after (Ravaren's Bridge,
      1280×720, vsync off), and that frame is CPU-bound — 12.31 ms at 640×360, 12.15 ms at
      1920×1080, 12.16 ms with the sun's shadow maps off, 11.51 ms looking down. Release build:
      5.69 ms (176 fps) at 1280×720, 8.51 ms (117 fps) at 1920×1080, 4.01 ms looking down, so
      there the frame is fill-bound and the terrain's vertex count is not it either.
- [ ] A release profile of the hunt is still owed: the dev build's fixed ~11 ms says per-frame
      ECS work (visibility checks and transform propagation over 25,000–55,000 scenery entities,
      plus the hunt's systems) is worth measuring properly with a profiler.
- [ ] Merge scenery per (chunk, model) into one mesh instead of one entity per plant. The
      instances already share geometry and batch into one draw call per model, but the entity
      count is what costs CPU: 55,000 entities on Ravaren's Bridge, 104,000 on C2 area 1.
- [ ] Chunk-level LOD: chunks are the groundwork for dropping vertex density with distance,
      which is where a 1024-cell heightfield actually gets cheap.
- [ ] Scenery is placed to 1200 m whatever the weather's draw distance is; a storm closes the
      view to 345 m and the plants are still submitted.
- [ ] The sky's cloud march costs ~0.7 ms at 720p (12.22 → 11.51 ms looking down). Fine now,
      but it is the one thing that scales with resolution, so it is the first candidate if a
      frame budget ever gets tight.
