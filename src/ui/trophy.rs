//! The trophy room: the lodge the kills hang in.
//!
//! The console does not paint this room, it walks you into it: `TROPHY.MAP` and
//! `TROPHY.RSC` are an area like any other, `PlaceHunter` drops the hunter on
//! cell (76, 70), and `PlaceTrophy` stands one record on each of the map's
//! landing cells, a band of six facing each wall. Looking at one brings up
//! `MENU/TROPHY.TGA` in the bottom-right corner with that animal's record, `R`
//! takes it off the wall (`RemoveCurrentTrophy`), and the room is saved to
//! `trophy01.sav` on the way out.
//!
//! The port loads the same map and scenery, stands the stored animals on the
//! same landing cells at the scale they were hunted at, and prints the record
//! with the score card's own text code. The camera starts where `PlaceHunter`
//! puts it and is walked with the hunt's controls, so the lodge behaves like the
//! rest of the game.

use bevy::prelude::*;
use bevy::ui::widget::NodeImageMode;
use bevy::ui_widgets::{Activate, observe};

use crate::game::animals;
use crate::game::atmosphere::Atmosphere;
use crate::game::dino;
use crate::game::player::Player;
use crate::game::rsc;
use crate::game::terrain::{self, AreaMap, MapKind};
use crate::game::terrain_material::TerrainMaterial;
use crate::game::trophies::TrophyRoom;
use crate::game::trophy;
use crate::game::world;
use crate::game::HuntWorld;
use crate::states::Screen;
use crate::ui::theme;

/// `PlaceHunter`'s spot in the lodge, in map cells.
const ROOM_CELL: (usize, usize) = (76, 70);
/// Camera height, the same eye height a hunt uses.
const EYE_HEIGHT: f32 = 1.72;
/// Scenery is merged in only around the room.
const ROOM_SCENERY_RADIUS: f32 = 90.0;
/// How far off the reticle a trophy has to be to be picked.
const PICK_ANGLE: f32 = 0.26;
const PICK_RANGE: f32 = 14.0;
/// `TrophyPic` is 210 x 124 at 480 lines, drawn at `WinW - W - 16`.
const PLATE_W: f32 = 315.0;
const PLATE_H: f32 = 186.0;

/// The lodge's mounting points: where each stored animal stands, and which way
/// it faces.
#[derive(Resource)]
pub struct RoomSlots(Vec<(Vec3, f32)>);

/// What the room is looking at, and what the plate is already drawn for.
#[derive(Resource, Default)]
pub struct RoomView {
    selected: Option<usize>,
    painted: Option<usize>,
}

/// One animal standing in the room, by record.
#[derive(Component)]
pub struct TrophyMount {
    record: usize,
}

/// The record plate in the corner.
#[derive(Component)]
pub struct RoomPlate;

pub fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
    mut terrain_materials: ResMut<Assets<TerrainMaterial>>,
    assets: Res<AssetServer>,
    room: Res<TrophyRoom>,
    mut camera: Query<(Entity, &mut Transform), With<Player>>,
) {
    let map = match terrain::load_named(MapKind::Carnivores2, "TROPHY") {
        Ok(map) => map,
        Err(error) => {
            warn!("no trophy room: {error}");
            missing(&mut commands);
            return;
        }
    };
    let scenery = match rsc::load_named(MapKind::Carnivores2, "TROPHY") {
        Ok(scenery) => scenery,
        Err(error) => {
            warn!("no trophy room scenery: {error}");
            rsc::Scenery::empty()
        }
    };
    let atmosphere = Atmosphere::from_sky(&scenery.sky);

    // `PlaceHunter`: cell (76, 70), feet on the floor.
    let spot = Vec3::new(
        ROOM_CELL.0 as f32 * terrain::CELL_SIZE - map.half() + terrain::CELL_SIZE * 0.5,
        0.0,
        ROOM_CELL.1 as f32 * terrain::CELL_SIZE - map.half() + terrain::CELL_SIZE * 0.5,
    );
    let eye = Vec3::new(spot.x, map.height(spot.x, spot.z) + EYE_HEIGHT, spot.z);

    let slots = slots(&map);
    let aimed: Vec<Vec3> = (0..room.records.len())
        .filter_map(|record| slots.0.get(record).map(|&(position, _)| position))
        .collect();
    let aim = if !aimed.is_empty() {
        let middle = aimed.iter().fold(Vec3::ZERO, |sum, &point| sum + point) / aimed.len() as f32;
        Vec3::new(middle.x, middle.y + 1.4, middle.z)
    } else if let Some(&(position, _)) = slots.0.first() {
        // An empty lodge faces the first mounting point, so the walls are in
        // frame rather than the floor under the hunter's feet.
        position + Vec3::Y * 1.4
    } else {
        eye + Vec3::NEG_Z * 12.0
    };

    world::spawn_area(
        &mut commands,
        &mut meshes,
        &mut materials,
        &mut images,
        &mut terrain_materials,
        &map,
        &atmosphere,
    );
    world::spawn_scenery(
        &mut commands,
        &mut meshes,
        &mut materials,
        &mut images,
        &map,
        &scenery,
        spot,
        ROOM_SCENERY_RADIUS,
        &[(eye, 1.2)],
    );
    world::spawn_lights(&mut commands);
    world::aim_camera(
        &mut commands,
        &mut images,
        &mut camera,
        eye,
        aim,
        &scenery.sky,
        &atmosphere,
    );

    info!(
        "trophy room: {} mounting point(s), {} record(s)",
        slots.0.len(),
        room.records.len()
    );

    hang(
        &mut commands,
        &mut meshes,
        &mut materials,
        &mut images,
        &slots,
        &room,
    );

    commands.insert_resource(slots);
    commands.insert_resource(RoomView::default());
    commands.insert_resource(map.terrain());
    ui(&mut commands, &assets);
}

/// `PlaceTrophy`: one animal per landing cell, at the scale it was hunted at.
fn hang(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    images: &mut Assets<Image>,
    slots: &RoomSlots,
    room: &TrophyRoom,
) {
    for (record, trophy) in room.records.iter().enumerate() {
        let Some(&(position, heading)) = slots.0.get(record) else {
            break;
        };
        let model = match dino::load(MapKind::Carnivores2, trophy.species) {
            Ok(model) => model,
            Err(error) => {
                warn!("trophy {record} has no model: {error}");
                continue;
            }
        };
        let art = animals::art_from_model(&model, materials, images);
        let built = animals::build_animal_mesh(&art, meshes);
        let mut entity = commands.spawn((
            HuntWorld,
            TrophyMount { record },
            Mesh3d(built.mesh.clone()),
            MeshMaterial3d(built.material.clone()),
            Transform::from_translation(position)
                .with_rotation(Quat::from_rotation_y(heading))
                .with_scale(Vec3::splat(trophy.scale.max(0.05))),
            Visibility::default(),
        ));
        if let Some((material, mesh)) = built.cutout {
            entity.with_children(|parent| {
                parent.spawn((Mesh3d(mesh), MeshMaterial3d(material)));
            });
        }
    }
}

/// The record of whatever is under the reticle, as `ProcessTrophy` does with a
/// point in front of each character.
pub fn select(
    camera: Query<&GlobalTransform, With<Player>>,
    mounts: Query<(&TrophyMount, &GlobalTransform)>,
    mut view: ResMut<RoomView>,
) {
    let Ok(camera) = camera.single() else {
        return;
    };
    let origin = camera.translation();
    let forward = camera.forward().as_vec3();
    let mut best: Option<(f32, usize)> = None;
    for (mount, transform) in &mounts {
        let to = transform.translation() + Vec3::Y * 1.0 - origin;
        let distance = to.length();
        if distance > PICK_RANGE || distance < 0.2 {
            continue;
        }
        let angle = forward.angle_between(to / distance);
        if angle > PICK_ANGLE {
            continue;
        }
        if best.is_none_or(|(closest, _)| angle < closest) {
            best = Some((angle, mount.record));
        }
    }
    view.selected = best.map(|(_, record)| record);
}

/// `MENU/TROPHY.TGA` in the corner while a trophy is in front of the hunter.
pub fn paint(
    mut commands: Commands,
    assets: Res<AssetServer>,
    room: Res<TrophyRoom>,
    mut view: ResMut<RoomView>,
    plates: Query<Entity, With<RoomPlate>>,
) {
    if view.selected == view.painted {
        return;
    }
    view.painted = view.selected;
    for entity in &plates {
        commands.entity(entity).despawn();
    }
    let Some(record) = view.selected else {
        return;
    };
    let Some(trophy) = room.records.get(record) else {
        return;
    };
    let rows = trophy::core_rows(trophy);
    commands.spawn((
        HuntWorld,
        RoomPlate,
        Node {
            position_type: PositionType::Absolute,
            // `x0 = WinW - W - 16, y0 = WinH - H - 12`.
            right: px(24),
            bottom: px(18),
            width: px(PLATE_W),
            height: px(PLATE_H),
            ..default()
        },
        ImageNode {
            image: assets.load("ui/hud/trophy.png"),
            image_mode: NodeImageMode::Stretch,
            ..default()
        },
        children![(
            Node {
                position_type: PositionType::Absolute,
                left: px(0),
                top: px(0),
                width: percent(100),
                height: percent(100),
                flex_direction: FlexDirection::Column,
                justify_content: JustifyContent::Center,
                padding: UiRect::axes(px(22), px(18)),
                ..default()
            },
            children![trophy::rows_ui(&rows, 10.0, 17.0)],
        )],
    ));
}

/// `R` takes the trophy off the wall; Escape walks back to the menu.
pub fn keys(
    keys: Res<ButtonInput<KeyCode>>,
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
    slots: Res<RoomSlots>,
    mut room: ResMut<TrophyRoom>,
    mut view: ResMut<RoomView>,
    mounts: Query<Entity, With<TrophyMount>>,
    mut next: ResMut<NextState<Screen>>,
) {
    if keys.just_pressed(KeyCode::Escape) {
        next.set(Screen::MainMenu);
        return;
    }
    if !keys.just_pressed(KeyCode::KeyR) {
        return;
    }
    let Some(record) = view.selected else {
        return;
    };
    if record >= room.records.len() {
        return;
    }
    room.remove(record);
    room.save();

    // The remaining records shift down a slot, so the room is rehung.
    for entity in &mounts {
        commands.entity(entity).despawn();
    }
    view.selected = None;
    view.painted = None;
    hang(
        &mut commands,
        &mut meshes,
        &mut materials,
        &mut images,
        &slots,
        &room,
    );
}

/// The room is written when it is left, as `SaveTrophy` does at the end of a
/// hunt.
pub fn save(room: Res<TrophyRoom>) {
    room.save();
}

/// The room's mount positions, ordered around its walls.
fn slots(map: &AreaMap) -> RoomSlots {
    let mut points: Vec<(Vec3, f32)> = terrain::landing_cells(map)
        .iter()
        .map(|&(i, j)| {
            let x = i as f32 * terrain::CELL_SIZE - map.half() + terrain::CELL_SIZE * 0.5;
            let z = j as f32 * terrain::CELL_SIZE - map.half() + terrain::CELL_SIZE * 0.5;
            (Vec3::new(x, map.height_at(i, j), z), 0.0)
        })
        .collect();

    if points.is_empty() {
        return RoomSlots(points);
    }
    let centre = points
        .iter()
        .fold(Vec3::ZERO, |sum, (position, _)| sum + *position)
        / points.len() as f32;
    // Walk the walls in order, so the records read around the room.
    points.sort_by(|a, b| {
        let angle = |point: &Vec3| (point.z - centre.z).atan2(point.x - centre.x);
        angle(&a.0)
            .partial_cmp(&angle(&b.0))
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    for (position, heading) in &mut points {
        let inward = centre - *position;
        *heading = (-inward.x).atan2(-inward.z);
    }
    RoomSlots(points)
}

fn ui(commands: &mut Commands, assets: &AssetServer) {
    commands.spawn((
        theme::MenuRoot,
        Node {
            width: percent(100),
            height: percent(100),
            ..default()
        },
        children![
            // The room's way out, where `TrophyExit` sits in the console.
            (
                Node {
                    position_type: PositionType::Absolute,
                    top: px(8),
                    width: percent(100),
                    justify_content: JustifyContent::Center,
                    ..default()
                },
                children![(
                    theme::plate_button(assets, "BACK", theme::TEXT, 15.0),
                    observe(|_: On<Activate>, mut next: ResMut<NextState<Screen>>| {
                        next.set(Screen::MainMenu);
                    }),
                )],
            ),
            // The reticle the room is aimed with.
            (
                Node {
                    position_type: PositionType::Absolute,
                    left: percent(50),
                    top: percent(50),
                    width: px(3),
                    height: px(3),
                    margin: UiRect::all(px(-1)),
                    ..default()
                },
                BackgroundColor(Color::srgba(0.92, 0.88, 0.78, 0.75)),
            ),
        ],
    ));
}

fn missing(commands: &mut Commands) {
    commands.spawn((
        theme::MenuRoot,
        Node {
            width: percent(100),
            height: percent(100),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            flex_direction: FlexDirection::Column,
            row_gap: px(14),
            ..default()
        },
        BackgroundColor(theme::BG),
        children![
            (
                Text::new("TROPHY ROOM"),
                TextFont {
                    font_size: FontSize::Px(30.0),
                    ..default()
                },
                TextColor(theme::ACCENT),
            ),
            (
                Text::new("The lodge needs Carnivores 2's AREAS/TROPHY.MAP and TROPHY.RSC."),
                TextFont {
                    font_size: FontSize::Px(14.0),
                    ..default()
                },
                TextColor(theme::MUTED),
            ),
        ],
    ));
}
