//! The loading screen before a hunt.
//!
//! A black screen with the Tyrannosaurus in its run clip, turning slowly, and
//! one hint at a time across the top, picked at random every few seconds. When
//! the hunt's own world has been asked for, the screen hands over: the hunt
//! comes up and the hunter is held at the spawn until he presses space, with the
//! animal's roar announcing it.

use std::sync::Arc;

use bevy::audio::{AudioPlayer, AudioSource, PlaybackSettings, Volume};
use bevy::prelude::*;
use bevy::text::LetterSpacing;

use crate::content;
use crate::game::animals::{art_from_model, build_animal_mesh};
use crate::game::dino::{self, Model};
use crate::game::player::Player;
use crate::game::terrain::MapKind;
use crate::states::Screen;

/// How long the reel runs before the hunt is offered. The screen then stays up,
/// orbiting the animal, until the hunter presses space.
const LOAD_TIME: f32 = 2.6;
/// Radians a second the camera travels around the animal.
const ORBIT: f32 = 0.28;
/// Seconds a tip holds before another is picked.
const TIP_TIME: f32 = 4.0;
/// The hints, kept in the voice the originals' own loading text used. One is
/// shown at a time: the whole list scrolling past at once read as a ticker
/// rather than something to read.
const HINTS: [&str; 6] = [
    "The islands are read out of the games' own data, in place",
    "A predator hears the shot long before it sees the muzzle",
    "Keep the wind in your face: scent carries",
    "Tranquilized animals sleep, and wake",
    "The Tyrannosaurus is faster than it looks",
    "Aim for the heart, not the herd",
];

/// The run on the loading screen.
#[derive(Component)]
pub struct LoadingRex {
    model: Arc<Model>,
    parts: Vec<(Handle<Mesh>, Vec<usize>)>,
    clip: usize,
    phase: f32,
}

/// The light that follows the camera, so the animal's near side is never black.
#[derive(Component)]
pub struct FillLight;

/// The one tip on screen and how long it has left.
#[derive(Component)]
pub struct LoadingTip {
    timer: f32,
    shown: usize,
    /// A small xorshift, so the pick does not need the island's generator.
    rng: u64,
}

/// A non-zero seed for the tip picker: two hunts should not open on the same
/// line.
fn seed() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|elapsed| elapsed.as_nanos() as u64)
        .unwrap_or(0x9E37_79B9_7F4A_7C15)
        | 1
}

/// The line that says the reel is still running, then asks for the space bar.
#[derive(Component)]
pub struct LoadingPrompt;

/// Everything this screen put in the world, so it can all be taken away.
#[derive(Component)]
pub struct LoadingScene;

#[derive(Resource, Default)]
pub struct LoadingTime(f32);

pub fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
    assets: Res<AssetServer>,
    cameras: Query<Entity, With<Player>>,
    mut clear: ResMut<ClearColor>,
    existing: Query<Entity, With<LoadingScene>>,
) {
    for entity in &existing {
        commands.entity(entity).despawn();
    }
    commands.insert_resource(LoadingTime::default());
    // The game's own camera is used — UI only draws on it — with the whole
    // screen cleared to black and its fog taken off.
    clear.0 = Color::BLACK;
    for entity in &cameras {
        commands
            .entity(entity)
            .insert(Transform::from_xyz(9.0, 3.6, 11.5).looking_at(Vec3::new(0.0, 1.7, 0.0), Vec3::Y))
            .insert(DistanceFog::default())
            .insert(AmbientLight {
                color: Color::WHITE,
                brightness: 1_400.0,
                ..default()
            });
    }
    commands.spawn((
        LoadingScene,
        DirectionalLight {
            illuminance: 12_000.0,
            shadow_maps_enabled: false,
            ..default()
        },
        Transform::from_rotation(Quat::from_euler(EulerRot::XYZ, -0.7, 0.9, 0.0)),
    ));
    commands.spawn((
        LoadingScene,
        FillLight,
        DirectionalLight {
            illuminance: 11_000.0,
            shadow_maps_enabled: false,
            ..default()
        },
        Transform::from_rotation(Quat::from_euler(EulerRot::XYZ, -0.2, -2.4, 0.0)),
    ));

    // The animal itself, running on the spot in the middle of the dark.
    if let Ok(model) = dino::load(MapKind::Carnivores, content::TYRANNOSAURUS_REX) {
        let art = art_from_model(&model, &mut materials, &mut images);
        let built = build_animal_mesh(&art, &mut meshes);
        let clip = art
            .model
            .find_animation(&["run", "walk", "wlk"])
            .unwrap_or(0);
        let mut entity = commands.spawn((
            LoadingScene,
            LoadingRex {
                model: art.model.clone(),
                parts: built.parts,
                clip,
                phase: 0.0,
            },
            Mesh3d(built.mesh.clone()),
            MeshMaterial3d(built.material.clone()),
            // Side on, so the whole run reads across the screen.
            Transform::from_xyz(0.0, 0.0, 0.0)
                .with_rotation(Quat::from_rotation_y(-std::f32::consts::FRAC_PI_2)),
        ));
        if let Some((material, mesh)) = built.cutout {
            entity.with_children(|parent| {
                parent.spawn((Mesh3d(mesh), MeshMaterial3d(material)));
            });
        }
    }

    // One tip at a time, centred across the top.
    commands.spawn((
        LoadingScene,
        Node {
            position_type: PositionType::Absolute,
            left: Val::Px(0.0),
            right: Val::Px(0.0),
            top: Val::Px(22.0),
            height: Val::Px(24.0),
            justify_content: JustifyContent::Center,
            ..default()
        },
        GlobalZIndex(2),
        children![(
            LoadingTip {
                timer: 0.0,
                shown: usize::MAX,
                rng: seed(),
            },
            Text::new(""),
            TextFont {
                font: FontSource::serif(),
                font_size: FontSize::Px(15.0),
                ..default()
            },
            TextColor(Color::srgba(0.86, 0.85, 0.66, 0.85)),
            LetterSpacing::Px(1.0),
        )],
    ));
    commands.spawn((
        LoadingScene,
        Node {
            position_type: PositionType::Absolute,
            bottom: Val::Px(26.0),
            left: Val::Px(0.0),
            right: Val::Px(0.0),
            justify_content: JustifyContent::Center,
            ..default()
        },
        children![(
            LoadingPrompt,
            Text::new("LOADING"),
            TextFont {
                font: FontSource::serif(),
                font_size: FontSize::Px(12.0),
                ..default()
            },
            TextColor(Color::srgba(0.69, 0.69, 0.51, 0.7)),
            LetterSpacing::Px(3.0),
        )],
    ));
    let _ = assets;
}

/// Runs the animal's clip, drifts the camera around it, rolls the hints and
/// hands over to the hunt when the reel is done.
pub fn animate(
    time: Res<Time>,
    mut clock: ResMut<LoadingTime>,
    mut rex: Query<(&mut LoadingRex, &mut Transform), (Without<FillLight>, Without<Player>)>,
    mut tips: Query<(&mut LoadingTip, &mut Text), Without<LoadingPrompt>>,
    mut cameras: Query<&mut Transform, (With<Player>, Without<LoadingRex>)>,
    mut lights: Query<&mut Transform, (With<FillLight>, Without<Player>)>,
    mut prompt: Query<&mut Text, (With<LoadingPrompt>, Without<LoadingTip>)>,
    keys: Res<ButtonInput<KeyCode>>,
    mut commands: Commands,
    mut audio: ResMut<Assets<AudioSource>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut roar: Local<Option<Handle<AudioSource>>>,
    mut next: ResMut<NextState<Screen>>,
) {
    let dt = time.delta_secs().min(0.1);
    clock.0 += dt;

    for (mut rex, mut transform) in &mut rex {
        rex.phase += dt;
        let positions = rex.model.pose(rex.clip, rex.phase, true);
        for (handle, corners) in &rex.parts {
            let vertices: Vec<[f32; 3]> = corners.iter().map(|&corner| positions[corner]).collect();
            if let Some(mut mesh) = meshes.get_mut(handle) {
                mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, vertices);
            }
        }
        // A slow turn of its own under the camera's orbit.
        transform.rotation = Quat::from_rotation_y(
            -std::f32::consts::FRAC_PI_2 + 0.12 * clock.0,
        );
    }

    // A demo camera: it keeps circling the animal, so the run is read from
    // every side while the screen waits.
    let angle = -0.9 + ORBIT * clock.0;
    let orbit = Vec3::new(angle.sin() * 7.4, 2.5, angle.cos() * 7.4);
    let aim = Vec3::new(0.0, 1.5, 0.0);
    if let Ok(mut camera) = cameras.single_mut() {
        camera.translation = orbit;
        camera.look_at(aim, Vec3::Y);
    }
    // The fill light rides with the camera, so the animal's near side is lit
    // whatever the turn brings round.
    if let Ok(mut light) = lights.single_mut() {
        light.rotation = Transform::from_translation(orbit)
            .looking_at(aim, Vec3::Y)
            .rotation;
    }

    // One tip at a time, changed every few seconds. A new pick never repeats the
    // one already up: a loader that shows the same line twice looks stuck.
    for (mut tip, mut text) in &mut tips {
        tip.timer -= dt;
        if tip.timer > 0.0 && tip.shown != usize::MAX {
            continue;
        }
        tip.rng ^= tip.rng << 13;
        tip.rng ^= tip.rng >> 7;
        tip.rng ^= tip.rng << 17;
        let mut next = (tip.rng % HINTS.len() as u64) as usize;
        if next == tip.shown {
            next = (next + 1) % HINTS.len();
        }
        tip.shown = next;
        tip.timer = TIP_TIME;
        text.0 = HINTS[next].to_string();
    }

    if clock.0 > LOAD_TIME {
        for mut text in &mut prompt {
            if text.0 != "PRESS SPACE" {
                text.0 = "PRESS SPACE".to_string();
            }
        }
        if keys.just_pressed(KeyCode::Space) {
            // The animal's own roar sends the hunter onto the island, as the
            // hunt intro used to: the reel has already stood in for the wait.
            if roar.is_none() {
                let pcm = rex.iter().next().and_then(|(rex, _)| {
                    rex.model
                        .sounds
                        .iter()
                        .find(|(name, _)| {
                            let name = name.to_ascii_lowercase();
                            ["roar", "scream", "call"]
                                .iter()
                                .any(|key| name.contains(key))
                        })
                        .or_else(|| rex.model.sounds.first())
                        .map(|(_, pcm)| crate::game::rsc::pcm_wav(pcm))
                });
                if let Some(wav) = pcm {
                    *roar = Some(audio.add(AudioSource { bytes: wav.into() }));
                }
            }
            if let Some(handle) = roar.clone() {
                // At half volume: the roar marks the hand-over rather than
                // landing on the hunter.
                commands.spawn((
                    AudioPlayer::new(handle),
                    PlaybackSettings::DESPAWN.with_volume(Volume::Linear(0.5)),
                ));
            }
            next.set(Screen::Hunt);
        }
    }
}

/// Puts the hunt's camera back and takes the dark away.
pub fn teardown(
    mut commands: Commands,
    scene: Query<Entity, With<LoadingScene>>,
    cameras: Query<Entity, With<Player>>,
    mut clear: ResMut<ClearColor>,
) {
    for entity in &scene {
        commands.entity(entity).despawn();
    }
    clear.0 = crate::ui::theme::BG;
    for entity in &cameras {
        commands.entity(entity).remove::<AmbientLight>();
    }
}
