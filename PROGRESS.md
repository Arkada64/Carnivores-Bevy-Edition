# Progress

A running record of the port, newest first. `README.md` says what the project is and where it
stands; this file says what changed and when. `TODO.md` holds the backlog.

## 30 November 2026

**Carnivores attack the way the console's do.** A predator that notices the hunter no longer
runs straight down the bearing to him. `CheckAfraid` sets `State = 2`, and every `Animate...` in
the console does something with that beat: the Tyrannosaurus rears into `Tx_see` and screams, a
raptor jumps on the spot, and only then does either charge. The port now holds the animal for
0.7 s when a charge begins, turns it to face the hunter, and shows the model's own `jmp` clip or
its see and scream clips while it does.

The charge itself is the console's. The body is steered by its own heading and only runs once it
is pointed in — `curspeed *= 2 - 2 * drspd / pi` past a right angle, and its walk phase until the
bearing is within a radian — so an animal that comes round a corner arcs in instead of sliding at
the hunter sideways. Long approaches weave (`tgalpha += sin(RealTime / 824) / 2`), which is what
walks a charging predator round to the hunter's side; a turn of more than 120° taken at a run
sets `Slide`, and the animal skids on past him while it comes round. Within 3.5 to 5.4 m and
already aimed, a small predator launches itself: `RAP_JUMP` for 0.45 s, off the ground and along
the heading it left it with.

Contact is final now, as in the originals: every `Animate...` calls `AddDeadBody` at touching
distance, which sets `MyHealth = 0` and has the animal start eating. The port ends the hunt on
the bite — the reach is the species' jaws, 1.4 m plus its model scale — instead of draining a
health bar over several blows. A predator that is close but off its line pivots where it stands
rather than orbiting the hunter.

Verified against a scripted Allosaurus placed 13 m behind: it stood through the spotted beat
while turning 1.4 rad to face the hunter, walked while it was still coming round, ran at 7.5 m/s
once pointed, weaved in, lunged from 5.0 m to 2.2 m, pivoted and bit — the session's health went
to zero and the hunt went to its failed report. Screenshots caught the animal in the air
mid-lunge and on top of the camera at the bite.

## 30 November 2026

**The hunt has Carnivores 2's area map.** `Tab` raises `MENU/MAPFRAME.TGA` centred over the
hunt — the console's plate, with its 256 x 256 window at (11, 23) — a picture of the area under
it, and a green ring on the hunter's place. The console never blitted a painted map:
`GenerateMapImage` fills that window one texel per four cells, taking each cell's own ground
texture, and `DrawHMap` draws a circle of radius 17 with a red 2 x 2 dot on the hunter's cell
over four. The port builds the same picture when the area loads, in `game::minimap`, from the
`AreaMap` it already has: `tex1` per cell, read at the texel the console's 32 x 32 mip would
have given, the sea tinted where `is_water` holds. The map is therefore the terrain's own
colouring, with no art per island — a 512-cell Carnivores area takes one sample per two cells so
the picture still covers the window, and an area with no texture table falls back to height
colour, which is the case a generated map will be.

`ToggleMapMode`'s guards came with it: Tab does nothing with the weapon up, with the binoculars
up or with the hunter down, and raising either the weapon or the glasses puts the map away, as
`MapMode = FALSE` did in both console paths. `RadarMode`'s dots are not drawn, since the port has
no radar accessory yet.

Verified with two hunts: Carnivores 1's area 1 (512 cells) and Carnivores 2's area 5 (1024),
each showing its island — coastline, ground and inland water — inside the frame, with the ring
moving over the map as the hunter walked; Tab raised and lowered it.

## 30 November 2026

**The trophy room is the lodge itself.** The painted backdrop and its empty ledger are gone: the
menu's TROPHY plate now opens Carnivores 2's own `AREAS/TROPHY.MAP` and `TROPHY.RSC` — the stone
hall, its doorway and its floor — and the hunter stands inside it with the game's ordinary camera,
looking and walking with the hunt's own controls. The map's landing cells are the mounting points
`PlaceTrophy` uses, a band of six down each wall; the port reads all 24 from the object map the
way a hunt reads its spawn, sorts them around the hall so the records run in order, and stands
each one there at the scale it was hunted at, facing the middle of the room.

The records are kept now. `AddShipTask`'s trophy owns the species, the animal's scale, the weapon,
the score, the range and the local date and hour; the port's `TrophyRoom` adds what its hunt knows
on top — a head hit, the tranquilizer, the accessories, the transport — and writes them to
`saves/trophy01.sav`, which is C2's `trophy0%d.sav` in a different directory. The file is written
whenever a kill is filed, when the room is left and when a trophy comes off the wall, and it is
read at launch, so the lodge fills up across sessions.

Inside, looking at an animal brings up `MENU/TROPHY.TGA` in the bottom-right corner — the
console's own `TrophyPic`, with its painted `PRESS R TO REMOVE` — carrying the same five lines the
hunt's plate prints: name, weight and danger, weapon and range of kill, score beside the hunt's
base and multiplier, and the date and hour. `R` takes the trophy under the reticle off the wall
and rehangs the room, which is `RemoveCurrentTrophy`'s shifting of the character list; Escape
walks back out to the menu.

Verified from a scripted visit with three records on the books: the map reported 24 mounting
points, the three animals stood along the wall with their own records on the plate, `R` removed
the one under the reticle (three records became two, and the save file was rewritten with the two
that were left), and the next launch read both back.

## 30 November 2026

**The main menu is a title and five plates.** The explanation that filled the column before — the
DinoHunt kicker, the `ULTIMATE` line, the fan-reimplementation paragraph and the area-and-build
footer — is gone, and the port's own name stands over the buttons in the originals' lettering:
`OPEN` tracked out small above `CARNIVORES`, both set in a warm bone serif over a hard dark
shadow, which is how the Carnivores plates carve their headings. The wordmark is 44 pixels of bold
serif with the shadow cut two-and-a-half pixels right and three-and-a-half down, the qualifier 15
pixels of tan with the tracking the originals gave their caps.

The face comes from the machine's own fonts: `system_font_discovery` on the Bevy feature list and
`FontSource::serif()`, so no font file ships with the port and the exact serif follows the
platform. A machine with no serif at all would draw no title (`bevy_text` logs an error and leaves
the space empty), which is noted in the backlog. The `MenuBackdrop` resource went with the footer
that read it.

## 30 November 2026

**The console's trophy plate stands over a kill again.** `AddShipTask` sets `TrophyTime = 20 *
1000` and files the record, and `Hunt2.cpp` draws `MENU/TROPHY_G.TGA` while it lasts — 210 by 106,
centred on `VideoCX`, its foot twelve rows off the bottom of the screen — with `DrawTrophyText`
writing the kill over it in grey labels and cyan values. The port raises the same plate on a
hunted kill and takes it down after the same twenty seconds; a second kill replaces the card
rather than stacking a second one, as setting `TrophyBody` and `TrophyTime` again did. A
tranquilized animal is recorded too, which the console skipped (`if (!Tranq)` guards the whole
record): the port pays points for the drug, so the plate says what it paid.

The card is not the console's five fixed lines. A record is a list of rows, each a set of label-
and-value cells with its own ink, and the stone frame is drawn nine-sliced so the plate grows
downwards to hold whatever it is given. That is what lets it print what the console never did: the
score beside the base value and the hunt's multiplier, a head hit's double, the tranquilizer's
+25%, camouflage's -15% and cover scent's -20%, the double ammo load, and whether the transport
was called for the body. The date and hour come from the system clock as UTC rather than
`GetLocalTime`'s local time, since the port carries no timezone data.

Verified from a scripted hunt: the plate rose with all eight rows inside its painted frame (the
first attempt drew them on the frame itself — the padding was on the node the image was drawn in,
so the two became a background layer and a padded content layer), was still up nineteen seconds
after the kill and gone at twenty-one, and a tranquilizer kill replaced it with the drug's and the
cover scent's rows, the plate growing to fit them.

## 30 November 2026

**The transport comes out to collect a kill.** A hunted animal that drops to a bullet now stays
where it fell until `Ship2a` arrives: the hull is called at the shot (`AddShipTask`), starts ninety
metres off on whichever side of the hunter is inside the map (`InitShip`), crosses at the console's
`speed 24` — 5.86 m/s, some seventeen seconds — hovers, spools its winch animation out, reels it
back with the body on the hook, and carries it home before removing it, which is
`RemoveCharacter(Ship.cindex)`. A tranquilized body is never called for, as the console's `!Tranq`
test has it. The hull, its single 21-frame winch clip and its six cues are the original CAR's:
`Jet3` looping under way, `Transporter4` on the winch, `Jetengineson3-3` leaving, and the three
`Shipvoice` lines for the acknowledgement and the two ends of the lift — which meant teaching the
CAR reader the sound blocks `LoadCharacterInfo` reads after the animations.

Verified from a scripted hunt: the ship spawned 90 m out and closed to the carcass, the body rose
from 6.69 m to 10.3 m through the winch, then rode home 6.5 m under the hull, and the animal entity
was gone when the hull reached its standoff; screenshots caught the platform hanging over the body
and the Stegosaurus winched up under it, clear of the ground-circle.

**A dinosaur no longer walks on the spot.** The animation picked its clip from the activity alone,
so an animal whose herd had stopped kept the walk cycle while its feet stayed put. Two things made
that common: `behave` kept an animal on `Wander` until it was 1.2 m from its slot, but its walk
stopped covering ground at 2.2 m — a one-metre dead zone the animal stood in, walking — and a step
that ran into the water left it in the same pose with nowhere to go. `Animal` now carries `gait`,
the ground actually covered each frame, and `animation_for` shows a calm clip whenever a walker's
gait is under 0.12 m/s; `Idle` can no longer fall back to a walk clip at all, and a model with no
idle animation of its own holds its first calm stance rather than a stride. The `Wander` threshold
is now the same 2.2 m the walk covers, so the state cannot call a stationary animal a walker in the
first place. Measured over a 37-second hunt: 3,678 of 39,600 animal-frames were showing a walk clip
at under 0.1 m/s before the change, and 0 after it.

## 30 November 2026

**The hunt setup is the Carnivores 2 console now.** The old screen was three flat columns and a
dossier; `MENU2.TGA` is a place that labels everything about a hunt, so the port takes its
arrangement: three plates across the top — VIEW, ACCOUNT, INFO — the hunting-time switch, the
Tranquilizer and Observer Mode switches, and four columns (Locations, Dinosaurs, Weapons,
Equipment) over the Back and Hunt plates. It is laid out for 16:9 on the port's own painted
planning table, and every column scrolls under the wheel, so all sixteen islands, the whole roster
and the equipment fit without the console's four visible rows. Each column gets a scroll bar pinned
to the frame (`IgnoreScroll`), and the pointer decides which one a wheel notch moves.

The equipment is the originals' own: Camouflage, Cover scent and Double Ammo Load, described in the
`MENU/TXT` sheets' words, with the console's icon for each (`EQUIP1`, `EQUIP3`, `EQUIP4` — the radar
icon is left out until the port has an area map to go with it). The switches are wired into the hunt
rather than painted on: a double load doubles the clip, camouflage divides the animals' sight range
by the same 15% the console charges (cover scent takes 20% off the nose), the tranquilizer adds 25%
and drops the animal where it stands instead of carting it off, Observer Mode issues no weapon and
scores nothing, and the time switch opens the hunt's clock at 5:54, 9:30 or 21:30. The ACCOUNT plate
folds the lot into one multiplier on every point the hunt pays (`Game.cpp`'s `score *= 1.25f` for the
tranquilizer, `*= 0.85f` camouflage, `*= 0.80f` scent, `*= 0.70f` radar), so a tranquilizer plus
camouflage reads x1.06 before the hunt starts.

Verified from screenshots: the screen at 1280x720 with Night, tranquilizer, camouflage and double
ammo chosen, the columns scrolled to the bottom of the island list, then a Night hunt reporting
`hour 21.53 ammo 12 factor 1.062` from `world::setup`.

**Abandoning a hunt no longer takes the game down.** Leaving a hunt for the main menu panicked with
`Resource does not exist` on a compute-task-pool thread. `world::teardown` removed the `Herds`
resource, and the menu it hands back to needs it twice over: `menu_scene::setup` takes
`ResMut<Herds>` to give its own animal a herd, and `animals::behave` / `animals::roam_herds` take
it while the menu's dinosaur walks around. Removal and the menu's `OnEnter` both run inside the
same state transition, so the menu came up without it and the next frame's systems failed
validation. Teardown now empties the resource (`Herds::default()`) instead of removing it. The
panic was reproduced from `PROBE_ABANDON` before the change and is gone after it, with both runs
scripted through the same teardown path.

**Water sits at its own body's level, not the map's.** Carnivores 1 stores a lake's surface in the
height map, so one island holds water at the sea's height and, say, sixty metres up a hill. The
surface mesh gave every water cell its own height but every dry cell the *median* of all the map's
water levels, so the triangles that crossed a shoreline sloped from the lake down toward the sea
and the surface stood up over the bank — the sheet climbing out of the pond.
`water::Sea::bake` now labels each connected body of water, gives it one level (the middle of its
own cells, so a stream or a stray cell cannot tilt it), spreads that level to the nearest dry cell,
and the mesh lifts every vertex to the level of the body nearest it. The surface is flat by
construction, the open sea past the map edge keeps the edge cell's level, and a hill lake no longer
pulls the coast up with it. The foam line was also tied to the first 1.5 m of the shore-distance
field: a pond is shallow in every cell, so it had been drawing as white water throughout.

**Clouds are volumes rather than a stack of sheets.** The raymarched layer sampled its noise with
the slab's own height as the vertical coordinate — 1.6 noise units across the whole 1,200 m slab
against one unit per 2,400 m horizontally — which made the field a pile of horizontal layers and
drew the sky as long smears. The noise is now sampled in world space at one scale on every axis
with the vertical stretched 2.2 times, so the puffs are wider than they are tall instead of flat,
and the wind's drift is expressed in metres (about 300 m in half a minute at force ten) instead of
being added to a coordinate it had no relation to.

**The wind vane was drawn inside out.** Both dials were rendered with front-face culling on the
assumption that every near model has the winding the weapon models do; the vane's does not, so only
its back faces survived and the vane read as a flat blue smudge. The dials now draw both faces, and
the vane takes its size from the larger of its two horizontal extents rather than from its width
alone, which is what a fore-and-aft model needs to sit beside the compass at the same scale.

**The revolver was checked, not changed.** Ice Age's `PISTOL.CAR` is its revolver art (the port uses
that file, and it differs from Carnivores 2's), its three clips load, and `ui/weapon/6.png` is the
Ice Age painting, so the weapon shows its own picture in the hunt setup and its own model in hand.

**Crouching, and why the guns sat farther away.** The port had no crouch. Carnivores and
Carnivores 2 hold `fkCrouch` and set `kfDown`, which eases `HeadY` from 220 to 110 world units —
1.72 m down to 0.86 m — at `(60 + distance*5)` units a second, about a fifth of a second each
way; Ice Age made the same thing a toggle (`ToggleCrouchMode`, `CrouchMode`). `player::movement`
now runs the held version on Ctrl and refuses the run while crouched, as
`if (RunMode && HeadY == 220 && Weapon.state == 0)` does. Head height is a live value, so the
bob, the ground snap and the shot origin all follow it, and the weapon drops with the view
because it hangs off the camera.

The guns were sitting farther from the eye than the originals put them, and the cause is the
projection rather than the models. All three games draw the near model at `(0, wpshy, wpshz)`,
and `wpshy`/`wpshz` are zero in C1, C2 and Ice Age — only a debug key moves them — so the weapon
ships at the camera origin and the field of view alone frames it. `CameraW = VideoCX * 1.25` is a
horizontal half-tangent of 1/1.25, so their horizontal field is 2*atan(0.8) = 77.3 degrees; with
`CameraH = CameraW` on a 4:3 frame their vertical field is 2*atan(0.6) = 61.9 degrees. Bevy's
perspective `fov` is the vertical angle, and the port had been given 77 degrees as its default —
the originals' *horizontal* figure used vertically. At 16:9 that framed 109 degrees across
against the originals' 93.8, and every model came out smaller: the shotgun spans 0.755 of the
pixels at 77 degrees that it does at 61.9. `Settings::fov` now defaults to 61.93 and the slider
reaches down to 55 degrees.

**Hunt setup is a screen of the port's own again.** The 4:3 `MENU2.TGA` console is gone. The
screen is now built for 16:9 in the port's leather-and-brass palette, laid over its painted
planning table (`ui/menu/hunt.png`): a header with the DinoHunt stamp, the framed photo of
whatever the focused column is pointing at, a dossier sheet beside it with the name, data line
and description and a pinned "hunt brief" listing location, target and weapon, the three choice
columns underneath as bordered panels whose edge lights in brass while it is the focused one,
and the carved BACK/HUNT plates with the running summary between them. The arrangement is the
Carnivores 2 console's — photo, info panel, three columns, corner plates, click sound — but
drawn for a wide window instead of letterboxed, with selections lit directly: chosen rows take
a brass wash, hovered ones a pale one, and the photo frame shaped to whatever it holds so
nothing is letterboxed inside it. Dinosaur data lines now carry the games' weights (0.30 T for
a Ceratosaurus).

**Terrain chunks, and what the frame actually costs.** The ground of an area used to be one
mesh: on a 1024-cell map that is 2,097,152 triangles and 1,051,000 vertices handed to the
renderer every frame, all of it drawn even when it is behind the hunter, because a single mesh
has a single set of bounds. `terrain::build_terrain_chunks` now cuts it into 64-cell squares —
256 chunks on a Carnivores 2 or Ice Age map, 64 on a Carnivores 1 map — each its own entity with
its own bounds, so the frustum drops whatever is out of view. The build got faster too: AREA2's
mesh takes 247 ms instead of 380 ms, because each chunk builds a small vertex table instead of
one million-entry table.

Measured before and after on Ravaren's Bridge at 1280×720 with vsync off: 12.25 ms against
12.22 ms in a dev build. That is not the chunking failing, it is the frame: the dev build costs
the same at 640×360 (12.31 ms) as at 1920×1080 (12.15 ms), the same with the sun's shadow maps
off (12.16 ms), and only 0.7 ms less looking straight down with almost no sky in frame. It is
CPU-bound, so the release build is the one that matters: 5.69 ms (176 fps) at 1280×720, 8.51 ms
(117 fps) at 1920×1080, 4.01 ms looking down, 4.43 ms on a Carnivores 1 island. There the frame
is fill-bound — the sky's cloud march alone is ~1.7 ms at 720p — and no terrain-vertex term
shows up either. The chunks stay because they are what makes chunk-level LOD possible, and
because the culling removes ground that a single mesh forces the GPU to keep, but the honest
note is that the number did not move.

**Ravaren's Bridge, and every other building.** The bridge on Ice Age's Ravaren's Bridge was
missing its deck: two trestle towers stood over the ravine with a span floating between them.
The cause was a rule the port had invented — `spawn_scenery` skipped any prop whose map cell was
water, on the reasoning that "the originals never put a plant or a rock in the sea". Nothing in
the originals does that: `_RenderObject` draws whatever `OMap[y][x]` holds, and objects over
water are placed on purpose — a bridge deck is a run of plank cells across a river, and C2's
piers and wrecks stand in the sea. The filter is gone, and the deck is back.

Two neighbouring details were checked against the released source while there. Hunts now start
on the area's own landing cells: `CreateTMap` collects the cells flagged 254 in the object map
into `LandingList`, and `PlaceHunter` drops the hunter on one of them (`timeGetTime() %
LandingList.PCount`). Those cells are the ones the authors left clear, so a hunt can no longer
open inside a building or under the bridge it was spawned beneath. And `build_props`' height
rule is right as it stood: the .MAP's object height map (`HMapO`) is authored only for
`ofPLACEUSER` objects — checked against AREA2.MAP, where it is zero for every tree and grass
cell and set for the bridge's planks — and objects with `ofPLACEGROUND` take their height from
the ground.

A sweep of all sixteen areas confirms the fix is general: for every model, the port now places
exactly as many instances as its object map has cells (0 Dinosaur Walls, temples, huts or
planks missing anywhere). Checked by rendering Ravaren's Bridge whole across the ravine, C1's
Ancient Temple, and C2's Fort Ciskin wall and huts; model textures were also dumped and checked
against the originals' art (the wall's rock noise and the Dinosaur Wall's vine cut-out are the
original textures, not a decoding error).

**Sky, weather and a day cycle.** The originals have one fixed sky per island: `RenderSkyPlane`
lays a gradient behind the world, `RenderSun` hangs a sun model on it, and the area's 256²
cloud sheet is the only cloud there is. The port had that sheet projected onto a cubemap. It is
now drawn by a shader (`assets/shaders/sky.wesl`, `src/game/sky.rs`): a 4 km dome around the
camera carries the gradient from zenith to horizon, the sun's disc with its bloom, the moon, and
stars that only come out as the light goes. The clouds are a slab marched between 900 m and
2,100 m — twenty-six steps of four-octave value noise, plus a four-step march towards the sun
for lit tops, dark bases and silver linings; the noise threshold moves with the weather, from
sparse lobes under a clear sky to a filled one in a storm. The menu keeps its cubemap, since it
is not a hunt.

`src/game/climate.rs` puts a clock under it: a hunt opens at 09:30 and a full day takes twenty
real minutes. Night, dawn, day, dusk and night are keyframed zenith/horizon/sun colours, and the
island's own colour from `Atmosphere::from_sky` pulls the horizon a quarter of the way towards it
and the zenith a tenth, so each area still reads as its original art. Five weather presets —
clear, overcast, rain, snow and storm — start rolling every 140 to 340 seconds and ease in over
about seven; each moves the cloud cover and density, the draw distance (1,150 m down to 345 m in
a storm), the strength of the sun and how hard it rains or snows. The key light now follows the
sun's elevation, keeps a warm twilight glow until the sun is 0.28 below the horizon, and becomes
cold moonlight after that; the fill light and the ambient light follow it, and so does the haze
colour on the camera.

Precipitation is `assets/shaders/weather.wesl`: a quad held inside the near plane, sized to the
lens each frame so it survives the optic and binocular zoom, drawing three layers of rain
streaks slanted by the wind the dials show, or snowflakes that sway as they fall. It is drawn
with a 4,000 depth bias so the weather stays in front of everything, and hidden when the sky is
dry. The sea's glint moved with the sun too: `WaterParams` now carries the light direction and
strength from the climate, so the highlight crosses the water through the day instead of sitting
where the old fixed key light put it.

Checked by rendering the same island at dawn, morning, noon, dusk and night, and at noon under
rain, storm and snow.

**Binoculars and dinosaur calls.** Both are C2's, ported from the released source.
`ToggleBinocular` hangs `BINOCUL.3DF` in front of the eye as a near model: its
black surround and interior are `sfOpacity`/`sfTransparent` faces, keyed out so
the zoomed world shows through the window with only the metal frame and the
green reticle left. `BinocularPower` starts at 2.5 and is held between 1.5 and
3.0 by the numeric keypad's `+` and `-` (`power * TimeDt / 4000` a frame); the
whole projection is divided by it (`CameraW *= BinocularPower`), the weapon has
to be down to open them and `HideWeapon` closes them when it comes up, and the
wind indicator and compass are skipped while they are out. `ScanLifeForms` is
ported with them: the nearest animal inside a 0.15 cone of the view axis with
the ground not in the way is read out beside the reticle — its name, its weight
from the games' `Mass` tables (now in `content::Species`) and its range.

The call device is `MakeCall`/`ChangeCall`: `V` shows the selected call's icon
for `ChCallTime` (2.048 s) and cycles on each press while it is up, `C` sounds
it — one of the species' three `CALL%d_A/B/C.WAV` samples at full volume, then
`CallLockTime` holds it for three seconds. A predator's call scatters the
harmless wildlife for ten to fifteen seconds; a call of an animal's own species
turns the calm ones within `ctViewR * 400` towards the hunter, and one of them
answers two to four seconds later. Icons and samples are C2's own, numbered by
its dinosaur table, so the two species only Carnivores carries have no call.

**The sniper rifle does not zoom.** Both games' source is explicit: the optic is
`if (OPTICMODE) { CameraW *= 3.0f; CameraH *= 3.0f; }` — a fixed three-power
magnification with no key and no power variable anywhere in either `Hunt2.cpp`.
The only zoom in C2 or Ice Age is the binoculars' `BinocularPower`. The port's
scope already reproduces the fixed factor with `OPTIC_HALF_WIDTH_TANGENT`, so
it is unchanged.

**Ice Age's revolver is in the armoury.** The hunt console offers a seventh
weapon beside Carnivores 2's handguns: Carnivores: Ice Age's own `PISTOL.CAR`,
its handgun repainted for the ice hunter in blue steel with a fur-trimmed glove.
Ice Age reuses C2's pistol rig exactly — 460 vertices, the same four animations
(`Pl2_get` 9f@20, `Pl2_fire` 6f@20, `Pl2_put` 7f@20) — so the timings are the
same, but the model, the texture and the painting behind the console's photo
panel are Ice Age's. Its three sounds are byte-for-byte the samples C2 ships, so
they play from the existing audio, and its ammo icon (`BULLET1.TGA`) is the same
image. The loadout is Ice Age's: eight rounds, pistol-grade damage, and a report
that scatters plant eaters and calls carnivores in.

**Wind indicator and compass are the originals' own models.** The code-drawn
`"SE 137"` readouts are gone. Both dials are now the real `COMPAS.3DF` ring and
`WIND.CAR` vane, drawn the way `DrawPostObjects` in the released Carnivores 2
source draws them: as near models 96 model units in front of the eye, unlit at
192/256, culled and depth-biased over the world, anchored at `WinW / 5` and
`WinW - WinW / 5` with the caller's `x0, y0` offsets. They lie flat below the
eye, so they read as shallow ellipses; the compass turns with `CameraAlpha`,
putting the heading at the top of the ring, and the vane turns with
`CameraAlpha - Wind.alpha`. `CreateMorphedModel(..., (int)(Wind.speed * 50))` is
one pose per unit of wind speed, which is how the original shows the wind's
force: the stronger the wind, the further the arrow is extended. Both drop in
optic mode and with Caps Lock on. `AnimateProcesses`' wind is ported with them —
a small random walk on the heading, and speed held between 4 and 18 (the scent
model already scaled smells by `speed / 10`, so this is now the original's own
range). The dials are set a little lower and a little smaller than the exact 4:3
figures: the port's eye is wider than the originals' fixed projection, and those
adjustments keep their shallow shape, their footprint and their corner without
clipping.

**Animal models were see-through in places.** Models that carry `sfOpacity` faces — the
cutouts the originals punch with a colour key — had *every* black texel keyed out of the
whole texture. Black is a real colour on those models, so parts of the solid surface were
discarded: 4.5 % of the T-Rex's surface (133 faces) and 6.1 % of the Spinosaurus's were being
masked away, which read as small holes in the body. The keyed texture is now used only by the
`sfOpacity` faces, which get their own mesh and material, while the solid surface keeps its
black pixels. The vertex animation drives both meshes from one pose, so nothing drifts.

**Hunt setup rebuilt as the Carnivores 2 hunt console.** The setup screen is now C2's own
hunt screen — `MENU2.TGA` — shown at its painted 4:3 proportions and letterboxed on a wide
window. The port's content is laid over the painted panels: the four list columns (locations,
dinosaurs, weapons, equipment) hold one selectable row per entry; the photo panel shows the
picture of the column last picked; the info panel carries that selection's name, data line and
description; the blank strip on the middle row shows the running hunt summary; and the painted
`« BACK` / `HUNT »` plates in the corners are the clickable actions. The C2 screen's
dawn/day/night, tranquilizer and observer mode are painted but not wired — the port has no
mechanics for them yet — and the equipment column is empty for the same reason.

**Menu theme.** Ice Age's menu track (`SOUNDFX/MENUAMB.WAV`, 93 s) now loops over the title
screen and hunt setup from `ui::music`, and stops when a hunt starts. The title screen had been
looping the first game's 5.6-second `MENUAMB.WAV` ambience since the menus were built; that
spawn was removed so only one track plays.

**The menu dinosaur runs the game's animal AI.** The scripted patrol-and-playback animation
behind the title screen is gone. The dinosaur is now an ordinary `Animal` in a `Herd`, driven
by the same `roam_herds`, `behave` and `animate_dinos` systems as hunt wildlife: it picks a
wandering target inside its herd's territory, walks there with its walk cycle, and stops to
graze or look around. A `MenuAnimal` marker makes the perception step skip the camera, since
the menu's "player" is the camera and would otherwise spook it. Standing animals in every game
now rotate through their resting clips (idle, look, sniff, feed) every seven seconds instead of
holding one pose. The follow camera tracks the animal's transform, and the ground it patrols is
kept clear of scenery so trunks do not end up in the lens.

**Documentation.** This file, and a README that states the project's goals and current state.

## Earlier milestones

- **World scale and scenery.** Confirmed from the released Action Forms code that every plant
  is one object-map cell and models load with the original 2× / Z-reflected transform; fixed
  the world unit to 1/128 m and the map cell to 2 m, and terrain blending to one cell. Areas
  went from barren and oversized to the authored placement. Details in `TODO.md`.
- **Animal senses.** Ported the originals' `CheckAfraid` perception test (sight, smell,
  hearing, wind direction and speed) over the `DinoInfo` coefficients already in
  `content::senses`, and gave the hunt session the originals' wind speed.
- **Water, atmosphere, ambience.** Water level comes from each map's `HMap2`; C1 gets its
  real water height and C2/Ice Age sit at zero. Fog and sky follow the area data, and each
  area's ambience file (`AmbMap`, 256² for C1 and 512² for C2/Ice Age) is parsed into its
  source loop plus scatter one-shots.
- **Weapons and HUD.** Raise / fire / lower with the original first-person CAR view models,
  ammunition strip, health bar, footsteps and the crossbow's near-plane offset and scale
  fixes.
- **Menus from the games' art.** Main menu on the five `MENUM` plates with their glow states,
  a live 3D backdrop of a real island, all 11 species on their original portraits, all 6
  weapons on the C2 paintings, all 16 islands on their own preview images, plus options,
  credits, pause, the trophy room screen and the failed-hunt report.
- **Data tooling.** `src/bin/isextract.rs` unpacks the games' archives and
  `src/bin/import_assets.rs` converts their art into `assets/`.
