//! Live main-menu backdrop.
//!
//! Instead of a painted plate, the menu stands in a real area loaded from the
//! original data — a different one each time it opens — with the camera at the
//! area's own spawn point and a live dinosaur on the right. The animal is an
//! ordinary [`crate::game::animals::Animal`]: it runs the same behaviour and
//! animation code as the wildlife in a hunt, so it walks, grazes, looks around
//! and rests on its own. The camera trails it. The scenery, sky and lighting are
//! the same pieces a hunt uses, so the menu is a true preview of the game.
//!
//! Everything is tagged [`HuntWorld`], so leaving the menu tears the whole set
//! down through [`crate::game::world::teardown`] exactly like a finished hunt.

use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use bevy::prelude::*;

use crate::content;
use crate::game::animals::{self, Animal, DinoVisual, Herd, Herds, MenuAnimal};
use crate::game::atmosphere::Atmosphere;
use crate::game::dino::{self, Model};
use crate::game::player::Player;
use crate::game::rsc;
use crate::game::terrain;
use crate::game::terrain_material::TerrainMaterial;
use crate::game::water::{self, WaterMaterial};
use crate::game::world;
use crate::game::HuntWorld;
use crate::states::area_map;

/// Original scenery is merged in only around the camera; the rest of the
/// island is out of frame.
const MENU_SCENERY_RADIUS: f32 = 180.0;
/// Camera height, the same eye height a hunt uses.
const MENU_EYE_HEIGHT: f32 = 1.72;

/// Which area is standing behind the menu, so the UI can name it.
#[derive(Resource)]
pub struct MenuBackdrop {
    pub area: &'static str,
    pub origin: &'static str,
}

/// How the menu camera frames the animal it trails.
#[derive(Component)]
pub struct MenuSubject {
    /// Distance the camera stands back.
    follow: f32,
    map: Arc<terrain::AreaMap>,
}

pub fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
    mut terrain_materials: ResMut<Assets<TerrainMaterial>>,
    mut water_materials: ResMut<Assets<WaterMaterial>>,
    mut herds: ResMut<Herds>,
    mut camera: Query<(Entity, &mut Transform), With<Player>>,
) {
    let mut seed = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_nanos() as u64)
        .unwrap_or(0x00C0_FFEE);
    let Some((index, map)) = load_random_area(&mut seed) else {
        warn!("no area data available for the menu backdrop");
        return;
    };

    let scenery = match rsc::load(map.kind, map.number) {
        Ok(scenery) => scenery,
        Err(error) => {
            warn!("could not load scenery for the menu: {error}");
            rsc::Scenery::empty()
        }
    };

    // Look down the same line a hunt starts on; the dinosaur is placed to the
    // right of that line, so the view keeps a horizon and some depth behind it.
    let (spawn, forward) = terrain::find_spawn(&map);
    let right = Vec3::new(-forward.z, 0.0, forward.x);
    let atmosphere = Atmosphere::from_sky(&scenery.sky);

    let eye = spawn + Vec3::Y * MENU_EYE_HEIGHT;
    let placement = place_dino(&map, eye, forward, right, &mut seed);

    world::spawn_area(
        &mut commands,
        &mut meshes,
        &mut materials,
        &mut images,
        &mut terrain_materials,
        &map,
        &atmosphere,
    );
    water::spawn(
        &mut commands,
        &mut meshes,
        &mut water_materials,
        &mut images,
        &map,
        (atmosphere.colour, atmosphere.start, atmosphere.end),
    );
    // Keep the foreground clear: a fern in the lens hides the whole view.
    let mut clear = vec![(eye, 3.2)];
    if let Some(dino) = &placement {
        // The animal now walks around, and the camera trails it, so the whole
        // patch it patrols is kept clear of trunks and ferns.
        clear.push((dino.position, 20.0));
    }
    world::spawn_scenery(
        &mut commands,
        &mut meshes,
        &mut materials,
        &mut images,
        &map,
        &scenery,
        spawn,
        MENU_SCENERY_RADIUS,
        &clear,
    );
    world::spawn_lights(&mut commands);
    // Aim at the animal's chest, offset back toward the middle of the frame so
    // it sits on the right; without an animal, look level down the hunt line.
    let look_at = placement
        .as_ref()
        .map_or(eye + forward * 20.0, |dino| dino.aim);
    world::aim_camera(
        &mut commands,
        &mut images,
        &mut camera,
        eye,
        look_at,
        &scenery.sky,
        &atmosphere,
    );

    let label = map.kind.label();
    let number = map.number;
    // The animal's behaviour reads the same terrain the hunt uses.
    commands.insert_resource(map.terrain());
    // A hunt may have left herds behind; the menu carries only its own animal.
    herds.groups.clear();
    let map = Arc::new(map);
    if let Some(dino) = placement {
        spawn_dino(
            &mut commands,
            &mut meshes,
            &mut materials,
            &mut images,
            &mut herds,
            dino,
            map,
        );
    }

    commands.insert_resource(MenuBackdrop {
        area: content::AREAS[index].name,
        origin: content::AREAS[index].origin,
    });
    info!("menu backdrop: {label} area {number}");
}

/// Trails the menu animal with the camera, framing it on the right.
pub fn animate(
    time: Res<Time>,
    subject: Query<(&Animal, &MenuSubject, &Transform, &DinoVisual), With<MenuAnimal>>,
    mut camera: Query<&mut Transform, (With<Player>, Without<MenuAnimal>)>,
) {
    let Ok((animal, shot, transform, visual)) = subject.single() else {
        return;
    };
    let Ok(mut camera) = camera.single_mut() else {
        return;
    };
    let dt = time.delta_secs().min(0.1);

    let position = transform.translation;
    let follow = shot.follow;

    // Trail the animal from behind its shoulder rather than straight up its
    // back, and look a little past it so it sits on the right of the frame
    // where the menu expects it.
    let orbit = animal.heading + 2.2;
    let stand = position + Vec3::new(-orbit.sin(), 0.0, -orbit.cos()) * follow;
    let ground = shot.map.height(stand.x, stand.z).max(position.y - 1.5);
    let eye = Vec3::new(stand.x, ground + MENU_EYE_HEIGHT, stand.z);
    let chest = position + Vec3::Y * (visual.model.height * 0.55);
    let view = (chest - eye).normalize_or_zero();
    let right = view.cross(Vec3::Y).normalize_or_zero();
    let aim = chest - right * (follow * 0.3);

    // Ease in so a turn of the animal swings the camera instead of snapping it.
    camera.translation = camera.translation.lerp(eye, (dt * 2.0).min(1.0));
    let wanted = Transform::from_translation(camera.translation)
        .looking_at(aim, Vec3::Y)
        .rotation;
    camera.rotation = camera.rotation.slerp(wanted, (dt * 1.6).min(1.0));
}

/// A random area, retried around the list so a game whose data is not
/// installed never leaves the menu with an empty view.
fn load_random_area(seed: &mut u64) -> Option<(usize, terrain::AreaMap)> {
    let count = content::AREAS.len();
    let start = next_index(seed, count);
    for step in 0..count {
        let index = (start + step) % count;
        let Some((kind, number)) = area_map(index) else {
            continue;
        };
        match terrain::load(kind, number) {
            Ok(map) => return Some((index, map)),
            Err(error) => debug!("menu area {index} unavailable: {error}"),
        }
    }
    None
}

/// Where the menu animal stands, before its mesh exists.
struct DinoPlacement {
    model: Arc<Model>,
    species: usize,
    position: Vec3,
    heading: f32,
    /// Point the camera looks at: the animal's chest, pulled back toward the
    /// middle of the frame.
    aim: Vec3,
    /// Distance the camera keeps behind the animal.
    follow: f32,
}

fn place_dino(
    map: &terrain::AreaMap,
    eye: Vec3,
    forward: Vec3,
    right: Vec3,
    seed: &mut u64,
) -> Option<DinoPlacement> {
    // Fliers only have wing-beat clips, so one on the ground would flap its way
    // around on foot; a walker is what the originals put in front of the menu.
    let mut species = next_index(seed, content::SPECIES.len());
    for _ in 0..12 {
        if !content::is_flier(species) {
            break;
        }
        species = next_index(seed, content::SPECIES.len());
    }
    let model = match dino::load(map.kind, species) {
        Ok(model) => model,
        Err(error) => {
            warn!("no menu dinosaur: {error}");
            return None;
        }
    };

    // Frame the animal on its height, with a little room for a long body so a
    // Stegosaurus does not run off the right of the frame.
    let mut extent: f32 = 0.0;
    for vertex in &model.vertices {
        extent = extent.max(vertex[0].abs()).max(vertex[2].abs());
    }
    let distance = (model.height * 3.0).max(extent * 1.2).clamp(5.0, 20.0);
    let lateral = distance * 0.36;

    let mut spot = None;
    for (scale, sideways) in [
        (1.0, 1.0),
        (0.82, 0.9),
        (0.65, 0.75),
        (0.5, 0.5),
    ] {
        let candidate = eye.xz() + forward.xz() * distance * scale + right.xz() * lateral * sideways;
        if !map.is_wet(candidate.x, candidate.y) {
            spot = Some(candidate);
            break;
        }
    }
    let spot = spot?;

    let position = Vec3::new(spot.x, map.height(spot.x, spot.y), spot.y);
    // Face the camera, turned a little so the body reads as well as the head.
    let to_camera = eye - position;
    let heading = (-to_camera.x).atan2(-to_camera.z) + 0.45;
    let aim = position + Vec3::Y * (model.height * 0.55) - right * (lateral * 0.9);
    Some(DinoPlacement {
        model,
        species,
        position,
        heading,
        aim,
        follow: distance,
    })
}

#[allow(clippy::too_many_arguments)]
fn spawn_dino(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    images: &mut Assets<Image>,
    herds: &mut Herds,
    dino: DinoPlacement,
    map: Arc<terrain::AreaMap>,
) {
    let DinoPlacement {
        model,
        species,
        position,
        heading,
        follow,
        ..
    } = dino;

    let art = animals::art_from_model(&model, materials, images);
    let built = animals::build_animal_mesh(&art, meshes);

    // It is a real animal with its own herd, held to a small territory around
    // the spot it was placed on so it cannot wander out of the scenery. From
    // there the ordinary behaviour code walks it about, grazes it and picks its
    // clips the same way a hunt's wildlife does.
    let herd = herds.groups.len();
    herds.groups.push(Herd {
        center: position.xz(),
        target: position.xz(),
        timer: 1.0,
        alarm: 0.0,
        panic_from: position.xz(),
        resting: true,
        home: position.xz(),
        wander: (follow * 1.6).clamp(8.0, 15.0),
    });

    let creature = Animal::new(species, art.model.height, heading, herd, Vec2::ZERO, 0.0);
    let mut entity = commands.spawn((
        HuntWorld,
        MenuAnimal,
        MenuSubject { follow, map },
        creature,
        DinoVisual {
            animation: art.model.find_animation(&["idle", "idl"]).unwrap_or(0),
            phase: 0.0,
            model: art.model.clone(),
            parts: built.parts,
        },
        Mesh3d(built.mesh.clone()),
        MeshMaterial3d(built.material.clone()),
        Transform::from_translation(position).with_rotation(Quat::from_rotation_y(heading)),
        Visibility::default(),
    ));
    if let Some((material, mesh)) = built.cutout {
        entity.with_children(|parent| {
            parent.spawn((Mesh3d(mesh), MeshMaterial3d(material)));
        });
    }
}

/// Small xorshift step; the menu only needs something different every visit.
fn next_index(seed: &mut u64, count: usize) -> usize {
    *seed ^= *seed << 13;
    *seed ^= *seed >> 7;
    *seed ^= *seed << 17;
    (*seed % count as u64) as usize
}
