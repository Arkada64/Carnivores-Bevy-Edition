//! A wounded animal's blood trail.
//!
//! A shot that does not put an animal down leaves it running, and the mobile
//! games let the hunter follow the drops to where it fell: `Carnivores: Dinosaur
//! Hunter`'s description of a wound is a trail of blood on the ground. The PC
//! source carries no blood code at all — there is no spot, decal or emitter in
//! `Characters.cpp` — so the port builds the trail from the same flat, painterly
//! pieces the rest of the game's ground uses: a dark irregular splat laid on the
//! terrain, shrinking away once the hunter has had time to follow it.
//!
//! The animal drips while it is moving and still wounded. A drop lands every
//! half second along its path, so a sprint leaves a trail a hunter can read and
//! an animal that stops and grazes stops marking the ground. A kill leaves no
//! trail: the body is what the hunter is looking for then.

use std::f32::consts::{FRAC_PI_2, TAU};

use bevy::prelude::*;

use crate::game::animals::Animal;
use crate::game::terrain::ActiveTerrain;
use crate::game::world;
use crate::game::HuntWorld;

/// Seconds a wound keeps marking the ground after the shot.
pub const BLEED_TIME: f32 = 26.0;
/// Seconds between drops while the animal is moving.
const DRIP_EVERY: f32 = 0.5;
/// Seconds a drop stays on the ground before it has faded away.
const SPOT_TIME: f32 = 40.0;
/// The last of those seconds are spent shrinking out of sight.
const FADE_TIME: f32 = 8.0;

/// The shared splat and its material, built once.
#[derive(Resource)]
pub struct BloodArt {
    mesh: Handle<Mesh>,
    material: Handle<StandardMaterial>,
}

impl FromWorld for BloodArt {
    fn from_world(world: &mut World) -> Self {
        // A circle laid flat is the drop; the splat's ragged edge is made from
        // a few of them instead of a hand-built mesh.
        let mesh = world.resource_mut::<Assets<Mesh>>().add(Circle::new(0.5));
        let material = world
            .resource_mut::<Assets<StandardMaterial>>()
            .add(StandardMaterial {
                // Dried and wet blood at once: dark enough to read on the
                // greens and browns of every island, unlit so it does not glow
                // at dawn or vanish at night.
                base_color: Color::srgb(0.40, 0.026, 0.016),
                unlit: true,
                cull_mode: None,
                // The splat lies over the ground; the bias keeps it from
                // fighting the terrain's own triangles on a slope.
                depth_bias: 8.0,
                ..default()
            });
        Self { mesh, material }
    }
}

/// One drop of blood.
#[derive(Component)]
pub struct BloodSpot {
    age: f32,
    /// The size it was laid at, which the fade scales down from.
    size: f32,
}

/// Marks an animal as wounded: from now on it trails blood while it runs.
pub fn wound(animal: &mut Animal) {
    if animal.dead.is_none() {
        animal.bleeding = animal.bleeding.max(BLEED_TIME);
        // The first drop falls at once, so the hunter sees the hit register
        // even if the animal stands for a moment before bolting.
        animal.drip = 0.0;
    }
}

/// Lays a drop under every wounded animal that is moving.
pub fn drip(
    time: Res<Time>,
    mut commands: Commands,
    terrain: Option<Res<ActiveTerrain>>,
    art: Res<BloodArt>,
    mut animals: Query<(&mut Animal, &Transform)>,
    mut seed: Local<u64>,
) {
    let dt = time.delta_secs().min(0.1);
    if dt <= 0.0 {
        return;
    }
    if *seed == 0 {
        *seed = 0x00B1_00D5;
    }
    let height = |x: f32, z: f32| match terrain.as_ref() {
        Some(terrain) => terrain.height(x, z),
        None => world::terrain_height(x, z),
    };

    for (mut animal, transform) in &mut animals {
        if animal.bleeding <= 0.0 {
            continue;
        }
        animal.bleeding = (animal.bleeding - dt).max(0.0);
        // A dead animal's body is the thing to find; it does not mark a path.
        if animal.dead.is_some() || animal.asleep {
            continue;
        }
        // Only a moving animal drips: standing still, the wound clots onto the
        // spot it is standing on, which is the end of the trail rather than
        // another link in it.
        if animal.gait < 0.4 {
            continue;
        }
        animal.drip -= dt;
        if animal.drip > 0.0 {
            continue;
        }
        animal.drip = DRIP_EVERY;

        let (side, along) = (unit(&mut seed) * 2.0 - 1.0, unit(&mut seed) * 2.0 - 1.0);
        let x = transform.translation.x + side * 0.45 * animal.scale;
        let z = transform.translation.z + along * 0.45 * animal.scale;
        // The terrain mesh interpolates between its own vertices, so a decal
        // flush with the sampled height can sit a little under the drawn
        // surface on a slope. A hand's width of clearance keeps the drop on
        // top of the ground it marks.
        let y = height(x, z) + 0.18;
        // Sized by the animal: a drop from a T-Rex is a pool, one from a
        // Parasaurolophus a spatter, both wide enough to read at thirty metres.
        let size = (0.8 + unit(&mut seed) * 0.45) * animal.scale.clamp(0.6, 1.4);
        let yaw = unit(&mut seed) * TAU;
        commands.spawn((
            HuntWorld,
            BloodSpot { age: 0.0, size },
            Mesh3d(art.mesh.clone()),
            MeshMaterial3d(art.material.clone()),
            Visibility::Inherited,
            Transform::from_xyz(x, y, z)
                // A circle is authored in the XY plane; turn it face up.
                .with_rotation(Quat::from_rotation_y(yaw) * Quat::from_rotation_x(-FRAC_PI_2))
                .with_scale(Vec3::splat(size)),
        ));
    }
}

/// Ages the drops and takes them away once their time is up.
pub fn fade(
    time: Res<Time>,
    mut commands: Commands,
    mut spots: Query<(Entity, &mut BloodSpot, &mut Transform)>,
) {
    let dt = time.delta_secs();
    for (entity, mut spot, mut transform) in &mut spots {
        spot.age += dt;
        if spot.age >= SPOT_TIME {
            commands.entity(entity).despawn();
            continue;
        }
        let left = SPOT_TIME - spot.age;
        let shrink = (left / FADE_TIME).clamp(0.0, 1.0);
        transform.scale = Vec3::splat(spot.size * shrink);
    }
}

fn unit(seed: &mut u64) -> f32 {
    *seed ^= *seed << 13;
    *seed ^= *seed >> 7;
    *seed ^= *seed << 17;
    (*seed % 1000) as f32 / 1000.0
}
