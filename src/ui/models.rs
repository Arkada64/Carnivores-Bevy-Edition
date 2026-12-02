//! A dev-only model turntable, opened with `CARNY_MODELS=1`.
//!
//! It exists to render a picture of a model for the program icon: the animal
//! or gun stands on a black stage, the camera circles it, and Enter saves a
//! 1024 x 1024 PNG to `target/icon_<name>.png`.
//!
//! Arrows pick the next or previous model, Enter saves the picture and Escape
//! leaves. The keys are printed to the console rather than drawn on screen so
//! the capture has nothing in it but the model.
//!
//! This screen is a development tool, not a part of the game: nothing links to
//! it and it is only reachable through the environment variable.

use std::path::Path;
use std::sync::Arc;

use bevy::prelude::*;
use bevy::render::view::screenshot::{save_to_disk, Screenshot};
use bevy::window::PrimaryWindow;

use crate::content;
use crate::game::animals::{art_from_model, build_animal_mesh};
use crate::game::dino::{self, Model};
use crate::game::mobile;
use crate::game::player::Player;
use crate::game::terrain::MapKind;
use crate::game::weapon;

/// A model the viewer can put on the stage.
struct Entry {
    label: String,
    source: Source,
    slug: String,
}

enum Source {
    Species(usize),
    Gun(usize),
}

#[derive(Resource, Default)]
pub struct Viewer {
    entries: Vec<Entry>,
    current: usize,
    /// Set when the model on the stage has to be replaced.
    pending: bool,
    /// Seconds the stage has been turning.
    phase: f32,
    /// Framing of whatever is on the stage now.
    height: f32,
}

#[derive(Component)]
pub struct StageModel {
    model: Arc<Model>,
    parts: Vec<(Handle<Mesh>, Vec<usize>)>,
    clip: usize,
}

#[derive(Component)]
pub struct StageLight;

#[derive(Resource, Default)]
pub struct Saved(usize);

pub fn setup(
    mut commands: Commands,
    mut viewer: ResMut<Viewer>,
    mut clear: ResMut<ClearColor>,
    mut windows: Query<&mut Window, With<PrimaryWindow>>,
    cameras: Query<Entity, With<Player>>,
) {
    // A square window: an icon is square, and the capture keeps its framing.
    for mut window in &mut windows {
        window.resolution.set(1024.0, 1024.0);
    }
    clear.0 = Color::BLACK;
    for entity in &cameras {
        commands
            .entity(entity)
            .insert(Transform::from_xyz(6.0, 3.0, 6.0).looking_at(Vec3::new(0.0, 1.5, 0.0), Vec3::Y))
            .insert(DistanceFog::default())
            .insert(AmbientLight {
                color: Color::WHITE,
                brightness: 900.0,
                ..default()
            });
    }
    commands.spawn((
        StageLight,
        DirectionalLight {
            illuminance: 14_000.0,
            shadow_maps_enabled: false,
            ..default()
        },
        Transform::from_rotation(Quat::from_euler(EulerRot::XYZ, -0.65, 0.8, 0.0)),
    ));
    commands.spawn((
        StageLight,
        DirectionalLight {
            illuminance: 8_000.0,
            shadow_maps_enabled: false,
            ..default()
        },
        Transform::from_rotation(Quat::from_euler(EulerRot::XYZ, -0.15, -2.2, 0.0)),
    ));

    let mut entries: Vec<Entry> = content::SPECIES
        .iter()
        .enumerate()
        .map(|(index, species)| Entry {
            label: species.name.to_string(),
            slug: slug_of(species.name),
            source: Source::Species(index),
        })
        .collect();
    for index in 0..weapon::WEAPONS.len() {
        let name = content::WEAPONS[index].name;
        entries.push(Entry {
            label: format!("GUN {name}"),
            slug: slug_of(name),
            source: Source::Gun(index),
        });
    }

    // `CARNY_MODELS=Rex` starts on the first model whose name contains it.
    let start = std::env::var("CARNY_MODELS")
        .ok()
        .and_then(|wanted| {
            let wanted = wanted.to_ascii_lowercase();
            entries
                .iter()
                .position(|entry| entry.label.to_ascii_lowercase().contains(&wanted))
        })
        .unwrap_or(0);
    *viewer = Viewer {
        entries,
        current: start,
        pending: true,
        phase: 0.0,
        height: 2.0,
    };
    println!(
        "models: {} entries. Left/Right pick, Enter saves target/icon_<name>.png, Esc leaves.",
        viewer.entries.len()
    );
}

/// Puts the chosen model on the stage.
pub fn present(
    mut commands: Commands,
    mut viewer: ResMut<Viewer>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
    existing: Query<Entity, With<StageModel>>,
) {
    if !viewer.pending {
        return;
    }
    viewer.pending = false;
    for entity in &existing {
        commands.entity(entity).despawn();
    }
    let Some(entry) = viewer.entries.get(viewer.current) else {
        return;
    };
    let label = entry.label.clone();
    let Some(model) = load(&entry.source) else {
        warn!("models: {label} could not be loaded");
        return;
    };
    let art = art_from_model(&model, &mut materials, &mut images);
    let built = build_animal_mesh(&art, &mut meshes);
    let clip = art
        .model
        .find_animation(&["idle", "walk", "wlk", "run"])
        .unwrap_or(0);
    viewer.height = art.model.height.max(0.4);
    let mut entity = commands.spawn((
        StageModel {
            model: art.model.clone(),
            parts: built.parts,
            clip,
        },
        Mesh3d(built.mesh.clone()),
        MeshMaterial3d(built.material.clone()),
        Transform::default(),
    ));
    if let Some((material, mesh)) = built.cutout {
        entity.with_children(|parent| {
            parent.spawn((Mesh3d(mesh), MeshMaterial3d(material)));
        });
    }
    println!("models: {label} ({:.2} m tall)", viewer.height);
}

pub fn animate(
    time: Res<Time>,
    mut viewer: ResMut<Viewer>,
    mut stage: Query<(&mut StageModel, &mut Transform)>,
    mut cameras: Query<&mut Transform, (With<Player>, Without<StageModel>)>,
    mut lights: Query<&mut Transform, (With<StageLight>, Without<Player>, Without<StageModel>)>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    let dt = time.delta_secs().min(0.1);
    viewer.phase += dt;
    for (model, mut transform) in &mut stage {
        let positions = model.model.pose(model.clip, viewer.phase, true);
        for (handle, corners) in &model.parts {
            let vertices: Vec<[f32; 3]> = corners.iter().map(|&corner| positions[corner]).collect();
            if let Some(mut mesh) = meshes.get_mut(handle) {
                mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, vertices);
            }
        }
        transform.rotation = Quat::from_rotation_y(viewer.phase * 0.45);
    }
    let height = viewer.height;
    let aim = Vec3::new(0.0, height * 0.5, 0.0);
    let radius = height * 1.45 + 1.2;
    let angle = viewer.phase * 0.35;
    let orbit = Vec3::new(angle.sin() * radius, height * 0.62, angle.cos() * radius);
    if let Ok(mut camera) = cameras.single_mut() {
        camera.translation = orbit;
        camera.look_at(aim, Vec3::Y);
    }
    if let Ok(mut light) = lights.single_mut() {
        light.rotation = Transform::from_translation(orbit)
            .looking_at(aim, Vec3::Y)
            .rotation;
    }
}

pub fn keys(
    mut commands: Commands,
    mut viewer: ResMut<Viewer>,
    mut saved: ResMut<Saved>,
    keys: Res<ButtonInput<KeyCode>>,
    mut exit: MessageWriter<AppExit>,
) {
    if keys.just_pressed(KeyCode::ArrowRight) || keys.just_pressed(KeyCode::ArrowDown) {
        viewer.current = (viewer.current + 1) % viewer.entries.len().max(1);
        viewer.pending = true;
    }
    if keys.just_pressed(KeyCode::ArrowLeft) || keys.just_pressed(KeyCode::ArrowUp) {
        let len = viewer.entries.len().max(1);
        viewer.current = (viewer.current + len - 1) % len;
        viewer.pending = true;
    }
    if keys.just_pressed(KeyCode::Escape) {
        exit.write(AppExit::Success);
    }
    if keys.just_pressed(KeyCode::Enter) || keys.just_pressed(KeyCode::NumpadEnter) {
        let Some(entry) = viewer.entries.get(viewer.current) else {
            return;
        };
        let name = if saved.0 == 0 {
            format!("icon_{}.png", entry.slug)
        } else {
            format!("icon_{}_{}.png", entry.slug, saved.0 + 1)
        };
        saved.0 += 1;
        let path = format!("target/{name}");
        commands.spawn(Screenshot::primary_window()).observe(save_to_disk(path));
    }
}

pub fn teardown(
    mut commands: Commands,
    mut clear: ResMut<ClearColor>,
    models: Query<Entity, With<StageModel>>,
    lights: Query<Entity, With<StageLight>>,
    cameras: Query<Entity, With<Player>>,
) {
    for entity in &models {
        commands.entity(entity).despawn();
    }
    for entity in &lights {
        commands.entity(entity).despawn();
    }
    clear.0 = crate::ui::theme::BG;
    for entity in &cameras {
        commands.entity(entity).remove::<AmbientLight>();
    }
}

fn load(source: &Source) -> Option<Arc<Model>> {
    match *source {
        Source::Species(index) => dino::load(MapKind::Carnivores, index).ok(),
        Source::Gun(index) => {
            let data = weapon::data(index);
            if let Some(name) = data.mobile {
                mobile::weapon(mobile::Game::IceAge, name)
                    .ok()
                    .map(|art| art.model)
            } else {
                dino::load_file(Path::new(data.model)).ok()
            }
        }
    }
}

fn slug_of(name: &str) -> String {
    name.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                '_'
            }
        })
        .collect::<String>()
        .trim_matches('_')
        .replace("__", "_")
}
