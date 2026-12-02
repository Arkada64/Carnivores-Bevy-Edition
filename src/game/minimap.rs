//! The hunt map: `MAPFRAME.TGA` with a picture of the area under it.
//!
//! `GenerateMapImage` in the console does not blit a painted map. It fills the
//! 256 x 256 window of `HUNTDAT/MENU/MAPFRAME.TGA` — at (11, 23) in the 276 x 290
//! plate — by walking the terrain one sample per four cells and taking that
//! cell's own ground texture, so the picture is the area's colouring rather than
//! art. `DrawHMap` draws the frame centred and rings the hunter's place with a
//! 17-pixel circle; the console's Tab key (`ToggleMapMode`) refuses to open it
//! while the weapon is out, while the binoculars are up, or when the hunter is
//! down, and raising the weapon or the glasses shuts it again.
//!
//! The port builds the same picture from [`AreaMap`], which is what lets it work
//! for an area with no retail art behind it at all: the maps the generator will
//! write only have to carry per-cell textures the way the originals do.

use bevy::asset::RenderAssetUsages;
use bevy::image::{ImageSampler, ImageSamplerDescriptor};
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

use crate::game::animals::Animal;
use crate::game::binocular::Binoculars;
use crate::game::controller::Controller;
use crate::game::player::Player;
use crate::game::terrain::{self, AreaMap, MapKind};
use crate::game::weapon::HOLSTERED;
use crate::game::{HuntSession, HuntWorld, OptionsMenu, Pause};
use crate::states::HuntSelection;

/// `TMap1[y << 2][x << 2]` on Carnivores 2's 1024-cell maps; a 512-cell area
/// takes one sample per two cells so the picture still covers the window.
pub const SIZE: usize = 256;
/// `MAPFRAME.TGA`, and the window `GenerateMapImage` writes into it.
const FRAME: Vec2 = Vec2::new(276.0, 290.0);
const WINDOW: Vec4 = Vec4::new(11.0, 23.0, 256.0, 256.0);
/// `DrawCircle(xx, yy, 17)`.
const MARKER_RADIUS: f32 = 17.0;
/// The console's 480-line space the art was painted for.
const LINES: f32 = 480.0;

/// The area's picture, and the size it was taken from.
#[derive(Resource, Default)]
pub struct MapImage {
    pub image: Option<Handle<Image>>,
    /// Half the area's width in metres, for turning a position into a pixel.
    pub half: f32,
    /// Cells per map pixel.
    pub stride: f32,
}

/// Whether the map is up.
#[derive(Resource, Default)]
pub struct MapScreen {
    pub open: bool,
}

/// Marks the open map, so it can be taken down again.
#[derive(Component)]
pub struct MapView;

/// The ring `DrawHMap` puts on the hunter.
#[derive(Component)]
pub struct MapMarker;

/// The picture window itself, so the radar can hang its dots in it.
#[derive(Component)]
pub struct MapWindow;

/// One animal the radar shows (`RadarMode`).
#[derive(Component)]
pub struct RadarDot;

/// How many dots the map can hold; a hunt's quarry is a herd or two.
const DOTS: usize = 96;

/// `GenerateMapImage`: the area's own textures, one texel per four cells.
pub fn build(map: &AreaMap, images: &mut Assets<Image>) -> Handle<Image> {
    let stride = (map.cells / SIZE).max(1);
    let mut pixels = vec![0u8; SIZE * SIZE * 4];
    for row in 0..SIZE {
        for column in 0..SIZE {
            let i = (column * stride).min(map.cells - 1);
            let j = (row * stride).min(map.cells - 1);
            let mut colour = ground(map, i, j);
            if map.is_water(i, j) {
                // The console reads a separate water texture list here; the port
                // marks the sea by its cells, which is also what an area with no
                // original texture table can rely on.
                colour = blend(colour, [26, 60, 74], 0.55);
            }
            let at = (row * SIZE + column) * 4;
            pixels[at..at + 3].copy_from_slice(&colour);
            pixels[at + 3] = 255;
        }
    }

    let mut image = Image::new(
        Extent3d {
            width: SIZE as u32,
            height: SIZE as u32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        pixels,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    );
    // One texel per map pixel, and one map pixel per eight metres: no filtering.
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor::nearest());
    images.add(image)
}

/// The ground texture under a cell, at the cell's own detail — the console reads
/// the same texel out of the texture's 32 x 32 mip.
fn ground(map: &AreaMap, i: usize, j: usize) -> [u8; 3] {
    let index = map.tex1[j * map.cells + i] as usize;
    let Some(texture) = map.textures.get(index) else {
        return height_colour(map, i, j);
    };
    let texels = terrain::TEXTURE_SIZE;
    if texture.len() < texels * texels * 4 {
        return height_colour(map, i, j);
    }
    let x = ((i & 31) * 4).min(texels - 1);
    let y = ((j & 31) * 4).min(texels - 1);
    let at = (y * texels + x) * 4;
    [texture[at], texture[at + 1], texture[at + 2]]
}

/// What to draw when an area carries no texture table: the height itself, so a
/// generated map is still legible.
fn height_colour(map: &AreaMap, i: usize, j: usize) -> [u8; 3] {
    let height = map.height_at(i, j);
    let t = ((height - 39.5) / 80.0).clamp(0.0, 1.0);
    let green = [86.0, 112.0, 66.0];
    let rock = [128.0, 122.0, 108.0];
    [
        (green[0] + (rock[0] - green[0]) * t) as u8,
        (green[1] + (rock[1] - green[1]) * t) as u8,
        (green[2] + (rock[2] - green[2]) * t) as u8,
    ]
}

fn blend(base: [u8; 3], over: [u8; 3], amount: f32) -> [u8; 3] {
    let mix = |a: u8, b: u8| (a as f32 * (1.0 - amount) + b as f32 * amount) as u8;
    [
        mix(base[0], over[0]),
        mix(base[1], over[1]),
        mix(base[2], over[2]),
    ]
}

/// `ToggleMapMode`, on the console's Tab key with its guards.
pub fn toggle(
    keys: Res<ButtonInput<KeyCode>>,
    controller: Res<Controller>,
    pause: Res<Pause>,
    options: Res<OptionsMenu>,
    session: Res<HuntSession>,
    binoculars: Res<Binoculars>,
    mut screen: ResMut<MapScreen>,
) {
    if (!keys.just_pressed(KeyCode::Tab) && !controller.map) || pause.active || options.open {
        return;
    }
    if busy(&session, &binoculars) {
        return;
    }
    screen.open = !screen.open;
}

/// The console drops `MapMode` the moment the weapon comes up, the glasses go
/// up or the hunter falls, whether or not the key was pressed.
pub fn watch(
    session: Res<HuntSession>,
    binoculars: Res<Binoculars>,
    mut screen: ResMut<MapScreen>,
) {
    if screen.open && busy(&session, &binoculars) {
        screen.open = false;
    }
}

fn busy(session: &HuntSession, binoculars: &Binoculars) -> bool {
    session.health <= 0.0 || binoculars.active || session.weapon_state != HOLSTERED
}

/// Raises and lowers the frame as the map is toggled.
pub fn present(
    mut commands: Commands,
    assets: Res<AssetServer>,
    selection: Res<HuntSelection>,
    map: Res<MapImage>,
    screen: Res<MapScreen>,
    views: Query<Entity, With<MapView>>,
    mut shown: Local<bool>,
) {
    if screen.open == *shown {
        return;
    }
    *shown = screen.open;
    for entity in &views {
        commands.entity(entity).despawn();
    }
    if !screen.open {
        return;
    }
    let Some(image) = map.image.clone() else {
        return;
    };

    let share = |value: f32, of: f32| percent(value / of * 100.0);
    let ring = MARKER_RADIUS * 2.0;
    // The two games colour the map's dots the other way round: Carnivores 2
    // rings the hunter green and marks the dinosaurs green, Ice Age marks the
    // animals red (`RADAR.NFO` in each game's `MENU/TXT`).
    let (hunter, quarry) = if ice_age(&selection) {
        (Color::srgb(0.85, 0.13, 0.10), Color::srgb(0.10, 0.72, 0.16))
    } else {
        (Color::srgb(0.0, 0.58, 0.0), Color::srgb(1.0, 0.16, 0.1))
    };

    commands.spawn((
        HuntWorld,
        MapView,
        Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            height: percent(100),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..default()
        },
        children![(
            Node {
                width: vh(FRAME.x),
                height: vh(FRAME.y),
                ..default()
            },
            ImageNode::new(assets.load("ui/hud/mapframe.png")),
            children![(
                // `GenerateMapImage`'s window, with the picture in it and the
                // hunter's ring on top.
                MapWindow,
                Node {
                    position_type: PositionType::Absolute,
                    left: share(WINDOW.x, FRAME.x),
                    top: share(WINDOW.y, FRAME.y),
                    width: share(WINDOW.z, FRAME.x),
                    height: share(WINDOW.w, FRAME.y),
                    ..default()
                },
                ImageNode::new(image),
                children![(
                    MapMarker,
                    Node {
                        position_type: PositionType::Absolute,
                        width: vh(ring),
                        height: vh(ring),
                        margin: UiRect::all(vh(-MARKER_RADIUS)),
                        border: UiRect::all(vh(1.5)),
                        border_radius: BorderRadius::all(percent(50)),
                        ..default()
                    },
                    // `DrawHMap` rings the hunter and puts a 2 x 2 dot on the
                    // spot itself.
                    BorderColor::all(hunter),
                    children![(
                        Node {
                            position_type: PositionType::Absolute,
                            left: percent(50),
                            top: percent(50),
                            width: vh(3.0),
                            height: vh(3.0),
                            margin: UiRect::all(vh(-1.5)),
                            ..default()
                        },
                        BackgroundColor(quarry),
                    )],
                )],
            )],
        )],
    ));
}

/// Keeps the ring on the hunter while the map is up.
pub fn follow(
    map: Res<MapImage>,
    screen: Res<MapScreen>,
    camera: Query<&Transform, With<Player>>,
    mut markers: Query<&mut Node, With<MapMarker>>,
) {
    if !screen.open {
        return;
    }
    let Ok(transform) = camera.single() else {
        return;
    };
    let position = transform.translation;
    for mut node in &mut markers {
        node.left = percent(marker_pixel(position.x, &map) / WINDOW.z * 100.0);
        node.top = percent(marker_pixel(position.z, &map) / WINDOW.z * 100.0);
    }
}

/// The console's 480-line space, for the art's own pixel sizes.
fn vh(pixels: f32) -> Val {
    Val::Vh(pixels * 100.0 / LINES)
}

/// Whether the area the hunt is on comes from Ice Age.
fn ice_age(selection: &HuntSelection) -> bool {
    matches!(selection.map_area(), Some((MapKind::IceAge, _)))
}

/// `RadarMode`: the hunted animals as dots on the map, and nothing else
/// (`RADAR.NFO`). The pool is spawned into the open map's window, so it comes
/// and goes with the frame.
pub fn radar(
    mut commands: Commands,
    selection: Res<HuntSelection>,
    map: Res<MapImage>,
    screen: Res<MapScreen>,
    animals: Query<(&Transform, &Animal)>,
    windows: Query<Entity, With<MapWindow>>,
    mut dots: Query<(&mut Node, &mut Visibility), With<RadarDot>>,
) {
    if !screen.open {
        return;
    }
    let radar = selection.radar();
    if dots.is_empty() {
        if !radar {
            return;
        }
        let Ok(window) = windows.single() else {
            return;
        };
        let colour = if ice_age(&selection) {
            Color::srgb(0.85, 0.13, 0.10)
        } else {
            Color::srgb(0.10, 0.72, 0.16)
        };
        commands.entity(window).with_children(|parent| {
            for _ in 0..DOTS {
                parent.spawn((
                    RadarDot,
                    Node {
                        position_type: PositionType::Absolute,
                        width: vh(3.0),
                        height: vh(3.0),
                        margin: UiRect::all(vh(-1.5)),
                        ..default()
                    },
                    BackgroundColor(colour),
                    Visibility::Hidden,
                ));
            }
        });
        return;
    }

    let marks: Vec<Vec2> = if radar {
        animals
            .iter()
            .filter(|(_, animal)| animal.dead.is_none() && animal.species == selection.target)
            .map(|(transform, _)| transform.translation.xz())
            .collect()
    } else {
        Vec::new()
    };
    for (slot, (mut node, mut visibility)) in dots.iter_mut().enumerate() {
        match marks.get(slot) {
            Some(position) => {
                node.left = percent(marker_pixel(position.x, &map) / WINDOW.z * 100.0);
                node.top = percent(marker_pixel(position.y, &map) / WINDOW.z * 100.0);
                *visibility = Visibility::Inherited;
            }
            None => *visibility = Visibility::Hidden,
        }
    }
}

/// `CCX >> 2`: the cell index over the cells each map pixel covers.
fn marker_pixel(value: f32, map: &MapImage) -> f32 {
    ((value + map.half) / (terrain::CELL_SIZE * map.stride)).clamp(0.0, SIZE as f32)
}
