use std::collections::HashMap;
use std::f32::consts::{FRAC_PI_2, PI, TAU};
use std::sync::Arc;

use bevy::prelude::*;

use crate::content;
use crate::game::audio::{self, StepVoices};
use crate::game::climate::Climate;
use crate::game::dino::{self, Model};
use crate::game::player::Player;
use crate::game::terrain::{ActiveTerrain, MapKind};
use crate::game::world;
use crate::game::{HuntSession, HuntWorld};
use crate::states::HuntSelection;

/// What an animal is doing right now.
///
/// New activities (drinking, sleeping, a proper attack) slot in here and in
/// [`behave`]; spawning and rendering never need to know about them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Activity {
    /// Standing with the herd, head down.
    Idle,
    /// Walking to this animal's slot in the moving herd.
    Wander,
    /// Running away from the hunter.
    Flee,
    /// Closing on the hunter to bite him: turns, runs, skids and leaps.
    Charge,
    /// Cruising between crossing points on the wing.
    Fly,
}

/// Flight state of an airborne animal.
///
/// `AnimateDimor` gives the Dimorphodon two phases: `DIM_FLY` beats its way up
/// to `+4048` units above the ground, and `DIM_FLYP` glides back down to
/// `+1800` before beating again. The same alternation is driven here.
#[derive(Debug, Clone, Copy)]
pub struct Flight {
    /// The point it is crossing to, on the ground plane.
    pub target: Vec2,
    /// Beating upwards rather than gliding down.
    pub climbing: bool,
}

/// Temperament shared by every animal of a species. How far it can see or
/// smell is not here: that comes from [`content::senses`] and the perception
/// test, the way `DinoInfo` drives `CheckAfraid`.
#[derive(Debug, Clone, Copy)]
pub struct Behaviour {
    /// Running speed when fleeing or charging, in metres per second.
    pub run_speed: f32,
    /// 0 = always flees, 1 = charges at the first sign of a hunter.
    pub aggression: f32,
}

impl Behaviour {
    pub fn of(species: &content::Species) -> Self {
        match species.danger {
            content::Danger::Harmless => Self {
                run_speed: 6.5,
                aggression: 0.0,
            },
            content::Danger::DangerousIfWounded => Self {
                run_speed: 5.5,
                aggression: 0.4,
            },
            content::Danger::ExtremelyDangerous => Self {
                run_speed: 7.5,
                aggression: 0.85,
            },
        }
    }
}

/// Difficulty's sensitivity, `OptSens` in the originals; 1 is their default
/// and scales the distance every animal can notice the hunter from.
const SENSITIVITY: f32 = 1.0;
/// Seconds of alarm a gunshot gives an animal that hears it.
const HEARD_ALARM: f32 = 12.0;
/// An animal that has started to charge gives up past this distance.
const CHARGE_RANGE: f32 = 25.0;
/// How far a poacher looks for a dinosaur to put down.
const POACHER_REACH: f32 = 150.0;
/// The reach of the DB shotgun he carries, and the seconds between shots.
const POACHER_SHOT: f32 = 32.0;
const POACHER_RELOAD: f32 = 2.6;
/// A hunter this close is the poacher's nearer target.
const POACHER_PLAYER_REACH: f32 = 55.0;
/// One hunt in four has a poacher working the island.
const POACHER_CHANCE: f32 = 0.25;
/// Seconds a predator stands and faces the hunter when it first notices him:
/// `State = 2` in the console, where the T-Rex sees or screams and the raptor
/// jumps on the spot before either charge begins.
const SPOTTED: f32 = 0.7;
/// Seconds a lunge carries the animal: `RAP_JUMP`, `VEL_JUMP`, `Allo_jmp`.
const LEAP_TIME: f32 = 0.45;
/// Seconds of skid after a hard turn, `Slide` in the console.
const SLIDE_TIME: f32 = 0.45;
/// Height of the hunter's eye above his feet.
const EYE_HEIGHT: f32 = 1.7;

/// `TraceLook`: whether the ground itself breaks the line of sight.
pub(super) fn sight_blocked(height: &dyn Fn(f32, f32) -> f32, from: Vec3, to: Vec3) -> bool {
    const STEPS: usize = 12;
    for step in 1..STEPS {
        let point = from.lerp(to, step as f32 / STEPS as f32);
        if height(point.x, point.z) > point.y {
            return true;
        }
    }
    false
}

/// A stand-in dinosaur with enough state to be hunted.
#[derive(Component)]
pub struct Animal {
    pub species: usize,
    pub scale: f32,
    pub health: f32,
    pub max_health: f32,
    pub behaviour: Behaviour,
    /// Which group in [`Herds`] this animal follows.
    pub herd: usize,
    /// This animal's slot inside the herd formation, in metres.
    pub offset: Vec2,
    pub heading: f32,
    pub walk_speed: f32,
    pub activity: Activity,
    /// Seconds spent in the current activity.
    pub state_age: f32,
    /// Gait phase, used for the walk bob.
    pub walk: f32,
    /// Metres walked since the last footfall.
    pub step: f32,
    /// Metres per second actually travelled last frame. The animations follow
    /// this rather than the activity, so an animal held at its slot or at the
    /// water's edge stands still instead of walking on the spot.
    pub gait: f32,
    /// Seconds of alarm left. `AfraidTime` in the originals: an animal that has
    /// noticed the hunter stays spooked for a while even when he hides again.
    pub fright: f32,
    /// Metres above the ground: zero for everything that walks.
    pub altitude: f32,
    /// Set for animals that fly; everything else walks.
    pub flight: Option<Flight>,
    /// 0 = calm, 1 = fully alert. Grows with sight, proximity and gunfire.
    pub alert: f32,
    /// Seconds until this animal can lunge again.
    pub attack_in: f32,
    /// Seconds left standing and facing a hunter it has just noticed.
    pub spotted: f32,
    /// Seconds left of a lunge, which carries it along its heading.
    pub leap: f32,
    /// Seconds left of a skid: a hard turn taken at a run keeps its momentum.
    pub slide: f32,
    /// The direction that skid is carrying it in.
    pub slide_dir: Vec2,
    /// Counts down while the animal topples over; it despawns at zero. A body
    /// the transport is coming for gets a long count so it stays put.
    pub dead: Option<f32>,
    /// Seconds since it fell, which is what the topple is paced by.
    pub fallen: f32,
    /// The model's own height in metres: the transport needs it to hang the
    /// body clear of its magnet.
    pub height: f32,
    /// The model's lowest corner in its own axes, so a body that topples can be
    /// rested on that corner instead of sinking its flank into the terrain.
    pub low: Vec2,
    /// Where the body came to rest, so the topple keeps it where it stood.
    pub rest: Vec3,
    /// Whether [`Animal::rest`] has been taken yet.
    pub settled: bool,
    /// Set once the transport's magnet has the body: it owns the transform from
    /// then on, and the death topple stops writing over it.
    pub carried: bool,
    /// Tranquilized rather than killed: it lies where the dart dropped it, and
    /// holds the model's own sleep clip instead of the death one.
    pub asleep: bool,
    /// The animal that brought the hunter down stands over him and feeds, as
    /// the console's `AddDeadBody` leaves it doing.
    pub feasting: bool,
    /// Seconds this wound keeps marking the ground. Zero for an unhurt animal;
    /// see [`crate::game::blood`].
    pub bleeding: f32,
    /// Seconds until the next drop falls, counted only while it is moving.
    pub drip: f32,
}

impl Animal {
    /// A freshly placed animal, before any behaviour has run.
    pub fn new(
        species: usize,
        model_height: f32,
        heading: f32,
        herd: usize,
        offset: Vec2,
        altitude: f32,
    ) -> Self {
        let info = &content::SPECIES[species];
        let health = match info.danger {
            content::Danger::Harmless => 1.5,
            content::Danger::DangerousIfWounded => 2.5,
            content::Danger::ExtremelyDangerous => 3.5,
        };
        Self {
            species,
            // Hit spheres and attack reach scale with the real model.
            scale: (model_height / 3.0).clamp(0.45, 1.3),
            health,
            max_health: health,
            behaviour: Behaviour::of(info),
            herd,
            offset,
            heading,
            walk_speed: match info.danger {
                content::Danger::Harmless => 1.15,
                content::Danger::DangerousIfWounded => 1.3,
                content::Danger::ExtremelyDangerous => 1.6,
            },
            activity: Activity::Idle,
            state_age: 0.0,
            walk: 0.0,
            step: 0.0,
            gait: 0.0,
            fright: 0.0,
            altitude,
            flight: (altitude > 0.0).then_some(Flight {
                target: Vec2::ZERO,
                climbing: true,
            }),
            alert: 0.0,
            attack_in: 0.0,
            spotted: 0.0,
            leap: 0.0,
            slide: 0.0,
            slide_dir: Vec2::ZERO,
            dead: None,
            fallen: 0.0,
            height: model_height,
            // A model with no art still needs a sensible flank to fall on.
            low: Vec2::new(-0.7, 0.0),
            rest: Vec3::ZERO,
            settled: false,
            carried: false,
            asleep: false,
            feasting: false,
            bleeding: 0.0,
            drip: 0.0,
        }
    }
}

/// The animal the main menu shows. It runs the same behaviour as a wild animal
/// but never notices the hunter, since the camera stands in for him there.
#[derive(Component)]
pub struct MenuAnimal;

/// One roaming group. Animals steer to a slot around the centre, so the group
/// moves together without any per-animal pathfinding.
pub struct Herd {
    pub center: Vec2,
    pub target: Vec2,
    /// Seconds until a new wander target is chosen.
    pub timer: f32,
    /// Seconds of herd-wide panic; shooting one member spooks the rest.
    pub alarm: f32,
    pub panic_from: Vec2,
    /// Herds alternate between walking to a new spot and grazing in place.
    pub resting: bool,
    /// Territory the herd stays inside, so the menu animal cannot wander out of
    /// the dressing around it.
    pub home: Vec2,
    pub wander: f32,
}

#[derive(Resource, Default)]
pub struct Herds {
    pub groups: Vec<Herd>,
    rng: Rng,
    /// Dinosaurs a poacher reached this frame, put down after the loop.
    pub strikes: Vec<Entity>,
}

/// Ambient creatures every island carries: `PlaceCharacters` spawns
/// `5 + OptDens` of them, scattered within `siRand(10040)` of the hunter.
const AMBIENTS: usize = 5;
/// Quarry animals: four of the island's smaller species plus `10 + 2*OptDens`
/// of the target species — five in total when the target is the T-Rex.
const QUARRY: usize = 10;
const QUARRY_STARTERS: usize = 4;
/// `siRand(10040)` world units at 128 to the metre.
const AMBIENT_RADIUS: f32 = 10040.0 / 128.0;
/// Quarry never spawns within `256 * 40` Manhattan units of the hunter.
const QUARRY_KEEP_OUT: f32 = 256.0 * 40.0 / 128.0;

/// The three smaller species the originals sprinkle in among the quarry, in
/// each game's own character-table order.
fn small_species(kind: MapKind) -> [usize; 3] {
    match kind {
        // Parasaurolophus, Pachycephalosaurus, Stegosaurus.
        MapKind::Carnivores => [0, 1, 3],
        // Parasaurolophus, Ankylosaurus, Stegosaurus.
        MapKind::Carnivores2 | MapKind::IceAge => [0, 2, 3],
    }
}

/// The ambient wildlife of an island. Carnivores picks between its three
/// (`rRand(2)` in `PlaceCharacters`); Carnivores 2 added three more.
fn ambient_pool(kind: MapKind) -> &'static [usize] {
    const CARNIVORES: [usize; 3] = [content::MOSCHOPS, content::GALLIMIMUS, content::DIMORPHODON];
    const CARNIVORES2: [usize; 6] = [
        content::MOSCHOPS,
        content::GALLIMIMUS,
        content::DIMORPHODON,
        content::PTERANODON,
        content::DIMETRODON,
        content::BRACHIOSAURUS,
    ];
    // Ice Age's wildlife is its own: the Archaeopteryx, out of `Archeo.car`.
    const ICE_AGE: [usize; 1] = [content::ARCHAEOPTERYX];
    match kind {
        MapKind::Carnivores => &CARNIVORES,
        MapKind::Carnivores2 => &CARNIVORES2,
        MapKind::IceAge => &ICE_AGE,
    }
}

/// Where a flier starts, in metres above the ground.
fn hover_height(species: usize) -> f32 {
    match species {
        content::DIMORPHODON => 16.0,
        content::PTERANODON => 22.0,
        content::ARCHAEOPTERYX => 9.0,
        _ => 0.0,
    }
}

/// The band a flier works in: it beats up to the top, then glides down to the
/// bottom. `AnimateDimor` climbs to `+4048` units (31.6 m) and glides to
/// `+1800` (14 m); the larger Pteranodon keeps a higher band.
fn flight_band(species: usize) -> (f32, f32) {
    match species {
        content::PTERANODON => (18.0, 40.0),
        content::ARCHAEOPTERYX => (7.0, 20.0),
        _ => (14.0, 32.0),
    }
}

/// Populates the island the way `PlaceCharacters` does: first a handful of
/// ambient creatures close around the hunter, then the quarry spread across
/// the whole island. The four small quarry starters are drawn from the
/// island's roster, so its grade decides what lives there; the quarry the
/// hunter picked always comes, whatever its grade. The ambient beds are the
/// map kind's own list. Returns the number of huntable animals, which the HUD
/// shows as the trophy goal.
pub fn spawn_animals(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    images: &mut Assets<Image>,
    kind: MapKind,
    spawn: Vec3,
    limit: f32,
    target: usize,
    roster: &[usize],
    height: &dyn Fn(f32, f32) -> f32,
    water: &dyn Fn(f32, f32) -> bool,
) -> u32 {
    debug_assert!(target < content::HUNTABLE, "ambients are not quarry");
    let mut loaded: HashMap<usize, Option<AnimalArt>> = HashMap::new();
    let mut rng = Rng::new(0x00D1_005E ^ ((target as u64) << 8));
    let mut groups: Vec<Herd> = Vec::new();
    let mut quarry = 0;

    let pool = ambient_pool(kind);
    for _ in 0..AMBIENTS {
        let species = pool[pick(&mut rng, pool.len())];
        let Some(position) = place_on_land(
            height,
            water,
            limit,
            &mut rng,
            spawn.xz(),
            AMBIENT_RADIUS,
            None,
        ) else {
            continue;
        };
        let visual = visual_for(species, kind, &mut loaded, materials, images);
        let herd = groups.len();
        spawn_animal(
            commands,
            meshes,
            materials,
            species,
            position,
            rng.next_f32() * TAU,
            herd,
            Vec2::ZERO,
            hover_height(species),
            visual,
        );
        groups.push(resting_group(position, &mut rng));
    }
    let ambients = groups.len();

    // The starters are the island's own small animals: its roster, not the
    // map kind's list, because a shared herbivore still has to belong to the
    // island's game to be stocked on it.
    let small: Vec<usize> = small_species(kind)
        .iter()
        .copied()
        .filter(|species| roster.contains(species))
        .collect();
    let count = if target == content::TYRANNOSAURUS_REX {
        5
    } else {
        QUARRY
    };
    for index in 0..count {
        let species = if index < QUARRY_STARTERS && !small.is_empty() {
            small[pick(&mut rng, small.len())]
        } else {
            target
        };
        let Some(position) = place_on_land(
            height,
            water,
            limit,
            &mut rng,
            spawn.xz(),
            limit - 60.0,
            Some((spawn.xz(), QUARRY_KEEP_OUT)),
        ) else {
            continue;
        };
        let visual = visual_for(species, kind, &mut loaded, materials, images);
        let herd = groups.len();
        spawn_animal(
            commands,
            meshes,
            materials,
            species,
            position,
            rng.next_f32() * TAU,
            herd,
            Vec2::ZERO,
            0.0,
            visual,
        );
        groups.push(resting_group(position, &mut rng));
        quarry += 1;
    }

    // A poacher is a rare visitor, and not part of the day's bag: he is on the
    // island for its trophies, not to be one.
    if rng.next_f32() < POACHER_CHANCE {
        if let Some(position) = place_on_land(
            height,
            water,
            limit,
            &mut rng,
            spawn.xz(),
            limit - 80.0,
            Some((spawn.xz(), 70.0)),
        ) {
            let visual = visual_for(content::POACHER, kind, &mut loaded, materials, images);
            let herd = groups.len();
            spawn_animal(
                commands,
                meshes,
                materials,
                content::POACHER,
                position,
                rng.next_f32() * TAU,
                herd,
                Vec2::ZERO,
                0.0,
                visual,
            );
            groups.push(resting_group(position, &mut rng));
        }
    }

    info!(
        ambients,
        quarry,
        target_species = %content::SPECIES[target].name,
        "island populated"
    );
    commands.insert_resource(Herds {
        groups,
        rng,
        strikes: Vec::new(),
    });
    quarry
}

fn pick(rng: &mut Rng, count: usize) -> usize {
    ((rng.next_f32() * count as f32) as usize).min(count - 1)
}

/// One animal per wander group, so every creature picks its own ground the
/// way the originals' `SetNewTargetPlace` does.
fn resting_group(position: Vec3, rng: &mut Rng) -> Herd {
    Herd {
        center: position.xz(),
        target: position.xz(),
        timer: 2.0 + rng.next_f32() * 6.0,
        alarm: 0.0,
        panic_from: position.xz(),
        resting: true,
        home: position.xz(),
        wander: 160.0,
    }
}

/// `CheckPlaceCollisionP`: dry, walkable ground inside the map, optionally at a
/// Manhattan distance from the hunter.
fn place_on_land(
    height: &dyn Fn(f32, f32) -> f32,
    water: &dyn Fn(f32, f32) -> bool,
    limit: f32,
    rng: &mut Rng,
    around: Vec2,
    radius: f32,
    keep_out: Option<(Vec2, f32)>,
) -> Option<Vec3> {
    for _ in 0..240 {
        let point = around
            + Vec2::new(rng.next_f32() * 2.0 - 1.0, rng.next_f32() * 2.0 - 1.0) * radius;
        if point.x.abs() > limit || point.y.abs() > limit {
            continue;
        }
        if let Some((centre, distance)) = keep_out {
            if (point.x - centre.x).abs() + (point.y - centre.y).abs() < distance {
                continue;
            }
        }
        if water(point.x, point.y) {
            continue;
        }
        let ground = height(point.x, point.y);
        if ground < 0.5 {
            continue;
        }
        let mut level = true;
        for (dx, dz) in [(-1.3, -1.3), (1.3, -1.3), (-1.3, 1.3), (1.3, 1.3)] {
            if (height(point.x + dx, point.y + dz) - ground).abs() > 1.6 {
                level = false;
                break;
            }
        }
        if !level {
            continue;
        }
        return Some(Vec3::new(point.x, ground, point.y));
    }
    None
}

/// An animal's model with the materials for its two surface passes.
#[derive(Clone)]
pub struct AnimalArt {
    pub model: Arc<Model>,
    /// The solid surface. Black texels stay black here: only `sfOpacity` faces
    /// treat black as transparent.
    pub material: Handle<StandardMaterial>,
    /// The `sfOpacity` faces, with the colour-keyed texture, and their corners.
    pub cutout: Option<(Handle<StandardMaterial>, Vec<usize>)>,
}

fn visual_for(
    species: usize,
    kind: MapKind,
    loaded: &mut HashMap<usize, Option<AnimalArt>>,
    materials: &mut Assets<StandardMaterial>,
    images: &mut Assets<Image>,
) -> Option<AnimalArt> {
    loaded
        .entry(species)
        .or_insert_with(|| art_for(kind, species, materials, images))
        .clone()
}

/// Loads a species' model and builds the materials its faces need.
pub fn art_for(
    kind: MapKind,
    species: usize,
    materials: &mut Assets<StandardMaterial>,
    images: &mut Assets<Image>,
) -> Option<AnimalArt> {
    match dino::load(kind, species) {
        Ok(model) => Some(art_from_model(&model, materials, images)),
        Err(error) => {
            warn!("{error}; using a stand-in");
            None
        }
    }
}

/// Builds the materials for an already loaded model.
pub fn art_from_model(
    model: &Arc<Model>,
    materials: &mut Assets<StandardMaterial>,
    images: &mut Assets<Image>,
) -> AnimalArt {
    let material = materials.add(StandardMaterial {
        base_color_texture: Some(images.add(dino::build_texture(model))),
        perceptual_roughness: 0.9,
        unlit: true,
        ..default()
    });
    let corners = dino::cutout_corners(model);
    let cutout = (!corners.is_empty()).then(|| {
        let material = materials.add(StandardMaterial {
            base_color_texture: Some(images.add(dino::build_keyed_texture(model))),
            perceptual_roughness: 0.9,
            unlit: true,
            alpha_mode: AlphaMode::Mask(0.5),
            ..default()
        });
        (material, corners)
    });
    AnimalArt {
        model: model.clone(),
        material,
        cutout,
    }
}

/// The meshes and materials an animal is drawn with.
pub struct AnimalMesh {
    pub material: Handle<StandardMaterial>,
    pub mesh: Handle<Mesh>,
    pub cutout: Option<(Handle<StandardMaterial>, Handle<Mesh>)>,
    /// Every mesh of the model with the corners it drew, so the vertex
    /// animation can keep all of them in step.
    pub parts: Vec<(Handle<Mesh>, Vec<usize>)>,
}

pub fn build_animal_mesh(art: &AnimalArt, meshes: &mut Assets<Mesh>) -> AnimalMesh {
    let mut surface = dino::plain_corners(&art.model);
    if surface.is_empty() {
        surface = (0..art.model.vertices.len()).collect();
    }
    let mesh = meshes.add(dino::build_mesh_part(&art.model, &surface));
    let mut parts = vec![(mesh.clone(), surface)];
    let cutout = art.cutout.as_ref().map(|(material, corners)| {
        let part = meshes.add(dino::build_mesh_part(&art.model, corners));
        parts.push((part.clone(), corners.clone()));
        (material.clone(), part)
    });
    AnimalMesh {
        material: art.material.clone(),
        mesh,
        cutout,
        parts,
    }
}

#[allow(clippy::too_many_arguments)]
fn spawn_animal(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    species: usize,
    position: Vec3,
    heading: f32,
    herd: usize,
    offset: Vec2,
    altitude: f32,
    visual: Option<AnimalArt>,
) {
    let info = &content::SPECIES[species];
    let model_height = visual.as_ref().map_or(3.0, |art| art.model.height);
    let mut animal = Animal::new(species, model_height, heading, herd, offset, altitude);
    if let Some(art) = visual.as_ref() {
        // How far the model reaches below its origin on each axis, in its own
        // axes: measured once, so the topple is cheap.
        animal.low = art.model.vertices.iter().fold(
            Vec2::new(f32::MAX, f32::MAX),
            |low, vertex| Vec2::new(low.x.min(vertex[0]), low.y.min(vertex[1])),
        );
    }
    if let Some(flight) = animal.flight.as_mut() {
        flight.target = position.xz();
    }
    let root_scale = if visual.is_some() {
        Vec3::ONE
    } else {
        let scale = animal.scale;
        Vec3::new(scale, scale, scale * 1.6)
    };

    let mut entity = commands.spawn((
        HuntWorld,
        animal,
        Transform::from_translation(position + Vec3::Y * altitude)
            .with_rotation(Quat::from_rotation_y(heading))
            .with_scale(root_scale),
        Visibility::default(),
    ));

    match visual {
        Some(art) => {
            let built = build_animal_mesh(&art, meshes);
            entity.insert((
                Mesh3d(built.mesh.clone()),
                MeshMaterial3d(built.material.clone()),
                DinoVisual {
                    model: art.model.clone(),
                    parts: built.parts,
                    animation: 0,
                    phase: 0.0,
                    previous: 0,
                    previous_phase: 0.0,
                    blend: 1.0,
                    die: art.model.find_animation(&["die"]),
                    sleep: art.model.find_animation(&["slp", "sleep"]),
                },
            ));
            if let Some((material, mesh)) = built.cutout {
                entity.with_children(|parent| {
                    parent.spawn((Mesh3d(mesh), MeshMaterial3d(material)));
                });
            }
        }
        None => {
            let mesh = meshes.add(Capsule3d::new(0.7, 2.0));
            let material = materials.add(StandardMaterial {
                base_color: species_color(info),
                perceptual_roughness: 0.9,
                ..default()
            });
            entity.insert((Mesh3d(mesh), MeshMaterial3d(material)));
        }
    }
}

/// Live render state for an animal's CAR mesh.
#[derive(Component)]
pub struct DinoVisual {
    pub model: Arc<Model>,
    /// Every mesh of the model with the corners it drew, so the animation can
    /// write the matching poses into each of them.
    pub parts: Vec<(Handle<Mesh>, Vec<usize>)>,
    pub animation: usize,
    pub phase: f32,
    /// The clip on its way out, and where in it the fade left it. A clip change
    /// is a cut without these: the phones' clips start on very different poses,
    /// so a walk became a run in one frame and the animal jerked.
    pub previous: usize,
    pub previous_phase: f32,
    /// How far the fade from `previous` to `animation` has run, 0 to 1.
    pub blend: f32,
    /// The model's own death clip (`Par_die`, `Tx_die1`, ...), looked up once.
    /// Every species in all three games has one.
    pub die: Option<usize>,
    /// Its sleep clip (`Par_slp`), which a tranquilized animal holds.
    pub sleep: Option<usize>,
}

/// Seconds a clip change takes to cross-fade. Long enough to read as a change
/// of gait rather than a cut, short enough that a charge still lands.
const CROSSFADE: f32 = 0.28;

/// Advances each animal's vertex animation and swaps clips when its activity
/// changes. The CAR data stores absolute poses, so this only rewrites positions.
pub fn animate_dinos(
    time: Res<Time>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut animals: Query<(&Animal, &mut DinoVisual)>,
) {
    let dt = time.delta_secs().min(0.1);
    let elapsed = time.elapsed_secs();
    for (animal, mut visual) in &mut animals {
        let wanted = animation_for(&visual, animal, elapsed);
        if wanted != visual.animation {
            // The outgoing clip keeps running through the fade, so the animal
            // eases out of the pose it was in instead of jumping to the new
            // clip's first frame.
            visual.previous = visual.animation;
            visual.previous_phase = visual.phase;
            visual.animation = wanted;
            visual.phase = 0.0;
            visual.blend = 0.0;
        } else {
            visual.phase += dt;
        }
        visual.previous_phase += dt;
        visual.blend = (visual.blend + dt / CROSSFADE).min(1.0);
        // A death clip plays once and holds its last frame; a sleeper keeps
        // breathing, and everything alive loops.
        let looping = animal.dead.is_none() || animal.asleep;
        let mut positions = visual.model.pose(wanted, visual.phase, looping);
        if visual.blend < 1.0 {
            let from = visual.model.pose(visual.previous, visual.previous_phase, looping);
            positions = blend_poses(&from, &positions, visual.blend);
        }
        for (handle, corners) in &visual.parts {
            if let Some(mut mesh) = meshes.get_mut(handle) {
                mesh.insert_attribute(
                    Mesh::ATTRIBUTE_POSITION,
                    corners
                        .iter()
                        .map(|&corner| positions[corner])
                        .collect::<Vec<_>>(),
                );
            }
        }
    }
}

/// Mixes two poses: `k` of the way from `from` to `to`, eased so the change
/// starts and ends gently rather than at a constant rate.
fn blend_poses(from: &[[f32; 3]], to: &[[f32; 3]], k: f32) -> Vec<[f32; 3]> {
    let k = k.clamp(0.0, 1.0);
    let k = k * k * (3.0 - 2.0 * k);
    to.iter()
        .zip(from)
        .map(|(to, from)| {
            [
                from[0] + (to[0] - from[0]) * k,
                from[1] + (to[1] - from[1]) * k,
                from[2] + (to[2] - from[2]) * k,
            ]
        })
        .collect()
}

/// Puts down whatever a poacher reached this frame. The island's animals are
/// his work, so they fall without a trophy or a point to the hunter.
pub fn poacher_strikes(mut herds: ResMut<Herds>, mut animals: Query<&mut Animal>) {
    for entity in herds.strikes.drain(..) {
        let Ok(mut animal) = animals.get_mut(entity) else {
            continue;
        };
        if animal.dead.is_some() {
            continue;
        }
        animal.health = 0.0;
        animal.dead = Some(crate::game::player::CORPSE_HOLD);
        animal.asleep = false;
    }
}

fn animation_for(visual: &DinoVisual, animal: &Animal, elapsed: f32) -> usize {
    let model = &visual.model;
    // A tranquilized animal is asleep, not dead: it holds its own sleep clip
    // (`DIM_SLP`) for as long as the drug lasts.
    if animal.asleep {
        if let Some(index) = visual.sleep {
            return index;
        }
    }
    if animal.dead.is_some() {
        if let Some(index) = visual.die {
            return index;
        }
    }
    // The killer feeds on the kill while the hunter's camera turns over him.
    if animal.feasting {
        // The three games name the bite differently: `Vel_eat`, `Tx_kill` and
        // the Ice Age predators' `Sn_hero` are all the kill it feeds from, and
        // looking for only the first three left the T-Rex and every Ice Age
        // killer walking on the spot over the body.
        if let Some(index) = model.find_animation(&["eat", "fed", "bit", "atk", "kill", "hero"]) {
            return index;
        }
    }
    // `DIM_FLY` beats its wings on the way up; `DIM_FLYP` holds them out to
    // glide down. Both are named in the CAR (`Dim_fly`, `Dim_fly1`).
    if let Some(flight) = animal.flight {
        let keys: &[&str] = if flight.climbing {
            &["fly", "glid"]
        } else {
            &["fly1", "glid", "fly"]
        };
        let found = if flight.climbing {
            model.find_ending("fly")
        } else {
            model.find_ending("fly1")
        };
        return found
            .or_else(|| model.find_animation(keys))
            .unwrap_or(0);
    }
    // `State = 2` and `RAP_JUMP`: a predator that has just spotted the hunter
    // rears, screams or jumps on the spot, and a small one leaps at him.
    if animal.spotted > 0.0 || animal.leap > 0.0 {
        if let Some(index) = model
            .find_animation(&["jmp"])
            .or_else(|| model.find_animation(&["scr", "scream", "see", "sml"]))
        {
            return index;
        }
        return calm_clip(model);
    }
    // An animal that is not actually moving is standing, whatever its activity
    // says. `Idle` always is; `Wander` is only a stride while ground is being
    // covered, so a dino stopped short of its slot, or held at the water's edge,
    // holds a calm clip instead of walking on the spot.
    let standing = animal.activity == Activity::Idle
        || (animal.activity == Activity::Wander && animal.gait < WALKING);
    if standing {
        return resting_clip(model, animal.species, elapsed).unwrap_or_else(|| calm_clip(model));
    }

    let keys: &[&str] = match animal.activity {
        // Standing is answered above, so Idle never asks for a gait here.
        Activity::Wander => &["wlk", "walk"],
        Activity::Flee | Activity::Charge => &["run", "wlk", "walk"],
        Activity::Idle | Activity::Fly => &["fly", "glid"],
    };
    if let Some(index) = model.find_animation(keys) {
        return index;
    }
    // A walker with no walk clip still has to move: the nearest thing to it is a
    // run, then a calm stance rather than a frozen stride. The phones' numbered
    // tables put the walk first, which is the one clip that is right here, so
    // they keep it rather than dropping to the calm pose that stands them still.
    model.find_animation(&["run", "wlk", "walk"]).unwrap_or_else(|| {
        if model.animations.iter().enumerate().any(|(index, _)| !model.named_clip(index)) {
            0
        } else {
            calm_clip(model)
        }
    })
}

/// Metres per second below which a walker counts as standing. Well under the
/// slowest walk (`Animal::walk_speed` starts at 1.15), well over the noise of a
/// frame's rounding.
const WALKING: f32 = 0.12;

/// The first clip that is neither a gait nor a death, for a model with no idle
/// animation of its own: holding a stance reads better than walking on the spot.
///
/// A phone character names none of its clips — they are `<species>_animation_0`
/// and up — so there is nothing to rule out by name and the first one is the
/// walk. Those models hold their calmest clip instead, read off the motion.
fn calm_clip(model: &Model) -> usize {
    let named = model
        .animations
        .iter()
        .enumerate()
        .find(|(index, clip)| {
            let name = clip.name.to_ascii_lowercase();
            model.named_clip(*index)
                && !clip.frames.is_empty()
                && ![
                    "slp", "die", "walk", "wlk", "run", "fly", "glid", "swim", "swm", "fall",
                    "sld", "jmp",
                ]
                .iter()
                .any(|key| name.contains(key))
        })
        .map(|(index, _)| index);
    named.unwrap_or_else(|| model.calm_clip())
}

/// A resting clip to show while standing: the model's idle, look, sniff or feed
/// animations, rotating every few seconds so a calm animal keeps doing
/// something instead of freezing on one pose.
fn resting_clip(model: &Model, species: usize, elapsed: f32) -> Option<usize> {
    const EVERY: f32 = 7.0;
    let mut candidates = [0usize; 8];
    let mut count = 0;
    for (index, clip) in model.animations.iter().enumerate() {
        if clip.frames.is_empty() || count == candidates.len() {
            continue;
        }
        let name = clip.name.to_ascii_lowercase();
        let resting = ["idle", "see", "sml", "eat"]
            .iter()
            .any(|key| name.contains(key));
        let busy = [
            "slp", "die", "walk", "wlk", "run", "fly", "glid", "swim", "swm", "fall", "sld",
            "jmp",
        ]
        .iter()
        .any(|key| name.contains(key));
        if resting && !busy {
            candidates[count] = index;
            count += 1;
        }
    }
    if count == 0 {
        // A phone character names none of its clips. It has still poses all the
        // same — an idle, a sleep — so the turn is taken through the clips that
        // barely move instead of freezing on one forever.
        let calm = model.calm_clips();
        if calm.is_empty() {
            return None;
        }
        let slot = (elapsed / EVERY) as u64;
        let pick = (slot.wrapping_mul(0x9E37_79B9) ^ ((species as u64) << 17)) % calm.len() as u64;
        return Some(calm[pick as usize]);
    }
    let slot = (elapsed / EVERY) as u64;
    // Species and slot pick the clip, so neighbouring animals are not in step.
    let pick = (slot.wrapping_mul(0x9E37_79B9) ^ ((species as u64) << 17)) % count as u64;
    Some(candidates[pick as usize])
}

fn species_color(info: &content::Species) -> Color {
    match info.diet {
        content::Diet::Meat => Color::srgb(0.36, 0.25, 0.18),
        content::Diet::Everything => Color::srgb(0.30, 0.21, 0.16),
        content::Diet::Plants => Color::srgb(0.31, 0.35, 0.20),
    }
}

/// Moves each herd's centre toward a new wander target and ages its alarm.
pub fn roam_herds(
    time: Res<Time>,
    terrain: Option<Res<ActiveTerrain>>,
    mut herds: ResMut<Herds>,
) {
    let dt = time.delta_secs().min(0.05);
    if dt <= 0.0 {
        return;
    }
    let limit = terrain
        .as_ref()
        .map(|terrain| terrain.limit())
        .unwrap_or(world::WORLD_HALF - 6.0);
    let wet = |x: f32, z: f32| match terrain.as_ref() {
        Some(terrain) => terrain.is_water(x, z),
        None => world::terrain_height(x, z) < 0.85,
    };

    let Herds { groups, rng, .. } = &mut *herds;
    for herd in groups.iter_mut() {
        herd.alarm = (herd.alarm - dt).max(0.0);
        herd.timer -= dt;
        if herd.timer <= 0.0 {
            if herd.resting {
                let angle = rng.next_f32() * TAU;
                let distance = 40.0 + rng.next_f32() * 120.0;
                let candidate = herd.center + Vec2::new(angle.cos(), angle.sin()) * distance;
                let candidate = Vec2::new(
                    candidate.x.clamp(-limit, limit),
                    candidate.y.clamp(-limit, limit),
                );
                // Keep the herd inside its own territory.
                let offset = candidate - herd.home;
                let reach = offset.length();
                let candidate = if reach > herd.wander {
                    herd.home + offset / reach * herd.wander
                } else {
                    candidate
                };
                if !wet(candidate.x, candidate.y) {
                    herd.target = candidate;
                    herd.resting = false;
                    herd.timer = 10.0 + rng.next_f32() * 14.0;
                } else {
                    herd.timer = 2.0;
                }
            } else {
                // Arrived: graze for a while before moving again.
                herd.resting = true;
                herd.timer = 6.0 + rng.next_f32() * 10.0;
            }
        }

        if herd.resting {
            continue;
        }

        let to_target = herd.target - herd.center;
        if to_target.length() > 2.0 {
            let next = herd.center + to_target.normalize() * 1.05 * dt;
            if !wet(next.x, next.y) {
                herd.center = next;
            } else {
                herd.resting = true;
                herd.timer = 2.0;
            }
        } else {
            herd.resting = true;
            herd.timer = 6.0 + rng.next_f32() * 10.0;
        }
    }
}

/// Senses the hunter, picks an activity per animal, and moves it. Keeping the
/// decision and the steering in one place means a richer simulation (wind
/// scent, pack tactics, attacks) can be added here without touching the rest.
pub fn behave(
    mut commands: Commands,
    time: Res<Time>,
    mut session: ResMut<HuntSession>,
    selection: Res<HuntSelection>,
    terrain: Option<Res<ActiveTerrain>>,
    climate: Res<Climate>,
    assets: Res<AssetServer>,
    mut steps: ResMut<StepVoices>,
    player: Query<&Transform, (With<Player>, Without<Animal>)>,
    mut herds: ResMut<Herds>,
    mut animals: Query<(
        Entity,
        &mut Animal,
        &mut Transform,
        Option<&MenuAnimal>,
        Option<&DinoVisual>,
    )>,
    mut last_shots: Local<u32>,
) {
    let dt = time.delta_secs().min(0.05);
    let Ok(camera) = player.single() else {
        return;
    };
    let player_pos = camera.translation;
    let limit = terrain
        .as_ref()
        .map(|terrain| terrain.limit())
        .unwrap_or(world::WORLD_HALF - 6.0);
    let height = |x: f32, z: f32| {
        terrain
            .as_ref()
            .map(|terrain| terrain.height(x, z))
            .unwrap_or_else(|| world::terrain_height(x, z))
    };
    let wet = |x: f32, z: f32| match terrain.as_ref() {
        Some(terrain) => terrain.is_water(x, z),
        None => world::terrain_height(x, z) < 0.85,
    };

    // A shot is a noise event: loud weapons carry further than the X-Bow.
    if *last_shots > session.shots {
        *last_shots = session.shots;
    }
    let fired = session.shots != *last_shots;
    *last_shots = session.shots;
    let noise = crate::game::armoury::noise(session.weapon);
    if fired {
        for herd in &mut herds.groups {
            if herd.center.distance(player_pos.xz()) < noise {
                herd.alarm = herd.alarm.max(8.0);
                herd.panic_from = player_pos.xz();
            }
        }
    }

    // Where the island's dinosaurs stand this frame, so a poacher can pick his
    // quarry from them before the loop starts moving the herds.
    let mut dinos: Vec<(Entity, Vec3)> = Vec::new();
    for (entity, animal, transform, _, _) in animals.iter() {
        if animal.species != content::POACHER && animal.dead.is_none() {
            dinos.push((entity, transform.translation));
        }
    }

    for (entity, mut animal, mut transform, menu_animal, visual) in &mut animals {
        if let Some(remaining) = animal.dead {
            let remaining = (remaining - dt).max(0.0);
            animal.dead = Some(remaining);
            if animal.carried {
                // The magnet has it: the transport owns the transform now, so
                // the topple must not drag the body back down to the ground.
                if remaining <= 0.0 {
                    commands.entity(entity).despawn();
                }
                continue;
            }
            if !animal.settled {
                animal.rest = transform.translation;
                animal.settled = true;
            }
            animal.fallen += dt;
            // A flier dies in the air and drops out of it: its model carries
            // only wing beats, so there is no death clip to lay it out, and the
            // originals leave no body behind — it falls and is gone, instead of
            // hanging where the wings were or standing on the ground.
            if animal.flight.is_some() {
                let ground = height(animal.rest.x, animal.rest.z);
                let drop = 0.5 * 9.81 * animal.fallen * animal.fallen;
                let y = (animal.rest.y - drop).max(ground);
                transform.translation = Vec3::new(animal.rest.x, y, animal.rest.z);
                transform.rotation = Quat::from_rotation_y(animal.heading)
                    * Quat::from_rotation_z(animal.fallen * 2.8);
                if y <= ground + 0.05 || remaining <= 0.0 {
                    commands.entity(entity).despawn();
                }
                continue;
            }
            // The models carry their own death and sleep clips (`Par_die`,
            // `Tx_die1`, `Rap_slp`), and those clips are what the console
            // played: they lay the animal out on the ground themselves. The
            // rigid topple below is only for a model that has neither.
            let posed = visual.is_some_and(|visual| visual.die.is_some() || animal.asleep);
            if posed {
                transform.translation = animal.rest;
                transform.rotation = Quat::from_rotation_y(animal.heading);
            } else {
                let roll = (animal.fallen / 1.1).clamp(0.0, 1.0) * FRAC_PI_2;
                // The topple turns the model about its feet, which swings the
                // body over onto one flank. Without a lift that flank goes
                // through the terrain — the whole animal used to sink halfway
                // in. Raising it by the drop of its lowest corner for the angle
                // it has reached keeps that corner on the ground all the way
                // over.
                let drop = animal.low.x * roll.sin() + animal.low.y * roll.cos();
                transform.translation = animal.rest - Vec3::Y * drop;
                transform.rotation = Quat::from_rotation_y(animal.heading)
                    * Quat::from_rotation_z(roll);
            }
            if remaining <= 0.0 {
                commands.entity(entity).despawn();
            }
            continue;
        }

        let position = transform.translation;
        if animal.flight.is_some() {
            fly(
                &mut animal,
                &mut transform,
                dt,
                position,
                player_pos,
                limit,
                &height,
                &mut herds.rng,
            );
            continue;
        }
        let to_player = player_pos - position;
        let distance = to_player.length();
        // A poacher hunts the island's dinosaurs and, when the hunter is the
        // nearer target, the hunter. `chase` is the point his run aims at.
        let poacher = animal.species == content::POACHER;
        let mut chase = player_pos;
        let mut chase_prey: Option<Entity> = None;
        if poacher {
            let mut nearest = POACHER_REACH;
            for &(prey, at) in &dinos {
                if prey == entity {
                    continue;
                }
                let gap = at.distance(position);
                if gap < nearest {
                    nearest = gap;
                    chase_prey = Some(prey);
                    chase = at;
                }
            }
            if distance < nearest.min(POACHER_PLAYER_REACH) {
                chase_prey = None;
                chase = player_pos;
            } else if chase_prey.is_none() {
                // Nothing within reach: he works his own ground until he
                // crosses a trail again.
                chase = position;
            }
        }
        let to_chase = chase - position;
        let chase_gap = to_chase.length();
        let behaviour = animal.behaviour;
        let forward = Vec3::new(-animal.heading.sin(), 0.0, -animal.heading.cos());
        let (herd_center, herd_alarm) = herds
            .groups
            .get(animal.herd)
            .map(|herd| (herd.center, herd.alarm))
            .unwrap_or((position.xz(), 0.0));

        // ---- CheckAfraid, as the originals weigh it -------------------
        // `kR` rises with distance; below one the animal has noticed the
        // hunter. Facing, scent on the wind and the species' own senses all
        // scale that same number, so a downwind approach is spotted far
        // sooner than a stalk into the wind. The menu's animal has no hunter
        // to notice, so it only ever wanders.
        let aware = menu_animal.is_none();
        let mut fright = 0.0f32;
        let mut seen_now = false;

        if aware {
            let mut senses = content::senses(animal.species);
            // Camouflage hides the hunter from sight and cover scent from the
            // nose. Both work the way the originals' percentages read: the
            // animal has to be that much closer to notice.
            if selection.equipped(content::CAMOUFLAGE) {
                senses.look /= content::EQUIPMENT[content::CAMOUFLAGE].score;
            }
            if selection.equipped(content::COVER_SCENT) {
                senses.smell /= content::EQUIPMENT[content::COVER_SCENT].score;
            }
            // The weather shortens every sense: an animal sees, smells and
            // hears the hunter through whatever is falling between them.
            let weather = climate.senses();
            senses.look /= weather.look;
            senses.smell /= weather.smell;
            let toward = Vec3::new(to_player.x, 0.0, to_player.z).normalize_or_zero();
            let k_r = distance / 30.0 * 2.5 / (1.5 + SENSITIVITY);
            if k_r <= 2.0 {
                let klook = -forward.dot(toward);
                let kwind = climate.wind_vector().dot(toward) / 10.0;

                let mut k_look = k_r * ((klook + 3.0) / 3.0) / senses.look;
                if !sight_blocked(&height, position + Vec3::Y * 1.7, player_pos) {
                    k_look *= 1.3;
                }
                let mut k_smell =
                    k_r * ((kwind + 2.5) / 2.5) * ((klook + 4.0) / 4.0) / senses.smell;
                if kwind > 0.0 {
                    k_smell *= 2.0;
                }

                let k_res = k_look.min(k_smell);
                if k_res < 1.0 {
                    seen_now = k_look < k_smell;
                    // `AfraidTime`: the longer it was in doubt, the shorter the alarm.
                    fright = (1.0 / (k_res + 0.1) * 10.0).min(60.0);
                }
            }

            // Gunfire is heard through the species' own hearing.
            if fired && distance < noise * senses.hear * weather.hear {
                fright = fright.max(HEARD_ALARM);
            }
        }
        animal.fright = animal.fright.max(fright);
        animal.fright = (animal.fright - dt).max(0.0);
        animal.alert = (animal.fright / 10.0).clamp(0.0, 1.0);

        // A spooked animal spooks its whole herd.
        if seen_now {
            if let Some(herd) = herds.groups.get_mut(animal.herd) {
                herd.alarm = herd.alarm.max(6.0);
                herd.panic_from = player_pos.xz();
            }
        }

        let wounded = animal.health < animal.max_health;
        let aggression = behaviour.aggression;
        let threatened = aware && (animal.fright > 0.0 || herd_alarm > 0.0);
        let slot_distance = position.xz().distance(herd_center + animal.offset);

        let next = if animal.activity == Activity::Charge
            && animal.state_age < 12.0
            && distance < CHARGE_RANGE
        {
            Activity::Charge
        } else if animal.activity == Activity::Flee && animal.fright > 0.0 {
            Activity::Flee
        } else if threatened {
            // Only a species that fights back closes in; everything else runs.
            if aggression > 0.0 && (seen_now || wounded || aggression >= 0.5) {
                Activity::Charge
            } else {
                Activity::Flee
            }
        } else if aggression > 0.0 && wounded && animal.alert > 0.3 {
            Activity::Charge
        } else if animal.activity == Activity::Wander && slot_distance > 2.2 {
            // Keep walking once started, so animals do not flicker between
            // strolling and standing on the threshold. The threshold is the
            // same 2.2 m the walk below actually covers, so the state cannot
            // sit at Wander with nowhere left to step.
            Activity::Wander
        } else if slot_distance > 3.0 {
            Activity::Wander
        } else {
            Activity::Idle
        };

        // A poacher keeps his own counsel: whatever he has found, he goes for
        // it, and the hunter is just one more animal on the island to him.
        let next = if poacher && (chase_prey.is_some() || distance < POACHER_PLAYER_REACH) {
            Activity::Charge
        } else {
            next
        };

        if next != animal.activity {
            let charging = next == Activity::Charge && animal.activity != Activity::Charge;
            animal.activity = next;
            animal.state_age = 0.0;
            animal.leap = 0.0;
            animal.slide = 0.0;
            if charging {
                animal.spotted = SPOTTED;
            }
        } else {
            animal.state_age += dt;
        }

        // A charger that gets to the hunter kills him outright. Every
        // `Animate...` in the console calls `AddDeadBody` at touching distance,
        // which sets `MyHealth = 0` and leaves the animal eating: there is no
        // trading of blows, one bite is the hunt. Harmless species never charge.
        animal.attack_in = (animal.attack_in - dt).max(0.0);
        animal.spotted = (animal.spotted - dt).max(0.0);
        animal.leap = (animal.leap - dt).max(0.0);
        animal.slide = (animal.slide - dt).max(0.0);
        // A poacher shoots: the DB shotgun he carries reaches across a clearing,
        // so the hunter has to break his line instead of waiting for a bite.
        // Every other animal still has to reach him.
        let reach = if poacher {
            POACHER_SHOT
        } else {
            bite_reach(animal.scale)
        };
        // The camera is the hunter's eye, 1.7 m above his feet: the console
        // compared `PlayerY`, which is where he stands.
        let level = if poacher {
            14.0
        } else {
            1.2 + animal.scale
        };
        let loaded = !poacher || animal.attack_in <= 0.0;
        if animal.activity == Activity::Charge
            && animal.spotted <= 0.0
            && chase_gap < reach
            && (chase.y - position.y - EYE_HEIGHT).abs() < level
            && loaded
        {
            if poacher {
                animal.attack_in = POACHER_RELOAD;
                // His gun is out there with him, so the report has to come
                // from where he stands and fall away as the hunter moves off.
                audio::play_at(
                    &mut commands,
                    assets.load("original/c2/WEAPONS/shotgun_1.wav"),
                    position,
                    0.75,
                    audio::GUNSHOT_RANGE,
                    player_pos,
                );
                // ...and his blast has to be seen where the report came from:
                // a man shooting at the hunter with no flash read as a noise.
                session.poacher_blast =
                    Some(position + forward * 0.6 + Vec3::Y * 1.45 * animal.scale.max(0.9));
            }
            if let Some(prey) = chase_prey {
                // A poacher's kill, not the hunter's: the animal goes down
                // where it stands and no shot is ever taken for it.
                herds.strikes.push(prey);
            } else {
                // `AddDeadBody` lays a body in front of the killer — 170 units
                // out, 200 for the Spinosaurus, 320 for the Ceratosaurus and
                // right under the Tyrannosaurus — and the demo camera orbits
                // that body, not the hunter.
                let out = match animal.species {
                    8 => 200.0,  // Spinosaurus
                    9 => 320.0,  // Ceratosaurus
                    content::TYRANNOSAURUS_REX => 0.0,
                    _ => 170.0,
                } / 128.0;
                session.death_at = position + forward * out * animal.scale;
                session.death_from = position;
                session.health = 0.0;
                session.hit_flash = 0.8;
                session.death_time = 0.0;
                session.killer_species = Some(animal.species);
                animal.feasting = true;
            }
        }

        let mut direction = Vec3::ZERO;
        let mut speed = 0.0;
        let mut aim = None;
        match animal.activity {
            Activity::Charge => {
                // `AnimateRaptor` and `AnimateTRex` steer the body with its own
                // heading, not down the bearing to the hunter: the animal turns,
                // then runs, so its charge arcs in and can overshoot instead of
                // sliding sideways while its legs point elsewhere.
                let flat = Vec3::new(to_chase.x, 0.0, to_chase.z).normalize_or_zero();
                let mut want = (-flat.x).atan2(-flat.z);
                if animal.spotted > 0.0 {
                    // `State = 2`: it has just noticed him, so it stands and
                    // comes round to face him (the see, scream or jump plays).
                } else if animal.slide > 0.0 {
                    direction = Vec3::new(animal.slide_dir.x, 0.0, animal.slide_dir.y);
                    speed = behaviour.run_speed * 0.55;
                } else if animal.leap > 0.0 {
                    // `RAP_JUMP`: the lunge keeps the heading it left the ground
                    // with, and `SKIPROT` holds the body from turning.
                    direction = forward;
                    speed = behaviour.run_speed;
                } else {
                    // `tgalpha += sin(RealTime / 824) / 2`: a predator that
                    // starts its run from far out weaves on the way in, which is
                    // what walks it around to the hunter's side.
                    let small = animal.scale < 1.0;
                    if chase_gap > if small { 6.4 } else { 22.0 } {
                        let weave = if small { 0.5 } else { 1.0 / 6.0 };
                        want += (time.elapsed_secs() / 0.824).sin() * weave;
                    }
                    let error = ((want - animal.heading + PI).rem_euclid(TAU) - PI).abs();
                    // `curspeed *= 2 - 2 * drspd / pi` past a right angle, and
                    // its walk phase until it is pointed within a radian.
                    let factor = (2.0 - 2.0 * error / PI).clamp(0.0, 1.0);
                    // Close in, a predator that is off its line comes round on
                    // the spot: walking on would orbit the hunter for ever.
                    let close = chase_gap < bite_reach(animal.scale) + 0.8;
                    speed = if close && error > 0.7 {
                        0.0
                    } else if error < 1.0 {
                        behaviour.run_speed * factor
                    } else {
                        behaviour.run_speed * 0.357
                    };
                    direction = forward;
                    // `Slide`: a hard turn taken at a run skids the animal on
                    // past the hunter while it comes round.
                    if animal.gait > behaviour.run_speed * 0.5 && error > TAU / 3.0 {
                        animal.slide = SLIDE_TIME;
                        animal.slide_dir = forward.xz();
                    }
                    // `pdist < 1324 * scale && pdist > 900 * scale` with the
                    // body already pointed at him: a small predator launches
                    // itself the last few metres.
                    if small
                        && animal.attack_in <= 0.0
                        && (3.4..5.4).contains(&chase_gap)
                        && error < 0.25
                    {
                        animal.leap = LEAP_TIME;
                        animal.attack_in = 2.5;
                    }
                }
                if animal.leap <= 0.0 {
                    aim = Some(want);
                }
            }
            Activity::Flee => {
                direction = (position - player_pos).normalize_or_zero();
                speed = behaviour.run_speed;
            }
            Activity::Wander => {
                let to_slot = (herd_center + animal.offset) - position.xz();
                if to_slot.length() > 2.2 {
                    direction = Vec3::new(to_slot.x, 0.0, to_slot.y).normalize_or_zero();
                    speed = animal.walk_speed;
                }
            }
            Activity::Idle | Activity::Fly => {}
        }

        let facing = aim.unwrap_or_else(|| {
            if direction != Vec3::ZERO {
                (-direction.x).atan2(-direction.z)
            } else {
                animal.heading
            }
        });
        // A charging predator comes round heavily, a walking one turns freely.
        let turn_rate = if animal.activity == Activity::Charge {
            2.2
        } else {
            3.5
        };
        animal.heading = turn_towards(animal.heading, facing, turn_rate, dt);

        if direction != Vec3::ZERO && speed > 0.0 {
            let step = direction * speed * dt;
            let mut next_position = position + step;
            next_position.x = next_position.x.clamp(-limit, limit);
            next_position.z = next_position.z.clamp(-limit, limit);
            if animal.altitude < 1.0 && wet(next_position.x, next_position.z) {
                // Slide along the shoreline rather than running into the sea.
                let side = Vec3::new(-direction.z, 0.0, direction.x);
                let right = height(position.x + side.x * 5.0, position.z + side.z * 5.0);
                let left = height(position.x - side.x * 5.0, position.z - side.z * 5.0);
                let side = if right >= left { side } else { -side };
                let sideways = position + side * speed * dt;
                next_position = if !wet(sideways.x, sideways.z) {
                    sideways
                } else {
                    position
                };
            }
            animal.walk += dt * speed * 2.2;
            let bob = animal.walk.sin().abs() * 0.05 * animal.scale;
            // A lunge leaves the ground: `RAP_JUMP` rises and comes down over
            // the distance the animal carries.
            let lift = if animal.leap > 0.0 {
                (PI * (1.0 - animal.leap / LEAP_TIME)).sin() * 0.9 * animal.scale
            } else {
                0.0
            };
            transform.translation = Vec3::new(
                next_position.x,
                height(next_position.x, next_position.z) + bob + lift + animal.altitude,
                next_position.z,
            );
        } else if animal.activity == Activity::Idle {
            transform.translation.y = height(position.x, position.z) + animal.altitude;
        }
        // What the clip follows: the ground actually covered, not the walk the
        // animal meant to take. A dino stopped short of its slot, or sliding
        // nowhere along a shoreline, must not keep a stride going.
        animal.gait = transform.translation.xz().distance(position.xz()) / dt.max(1e-4);

        // One footfall per stride. A herd crossing a ridge now announces
        // itself before it comes over, and a big animal's tread carries
        // further than a small one's patter.
        if animal.dead.is_none()
            && !animal.asleep
            && animal.flight.is_none()
            && animal.gait > 0.2
        {
            let stride = (1.0 + animal.height * 0.7).clamp(1.0, 4.0);
            animal.step += animal.gait * dt;
            if animal.step >= stride {
                animal.step -= stride;
                // The originals' own footfall, pitched to the animal: dry
                // boots on land, and the water splashes only for a foot that
                // actually went into water.
                let wet_ground = wet(position.x, position.z);
                if let Some((voice, speed)) = steps.step(animal.height, wet_ground) {
                    let volume = (0.20 + animal.height * 0.085).clamp(0.2, 0.72);
                    let range = (30.0 + animal.height * 18.0).clamp(30.0, 180.0);
                    audio::play_at_pitch(
                        &mut commands,
                        voice,
                        transform.translation,
                        volume,
                        range,
                        player_pos,
                        speed,
                    );
                    session.footfalls += 1;
                    if wet_ground {
                        session.splash_steps += 1;
                    }
                }
            }
        } else if animal.gait <= 0.2 {
            // A stopped animal starts its next stride from the foot, not from
            // half a step it took minutes ago.
            animal.step = 0.0;
        }
        transform.rotation = Quat::from_rotation_y(animal.heading);
    }
}

/// One frame of flight: cross to the next point on the wing, beating up to the
/// top of the species' band and gliding back down.
#[allow(clippy::too_many_arguments)]
fn fly(
    animal: &mut Animal,
    transform: &mut Transform,
    dt: f32,
    position: Vec3,
    player: Vec3,
    limit: f32,
    height: &dyn Fn(f32, f32) -> f32,
    rng: &mut Rng,
) {
    let Some(mut flight) = animal.flight else {
        return;
    };
    let flat = position.xz();
    let spotted = flat.distance(player.xz()) < 16.0;
    if flat.distance(flight.target) < 8.0 || spotted {
        // `SetNewTargetPlace(cptr, 4048.f)`: a fresh point thirty-odd metres
        // out, and straight away from the hunter when it has been noticed.
        let away = (flat - player.xz()).normalize_or_zero();
        let base = if spotted { flat + away * 12.0 } else { flat };
        let angle = rng.next_f32() * TAU;
        let reach = 24.0 + rng.next_f32() * 40.0;
        let target = base + Vec2::new(angle.cos(), angle.sin()) * reach;
        flight.target = Vec2::new(
            target.x.clamp(-limit, limit),
            target.y.clamp(-limit, limit),
        );
    }

    let (low, high) = flight_band(animal.species);
    if animal.altitude >= high {
        flight.climbing = false;
    } else if animal.altitude <= low {
        flight.climbing = true;
    }
    // Wings beat on the way up and hold still in the glide, and the originals
    // flap most of the time, so the climb is slow and the dive is not.
    let climb = if flight.climbing { 1.8 } else { -3.6 };
    animal.altitude = (animal.altitude + climb * dt).clamp(low, high);

    let to_target = flight.target - flat;
    let mut speed = if spotted { 13.0 } else { 9.0 };
    if to_target.length() < 6.0 {
        speed *= 0.6;
    }
    let direction = Vec3::new(to_target.x, 0.0, to_target.y).normalize_or_zero();
    let heading = (-direction.x).atan2(-direction.z);
    animal.heading = turn_towards(animal.heading, heading, 1.8, dt);

    let forward = Vec3::new(-animal.heading.sin(), 0.0, -animal.heading.cos());
    let mut next = position + forward * speed * dt;
    next.x = next.x.clamp(-limit, limit);
    next.z = next.z.clamp(-limit, limit);

    animal.walk += dt * 4.0;
    let bob = (animal.walk * 0.6).sin() * 0.5;
    transform.translation = Vec3::new(
        next.x,
        height(next.x, next.z) + animal.altitude + bob,
        next.z,
    );
    transform.rotation = Quat::from_rotation_y(animal.heading);
    animal.flight = Some(flight);
    animal.activity = Activity::Fly;
}

/// How far a predator's jaws reach from the middle of its body: `RAP_EAT` is
/// checked at 256 units (1 m) from a point a head's length ahead of the body,
/// and a T-Rex bites from 380 (1.5 m). Scaled so a small raptor and the two
/// tonne Tyrannosaurus both bite where their jaws are.
fn bite_reach(scale: f32) -> f32 {
    1.4 + scale
}

fn turn_towards(current: f32, target: f32, rate: f32, dt: f32) -> f32 {
    let mut delta = (target - current + PI).rem_euclid(TAU) - PI;
    let max_step = rate * dt;
    if delta.abs() > max_step {
        delta = delta.signum() * max_step;
    }
    current + delta
}

struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Self {
        Self(seed)
    }

    fn next_f32(&mut self) -> f32 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        ((self.0 >> 40) as f32) / 16_777_216.0
    }
}

impl Default for Rng {
    fn default() -> Self {
        Self::new(0x5EED_0001)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_crossfade_mixes_the_two_poses() {
        let from = [[0.0, 0.0, 0.0], [2.0, 2.0, 2.0]];
        let to = [[1.0, 2.0, 3.0], [0.0, 0.0, 0.0]];
        assert_eq!(blend_poses(&from, &to, 0.0), from.to_vec());
        assert_eq!(blend_poses(&from, &to, 1.0), to.to_vec());
        // Halfway, with the ease, is the exact midpoint of the two poses.
        let middle = blend_poses(&from, &to, 0.5);
        assert_eq!(middle[0], [0.5, 1.0, 1.5]);
        assert_eq!(middle[1], [1.0, 1.0, 1.0]);
        // And it starts from the outgoing pose, not from the new one.
        let early = blend_poses(&from, &to, 0.05);
        assert!(early[0][0] < 0.02, "{early:?}");
    }
}
