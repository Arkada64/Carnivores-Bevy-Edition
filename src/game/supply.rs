//! Ice Age's supply drop (`MENU/TXT/resupply.NFO`).
//!
//! "Selecting this will allow you to call in a resupply ship that will drop a
//! bag full of the ammunition for each weapon you have taken on your hunt. This
//! can be used only one time per hunt." The transport is the same hull that
//! collects a kill: it crosses to the spot, lowers `Bag1.car` out from under
//! itself, and leaves. Walking over the bag fills every packed weapon's clip.
//!
//! The console's own call is not in the files the port reads, so the key is the
//! port's choice: `G`, once per hunt, wherever the hunter is standing.

use std::path::Path;

use bevy::prelude::*;

use crate::content;
use crate::game::animals;
use crate::game::dino;
use crate::game::player::Player;
use crate::game::ship::{self, ShipQueue};
use crate::game::{HuntSession, HuntWorld, OptionsMenu, Pause};
use crate::states::HuntSelection;

/// The bag the transport has set down, waiting to be picked up.
#[derive(Component)]
pub struct SupplyBag;

/// Ice Age's bag model.
const BAG: &str = "Carnivores_Ice_Age_V2/Carnivores Ice Age/HUNTDAT/Bag1.car";
/// Where the drop is asked for: a few metres ahead of the hunter.
const AHEAD: f32 = 6.0;
/// How close the hunter has to come to take the bag.
const REACH: f32 = 3.0;
/// The bag reads a little small at its own scale next to the hunter.
const SCALE: f32 = 1.6;

/// Calls the transport for a bag, once per hunt.
pub fn call(
    keys: Res<ButtonInput<KeyCode>>,
    pause: Res<Pause>,
    options: Res<OptionsMenu>,
    mut session: ResMut<HuntSession>,
    camera: Query<&Transform, With<Player>>,
    mut queue: ResMut<ShipQueue>,
) {
    if !keys.just_pressed(KeyCode::KeyG) || pause.active || options.open {
        return;
    }
    if !session.supply || session.supply_used {
        return;
    }
    let Ok(camera) = camera.single() else {
        return;
    };
    let forward = camera.forward().as_vec3();
    let flat = Vec3::new(forward.x, 0.0, forward.z).normalize_or_zero();
    session.supply_used = true;
    ship::resupply(&mut queue, camera.translation + flat * AHEAD);
}

/// Fills every packed weapon's clip when the hunter walks over a bag.
pub fn pickup(
    mut commands: Commands,
    mut session: ResMut<HuntSession>,
    selection: Res<HuntSelection>,
    camera: Query<&Transform, With<Player>>,
    bags: Query<(Entity, &Transform), With<SupplyBag>>,
) {
    let Ok(camera) = camera.single() else {
        return;
    };
    let double = selection.equipped(content::DOUBLE_AMMO);
    for (entity, transform) in &bags {
        if transform.translation.distance(camera.translation) > REACH {
            continue;
        }
        for index in selection.carried() {
            let rounds = crate::game::armoury::weapon(index).ammo.unwrap_or(6);
            session.ammo[index] = if double { rounds * 2 } else { rounds };
            let magazine = crate::game::armoury::data(index).magazine;
            session.loaded[index] = magazine.min(session.ammo[index]);
        }
        commands.entity(entity).despawn();
    }
}

/// Puts the bag in the world: the transport calls this when it is over the spot,
/// and moves it down to the ground from there.
pub fn spawn_bag(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    images: &mut Assets<Image>,
    at: Vec3,
) -> Option<Entity> {
    let model = match dino::load_file(Path::new(BAG)) {
        Ok(model) => model,
        Err(error) => {
            warn!("could not load {BAG}: {error}");
            return None;
        }
    };
    let art = animals::art_from_model(&model, materials, images);
    let built = animals::build_animal_mesh(&art, meshes);
    // The model's origin is somewhere inside the bag; the transport lowers the
    // entity to the ground, so the meshes hang off it by the model's own floor.
    let low = model
        .vertices
        .iter()
        .fold(f32::MAX, |low, vertex| low.min(vertex[1]));
    let mut entity = commands.spawn((
        HuntWorld,
        SupplyBag,
        Transform::from_translation(at).with_scale(Vec3::splat(SCALE)),
        Visibility::default(),
    ));
    entity.with_children(|parent| {
        parent.spawn((
            Mesh3d(built.mesh.clone()),
            MeshMaterial3d(built.material.clone()),
            Transform::from_xyz(0.0, -low, 0.0),
        ));
        if let Some((material, mesh)) = built.cutout.clone() {
            parent.spawn((
                Mesh3d(mesh),
                MeshMaterial3d(material),
                Transform::from_xyz(0.0, -low, 0.0),
            ));
        }
    });
    Some(entity.id())
}
