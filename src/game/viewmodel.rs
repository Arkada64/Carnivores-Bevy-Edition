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

use std::path::Path;
use std::sync::Arc;

use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use bevy::render::render_resource::Face;

use crate::game::dino::{self, Model};
use crate::game::player::Player;
use crate::game::weapon;
use crate::game::{HuntSession, HuntWorld};
use crate::states::HuntSelection;

/// Drawn on top of the world, like the original near-model pass.
const VIEW_DEPTH_BIAS: f32 = 1000.0;

#[derive(Component)]
pub struct ViewModel {
    model: Arc<Model>,
    mesh: Handle<Mesh>,
    /// Triangle corners of the model that this mesh draws, in model order.
    corners: Vec<usize>,
}

pub fn spawn(
    mut commands: Commands,
    selection: Res<HuntSelection>,
    camera: Query<Entity, With<Player>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
) {
    let data = weapon::data(selection.weapon);
    let model = match dino::load_file(Path::new(data.model)) {
        Ok(model) => model,
        Err(error) => {
            warn!("could not load {}: {error}", data.model);
            return;
        }
    };
    let Ok(camera) = camera.single() else {
        return;
    };

    // The near model is one piece, so a weapon that uses `sfOpacity` gets the
    // keyed texture throughout, as it always has.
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
                model: model.clone(),
                mesh: mesh.clone(),
                corners,
            },
            Mesh3d(mesh),
            MeshMaterial3d(materials.add(material)),
            Transform::from_xyz(data.near_offset.0, data.near_offset.1, data.near_offset.2)
                .with_scale(Vec3::splat(data.near_scale)),
            Visibility::Hidden,
            ChildOf(camera),
        ));
    }
}

pub fn animate(
    session: Res<HuntSession>,
    selection: Res<HuntSelection>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut models: Query<(&ViewModel, &mut Visibility)>,
) {
    let data = weapon::data(selection.weapon);
    let pose = match session.weapon_state {
        weapon::DRAWING => Some((0, (data.draw_time - session.weapon_time).max(0.0))),
        weapon::READY => Some((
            1,
            if session.weapon_time > 0.0 {
                (data.fire_time - session.weapon_time).max(0.0)
            } else {
                0.0
            },
        )),
        weapon::LOWERING => Some((2, (data.holster_time - session.weapon_time).max(0.0))),
        _ => None,
    };

    // Every entity shares the weapon model, so the pose is written out once.
    let mut posed: Option<Vec<[f32; 3]>> = None;
    for (view, mut visibility) in &mut models {
        let Some((animation, elapsed)) = pose else {
            *visibility = Visibility::Hidden;
            continue;
        };
        *visibility = Visibility::Inherited;
        if posed.is_none() {
            posed = Some(view.model.pose(animation, elapsed, false));
        }
        let Some(source) = posed.as_ref() else {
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
    }
}
