//! First-person weapon models from the original CAR files.
//!
//! The originals draw the raised weapon with `RenderNearModel(mptr, 0, 0, 0)`
//! and no scale, so the model sits at the camera origin with its sights on the
//! optical axis: pulling a weapon out *is* the aim-down-sights pose, and the
//! view never holds a weapon off to one side. `CreateMorphedModel` writes the
//! animation with `-z`, which is what turns the barrel down the view axis.
//!
//! The originals also switch the depth buffer off for this pass
//! (`Hardware_ZBuffer(FALSE)`), so the weapon always draws over the world; the
//! material's depth bias does the same here.
//!
//! Every packed weapon gets its own near model at the hunt's start, all hidden.
//! Drawing a weapon only changes which of them is shown, so the swap costs no
//! loading and a hunt can carry as many as the console's weapons column allows.
//!
//! The originals weld the near model to the camera and give a raised gun only
//! `shakel`: a two-axis yaw/pitch tremor that starts almost still and grows over
//! forty seconds. The port keeps that motion, at half the original amplitude and
//! with no roll or translation, so the sight stays on the bore instead of sliding
//! or canting. It is gone as soon as the hunter walks and reduced through the
//! scope. The phone's revolver has no data for its own sway, so it keeps still
//! rather than borrow another gun's.

use std::path::Path;
use std::sync::Arc;

use bevy::light::NotShadowCaster;
use bevy::prelude::*;

use crate::game::armoury;
use bevy::audio::AudioSource;
use bevy::camera::visibility::RenderLayers;
use bevy::render::render_resource::Face;

use crate::game::dino::{self, Model};
use crate::game::mobile;
use crate::game::player::Player;
use crate::game::weapon;
use crate::game::{HuntSession, HuntWorld};
use crate::states::HuntSelection;

/// The render layer the near models live on: their own camera draws them over
/// the world with a depth buffer of its own (see `player::spawn_camera`).
pub const VIEW_LAYER: usize = 1;

/// Drawn on top of the world, like the original near-model pass. The layer does
/// the real work now; the bias only settles the models against each other.
const VIEW_DEPTH_BIAS: f32 = 1000.0;

#[derive(Component)]
pub struct ViewModel {
    /// The armoury entry this near model belongs to.
    pub weapon: usize,
    model: Arc<Model>,
    mesh: Handle<Mesh>,
    /// Triangle corners of the model that this mesh draws, in model order.
    corners: Vec<usize>,
    /// The model vertices that end-cap is made of, so the same point can be
    /// followed as the fire animation moves the barrel.
    muzzle_slice: Vec<usize>,
    /// Where the barrel ends in the pose being drawn this frame. The recoil is
    /// applied to the mesh, not the entity, so a flash pinned to `muzzle` would
    /// sit still while the gun moved out from under it.
    pub muzzle_now: Vec3,
    /// A double-barrelled gun's two bores, either side of the centre line in
    /// model space, right barrel first; `[0.0, 0.0]` for a gun with one barrel.
    pub bores: [f32; 2],
    /// Seconds since this gun started to come up: the originals' `shakel`
    /// starts at 0.2 and grows to 4 over forty seconds, so a fresh draw is
    /// nearly still and the tremor builds as the hunt goes on.
    sway_time: f32,
}

pub fn spawn(
    mut commands: Commands,
    selection: Res<HuntSelection>,
    camera: Query<Entity, With<Player>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
    mut sounds: ResMut<weapon::WeaponAudio>,
    mut audio: ResMut<Assets<AudioSource>>,
) {
    let Ok(camera) = camera.single() else {
        return;
    };
    for index in selection.carried() {
        spawn_weapon(
            &mut commands,
            &mut meshes,
            &mut materials,
            &mut images,
            &mut sounds,
            &mut audio,
            camera,
            index,
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn spawn_weapon(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    images: &mut Assets<Image>,
    sounds: &mut weapon::WeaponAudio,
    audio: &mut Assets<AudioSource>,
    camera: Entity,
    index: usize,
) {
    let data = weapon::data(index);
    // A gun the phones ship keeps the phone's own sounds whichever model is
    // drawn: those clips are the only ones the port has for those weapons.
    let mut phone = data
        .mobile
        .and_then(|name| match mobile::weapon(mobile::Game::IceAge, name) {
            Ok(art) => Some(art),
            Err(error) => {
                warn!("could not load the phone's {name}: {error}");
                None
            }
        });
    if let Some(art) = phone.as_mut() {
        let clips = std::mem::take(&mut art.sounds);
        sounds.store(index, clips.map(|bytes| audio.add(AudioSource { bytes: bytes.into() })));
    }
    // A gun the phones ship comes out of their APK, and the rest are the PC
    // games' CAR files.
    let model = match phone {
        Some(art) => art.model,
        None => match dino::load_file(Path::new(data.model)) {
            Ok(model) => model,
            Err(error) => {
                warn!("could not load {}: {error}", data.model);
                return;
            }
        },
    };

    // The near model is one piece, so a weapon that uses `sfOpacity` gets the
    // keyed texture throughout, as it always has.
    // The muzzle is the farthest-forward vertex on the centre line, which is
    // the barrel in every one of these models; a stock or a sight off to the
    // side cannot claim it.
    // The forward-most slice of the centre line is the barrel's end cap: take
    // its middle rather than the single farthest vertex, which is usually the
    // top of the front sight and would hang the flare above the bore.
    let muzzle = muzzle_point(&model.vertices);
    let muzzle_slice = muzzle_indices(&model.vertices);
    let bores = bores(&model.vertices);
    let texture = images.add(if model.opacity {
        dino::build_keyed_texture(&model)
    } else {
        dino::build_texture(&model)
    });
    let opaque: Vec<usize> = (0..model.vertices.len())
        .filter(|&corner| !model.transparent[corner])
        .collect();
    let see_through: Vec<usize> = (0..model.vertices.len())
        .filter(|&corner| model.transparent[corner])
        .collect();

    for (corners, blended) in [(opaque, false), (see_through, true)] {
        if corners.is_empty() {
            continue;
        }
        let mesh = meshes.add(dino::build_mesh_part(&model, &corners));
        let mut material = StandardMaterial {
            base_color_texture: Some(texture.clone()),
            perceptual_roughness: 1.0,
            unlit: true,
            // Negating Z for the near model mirrors its winding, and the
            // originals cull every face that is not flagged `sfDoubleSide`.
            cull_mode: Some(Face::Front),
            depth_bias: VIEW_DEPTH_BIAS,
            alpha_mode: if model.opacity {
                // `GenerateAlphaFlags` colour keys texel 0 for these models.
                AlphaMode::Mask(0.5)
            } else {
                AlphaMode::Opaque
            },
            ..default()
        };
        if blended {
            // `sfTransparent` faces are drawn at `0x70` alpha over the opaque
            // ones, e.g. the scoped rifle's lens.
            material.base_color = Color::srgba(1.0, 1.0, 1.0, 0x70 as f32 / 255.0);
            material.alpha_mode = AlphaMode::Blend;
        }
        commands.spawn((
            HuntWorld,
            // The original near-model pass is drawn after the world instead of
            // into it, so it never casts a shadow.
            NotShadowCaster,
            ViewModel {
                weapon: index,
                model: model.clone(),
                mesh: mesh.clone(),
                corners,
                muzzle_slice: muzzle_slice.clone(),
                muzzle_now: muzzle,
                bores,
                sway_time: 0.0,
            },
            Mesh3d(mesh),
            MeshMaterial3d(materials.add(material)),
            RenderLayers::layer(VIEW_LAYER),
            Transform::from_xyz(
                data.near_offset.0,
                data.near_offset.1,
                data.near_offset.2,
            )
            .with_scale(Vec3::splat(data.near_scale)),
            Visibility::Hidden,
            ChildOf(camera),
        ));
    }
}

/// The indices of the barrel's end cap: the centre-line vertices in the
/// forward-most slice. A stock or a sight off to the side cannot claim it, and
/// taking the slice's middle rather than its farthest vertex keeps the flare on
/// the bore instead of the top of the front sight.
fn muzzle_indices(vertices: &[[f32; 3]]) -> Vec<usize> {
    let front = vertices
        .iter()
        .filter(|vertex| vertex[0].abs() < 0.06)
        .map(|vertex| vertex[2])
        .fold(f32::NEG_INFINITY, f32::max);
    if !front.is_finite() {
        return Vec::new();
    }
    vertices
        .iter()
        .enumerate()
        .filter(|(_, vertex)| {
            vertex[0].abs() < 0.06 && vertex[2] > front - front.abs().max(0.2) * 0.03
        })
        .map(|(index, _)| index)
        .collect()
}

/// Seconds into a gun's fire clip at which the gun actually kicks.
///
/// The phones' revolver spends its first frames doing nothing: the hammer
/// falls on frame 5 of 20 at 30 fps, so played from frame 0 the gun sits still
/// for a sixth of a second after the bang and the flash, which is exactly the
/// "lag" it looked like. Its fire clip is started at the frame the recoil
/// begins instead. The PC clips move on frame 0 and need no shift.
fn fire_lead(weapon: usize) -> f32 {
    match weapon {
        6 => 6.0 / 30.0,
        _ => 0.0,
    }
}

/// The originals' `shakel`: a yaw/pitch tremor, not a translation or a roll.
///
/// `shakel` starts at 0.2 when the gun comes up and grows by `TimeDt / 10000` a
/// frame to 4, so the tremor builds over forty seconds. The original applied
/// `shakel * sin(RealTime / 300) / 200` to yaw and `/ 400` to pitch, up to 0.02
/// and 0.01 rad. The port uses half those amplitudes because the original also
/// put the shot on the swayed axis; here the shot stays on the camera axis, so
/// the sight must not visibly leave it. The phone's revolver has no `shakel`
/// data and keeps still.
fn idle_sway(seconds: f32, speed: f32, scoped: bool, weight: f32) -> Quat {
    let still = (1.0 - speed / 0.45).clamp(0.0, 1.0);
    if still <= 0.0 || weight <= 0.0 {
        return Quat::IDENTITY;
    }
    // 0.2 .. 4 over forty seconds, normalised to 0.05 .. 1.
    let breath = (0.05 + 0.95 * (seconds / 40.0).min(1.0)) * still * weight;
    let amount = if scoped { breath * 0.35 } else { breath };
    let phase = seconds / 0.3;
    Quat::from_euler(
        EulerRot::YXZ,
        0.010 * amount * phase.cos(),
        0.005 * amount * phase.sin(),
        0.0,
    )
}

/// The two bores of a double-barrelled gun, as their centres either side of the
/// model's own centre line, the right-hand barrel first. Both zero for a gun
/// with one barrel.
///
/// What tells them apart is the metal between them: a single barrel's front
/// face is one ring around the bore, with vertices all the way across the centre
/// line, while two barrels leave a gap the width of the rib between them. Only
/// the double barrel has that gap; every other gun's front face crosses zero.
fn bores(vertices: &[[f32; 3]]) -> [f32; 2] {
    let front = vertices
        .iter()
        .map(|vertex| vertex[2])
        .fold(f32::NEG_INFINITY, f32::max);
    if !front.is_finite() {
        return [0.0; 2];
    }
    let mut xs: Vec<f32> = vertices
        .iter()
        .filter(|vertex| vertex[2] > front - 0.05)
        .map(|vertex| vertex[0])
        .collect();
    xs.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let gap = xs
        .windows(2)
        .filter(|pair| pair[0] < 0.0 && pair[1] > 0.0)
        .map(|pair| pair[1] - pair[0])
        .fold(0.0, f32::max);
    if gap < 0.02 {
        return [0.0; 2];
    }
    let mean = |side: &[f32]| side.iter().sum::<f32>() / side.len() as f32;
    let left: Vec<f32> = xs.iter().copied().filter(|x| *x < 0.0).collect();
    let right: Vec<f32> = xs.iter().copied().filter(|x| *x > 0.0).collect();
    if left.is_empty() || right.is_empty() {
        return [0.0; 2];
    }
    // Right then left: a side-by-side's front trigger fires the right barrel,
    // so that is the one the first shot comes out of.
    [mean(&right), mean(&left)]
}

/// Where the barrel ends in a pose, in the near model's own space.
fn muzzle_point(vertices: &[[f32; 3]]) -> Vec3 {
    let slice = muzzle_indices(vertices);
    if slice.is_empty() {
        return Vec3::new(0.0, -0.02, -0.35);
    }
    let mut sum = Vec3::ZERO;
    for &index in &slice {
        let vertex = vertices[index];
        sum += Vec3::new(vertex[0], vertex[1], -vertex[2]);
    }
    sum / slice.len() as f32
}

pub fn animate(
    time: Res<Time>,
    session: Res<HuntSession>,
    player: Query<&Player>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut models: Query<(&mut ViewModel, &mut Visibility, &mut Transform)>,
) {
    let speed = player.single().map(|player| player.velocity.length()).unwrap_or(0.0);
    // Only the weapon in hand is drawn; the rest wait in the pack.
    let mut posed: Vec<Option<Vec<[f32; 3]>>> = vec![None; armoury::len()];
    for (mut view, mut visibility, mut transform) in &mut models {
        if view.weapon != session.weapon {
            *visibility = Visibility::Hidden;
            view.sway_time = 0.0;
            continue;
        }
        let Some(slot) = posed.get_mut(view.weapon) else {
            *visibility = Visibility::Hidden;
            continue;
        };
        let data = weapon::data(view.weapon);
        // Through the optic the near model is the scope's own frame: the
        // sniper's CAR is the black surround the magnified view sits in. Its
        // fire clip throws the whole rifle back, which took the plate out of
        // the view and left the hunter staring at a bare three-power zoom for
        // half a second after every shot. The clip is held on its first frame
        // while the optic is up, so the window stays framed; the shot is read
        // from the smoke and the report instead.
        let scoped = weapon::scoped(view.weapon, session.weapon_state);
        let pose = match session.weapon_state {
            weapon::DRAWING => Some((0, (data.draw_time - session.weapon_time).max(0.0))),
            weapon::READY => Some((
                1,
                if session.weapon_time > 0.0 && !scoped {
                    (data.fire_time - session.weapon_time).max(0.0) + fire_lead(view.weapon)
                } else {
                    0.0
                },
            )),
            weapon::LOWERING => Some((2, (data.holster_time - session.weapon_time).max(0.0))),
            weapon::RELOADING => Some(if view.model.animations.len() > 3 {
                (3, (data.reload_time - session.weapon_time).max(0.0))
            } else {
                // A gun with no reload clip waits in its ready pose.
                (1, 0.0)
            }),
            _ => None,
        };
        let Some((animation, elapsed)) = pose else {
            *visibility = Visibility::Hidden;
            view.sway_time = 0.0;
            continue;
        };
        *visibility = Visibility::Inherited;
        // The gun's resting pose plus the original's two-axis breathing. The
        // pose is rebuilt each frame from the gun's own offset and scale.
        let rotation = idle_sway(view.sway_time, speed, scoped, data.sway);
        *transform = Transform {
            translation: Vec3::new(
                data.near_offset.0,
                data.near_offset.1,
                data.near_offset.2,
            ),
            rotation,
            scale: Vec3::splat(data.near_scale),
        };
        view.sway_time = (view.sway_time + time.delta_secs()).min(40.0);
        if slot.is_none() {
            *slot = Some(view.model.pose(animation, elapsed, false));
        }
        let Some(source) = slot.as_ref() else {
            continue;
        };
        let positions: Vec<[f32; 3]> = view
            .corners
            .iter()
            .map(|&corner| {
                let vertex = source[corner];
                [vertex[0], vertex[1], -vertex[2]]
            })
            .collect();
        if let Some(mut mesh) = meshes.get_mut(&view.mesh) {
            mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
        }
        // Follow the barrel into the pose, so a flash can be put where the
        // muzzle actually is this frame rather than where it rested.
        if !view.muzzle_slice.is_empty() {
            let mut sum = Vec3::ZERO;
            for &index in &view.muzzle_slice {
                let vertex = source[index];
                sum += Vec3::new(vertex[0], vertex[1], -vertex[2]);
            }
            view.muzzle_now = sum / view.muzzle_slice.len() as f32;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The drift starts nearly still, grows over forty seconds, stays tiny,
    /// and is gone once the hunter walks, when the head bob moves the gun.
    #[test]
    fn the_idle_sway_breathes_grows_and_stops_when_walking() {
        let start = idle_sway(0.0, 0.0, false, 1.0);
        let later = idle_sway(10.0, 0.0, false, 1.0);
        let grown = idle_sway(20.0, 0.0, false, 1.0);
        assert!(later.angle_between(Quat::IDENTITY) > start.angle_between(Quat::IDENTITY));
        assert!(grown.angle_between(Quat::IDENTITY) > later.angle_between(Quat::IDENTITY));
        assert!(grown.angle_between(Quat::IDENTITY) < 0.02);

        let walking = idle_sway(10.0, 2.4, false, 1.0);
        assert!(walking.angle_between(Quat::IDENTITY) < 1e-6);

        // The optic turns gently but does not take the sight off the bore as
        // far as the open sight does.
        let scoped = idle_sway(20.0, 0.0, true, 1.0);
        assert!(scoped.angle_between(Quat::IDENTITY) > 0.0);
        assert!(scoped.angle_between(Quat::IDENTITY) < grown.angle_between(Quat::IDENTITY));

        // The phone's revolver has no `shakel` data of its own, so it is held
        // perfectly still.
        assert_eq!(idle_sway(20.0, 0.0, false, 0.0), Quat::IDENTITY);
        assert_eq!(weapon::WEAPONS[6].sway, 0.0);
        assert_eq!(weapon::WEAPONS[2].sway, 1.0);
    }

    /// Two rings either side of the centre line are two barrels; one ring that
    /// straddles it is a single barrel, and its flash stays on the centre.
    #[test]
    fn a_double_barrel_has_two_bores() {
        let twin = [
            [-0.10, 0.0, 2.2],
            [-0.02, 0.0, 2.2],
            [0.02, 0.0, 2.2],
            [0.10, 0.0, 2.2],
        ];
        let pair = bores(&twin);
        assert!((pair[0] - 0.06).abs() < 1e-4, "{pair:?}");
        assert!((pair[1] + 0.06).abs() < 1e-4, "{pair:?}");

        // One ring around a single bore: it crosses the centre line.
        let single = [[-0.02, 0.0, 2.2], [0.0, 0.02, 2.2], [0.02, 0.0, 2.2]];
        assert_eq!(bores(&single), [0.0; 2]);
    }

    /// Every gun but the double barrel has one bore, and the double barrel's
    /// two are the barrels either side of its rib.
    #[test]
    fn only_the_double_barrel_has_two_bores() {
        for index in 0..weapon::WEAPONS.len() {
            let data = weapon::data(index);
            if data.mobile.is_some() {
                continue;
            }
            let model = dino::load_file(std::path::Path::new(data.model))
                .unwrap_or_else(|error| panic!("{}: {error}", data.model));
            let pair = bores(&model.vertices);
            if index == 4 {
                assert!(pair[0] > 0.03 && pair[1] < -0.03, "double barrel: {pair:?}");
            } else {
                assert_eq!(pair, [0.0; 2], "weapon {index}: {pair:?}");
            }
        }
    }
}
