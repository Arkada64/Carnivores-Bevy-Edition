# Progress

A running record of the port, newest first. `README.md` says what the project is and where it
stands; this file says what changed and when. `TODO.md` holds the backlog.

## 2 December 2026

**Clip changes cross-fade.** `animate_dinos` swapped `animation` and reset `phase` in a single
frame, so every change of gait was a cut — and the phones' clips start on very different poses, so
their walk became their run in one frame and the animal jerked. A standing animal that broke into a
walk, a charge, a kill to feed on, a death, or the mobile models' seven-second calm-clip rotation all
snapped the same way.

`DinoVisual` now carries the outgoing clip, its own running clock and a `blend` (`previous`,
`previous_phase`, `blend`). On a change the old clip keeps playing and the new one starts at its first
frame; the two poses are mixed over `CROSSFADE` 0.28 s with a smoothstep (`blend_poses`), so the
animal eases out of the pose it was in. `pose` is sampled twice only while a fade is running.

`a_crossfade_mixes_the_two_poses` checks the mix; logged from a live menu (Titanis) and a hunt: the
fade ran over 9 frames with `blend` climbing 0.32 → 0.68 → 0.84 → 0.99, and the hunt made 13 clip
changes that used it. `menu`, `hunt`, `fire`, `setup` pass, 39 tests, `cargo check` clean. The fade
itself is motion, so I have not seen it on screen — the numbers are per-frame `blend` values.

**Daylight takes the powder's light away.** A gun fired at noon does not paint the ground: the sun
overpowers the burning gases many times over, which is why only film and games show it lighting the
scene. The port's flash light was a fixed 1.2 M lumens whatever the hour, so it lit the grass at
09:30.

`Climate::daylight()` (the sun's elevation times the weather's sun strength, 0 in the dark, 1 with a
clear noon) now scales it: `flash::powder_light` returns `MUZZLE_LIGHT × (1 − daylight)²`, so the
light is gone by mid-morning, comes back as the sun drops, and is full at night — squaring so the
last of it returns only as the sun sets. Both the hunter's blast and the poacher's take it; the flare
*art* is unchanged, since the propellant flame itself is bright by day. `sunlight_takes_the_powder_light_away`
checks noon against night; logged from the `fire` hunt (09:30, clear): daylight 1.00, light peak 0.
The `fire` still shows the revolver's spark with no wash on the grass or sky.

**The menu camera stops chasing the animal's back.** It used to stand at a fixed spot relative to
`animal.heading` and ease both its position and its turn into place, so any change of heading swung
the eye around an arc of up to twenty metres while the rotation lagged behind it — the shot lost the
dinosaur for a moment on every sharp turn or reversal, and the first second of the menu had it
sliding in from wherever a hunt last left the eye.

Now the camera holds the bearing it already has and only keeps its distance (`follow`), so a turn
in place cannot move it at all: the eye only moves when the animal translates. The first frame is
placed outright instead of eased, opening over the dino's shoulder at `heading + 2.2` — the
three-quarter shot the backdrop has always used — and the camera then looks at the animal's chest
from wherever it is, every frame, with no easing on the turn. The lateral aim offset that keeps the
animal right of the menu panel is unchanged.

Checked in the `menu` stills: with `CARNY_MENU_SPECIES=25` and `=10` the Titanis and the T-Rex are
both in shot on the first frame, off the camera axis by the framing offset alone (17° at 13.5 m) for
the whole run. `menu`, `hunt` and `setup` pass, 37 tests, `cargo check` clean. Turning in place
cannot move the eye by design; I did not watch a live reversal, only the stills.

**A phone dinosaur stands still on its own feet.** The menu's animal is a real `Animal` running the
hunt's behaviour, and its clips are chosen by name — `idle`, `walk`, `die`. None of the phone
characters has names: their `.cat` tables list `<species>_animation_0` … `_11`, so every lookup
missed. `calm_clip`, the fallback for a standing animal, then took the first clip whose name held
no gait word — which, with no words at all, is clip 0, and clip 0 in those tables is the walk. That
is the leftover: a dino parked in the middle of a stride at the menu, trotting on the spot.

`Model::calm_clip` now measures the clips instead: `clip_travel` is the mean distance a clip's
vertices move, and the calmest one wins (Titanis: clip 0 travels 427 units, the calm ones 17 and 6;
Indricothere 825 against 38 and 21). `calm_clips` gathers every clip within three times the calmest
so `resting_clip` keeps its seven-second turn through still poses instead of freezing on one, and
the gait fallback still holds clip 0 for a walker, since that is the walk in these tables. Named
models take the same path as before. `a_model_without_clip_names_holds_its_calmest_clip` and
`a_named_clip_is_not_mistaken_for_a_phone_one` pin the rule. Logged from a running menu with
Titanis pinned: the animal held clip 2 (travel 17) rather than clip 0 (427).

The stills could not confirm the pose by eye: in them the animal sat behind a ridge or off the
framed ground, so the numbers above are the evidence. `CARNY_MENU_SPECIES=<index>` pins the menu's
dinosaur so one can be looked at at all.

**The mobile-only quarry is held to its own climate.** Ice Age's ten and its phone-only five were
already refused off Ice Age ground, and the console dims them with "not on this island"; the nine
Dinosaur Hunter animals had no such rule at all, so Amargasaurus and the rest could be hunted through
a blizzard next to the mammoths and read as unlocked rows on McRath Island. `Area::allows_quarry` now
holds every mobile-only animal to the climate it was authored in — `Carnivores: Ice Age` species on
Ice Age islands only, `Carnivores: Dinosaur Hunter` species off them — while the PC species stay
selectable anywhere, as before. `the_mobile_only_quarry_stays_in_its_own_climate` pins the rule.

Looking at the locked rows needed a way to point the `setup` scenario at a species the island
refuses: it now takes its row from `CARNY_TARGET` rather than from the selection, which the console
has already clamped to an allowed animal by then. Stills: on Turan Choks (area 0) Brontotherium
through Megaloceros are dim with "not on this island"; on McRath Island (area 12) Amargasaurus
through Iguanodon are; the Ice Age rows there stay lit.

**The muzzle blast blooms, turns and throws light.** Four frames of one unchanging sprite read as a
sticker that was switched on, which is what the flare looked like: its only motion was a scale
envelope that started at its widest and shrank, so the shot began at full size and then held. Now
`blast_shape` opens the burst over its first fifth and collapses it (`0.8 → 1.25 → 0`), the core and
the wide sheet turn opposite ways across those frames (2.2–3.6 rad against −0.7 of it), and each
blast gets its own copy of the flare art so its alpha burns out (`(1 − age)^0.7`) instead of being
cut off at full brightness. The poacher's blast burns the same way at twenty metres.

The part that sells it is the light: a `PointLight` at the bore (`flash::MuzzleLight`, 1.2 M lumens
for the hunter, 0.7 of that for a poacher, range 12–14 m, no shadows) that falls off as intensity²
over 0.09 s and despawns with the hunt. The flare itself is unlit art, so without it a burst at dawn
or under the canopy was a bright sprite and nothing else. Verified by printing the per-frame values
of a shot: scale 1.19 → 1.04 → 0.71, the two layers' angles 6.92/2.04 → 7.58/1.58 → 8.45/0.96, light
793 k → 522 k → 248 k over the four frames; `blast_shape` is covered by
`a_burst_opens_before_it_burns_out`. Stills of both barrels still show the flare at the right bore
with no light wash on the gun. Not watched in motion beyond those numbers.

**The console's lists follow the focus.** The bays hold more than they can show — thirty-five
dinosaurs in a window of nine — and only the wheel and the pointer ever moved one, so a row focused
from anywhere else could sit off screen. The `setup` scenario has been doing exactly that: it sets
the dinosaur column to `CARNY_TARGET` and photographed a list still showing its first rows, which is
why the item had been open. The console's `scroll` system now brings a newly focused row into view
when `Focus` changes, top rows to the top and lower ones down so the row clears the column's foot
strip (`LIST_TOP`/`LIST_BOTTOM` count the list's padding in rows). Checked with
`CARNY_TARGET=0` (no scroll, Parasaurolophus at the top), `20` (Yeti at the bottom, highlighted) and
`34` (Dilophosaurus, the last row, fully visible above the strip).

**The muzzle blast sits at the barrels' tips.** Lifting the flare a third of its radius had cleared
the double barrel's rib, but it left the burst hovering over the gun rather than where the powder
burns. A pass of its own, drawn after the near models with its depth cleared, put it over the tips
but also showed it through the barrel whenever the metal crossed it, so that was taken back out:
the flash is depth-tested with the gun again. What was left was the position — `blast_point` now
pushes the burst out past the tips by a radius and a half and lifts it only a fifth of one, so it
clears the rim it blooms from without leaving the bore's line or the metal. In the `reload` stills
the first shell's burst is on the right barrel and the second's on the left, both sitting on the
tips. Stills only; whether it reads right in motion is still unseen.

**The ammo strip is a grid, not a wrapping row.** The strip was a wrapping flex row whose width was
the magazine's worth in viewport units plus a hair of slack, and the icons are sized in viewport
units too: once the layout rounded them, a row could fit one icon fewer than the magazine and the
strip collapsed to a single column of shells, which is why the count sometimes did not read. It is
a grid of `magazine` auto columns now, set when the weapon comes up, so a magazine is always one
row however the window rounds it and a part-spent row still lines up. The `reload` stills show the
double barrel's ten remaining shells as five rows of two.

**Model sheets got a mip chain, and the key's black no longer bleeds into an edge.** Two things
the upscaling notes left open. The sheets were built with `Image::new`, which sets one mip level,
so the sampler's linear mip filter had nothing above level 0 to reach for and a 4× sheet minified
to shimmer where the 256-pixel original did not; `dino::textured_image` now builds the chain down
to a single texel, mip-major like the ground's array texture, and every model sheet goes through
it — scenery included, where `world::textured_image` was a plainer copy of the same loop and is
now a call. A block's colour is averaged by how opaque each texel was, so the clear corner of a
cut-out cannot drag a mip dark. Separately, the keyed sheets leave black behind the alpha and both
the edge filter and the new mip chain reached into it: fronds, teeth and wire fences drew with a
dark rim. `dino::bleed` now carries the nearest solid colour out under the clear texels first, with
a two-sweep chamfer so a wide gap fills as surely as a narrow one, and treats a near-black texel
that is not solid as the key too — the upscaler's soft edges — while a solid black texel, which in
these sheets is art, is left exactly as it is. On the upscaled Ice Age sheets the near-black texels
beside visible art fell from 3051 to 9 and from 8289 to 56. A look at one foliage sheet's colour
with the alpha ignored shows the black between the fronds replaced by the bark's own colour.

**The double barrel fires its right barrel first.** A side-by-side's front trigger is the right
barrel's, so that is the one that should go first, and the blast had been alternating left first.
`viewmodel::bores` now hands them over right before left — the same two bores read off the model's
front face, in the other order — so the first shot's flare leaves the right barrel and the second
the left. The `reload` stills show it: the first shell's flare centre sits 18 pixels right of the
middle of the frame, the second's 18 pixels left.

**Both texture sets ship, and the options screen chooses.** The upscaler's output was an
experiment reachable only by naming a folder in `CARNY_UPSCALED`; the whole sweep — 429 sheets,
380 MB — is now `assets/upscaled`, which `package.bat` already carries into the release, and
OPTIONS has a TEXTURES row beside FIELD OF VIEW: ORIGINAL by default, the right arrow for UPSCALED,
the left back to the games' own art. The loader used to read the variable once for the whole run;
it now asks a switch that the setting drives, and the folder is set at startup from the assets path
that the rest of the art comes from, so a release run and a `cargo run` find the same tree. An
area reads its sheets as it loads, so the choice lands on the next hunt — the panel's footnote says
so. `CARNY_UPSCALED` still names another tree for a fresh sweep and still switches the sheets on by
itself, which is how the loader was checked: the `hunt` scenario with the variable named 24 sheets
from the shipped tree, without it none. A new `options` scenario opens the panel on the main menu
for a look at the row.

**The Ice Age and phone quarry have portraits.** The console's photo bay reads
`ui/dino/<index>.png`, and only the eleven Carnivores 1/2 species had one. Ice Age keeps the
portraits the PC game shipped (`HUNTDAT/MENU/PICS/Dino1..10.TGA`), and they are now indices 11–20
— Brontotherium through Yeti, in the game's own order, converted at their native 357 × 208. The
phone's own dinopedia art (`assets/Help/*.png` in both APKs) supplies the rest: the five Ice Age
expansions (`animal_11..15`) and the eight dinosaur-hunter quarries cut to their art and set on
Ice Age's blank `Dino10no` plate, the game's own "not yet found" backdrop. Twenty-three new
portraits in all, leaving Dilophosaurus as the one row of the console's 35 still without a
picture: neither APK has art for it. `CARNY_SCENARIO=setup CARNY_AREA=11 CARNY_TARGET=25` opens
the console on the dinosaur column with that species in the bay, which is how the results were
looked at.

**The double barrel's blast came out of its rib.** Both bores' shots put the flare on the centre
line. `viewmodel::bores` reads the front face as the model loads: two barrels leave the rib's worth
of metal across the centre line, where a single barrel's ring has vertices all the way over it, so
a gap wider than two centimetres there is the double barrel and the two clusters' centres are where
the blasts belong. A test loads all seven guns and checks that only the double barrel finds two.
The flash takes one bore and then the other, counted per gun so switching weapons does not start
the next shot down the wrong barrel, and the `reload` scenario now holds
the second shell's frame as well, so the stills show one blast over each barrel.

**A scenario run is silent.** The theme under every check of a change was grating. In a
`CARNY_SCENARIO` run the audio plugin starts with `GlobalVolume` at zero and the master volume is
zeroed, so neither the one-shots nor the loops the port keeps alive make a sound; a normal run is
untouched at 0.8. The sounds are still loaded, because a handle for one is taken as an island
loads.

**The double barrel showed two shells and no flash.** Its strip was capped at the magazine, as the
console's `Shots` row is, so the twelve shells a full double barrel carries read as the pair in the
breech; the strip now draws every round carried, wrapped at the magazine's width, and twelve come
up as six rows of two. The blast itself was being drawn all along — the near model's solid rib
between the two bores lay over the heart of it, and only a sliver of the halo showed above the
barrels, which is why lengthening the flash's life changed nothing. `flash::blast_point` lifts the
blast by a third of its own radius so the burst sits over the muzzles, and the `reload` scenario
now counts the two flash entities on the first shell and photographs them with the clock held
still, as the `fire` scenario does.

**A shot ambient lay for three and a half seconds.** `CORPSE_HOLD` is the length of the longest
death clip, and a body that is not quarry was cleared as soon as that had played — too short to
walk over and look at the model. `player::AMBIENT_CORPSE_HOLD` keeps it a minute; quarry still
leaves with the transport.

**The phone-only quarries walked tail-first.** The mobile `.ani` clips store absolute vertex positions, and the loader negated every clip's Z on the belief that the phones mirror it against the mesh. Most characters do not: frame 0 of an idle already sits on the mesh's own axes, so negating it turned each pose back to front and a plain model like Titanis crossed the menu ground tail-first. Three quarries — Amargasaurus, Carnotaurus and Gigantoraptor — really are stored mirrored, and nothing in the `.cat` or the `.3dn` says which. `mobile::align_clips_to_mesh` now compares frame 0 of every clip with the rest mesh and keeps the sign with the smaller error, negating the frames only for the models that need it; with the old code Titanis' idle frame sat 202 cm from its rest pose, and with the right sign it is 48 cm. A unit test covers both conventions, and the two ignored model tests still load all fourteen quarries.

**Data packs have a switch.** Installing a pack and using it are two steps now. The DATA PACKS
panel carries an on/off plate beside the fetch/remove plate: a pack arrives switched on, can be
turned off and on again without fetching or converting anything, and its row reads INSTALLED,
DISABLED or NOT HERE. The switches live in `packs/enabled.ini`, one catalogue id per line;
removing a pack clears its switch. `Packs::switched_on()` is what the content loaders will read,
and nothing reads it yet — no authored pack carries content. The three states were photographed
with a probe catalogue entry (the probe has been taken back out).

**The PSP Laser Rifle is out.** The 3.00 minis build's `Laser rifle` record is the sniper
rifle's record after its title, and the archive carries no separate model: the port's entry was
the sniper's frame, optic and timings with a beam and one new sample. That is not a gun of its
own, so the extra armoury entry, `content::LASER`, `weapon::LASER_DATA` and its `laser` scenario
are gone.

**The pack guns are out too.** With the PSP entry gone the only lasers left were packs', and no
pack adds a gun at all: the catalogue is empty and nothing a pack carries can enter the armoury.
So the appended-entry path went with them — `armoury::is_laser`, `armoury::pack_model`, the pack
half of `armoury::rebuild`, `packs::PackWeapon`, `packs::load_model`, the `[<id>:weapon]`
catalogue section, and `flash::LaserBeam`/`LaserArt` that only a pack laser could use. The
armoury is the seven classic guns and nothing else, and `MAX_WEAPONS` is seven again.

**The ground's seams came from a stale unit.** `assets/shaders/terrain.wesl` still took a map cell to
be four metres, from before `terrain.rs` worked the height scale out and settled on two. Every
fragment therefore looked up the per-cell texture indices on a grid twice the size of the mesh: the
ground textures landed in the wrong cells, their colour fade divided each cell by the average of a
texture that was not under it, and the result printed the cell grid on a hillside as flat rectangles
of lighter and darker ground. The shader now uses the same 2 m constant the importer does, and the
local average that fade divides by is a two-cell blur of the cell-colour map instead of the cell's
own base level, so nothing steps at a cell edge. Two ground textures also crossfade over a band
under a third of a cell wide now instead of meeting on a hard line; Carnivores 1 keeps its wider
band and its diagonal split.

**Trees stood on a surface that was not the one drawn.** The mesh splits every cell on the `b`–`c`
diagonal, but the height used for scenery, animals and the hunter's own feet came from the
four-corner bilinear average. Those two surfaces differ by up to half the fold across a cell, and
scenery sits at cell centres — right on the diagonal, where they disagree most — which is why trunks
floated over a dip or sank into a crest. `terrain.rs` now has one `surface_height` that evaluates the
same two triangles the mesh is built from, and both `AreaMap::height` and `ActiveTerrain::height`
use it, so everything that stands on the ground stands on the ground you can see.

**Snow fell from higher than the weather.** Flakes shared the rain's 16 m column, which put a
flurry's flecks in the sky over the hunter's head. Snow lives in its own shorter column now: 8 m
above the eye, 4 m below.

**Fewer gates on the quarry.** Dinosaurs are no longer licensed — the dinosaur column is free, and
the save file dropped its species bits at version 5. The only gate left is the one the games imply:
an Ice Age animal is hunted on Ice Age islands and nowhere else, while every other animal can be
chosen on any island whatever game it shipped with. `content::Area::allows_quarry` holds that rule;
`carries` still decides what wildlife an island stocks. `Profile` lost its `species` array with it.

**The licence is MIT.** `LICENSE` carries the text, `Cargo.toml` declares `license = "MIT"`, and
`README.md` says what it does not cover: the original games' data and art.

**Upscaled art, end to end, as an experiment.** The games' model sheets are 256 pixels wide in
five bits a channel, which is what a bush's leaves are made of up close. `src/bin/export_textures.rs`
walks an area's RSC and writes every model sheet out as `model_<n>.png`; the sheets run through
Real-ESRGAN's ncnn build (the engine behind Upscayl, BSD-3, kept out of git under `mods/upscaler`)
at 4×; and `src/game/upscaled.rs` puts them back at load time when `CARNY_UPSCALED` names the folder,
replacing the sheet at its own resolution — UVs are fractions of the sheet, so nothing else changes.
A missing or unreadable file leaves the original in place, so with the variable unset the game is
exactly as it was.

Run on Ice Age area 1 (19 sheets) and Carnivores area 1 (8), the difference is plain in a hunt: bark
shows grain instead of two flat tones, snow-laden branches are thin lines instead of dashes, and
the blocky leaf edges are gone. The alpha channel survives the round trip, so the black-keyed
cutouts still mask. Ground textures are deliberately not in it yet: they tile per cell, and an
upscaler that does not know that would leave a seam at every 2 m edge — the exact artefact the
shader work above removed.

**The upscale now covers the animals too, and the rest of the scenery.** `export_textures` grew a
`car` mode for a `.CAR`'s model sheets, and `upscaled::animal` reads them back from
`<game>/animal/<stem>/model_0.png`; `dino::apply_upscaled` asks for them in both `.CAR` loaders,
keyed by the file's game so a sheet only replaces art from its own island set. The phone-only
species have no `.CAR` at all: `export_textures sheet` converts their loose APK TGA (or Tatem
`.crt`) into the same `model_0.png`, `upscaled::mobile_animal` reads it from
`mobile/<dh|ia>/animal/<stem>/`, and `dino::apply_upscaled_mobile` swaps it in on the mobile load.
`mods/upscale/sweep.sh` then exported and upscaled every huntable area, every `.CAR` and all 14
phone-only sheets: 16 areas, 54 `.CAR` models and 14 mobile sheets, 429 sheets in 96 folders, no
failures, 30 MB in and 378 MB out. Carnivores 1 came to 97 sheets (79 scenery, 18 animals), Carnivores 2 to 167
(148 + 19), Ice Age to 151 (133 + 18) and the phone games to 14 (Dinosaur Hunter 9, phone Ice
Age 5);
the largest areas are Ice Age's second (40 sheets) and Carnivores 2's fourth (36). With the folder
mounted, `hunt`, `fire`, `ship` and `blizzard` all load cleanly and decode only the current area's
scenery plus the animal the hunt actually draws.

Verified with `cargo build` (clean, no warnings) and the `blizzard` and `hunt` scenarios: the Ice Age
snow ground reads as one continuous surface with no cell rectangles, and trees stand in the grass on
Carnivores ground.

## 1 December 2026

**First pass at multiplayer: two hunters can see each other.** `CARNY_NET=host:PORT` and
`CARNY_NET=join:HOST:PORT` open a direct UDP link — no signalling server, no lobby, and the
host learns its peer from the first packet, so a LAN needs only the port. `src/game/net.rs`
sends a hunter's feet position, heading, pitch, speed, the gun in his hands and whether he is
alive, twenty times a second, and drops a peer that goes quiet for five seconds or leaves a
hunt.

The presentation side reuses the world's own art. A peer is the map's `HUNTER1.CAR`, scaled to
the original's 1.72 m eye height. That CAR has only death falls and per-animal "eaten by" clips,
so the walk is made from its own vertices: the legs below the hips and the arms between hip and
shoulder turn about their joints, each side half a cycle behind the other, weighted so hips and
shoulders stay put, with a head bob on top. The `mp_walk` scenario photographs two frames of a
walking peer and they differ in stance, with the arm carrying the gun left still so the fist
stays on the grip.

**The gun is in his hand.** It comes from the weapon's own near model, the way the first-person
view draws it: the hand and forearm (the left quarter of the CAR's texture — on the shotgun the
arm on the fore-end, on the phone's revolver both fists) are cut away, the barrel is taken as the
farthest pair of vertices with its muzzle the end farther from the near model's eye, and that is
turned onto the body's forward and rolled upright by the model's own `+Y`. The prop's origin is
the grip, a third of the way up from the butt and low in the cross-section where a trigger hand
sits, and it is put at the point the CAR's fist reaches — the lowest vertices more than 12 % of
the body's height out from the middle. Sizing is fitted, since the near models are drawn for the
camera: the phone revolver's is otherwise a three-centimetre prop. `mp_gun` photographs the
shotgun and the revolver in the hand, standing and walking; `cargo test` checks the fist is the
bottom of the arm.

**A raised gun breathes.** The originals' `shakel` starts at 0.2 when the gun comes up and grows
to 4 over forty seconds; it yawed and pitched the near model by up to 0.02 and 0.01 rad, with no
roll and no translation. The port's `viewmodel::idle_sway` keeps that two-axis motion, at half
the original amplitude and over the same ramp, so the sight stays on the bore instead of sliding
or canting. It fades out by a walk so the head bob carries the motion, and through the optic the
rotation is cut to a third. The phone's revolver has no `shakel` data of its own, so it keeps
still rather than borrow another gun's tremor.
`the_idle_sway_breathes_grows_and_stops_when_walking` checks the ramp, the amplitude, the walk
fade, the scoped damping and the still guns; the `hunt` scenario still frames the revolver. The
breathing has not been watched in motion long enough to judge its pace by eye.

A dead peer's model is removed and the same `HUNTER1.CAR` death body the local hunter gets is
laid where he fell, animated by the existing `death_body_anim`, so remote and local deaths look
the same.

Verified with two real processes on one machine: the host stood at a spawn point with a raised
revolver, the joining client walked a three-quarter view around him and photographed the model
and gun; the `mp_body` scenario feeds a peer, checks he is drawn, kills him and checks his model
is gone and the death body is there. Protocol round-trip and a real loopback exchange are unit
tests.

**The hunt takes the mouse.** Looking was tied to the right mouse button, because the desktop
pointer was never captured: the hunter could only turn while a button was held, and letting go
left the pointer at the window edge. The originals take the mouse exclusively, so `cursor::grab`
now hands it to a live hunt — `CursorGrabMode::Locked`, pointer hidden — and bare movement turns
the hunter. Every menu gets it back: the pause screen, the options overlay, the trophy and report
screens, and the death screen all release the grab and show the pointer again, and losing focus
releases it so alt-tabbing can never trap the desktop cursor. Looking also ignores mouse motion
while the window is unfocused, because raw device deltas arrive even then and would turn the
hunter on their own. The new `cursor` scenario checks
the grab, turns the camera 0.66 rad with a synthetic bare mouse movement, and checks the pause
screen releases the pointer.

**The transport can be heard now.** Its six cues were all wired — the pilot's acknowledgement at
the shot, `Jet3` looping under way, `Transporter4` on the winch, `Jetengineson3-3` leaving, and the
two lift voices — but the pilot's lines are mastered at about a sixth of full scale (peak 4,200 of
32,767) and the island's wind simply buried them; the winch was almost as quiet. `ship.rs` now
lifts each cue to the same headroom the rest of the game plays at before handing it to the mixer, so
"coordinates received" comes through the wind at a normal level. The two lift voices and the
acknowledgement now play flat, without distance attenuation, which is what the console's `AddVoice`
does for them; the jet, the engines and the winch stay 3D from the hull, as `AddVoice3d` had them.

Two cues were missing against `AnimateShip`: the engines now spool up at the shot as well as on the
return (`if (Ship.speed>0 && _s==0) AddVoice3d(SoundFX[2])`), and the winch motor starts when the
platform begins paying out instead of after it has already reached the body, so the magnet's drop is
audible rather than only the lift. The new `ship` scenario drops a hunted animal, checks the
acknowledgement and jet loop at the shot, then waits for the hull to cross and checks the motor
starts — 25 s in, one cue each — and photographs the platform hanging over the hunter.

**The hull arrives the way each game's `InitShip` sends it, and turns before it comes.** The
port had one arrival for every game: ninety metres out, straight at the carcass. The three
games' sources differ. `Carnivores/Game.cpp` puts `SHIP.CAR` fifty metres out at the height it
will hover at; `Carnivores 2` and `Ice Age` put the hull ninety metres out and four metres above
that height, and `AnimateShip` trims the four metres off with `DeltaFunc(Ship.pos.y, ...)` while
the winch works. `ship::arrival` now reads the file that loaded and hands back the right standoff
and entry height, so a C1 island gets the shorter call and the later games the higher, settling
one.

The flight itself was also wrong at the ends. `AnimateShip` never aims the hull on the way in: it
keeps its heading (north, as a hunt starts) and swings round to face the carcass at about a
radian and a half a second, holding the engines while the bearing is more than 0.4 rad off
(`if (fabs(dalpha) > 0.4) vspeed = 0`). The port snapped the heading and slid sideways to its
target instead. `ship::steer` does it the console's way now, on the way out and on the way home,
which puts a couple of seconds of swing before the crossing and makes the hull come round rather
than drift.

The engines were starting at full chat, too. `AnimateShip` ramps `Ship.speed` with
`DeltaFunc(Ship.speed, vspeed, TimeDt / 200)` — a fixed step of five units a second, so from a
standstill a hull takes nearly five seconds to reach `speed 24` — and drops it to nothing while
the bearing is off. `ship::throttle` does the same: `vspeed = 1 + 2 * distance` capped at 24 (the
console's `1 + L/128` in its 1/256 m units), `0` while turning, and `Ship.speed` closing on that
at five a second, with one unit of speed worth 0.244 m/s. A Carnivores 2 crossing now measures
about 28 s from the shot to the magnet starting — a 2 s swing, a 5 s spool-up and the 127 m at
5.86 m/s — against the port's old flat 21 s, and a Carnivores 1 island's shorter 50 m call comes
in at about 16 s.

**The jet was never attached to the hull.** Its loop was spawned as a child of the transport so
that it would follow it, but the child had no `Transform` of its own — and a child without one has
no `GlobalTransform` to inherit, so two things failed at once: `audio::update_loops` (which asks
for `&GlobalTransform`) never matched the voice and never rewrote its sink volume, and bevy had
no position to place it against the listener. The jet therefore played flat at a fixed 0.45, on
the hunter's head, wherever the hull actually was. It carries a `Transform::default()` now, so it
inherits the hull's position and pans across the ears as the transport crosses.

Attaching it was only half the fault. Measured from a scripted hunt, the voice did follow the hull
— 123 m out, then 103, 79, 57, 31, 17 — but its gain barely moved with it, 0.356 to 0.44, because
the transport's `SHIP_RANGE` was 900 m and `gain()` is normalised against its range: a crossing
that starts at 120 m never leaves the top of the curve, so the jet played at one flat level the
whole way in. `SHIP_RANGE` is 340 m now, which is about the length of the crossing, and the same
hunt measures 0.22 at 122 m, 0.30 at 77 m and 0.39 at 33 m before it comes overhead — the swell a
hull arriving should have.

**Guns reload now.** `_RES.TXT` gives every weapon a magazine (`shots` — pistol 8, shotgun 7,
rifle 7, sniper 7, revolver 6) and Double Ammo carries a second one; the port used to pour both
into one counter and never stop shooting. `WeaponData` now carries the magazine, the reload
clip's length and the fourth sample, and the hunt keeps a per-gun loaded count beside its
carried rounds. A gun fires its magazine, then plays its own `_rld` clip — `Pl3_rld` 2.17 s,
`Sg5_rld` 1.33 s, `Db5_rld` 1.44 s — and only lowers when the hunter is out of rounds as well.
The double-barrel follows `reload = 2`: it breaks open after every pair, two fresh shells at a
time. The ammo strip grew to sixteen icons so a double-loaded pistol fits. The new `reload`
scenario spends both barrels of a double-loaded shotgun and checks the gun is in its reload
pose with ten shells still carried, then comes back up with two loaded and two shots fired.

**The revolver is held in the classic hunter's hands.** Its near model is the phone's, and
the phone painted Ice Age's pale hand and white cuff on the arms — the one thing in a hunt
that looked like a different game. Those arms turn out to be the classic pistol's arms:
same mesh, same 220 faces per hand, same UV island (u 3–62, v 3–252 in the 256-pixel space
both models' UVs count in); the two are the same model repainted at twice the resolution.
`mobile::c2_hands` now copies the pistol's hand-and-cuff strip over that island when the
revolver loads, so the revolver draws gloved fingers on the grip and the tan sleeve the
pistol has. The phone's gun painting is left alone, and a missing classic pistol only warns
and leaves the phone's hands in place.

**The muzzle flash was rebuilt, with smoke, and the revolver's "lag" is gone with it.**
The old effect was one quad pinned to the barrel's *rest* point and parented to the
near model, drawn at the model's own depth. The recoil is applied to the near model's
mesh rather than its entity, so the flare stayed put while the barrel moved out from
under it, and the near model's thousand of depth bias meant the gun always drew over
the flare. It only became visible once the recoil had carried the gun clear — half a
second of nothing after the shot, worst on the phone's 15× revolver, and no amount of
nudging the position fixed it.

`src/game/flash.rs` is now a separate system. `viewmodel::animate` follows the barrel's
end cap through the pose into `ViewModel::muzzle_now`; the blast is spawned in *camera*
space on the camera, re-aimed at that point every frame, and drawn with four thousand
of depth bias so neither the barrel nor the receiver can cover it. It is two layers —
a hot white core and a wider warm sheet — sized from the bore's reach in metres rather
than the model's units, which is what the revolver's 15× model broke. It lives 0.075 s.
Behind it, two puffs (three for the shotguns) of grey smoke are left at the bore; they
drift up and towards the eye, grow, and fade over a second and a half, drawn over the
gun too, so a shot leaves a trace without becoming a smokescreen. The `fire` scenario
now checks both: two flashes and two puffs on the shot, and nothing left over the gun
0.4 s later.

**The square and the lag were not the flare.** Two things still looked wrong after that
rebuild, and neither was in `flash.rs`. The square was the phone's *own* muzzle flash:
the revolver's `.3dn` carries a pair of triangles collapsed onto the bore at rest that
its fire clip opens into a flat quad, painted into the sheet (u 0.89–0.99, v 0.70–0.79)
over black. The phone draws it blended; the port's near model is opaque, so it came out
as a hard red rectangle over the barrel, drawn on top of the new blast. `mobile::
without_baked_flash` now leaves out faces that are zero-area *and* inside the front
fifteen per cent of the model — nothing else in the mesh is both — so the port's blast
is the only flash on the gun.

The lag that survived was clip data. The revolver's `revolver_fire` is twenty frames at
30 fps and the first five barely move: the hammer falls on frame 5 and the muzzle only
starts back on frame 6, so played from frame 0 the gun sat still for a sixth of a second
after the bang while the flash had already gone. `viewmodel::fire_lead` starts the
revolver's fire clip at frame 6; the PC guns' clips move on frame 0 and are unchanged.
The `fire` scenario now also records the resting muzzle and fails if the shot leaves it
in place (it moves 0.157 units on the revolver).

**The fall is particles now, the weather has teeth, and the dinosaurs have feet.** The
screen-space weather quad is gone. It was a sheet three metres in front of the eye, and it looked
like one: rain scrolled up the lens, every drop moved at the same speed regardless of distance,
and nothing had parallax. `src/game/precip.rs` keeps 8,000 drops and 9,000 flakes in a box of
world around the hunter, wrapped so the fall is continuous. Each drop has a position and a
velocity: rain falls at the nine metres a second a large drop reaches, slants with the wind and
is drawn as a streak aligned with its own motion, at the angle it actually falls; snow falls at
the one to two metres a second a flake does, sways, and its flakes are soft grains drawn at a
near-constant angle on screen, because a real five-millimetre crystal is invisible past a few
metres. A blizzard's 16 m/s wind carries both sideways. The pool is two instanced draw calls.

The weather now changes what the animals can do. `Climate::senses` gives three multipliers on a
species' own numbers: sight, scent and hearing. Fog cuts sight to a quarter and leaves scent
almost whole; rain washes scent to below half and masks sound, thunder even more; snow dims sight
and deadens both. In `animals::behave` those divide the animal's `look`/`smell` values the way
camouflage and cover scent already did, so a stalking hunter can get far closer in a downpour and
a blizzard is nearly cover.

Dinosaur footfalls are the games' own recordings, but for a while this port used the wrong
ones. Carnivores 2's `Hunt2.cpp` loads `SOUNDFX/STEPS/HWALK1-3.WAV` into `fxStep` and
`FOOTW1-3.WAV` into `fxStepW`, then plays `fxStep` when the bob turns on land and `fxStepW` only
under `if (ONWATER)`: `HWALK` is a boot on dry ground, `FOOTW` is that boot going into water, a
splash. The port had every dinosaur stride playing `FOOTW`, so a raptor crossing dry ground
splashed with every step.

Both families are loaded now. A stride on land takes `HWALK`, pitched to the animal — a small
animal's patter runs fast and high, a Tyrannosaurus lands slow and low — and the water family is
only chosen when `terrain.is_water` says the ground under the animal is a water cell. The
hunter's steps follow the same rule, with the water splash at the original's `64 + VSpeed*30`
volume against `24 + VSpeed*50` on land. Stride length grows with the animal's height, and a
stopped animal starts its next stride from the foot. The `blood` scenario counts footfalls and
fails if a dry hunt plays a splash: a fleeing animal makes its footfalls on the dry family.

The weather can be heard. `src/game/weather_audio.rs` plays three looping beds — rain, snow and
a blizzard's gale — whose gains follow the climate, so a front swells in rather than switching
on, and answers every bolt with a thunderclap that waits a little for the sound to cross the
valley: the further the strike, the longer the wait and the softer the roll. Facing into the wind
is louder than turning away, which is the wind vector itself rather than a second guess at it.
The beds are recordings now. `src/bin/bake_weather.rs` reads a folder of them — the one the
games ship them in, or any folder given as an argument (`cargo run --bin bake_weather --
D:/Sounds`) — and writes `assets/audio/weather`: it trims the dead air, folds each recording's
tail into its head across a second and a half so the loop seam is not a click, and levels the beds
against each other, which is where it went wrong (below). Levelling is by the body of the sound —
the ninety-fifth percentile of its short-term level — with anything the raise pushes over 0.6 eased
off through a `tanh` knee, so a recording's droplets are bent rather than clipped and never silently
left quiet. The blizzard bed is played at a bit over half gain; at full level the gale buried the
hunt.

**A rainstorm was a blizzard, and the rain was a whisper.** Two faults. The blizzard bed's
gain was keyed to the wind alone, and a thunderstorm dials 1.4 (gale 0.57), so its howl sat
under a temperate rain; it now asks `climate.snow()` first and is silent wherever nothing is
falling as snow (measured with a temporary probe: the `weather` scenario's thunderstorm had the
blizzard bed at 0.00, and a forced blizzard still had it at 0.37). And the beds were never
levelled: `bake_weather`'s `normalise` lifts a recording by at most four times, and the rain
and snow sources were quieter than that, so they were baked at 0.022 and 0.014 RMS where the
blizzard reached its 0.100 target (measured whole-file: −33.2, −36.9 and −20.0 dBFS). At the
mix's own gains the howl was four times the rain, so the rain was buried even when the blizzard
bed had nothing to do. `weather_audio::trim` takes each bed's baked level back out (blizzard
×1, rain ×4.5, snow ×7.1), so the gains are the mix they were meant to be: the same thunderstorm
has the rain bed at 2.9 against the blizzard's 0.00.

**The rain recording arrived, and the re-bake found the real fault.** `Sounds/Rain.mp3` is five
minutes of rain, and baking it showed why no gain could ever have levelled it: the recording is
rain plus droplets, and its peaks sit thirty decibels over its whole-file RMS. `normalise` aimed at
0.10 RMS with the peaks respected, so the headroom the droplets needed held the bed at 0.022
(−33 dBFS) however far the gain went — the cap of four was never the limit. Worse, the runtime
`trim` was lifting that bed by 4.5 once the mixer had it, which multiplied its 0.98 peaks to 4.5:
the rain had been playing through a hard clip. The bake levels by the body of the sound now and
soft-limits the droplets (42 samples of 1.15 million are bent, no run of them), which brings the
rain to 0.075 RMS, the snow to 0.045 and the blizzard to 0.060 at the same body level of 0.10.
`weather_audio::trim` measures those three and brings each bed to 0.09 whole-file RMS at playback —
0.09, not the old 0.10, to leave the rain's limited peaks under the ceiling — so the mix gains are
still the mix that was tuned by ear, the rain lands within a decibel of the level the old trim
produced, and the clipping is gone.

Thunder
is the same tool's other job. A recording of thunder is not one sound but a family — overhead it
cracks, across the valley it is a long low roll with the top gone — so each recording is baked
three times: near (itself), middle (low-passed at 1.5 kHz, a touch deeper) and far (low-passed at
460 Hz, slower and softer). The game chooses one by the strike's distance, delays it by that
distance over the speed of sound, and drops its level with the same figure, so a flash usually
arrives as a roll from somewhere off in the valley rather than a bang overhead.

Registering the tool's `rodio` dependency with `symphonia-wav` but not the PCM codec broke WAV
decoding for the whole game (`UnrecognizedFormat` from `bevy_audio`) — Bevy decodes WAV through
`hound`, and the half-registered Symphonia path shadowed it. The dependency now uses rodio's
`wav`/`mp3` features, matching Bevy's own.

The wind is now a single vector in `Climate`. The dials set its heading and speed when the hunt
opens; through the hunt it veers a few degrees either side of that heading and its gusts rise and
fall with the front, faster and deeper in a storm or a blizzard. Every system that cares reads
that one vector: the fall's slant and its density (a gust draws more of the pool), the cloud
field and the ground's cloud shadows, the animals' scent maths, and the weather beds' gain
against the hunter's facing. The `weather` scenario swings the heading ninety degrees before the
storm's photograph and prints the wind it used — `209 degrees at 15.4 m/s, gusting 1.12` — and
waits out the thunder the held bolt is owed.


**Weather follows the island, and the numbers are the weather service's.** The weather used to
roll the same five presets on every island, which put snow on a Jurassic beach and left Ice Age
without the storms it should never have had. There are two regimes now. The Carnivores and
Carnivores 2 islands roll clear, rain, thunderstorm and ground fog; Ice Age opens in snow and
never stops snowing — its three presets are snow, snow fog and a blizzard. Each preset carries
the figures a forecaster would give it rather than a colour picked by eye. Fog is 170 m of
visibility, which is the Met Office's public-forecast figure and under the WMO's one-kilometre
line; snow fog is 320 m; a blizzard is 400 m, the National Weather Service's quarter mile, at the
35 mph (16 m/s) of wind the dials do not show. Thunderstorm rain is 20 mm/h, several times a
steady rain's, and it falls faster and longer on the overlay. The fade is Koschmieder's:
3.912/visibility of extinction on the camera and the sea, so fog is already thick at forty
metres instead of politely starting near the horizon, and the sky dome is veiled by the same
number until a fog bank hides its own clouds.

Storms throw sheet lightning now. A flash lights the cloud deck from inside — no bolt is drawn,
because what a storm shows from underneath is its own clouds brightening — and pulses the key
and ambient light for a fifth of a second, with one or two weaker re-strikes over the next tenth,
then waits four to eighteen seconds. The wind a front brings is a multiplier the clouds and the
snow both feel, so a blizzard's deck crosses the sky at the 16 m/s the weather service calls a
blizzard.

Two graphical passes came with it. Snow settles: the terrain shader mixes its ground textures
towards a cold white wherever the ground faces the sky, thickening with the fall, so an Ice Age
island turns white under a blizzard and keeps a dusting in calm snow. And the cloud layer casts
shadows: the ground samples the same drifting field the dome draws its clouds with, so the island
goes dappled under a front and the dapple moves with the wind. Both are terrain-only — the props
and the hunter still look as if the sky were clear — and neither is visible on a clear day.

The harness has two more scenarios. `weather` photographs fog, then a thunderstorm, then a
strike held still by pausing the clock (the same trick the muzzle flash needed); `blizzard` opens
the first Ice Age island, lifts the camera out of the trees it lands in, and photographs snow and
then the blizzard.


**A flash at the muzzle, a trail of blood, and sound that falls off.** A shot now shows a warm
eight-point star at the barrel for 0.14 s, shrinking as it burns: an addition, since the PC
games drew nothing there, and on the hunter's guns only — the X-Bow has no muzzle. It sits just
past the near model, which carries a depth bias that would paint the gun over anything closer.
The first version grew a screen-filling star because the burn-down wrote the scale instead of
scaling the size the flash was born with; it now keeps that size and shrinks from it.

A hit that does not drop the animal leaves a trail. The animal bleeds for 26 s, dropping a flat
dark-red spot every half second while it is running, and each spot lies on the ground for 40 s
and shrinks away over its last eight. That is the mobile games' blood trail, not the PC games',
which have no blood code at all; it is the only way to follow a wounded animal that has run out
of sight.

Sound now falls off. Bevy pans a positioned source but does not attenuate it, so each sound is
given a gain from the listener's distance: full volume inside eight metres, then a falloff to
silence at the sound's own range (140 m for ambience, 420 m for shots, 820 m for calls, 900 m
for the ship). Loops are re-levelled every frame, so the jet fades and pans as the hull crosses
and the engine rises as the winch winds in.

**Seven scenarios stay in the tree.** `src/dev.rs` drives the game through the front end, a
shot, a wound and a bird's fall, photographs each and exits 0 or 1, so those screens can be
checked without hunting by hand; `README.md` says how to run them. The screenshot is read back a
frame or two after it is asked for, so the firing scenario stops the clock — otherwise the
picture is of the frame before the flash.

**The poacher shoots, and a death is not an end.** He carries the double-barrelled shotgun the
cut gave him: inside thirty-two metres he fires, out of the shotguns' own sound bank, and keeps
his distance while the hunter is still standing. The same gun drops the dinosaurs he hunts. The hunter's
own death follows Carnivores 2's own `AddDeadBody` and `ProcessDemoMovement`: the killer takes its
`HUNT_EAT` phase (`Animal::feasting`), a body point is placed in front of its mouth — 170 units
out, 200 for the Spinosaurus, 320 for the Ceratosaurus and right under the Tyrannosaurus — and
`player::death_camera` orbits that point at 824 units (1424 for the T-Rex), one radian every
1224 ms, from a metre above the ground and looking at the body's chest. The way out
(`hud::death_box`) comes up six seconds in, as `EXITMODE` does, and the console halts the hunt by
itself at twelve. `player::death_body` lays the hunter's own body there: each of the three games
ships its own `HUNTER1.CAR`, and `dino::load_named` reads the body out of the hunt's own game, so
an Ice Age death leaves an Ice Age hunter on the ice. The body is turned to face the animal that
brought it down and plays its own clip: `Hr_dead1` on the two Jurassic games, and on Ice Age the
eater's own animation out of the file — `Hr_bront`, `Hr_wolf`, `Hr_smilo` and the rest, one per
animal that can bring him down — looped while it feeds. Only the facing turn is applied to the body: the clip's frames are
absolute positions that already lay him out, so pitching the model as well folded him under the
ground. The demo camera also settles on the terrain under its orbit (ground + 1.2 m) and aims a
little above the body rather than where a standing hunter's chest would be — a test death on
Carnivores terrain showed the body flat on the grass, playing `Hr_dead1`.

Every clip was then watched in the engine, on a temporary reel (`DEATHCLIPS=1`, since removed):
the hunter's thirteen — the three falls, then `Hr_bront` through `Hr_bfoot` — and the ten killers'
bites, `Rap_eat1`, `Vel_eat`, `Tx_kill` and the Ice Age `Wf_hero`, `Dm_hero`, `Sn_hero`, `Br_hero`,
`Bf_hero`. Watching them together turned up a real fault: the feed lookup knew `eat`, `fed`, `bit`
and `atk` but not `kill` or `hero`, so the Tyrannosaurus and all five Ice Age killers walked on the
spot over the body instead of eating it. Both names are in the list now. The reel also seated the
body on the terrain and lifted the orbit above the ground under it, so a slope no longer swallows
either the body or the camera.

**Ice Age has its own wildlife, and a poacher in the woods.** The Ice Age islands stopped
borrowing Carnivores 2's ambient set: `content::ARCHAEOPTERYX` is a species of its own, read
out of `HUNTDAT/Archeo.car`, and it flies the low cold air over an Ice Age island the way the
Dimorphodon does over a Jurassic one.

The game's cut poacher is in too, out of the same `HUNTDAT` (`HUNTER1.CAR`): a man rather than a
dinosaur, so not in the hunt menus, but a species in `SPECIES` all the same. One hunt in four has
him working the island from seventy metres out. He hunts the dinosaurs — choosing the nearest one
inside a hundred and fifty metres, running it down and putting it down on contact, with no
trophy and no points for the hunter — and he turns on the hunter himself when the man is closer
than his quarry or inside fifty-five metres. Shoot him and the service pays his twenty-five
points, without a transport call or a trophy plate. His kills go through `Herds::strikes`, a list
the behaviour fills and a small system drains, because one animal cannot write another's state
inside the herd loop.

**The island's animals follow its grade.** A T-Rex roaring on the easiest island came from
a spawn list with no island in it: a hunt placed the chosen animal and four small ones, on
any ground. `content::Area::roster` names the species an island carries — the species of the
game the island came from, capped by the island's grade for the wildlife it stocks. A novice
island stops at the mid-sized animals, nine points and under; an advanced one reaches the big
hunters, eighteen; an expert island carries everything its game has. The grade is the one the original
documentation states where it states one (the six Carnivores islands); for the Carnivores 2
and Ice Age islands, which the data leaves ungraded, the port reads the order of the game —
first two novice, next two advanced, last expert. That reading is the port's rule, not
extracted data, and it is the rule a generated island will follow too.

Picking is gated by the game, not by the grade: a dinosaur the island's game never had — an
Ice Age animal on a Jurassic island, or the other way round — is dimmed under "not on this
island" and cannot be chosen, while anything that game does have can be hunted there
however high it is graded, and changing island moves the target to an animal the game has.
The grade governs only the wildlife: `spawn_animals` draws the four small quarry starters
from the roster, so a novice island is stocked with mid-sized animals, but the hunter's own
quarry always comes. The ambient beds stay the map kind's own list.

**A new hunter starts with the pistol.** The shotgun is a licence now, as in the originals:
`content::STARTER_WEAPON` is the 9mm pistol, and it is what a fresh profile, a fresh
selection and a hunt with nothing packed fall back to.

**Skins are picked per gun.** The data packs screen's single switch became a per-gun slot in
the profile — `skins[n]` is 0 for the classic model, k for the kth skin the installed packs
offer for that gun. The hunt console's strip carries the control: **SKIN  CLASSIC** cycles
through the classic model and every installed pack's skin for the gun that comes up first,
and the label names the pack while one is worn. The data packs screen keeps its one switch,
which now sets every gun that has a pack skin to its first skin at once. A save from before
this carries a single 0 or 1, which still reads as classic or first skin across the rack.

**The clouds no longer streak to the horizon.** The vertical bands above the treeline were
the cloud sheets' projection: their distance was held constant below about eleven degrees of
elevation, so a whole column of sky sampled one point of the noise field and drew as a
stripe. The sheet is sampled along the ray up to a horizon distance instead, and fades into
the haze across the last few degrees, so the bands are gone and the deck keeps its
perspective.

**A pack can add a gun, not only a skin.** Zani's *Carnivores Weapons Pack 1* brings three guns
over from the other games, and only two of them are skins: the C1 Hunting Rifle stands over the
port's rifle and the Reborn Revolver over its revolver, both read out of the pack's zip as before.
The third, a laser rifle, is nothing the trilogy issued, so it is not a skin at all — it becomes
an appended armoury entry, with its own licence, its own seven-round clip, its own power and its
own near model, and it is there only while its pack is installed.

That needed an armoury the pack could write to. `game::armoury` holds the seven classic guns and
whatever installed packs append, behind a lock so the places that carry no ECS resource — the hunt
selection's own methods, the trophy rows, the HUD — can still ask it what an appended index is.
Weapon arrays in the selection, the session and the profile grew to `MAX_WEAPONS`, the damage and
noise tables moved in beside the guns they describe, and the seven keep their indices for ever,
which is what keeps old saves pointing at the right gun. The mod's numbers are its own `_RES` block: power
4.5 to the hunting rifle's 3, so 3.0 on the port's scale, seven shots, loudest in the pack.

Checking the catalogue against both archives turned up a broken entry from the first pack: its
double-barrelled skin named `dbsgun3.car`, which that archive does not hold — the C2 folder has
`dbsgun3_r.car`. It reads now.

**Removed (2 December 2026):** the pack-gun path is gone. No pack is catalogued, and a pack's
own gun was all it could add, so the appended armoury entry, its nine slots and its
`[<id>:weapon]` section bought nothing; the armoury is fixed at the seven classic guns.

**The hunt setup is the Carnivores 2 console, rebuilt for a widescreen.** The screen is the
console from the original: one olive plate in a bolted frame, VIEW, ACCOUNT and INFO bays across
the top with their lettered bars, the Dawn / Day / Night and Tranquilizer / Observer strip beneath
them, four lists with a dial at each head, and the BACK and HUNT plates at the foot. The plate's
material is one AI-generated olive-metal texture, flattened down to a grain so it reads as paint;
every frame, bay, dial and rule above it is drawn in UI nodes. Nothing is scaled up from the 4:3
art, so there is no letterboxing and no stretched type.

The original showed five rows a list and asked the player to page through them. Here each list
scrolls under a slot with its own marker, so all sixteen islands, the whole roster, nine weapons
and five accessories fit at 720p, and a taller window gives the bays and lists more room instead
of shrinking them. The ACCOUNT bay keeps the console's two boxed counters — credits and the points
multiplier — while the switches sit in the strip, as they do in C2, and the dossier has the INFO
bay to itself.

The clicks still work the way they were fixed to: rows are read from their own rectangles, and the
column itself takes the click and maps the cursor's position onto a row, so there is no per-row
picking left to lose. The four lists were also what made the earlier screen feel unlike the
console; with the bays, dials and strip in place it is recognisably the 1999 screen.

**The port is now Carnivores: Bevy Edition.** The old name was the first island's — Turan Choks,
the captain who found the planet — which read as a place rather than as the thing being built.
The new one says exactly what it is, at the cost of being the least inspired title available.
Renamed through: crate and executable (`carnivores-bevy`, so `target/debug/carnivores-bevy.exe`
and `dist/CarnivoresBevyEdition/`), window title, the main menu's kicker (`BEVY EDITION` over
`CARNIVORES`), the credits, the two save headers (`carnivores-bevy profile 1`,
`carnivores-bevy trophy room 1`), `play.bat`, `package.bat` and the README. Both save readers
already skipped their header line, so the existing profile and trophy room load unchanged and
come back out under the new name on the next save.

**Data packs, and the first one fetched from inside the game.** The main menu grew a sixth
entry, DATA PACKS, listing what the port can add and what it will never replace. The catalogue
(`assets/packs/packs.ini`) names each mod, its author, licence and source, where to fetch it and
which of its files go with which armoury entry; the screen fetches an archive into
`packs/<id>.zip` with `curl`, keeps the ModDB start page as a fallback for when the catalogue's
mirror link expires, and removes it again on request. Nothing is unpacked: `mobile::Archive`
learned to open any zip, so a pack's near model is read where it lies, the way the phones' APKs
already were.

Weapons are the first thing a pack can add, and they arrive as skins. The classic models stay in
the armoury; the switch on the pack's row (`pack_skins` in the profile) stands the pack's models
over them, and the near-model pass falls back to the retail model when the pack is gone or its
file will not parse. Fetched and installed in game: the 6,850,737-byte archive landed in
`packs/` in about a second, and the sniper's skin drew in hand on the first hunt — too close to
the camera, which is the placement work in `TODO.md`, but its own model, its own texture, out of
the zip.

**Shots land on the originals' target zones.** Weapon damage and a head sphere were the whole
model, so `Carnivores1/Readme.txt`'s note on each animal — "The target-zones on this specimen
are the head, neck, and back areas", and for the T-Rex "The target-zone on this specimen is only
in the eye area" — had nothing behind it, although the port's own T-Rex blurb already promised
that only an eye shot drops it cleanly. `content::TargetZone` and `content::target_zones` now
carry the manual's zones as spheres in the animal's own axes (head, neck, back, eye, and the
Triceratops' "left side of the heart"), scaled with the model and turned by its heading; a shot
that threads one kills outright whatever the weapon. The shot test walks the zones first, then
the head (still double damage and points), then the body, and only the first sphere of an animal
the ray enters counts — the zones sit inside the body sphere, so ordering them by distance would
have reported every zone hit as an ordinary one. Species the manual does not describe, the
Carnivores 2 additions, keep the plain damage rule.

Watched in game on Mount Ravan, with the 9 mm pistol and the hunted Parasaurolophus: a shot into
its belly took its health from 1.50 to 0.60 and left it standing, then one into its neck put it
at -inf and on the ground, both fired from 9 m with the animal in the reticle.

**Animals fall on their own death clips.** Every dino model in all three games carries a death
clip (`Par_die` at 20 fps, `Tx_die1` at 14, `Ct_die2` at 10) and a sleep clip (`*_slp`). The
port found the death clip but toppled the body ninety degrees about its feet at the same time, so
the animation played inside a model already being rolled onto its flank, and a killed body was
cleared after 1.1 s while the slowest clip runs 3.1 s. The clip is the fall now: the body is
pinned where it stood and the animation lays it out, and the rigid topple is left for a model
with no death clip at all. A tranquilized animal holds its sleep clip for the drug's 45 s instead
of the death clip. A body stays 3.4 s before it is cleared, long enough for the longest clip.

Watched in game: screenshots 0.3 s, 1.1 s and 2.3 s after the neck shot, with the model's clip
index on `Par_die` and its phase counting up — the animal staggers, goes down on its side and
ends lying with its neck curled on the grass.

**The mobile games' APKs are readable.** Both phones' games unpack to Tatem's own data, and the
port now reads it straight out of the archive: `src/game/mobile.rs` walks the zip's central
directory (deflating entries through `flate2`, already a dependency) and builds the same `Model`
the `.CAR` loader does. The formats were taken from the files themselves. A `.3dn` is a 48-byte
header of vertex count, face count and name, then 16-byte vertices of centimetres and 52-byte
faces of three corner indices and six `u16` texture corners. An `.ani` is a 12-byte header of
frames per second, frame count and vertex count, then `int16` positions in eighths of a
centimetre, with Z mirrored against the mesh's own axes. The `.cat` tables are plain INI naming
the mesh and one file per clip, and the mobile-only species carry 256 x 256 32-bit sheets —
`.tga` for all but Titanis, which is a Tatem `.crt`.

What loads today, with the clips each one holds: Dinosaur Hunter's Amargasaurus (1,916
triangles, seven clips from `_run` at 24 fps to `_sleep` at 2), Carnotaurus (2,006 triangles,
eleven clips including `_attack`, `_call` and `_swim`), Coelophysis (1,654), Gigantoraptor
(1,574), Iguanodon (2,042), Oviraptor (1,708), Troodon (1,508) and Utahraptor (1,772), the
unreleased Dilophosaurus, and Ice Age's Andrewsarchus, Doedicurus, Hyaenodon, Indricotherium
and Titanis (up to 6.5 m tall). All fourteen are huntable; the Dilophosaurus's line is the
port's, because no sheet shipped for it. The animals the PC games also
have ship ETC1 `.pkm` or Tatem's `.crt` textures instead of TGA, so they need a decoder before
the loader can build them.

Dinosaur Hunter's sheets still print "Score: %d" with the value filled in by code, but Ice
Age's own `strings_ia.csv` prints the points outright: Indricotherium 12, Hyaenodon 20,
Doedicurus 15, Andrewsarchus 23 and Titanis 19. Those five are now ported and huntable: their
mass, diet, danger wording and senses come from the same sheets, and `dino::load` reads their
mesh, eleven or twelve clips and 256-pixel skin out of the APK (Titanis's skin is a Tatem
`.crt`). Hyaenodon is the odd one: its mesh is `hyaenodon.3dn` but its skin is
`hyaenodon_model.tga`, so the texture lookup tries the plain name and then the `_model` one. The five slot into the Ice Age ladder where the PC ten leave room: 15 and 12 sit with
the Smilodon and Megaloceros, and 19, 20 and 23 between the 18-point Mammoth and the 25-point
Bear and Yeti.

Dinosaur Hunter's eight released exclusives are in too: Amargasaurus, Carnotaurus, Coelophysis,
Gigantoraptor, Iguanodon, Oviraptor, Troodon and Utahraptor. Its sheets still print
`Score: %d`, so those points are the port's. The port's danger classes are what drive run speed,
health and aggression (`Behaviour::of`, `Animal::new`), so each animal is placed by its class and
its mass against the PC and Ice Age ladders rather than by a formula the originals never used:
the harmless eight-tonne Amargasaurus at 8, Coelophysis at 6 and Iguanodon at 11 among the
wounded-dangerous animals, and the pack hunters rising with size — Oviraptor 14, Troodon 16,
Gigantoraptor 18, Utahraptor 21 — to Carnotaurus at 24, level with the T-Rex and below only the
Ice Age Bear and Yeti at 25. Their meshes, clips and 256-pixel skins load from `carnivores HD.apk`
(1,508-2,042 triangles, 7-11 clips each). The ninth, the unreleased Dilophosaurus, shipped as a
model and eleven clips but with no stat sheet at all. The real animal was 6-7 m long and about
400 kg, lightly built, with a pair of bony crests; the film's frill and venom have no fossil
evidence. The port gives it meat, extremely dangerous, 0.4 t and 15 points, among the smaller
apex hunters rather than the three-tonne ones.

**The PSP minis ISO is the 1.00 launch build, and has no Laser Rifle.** The US package
(`NPUZ-00118`) is a PSP ISO whose `PSP_GAME/USRDIR/data.pak` is a 20-entry Tatem archive: a
`u32` count, then 140-byte records of a 128-byte name, size and offset. Its content is the five
Carnivores 2 maps under their mobile names — Delphaeus Hills, Fort Ciskin, Vengar Fjords, Manya
Jungle and Mount Ravan — nine huntable dinosaurs (Allosaurus, Ankylosaurus, Ceratosaurus,
Chasmosaurus, Parasaurolophus, Spinosaurus, Stegosaurus, T. rex and Velociraptor), the six
ambients (Moschops, Gallimimus, Dimorphodon, Pteranodon, Dimetrodon, Brachiosaurus), and six
weapons: pistol, shotgun, double-barrel, X-Bow, rifle and sniper. There is no `laser` string or
model anywhere in the archive or the executables. That is expected: the Laser Rifle was added in
the September 2011 minis update, and this `data.pak` is dated 15 July 2010 with `APP_VER 01.00`.
The same applies to Pachycephalosaurus and Ravaren's Bridge (added in 1.2) and Nibelungen
Paradise (2013); none are in this build. The PSP maps are remakes of the five Carnivores 2
islands rather than new islands, and every species in the archive is already in the port, so the
ISO carries no exclusive map or dinosaur. Its `.man_psp` map files and `.dat_psp` character
containers are extractable, but decoding the mobile terrain and object layout is a separate job.

**A hunter starts with a career.** The PC games opened every island, animal and weapon from the
first launch; the phones' games are the only ones that charged, and their prices are compiled
into the APK — the strings file carries `STR_CREDITS`, `STR_COST` and `STR_LICENSE_COST`, and
nothing readable behind them. The port keeps an account in `saves/profile.sav`: a new hunter has
Carnivores' first island, its easiest animal and the shotgun, which the manual says "any hunter
can use", and every other island, quarry and weapon is a licence bought from the hunt screen. A
trophy pays ten credits a point — a duckbill 50, a clean T-Rex 240 — and the account panel shows
the balance while every row the account does not hold is dimmed under its price, the click that
would have chosen it buying it when the balance covers the cost. Islands climb with the game they
came from and the grade their manual gives them: Carnivores' tour runs 100 to 300, the Carnivores
2 islands 200 to 600, and Ice Age's 300 to 900. The two Carnivores 2 and Ice Age lists have no
grades in the files, so they rank by their place in their game's own list. Species are priced by
the points they pay and the danger they carry (Parasaurolophus 100 up to 1,440 for the T-Rex),
and weapons by how hard they hit (X-Bow 173, sniper 750, the two handguns 97). The account counts
the hunts flown as well.

Watched in game: a seeded 900-credit account bought Basmachee Rocks (100), the Stegosaurus (140)
and the 9 mm pistol (97), leaving 563, and a 12-point payout took it to 683 while
`saves/profile.sav` kept the three licences and the total earned. The screen showed the balance
in the ACCOUNT panel, a price on every locked row and none on the licensed three.

**Ice Age's own animals.** The ice maps had no animals of their own: the port read their
terrain and then hunted Carnivores 1 and 2 species on it. Its ten quarries are in now —
Brontotherium, Wild Boar, Wolf, Woolly Rhinoceros, Diatryma, Megaloceros, Smilodon, Mammoth,
Bear and Yeti — taken from `HUNTDAT/Bronto.car` and its nine neighbours, with every line of
their sheets kept: "length 5-8 meters", "up to 4 tonns", "plants", and the points, 5 for the
brontothere up to 25 for the bear and the yeti. The wording of the danger lines drives the
behaviour as it always has: the four "dangerous if wounded" grazers turn on a hunter who hurts
them, the predators charge. The armoury of quarries is 21 now, with the six island ambients
moved to the end of the list; the ten models parse at 850 to 1,010 triangles and 1.36 to 4.67
metres tall, seven to nine clips each, and the licence curve prices them by their own points and
danger, 200 credits for a brontothere to 1,500 for a bear or a yeti.

**The phone's revolver.** Ice Age's phone build ships a weapon its PC release never had: no file
in `HUNTDAT/WEAPONS` names a revolver, and its own shop lists six guns, none of them this one.
It is a real model with its own texture and four clips, so the port reads it out of the APK the
way it reads the mobile animals: `revolver.3dn` (634 vertices, 1,158 faces), `revolver.crt` — a
`u16` width and height, a byte naming the texel format (`0x20` RGBA8, `0x18` RGB8) and then the
texels, 512 × 512 here — and `revolver_up`, `_fire`, `_down`, `_reload` with the four WAVs its
`.cat` lists. `mobile.rs` builds it into the port's own model type, `weapon.rs` gives it the
clips' own timings (0.47 s up, 0.67 s to fire, 0.40 s down), and the view model plays those
three phases; its sounds are added as in-memory sources, since they live in the APK and not in
`assets/`. Watched in hand on McRath Island: the revolver comes up at the sight line with the
hand that holds it, six rounds in the counter, against snow and pines. The scale and offset are
the port's own, picked by eye for a model the phone draws in its own projection.

**No laser.** Neither APK carries one: no model, no sound, no clip, and no string in the shop
files of either game — the Ice Age shop's six weapons are its whole list, and the revolver is an
asset its shop never offered.

## 30 November 2026

**The equipment column is both games'.** Carnivores 2's equipment list is camouflage, radar,
cover scent and the double load; Ice Age keeps those and adds a supply drop, and the port had
only three of the four C2 items and nothing of Ice Age's. `content::EQUIPMENT` now carries all
five, with the wording from each game's own `MENU/TXT` (`CAMOFLAG.NFO`, `RADAR.NFO`,
`SCENT.NFO`, `DOUBLE.NFO`, and Ice Age's `resupply.NFO`), and the account panel lists them all.

Radar is the one that does something on screen: packed, it costs 30% of the hunt's points and
the area map shows the species being hunted as dots — `RadarMode`'s green dots on a Carnivores 2
island, red on an Ice Age one, since each game's `RADAR.NFO` colours them the other way round
from its hunter marker. The dots live in the map's picture window and are rebuilt with it.

The supply drop is Ice Age's own: `G` calls the transport once per hunt, it crosses to a spot a
few metres ahead of the hunter, lowers `Bag1.car` out from under itself and leaves. Walking over
the bag fills every packed weapon's clip, doubled if the double load is packed too. The
transport's state machine grew a `Drop` phase and its queue grew a task that has no carcass
behind it, so a hunt can call it for a body or for ammunition.

Watched in game: the setup screen with all five accessories and radar + supply drop + double
load ticked (`x0.70`, `3 accessories` in the footer), the map with the hunted Parasaurolophus
as green dots and the hunter ringed in red-dotted green, and a drop called from the hunt — the
hull arriving ninety metres out, the bag landing, and a sniper clip going 5 back to 6 when the
hunter walked over it.

**A hunt carries several weapons.** The console's weapons column is a list you tick, not a
pick-one, and a hunter could carry a pistol for the brush and a rifle for the ridge; the port
had one weapon per hunt. `HuntSelection` now holds a packed set, the row ticked last is the
one that comes up first, and the last packed weapon cannot be unticked. Every packed weapon
keeps its own clip (`HuntSession.ammo` went from one count to one per armoury entry), so
putting the rifle away and coming back to it finds the rounds still in it, and a double load
doubles each clip. Each gets its own near model at the hunt's start, all hidden; drawing one
only changes which is shown. The number keys draw a packed weapon in the armoury's order —
`1` is the top of the weapons column — a weapon already up comes down first and the next rises
when the holster animation ends, and an empty weapon will not come up. The HUD's ammo strip
swaps to the weapon in hand's own bullets and size, and a trophy records the weapon that
actually made the kill. The setup screen lights every packed row, the first one brighter,
and its footer bar lists the loadout.

Watched with a probe carrying shotgun, sniper and revolver: key 3 drew the sniper scoped,
a shot left 5 in its clip, key 1 lowered it and raised the shotgun with its 6 untouched, key
7 brought up the revolver, and the setup screen showed all three rows lit with `Shotgun +
Sniper Rifle + Revolver` on the bar.

**Scope: the games' behaviour, not a rework of it.** The credits screen used to say the port
would put "deeper animal behaviour, real ballistics and multiplayer" on top of the planet. The
first two are set aside: they change how a hunt plays, and the point of the port is that a hunt
plays the way the originals did. Nothing was implemented, so nothing was removed — the credits
text now reads as it should, and `TODO.md` records the idea and the way back in (an
off-by-default switch per overhaul, next to the field-of-view option, should they return).

**The sky is the port's own.** Until now each island carried its original sky: the area's
256×256 cloud sheet was averaged into a haze colour that tinted the hunt's dome, and the menus
and the lodge drew the sheet itself as a cubemap. The dome's colours came from a table of eight
hours, hand-picked to sit on top of that sheet's palette, which meant the clock could only ever
move along an authored path and every area looked like its original art rather than like the
hour it was hunted in. Both are gone. `Climate::palette` now works the colours out from the sun's
elevation: a blue zenith by day, a haze that warms into an afterglow on the sun's side as it
sets, a horizon that stays cool on the far side, an amber sun near the ground, a navy night.
Weather only has to grey that and fill the clouds in.

The shader was rebuilt to match: a gradient curved so the change crowds towards the horizon, a
horizon band that leans towards the sun, sun and moon discs of real angular size with their
halos, stars on a spherical grid that fade out through twilight, and two sheets of cloud at
1,250 m and 2,700 m — projected in perspective, drifted by the wind the dials show, with a
sampled shadow for their shaded sides and a silver rim towards the sun. A little ordered noise
on the output keeps an 8-bit target from banding a sky this smooth.

The dome is now hung on every 3D view — a hunt, the menu backdrop, the trophy lodge — so the
port has one sky everywhere, and the haze follows it: the camera's distance fog, the ground
shader's fade and the sea's haze are repainted from the sky's horizon every frame, so a night
hunt no longer fades into the daylight its area spawned in. Watched in game at 09:30, 17:54,
21:30 and 06:06 — clear blue noon with a sun and cumulus, a violet dusk with a burning west, a
starry night with the moon and dark cloud silhouettes, an orange dawn with the last stars going
out — and through a rain front and a storm.

**The kill card is the port's own.** The trophy card had been the console's `TROPHY_G.TGA`
nine-sliced into a widescreen frame, and it printed every number the hunt computes: danger
rating, the score before modifiers, head hits, the tranquilizer's quarter, each accessory's
cut and whether the transport was coming. The bitmap is painted for a 480-line screen, so
stretched to 720 it read as blur. The card is now drawn instead of blitted — a dark stone
face inside a lit band behind a two-pixel edge, all flat UI nodes with the bevel made by a
one-pixel groove, so it stays crisp at any window size — and it prints exactly what
`DrawTrophyText` prints: name, weight (the console's `Mass * scale * scale`), weapon and
score, range of kill, date and time, in the console's grey labels and cyan values. The
hunt still records the rest; the trophy room's card, which used the same table, now prints
the same five lines on the same plaque.

**The transport collects a kill cleanly.** Three separate faults made the pickup look
broken. The hull held the altitude it started with, so a kill across a valley was
flown through the ridge and a kill on a rise had it skimming; it now walks its height
after the ground beneath it. The winch ran its whole clip, and that clip pays the
platform 7 m down its chains — more than the hull is high — so the magnet ended nine
metres underground; the clip is now measured off the corners `SHIP2A.CAR` actually moves and
stops where the platform's underside meets the body, a fifth of its travel. The body
was hung from a guessed hook height that matched neither end of the winch, which is
why it floated beside the magnet line; the platform's measured underside is the
pickup point now, and the body rides glued to it and follows the hull home.

**Bodies stop sinking.** A dying animal rolled about its feet, which swings it onto
one flank and buries half of it. The topple now lifts the model by the drop of its
lowest corner at the angle it has reached, so that corner stays on the ground all the
way over. The same measurement is why the magnet and the body agree: both are placed
from the model's own bounds rather than from a constant that only suited one animal.
Watched in game on a small animal and on a Parasaurolophus: the corpse lies on the
sand, the platform stays clear of it, and the body hangs under the magnet and leaves
with the hull.

## 30 November 2026

**The port is now called Turan Choks.** `OpenCarnivores` turned out to be Rexhunter99's C++
port from 2020, so the project takes its name from the series instead: Turan Choks is the
captain of the survey ship that found the hunting planet, and the first island of the first
game is named after him. The crate, the executable, the window title, the credits line and
the trophy save header all carry the new name; the save reader skips its header, so trophy
rooms written under the old name still load.

**Releases are a self-contained folder, and the repository stays code only.** The data was
already out of git, which keeps every file far below GitHub's 100 MB per-file limit and the
clone at a few megabytes. A release is the other half of that: `package.bat` assembles
`dist/TuranChoks/` with the executable, the port's assets and the three games' data under
`data/c1`, `data/c2` and `data/ia`, then zips it. The game looks for `data/<game>/HUNTDAT`
beside itself before falling back to the retail folders, so the packaged folder runs on a
machine that has never had a Carnivores install, and a mod's own data tree can sit in the
same place.

## 30 November 2026

**The hunt takes a gamepad.** The port had mouse and keyboard only. A controller now drives
the same hunt alongside them: the left stick walks and keeps its analog travel (a keyboard is
all or nothing), the right stick looks without needing the right button held, the left trigger
slows the turn for a careful shot, and the triggers, face buttons, shoulders, D-pad and Start
map onto fire, jump, crouch, holster, binoculars, calls, the area map and pause.

A stick cannot hold a crosshair as still as a mouse, so a shot pulled on the right trigger is
bent towards the animal nearest the line of sight, inside a 2° cone and 150 m, by 45% of the
angle. Nothing outside that cone is touched, and a mouse shot is never adjusted at all. The
cone and the deadzone are unit-tested; the pad itself has not been tried on hardware yet.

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

Precipitation was a quad held inside the near plane, with streaks and flakes painted into it in
screen space. That is gone: it read as a sheet in front of the lens, every drop moved at the
same screen speed and nothing had parallax. `src/game/precip.rs` now keeps real drops and flakes
in the world around the hunter, wrapped into a box so the fall always fills the view. The sea's glint moved with the sun too: `WaterParams` now carries the light direction and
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
from the games' `Mass` tables (now in `content::Species`) and its range. The
first pass aimed at 0.86 m instead of `cptr->pos.y + 220` (1.72 m) and traced
against the fallback island's `terrain_height` rather than the loaded
`ActiveTerrain`, so its `TraceLook` could report a hill in front of every animal
and the readout stayed empty. Both are fixed; the `CARNY_SCENARIO=binocular`
scenario now places the hunter 18 m from a ground animal, opens the glasses and
checks that the plate, name and range appear.

The call device is `MakeCall`/`ChangeCall`: `V` shows the selected call's icon
for `ChCallTime` (2.048 s) and cycles on each press while it is up, `C` sounds
it — one of the species' three `CALL%d_A/B/C.WAV` samples at full volume, then
`CallLockTime` holds it for three seconds. A predator's call scatters the
harmless wildlife for ten to fifteen seconds; a call of an animal's own species
turns the calm ones within `ctViewR * 400` towards the hunter, and one of them
answers two to four seconds later. Icons and samples are C2's own, numbered by
its dinosaur table, so the two species only Carnivores carries have no call.

**The ice hunters can call too.** The device's icons and samples were C2's
alone, numbered by C2's dinosaur table, so every Ice Age huntable —
Brontotherium through Yeti — had no icon and called silence: `V` showed an empty
frame and `C` played nothing. Ice Age numbers its own characters `ai` 10 to 19
in its `_RES.TXT` (Wolf 12, Mammoth 17, Yeti 19), so its calls are 1 to 10 as
well, and its files are `Call%d.png` and `call%d_a/b/c.wav` in its own folders
from the apk. Species 11 to 20 now map onto those — call number `species - 10`,
with the path chosen by the game the species belongs to. A unit test walks all
twenty callable species and checks that each icon and all three of its samples
exist, which is the check that would have caught this.

**Ice Age's ambience is the fastest of the three, and that is its own data.**
The report that the ice maps scatter animal sounds too often is the data, not a
fault: the tempo is `rdata[0].RFreq` from the area RSC, played as
`RFreq * (0.5 + rRand(1))` seconds per zone exactly as `Hunt.cpp` does it.
Measured with a temporary probe against the installed HUNTDAT: the first
island's first bed asks for 15 s (7.5 to 22.5 s between scatters), C2's for 5 s
(2.5 to 7.5), Ice Age's for 4 s (2 to 6), and Ice Age carries those four-second
pools in four of its eight zones. The zone map itself is right — area 1 reads
512 × 512 cells with 8 zones against its 8 beds — so the port is scattering at
the original's rate. Slowing it means a floor on `Zone::every` in
`ambience.rs`; it is a mix choice, not a repair.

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

## 1 December 2026 — a fall that behaves like weather

Studying how [bevy_elements](https://github.com/bevy-coven/bevy_elements) builds its
precipitation and clouds (its published notes describe Marshall–Palmer drop sizes, Atlas–Ulbrich
fall speeds, ground splashes and cumulus carved out of stratus) gave three ideas worth having.
None of its code was copied: the systems here are this port's own, and the crate is credited in
`README.md` as the source of the approach.

**Every drop was the same drop.** Rain fell at one speed with one streak length, so a downpour
read as a curtain of identical dashes. Each drop now takes its own diameter from Marshall and
Palmer's exponential distribution at ten millimetres an hour (mostly fine drops, a few fat ones)
and its own terminal velocity from Atlas and Ulbrich's curve — nine metres a second for a
five-millimetre drop, two for a half-millimetre one. The streak is a motion blur, so its length
and thickness follow that speed, and a fine drop is carried further across by the wind than a
heavy one, which leans a squall's near rain at a different angle from its far rain. Snow's
crystals are drawn with a log-normal size spread and each falls and sways at its own rate.

**The ground was never actually rained on.** A drop that met the terrain now leaves a ring: a
pool of 192 flat quads, reused round-robin, that spreads and fades over three tenths of a
second, with a thick rim because a splash is seen at ten degrees off the ground. Before this,
rain fell through hills and the ground under the hunter never answered the sky.

**Clouds were one kind of cloud.** The dome thresholded one noise field, so a fair-weather sky
and a frontal deck had the same shape. Fair weather now builds cumulus — separate blobs with a
finer octave carved into their edges for cauliflower tops, lit from the crown — while a front
flattens into stratus: a smooth sheet with no gaps. `params.air.y` (how far the weather has gone
from clear to storm) and the coverage pick between them, so the same shader paints both.

**Costs.** The material alphas are only uploaded when they change rather than every frame, the
particle loops skip every hidden drop before touching it, the splash pool allocates nothing, and
terrain height is only sampled for the drops that are actually falling (8 000 bilinear taps a
frame, a few tenths of a millisecond). The fall is still two instanced draw calls, the splashes a
third.

Checked in `weather` and `blizzard`: the storm's deck reads as stratus, the hunt's sky as cumulus,
snow carries its size spread, and the rings were confirmed sitting on the hillside (a thirty-second
lifetime test) before the three-tenths-of-a-second target was put back.

## 1 December 2026 — the vane turns, the clouds cross, the revolver gets a picture

**The wind indicator never turned.** `dials::update` rotated the vane by the heading the island
opened the hunt with, plus the originals' own `Wind.alpha += siRand(16) / 4096` step — a random walk
of a few degrees a minute, which reads as a frozen needle. The world's wind had long since moved on:
`Climate` keeps the one vector the rain, the snow, the clouds and the animals' scent all read, and it
veers either side of the dials' heading as the weather breathes. The vane now reads
`climate.wind_heading()`, so it turns with the wind the hunter actually feels — which is what
`RenderNearModel(WindModel, ..., CameraAlpha - Wind.alpha, 0)` does in the originals, where
`Wind.alpha` is the only wind there is. The climate's slow veer terms were also shortened (periods of
about 180 s and 70 s, against 300 s and 120 s): a hunt's wind now visibly shifts inside a minute,
with the originals' random walk riding on top of it.

**The clouds were crossing at the ground wind's rate.** They move in their own metres, so a deck
takes about a minute to travel its own width at ten metres a second — correct, and almost invisible
from underneath. The dome now stretches the drift threefold (`sky::CLOUD_DRIFT`) while the shadows on
the ground keep the surface rate they should have. Every island still shares one procedural sky
shape; matching the originals' per-area sky art is written up in `TODO.md`.

**The revolver's picture and ammunition.** The phone's gun has no painting in any of the three
games' menus, so its frame was left empty rather than borrowing the pistol's. It now has a picture of
its own — a revolver on the same olive plate as the other six — and `armoury::has_photo` is true for
it again. It is the port's own artwork, not a painting from the games, and it is the one asset here
worth redoing from the phone's `revolver.3dn` in a proper render. Its ammo strip was drawing shotgun
shells (it shares nothing with a shotgun): it now uses the pistol's cartridge, `BULLET1.TGA`. The
strip also stops at the gun's own load, which is what the console draws — `ShotsLeft` pictures, no
longer than `Shots` — so the double barrel shows the two shells in it rather than all six it carries,
and a hair of slack in the row width stops a full magazine wrapping its last round onto a row of its
own.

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

**Five faults a playthrough turned up, fixed.** The foot plates sat under the frame's corner
bolts: they are inset forty pixels now, clear of them. The selection lists took two clicks because
one observer on each panel worked out which row had been hit from the pointer's coordinates; every
row now answers its own `PointerClick`, so the first click chooses. A flier that was shot used to
die in the air — the body's resting point is put on the terrain now, so it drops and the death clip
plays out on the ground. The shotgun was the starter weapon before the pistol took over, so an
older save held it without ever buying it: profiles carry a version now, and a save from before
version 2 loses that free licence. And the improved-weapons pack's skins were placed by hand and
sat too close to the eye, with the arms filling the screen and the gun a speck at the horizon; each
skin's near model is now scaled and offset to the bbox of the classic model it sits over, so the
arms and the hold match what the armoury draws.

**The data packs screen reads like the hunt console.** The catalogue runs down a scrollable column
on the left, and the pack the row points at fills the right: its name, author, licence, summary,
what it adds (its weapon skins by armoury name, and any gun it brings with its rounds and power),
how the port handles it — skins over the classic near models, new guns as armoury entries, every
file read out of `packs/<id>.zip` — the mod's source, and the plate that fetches or removes it.
A pack that arrives while the screen is open updates its row and its panel without a reload.

**A loading screen before every hunt.** Pressing HUNT now goes to `Screen::Loading` first: a black
screen with the Tyrannosaurus in its own `Tx_run1` clip, looping, lit by two directional lights and
a fill that rides with the camera, while a line of hints travels across the top. The game's own
camera is moved into place and the clear colour goes black for it; the screen is torn down when the
hunt opens. The hunt then starts held: `HuntSession::intro` stops the look and the walk at the
spawn, the Tyrannosaurus' `Scream-6` plays out of its CAR as the roar, and a plate at the bottom
reads "Press space to start the hunt" until it is pressed.

**The packs are gone, and the sea and sky are redone.** Both data packs were withdrawn, and with
them the whole skin system: a pack no longer repaints a gun the port already ships, because every
skin it offered broke the sight line, the alignment or the animation of the model underneath it.
`Skin`, `SkinOffer`, the profile's per-gun `skins` slots and the hunt console's SKIN switch are
gone; profiles save version 3 and a version-2 save's skins line is simply ignored. The catalogue
now takes only guns of a pack's own (`[<id>:weapon]`), and it ships empty. The phone's revolver was
being covered by one of those skins, which is why it still came up as a pistol: with the pack gone
it is the phones' own `revolver.3dn` again, watched in hand on the coast. A pack's CAR is parsed
behind a catch now, so a file the reader chokes on warns and leaves the gun out instead of killing
the game.

The data packs screen was rebuilt on the hunt console's own plate: the same olive frame and corner
bolts, the catalogue down the left, and the pack's title, facts, summary, additions, port note and
source on the right in a pane that scrolls between the title and the buttons — a long dossier can no
longer push the GET PACK or the BACK plate off the panel, which is what was cutting the layout and
leaving the screen without a way out. The old screen's near-black margin is gone with it. With no
pack catalogued the screen says so on both sides. The main menu's DATA PACKS entry is no longer live
text on a blank plate: "DATA PACKS" is baked into `ui/buttons/packs.png` and `packs_on.png` in the
same rose-tan carved lettering and hard shadow as the originals' plates.

The menu backdrop was picking the Archaeopteryx as its animal: Ice Age's glider had never been added
to `content::is_flier`, so a creature with only wing-beat clips stood on the ground and flapped its
way about. All three fliers are excluded now.

On the hunt console the DAWN / DAY / NIGHT switches and the Tranquilizer and Observer Mode switches
sit on raised plates cut into the strip instead of bare text tabs, lit and lifted while they are on.
The lists also end above their foot strip, so the last row of a long column (the weapons list, once a
pack added a ninth gun) can be scrolled to; the wheel now scrolls the focused column whenever the
pointer is not over a list, instead of only the slot directly under it.

**Water and clouds.** The sea shader was rewritten: five directional wave trains give the surface an
analytic slope, the sun a tight glitter and a broad sheen, the body colour absorbs red with depth,
the sky (fed from the climate palette) reflects at grazing angles, and foam breaks along the shore.
Wave detail fades with distance so the far sea does not shimmer. The sky's two cloud sheets now ride
the wind at different speeds with a slow cross-wind, and the noise field itself evolves with the
clock instead of sliding past like a painted sheet; the drift also stops wrapping at a kilometre,
which used to snap every cloud across the sky at once.

**Calls answer from where the animal stands.** The hunter's camera carries a `SpatialListener`, and
an answering animal's sample is spawned at its own position with a distance gain, so a reply comes
from the right direction and fades with distance instead of arriving at the hunter's boots. The
hunter's own call still plays at the device.

All of this was checked with a temporary env-gated screenshot probe (since removed): the menu, the
data packs screen with a long test entry and with an empty catalogue, the hunt console, and a hunt on
Fera's coast carrying the revolver, which also showed the new sea and sky. `cargo build` is clean and
`cargo test` passes (2 + 0 + 3).

**Ambience scatters one sound at a time again.** The first island's roars were firing every few
seconds because `ambience.rs` gave every entry of an area's `RandSound` table its own timer: AREA1's
first zone lists eight sounds, so eight emitters ran in parallel, each rolled from its own `RFreq`.
`Hunt.cpp` keeps a single scatter timer per zone, rolls it from the first entry's `RFreq` alone,
and picks one entry at random from the pool when it fires:

```c
RndTime = (rdata[0].RFreq / 2 + rRand(rdata[0].RFreq)) * 1000;
int rr = rand() % RSFXCount;
AddVoice3dv(RandSound[rdata[rr].RNumber], CameraX + siRand(4096), ...);
```

The port now does the same: one wait per zone, seeded between half and all of the first entry's
fifteen seconds, a uniform pick from the zone's entries, that entry's own volume, and the voice
placed around the hunter — up to 16 m either side and above, barely at all in depth — instead of
at the microphone, so a scatter has a direction now that the camera carries a `SpatialListener`.
On the first island that is one ambient sound every seven to fifteen seconds, and a given roar
roughly once a minute rather than eight sounds every couple of seconds. The animal calls the
hunter makes himself are untouched: they still answer from the animal that answers them.

**Play-test pass: the revolver, the second pistol, the loading hold, fliers.** The revolver crash was
the phone's own sounds: Ice Age's APK stores every weapon clip as 4-bit IMA ADPCM (`fmt` tag `0x11`),
and `bevy_audio` unwraps its decoder's result inside a task pool, so the first shot took the whole
game down with `UnrecognizedFormat`. `mobile.rs` now unpacks IMA ADPCM to 16-bit PCM itself and hands
the backend a WAV it can read, leaving a clip it cannot decode silent instead of fatal; six shots from
the revolver were fired through the real hunt path with no crash. `play_gun` also refuses an empty
sound path, and `viewmodel::animate` no longer indexes the armoury table with an entry a pack may have
removed mid-hunt.

Ice Age's pistol left the armoury. It was Carnivores 2's pistol rig repainted — the same 460 vertices
and four clips — so listing it beside the 9 mm put two pistols in the weapons column. The armoury is
seven guns now, the phone's revolver moved into the vacant index, and both saves migrate: a profile
reads version 4 and moves the old revolver licence down while folding the Ice Age pistol's into the
9 mm's, and a trophy room's header reads 2 and remaps its weapon numbers the same way.

The loading screen holds until space, as it should: the reel no longer leaves on a timer. The camera
keeps circling the running Tyrannosaurus (0.28 rad/s) while the hints scroll, the line under it turns
from LOADING to PRESS SPACE, and the animal's own roar plays as the hunt opens. That made the hunt's
own "press space to start" plate redundant, so it and its `HuntSession::intro` gate are gone; there is
one press, one roar, and the hunter is in the world.

A shot flier now drops out of the sky instead of being snapped to the ground: its body falls under
gravity, turns over as it goes, and is despawned on landing or after 1.6 s. It leaves no corpse, which
is what the originals did with an animal that only ever carries wing-beat clips.

The data packs screen was rebuilt around its empty state: with nothing catalogued there is no empty
column beside the message at all — the panel takes the body, the title and kicker clear the corner
bolts, the foot line stops repeating the catalogue's own sentence, and both buttons are cut to the
same plate. The bug behind the earlier mess was an unparented UI node: the catalogue column was
spawned but not attached when the list was empty, and Bevy laid it out across the whole window.

**The revolver's picture.** Ice Age's pistol is gone from the armoury, but `ui/weapon/6.png` is still
that pistol's painting, so the Revolver row was showing the wrong gun — exactly the confusion the
deletion was meant to end. There is no painting of the phone's revolver in any of the three games'
menus, so the port leaves its frame empty instead of borrowing one: `armoury::has_photo` is false for
a phone gun (and for a pack's gun), and `hunt_setup` hides the photo image while keeping the frame.
Checked on the console with the revolver selected: the panel shows its name and dossier over an empty
dark plate.

**The transport, from a play test.** The carcass hung a body-length under the magnet because the
winch paid out to `Animal::height`, the model's *standing* height, while a body is drawn in its death
pose — usually flat on its side. `ship::posed_top` now reads the highest vertex of the mesh that is
actually drawn this frame, and both the hover height and the winch use it, so the corpse's back meets
the platform's underside. The `ship` scenario photographs the hoist to show it: hull at 18.7 m, the
magnet's underside at 8.37 m, and the body's posed top at 0.66 m above its origin with the body at
7.71 m, which is the platform exactly. The jet also arrived at the hunter's shoulder the instant a
carcass dropped: `audio::SHIP_RANGE` was 340 m while a hull is dispatched about 127 m out, so the
dispatch cue was starting at 0.42 gain. The range is 190 m and the cue is at 0.55, which leaves it
near silence until the hull is closing.

**Water's edge, snow and splashes.** The sea's mask is one byte a cell and the shader thresholded it at
0.5, so the shoreline was a staircase on the 2 m grid. It now takes the filtered value as a fraction
and fades the surface out across it — alpha is multiplied by `smoothstep(0.18, 0.62, mask)` after the
fog term, so the fog cannot keep the last water cell opaque — and the sheet meets the bank instead of
being cut along the cells. A new `water` scenario stands on the first shoreline it finds to check it.
Snow can no longer fall anywhere but an Ice Age island: `Climate::snow` returns zero outside the
glacial regime, so a stale field or a forced weather cannot put flakes over a larch forest. The rings
that followed the fall were the splash pool answering every drop that met the ground, on grass and
under snow alike; a ring is now only spawned where `is_water` holds, and it is smaller (0.14 m, growing
0.42), shorter (0.24 s) and fainter (0.26 alpha) than the puddle it used to leave.

**The hunter's feet and his gun.** Crouching halved the eye and nothing else, so a crouched stalk moved
at the full 2.4 m/s walk; it is now `CROUCH_SPEED`, 1.2 m/s. Footfalls went missing on hills because
`move` called the hunter airborne whenever the ground dropped under him by any amount — which it does
every frame on a crest or a downhill — and `footsteps` returns early in the air. A drop of up to 0.5 m
is now a step down: the eye follows the slope and stays grounded. The muzzle smoke was parented to the
camera with a camera-space drift, so it rode the hunter's head and read as painted on the lens; it is
spawned now at the bore's world point and billboards towards the eye each frame, so a curl hangs where
the shot went off while the hunter walks out of it.

**The transport keeps you waiting five seconds, and the jet fades in.** Neither original delays the
ship: `AddShipTask` queues the carcass and `AnimateShip` calls `InitShip` on the next frame, so a hull
is already ninety metres out while the body is still falling, and the whole lift is over inside half a
minute. Ten seconds of that is the body dropping and the pilot's "coordinates received"; from the
hunter's side the transport simply appears. The port gives a call a wait — `ship::CALL_DELAY`, five
seconds, counted from the kill rather than from the front of the queue, so two bodies dropped in a row
are each served five seconds after their own shot. The pilot still answers at once, and that answer
moved out of `dispatch` into the queue's first frame, where the original plays it (`AddVoicev` in
`AddShipTask`), because dispatch now only runs when the call sets off. Five seconds is long enough to
hear the answer and finish with the body, and short enough that the engines start while the hunter is
still standing over it.

The jet then comes up gradually. It used to start at whatever `audio::gain` made of its standoff — a
sixth of its level at ninety metres — so the transport was heard the instant it was sent and hardly grew
after that. `audio::SpatialVoice` now carries a `fade_in`, and the transport's is six seconds: the loop
starts silent and swells from there, with the distance falloff carrying it the rest of the way over the
half-minute crossing. The `ship` scenario checks that a kill is acknowledged with no jet running, that
the hull sets off only after the delay, and photographs the magnet and hoist afterwards (hull under way
at 7.8 s, magnet down at 37 s).

**The loading reel reads one hint at a time.** The hints used to be a single string of every line, run
across the top of the screen as a marquee — a ticker rather than something to read, and every tip at
once. The reel now shows one tip, centred, holds it for four seconds and picks another at random,
never the same one twice running; the pick uses its own small xorshift seeded from the clock, so two
hunts do not open on the same line. A `loading` scenario holds the reel and photographs two tips four
and a half seconds apart to show the change. The Tyrannosaurus' roar, which marks the hand-over when
the hunter presses space, plays at half volume now instead of full: it is punctuation, not a jump
scare.

**The master volume reaches the music.** `GlobalVolume` is applied as a voice starts and never to one
already playing, and the port rewrites three kinds of sink itself: the menu theme, the weather beds and
the looping spatial voices (the transport's jet, the ambient scatter). Those writes were absolute, so
the music sat at whatever level it was spawned with while the master slider moved — and, worse,
`music::follow` recomputed it from the MUSIC slider alone, so touching either slider dropped the master
out of the theme. All three now multiply `master_volume` in themselves: the theme spawns silent and is
levelled every frame, the beds are scaled by the master where they are written, and `update_loops`
does the same for the hunt's loops. One-shot voices are unchanged — `GlobalVolume` already covers them
at spawn. A unit test checks the theme's level falls with both sliders and reaches zero at master zero.
**The fall runs in a vertex shader.** Rain and snow were up to seventeen thousand entities, each
carrying a `Mesh3d`, a `Transform` and a `Visibility`, and every one of them was moved and turned
again every frame — 8000 drops in a storm, 9000 flakes in a blizzard, all of it to compute a
position the GPU could compute itself. A drop's place at time t is its start plus its velocity
times t, wrapped into the box around the hunter, so `src/game/precip.rs` now builds one mesh of
quads (one per drop, its seed — index, size, speed, phase — in the vertex colour) and
`assets/shaders/precip.wesl` places each quad, tilts a rain streak along its own velocity, sizes a
flake by its distance, and wraps the column about the eye. The CPU's whole job each frame is one
uniform per kind: the clock, the eye, the wind, how much of the pool to show. That is two draw
calls instead of seventeen thousand submissions, and the rain now falls at the same speed whatever
the frame rate is doing.

The seed rides in the vertex colour because the forward pipeline offers a mesh a fixed set of
attributes and rejects one it does not know: a custom `Vertex_Drop` attribute is in the buffer and
not in the layout, which fails pipeline validation with the shader's `@location(9)` unprovided.
Colour is the one attribute with four floats to spare and nothing else uses it here. The billboard
basis is the camera's, not the streak's, so a quad's winding does not depend on which way the wind
is blowing; the streak is then drawn along the velocity inside that plane. Nothing in the shader
knows where the ground is — a drop below the surface is behind the terrain and hidden by the depth
test — so the foot of the column fades out over a metre and a half and the wrap never shows.

Splashes stay on the CPU, because a ring has to know where the water is. Instead of watching a drop
arrive, `precip::update` probes a handful of landings a second within nine metres of the hunter,
asks `is_water`, and hands a free ring its position; a probe that lands on grass or snow costs a
height lookup and nothing else. The rings age and spread as before.

Verified with `cargo build` (clean) and the `weather`, `blizzard`, `hunt` and `water` scenarios: no
shader or pipeline errors, snow reads as a fall of specks in the blizzard, and full-intensity rain
(snow's column and rain's, forced for the check) draws as wind-slanted streaks that move with the
gust. The `weather` scenario's own storm photograph is taken while its front is still arriving, so
at that moment the fall is nearly empty — that is the scenario's timing, not the shader's.
**The new sniper is a real model, but the old flat sheet is the scope.** The KT addon's
`KT.car` was checked against the rifle the port draws: 1020 faces and 3060 vertices whose bounds
are 4.7 × 4.7 × 7.0, against `WEAPON3.CAR`'s 80 faces lying in a single plane. It is a genuine
mesh, not another picture. What decided it is that the old picture is not a stand-in for a rifle:
it is the scope. `WEAPON3.CAR` is an annulus at 2.04 m from the eye whose hole is 0.119 m across,
and at the optic's three-power magnification that ring is what frames the view — the port has no
other scope plate, and the HUD draws only the cross. A 3D rifle in its place would leave the
scoped hunter looking at an unframed zoom, so the old sheet stays and the addon stays in `mods/`.

**A scoped shot leaves smoke, not a flash.** The bore sits under the scope and the plate's black
ring covers the screen, so a muzzle flare either lands on the frame or, worse, on the far side of
a three-power zoom. `flash::spawn_on_shot` now asks `weapon::scoped` first: through the optic it
skips the core and the wide sheet, and places a handful of small puffs in camera space at the
window's bottom edge — three metres down the view axis, where the plate's depth still masks them —
drifting up into the window with their own grey, their own opacity and no depth bias, so the ring
crops them at the edge of the glass. A second bug fell out of the same work: the sniper's fire clip
throws the whole rifle back, and since the rifle *is* the plate, every shot pulled the scope out of
the view and left a bare three-power zoom for about half a second. With the optic up the clip is
now held on its first frame, so the window stays framed and the shot reads from the smoke and the
report.

**The sniper's report gets a tail.** The complaint was that the rifle sounds weak beside the other
guns, and the samples bear it out: C1's `sniper_1.wav` is 0.35 s at −13.8 dBFS, where the shotgun
runs 0.68 s at −9.7 and the double barrel 0.52 s at −9.8; C2 and Ice Age carry a sniper sample of
their own inside `SNIPER.CAR`, and it measures identically (0.35 s, same RMS), so there is no
fuller take in the games. The report is now played with two delayed copies of itself — 0.18 s later
at 0.35 and 0.42 s later at 0.15 — so a shot off the ridge comes back off the treeline. The samples
are still the originals'; the returns are the port's own addition, like the muzzle blast, and live
in `weapon::echoes` where they can be taken out again.

Verified with `cargo build` (clean) and the new `sniper` scenario, which draws the rifle, photographs
the optic before the shot, then the shot and the curl half a second later: no blast is alive through
the optic, ten puffs are, and the window stays framed throughout. `fire` and `hunt` still pass, so
the unscoped blast, its smoke and the revolver's draw are unchanged.

**A shot flier's fall was cut short.** Fliers are the one body the games leave nothing of: their
models carry only wing beats, so a shot Dimorphodon, Pteranodon or Archaeopteryx falls out of the sky
and is taken away when it lands. The fall is a timer as well as a landing check, and that timer was
1.6 s — shorter than the drop from the heights the fliers work at. A Pteranodon climbs to forty
metres, which is nearly three seconds of falling, so any flier shot above about twelve metres was
despawned in mid-air, a few metres above the ground, at the moment it looked about to land. The stop
is `player::FLIER_FALL`, six seconds now: a net for a body that somehow never reaches the terrain,
not the thing that ends the fall. Bodies come all the way down and go on contact, which is also how
the `flier` scenario reads it — it now drops one from thirty metres, with the camera aimed up at it,
and checks that the body is still in the air 1.6 s into the descent (where it used to disappear) and
gone once it has landed.

**The snow fell like a shaken photograph, and the clouds shivered.** Three faults, all in the new
GPU fall and the sky uniform. `precip.wesl` treated a flake's sway as a *velocity* — a sine of the
clock added to the flake's speed and then multiplied by the seconds since the hunt opened — so the
sideways wander grew without bound: a minute into a storm a flake was crossing tens of metres a
second and wrapping around the eye, which is the teleporting. The sway is a displacement now,
bounded by construction, added to the fall rather than to its speed. The billboard basis was
`normalize(cross(up, to_eye))`, which is NaN for a flake straight overhead, and a flake passing
within arm's reach was drawn at its minimum size, which covers half the screen; between them they
tore the frame with white sheets. The basis falls back to a side vector in the degenerate case and
the nearest 1.2 m of fall fades out. The clouds had the same class of bug: the sky carried the
drift's *length* and walked it along the current wind heading every frame, so the deck jumped
sideways whenever the wind veered — hundreds of metres, after a hunt's worth of drift. The uniform
carries the climate's own drift vector now (x and z), which is the path the deck actually took.

The look changed with it: the billow octave sits at 1.6 rather than 2.9 (finer than that was grain
at a sheet's scale, and grain crawls as the deck moves), the sheets sample at 1/760 and 1/1900
rather than 1/520 and 1/1600 so their lobes read as cloud, their bases are darker against their
tops (crown 0.74 rather than 0.88, the self-shadow 3.6 rather than 2.6), the low sheet keeps its
streaks off the horizon (fading from 3° to 20°), and the deck rides at five times the surface wind
rather than three. A `sky` scenario was added to look at it: a clear sky with cumulus, the same
view two seconds later, then a front.

Verified with `cargo build` (clean) and the `sky`, `blizzard`, `weather` and `hunt` scenarios; the
two clear frames show the same cloud masses moved rather than redrawn. The fall itself was not
watched in motion — the sway, the near fade and the drift are reasoned from the arithmetic and
photographed as stills.

**The scope was cut by the ground.** The near models are drawn with a material `depth_bias`, the way
the originals drew the weapon with the Z buffer off; the bias does not do that job. The scoped
rifle's plate — which is the whole optic, an annulus sitting 2.04 m down the view axis — passes under
the terrain surface as soon as the hunter aims steeply down, because the ground along that ray is
closer than two metres. Bevy's depth bias is in depth-texture units on a reverse-Z float buffer,
where a million units is a ten-thousandth of the range: raising it to −1,000,000 changed nothing,
and the plate was still clipped away at 74° of depression (checked in the `scope` scenario).
The near models have their own camera now. `player::spawn_camera` hangs a second `Camera3d` under
the hunter's — order 1, `ClearColorConfig::None` so it draws over the world image, its own depth
buffer cleared, `RenderLayers` layer 1 — and `viewmodel` puts every near model on that layer.
`player::sync_near_projection` copies the hunter's projection across each frame, so the three-power
optic narrows the plate's lens exactly as it narrows the world's. This is the originals' near pass
done properly: the weapon is depth-tested against itself and never against the island. The hunter's
camera keeps `IsDefaultUiCamera`, or the later camera would have been taken for the default one and
drawn the HUD. Checked with a new `scope` scenario, which draws the rifle and pitches the view down
74° at the hunter's own boots: the plate used to vanish and now frames the ground; the sniper's
smoke still rises inside the window, the revolver's flash still shows at the bore, and the HUD is
where it was.

**The rain was a snowfall with shorter streaks.** The fall's pool was eight thousand drops in a
forty-metre box — a fifth of a drop a cubic metre, which is a drizzle at any raintate — so the
storm's picture showed scattered white flecks whatever the weather dial asked for. It is forty
thousand now, one per cubic metre and about what a downpour holds; the streaks are thinner and
longer (0.0035 of the distance across and 0.030 along, out to 2.2 m, in `precip.wesl`), because a
streak's length is what tells rain from snow at a distance; and the tint is dimmer and cooler
(0.62, 0.68, 0.78) with the fall's opacity down to `0.30 + 0.26 * rain`. At native resolution the
storm is now long slanted streaks crossing the frame rather than flecks, and the `weather`
scenario's log records the fall it photographed (`fall at 1.00 of a storm`) — nothing was still
arriving, `Climate::force` sets every eased value at once, so the thinness was the pool all along.

**A splash on a lake opened under the water.** A ring was placed at whatever the height map
reported under it, and over water that is the lake's or the sea's bed. `water::SeaSurface` keeps the
live sea's per-cell levels — the same cell reading and the same `LIFT` the mesh is built with — and
`precip::update` takes the ring's height from it wherever the terrain says the ground is wet,
falling back to the ground everywhere else. A unit test pins the reading and its clamp at the map's
edge, and the `water` scenario now forces a storm on the shingle it already stands on, so there is a
still of a downpour over the bank and the water beyond it.

**The head bob counted time, not steps.** The original's bob is `sin(RealTime / 80)`, which is one
footfall every 0.5027 s at a walk — and crouching halves the speed while the bob kept the clock's
cadence, so a crouched hunter took twice as many steps per metre. The phase is walked out of the
distance now (`player::step_phase`, `STEP_PERIOD`), at the same cadence a walk had, so a footfall is
a distance and both the bob and the `footsteps` sample that fires on its turn follow the ground the
hunter covers.

**Three small seats put right.** The number keys stopped at `Digit8`, so a pack gun at armoury index
8 — the modding packs' guns go up to nine — could be drawn when the hunt opened and never again once
holstered; `9` and `0` are read now, which is every weapon the armoury can pack. Scenery stood on its
model origin at the height of its cell's centre, which on a slope left a gap under the downhill side
of a rock and cut a trunk into the uphill one: every ground-fitted prop sinks 6 cm, plus up to 12 cm
more on steep ground, while things the map places at a height of their own (a bridge deck, a pier)
keep their y. And the poacher fired with no flash, because the blast was built in camera space on the
hunter's own near model — a man shooting at the hunter with no flash read as a noise coming out of
nowhere. `HuntSession::poacher_blast` carries where his gun went off and `flash::WorldFlash` lays the
same core-and-petal art there as a billboard turned to the hunter, burning for a tenth of a second.

**The split near pass had three tails.** First, the weapon lay across the pause screen: the near
camera draws after the UI's, so anything held when the player paused sat on top of the menu. The
near camera is switched off while the pause or options screen is up (`player::hide_near_camera`),
and a new `pause` scenario photographs exactly that. Second, the muzzle blast: blasts were spawned
into the world pass, and the gun — drawn a pass later — covered them, which is why the rifle
flashed on one shot and not the next, and why the pistol's flare looked misaligned. The blast and
the scoped smoke are on the near layer with the gun now, so their own depth bias settles them
against the barrel exactly as it did before the pass was split. Third, the armoury's pictures were
in the wrong order — the Double-Barrelled entry showed a shotgun and the Rifle showed the double —
so the Rifle had no picture at all. The two files are swapped and every entry shows its own gun.

**The mobile games' compressed textures decode.** The animals the phone games share with the PC
ones ship ETC1 `.pkm` — a format a GLES device uploads without decoding, and one `image` does not
read. `mobile::read_pkm` decodes it directly: the `PKM 10` header (format, width and height big-
endian), then each 64-bit block split into two colour bases in the high half and four two-bit
indices per pixel in the low, with the differential and individual modes and ETC1's eight modifier
tables. `read_texture` now tries TGA, then PKM, then the weapons' `.crt`, so every texture either
mobile game ships is readable. Two unit tests pin the block layout on hand-built blocks, and the
decoder was looked at rather than only hashed: `characters/allo.pkm` comes out as the allosaur's
skin sheet, teeth and claws included.

**The sea answers the wind.** The swell used to be four trains at fixed headings with fixed
amplitudes — a flat calm and a blizzard drew exactly the same water. It reads `Climate`'s wind now:
the trains are turned to run down the wind's heading, and its speed sets how short and steep they
get. A calm is one long low swell; a gale stacks chop on it, and the crests tear white above about
five metres a second. The night shot the sea had never been looked at in found it glowing a daytime
blue, because `unlit` water is all shader and every colour in it was a daylight one; the daylight
factor now scales the body, the reflection and the foam, so the lake is nearly black at half past
midnight and unchanged by day.

**The sea has a shape and a shore that runs.** The surface used to be a flat plane with every wave
painted into the normals; nothing moved the silhouette. `WaterMaterial` now overrides the vertex
stage as well as the fragment one (`MaterialExtension::vertex_shader`, both entry points in
`water.wesl`), on a 4 m grid instead of 8: two long swells, about 114 m and 50 m, lift the mesh,
shorten and steepen with the wind, and feed the same analytic slope into the fragment's normal so
the shape and the shading agree. The lift fades out over the last 3 m before the bank, which keeps a
crest from cutting through the shingle; `SeaSurface::height` deliberately stays at the resting
level, so a rain splash still opens on the cell's surface rather than on a passing crest. The
check that it is really displacing, not just compiling, was to enlarge it six times and watch the
lake flood the bank, then turn it back down.

The body colour is the originals' own now. `WaterR/G/B/A` read 10, 38, 46, 10 in all three games,
set once in `Carnivores.cpp`, `C2_Game.cpp` and `CarnivoresIceAge.cpp`; nothing in the map loader
ever touches them, so they were never per-area — every sea the games drew was this same tint. The
port uses those bytes as the shallow colour and derives the deep shade from them. The reflection
follows the reflected ray through the sky instead of returning one colour: horizon haze at grazing
angles, the zenith overhead, with enough of the zenith kept in the horizon mix that a lake does not
turn grey, plus a broad warm lane under the sun.

Foam has a direction now. The cell mask's red channel is the distance to dry land, so the shader
samples it four ways to find the shore gradient, then rolls crests shoreward every six metres,
runs a thin swash up the shingle and back, and breaks the waterline lace with two octaves of value
noise drifting on the wind. The first attempt whitened whole ponds, because the breakers reached
12 m from every bank and this lake is only about thirty metres across; the surf is now confined to
the last five metres and the lace to two, and the lake is blue again with white at its edge. Still
missing: a wake behind anything, white water at rocks (rocks are scenery, not water cells, so the
shader cannot see them), and any real reflection or refraction of what is under the surface.

Checked with `cargo build` (clean), `cargo test` (21 passed), and the `water` scenario's shore,
downpour and midnight stills at 640 px and in a 420 px crop of the lake. The swell itself has only
been seen in stills and in the exaggerated test — not watched in motion.

## 2 December 2026

**The PSP 3.00 build carries the Laser Rifle — ported, then pulled.** The 2013 `Carnivores - Dinosaur Hunter` PSN
package is a 22-entry `data.pak` (against the 1.00 launch build's 20). `characters.dat_psp`
lists fifteen character models and sounds; the new `Laser rifle` title sits at `0xc500`, and
its record after the title is byte-for-byte the `Sniper rifle` record. The model list has no
`laser.3dn` — only `sniper.3dn` — so the minis' laser is the sniper's frame, clips and optic
with a new shot. Its one new sample is `laser_sound_1.wav`, inside an FSB4 bank at `0x389932`;
the sample is PSP VAG ADPCM, 16,632 samples at 11,025 Hz (1.51 s), decoded into
`assets/original/psp/WEAPONS/laser_1.wav` (the same ignored retail-asset folder as the other
gun sounds). The same build adds `pach.dat_psp`
(Pachycephalosaurus, already in the port) and `area6.man_psp`, its sixth map — the Dinosaur
Hunter-only Nibelungen Paradise — whose terrain/object layout is still not ported.

The laser was first ported as an armoury entry appended after any pack guns, with
`weapon::LASER_DATA` (sniper timings, seven rounds, the sniper magazine, draw and holster
samples, and the decoded laser fire). `player::weapon` records where the shot ended, and
`flash::LaserBeam` draws a stretched cylinder from the bore to that point; a laser no longer
draws the powder muzzle flash. That generic beam path stays for a pack's own laser, which is
not the sniper's record. The PSP entry itself was removed on 2 December: its record is the
sniper's, so it was a duplicate gun, not an addition. The old `laser` scenario and the
`target/scenario_laser_beam.png` check went with it.
