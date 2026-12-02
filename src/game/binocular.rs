//! The originals' binoculars.
//!
//! Carnivores 2 draws them as a near model in `DrawPostObjects` and zooms the
//! whole projection by `BinocularPower`:
//!
//! ```c
//! if (BINMODE) {
//!   RenderNearModel(Binocular, 0, 0, 2*(216-72 * BinocularPower), 192, 0,0);
//!   ScanLifeForms();
//!   MapMode = FALSE;
//! }
//! ...
//! if (BINMODE) { CameraW*=BinocularPower; CameraH*=BinocularPower; }
//! ```
//!
//! `+` and `-` move the power (`BinocularPower += BinocularPower * TimeDt /
//! 4000`, held between 1.5 and 3.0), `ToggleBinocular` refuses to open them
//! while a weapon is up and the wind indicator and compass are skipped while
//! they are out. The plate is `BINOCUL.3DF`: a flat panel whose black surround
//! and interior are `sfOpacity` faces, keyed out so the zoomed world shows
//! through the middle and only the metal frame and its green reticle remain.
//!
//! `ScanLifeForms` picks the nearest animal inside a narrow cone around the
//! view axis with the ground not in the way, and writes its name, weight and
//! range beside the reticle.

use std::fs;
use std::path::PathBuf;

use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use bevy::render::render_resource::Face;

use crate::content;
use crate::game::animals::{self, Animal};
use crate::game::controller::Controller;
use crate::game::dials;
use crate::game::player::Player;
use crate::game::terrain::MapKind;
use crate::game::weapon;
use crate::game::{world, HuntSession, HuntWorld};
use crate::states::HuntSelection;

/// `float BinocularPower = 2.5;`, held in this range by the zoom keys.
const MIN_POWER: f32 = 1.5;
const MAX_POWER: f32 = 3.0;
const START_POWER: f32 = 2.5;

/// Metres per unit of the original's depth, `2*(216-72*power)`. The plate is
/// 88 model units tall and the original's near-model projection gives it 1.27
/// frames of height at 2.5x; matching that on the port's wider eye puts the
/// plate at `0.0054 * (648 - 144*power)` metres, which covers a 16:9 frame.
const DEPTH_PER_UNIT: f32 = 0.0054;
/// `RenderNearModel(..., 192, ...)`: the near pass shades models at 192/256.
const PLATE_LIGHT: f32 = 192.0 / 256.0;
/// The near-model pass draws over the world.
const PLATE_DEPTH_BIAS: f32 = 1000.0;
/// `sfTransparent` faces are drawn at `0x70` alpha.
const PANEL_ALPHA: f32 = 0x70 as f32 / 255.0;
/// `ctViewR * 256` world units: the scan reaches as far as the view does.
const SCAN_RANGE: f32 = 220.0;
/// `cptr->rpos.z > -512`: nothing closer than 2 m is read.
const SCAN_NEAR: f32 = 2.0;
/// `r = (|x| + |y|) / d > 0.15` rejects anything off the axis.
const SCAN_CONE: f32 = 0.15;
/// `cptr->pos.y + 220` world units: the body the scan aims at, 1.72 m above
/// the animal's feet. The old 0.86 was the crouched eye height, not the
/// animal's `+220` point, and put the scan under the body.
const SCAN_HEIGHT: f32 = 220.0 / 128.0;

#[derive(Component)]
pub struct BinocularView {
    /// The plate's own baked depth, so the entity can be re-centred on its.
    centre: f32,
}

/// What `ScanLifeForms` last found, for the readout beside the reticle.
pub struct Scan {
    pub species: usize,
    pub weight: f32,
    pub distance: f32,
}

#[derive(Resource)]
pub struct Binoculars {
    pub active: bool,
    pub power: f32,
    scan: Option<Scan>,
}

impl Default for Binoculars {
    fn default() -> Self {
        Self {
            active: false,
            power: START_POWER,
            scan: None,
        }
    }
}

impl Binoculars {
    /// The life form the reticle is on, if any.
    pub fn scan(&self) -> Option<&Scan> {
        self.scan.as_ref()
    }
}

/// How far in front of the eye the plate hangs at a given power.
fn plate_depth(power: f32) -> f32 {
    DEPTH_PER_UNIT * (648.0 - 144.0 * power)
}

pub fn spawn(
    mut commands: Commands,
    selection: Res<HuntSelection>,
    camera: Query<Entity, With<Player>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
) {
    let Ok(camera) = camera.single() else {
        return;
    };
    let kind = selection
        .map_area()
        .map_or(MapKind::Carnivores2, |(kind, _)| kind);
    let directory = PathBuf::from(kind.data_root());
    let Some(path) = dials::find(&directory, "BINOCUL.3DF") else {
        warn!("no BINOCUL.3DF in {}", directory.display());
        return;
    };
    let plate = match fs::read(&path)
        .map_err(|error| format!("{}: {error}", path.display()))
        .and_then(|data| dials::parse_3df(&data))
    {
        Ok(plate) => plate,
        Err(error) => {
            warn!("could not load the binoculars: {error}");
            return;
        }
    };

    // The plate is baked at `z = +216` model units, which is its depth, not
    // its shape. Re-centring the entity on it leaves the transform in charge.
    let centre = plate.mean_z();
    let plain = images.add(plate.image());
    let keyed = images.add(plate.keyed_image());
    let depth = -plate_depth(START_POWER) - centre;

    // `sfOpacity`/`sfTransparent` faces are the window and the reticle; the
    // rest is the body of the plate.
    for body in [true, false] {
        let mesh = meshes.add(plate.mesh_where(|flags| (flags == 0) == body));
        let mut material = StandardMaterial {
            base_color: Color::srgb(PLATE_LIGHT, PLATE_LIGHT, PLATE_LIGHT),
            base_color_texture: Some(if body { plain.clone() } else { keyed.clone() }),
            perceptual_roughness: 1.0,
            unlit: true,
            // The originals mirror the model's Z for the near pass, which
            // reverses its winding.
            cull_mode: Some(Face::Front),
            depth_bias: PLATE_DEPTH_BIAS,
            ..default()
        };
        if !body {
            material.base_color = Color::srgba(PLATE_LIGHT, PLATE_LIGHT, PLATE_LIGHT, PANEL_ALPHA);
            material.alpha_mode = AlphaMode::Blend;
        }
        commands.spawn((
            HuntWorld,
            NotShadowCaster,
            BinocularView { centre },
            Mesh3d(mesh),
            MeshMaterial3d(materials.add(material)),
            Transform::from_xyz(0.0, 0.0, depth),
            Visibility::Hidden,
            ChildOf(camera),
        ));
    }
}

/// `ToggleBinocular`: only with the weapon down, on dry land and alive. The
/// pad's Y button is the same toggle.
pub fn toggle(
    keys: Res<ButtonInput<KeyCode>>,
    controller: Res<Controller>,
    session: Res<HuntSession>,
    mut binoculars: ResMut<Binoculars>,
) {
    if !keys.just_pressed(KeyCode::KeyB) && !controller.binoculars {
        return;
    }
    if session.weapon_state != weapon::HOLSTERED || session.health <= 0.0 {
        return;
    }
    binoculars.active = !binoculars.active;
}

/// `KeyboardState[VK_ADD] / [VK_SUBTRACT]`: the power creeps while held.
pub fn zoom(keys: Res<ButtonInput<KeyCode>>, time: Res<Time>, mut binoculars: ResMut<Binoculars>) {
    if !binoculars.active {
        return;
    }
    let dt = time.delta_secs();
    let step = binoculars.power * dt / 4000.0;
    if keys.pressed(KeyCode::NumpadAdd) {
        binoculars.power += step;
    }
    if keys.pressed(KeyCode::NumpadSubtract) {
        binoculars.power -= step;
    }
    binoculars.power = binoculars.power.clamp(MIN_POWER, MAX_POWER);
}

pub fn update(
    session: Res<HuntSession>,
    mut binoculars: ResMut<Binoculars>,
    mut views: Query<(&BinocularView, &mut Transform, &mut Visibility)>,
) {
    // `HideWeapon` clears `BINMODE` the moment the weapon starts to come up.
    if session.weapon_state != weapon::HOLSTERED {
        binoculars.active = false;
    }
    let depth = -plate_depth(binoculars.power);
    for (view, mut transform, mut visibility) in &mut views {
        transform.translation = Vec3::new(0.0, 0.0, depth - view.centre);
        *visibility = if binoculars.active {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
    }
}

/// `ScanLifeForms`: the nearest animal in the reticle, with a clear line.
pub fn scan(
    mut binoculars: ResMut<Binoculars>,
    camera: Query<&Transform, With<Player>>,
    animals: Query<(&Animal, &Transform)>,
    terrain: Option<Res<crate::game::terrain::ActiveTerrain>>,
) {
    binoculars.scan = None;
    if !binoculars.active {
        return;
    }
    let Ok(camera) = camera.single() else {
        return;
    };
    let eye = camera.translation;
    // `TraceLook` has to test the island under the hunter, not the fallback
    // island used before an area loads. With the wrong heightfield, a flat
    // foreground could read as a hill and hide every animal from the scan.
    let height = move |x: f32, z: f32| match terrain.as_ref() {
        Some(terrain) => terrain.height(x, z),
        None => world::terrain_height(x, z),
    };

    let mut best: Option<(f32, Scan)> = None;
    for (animal, transform) in &animals {
        if animal.dead.is_some() {
            continue;
        }
        let target = transform.translation + Vec3::Y * SCAN_HEIGHT;
        let offset = target - eye;
        let distance = offset.length();
        if distance < SCAN_NEAR || distance > SCAN_RANGE {
            continue;
        }
        let local = camera.rotation.inverse() * offset;
        if (local.x.abs() + local.y.abs()) / distance > SCAN_CONE {
            continue;
        }
        if animals::sight_blocked(&height, eye, target) {
            continue;
        }
        if best.as_ref().is_some_and(|(nearest, _)| distance >= *nearest) {
            continue;
        }
        // `DinoInfo[ctype].Mass * scale * scale`, where the original's `scale`
        // is 1 for a full-grown animal; the port only varies an animal's size
        // through `Animal::scale`, which is a hit-sphere factor, so the mass is
        // reported as the table gives it.
        best = Some((
            distance,
            Scan {
                species: animal.species,
                weight: content::SPECIES[animal.species].mass,
                distance,
            },
        ));
    }
    binoculars.scan = best.map(|(_, scan)| scan);
}
