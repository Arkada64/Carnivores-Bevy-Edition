# TODO

## Second play-test pass (2 December)

- [x] The Ice Age and phone-only quarry had no portrait in the console's photo bay. Ice Age's own
      `PICS/Dino1..10.TGA` now serve indices 11–20, and the APKs' dinopedia art fills 21–33 on Ice
      Age's `Dino10no` plate. Looked at in the console with `CARNY_SCENARIO=setup`.
- [ ] The `Dino10no` plate has the Yeti embossed into it: behind the phone species it reads as a
      faint silhouette. Replacing those with in-game shots (or a clean plate) would tidy them.
- [ ] Dilophosaurus (index 34) is the only row of the console's 35 still without a picture:
      neither APK carries art for it, so an in-game shot is what it needs.
- [x] `CARNY_SCENARIO=setup` with `CARNY_AREA`/`CARNY_TARGET` exists for looking at portraits; it
      snapped one species per run and did not scroll the dinosaur column to the focused row. The
      console's `scroll` system now brings a newly focused row into view — without it the focus has
      no way onto the screen, since only the wheel and the pointer ever moved a list — and keeps it
      clear of the column's foot strip. Checked at `CARNY_TARGET=0` (no scroll), `20` (Yeti at the
      bottom) and `34` (Dilophosaurus, the list's last row, fully visible and highlighted).
- [x] The double barrel's muzzle flash sat on the rib between its bores. It now alternates between
      the two barrels, one shot each, right barrel first as the gun's front trigger is the right
      barrel's (`viewmodel::bores` reads them off the model's front face, right before left); the
      `reload` scenario photographs both shells — the first still's flare centre sits 18 px right of
      the middle, the second's 18 px left. Seen in stills only.
- [x] Scenario runs played the theme and the island under every check of a change. A
      `CARNY_SCENARIO` run is silent now (`GlobalVolume` zero and the master zeroed); a normal run
      starts at 80 %. Verified by printing the master at startup in both modes, not by listening.

- [x] The double barrel's ammo strip showed only the two shells in its breech, not the twelve the
      hunter carries; it now draws every round carried, a magazine to a row. A wrapping flex row
      could fit one icon fewer than the magazine once the layout rounded the viewport-unit icons,
      which collapsed the strip to a single column at some window sizes; it is a grid of `magazine`
      auto columns now. Checked in the `reload` stills (twelve as six rows of two, ten as five), not
      with the gun in motion in a hunt.
- [x] No muzzle flash showed on a double-barrel shot: the blast was drawn but the solid rib between
      its two bores covered the heart of it, leaving a sliver above the barrels. Lifting it cleared
      the rib but left the burst over the gun instead of in front of it; a pass of its own drew over
      the tips but also through the barrel, so the flash is depth-tested with the gun again and
      pushed out past the tips by a radius and a half with a fifth of a radius of lift. The `reload`
      scenario photographs both shells. Seen only in stills — whether it reads well at speed still
      wants a shot in a hunt.
- [x] A shot ambient's body was cleared after 3.4 s, too fast to walk over and look at the upscaled
      model. It now lies for a minute (`player::AMBIENT_CORPSE_HOLD`); not yet watched in a hunt.

- [x] A phone-only quarry walked tail-first in the menu: the loader negated every mobile clip's Z,
      but most of the phones' characters store their clips in the mesh's own axes. The sign is now
      decided from the rest pose per character (`mobile::align_clips_to_mesh`), which fixes Titanis
      and leaves the three genuinely mirrored quarries as they were. Confirmed by the frame-to-rest
      distances and a unit test; the menu has not been re-watched with Titanis on screen.
- [ ] A straight-edged, translucent patch of ground behind that bird in the same screenshot is not
      identified. It is not the old cell-grid tiling (that fix is in `terrain.wesl`), and eight
      fresh menu backdrops did not show it. Needs the area and roughly where the camera stood.
- [x] The master volume did not lower the music. `GlobalVolume` only applies to a voice as it starts,
      and the theme, the weather beds and the looping spatial voices all rewrite their own sink
      volumes absolutely; each now multiplies `master_volume` in itself, and the theme is levelled
      every frame instead of only when a slider moves.
- [ ] Nothing in the harness can hear anything: the volume fix is checked by the arithmetic (a unit
      test on the theme's level) and by the menu starting cleanly, not by measuring output. A listen
      with the master at 30 % and at 0 % is still worth doing.
- [x] The loading screen showed every hint at once, scrolling: it is one tip, centred, held four
      seconds, then another at random (never the same twice running), seeded from the clock.
- [x] The Tyrannosaurus' roar on "press space to start the hunt" plays at half volume.
- [ ] The roar's 50 % was set by ear on paper, not measured: the clip's peak versus the rest of the
      mix wants a listen in game, and the loading screen's tip text is only seen at two moments.
- [x] The transport left the moment a carcass dropped: neither original waits at all (`AnimateShip`
      calls `InitShip` the frame `AddShipTask` queues the body), so the hull was already ninety metres
      out while the animal was still falling. A call now waits `ship::CALL_DELAY` — sixty seconds,
      counted from the kill — before the hull sets off, while the pilot's "coordinates received"
      still answers at once. The `ship` scenario checks the quiet gap and the delay.
- [ ] Sixty seconds was the length asked for, not measured against anything: with the crossing after
      it (turn, entry, ninety metres) the whole lift now takes about a minute and a half from the
      shot. Worth a play test at the real pace before it is treated as settled.
- [x] The carcass hung a body-length under the magnet: the winch paid out to the model's standing
      height while the body is drawn lying down. `ship::posed_top` reads the highest vertex of the
      drawn mesh, and the hover height and the winch both use it. The `ship` scenario now
      photographs the hoist: the posed top meets the platform's underside exactly.
- [x] The transport's jet was at the hunter's shoulder the instant a kill was called. `SHIP_RANGE`
      drops 340 → 190 m (a hull is dispatched ~127 m out) and the dispatch engine cue 0.9 → 0.55.
- [x] The sea's shoreline was cut on the 2 m cell grid: the mask is now taken as a fraction and the
      surface fades out across it, after the fog term, so the sheet meets the bank.
- [x] Snow only falls on an Ice Age island: `Climate::snow` is zero outside the glacial regime.
- [x] Splash rings only where rain meets water (`is_water`), never on grass or under snow, and much
      subtler: 0.14 m (growing 0.42), 0.24 s, 0.26 alpha.
- [x] Crouching halves the walk: 2.4 → 1.2 m/s (`CROUCH_SPEED`).
- [x] A step down of up to 0.5 m is walked instead of fallen, so footholds survive crests and
      downhills and `footsteps` keeps firing.
- [x] Muzzle smoke is born in the world and billboards from where it was left, instead of riding
      the camera.
- [x] `CARNY_SCENARIO=ship` photographs the hoist, and a `water` scenario stands on the first
      shoreline it finds.
- [ ] The crouch pace and the hill footfalls were not played: no scenario walks a slope or crouches,
      so the change is checked only by the build and by the walk the old scenarios do.
- [x] The step bob ran on the clock, so half the speed meant twice the steps per metre and a
      crouched hunter pattered. Its phase is walked now, at the cadence the original's
      `sin(RealTime / 80)` gave a walk (`player::STEP_PERIOD`), so a step is a distance.
- [x] Rain was drawn as short white dashes that at a distance and in a grey sky passed for snow.
      Three things were wrong at once. The pool was eight thousand drops in a forty-metre box — a
      fifth of a drop a cubic metre, a drizzle however hard it rained — so it is forty thousand
      now, one per cubic metre. The streaks are thinner and longer (`precip.wesl`: 0.0035 of the
      distance across, 0.030 along, out to 2.2 m), because length is how rain is told from snow.
      And the tint went from (0.78, 0.84, 0.92) to (0.62, 0.68, 0.78) with the fall's opacity
      down to 0.30 + 0.26 a storm, so a streak no longer reads as bright as a flake. Checked in a
      native-resolution crop of the storm still: the fall is long slanted streaks, not flecks.
- [x] Rain and snow were simulated on the CPU as up to 17,000 entities with a `Transform` each,
      rewritten every frame. It is one mesh of quads per kind and a vertex shader now; the CPU
      uploads a clock, the eye, the wind and a show count, and probes splashes.
- [x] The `weather` scenario's storm still looked like a nearly empty fall. Nothing was still
      arriving — `Climate::force` puts every eased value where the weather wants it at once, and
      the log now prints `fall at 1.00 of a storm` at the shot — so what the picture caught was
      the fall's own thinness, fixed under the rain entry above.
- [x] Splash rings were placed at the ground height under them, which on a lake or the sea is its
      bed: the ring opened under the sheet where nobody could see it. `water::SeaSurface` keeps the
      live sea's per-cell levels (the same reading and the same lift the mesh is drawn with), and
      `precip::update` asks it wherever the terrain says there is water. A unit test pins the
      reading; the `water` scenario now photographs a downpour on the shingle.
- [x] The new sniper turned out to be a real mesh after all — `mods/upstream/kt-sniper/KT.car`
      is 1020 faces and 7 units deep, against `WEAPON3.CAR`'s 80 flat ones — but the old one stays.
      The flat sheet is not a stand-in for a rifle: it is the scope, an annulus 2.04 m from the
      eye with a 0.119 m hole, and it is the only scope plate in the game. A 3D rifle would leave
      the optic unframed. The pack's licence also grants nothing; see the Modder's Edition entry.
- [x] A scoped shot drew its muzzle blast outside the optic. Through the scope there is no blast
      now, and the bore's smoke is born in camera space at the window's bottom edge and rises into
      it, masked by the plate's ring.
- [x] The sniper's fire clip threw the whole rifle back, and since the rifle is the plate, every
      shot pulled the scope out of the view for about half a second. With the optic up the clip is
      held on its first frame; the window stays framed.
- [x] The sniper's report was the shortest and thinnest in the armoury (0.35 s, −13.8 dBFS, against
      the shotgun's 0.68 s, −9.7). It now comes back twice off the island, from `weapon::echoes`.
- [ ] The echo and the scoped smoke have not been heard or played, only photographed by the new
      `sniper` scenario; the returns' levels and the smoke's thickness want a listen and a hunt.
- [x] Whether the scoped rifle should kick: the originals had no recoil to copy. `TWeapInfo` is
      `Power, Prec, Loud, Rate, Shots, Optic, Fall, TraceC, Reload` — no recoil angle — and nothing
      on firing moves the camera. The weapon's only per-shot motion is its own fire clip, which for
      Carnivores 1's sniper is what threw the plate (the port holds it back for that reason). What
      the originals do have is an idle tremor the port lacks: `wptr->shakel` starts at 0.2 when the
      weapon is drawn, grows by `TimeDt / 10000` a frame to 4, and rolls and yaws the near model by
      `shakel * sin(RealTime / 300) / 200` and `/ 400` — at full warbling about a degree. The clip
      stays held, then: there is no kick to restore.
- [x] The weapon has the originals' idle sway now: `shakel` yaw and pitch, starting nearly still
      and growing over forty seconds, with no roll or translation. `viewmodel::idle_sway` uses half
      the original amplitude so the sight does not visibly leave the camera axis, fades out by a
      walk, and keeps a third of the rotation through the optic. The phone's revolver and pack
      guns have no sway data of their own, so those are held still; a generic sway on the
      hand-tuned revolver threw its sight off.
- [x] The transport's call waited sixty seconds; it now waits five (`ship::CALL_DELAY`), so the
      engines start while the hunter is still over the body.
- [x] The jet no longer starts at its standoff level the instant the hull is sent: `SpatialVoice`
      carries a `fade_in`, and the transport's six-second one brings the loop up from silence while
      the hull crosses, with the distance falloff finishing the swell (`ship::JET_FADE`).
- [ ] The fade and the shorter wait have only been timed by the `ship` scenario (under way at 7.8 s,
      magnet down at 37 s); nobody has listened to the approach yet.
- [x] Ice Age's huntables can be called: the device only knew C2's numbering and folders, so
      Brontotherium through Yeti showed an empty icon and played nothing. Species 11 to 20 now use
      `original/ia/MENU/PICS/Call%d.png` and `original/ia/SOUNDFX/CALLS/call%d_a/b/c.wav`, numbered by
      Ice Age's own `ai` table (call `species - 10`). A unit test checks every callable species' icon
      and three samples exist.
- [ ] Ice Age's ambience scatters every 2-6 s, from its own `RFreq` of 4 s (the first island asks
      for 15 s, C2 for 5); the port reproduces `Hunt.cpp`'s period and its zone map parses. If a hunt
      still wants it calmer, a floor on `Zone::every` in `ambience.rs` is the knob — that is a mix
      choice, not a repair.
- [ ] Nobody has listened to the ice calls on an Ice Age hunt; the test proves the files resolve, not
      that they sound right in the world.
- [x] The snow looked like it was teleporting: its sway was added to the flake's *velocity* and so
      grew with the seconds since the hunt opened, flinging flakes across the box and wrapping them
      about the eye. It is a bounded displacement now. The billboard basis went NaN for a flake
      straight overhead, and a flake at arm's length was drawn at its minimum size and sheeted the
      screen white; the basis has a fallback and the nearest 1.2 m of fall fades.
- [x] The clouds jumped and hung still: the sky carried the drift's *length* and walked it along
      today's wind heading every frame, so a veer moved the deck hundreds of metres at once. The
      uniform passes the climate's own drift vector (x, z) now.
- [x] Cloud look: the billow octave dropped from 2.9 to 1.6 (it was grain, and it crawled), the
      sheets sample larger (1/760 and 1/1900), the bases are darker against the tops, the horizon
      streak zone fades early, and the deck rides at five times the surface wind.
- [ ] The fall and the sky in motion: everything above is reasoned from the arithmetic and checked
      in stills (`sky`, `blizzard`); nobody has watched a blizzard for a minute, which is the only
      test for shakiness.
- [x] The sniper's scope was cut by the ground when aimed steeply down: the plate sits two metres
      down the view axis and the terrain along that ray is closer, so the depth test removed it.
      A material `depth_bias` cannot stand in for the originals' Z-buffer-off near pass (a million
      units changed nothing), so the near models have a second camera of their own now — layer 1,
      its own cleared depth, drawn over the world image with the hunter's projection copied across
      each frame (`player::NearCamera`, `viewmodel::VIEW_LAYER`).
- [x] The armoury's pictures were shuffled: the Double-Barrelled entry showed a shotgun and the
      Rifle showed the double, so the rifle had no picture of its own. The two files were swapped;
      all seven entries now show their own gun (`assets/ui/weapon/0-6.png`, 6 the port's own
      revolver drawing).
- [x] The pause screen had the weapon lying across it. The near pass is a camera that draws after
      the UI's, so anything held when the player paused sat on top of the menu. The near camera is
      switched off while `Pause` is up or `Options` is open (`player::hide_near_camera`), and a new
      `pause` scenario draws the revolver, opens the pause screen and photographs it.
- [x] The muzzle flash went missing or landed wrong after the near pass was split out: blasts were
      left in the world pass, so the gun — drawn a pass later — covered them, which read as a gun
      that sometimes flashed and sometimes did not. The blast and the scoped smoke are drawn on the
      near layer with the gun now, where their own depth bias settles them against the barrel as
      before; the revolver's flare sits at its muzzle again instead of washing the frame.
- [ ] The clouds still look drawn rather than lit: banded sheets with visible repetition, the thing
      complained about twice. A first attempt at Bevy 0.20's volumetric fog (`FogVolume` on a box
      of tiling 3D noise over the island, `VolumetricLight` on the sun, `VolumetricFog` on the
      hunter's camera) was built and reverted: where the box sat, the sky turned solid black, and
      dropping the density tenfold only moved the edge a little, which says the black is the box's
      bounds being drawn rather than fog being lit. What it needs next is the pass in isolation
      before anything else: one small `FogVolume` at eye height with no density texture at all, its
      own `VolumetricFog` camera and nothing else in the scene, then the same again with the sun's
      `VolumetricLight`, to find out whether Bevy's pass renders at all in this build — before
      wrapping the sky in it. The noise generator (tiling value-noise cumulus, flat foot, billowing
      crown) was written and is worth rebuilding from that sketch.
- [x] The new `scope` scenario aims the rifle 74° down at the hunter's boots; the plate frames the
      ground now instead of vanishing. `sniper`, `fire` and `hunt` still pass, the scoped smoke is
      still masked by the ring and the revolver's flash still shows.
- [ ] Nobody has played a hunt with the split near pass yet: the weapon is no longer occluded by the
      world at all (which is the point), so a gun poked through a tree or a rock now draws over it.

## Terrain, quarry and three crates (2 December)

- [x] The ground shader thought a cell was 4 m while the mesh is built at 2 m, so textures sampled
      on the wrong grid and the colour fade printed cell rectangles across the snow. It uses the
      same constant now, the fade divides by a blurred local average instead of the cell's own, and
      neighbouring textures crossfade over a 0.6 m band.
- [x] Scenery, animals and the hunter used the bilinear four-corner height while the mesh splits
      each cell on the diagonal, so props floated over dips. Everything asks `surface_height` now.
- [x] Snow's column is 8 m above the eye instead of 16, so a flurry no longer fills the sky.
- [x] Dinosaurs need no licence; only Ice Age animals are held to Ice Age islands
      (`content::Area::allows_quarry`).
- [x] Dinosaur clips cut rather than blend. `animate_dinos` swapped the clip and reset `phase` in
      one frame, so walk → run, stand → walk, charge, feed, death and the mobile models' calm-clip
      rotation all snapped; the phones' clips start on very different poses, which is why they read
      worst. The outgoing clip still plays and the two poses are mixed over 0.28 s (`previous`,
      `previous_phase`, `blend`, `blend_poses`). Verified per-frame on a live menu and a hunt; the
      fade itself is motion and was not seen on screen.
- [x] The muzzle flash lit the ground in broad daylight. A fixed 1.2 M-lumen point light at the bore
      regardless of the hour ignored the fact that the sun buries a burning charge: the flame reads,
      the ground does not. `Climate::daylight()` now scales it (`flash::powder_light`, squared, so the
      light returns as the sun drops) for the hunter's blast and the poacher's; the flare art is
      untouched. Logged at 09:30 with a clear sky: daylight 1.00, light peak 0.
- [x] The menu camera chased the animal's back: it sat at a fixed spot off `animal.heading` and
      eased both position and rotation, so a sharp turn or a reversal swung the eye round an arc of
      up to twenty metres and lost the dino for a moment, and the first second of the menu had it
      sliding in from a hunt's eye. It now holds the bearing it has and only keeps `follow` metres,
      so a turn in place cannot move it; the first frame is placed outright (three-quarter, over the
      shoulder) and it looks at the chest from wherever it is, with no easing on the turn.
- [x] A phone dinosaur played its walk cycle while standing still — at the main menu most of all,
      where it never moves far. Their `.cat` tables name every clip `<species>_animation_N`, so
      `find_animation("idle")` and `resting_clip` found nothing and `calm_clip` fell through to
      clip 0, which is the walk. Unnamed models now hold `Model::calm_clip`, the clip that moves
      least (`clip_travel`), and rotate through `calm_clips` every seven seconds instead of
      freezing; walking still uses clip 0. `CARNY_MENU_SPECIES` pins the menu's animal for a look.
- [x] The Dinosaur Hunter nine were huntable on Ice Age islands, so the console offered Amargasaurus
      and Iguanodon in the snow as ordinary lit rows. Every mobile-only species is now held to the
      climate it was authored in: Ice Age's ten and its phone-only five on Ice Age islands, Dinosaur
      Hunter's nine off them. The PC species still go anywhere. A locked row reads as it should —
      dimmed, "not on this island", refused on click — on both sides of the line, and the `setup`
      scenario takes its row from `CARNY_TARGET` so a refused row can be photographed.
- [x] Props stood on their model origin at the height of a cell's centre, so on a slope a trunk cut
      into the uphill side and nothing filled the gap under a rock. Every ground-fitted prop sinks
      6 cm now, plus up to 12 cm more where the ground is steep (`rsc::build_props`); things the map
      places at a height of their own — bridge decks, piers — keep their y. The `hunt` still is
      unchanged in framing, the props are simply seated.
- [ ] The baked light map is per cell and applied per vertex, so shading is a flat interpolation
      across two triangles per cell. On a wide, gently lit slope the diagonals can still be read.
- [ ] A steep face still streaks: one ground texture stretched down a cliff, with the crossfade
      running along the cell edges rather than across the face. Triplanar sampling is the fix and
      costs three lookups.
- [ ] The dinosaur column now lists every animal on every island, with "not on this island" left for
      Ice Age animals on Jurassic ground. It could group them by era so the list reads shorter.

- [x] Upscaled scenery sheets, as an experiment: `export_textures` writes an area's model sheets,
      `CARNY_UPSCALED` makes the loader read the upscaled copies back. Ice Age area 1 and Carnivores
      area 1 were run through Real-ESRGAN at 4× and the bark and foliage detail is visibly better.
      Both sets now ship: the sweep's output is `assets/upscaled`, and OPTIONS → TEXTURES switches
      between it and the originals, ORIGINAL by default.
- [x] Model sheets had no mip chain: `Image::new` sets one level, so the sampler's linear mip
      filter never ran and a 4× sheet minified to shimmer where the 256-pixel original did not.
      `dino::textured_image` now builds a chain to a single texel for every model sheet (scenery
      too — `world::textured_image` was a plain-average copy of that loop and now calls it), with a
      block's colour averaged by opacity so a cut-out's clear corner cannot darken it. A test loads
      a real `.CAR` sheet and checks the level count and the mip-major data length.
- [x] Transparent texels carried black: 82% of a scenery sheet is clear and 86% of its
      semi-transparent edge texels are near-black, so any filtering pulled a dark halo around
      fronds and cut-outs — and the mip chain would have spread it. `dino::bleed` now carries the
      nearest solid colour across the sheet (a two-sweep chamfer, so a wide gap fills as surely as
      a narrow one) before the chain is built; alphas are untouched and a solid black texel is left
      alone, since in these sheets that is art rather than the key. On the upscaled Ice Age sheets
      the near-black texels beside visible art fell from 3051 to 9 and from 8289 to 56.
- [ ] The 4× output is 380 MB. 2× (downscale after the upscale) would halve the release with
      little visible loss at the port's view distances; not measured, so not chosen.
- [ ] Ground sheets are not in it yet. They tile once per 2 m cell, so an upscale has to be
      mirror-padded (or run on a 2×2 tiling and cropped) or it leaves a seam at every cell edge.
- [x] Dinosaur `.CAR` sheets are wired: `export_textures car` writes a model's sheets and
      `upscaled::animal` reads them back from `<game>/animal/<stem>`; the sweep ran every huntable
      area, every `.CAR` and the 14 phone-only skins (429 sheets, 378 MB). The near weapon models
      and the HUD art are the same 256-pixel five-bit source and would gain the same way; neither
      is wired.
- [x] The phone-only species' loose sheets are wired: `export_textures sheet` turns their APK
      TGA or `.crt` into a PNG, `upscaled::mobile_animal` reads `mobile/<dh|ia>/animal/<stem>`,
      and the sweep covers all 14 (Dilophosaurus and Titanis load at 1024 pixels).
- [ ] The weapon and HUD sheets, and the menu backdrop's art, are still the originals' 256-pixel
      sheets; `export_textures` reads areas, `.CAR` models and the phone games' loose sheets only.
- [ ] A 4× sheet is sixteen times the memory, and a map load now decodes nineteen 1024-pixel PNGs.
      Fine for scenery on its own; if every asset is upscaled, the loader wants a cache or a packed
      texture array instead of a decode per hunt.

Ideas worth taking from three crates that came up, none of them vendored (all three approved):

- [bevy_grass](https://github.com/GEMI/bevy-grass) 0.20.6, MIT, Bevy 0.20 — GPU-instanced blades
  that sway in a wind and bend where a character walks, lit by Bevy's own PBR. The islands' ground
  cover is the originals' billboard scenery, so this is not a swap; the two ideas worth taking are
  trampling (cover that gives way under the hunter or a dinosaur) and a wind bend driven by
  `Climate` rather than a global sine.
- [bevy-aqua](https://github.com/sayhisam1/bevy-aqua) 0.1.3, MIT OR Apache-2.0, Bevy **0.19** —
  camera-centred ocean with Gerstner and FFT cascades, Beer–Lambert transmission, shoreline foam
  and a terrain heightfield for shoaling. A Bevy version behind this port's 0.20, so it cannot be
  added until it catches up, and its open-ocean cascades are the wrong shape for a bounded island
  sea. The two ideas that survive are foam derived from depth against the terrain, and transmission
  tinted by the original `WaterR/G/B/A`.
- [bevy_sonus](https://github.com/zem-invictus/bevy_sonus) 0.1.0 — spatial audio with 5-ray
  occlusion, 3-band filtering and diffraction. Its repository ships MIT/Apache-2.0 files but the
  crates.io entry declares no licence, so check before depending on it. The idea worth having is a
  few occlusion rays, so a dinosaur's call is muffled by the hill between you instead of only
  fading with distance — and the same for the **ship**, whose engine, jets and call are the loudest
  thing on the island and are currently heard straight through a ridge at the same volume as over
  open ground. `ship.rs` already knows where it is, so it is one occluded emitter rather than a
  new subsystem.

## Ice Age wildlife and the poacher (1 December)

- [x] The Archaeopteryx: Ice Age's own ambient glider, out of `Archeo.car`, with its own pool so
      Ice Age islands no longer borrow Carnivores 2's wildlife.
- [x] The poacher: a rare (one hunt in four) hostile man from `HUNTER1.CAR` who runs down the
      island's dinosaurs and turns on the hunter, and pays twenty-five points when shot.
- [ ] Neither has been seen in a hunt yet. The Archaeopteryx needs its flight band and scale
      checked, and the poacher his model's height, his walk, and whether his charge reads well.
- [ ] The poacher's `HUNTER1.CAR` animations are whatever the file carries: if it has no walk or
      run clip he will slide, and he needs a stance or a clip of his own.
- [x] He carries the DB shotgun: he fires inside thirty-two metres, with the gun's own report
      and a 2.6 s reload, and the same gun drops the dinosaurs he hunts.
- [x] Reloading works the way `_RES.TXT` describes: a gun holds one magazine (`shots`),
      Double Ammo carries a second, and the gun plays its own reload clip and sample when
      the magazine is spent. The double-barrel has `reload = 2`, so it opens after every pair;
      the pistol 8, shotgun 7, rifle 7, sniper 7, revolver 6. The HUD can show sixteen rounds.
- [ ] The X-Bow has no reload clip in `X_BOW.CAR`, so with Double Ammo it refills its six-bolt
      quiver without an animation. Give it one if the phones' or a later port's crossbow
      reload can stand in.
- [ ] The sniper's reload is silent: C1 shipped only three samples (`sniper_0-2`) and C2's
      `SNIPER.CAR` carries its fourth inside the model, which the gun hooks do not read yet.
- [x] The shot draws a muzzle blast: a hot core and a wider warm sheet at the barrel for
      0.075 s, on every firearm but not on the X-Bow, which has no powder, followed by two or
      three grey smoke puffs that drift up and fade over a second and a half. Sized per gun and
      drawn over the weapon. Deliberately no tracer — the PC originals had none.
- [x] The poacher's shotgun fired without a flash, since the blast was built for the hunter's own
      near model in camera space. A poacher's shot now leaves one in the world at his muzzle
      (`session.poacher_blast`, `flash::WorldFlash`), a billboard turned to the hunter with the same
      core-and-petal art. Not yet seen: no scenario puts a poacher in front of the hunter, so this
      is built and compiled, not watched.
- [ ] A poacher's kills can empty the island of its quarry, and the count still asks for the
      day's bag. Either the goal should account for what he took or he should be rarer.
- [ ] The poacher is spawned on every map kind; the original cut left him in Ice Age only. Say
      whether he should be an Ice Age visitor alone.

## Death (1 December)

- [x] Fitted to the C2 source (`AddDeadBody`, `ProcessDemoMovement`): the body point sits 170
      units in front of the killer (200 Spinosaurus, 320 Ceratosaurus, 0 Tyrannosaurus), the
      camera orbits it at 824 units (1424 T-Rex) turning a radian every 1224 ms, the way out
      appears at six seconds, and the hunt halts at twelve.
- [x] The body is spawned: `HUNTER1.CAR` from the hunt's own game (`dino::load_named`), laid on
      its side at the `AddDeadBody` point.
- [x] The body is posed and turned: it faces the killer and plays `Hr_dead1` (once, holding), or
      on Ice Age the eater's own `Hr_*` animation looped.
- [x] The pitch was doubled into a death clip that already lays the body out; the spawn is flat
      with the facing turn only, and a probe death on Carnivores terrain confirmed it.
- [ ] The eater clips are picked by species order against the Ice Age hunter's clip names; the
      two Jurassic hunters only carry the death fall, so a C2 kill shows him lying still.
- [ ] Seen from a probe, not from a real hunt: the orbit, the feeding killer and the slab all
      still want a playthrough.
- [x] The eating clip is matched by name; `kill` and `hero` were missing, which left the T-Rex
      and the five Ice Age killers walking on the spot while they fed. All ten were seen in a
      clip reel and read correctly.
- [ ] The clip is still matched by name rather than the originals' per-species animation table
      (`DinoInfo[cType].Animation[Phase]`), so a model named otherwise will stand still.
- [ ] The reel the clips were checked on was a throwaway build: if a clip ever looks wrong in a
      hunt, it has to be rebuilt to look at it again.
- [ ] The approach leg of the demo (`DemoTime == 1`, easing in until the body is within the
      orbit radius) is skipped; the camera jumps straight onto the ring.
- [ ] The death has not been seen or driven: no hunt has been lost since the change.

## Island spawning (1 December)

A hunt places only what the island carries: `content::Area::roster` gives each island the
species of its own game, capped by the island's grade, and the dinosaur list, the quarry and
the ambient wildlife all follow it.

- [x] The roster: novice islands stop at nine points, advanced at eighteen, expert carries
      everything the game has.
- [x] Picking is gated by the island's game, not by its grade: an Ice Age animal cannot be
      chosen on a Jurassic island, or the other way round, but anything the island's game
      has can be hunted there. Changing island moves the target to one the game has.
- [x] The grade governs only the wildlife: the four small quarry starters come from the
      roster, and the hunter's quarry always comes.
- [ ] Ice Age has no ambient animal of its own in the port: its islands share Carnivores
      2's ambient set, though `HUNTDAT/Archeo.car` (Archaeopteryx) sits in the data.
      Give it a species entry and its own pool.
- [ ] The grades for the Carnivores 2 and Ice Age islands are the port's reading of each
      game's order (first two novice, next two advanced, last expert), because the data
      states a grade only for the six Carnivores islands. They now only decide which small
      animals are stocked; replace them with the real per-island lists if they turn up.
- [ ] The original ambience still plays each area's own scattered sounds, roars included,
      whatever lives on the island — the RSC's sound blocks carry no names, so a calm
      island can still roar. If the beds should follow the roster, the sounds need
      identifying first.
- [ ] The dinosaur list shows every species, dimmed where the island's game never had it.
      The originals listed only the island's own animals; whether to shrink the list is
      undecided.

## Weapon skins (1 December)

- [x] One slot per gun in the profile, the strip's SKIN control cycling the classic model
      and the installed packs' skins for the first gun.
- [ ] The strip's control has not been clicked by hand. With no pack installed it reads
      SKIN  CLASSIC and does nothing, which is intended.
- [ ] The data packs screen's single switch can only put every gun on its first pack skin.
      Choosing a second skin for a gun is the hunt console's control's job.

## Hunt setup screen (1 December)

The screen is rebuilt as the Carnivores 2 console: the olive plate in a bolted frame, VIEW,
ACCOUNT and INFO bays, the switch strip, four lists with a dial at each head, and BACK and HUNT
plates. Its material is generated art; everything else is UI nodes.

- [x] Clicks: the column panel takes the click and maps it onto a row, and `track_hover` reads
      the row under the cursor from its computed rectangle.
- [x] Scrolling: every list scrolls on the wheel under its own slot and marker, and only when its
      rows are taller than the window.
- [x] Widescreen: the console fills 16:9 and divides its height between bays and lists, so 720p
      and 1600x900 both fit without letterboxing or stretched type.
- [ ] The click and the wheel have not been driven by hand. Both were checked through the code
      path and the screenshots, not by actually clicking or scrolling — confirm both in game.
- [ ] The plate is a single generated grain. The C2 frame has stamped panel lines, rivets down its
      dividers and a worn edge that flat node borders do not reproduce.
- [ ] The console's type is a chunky carved serif. The port's serif is close but not the same face,
      and the headings would read better with the original's hard shadow.
- [ ] Row height is a fixed 24 px, so a 4K window shows the same small rows across a much larger
      plate. Scale the row metrics from the window height if that becomes a problem.

## Data packs (2 December)

Installing and switching on are separate: the panel's on/off plate writes `packs/enabled.ini`, a
pack arrives switched on, and removing it clears the switch.

- [x] The switch, its file and the screen's three row states (INSTALLED / DISABLED / NOT HERE)
      were checked with a probe catalogue entry and the `packs` scenario; the probe is out again.
- [ ] Nothing loads a pack yet: `Packs::switched_on()` has no consumer. Authored content
      (creatures, maps, skins, audio) has to read only the packs that are switched on.
- [ ] Install is still only the archive fetch. The prepared conversion — whatever form it takes —
      runs at install time and is skipped when a pack is switched back on later.
- [ ] The on/off plate has not been clicked by hand; the state changes were exercised through the
      unit tests and the scenario's catalogue probe.

## Data packs (1 December)

The main menu's DATA PACKS screen fetches a mod into `packs/<id>.zip` and the game uses it in
place; the catalogue is `assets/packs/packs.ini`. A pack only adds - the first one,
TheTyrianKnight's *Improved Carnivores 2 and Ice Age Weapons*, arrives as skins over the classic
guns, with the classic models always available.

- [x] Catalogue, the screen, download and remove, the `skins` flag in the profile, and the
      near-model pass reading a skin out of the pack's own archive.
- [ ] **Fix the skins' placement.** A mod's guns are authored for its own camera: at the
      catalogue's uniform `0.30` the sniper's scope fills the middle of the view, and every gun
      needs its own scale and offset measured against the retail near models.
- [ ] **Fix the skins' timing.** The mod's models carry nine clips (get, fire, put, reload,
      getempty, empty, putempty, rldempty, rack) and the port still plays clips 0/1/2 with the
      retail `draw_time`, `fire_time` and `holster_time`. A skin needs its own timings, and its
      reload and racking poses wired to the ammo count.
- [ ] Per-weapon skin choice: the switch is one flag for the whole pack today.
- [ ] More packs, and a known-good list beside the catalogue. ModDB's mirror links expire, so
      each entry's `start` page is what keeps a fetch working.
- [ ] Phase two: creatures and maps. Both need identity that survives a pack's additions -
      species and areas are addressed by index today (`saves/profile.sav` bit strings,
      `dino::candidates`, the constants that split quarry from ambient), so a pack's creature
      would silently reinterpret an old save. Stable string IDs, pack rows appended after the
      base table, and a per-area map root in place of the three-variant `MapKind` come first.

## Deferred overhauls (30 November)

The port reproduces the originals, so changes that would play differently come off the list.
Deferred for now: real ballistics (a projectile with drop and travel time, in place of the
games' own shot resolution from a weapon's range and accuracy) and a deeper animal behaviour
model (in place of the `State` machine, herding and perception tests that run today) — and
anything of the same kind, an overhaul of how the game plays rather than another piece of it.
None of it is built, so nothing had to come out; the credits screen billed it as planned and
no longer does.

- [ ] If they come back, each is a toggle the player turns on, off by default, sitting next to
      the field-of-view switch in `Options` — one switch per overhaul rather than a single
      "modernise" mode, so each can be judged on its own against the games' behaviour.

## Name and releases (30 November)

- [x] Renamed the project to Turan Choks: crate, executable, window title, credits, save
      header, `play.bat` and the README.
- [x] Renamed again on 1 December to **Carnivores: Bevy Edition**: crate and executable
      `carnivores-bevy`, window title, the menu kicker, the credits, both save headers,
      `play.bat`, `package.bat` and the README. Saves written under the old header still
      load — both readers skip the header line — and are rewritten with the new one on the
      next save.
- [x] `package.bat` builds `dist/TuranChoks/` (exe + assets + `data/{c1,c2,ia}/HUNTDAT`) and
      zips it; the game prefers `data/<game>/HUNTDAT` over the retail folders.
- [ ] Rename the GitHub repository and keep the old URL redirecting (a web action, not a code
      change), and settle the source licence so the release zip can carry one.
- [ ] The zip carries all three games (~300 MB). Splitting it into per-game data packs, or
      shipping only what the import tools produced, would cut the download.
- [ ] A real mod loader: today `data/` is one fixed layout. Mod packs want their own folder
      with an area/species list the game reads, the way C2's `HUNTDAT` mods work.
- [ ] Release automation has to stay manual while packaging needs the retail installs; GitHub
      Actions can build the exe but cannot legally or physically supply the data.

## Multiplayer (1 December)

- [x] A first pass over a direct UDP link (`CARNY_NET=host:PORT` / `join:HOST:PORT`): a peer's
      hunter model, his held weapon, and his death body when he is killed. Two processes
      exchange states on one machine and in unit tests.
- [x] `mp_host`, `mp_join` and `mp_body` scenarios for the link and the presentation.
- [ ] This pass deliberately carries no hunt: animals, damage, kills, score, weather and the
      transport are local to each game, and more than one peer is not handled yet. The
      matchbox/replicon plan below is still where authoritative play goes.
- [x] The remote hunter's walk is a vertex stride made from the CAR itself, since the CAR has
      no walk clip: legs and arms swing about their joints, weighted towards hands and feet,
      with a head bob. `mp_walk` photographs two frames of it.
- [ ] The phone hunter models carry walk clips; using them, or a proper skeleton, would make
      the stride hold up close.
- [x] The held gun is attached: the near model's own geometry with the arm cut away, gripped a
      third of the way up from the butt, turned onto his forward and put where his fist is, with
      that arm kept still while he walks. `mp_gun` photographs it.
- [ ] The gun is the draw clip's last frame, so a peer showing a gun is holding it at his side
      rather than aiming it; a raised peer has no aiming pose.

## Multiplayer (30 November)

The stack is settled: `matchbox_socket` 0.15 for WebRTC data channels (used directly, not
`bevy_matchbox`, which is pinned to Bevy 0.19 while this port is on 0.20.1), the official
`matchbox_server` self-hosted for signaling, `stun.cloudflare.com`, Cloudflare Realtime TURN
(1 TB/month free), and `bevy_replicon` 0.45 with a custom matchbox backend for replication.
The host is the authority; clients send input and receive snapshots.

- [x] Proof of concept on this machine: two clients joined room `spike-room` by code through
      `matchbox_server`, opened a data channel and exchanged packets both ways (505 ms to
      peer-connected, 63 ms to first packet). Spike at `target/mb/spike`, server at
      `target/mb/bin/matchbox_server.exe`.
- [ ] `net` module: matchbox socket on its own thread, a `Net` resource and a join-code screen.
- [ ] Replicon backend over matchbox (one reliable + one unreliable channel); host streams
      hunters and animals, clients run no AI and predict only their own hunter.
- [ ] Session rules: host picks area, weapons and animals; shared score; what a host leaving does.
- [ ] TURN credentials from a small endpoint using a Cloudflare API token kept server-side.
- [ ] Note that matchbox has no "drop the signaling socket" API - the socket stays open and
      silent after negotiation, which is free with a self-hosted server but would need a fork
      of the message loop to close against a metered one.
- [ ] Web and Android need imported assets before networking matters there: the port reads the
      original installs from disk today.

## Controller (30 November)

- [x] Gamepad movement, look, fire, aim, holster, binoculars, calls, map and pause, with the
      stick's analog walk and a 2° aim assist on pad shots only.
- [ ] The menus are still mouse-driven: hunt setup, pause, options and the report need the
      pointer, so a pad can start a hunt but not pick the area or the animal.
- [ ] The pad's own bindings are hard-coded; an options page for deadzone, look speed and the
      assist strength would be the place to expose them.

## The mobile games (30 November)

Both APKs unpack to Tatem's own assets under `assets/`: `.3dn` meshes, one
`.ani` per clip, `.cat` clip tables (plain INI), `.tga`/`.pkm` textures, `.wav`
clips and per-area `.man`/`.rst` maps.

- [x] Inventoried the exclusive content. Dinosaur Hunter adds Amargasaurus,
      Carnotaurus, Coelophysis, Gigantoraptor, Iguanodon, Oviraptor, Troodon
      and Utahraptor (plus an unreleased Dilophosaurus), and Nibelungen Paradise
      as its one new map. Ice Age adds Indricotherium, Hyaenodon, Doedicurus,
      Andrewsarchus and Titanis (plus an unreleased Megatherium stub) but no new
      map. The revolver (a model and clips its shop never lists) is the only
      weapon either game adds over the PC set, and neither APK has a laser.
- [x] Compared the meshes: every species that exists on the PC has the same
      vertex and face counts in `.3dn` as in its `.car` (T-Rex 409/814 in both,
      and so on through the whole roster), so the mobile models are ports of the
      PC meshes, not remeshes. The mobile-only species are the better-endowed
      ones: 617-1145 vertices against 330-495 for the PC animals, with 7-11
      named clips each and a 256x256 TGA texture.
- [x] Read the mobile data at runtime. `src/game/mobile.rs` reads both APKs
      where they lie — the zip's central directory, entries through `flate2`
      — and builds the port's own `Model` from a `.cat` table, its `.3dn`
      mesh, its `.ani` clips and its TGA texture. `CARNIVORES_MOBILE_DH` and
      `CARNIVORES_MOBILE_IA` point it at other copies.
- [x] Port Ice Age's five phone-only quarries: Indricotherium, Hyaenodon,
      Doedicurus, Andrewsarchus and Titanis. Their sheets in
      `assets/localizations/strings_ia.csv` do print the points outright (12,
      20, 15, 23 and 19), so the port uses the phone game's own figures; the
      `%d` seen earlier is in Dinosaur Hunter's strings. Their mass, diet,
      danger, senses and wording come from the same sheets, and `dino::load`
      reads their mesh, clips and skin straight out of `Ice Age.apk`
      (Titanis's skin is a Tatem `.crt`). Points 12-23 put them where the Ice
      Age ladder has room: the two grazers among the mid weights, the three
      hunters between the 18-point Mammoth and the 25-point Bear and Yeti.
- [x] Port Dinosaur Hunter's exclusives: Amargasaurus,
      Carnotaurus, Coelophysis, Gigantoraptor, Iguanodon, Oviraptor, Troodon
      and Utahraptor. `strings.csv` hides the score behind `%d`, so the points
      are the port's, derived from the same danger classes that drive run
      speed, health and aggression, and from mass: Amargasaurus 8, Coelophysis
      6, Iguanodon 11, Oviraptor 14, Troodon 16, Gigantoraptor 18, Utahraptor
      21, Carnotaurus 24. They are placed alongside the PC and Ice Age ladders
      by class and size, not presented as original figures. The unreleased
      Dilophosaurus shipped with a model and eleven clips but no stat sheet at
      all; it is added with a port-chosen line from the real animal — meat,
      extremely dangerous, 0.4 t, 15 points — rather than left unused in the
      APK.
- [x] Checked the PSP minis ISO (`NPUZ-00118`, v1.00, July 2010). It has the
      five Carnivores 2 maps, nine standard huntable dinosaurs, six ambients and
      six weapons; there is no Laser Rifle (added in the September 2011 1.5
      update) and no PSP-exclusive map or species in this build. The later
      Pachycephalosaurus, Ravaren's Bridge and Nibelungen Paradise are absent.
- [x] The Laser Rifle is in the **3.00** build, not the 1.00 launch ISO. Its
      `characters.dat_psp` record is the sniper rifle's, its model is the
      sniper's, and its only new sample is `laser_sound_1.wav` in an FSB4 VAG
      bank. Researched and briefly ported, then pulled: it is the sniper with a
      beam, not a gun of its own.
- [ ] The 3.00 build's sixth map, `area6.man_psp` (Nibelungen Paradise), still
      needs a parser for the `.man_psp` terrain and object layout. Its
      `pach.dat_psp` is Pachycephalosaurus, which the port already has.
- [x] The animals the PC games also have ship ETC1 `.pkm` or Tatem's `.crt`
      textures instead of TGA. Both decode now: `mobile::read_pkm` reads the
      `PKM 10` header and unblocks the 108 textures in the HD APK by hand — the
      64-bit block's two colour bases in the high half, four two-bit indices per
      pixel in the low half, differential and individual modes, the eight
      modifier tables — and `read_texture` tries TGA, then PKM, then CRT. The
      decoder is checked twice: two unit tests on hand-built blocks, and a
      thrown-away test that decodes `characters/allo.pkm` to a PNG, which came
      out as the allosaur's skin sheet with its teeth and claws in place. Every
      mobile-only species is TGA.
- [ ] Nibelungen Paradise needs the `.man`/`.rst` mobile map reader and the
      ETC1 `.pkm` tile texture decoder; everything else in it (plants, animals)
      is already in the PC data or in the new species above.
- [x] Ported the Ice Age roster: Brontotherium, Wild Boar, Wolf, Woolly
      Rhinoceros, Diatryma, Megaloceros, Smilodon, Mammoth, Bear and Yeti, from
      the ten `HUNTDAT/*.car` files and their own `DINO*.TXM` sheets — names,
      sizes, weights, diets, points (5 to 25) and danger wording all theirs. The
      armoury of quarries is now 21, with the six ambients after them.
- [ ] The Ice Age species have no target zones: the Carnivores 1 manual's
      head/neck/belly list covers its own eleven animals, and no Ice Age sheet
      documents zones, so only damage kills them today.
- [ ] Ice Age's `Archeo.car`, `Pig1.car` and `Bag1.car` are still unused: the
      first two look like ambients and the third is scenery.
- [x] The port's "Revolver" was Ice Age's pistol under the wrong name: the PC
      game ships no revolver at all, and its `WEAPON1.TXT` sheet is headed
      "Weapon : Pistol", so the armoury calls it that now.
- [x] The phones' revolver is in the armoury, read out of the APK: its
      `revolver.3dn`, a 512 × 512 `.crt` texture (a `u16` width and height, a
      byte naming the texel format, then RGBA8) and its up, fire, down and
      reload clips, each with the WAV the `.cat` lists. `mobile.rs` loads it and
      the view model plays it; the clips' own `z` is kept as stored, because the
      port's near-model pass mirrors it again.
- [ ] Its placement is the port's own: the phone draws the model in its own
      projection, so the barrel, the hand and the sight line are a scale and an
      offset (`near_scale 0.065`) picked by eye, not from the APK.
- [x] No APK has a laser gun: the Ice Age shop lists six weapons (Pistol,
      Shotgun, DB Shotgun, X-Bow, Rifle, Sniper rifle) and neither APK carries a
      laser model, sound or string. The PSP **3.00** `data.pak` does; the port
      reads its `laser_sound_1.wav` and reuses the sniper model the minis use.
      The revolver remains an APK bonus its shop never lists.
- [ ] `assets/original/psp/WEAPONS/laser_1.wav` was decoded by a one-off from
      `characters.dat_psp`; `import_assets` does not rebuild it yet, so a fresh
      retail import would leave the laser firing silently.

## The Modder's Edition weapons (1 December)

- [x] Downloaded the *Improved Carnivores 2 and Ice Age Weapons* pack for the Modder's Edition
      engine 1.1.1 (`mods/`, gitignored) and measured it: seven base models — pistol, suppressed
      pistol, magazine shotgun, DB shotgun, X-Bow, scoped X-Bow, rifle, sniper — all read by the
      port's own CAR parser. The sniper goes from 80 faces (a flat billboard 2 m from the eye) to
      757 real ones, the X-Bow from 154 to 480, and every gun gains reload, empty and racking
      clips.
- [ ] Licence and permission: ModDB lists the pack as **Proprietary**, and neither the archive
      nor its `README.txt` says anything about reuse, credits or permission — so nothing is
      granted. The files stay out of the repository; adopting the models needs TheTyrianKnight's
      written answer first (ModDB comment or PM), and their game-derived geometry carries the same
      constraints as the retail data.
- [ ] If they are adopted: the models are authored at the engine's own scale (the sniper's pose
      spans 2.6 m), so each needs a `near_offset`/`near_scale`, and the draw/fire/holster times
      have to be re-derived from the new clips' frame counts.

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
- [x] `RadarMode`: with the Radar accessory packed, the map shows the hunted species as dots
      — green on a Carnivores 2 island, red on an Ice Age one, the way each game's `RADAR.NFO`
      has it, and its hunter marker the other way round.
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
- [x] The revolver's near model comes from the phone's APK, whose arms carry
      Ice Age's pale hands and white cuffs — not the hunter the rest of the game
      shows. The phone arms are the classic pistol's arms: same mesh, same 220
      faces a hand, same UV island (u 3–62, v 3–252 of the 256-pixel space both
      models count in), only repainted. `mobile::c2_hands` copies the pistol's
      hand and cuff strip over that island, so the revolver is held in C2's
      gloves and tan sleeve. The phone's 512 texture just takes the 256 strip at
      twice the size, and its gun painting is untouched.
- [x] The phone's revolver also carries its own muzzle flash in the model — a pair of
      triangles collapsed onto the bore at rest that its fire clip opens into a square, painted
      into the sheet at u 0.89–0.99, v 0.70–0.79 over black. The phone blends it; the port's
      near model is opaque, so it drew as a hard red rectangle on top of the new blast, which is
      the "square muzzle flash" that outlived the rebuild. `mobile::without_baked_flash` drops
      zero-area faces in the front fifteen per cent of the model, where nothing else in the mesh
      is either.
- [x] The revolver's fire clip has a dead lead-in: `revolver_fire` is twenty frames at 30 fps
      and the first five barely move (the hammer falls on frame 5, the muzzle starts back on 6),
      so played from frame 0 the gun sat still for a sixth of a second after the bang. That was
      the "lag" the flash rebuild did not fix. `viewmodel::fire_lead` starts the clip at frame 6.
- [x] The muzzle flash was torn down and rebuilt. The old one was a single quad
      pinned to the barrel's *rest* point and parented to the near model, drawn
      at the model's own depth. Two things made it look late: the recoil is
      applied to the near model's mesh, not its entity, so the flash stayed
      behind while the barrel moved out from under it; and the near model
      carries a thousand of depth bias, so the gun always drew over the flare.
      It only showed once the recoil had carried the gun clear of it — the
      "lag", worst on the phone's 15-times-life-size revolver.
      The replacement lives in camera space on the camera, is re-aimed every
      frame at the barrel's *current* end cap (`viewmodel::animate` follows the
      pose into `muzzle_now`), is sized in metres rather than model units, and
      draws with more depth bias than the near model, so it cannot be covered.
      The core and a wider sheet give it some body; smoke puffs trail it and
      fade. The old flare's position offset (a few per cent past the muzzle, so
      the end cap cannot hide it) is kept.
- [ ] The flare is alpha-blended, not additive: `AlphaMode::Add` on this
      material drew nothing at all under the hunt camera, which is worth
      chasing — an additive flare over a dark gun would look better than the
      blended one.
- [ ] The HUD and menu art under `assets/ui/**` is not produced by
      `import_assets`; portraits, land pictures, ammo icons and button plates
      come from an export that lives outside the source-only repository.

## The pointer (1 December)

- [x] Looking needed the right mouse button held, because the port never captured the pointer;
      a live hunt now locks and hides it, and bare movement turns the hunter as the originals'
      exclusive mouse did. Menus, pause, options, the report and death release it, and losing
      focus releases it too.
- [x] A `cursor` scenario checks the grab, a bare-motion turn and the pause release.

## The transport's cues (1 December)

- [x] The pilot's "coordinates received" and the two lift voices were inaudible under the
      wind; every transport cue is now lifted to a common peak before it is mixed, and the
      voices play flat as the console's `AddVoice` does.
- [x] The engines now spool up at the shot as well as on the return, and the winch motor starts
      when the magnet begins paying out instead of only once it has reached the body.
- [x] A `ship` scenario drops a hunted animal, checks the acknowledgement and jet loop, then
      waits for the hull and checks the magnet motor starts.

## The transport (30 November)

- [x] A kill on dry land is collected by `Ship2a`; the body waits for it instead of
      being carted off.
- [x] The hull held one altitude for the whole trip, so a kill in a valley put it
      through the ridge on the way in and a kill on a hill left it skimming. It now
      walks its height after the ground it is over, as `AnimateShip` does.
- [x] The winch ran its whole 21-frame clip, which pays the platform 7 m down its
      chains, so with the hull hovering ten metres the magnet ended nine metres
      underground. The
      clip now stops where the platform's measured underside meets the body, about
      0.21 of its travel, and never touches the ground.
- [x] The body hung from a guessed `HOOK 6.5`, which matched neither the stowed nor
      the paid-out platform, so it floated beside the magnet line. The platform's own
      underside is the pickup point: the body is glued to it as it rides up and
      follows the hull in x and z on the way home.
- [ ] The body rides under the magnet by its bounding-box top, like the console's
      `Ship.pos.y - 650` hook. The console pulled it a further 650 units so the head
      sat inside the platform bowl; here a tall neck stops at the bowl's rim.
- [x] The hull's arrival is per game, from the three `InitShip`s: `SHIP.CAR` (Carnivores 1)
      starts 50 m out at its hovering height, `SHIP2A.CAR`/`SHIP2.CAR` (C2, Ice Age) 90 m out and
      4 m higher, settling as the winch works. `AnimateShip`'s turn-before-fly is in too: the hull
      keeps its heading, swings round at ~1.5 rad/s and holds the engines until it is within
      0.4 rad, on the way in and on the way home. The crossing itself is still `speed 24`
      (5.86 m/s, ~21 s over the 90 m diagonal), which is the console's own figure.
- [ ] The blast is sized off the bore as an angle now (`reach * 0.11`), so no gun's flash fills
      the screen; the shotguns' wider sheet is still worth looking at in a hunt on the PC.
- [x] The jet loop is attached to the hull properly: it was a child of the transport but with no
      `Transform`, so it had no `GlobalTransform` — `update_loops` never matched it (it played
      flat at a fixed 0.45) and the mixer had no position to pan it against. A `Transform` on the
      child fixes both.
- [x] The jet's falloff was flat even once attached: `SHIP_RANGE` was 900 m against a crossing
      that starts at 120 m, so the gain moved from 0.356 to 0.44 over the whole approach.
      Measured now at 340 m: 0.22 at 122 m, 0.30 at 77 m, 0.39 at 33 m, full overhead.
- [x] The engines ramp like `AnimateShip`'s `DeltaFunc(Ship.speed, vspeed, TimeDt / 200)`:
      five units of speed a second from a standstill, nothing while the hull is still swinging
      round. A C2 call now takes ~28 s from the shot to the magnet (was a flat 21 s).
- [ ] The hull still has no collision: it follows the terrain but flies through trees.
- [x] Its sounds are placed at the hull: the jet, winch and engine cues fall off with
      distance, so the jet pans and fades as the ship crosses, as `AddVoice3d` did.
- [x] The console files the trophy and its score at the kill (`AddShipTask`) and shows
      a `TrophyTime` note for twenty seconds; the port raises its card on the same
      twenty-second timer.
- [x] The card was `TROPHY_G.TGA`, a 210 x 106 stone bitmap painted for a 480-line
      screen, nine-sliced into the port's widescreen frame: at 720 lines it read as blur,
      and it printed rows the console never had (danger, base score, head hit,
      tranquilizer, equipment, whether the transport was called). The port draws its own
      plaque now — a bevelled stone frame built from flat UI nodes, so the edges stay
      sharp at any resolution — and prints `DrawTrophyText`'s five lines and nothing else.
      The trophy room's card shares the same plaque.
- [ ] `ui/hud/trophy.png` and `ui/hud/trophy_g.png` are no longer read by any code; the
      import tool still produces them.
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

## The sky (30 November)

- [x] The hunt's dome took its palette from a table of eight hours and tinted it with the
      area's original cloud sheet; the menus and the lodge drew that sheet as a cubemap.
      None of it is used now: the palette is computed from the sun's elevation, and one
      shader dome hangs on every 3D view.
- [x] The clouds were a raymarched slab between 900 m and 2,100 m, which smeared into streaks
      along the view. They are two sheets projected at fixed altitudes now, with wind drift,
      a sampled shadow and a silver rim.
- [x] The ground and the sea faded into the colour their area was built with, so night fell on
      a world still lit by a daylight haze. Both follow the sky's horizon every frame.
- [x] The sheets streaked into vertical bands above the horizon: the distance was held
      constant below about eleven degrees, so a whole column of sky sampled one point. They
      are sampled up to a horizon distance and fade into the haze instead.
- [ ] The new horizon fade has not been looked at against a low sun or a storm deck.
- [ ] The moon has no phase; it is always full. A crescent would need a second disc mask.
- [ ] The weather is a random roll on a timer. There is no per-area climate and no way to pick
      the weather when a hunt is set up.
- [ ] The sheets shadow themselves with one sample towards the sun, not a march, so a deep
      bank has no dark underside of its own.

## Killing (1 December)

- [x] A shot had only a head and a body sphere behind it: the manual's per-species target zones
      did nothing, and the port's own T-Rex blurb already promised an eye shot that dropped it
      cleanly. The zones come from `Carnivores1/Readme.txt` now (`content::target_zones`), and a
      shot that threads one kills whatever the weapon.
- [x] Death played the model's `die` clip *and* the port's rigid topple on top of it, and a body
      was cleared after 1.1 s while the longest death clip runs 3.1 s. The clip is the fall now,
      the topple only covers a model without one, and a corpse stays 3.4 s.
- [ ] The zones are spheres placed from the port's own proportions (head at 3x the model scale,
      then neck, back, eye, heart), not measured from the originals' geometry: the files the
      port reads carry no zone data.
- [ ] The Carnivores 2 additions (Ankylosaurus, Chasmosaurus, Spinosaurus, Ceratosaurus) have no
      target zones in any file the port has, so they are killed by damage alone.
- [ ] Nothing tells the hunter a shot found a target zone: no sound cue and no card line. The
      console's trophy card has only its head-hit row.
- [ ] A tranquilized animal now holds its sleep clip, but the drug still just ends the hunt's
      interest in it; the console's slow wake and its own HUD state are not modelled.

## Bodies and clipping (30 November)

- [x] A dying animal toppled about its feet, which swings the body onto one flank
      and puts that half of it under the terrain. It is now raised by the drop of
      its lowest corner for the angle it has reached, so the flank that goes down
      rests on the surface instead of in it.
- [x] The topple owned the corpse's transform every frame and undid the transport's
      lift, so a body on the magnet stayed on the ground. `Animal::carried` hands
      the transform to the hull once the magnet has it.
- [ ] A corpse still clips on a steep slope: the topple samples the ground under the
      body's origin only, so on a hillside the downhill end can dip in.
- [ ] A big animal walking across a slope keeps its origin on the ground, so its
      downhill side can cut into the terrain for the same reason.
- [ ] Nothing tests the model against the scenery: a dino can still stand in a tree
      trunk or a rock.

## Hunt setup (30 November)

- [x] The equipment column is the full set now: C2's camouflage, radar, cover scent and
      double load, plus Ice Age's supply drop. The column's painted icon for the radar
      (`EQUIP2`) still is not drawn: the port prints its name and note instead.
- [x] The account: `game/progress.rs` keeps credits and licences in
      `saves/profile.sav`. A trophy pays ten credits a point; islands, quarries
      and weapons are licensed from the hunt screen, where a locked row prints
      its price and the click that would choose it buys it. A new hunter has
      Turan Choks, the Parasaurolophus and the 9mm pistol; the shotgun is the
      first licence.
- [ ] The prices are the port's own curve — a grade for the area, points and
      danger for an animal, power for a weapon — because the phones' prices are
      compiled into their APK and the PC games charged for nothing. They are
      not balance-tested against a full playthrough.
- [ ] Accessories are still free: the console charged points for them, not
      credits, and `resupply.NFO` carries no price for the supply drop, so
      nothing is deducted for packing them.
- [ ] Ammo is not sold, and a hunt that ends in the hunter's death keeps the
      credits its trophies already paid; the phones forfeit what a failed hunt
      made.
- [ ] Ice Age's supply call is not in the files the port reads; `G` is the port's key for it,
      once per hunt, dropping the bag a few metres ahead of the hunter.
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
- [x] The binocular overlay (`BINOCUL.3DF`) is ported as a near-model plate; the
      readout now finds the animal under the reticle and shows its name, weight and
      range. The ammo strip, health bar and optic cross are still code-drawn
      (`RenderHealthBar`, `WEPPIC` and `Render_Cross` in `Render3DFX.cpp`).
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
- [x] Give the track a volume setting in Options. `Settings::music_volume` (80% by default)
      scales `THEME_VOLUME`, and `ui::music::follow` rewrites the running sink so the slider
      takes effect while the track plays. MASTER VOLUME sits above it and starts at 80% too;
      both write straight to bevy's `GlobalVolume`/sink, so there is no restart.
- [ ] Decide whether hunts should have music, or only ambience as they do now.
- [ ] Rebuild the remaining C1 screens from their original art (Options,
      Trophy, PAUSE).

## Hunt setup screen

The setup screen follows the Carnivores 2 console's arrangement — VIEW, ACCOUNT and INFO bays
over a switch strip and four lists, with BACK and HUNT at the foot — rebuilt for 16:9 with
generated plate art (`src/ui/hunt_setup.rs`). What the console offered and the port has no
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

- [x] The scan and readout work in a hunt: the overlay plate is visible, and
      `ScanLifeForms` reports the animal's species, weight and range. The scan was
      testing `TraceLook` against the fallback island instead of the loaded area,
      and aimed 0.86 m up instead of the original's `+220` (1.72 m), so it missed
      every animal in practice.
- [ ] The binoculars' weight line is blank for Pachycephalosaurus and Triceratops:
      the `Mass` figures come from C2's `_RES.TXT`, and those two only appear in
      the first game, whose dinosaur table has not been read yet.
- [ ] `MapMode` (the hunt map overlay) and `ObservMode`/`TrophyMode` guards are
      still missing; the originals close the binoculars and refuse calls in them.
- [x] A call's answer is played at the animal that answers, and falls off with distance the
      way C2's `AddVoice3d` did. The ambience uses the same falloff.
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

The armoury is C2's six weapons plus Ice Age's revolver (`src/game/weapon.rs`). A hunt can
pack any number of them (`HuntSelection::weapons`), each with its own clip, and the number
keys draw them.

- [ ] The console's 100-credit budget is not simulated, so packing the whole armoury costs
      nothing. The originals let the budget, not the list, decide how many weapons a hunter
      could afford.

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
- [x] Weather follows the island. The Jurassic islands roll clear, rain, thunderstorms and
      ground fog; Ice Age snows for the whole hunt and thickens into snow fog and a blizzard.
      Visibility, wind and precipitation use the published figures: fog under 1 km (WMO),
      a blizzard at 35 mph and a quarter mile of visibility (NWS), thunderstorms at 20 mm/h.
- [x] Fog is an exponential extinction (Koschmieder, 3.912/visibility) on the camera and the
      sea, and the sky dome itself is veiled, so a fog bank reads as fog and not as haze.
- [ ] The console's painted DAWN/DAY/NIGHT buttons went with `MENU2.TGA`, and they never had a
      mechanic. A real time-of-day choice is still wanted (see *Hunt setup screen*): the clock is
      `Climate.hour`, so a choice would set dawn ≈ 06:00, day ≈ 12:00, night ≈ 23:00 before
      the hunt starts.
- [x] Storms throw sheet lightning: the flash lights the cloud deck from inside, pulses the
      key and ambient light for a fifth of a second and is re-struck once or twice.
- [x] Rain and snow are particles in the world, not a screen-space sheet: drops fall at their
      terminal velocity and slant with the wind, flakes sway and are carried by it, and both
      have parallax because they have a position.
- [x] Weather shortens the animals' senses: fog cuts sight, rain and storms wash scent and mask
      sound, snow and blizzards do all three. `Climate::senses` holds the multipliers.
- [x] Dinosaurs have footsteps, from the originals' two families and nothing else: `HWALK1-3`
      is a boot on dry ground, `FOOTW1-3` (`ONWATER` in `Hunt2.cpp`) is the splash of a foot in
      water. A stride on land uses the dry set pitched to the animal; the splash is played only
      when `terrain.is_water` under the animal, and the hunter's own steps follow the same rule.
      `blood` checks that a dry hunt never plays a splash.
- [x] Weather is audible: rain, snow and blizzard beds that swell with the front, and thunder
      that answers a flash once the sound has had time to cross the valley. Each thunder
      recording is baked into near, middle and far rolls; the strike's distance chooses the roll,
      the delay (up to five seconds), the level and a shade of pitch, so most strikes are heard
      across the valley rather than overhead. Facing into the wind is louder than turning away.
- [x] A thunderstorm played the blizzard bed: the howl was keyed to the wind alone, and a storm
      dials 1.4. It now asks `climate.snow()` first — a temperate storm has it silent, a forced
      blizzard still has it at 0.37.
- [x] The beds were not levelled: `bake_weather` lifts a recording at most four times, so the
      rain and snow were baked at 0.022 and 0.014 RMS against the blizzard's 0.100 (−33.2, −36.9
      and −20.0 dBFS) and the howl sat four times over the rain. `weather_audio::trim` lifts each
      bed at playback by what it was baked at; the storm's rain is now 2.9 against 0.00.
- [x] The rain recording turned up (`Sounds/Rain.mp3`) and the beds were re-baked. The cap of four
      was not what held the rain down: a rain recording's peaks sit thirty decibels over its RMS,
      so levelling to the RMS with the peaks respected kept it at 0.022 (−33 dBFS), and the
      runtime `trim` then lifted those 0.98 peaks by 4.5 into a hard clip. `bake_weather` now
      levels by the body of the sound (the 95th percentile of its short-term level) and eases the
      peaks through a `tanh` knee above 0.6; the beds bake at 0.075 / 0.045 / 0.060 RMS
      (rain / snow / blizzard) for one body level of 0.10, and `weather_audio::trim` measures those
      numbers to bring each to 0.09 at playback.
- [x] The wind is one vector: it veers either side of the dials' heading and gusts through the
      hunt, and the fall's slant, its density, the clouds, the animals' noses and the weather
      beds all read the same wind.
- [x] The weather beds are baked from the recordings the games ship: `Rain`, `Blizzard`,
      `Thunder01` and `Thunder02`, read out of the folder given to
      `cargo run --bin bake_weather -- <folder>` (here the game's own `Sounds/`). There is no
      `Snow` recording, so the snow bed is the rain low-passed and hushed. The blizzard bed is
      levelled quieter than the rain and played at about half gain: at full level it buried the
      hunt. The baked loops live in `assets/audio/weather`; re-run the tool to change them.
- [ ] Rain does not splash where it lands, and drops are drawn through the ground when the
      hunter is below a slope.
- [ ] The lightning has no thunder: no thunderclap exists in the data packs, so a sound
      would have to be sourced or synthesised.
- [x] C2's console has a `Clouds shadow` toggle (`Game.cpp:730`, `SwitchMode("Clouds shadow",
      Clouds)`), so the originals could darken the ground under cloud. The ground carries the
      same drifting field the dome's clouds do and goes dappled under a front.
- [ ] Cloud shadows fall on the terrain only: scenery, animals and the hunter are lit as if
      the sky were clear.
- [x] Snow settles: the terrain whitens on Ice Age islands with the fall's intensity, on the
      ground that faces the sky.
- [ ] Snow does not lie on the props: trees keep their bare or frosted textures, never a
      white cap.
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

## Testing (1 December)

- [x] The Konami code (`↑ ↑ ↓ ↓ ← → ← → B A Enter`) grants every island, species and gun and
      saves the account, for testing without a career behind it. It listens on every screen.

## Faults from a playthrough (1 December)

- [x] The foot plates no longer sit under the frame's corner bolts (inset 40 px).
- [x] The four lists choose on the first click: each row answers its own `PointerClick` instead of
      a panel-wide coordinate hit test.
- [x] A shot flier falls out of the air: the body's resting point is put on the terrain.
- [x] The shotgun's free licence on old saves: profiles are versioned, and a pre-version-2 save
      loses the licence it never bought.
- [x] The improved-weapons pack's skins are scaled and offset to their classic models' bounding
      boxes instead of hand-picked numbers; the pistol, shotgun and rifle were checked in a hunt
      window with a screenshot harness (since removed).
- [ ] Only three of the seven improved skins were looked at. The X-Bow, the sniper and the two
      Ice Age guns are placed by the same arithmetic but have not been seen.
- [ ] The improved skins are still drawn exactly like the classic near models: the reload and
      racking clips the pack ships are not played yet.

## Menus and loading (1 December)

- [x] The data packs screen: a scrollable catalogue column on the left, the pack's full detail on
      the right, with the get/remove plate and the skins switch in the detail panel.
- [x] A loading screen before a hunt: black, the Tyrannosaurus looping its run, hints across the
      top, then the roar and "Press space to start the hunt" in the hunt itself.
- [ ] The loading screen is a fixed 2.6 seconds: it does not measure the hunt's own build, and the
      game freezes on the last frame of it while the terrain is built.
- [ ] The screen was checked with a screenshot harness (since removed), not played through: the
      marquee's speed, the roar's volume and the space prompt's fade all want a look on the PC.
- [ ] The data packs screen was seen with both packs installed; the scrolled state and a fetch in
      flight have not been watched.

## Pack withdrawal, water and calls (1 December)

- [x] Both data packs are withdrawn and the skin system is removed (code, profile, hunt console);
      packs only add guns of their own from here on, and the catalogue ships empty.
- [x] The revolver is the phones' own model again — it was being covered by Weapons Pack 1's skin.
- [x] A pack's CAR parse is caught: a bad model warns and skips the gun instead of crashing.
- [x] The data packs screen rebuild: hunt-console frame, scrolling description, BACK plate, no black
      margin, and an empty-catalogue state.
- [x] The DATA PACKS plate on the main menu is baked art in the originals' own lettering.
- [x] The menu backdrop no longer picks a flier (the Archaeopteryx was missing from `is_flier`).
- [x] Time of day, Tranquilizer and Observer Mode sit on raised plates in the switch strip.
- [x] The hunt console's lists end above their foot strip, and the wheel scrolls the focused column.
- [x] The sea shader and the cloud motion were reworked.
- [x] An animal's answer to a call is played from its own position, with distance and direction.
- [ ] The sea and the clouds were looked at in a single noon screenshot, not played through: the
      swell speed, the foam band and the glitter all want tuning in motion, at dawn and at night.
- [ ] Spatial calls were not listened to with headphones; the distance gain is a guess.
- [ ] No additions-only pack has been tried: the catalogue is empty, so the fetch, install, armoury
      rebuild and licence paths have not run since the change. (The old zips sit unused in `packs/`.)
- [ ] A very long unbroken URL in a pack's source line still clips at the pane's edge.
- [ ] The wheel fallback was not exercised on a column that overflows; the last-row fix was only
      checked at eight weapons.

## Ambient scatter (1 December)

- [x] Ambient one-shots use one timer per zone, rolled from `rdata[0].RFreq`, and pick a single
      entry at random — the `Hunt.cpp` behaviour. Eight per-entry timers were firing the first
      island's roars every few seconds.
- [x] Scatter voices are placed around the hunter (16 m sideways/up, 1 m in depth) instead of at
      the camera, so they pan.
- [ ] The new rate was checked by arithmetic against AREA1's table (period 7.5-15 s, one of eight
      sounds per fire), not by playing the island for a while. `PROBE=hunt` would be needed to
      listen, and the probe harness has been removed.
- [ ] The timer still runs while the pause menu is open, as it did before; the originals stop
      `ProcessControls` when paused.

## Play-test pass (1 December)

- [x] The revolver no longer crashes: the phone's clips are IMA ADPCM and are now decoded to PCM
      before they reach `bevy_audio`. Six shots fired through a hunt with no panic.
- [x] Ice Age's pistol dropped from the armoury (seven guns); profile saves migrate to version 4 and
      trophy rooms to header 2, so old licences and weapon names still line up.
- [x] The loading screen waits for space and orbits the Tyrannosaurus; the hunt's separate intro gate
      and its roar were folded into it.
- [x] Shot fliers fall under gravity and despawn on landing instead of snapping to the ground and
      lying there.
- [x] The landing was being cut short: the fall's stop was 1.6 s, which is shorter than a drop from
      the fliers' own band, so a flier shot high up vanished several metres above the ground. The
      stop is `player::FLIER_FALL`, six seconds (`player.rs`), a net past the longest fall; the body
      now comes all the way down and goes on contact. The `flier` scenario drops one from thirty
      metres and checks it is still in the air 1.6 s later and gone once it has landed.
- [x] Data packs empty state centred, corner bolts cleared, one button design; the unparented
      catalogue node that broke the layout is gone.
- [x] Dev model turntable: `CARNY_MODELS=1` (or `CARNY_MODELS=raptor`) opens it, arrows pick a model,
      Enter saves `target/icon_<name>.png`, Escape leaves. Remove when the icon is made.
- [x] The flier fall is watched now: the `flier` scenario aims up at a body dropped from thirty
      metres, photographs the descent and checks the body's presence over time.
- [x] The Revolver row no longer shows Ice Age's pistol painting: the phone's gun has no painting
      in any of the games, so `armoury::has_photo` is false for it and the frame stays empty. Pack
      guns take the same path.
- [ ] The DATA PACKS plate is baked by `target/bake_packs.py`, which is not part of the repository;
      a fresh clone rebuilds the button art from retail plates, not this one.

## The sky, second pass (1 December)

- [x] The wind indicator turned on the heading the island opened with, plus the originals' tiny
      `Wind.alpha` random walk, so it read as frozen while the weather swung the world's wind
      elsewhere. The vane now reads `Climate::wind_heading()` — the one vector the rain, the snow,
      the clouds and the scent all share — and the veer's periods are short enough to see.
- [x] The cloud sheets crossed at the surface wind's rate, which is right in metres and reads as a
      painted sky; the dome stretches the drift (`CLOUD_DRIFT`) while the ground shadows keep the
      surface rate.
- [ ] Every island still gets the same sky *shape*: the palette follows the area's own cloud-sheet
      colour, but the originals' per-area sky art (`SkyPic`, `SkyFade`, `SkyMap`, `LoDetailSky` in
      `Global.h`) picks the cloud cover, the horizon banding and how much of the sheet is drawn at
      all. Matching them per map needs a per-area sky preset: cover, sheet altitudes, haze height,
      star strength and sun height at the area's own clock.
- [ ] C1's `SUN2.3DF` sky plane and the phone games' cubemaps are still unused; each game painted a
      different sky and the port has one procedural dome for all sixteen areas.
- [ ] Nothing checks the dome against a low sun or a storm deck; the horizon fade and the new drift
      have only been reasoned about, not watched for a minute in a hunt.

## Precipitation and clouds, third pass (1 December)

- [x] Every drop fell at one speed with one streak length. Drops now take their diameter from
      Marshall–Palmer and their speed from Atlas–Ulbrich, the streak is sized by that speed, and a
      light drop is carried further by the wind than a heavy one.
- [x] Rain fell through hills. A drop that meets the terrain leaves a ring (a 192-quad pool,
      reused), and both rain and snow now start again at the top of the box from the ground.
- [x] Snow's crystals were one size. They are log-normal now, each falling and swaying at its
      own rate.
- [x] The dome drew one kind of cloud. Fair weather builds cumulus with a carved, lit crown and a
      front flattens into stratus, both from the same shader.
- [ ] Splashes are rings only: no droplets thrown up, no wet spot left on the ground, and snow
      leaves nothing where it lands.
- [ ] Particles are moved on the CPU: 17 000 transforms written a frame. A GPU-side version (seed,
      speed and phase per instance, wrapped in the vertex shader) would cost one upload instead.
      The splash pool's per-frame free-list walk goes with it.
- [ ] The cloud shadow is still a mean (`Climate::cloud_shadow`), so a cloud's shadow darkens the
      whole scene rather than the patch of ground under it. A transmittance map is the fix, and
      the terrain and water materials would have to read it.
- [ ] The rainbow, cloud-to-ground sheet lighting of a storm deck seen from outside, and the
      sun's disc being hidden by a thick deck are all still unsimulated.

The ideas for the drop distributions, the splashes and the cumulus/stratus split come from
[bevy_elements](https://github.com/bevy-coven/bevy_elements) (MIT OR Apache-2.0). None of its code
is used; the functions here are the port's own.

## The sea (1 December)

- [x] The swell trains were fixed constants, so a flat calm and a blizzard had exactly the same
      sea. `WaterParams` carries the wind now (`Climate::wind_vector`, heading and speed, handed
      over in `water::animate`), and the shader turns the trains to run down it: the long swell
      along the wind, the cross sea at 55° to it and the chop at -31°, so turning the wind turns the
      sea. Speed does the rest — a calm is one long low swell (`0.115` frequency, `0.42` amplitude)
      and a gale stacks short steep crests on top (`+0.04` frequency, `+0.30` amplitude, chop `0.25`
      against `0.05`). Whitecaps are new: `smoothstep` on the surface slope, faded in from about
      5 m/s of wind, so a gale's sea reads white and a calm one does not. Spray proper still wants
      particles over the crests and is not in yet.
- [x] Waves were shading only: the surface was a flat plane, so nothing broke the silhouette at
      the waterline. The water material carries a vertex stage now (`MaterialExtension::
      vertex_shader`, the same `water.wesl`), the grid is 4 m instead of 8, and the two longest
      swells — about a hundred metres and forty-five — lift the mesh and feed the same slope into
      the normals. The lift fades out within 3 m of the bank so a crest cannot cut through it.
      There is no horizontal orbital motion, and `SeaSurface::height` still reports the resting
      level: a splash lands on the cell's level, not on a crest. Checked by exaggerating the lift
      six times, which visibly flooded the bank, then reverting it; the shipped amplitude is only
      seen in stills.
- [x] The body colour is the originals' own `WaterR/G/B/A` now: 10, 38, 46, 10. They are not
      per-area after all — all three games set them once at startup (`Carnivores.cpp`,
      `C2_Game.cpp`, `CarnivoresIceAge.cpp`) and nothing in the map loader changes them, so every
      island's sea is the same tint because the games made it that way. The tint is the shallow
      body colour; the deep shade is that colour darkened and leaned to blue.
- [x] Foam had no direction: it was a still band at the waterline. The shader now reads the
      shore-distance gradient for the direction the swell runs in, rolls breakers shoreward every
      six metres, adds a swash sheet that runs up and back, and breaks the lace up with two octaves
      of drifting value noise. All of it is confined to the last few metres of water, so a small
      pond no longer whites out.
- [ ] Still no wake behind the ship, the hunter or a swimming animal, and no white water where the
      swell meets a rock: rocks are scenery instances, not cells in the 2 m water mask, so the
      shader cannot see them.
- [x] The reflection was one sky colour. It follows the reflected ray now: the horizon haze at
      grazing angles, the zenith overhead, with the sky's blue kept in the horizon mix so the sea
      does not go grey, and a broad warm lane under the sun.
- [ ] No cloud deck, shoreline or terrain is reflected, and there is no refraction of what is under
      the water. A real reflection needs a mirrored camera and render target; the port stays
      analytic.
- [x] The sea at night: the `water` scenario takes a third shot at half past midnight, and the
      first one showed the lake glowing a pale daylight blue against black trees — the body colour
      and the sky reflection are daytime shades, and `unlit` water has no light to fall back on.
      `water::animate` now hands the shader how far the sun is up (in the wind vector's spare
      channel) and the shader scales the body, the reflection and the foam by it: the lake goes
      almost black with a faint sheen, and daylight is unchanged. The storm shot already existed
      and still reads.
