use bevy::asset::RenderAssetUsages;
use bevy::core_pipeline::Skybox;
use bevy::image::{
    ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor,
};
use bevy::light::NotShadowCaster;
use bevy::mesh::PrimitiveTopology;
use bevy::prelude::*;
use bevy::render::render_resource::{
    Extent3d, TextureDimension, TextureFormat, TextureViewDescriptor, TextureViewDimension,
};

use bevy::audio::AudioSource;

use crate::game::ambience;
use crate::game::animals;
use crate::game::atmosphere::{self, Atmosphere};
use crate::game::climate::Climate;
use crate::game::minimap;
use crate::game::player::Player;
use crate::game::rsc::{self, Scenery};
use crate::game::terrain::{self, ActiveTerrain, AreaMap, CELL_SIZE, MapKind};
use crate::game::terrain_material::{TerrainExtension, TerrainMaterial, TerrainParams};
use crate::game::water::{self, WaterMaterial};
use crate::game::{HuntSession, HuntWorld, OptionsMenu, Pause};
use crate::states::HuntSelection;
use crate::ui::theme;

/// Half-extent of the procedural fallback island, in metres.
pub const WORLD_HALF: f32 = 120.0;

const SEGMENTS: usize = 96;
/// How far from the spawn point original scenery is merged in.
const SCENERY_RADIUS: f32 = 1200.0;

/// Placeholder island shape, used when the selected area has no importer yet.
pub fn terrain_height(x: f32, z: f32) -> f32 {
    let broad = (x * 0.021).sin() * (z * 0.017).cos() * 4.5;
    let ridge = ((x * 0.062).sin() + (z * 0.051).cos()) * 1.5;
    let detail = (x * 0.19).sin() * (z * 0.15).sin() * 0.35;
    broad + ridge + detail
}

pub fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
    mut terrain_materials: ResMut<Assets<TerrainMaterial>>,
    mut water_materials: ResMut<Assets<WaterMaterial>>,
    mut audio: ResMut<Assets<AudioSource>>,
    selection: Res<HuntSelection>,
    mut session: ResMut<HuntSession>,
    mut pause: ResMut<Pause>,
    mut options: ResMut<OptionsMenu>,
    mut calls: ResMut<crate::game::calls::Calls>,

    mut climate: ResMut<Climate>,
    mut clear: ResMut<ClearColor>,
    mut camera: Query<(Entity, &mut Transform), With<Player>>,
) {
    *calls = crate::game::calls::Calls::default();
    session.health = crate::game::MAX_HEALTH;
    // Equipment and the hunt's own rules, as the console applies them: a double
    // load doubles every weapon's clip, and Observer Mode issues no weapon at
    // all (`OBSERVE.NFO`).
    let mut ammo = selection.weapon().ammo.unwrap_or(6);
    if selection.equipped(crate::content::DOUBLE_AMMO) {
        ammo *= 2;
    }
    session.ammo = if selection.observer { 0 } else { ammo };
    session.score_factor = selection.score_factor();
    session.observer = selection.observer;
    session.tranq = selection.tranq;
    session.cooldown = 0.0;
    session.shots = 0;
    session.weapon_state = crate::game::weapon::HOLSTERED;
    session.weapon_time = 0.0;
    session.wind_angle = (selection.area as f32 * 47.0 + 137.0).to_radians();
    // `Wind.speed = 10` when a map loads in the originals.
    session.wind_speed = 10.0;
    pause.active = false;
    options.open = false;
    clear.0 = Color::srgb(0.52, 0.63, 0.70);

    let map = selection.map_area().and_then(|(kind, number)| {
        match terrain::load(kind, number) {
            Ok(map) => Some(map),
            Err(error) => {
                warn!("could not load {} area {number}: {error}", kind.label());
                None
            }
        }
    });

    let herd = match map {
        Some(map) => setup_map(
            &mut commands,
            &mut meshes,
            &mut materials,
            &mut images,
            &mut terrain_materials,
            &mut water_materials,
            &mut audio,
            &map,
            &selection,
            &mut climate,
            &mut camera,
        ),
        None => setup_island(
            &mut commands,
            &mut meshes,
            &mut materials,
            &mut images,
            &selection,
            &mut climate,
            &mut camera,
        ),
    };
    session.herd = herd;
    session.score = 0;
    session.kills = 0;
    session.hit_flash = 0.0;
    // The console's Dawn / Day / Night switch (`OptDayNight`), applied to the
    // clock the sky and the light run on.
    climate.hour = selection.time().hour;

    spawn_lights(&mut commands);
}

pub fn teardown(
    mut commands: Commands,
    world: Query<Entity, With<HuntWorld>>,
    mut pause: ResMut<Pause>,
    mut options: ResMut<OptionsMenu>,
    mut clear: ResMut<ClearColor>,
    mut ships: ResMut<crate::game::ship::ShipQueue>,
    mut card: ResMut<crate::game::trophy::TrophyCard>,
    mut camera: Query<(Entity, &mut Transform), With<Player>>,
) {
    for entity in &world {
        commands.entity(entity).despawn();
    }
    // Calls and cards belong to the hunt that raised them.
    *ships = crate::game::ship::ShipQueue::default();
    *card = crate::game::trophy::TrophyCard::default();
    commands.remove_resource::<ActiveTerrain>();
    // The herds outlive the hunt: the menu's own animal (and the behaviour and
    // animation systems that drive it) need the resource the frame the menu
    // comes back up, so it is emptied here instead of removed. Removing it
    // panicked the menu two frames later with "Resource does not exist".
    commands.insert_resource(animals::Herds::default());
    pause.active = false;
    options.open = false;
    clear.0 = theme::BG;

    if let Ok((entity, mut transform)) = camera.single_mut() {
        *transform = Transform::from_xyz(0.0, 16.0, 28.0).looking_at(Vec3::ZERO, Vec3::Y);
        commands
            .entity(entity)
            .remove::<Skybox>()
            .remove::<bevy::pbr::DistanceFog>();
    }
}

fn setup_map(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    images: &mut Assets<Image>,
    terrain_materials: &mut Assets<TerrainMaterial>,
    water_materials: &mut Assets<WaterMaterial>,
    audio: &mut Assets<AudioSource>,
    map: &AreaMap,
    selection: &HuntSelection,
    climate: &mut Climate,
    camera: &mut Query<(Entity, &mut Transform), With<Player>>,
) -> u32 {
    let (spawn, forward) = terrain::find_spawn(map);
    let scenery = match rsc::load(map.kind, map.number) {
        Ok(scenery) => scenery,
        Err(error) => {
            warn!("could not load scenery for {}: {error}", map.source.display());
            Scenery::empty()
        }
    };
    let atmosphere = Atmosphere::from_sky(&scenery.sky);
    // Each island keeps the sky its own cloud sheet gave it.
    *climate = Climate::new(atmosphere.colour);

    spawn_area(commands, meshes, materials, images, terrain_materials, map, &atmosphere);
    water::spawn(
        commands,
        meshes,
        water_materials,
        images,
        map,
        (atmosphere.colour, atmosphere.start, atmosphere.end),
    );
    ambience::spawn(commands, audio, map, scenery.ambience.as_ref());
    let eye = spawn + Vec3::Y * 1.7;
    // The procedural dome in `sky` draws the sky now: it has the sheet's
    // palette baked in, but the original cubemap's flat clouds are replaced by
    // the raymarched layer.
    aim_camera(commands, images, camera, eye, eye + forward, &[], &atmosphere);

    spawn_scenery(
        commands,
        meshes,
        materials,
        images,
        map,
        &scenery,
        spawn,
        SCENERY_RADIUS,
        &[],
    );

    // `GenerateMapImage`: the area's picture, taken now so the map opens at once.
    commands.insert_resource(minimap::MapImage {
        image: Some(minimap::build(map, images)),
        half: map.half(),
        stride: (map.cells / minimap::SIZE).max(1) as f32,
    });
    commands.insert_resource(minimap::MapScreen::default());

    let height = |x: f32, z: f32| map.height(x, z);
    let water = |x: f32, z: f32| {
        let cell = |value: f32| {
            (((value + map.half()) / CELL_SIZE).floor().max(0.0) as usize).min(map.cells - 1)
        };
        map.is_water(cell(x), cell(z))
    };
    let herd = animals::spawn_animals(
        commands,
        meshes,
        materials,
        images,
        map.kind,
        spawn,
        map.half() - 6.0,
        selection.target,
        &height,
        &water,
    );

    info!(
        "spawn at ({:.1}, {:.1}, {:.1}) on {} terrain, limit ±{:.0} m",
        spawn.x,
        spawn.y,
        spawn.z,
        map.kind.label(),
        map.half()
    );
    commands.insert_resource(map.terrain());
    herd
}

/// Builds and spawns one area's terrain surface with its ground textures, baked
/// cloud shading and the shader that reads the per-cell texture indices.
pub fn spawn_area(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    images: &mut Assets<Image>,
    terrain_materials: &mut Assets<TerrainMaterial>,
    map: &AreaMap,
    atmosphere: &Atmosphere,
) {
    let fog = atmosphere.colour.to_linear();
    let fog_colour = Vec4::new(fog.red, fog.green, fog.blue, 1.0);
    let chunks = terrain::build_terrain_chunks(map, terrain::TERRAIN_CHUNK);
    match terrain::build_texture_array(map) {
        Some(ground) => {
            let (indices, flags) = terrain::build_index_maps(map);
            let cell_colours = terrain::build_cell_colours(map);
            let material = terrain_materials.add(TerrainMaterial {
                base: StandardMaterial {
                    base_color: Color::WHITE,
                    perceptual_roughness: 1.0,
                    ..default()
                },
                extension: TerrainExtension {
                    ground: Some(images.add(ground)),
                    indices: Some(images.add(indices)),
                    flags: Some(images.add(flags)),
                    params: TerrainParams {
                        half: map.half(),
                        blend_width: CELL_SIZE,
                        cells: map.cells as f32,
                        c1: u32::from(map.kind == MapKind::Carnivores),
                        fog_top: atmosphere::MIST_TOP,
                        fog_strength: atmosphere::MIST_STRENGTH,
                    },
                    cell_colours: Some(images.add(cell_colours)),
                    fog_colour,
                },
            });
            for mesh in chunks {
                commands.spawn((
                    HuntWorld,
                    Mesh3d(meshes.add(mesh)),
                    MeshMaterial3d(material.clone()),
                    // The light map already encodes the original terrain shading.
                    NotShadowCaster,
                ));
            }
        }
        None => {
            let material = materials.add(StandardMaterial {
                base_color: Color::srgb(0.28, 0.34, 0.18),
                perceptual_roughness: 1.0,
                ..default()
            });
            for mesh in chunks {
                commands.spawn((
                    HuntWorld,
                    Mesh3d(meshes.add(mesh)),
                    MeshMaterial3d(material.clone()),
                    NotShadowCaster,
                ));
            }
        }
    }
}

/// Places the camera and gives it the area's cloud cubemap, if it has one.
pub fn aim_camera(
    commands: &mut Commands,
    images: &mut Assets<Image>,
    camera: &mut Query<(Entity, &mut Transform), With<Player>>,
    position: Vec3,
    look_at: Vec3,
    sky: &[u8],
    atmosphere: &Atmosphere,
) {
    let Ok((entity, mut transform)) = camera.single_mut() else {
        return;
    };
    transform.translation = position;
    transform.look_at(look_at, Vec3::Y);
    atmosphere.apply(commands, entity);
    if !sky.is_empty() {
        commands.entity(entity).insert(Skybox {
            image: Some(images.add(cubemap_image(sky))),
            brightness: 900.0,
            ..default()
        });
    }
}

/// Merges the area's original scenery models into instanced meshes around
/// `center` and spawns one entity per placement. Props inside any of `clear`
/// are dropped, which the menu uses to keep ferns out of the camera and out of
/// the animal standing beside it.
pub fn spawn_scenery(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    images: &mut Assets<Image>,
    map: &AreaMap,
    scenery: &Scenery,
    center: Vec3,
    radius: f32,
    clear: &[(Vec3, f32)],
) {
    let placement = rsc::build_props(map, scenery, center, radius);
    let mut model_assets: Vec<Option<(Handle<Mesh>, Handle<StandardMaterial>)>> =
        vec![None; scenery.models.len()];
    for prop in placement.meshes {
        let Some(model) = scenery.models.get(prop.model) else {
            continue;
        };
        let material = materials.add(StandardMaterial {
            base_color_texture: Some(images.add(textured_image(
                &model.texture,
                model.texture_width,
                model.texture_height,
                false,
            ))),
            alpha_mode: if prop.cutout {
                AlphaMode::Mask(0.5)
            } else {
                AlphaMode::Opaque
            },
            cull_mode: None,
            // Foliage faces point in every direction; the original textures
            // already carry their own shading, so keep the props unlit.
            unlit: true,
            perceptual_roughness: 0.9,
            ..default()
        });
        model_assets[prop.model] = Some((meshes.add(prop.mesh), material));
    }
    for instance in placement.instances {
        let Some(Some((mesh, material))) = model_assets.get(instance.model) else {
            continue;
        };
        let spot = instance.transform.translation;
        if clear
            .iter()
            .any(|&(centre, distance)| spot.distance(centre) < distance)
        {
            continue;
        }
        // Nothing is filtered by the water any more: the object map is what the
        // authors placed, and objects over water are meant to be there — the
        // deck of a bridge is a run of plank cells across a river, and C2's
        // piers and wrecks stand in the sea.
        let mut entity = commands.spawn((
            HuntWorld,
            Mesh3d(mesh.clone()),
            MeshMaterial3d(material.clone()),
            instance.transform,
            Visibility::default(),
        ));
        if !instance.cast_shadow {
            entity.insert(NotShadowCaster);
        }
    }
}

/// Builds a texture with a full mip chain. Without it, 128 px textures tiled
/// once per 4 m cell shimmer badly at even short distances.
fn textured_image(pixels: &[u8], width: u32, height: u32, repeat: bool) -> Image {
    let mut levels: Vec<Vec<u8>> = vec![pixels.to_vec()];
    let mut level_width = width as usize;
    let mut level_height = height as usize;

    while level_width > 1 || level_height > 1 {
        let next_width = (level_width / 2).max(1);
        let next_height = (level_height / 2).max(1);
        let previous = levels.last().expect("mip level exists");
        let mut next = Vec::with_capacity(next_width * next_height * 4);

        for y in 0..next_height {
            for x in 0..next_width {
                let mut sum = [0u32; 4];
                for dy in 0..2 {
                    for dx in 0..2 {
                        let sx = (x * 2 + dx).min(level_width - 1);
                        let sy = (y * 2 + dy).min(level_height - 1);
                        let offset = (sy * level_width + sx) * 4;
                        for channel in 0..4 {
                            sum[channel] += previous[offset + channel] as u32;
                        }
                    }
                }
                for channel in sum {
                    next.push((channel / 4) as u8);
                }
            }
        }

        levels.push(next);
        level_width = next_width;
        level_height = next_height;
    }

    let mip_level_count = levels.len() as u32;
    let mut data = Vec::new();
    for level in &levels {
        data.extend_from_slice(level);
    }

    let mut image = Image::new_uninit(
        Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    );
    image.texture_descriptor.mip_level_count = mip_level_count;
    let address = if repeat {
        ImageAddressMode::Repeat
    } else {
        ImageAddressMode::ClampToEdge
    };
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: address,
        address_mode_v: address,
        mipmap_filter: ImageFilterMode::Linear,
        ..default()
    });
    image.data = Some(data);
    image
}

/// Projects the original 256×256 cloud sheet onto a cubemap so the skybox
/// renderer draws it without the pole pinching of a UV sphere.
fn cubemap_image(pixels: &[u8]) -> Image {
    const SIZE: usize = 256;
    let mut data = Vec::with_capacity(6 * SIZE * SIZE * 4);
    for face in 0..6 {
        for y in 0..SIZE {
            for x in 0..SIZE {
                let s = 2.0 * (x as f32 + 0.5) / SIZE as f32 - 1.0;
                let t = 2.0 * (y as f32 + 0.5) / SIZE as f32 - 1.0;
                let direction = match face {
                    0 => Vec3::new(1.0, -t, -s),
                    1 => Vec3::new(-1.0, -t, s),
                    2 => Vec3::new(s, 1.0, t),
                    3 => Vec3::new(s, -1.0, -t),
                    4 => Vec3::new(s, -t, 1.0),
                    _ => Vec3::new(-s, -t, -1.0),
                }
                .normalize();
                let u = (0.5 + direction.x.atan2(direction.z) / std::f32::consts::TAU)
                    .rem_euclid(1.0);
                let v = direction.y.clamp(-1.0, 1.0).acos() / std::f32::consts::PI;
                let sx = ((u * SIZE as f32) as usize).min(SIZE - 1);
                let sy = ((v * SIZE as f32) as usize).min(SIZE - 1);
                let offset = (sy * SIZE + sx) * 3;
                data.extend_from_slice(&[
                    pixels[offset],
                    pixels[offset + 1],
                    pixels[offset + 2],
                    255,
                ]);
            }
        }
    }

    let mut image = Image::new(
        Extent3d {
            width: SIZE as u32,
            height: SIZE as u32,
            depth_or_array_layers: 6,
        },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    );
    image.texture_view_descriptor = Some(TextureViewDescriptor {
        dimension: Some(TextureViewDimension::Cube),
        ..default()
    });
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        mipmap_filter: ImageFilterMode::Linear,
        ..default()
    });
    image
}

fn setup_island(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    images: &mut Assets<Image>,
    selection: &HuntSelection,
    climate: &mut Climate,
    camera: &mut Query<(Entity, &mut Transform), With<Player>>,
) -> u32 {
    *climate = Climate::new(Atmosphere::default().colour);
    let terrain = meshes.add(build_island());
    let terrain_material = materials.add(StandardMaterial {
        base_color: Color::srgb(0.24, 0.31, 0.17),
        perceptual_roughness: 1.0,
        ..default()
    });
    commands.spawn((
        HuntWorld,
        Mesh3d(terrain),
        MeshMaterial3d(terrain_material),
    ));

    if let Ok((_, mut transform)) = camera.single_mut() {
        transform.translation = Vec3::new(0.0, terrain_height(0.0, 0.0) + 1.7, 0.0);
        transform.rotation = Quat::IDENTITY;
    }

    let height = |x: f32, z: f32| terrain_height(x, z);
    spawn_forest(
        commands,
        meshes,
        materials,
        Vec3::ZERO,
        WORLD_HALF - 12.0,
        &height,
    );
    spawn_rocks(
        commands,
        meshes,
        materials,
        Vec3::ZERO,
        WORLD_HALF - 6.0,
        &height,
    );
    let water = |x: f32, z: f32| terrain_height(x, z) < 0.85;
    animals::spawn_animals(
        commands,
        meshes,
        materials,
        images,
        MapKind::Carnivores,
        Vec3::ZERO,
        WORLD_HALF - 8.0,
        selection.target,
        &height,
        &water,
    )
}

/// The key light: it follows the sun, or the moon once the sun is down.
#[derive(Component)]
pub struct Sun;

/// The cool fill light that keeps the shaded side of the island readable.
#[derive(Component)]
pub struct SkyFill;

pub fn spawn_lights(commands: &mut Commands) {
    commands.spawn((
        HuntWorld,
        Sun,
        DirectionalLight {
            illuminance: 2_600.0,
            shadow_maps_enabled: true,
            ..default()
        },
        Transform::from_rotation(Quat::from_euler(EulerRot::XYZ, -0.85, 0.6, 0.0)),
    ));
    commands.spawn((
        HuntWorld,
        SkyFill,
        DirectionalLight {
            illuminance: 450.0,
            shadow_maps_enabled: false,
            ..default()
        },
        Transform::from_rotation(Quat::from_euler(EulerRot::XYZ, -0.4, -2.2, 0.0)),
    ));
}

fn vertex(x: f32, z: f32) -> ([f32; 3], [f32; 3]) {
    let y = terrain_height(x, z);
    let e = 0.4;
    let dx = (terrain_height(x + e, z) - terrain_height(x - e, z)) / (2.0 * e);
    let dz = (terrain_height(x, z + e) - terrain_height(x, z - e)) / (2.0 * e);
    let normal = Vec3::new(-dx, 1.0, -dz).normalize();
    ([x, y, z], [normal.x, normal.y, normal.z])
}

fn build_island() -> Mesh {
    let step = (WORLD_HALF * 2.0) / SEGMENTS as f32;
    let mut positions: Vec<[f32; 3]> = Vec::with_capacity(SEGMENTS * SEGMENTS * 6);
    let mut normals: Vec<[f32; 3]> = Vec::with_capacity(SEGMENTS * SEGMENTS * 6);

    for zi in 0..SEGMENTS {
        for xi in 0..SEGMENTS {
            let x0 = -WORLD_HALF + xi as f32 * step;
            let z0 = -WORLD_HALF + zi as f32 * step;
            let x1 = x0 + step;
            let z1 = z0 + step;

            let (p00, n00) = vertex(x0, z0);
            let (p10, n10) = vertex(x1, z0);
            let (p01, n01) = vertex(x0, z1);
            let (p11, n11) = vertex(x1, z1);

            for (position, normal) in [
                (p00, n00),
                (p01, n01),
                (p10, n10),
                (p10, n10),
                (p01, n01),
                (p11, n11),
            ] {
                positions.push(position);
                normals.push(normal);
            }
        }
    }

    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
    mesh
}

fn spawn_forest(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    center: Vec3,
    radius: f32,
    height: &dyn Fn(f32, f32) -> f32,
) {
    let trunk = meshes.add(Cylinder::new(0.16, 1.8));
    let canopy = meshes.add(Cone {
        radius: 1.15,
        height: 3.6,
    });
    let trunk_material = materials.add(Color::srgb(0.22, 0.16, 0.10));
    let canopy_material = materials.add(Color::srgb(0.13, 0.24, 0.11));

    let mut rng = Rng::new(0x00C0_FFEE);
    let count = (((radius / 120.0).powi(2)) * 260.0).clamp(120.0, 900.0) as usize;

    for _ in 0..count {
        let x = center.x + (rng.next_f32() * 2.0 - 1.0) * radius;
        let z = center.z + (rng.next_f32() * 2.0 - 1.0) * radius;
        if (x - center.x).powi(2) + (z - center.z).powi(2) < 196.0 {
            continue;
        }
        if !ground_is_buildable(x, z, height) {
            continue;
        }

        let y = height(x, z);
        let scale = 0.7 + rng.next_f32() * 0.9;
        commands.spawn((
            HuntWorld,
            Mesh3d(trunk.clone()),
            MeshMaterial3d(trunk_material.clone()),
            Transform::from_xyz(x, y + 0.9 * scale, z).with_scale(Vec3::splat(scale)),
        ));
        commands.spawn((
            HuntWorld,
            Mesh3d(canopy.clone()),
            MeshMaterial3d(canopy_material.clone()),
            Transform::from_xyz(x, y + 2.9 * scale, z).with_scale(Vec3::splat(scale)),
        ));
    }
}

fn spawn_rocks(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    center: Vec3,
    radius: f32,
    height: &dyn Fn(f32, f32) -> f32,
) {
    let rock = meshes.add(Sphere::new(0.55));
    let rock_material = materials.add(Color::srgb(0.33, 0.32, 0.28));

    let mut rng = Rng::new(0x00C0_FFEE ^ 0x5EED);
    let count = (((radius / 120.0).powi(2)) * 70.0).clamp(40.0, 300.0) as usize;

    for _ in 0..count {
        let x = center.x + (rng.next_f32() * 2.0 - 1.0) * radius;
        let z = center.z + (rng.next_f32() * 2.0 - 1.0) * radius;
        if (x - center.x).powi(2) + (z - center.z).powi(2) < 100.0 {
            continue;
        }
        if height(x, z) < 0.8 {
            continue;
        }

        let y = height(x, z);
        let scale = 0.4 + rng.next_f32() * 1.2;
        commands.spawn((
            HuntWorld,
            Mesh3d(rock.clone()),
            MeshMaterial3d(rock_material.clone()),
            Transform::from_xyz(x, y + 0.25 * scale, z)
                .with_scale(Vec3::new(scale, scale * 0.55, scale)),
        ));
    }
}

fn ground_is_buildable(x: f32, z: f32, height: &dyn Fn(f32, f32) -> f32) -> bool {
    let y = height(x, z);
    if y < 1.0 {
        return false;
    }
    let slope = (height(x + 3.0, z) - height(x - 3.0, z)).abs()
        + (height(x, z + 3.0) - height(x, z - 3.0)).abs();
    slope < 7.0
}

struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Self {
        Self(seed)
    }

    fn next_f32(&mut self) -> f32 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        ((self.0 >> 40) as f32) / 16_777_216.0
    }
}
