//! Rain and snow as particles in the world, moved on the GPU.
//!
//! The precipitation used to be a quad three metres in front of the eye with
//! streaks and flakes painted into it in screen space. That is why it read as a
//! sheet: every drop moved at the same screen speed regardless of how far away
//! it was, nothing had parallax, and the field scrolled up the lens instead of
//! falling through the air.
//!
//! These are real drops. Each one has a position in the world, a velocity and a
//! size, and is wrapped into a box around the hunter so the fall always fills
//! the view without thousands of particles being simulated across the whole
//! island. Rain falls at the speed its own diameter reaches, slants with the
//! wind in proportion to how light it is, and is drawn as a streak aligned with
//! its velocity whose length is the distance it covers.
//!
//! None of that arithmetic needs the CPU. A drop's place at time t is its start
//! plus its velocity times t, wrapped into the box, so the fall is one mesh of
//! quads — one per drop, carrying its seed as an attribute — and one draw call
//! per kind. `shaders/precip.wesl` does the rest, and the only work left here is
//! uploading a handful of numbers a frame: the clock, the eye, the wind, how
//! much of the pool to show. That replaced seventeen thousand entities rewritten
//! every frame.
//!
//! Snow falls at the one to two metres a second a flake does, sways, and is
//! drawn as a soft grain that the wind carries sideways in a blizzard.
//!
//! The drop sizes are not uniform: at an intensity of `R` millimetres an hour,
//! Marshall and Palmer's exponential distribution gives the fall its mix of
//! fine drizzle and fat, fast drops, and Atlas and Ulbrich's curve gives each
//! drop the speed it actually falls at. That is what stops a downpour looking
//! like a uniform curtain of identical dashes.
//!
//! Splashes are the one part still on the CPU, because a ring has to know where
//! the ground is: the height map is here, not in the shader. A few landings a
//! frame are probed near the hunter, and only open water wakes one.

use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::NoFrustumCulling;
use bevy::light::NotShadowCaster;
use bevy::pbr::{Material, StandardMaterial};
use bevy::prelude::*;
use bevy::render::mesh::{Indices, PrimitiveTopology};
use bevy::render::render_resource::{AsBindGroup, Extent3d, TextureDimension, TextureFormat};
use bevy::shader::ShaderRef;

use crate::game::climate::Climate;
use crate::game::player::Player;
use crate::game::terrain::ActiveTerrain;
use crate::game::water::SeaSurface;
use crate::game::world;
use crate::game::HuntWorld;

/// Drops alive in a storm; fewer are shown as the rain eases.
///
/// Eight thousand in the forty-metre box is a fifth of a drop a cubic metre,
/// which is a drizzle however hard it is raining — the storm's picture read as
/// scattered flecks. A downpour is nearer a thousand drops a cubic metre, and
/// this pool at forty thousand is one per cubic metre over the same box.
const RAIN_COUNT: usize = 40_000;
/// Flakes alive in a blizzard.
const SNOW_COUNT: usize = 9_000;
/// Half-width of the box around the hunter that the fall lives in, in metres.
const HALF: f32 = 20.0;
/// Top of the box above the eye, and how far below it the fall reaches.
const HEIGHT: f32 = 16.0;
const FLOOR: f32 = -8.0;
/// Snow keeps to a shorter column than rain. Flakes drawn sixteen metres over
/// the hunter's head read as a sky full of white specks rather than a fall, so
/// a flurry lives eight metres above the eye and four below it.
const SNOW_TOP: f32 = 8.0;
const SNOW_FLOOR: f32 = -4.0;
/// The intensity the drop-size distribution is sampled at, in millimetres an
/// hour: a steady rain, which is the mix of sizes a hunt is set in.
const RAIN_RATE: f32 = 10.0;
/// Splash rings alive at once, and how long each lasts. A ring is a hint that
/// the water is being hit, not a feature: short, small and faint.
const SPLASH_COUNT: usize = 192;
const SPLASH_LIFE: f32 = 0.24;
/// Only drops this close to the eye splash: further out a ring is under a pixel
/// and the rain is a streak anyway.
const SPLASH_RANGE: f32 = 9.0;
/// Landings probed a second on open water, at the height of a downpour. The
/// probe is cheap — a point, a height and a water test — and only one that
/// lands in water becomes a ring.
const SPLASH_RATE: f32 = 220.0;

/// One of the two fall meshes, so its transform can follow the hunter and keep
/// it in view.
#[derive(Component)]
pub struct Fall;

/// A ring of water left where a drop met the ground.
#[derive(Component)]
pub struct Splash {
    /// Seconds since it landed; past [`SPLASH_LIFE`] the slot is free.
    age: f32,
}

/// The materials the fall is drawn with: rain on one, snow on the other.
#[derive(Resource)]
pub struct PrecipArt {
    rain: Handle<FallMaterial>,
    snow: Handle<FallMaterial>,
}

/// The fall's uniforms, one material per kind. Everything that changes from
/// frame to frame is in here: the mesh itself never is.
#[derive(Asset, TypePath, AsBindGroup, Clone)]
pub struct FallMaterial {
    /// x = seconds, y = how many of the pool are shown, z = the gust, w = half
    /// the box's width.
    #[uniform(0)]
    clock: Vec4,
    /// xyz = the eye, w = 1 for snow.
    #[uniform(1)]
    eye: Vec4,
    /// x, z = the wind, in metres a second.
    #[uniform(2)]
    wind: Vec4,
    /// x = the column's top above the eye, y = its bottom below it, z = how
    /// opaque the fall is.
    #[uniform(3)]
    column: Vec4,
    /// The colour the grain is painted.
    #[uniform(4)]
    tint: Vec4,
    /// The streak or flake the quads are painted with.
    #[texture(5)]
    #[sampler(6)]
    grain: Handle<Image>,
}

impl Material for FallMaterial {
    fn vertex_shader() -> ShaderRef {
        "shaders/precip.wesl".into()
    }

    fn fragment_shader() -> ShaderRef {
        "shaders/precip.wesl".into()
    }

    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Blend
    }

    /// Weather casts no shadow and has no depth: the prepass would only compile
    /// this shader again without the attributes it reads.
    fn enable_prepass() -> bool {
        false
    }

    fn enable_shadows() -> bool {
        false
    }
}

/// A small linear congruential generator, so a hunt's fall is random but the
/// same rain every time the same island is loaded.
pub(crate) struct Rng(u64);

impl Rng {
    fn unit(&mut self) -> f32 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 40) as f32 / (1u64 << 24) as f32
    }

    fn range(&mut self, low: f32, high: f32) -> f32 {
        low + (high - low) * self.unit()
    }
}

/// Hangs the fall on the hunt as it opens.
pub fn spawn(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<FallMaterial>>,
    mut standard: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
    camera: Query<&Transform, With<Player>>,
) {
    let Ok(camera) = camera.single() else {
        return;
    };
    let eye = camera.translation;

    // One quad per drop, seeded here so the fall is the same rain every time
    // the island loads. The seeds are the only per-drop data that exists: the
    // shader derives the rest, including where the drop is now.
    let mut rng = Rng(0x5EED_1CE5_0000_0001);
    let rain_seeds: Vec<[f32; 4]> = (0..RAIN_COUNT)
        .map(|index| {
            // One sample per drop from the exponential size distribution: the
            // fall is mostly small drops with a few big ones in it.
            let diameter = drop_diameter(&mut rng, RAIN_RATE).clamp(0.5, 5.8);
            [
                index as f32,
                diameter,
                drop_speed(diameter),
                rng.range(0.85, 1.25),
            ]
        })
        .collect();
    let snow_seeds: Vec<[f32; 4]> = (0..SNOW_COUNT)
        .map(|index| {
            // A multiplier, not metres: a flake is drawn at a roughly constant
            // size on screen. The spread is log-normal, as a real snowfall's
            // is: mostly much of a size, with the odd larger crystal.
            let size = rng.range(-0.32, 0.32).exp();
            [
                index as f32,
                size,
                rng.range(0.5, 1.8),
                rng.range(0.0, std::f32::consts::TAU),
            ]
        })
        .collect();

    let rain = materials.add(FallMaterial {
        clock: Vec4::new(0.0, 0.0, 1.0, HALF),
        eye: Vec4::new(eye.x, eye.y, eye.z, 0.0),
        wind: Vec4::ZERO,
        column: Vec4::new(HEIGHT, -FLOOR, 0.0, 0.0),
        // Dim and cool: a streak as bright as a flake read as snow in a grey
        // sky, which is what the rain looked like.
        tint: Vec4::new(0.62, 0.68, 0.78, 1.0),
        grain: images.add(streak()),
    });
    let snow = materials.add(FallMaterial {
        clock: Vec4::new(0.0, 0.0, 1.0, HALF),
        eye: Vec4::new(eye.x, eye.y, eye.z, 1.0),
        wind: Vec4::ZERO,
        column: Vec4::new(SNOW_TOP, -SNOW_FLOOR, 0.0, 0.0),
        tint: Vec4::new(1.0, 1.0, 1.0, 1.0),
        grain: images.add(flake()),
    });

    // The fall meshes are drawn where the shader puts them, not where their
    // transform is, so they carry no bounds worth culling against.
    for (seeds, material) in [
        (rain_seeds, rain.clone()),
        (snow_seeds, snow.clone()),
    ] {
        commands.spawn((
            HuntWorld,
            NotShadowCaster,
            NoFrustumCulling,
            Fall,
            Mesh3d(meshes.add(fall_mesh(&seeds))),
            MeshMaterial3d(material),
            Transform::from_translation(eye),
        ));
    }

    let ring = standard.add(StandardMaterial {
        base_color: Color::srgba(0.88, 0.94, 1.0, 0.26),
        base_color_texture: Some(images.add(ring())),
        alpha_mode: AlphaMode::Blend,
        unlit: true,
        cull_mode: None,
        ..default()
    });
    let quad = meshes.add(Rectangle::new(1.0, 1.0));
    for _ in 0..SPLASH_COUNT {
        commands.spawn((
            HuntWorld,
            NotShadowCaster,
            Splash { age: SPLASH_LIFE },
            Mesh3d(quad.clone()),
            MeshMaterial3d(ring.clone()),
            Transform::from_rotation(Quat::from_rotation_x(
                -std::f32::consts::FRAC_PI_2,
            )),
            Visibility::Hidden,
        ));
    }
    commands.insert_resource(PrecipArt { rain, snow });
}

/// Uploads the fall's frame — clock, eye, wind, how much of the pool to show —
/// and probes a few landings for the splash rings.
#[allow(clippy::too_many_arguments)]
pub fn update(
    time: Res<Time>,
    climate: Res<Climate>,
    art: Option<Res<PrecipArt>>,
    terrain: Option<Res<ActiveTerrain>>,
    sea: Option<Res<SeaSurface>>,
    mut materials: ResMut<Assets<FallMaterial>>,
    camera: Query<&Transform, (With<Player>, Without<Fall>)>,
    mut fall: Query<&mut Transform, (With<Fall>, Without<Player>, Without<Splash>)>,
    mut splashes: Query<
        (Entity, &mut Splash, &mut Transform, &mut Visibility),
        (Without<Player>, Without<Fall>),
    >,
    mut free: Local<Vec<Entity>>,
    mut landings: Local<f32>,
    mut probe: Local<Option<Rng>>,
) {
    let Some(art) = art else {
        return;
    };
    let Ok(camera) = camera.single() else {
        return;
    };
    let dt = time.delta_secs().min(0.05);
    let eye = camera.translation;
    let clock = time.elapsed_secs();

    let rain = climate.rain();
    let snow = climate.snow();
    let gust = climate.gust().clamp(0.78, 1.28);
    let wind = climate.wind_vector();
    let ground = |x: f32, z: f32| match terrain.as_ref() {
        Some(terrain) => terrain.height(x, z),
        None => world::terrain_height(x, z),
    };
    let wet = |x: f32, z: f32| {
        terrain
            .as_ref()
            .is_some_and(|terrain| terrain.is_water(x, z))
    };

    // A gust carries more of the fall through the view than the lull before
    // it: the pool is fixed, but how much of it is drawn is not.
    let rain_shown = (rain * gust * RAIN_COUNT as f32).round();
    let snow_shown = (snow * gust * SNOW_COUNT as f32).round();

    if let Some(mut material) = materials.get_mut(&art.rain) {
        material.clock = Vec4::new(clock, rain_shown, gust, HALF);
        material.eye = Vec4::new(eye.x, eye.y, eye.z, 0.0);
        material.wind = Vec4::new(wind.x, 0.0, wind.z, 0.0);
        material.column = Vec4::new(HEIGHT, -FLOOR, 0.30 + 0.26 * rain, 0.0);
    }
    if let Some(mut material) = materials.get_mut(&art.snow) {
        material.clock = Vec4::new(clock, snow_shown, gust, HALF);
        material.eye = Vec4::new(eye.x, eye.y, eye.z, 1.0);
        material.wind = Vec4::new(wind.x, 0.0, wind.z, 0.0);
        material.column = Vec4::new(SNOW_TOP, -SNOW_FLOOR, 0.80 + 0.2 * snow, 0.0);
    }
    // The fall is drawn from the shader's uniforms, but its transform still has
    // to sit on the hunter so it stays in front of the camera's sorts.
    for mut transform in &mut fall {
        transform.translation = eye;
    }

    // The splash slots that have finished are the ones to hand out this frame.
    free.clear();
    for (entity, splash, _, _) in &splashes {
        if splash.age >= SPLASH_LIFE && free.len() < SPLASH_COUNT {
            free.push(entity);
        }
    }

    // Where a ring sits: the water's own surface over a lake or the sea, whose
    // floor is what the height map reports there, and the ground everywhere
    // else. A ring on the bed was under the sheet, where nobody could see it.
    let surface = |x: f32, z: f32| match sea.as_ref() {
        Some(sea) if wet(x, z) => sea.height(x, z) + 0.02,
        _ => ground(x, z) + 0.08,
    };
    // by probing landings near the hunter instead of watching a drop arrive.
    // Only open water wakes one: a rim under every leaf read as something
    // rising out of the ground.
    let wanted = SPLASH_RATE * rain * dt + *landings;
    let land = wanted.floor();
    *landings = wanted - land;
    if land as usize > 0 {
        let rng = probe.get_or_insert_with(|| Rng(0x5EED_1CE5_0000_0003));
        for _ in 0..land as usize {
            let angle = rng.range(0.0, std::f32::consts::TAU);
            let radius = SPLASH_RANGE * rng.unit().sqrt();
            let x = eye.x + angle.cos() * radius;
            let z = eye.z + angle.sin() * radius;
            if !wet(x, z) {
                continue;
            }
            let Some(entity) = free.pop() else {
                break;
            };
            if let Ok((_, mut splash, mut transform, mut visible)) = splashes.get_mut(entity) {
                splash.age = 0.0;
                transform.translation = Vec3::new(x, surface(x, z), z);
                // A ring is round, but a random turn stops a shower reading as
                // a grid of identical rings.
                transform.rotation = Quat::from_rotation_y((x * 7.3 + z * 3.1).sin() * 3.0)
                    * Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2);
                transform.scale = Vec3::splat(0.14);
                *visible = Visibility::Inherited;
            }
        }
    }

    // Rings spread and vanish: a splash under the hunter's own feet is what
    // makes the ground feel rained on rather than merely rained near.
    for (_, mut splash, mut transform, mut visible) in &mut splashes {
        if splash.age >= SPLASH_LIFE {
            continue;
        }
        splash.age += dt;
        if splash.age >= SPLASH_LIFE {
            *visible = Visibility::Hidden;
            continue;
        }
        let t = splash.age / SPLASH_LIFE;
        transform.scale = Vec3::splat(0.14 + 0.42 * t);
    }
}

/// One mesh holding every drop's quad, each carrying its seed. The shader moves
/// the quads into the world, so their positions here are just the corners of a
/// flat one-metre quad.
fn fall_mesh(seeds: &[[f32; 4]]) -> Mesh {
    let mut positions = Vec::with_capacity(seeds.len() * 4);
    let mut normals = Vec::with_capacity(seeds.len() * 4);
    let mut uvs = Vec::with_capacity(seeds.len() * 4);
    // The seed rides in the vertex colour: the forward pipeline offers a mesh a
    // fixed set of attributes, and colour is the one with four floats to spare.
    let mut colours = Vec::with_capacity(seeds.len() * 4);
    let mut indices = Vec::with_capacity(seeds.len() * 6);
    for (index, seed) in seeds.iter().enumerate() {
        let first = (index * 4) as u32;
        for (x, y) in [(-0.5, -0.5), (0.5, -0.5), (0.5, 0.5), (-0.5, 0.5)] {
            positions.push([x, y, 0.0]);
            normals.push([0.0, 0.0, 1.0]);
            uvs.push([x + 0.5, y + 0.5]);
            colours.push(*seed);
        }
        // Counter-clockwise seen from the quad's own +z, which is the side the
        // billboard turns to the eye.
        indices.extend_from_slice(&[first, first + 1, first + 2, first, first + 2, first + 3]);
    }
    let mut mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    );
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uvs);
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colours);
    mesh.insert_indices(Indices::U32(indices));
    mesh
}

/// One drop's diameter in millimetres, from Marshall and Palmer's exponential
/// distribution at an intensity of `rate` millimetres an hour: their size
/// constant is `4.1 R^-0.21` per millimetre, so a heavier rain has bigger drops.
fn drop_diameter(rng: &mut Rng, rate: f32) -> f32 {
    let lambda = 4.1 * rate.powf(-0.21);
    -(rng.unit().max(1e-4).ln()) / lambda
}

/// Atlas and Ulbrich's fall speed for a drop of this diameter, in metres a
/// second: `9.65 - 10.3 exp(-0.6 D)`. Five millimetres reaches 9.1 m/s, a
/// millimetre 4.0, half a millimetre 2.0.
fn drop_speed(diameter: f32) -> f32 {
    (9.65 - 10.3 * (-0.6 * diameter).exp()).clamp(0.8, 9.5)
}

/// A soft vertical line, transparent at the ends and the edges: one raindrop's
/// streak.
fn streak() -> Image {
    const WIDTH: u32 = 16;
    const HEIGHT: u32 = 64;
    let mut data = Vec::with_capacity((WIDTH * HEIGHT * 4) as usize);
    for y in 0..HEIGHT {
        let along = y as f32 / (HEIGHT - 1) as f32;
        // Brightest a third of the way down, fading out at both ends.
        let ends = smoothstep(0.0, 0.28, along) * smoothstep(1.0, 0.72, along);
        for x in 0..WIDTH {
            let across = (x as f32 + 0.5) / WIDTH as f32 - 0.5;
            let edge = 1.0 - (across.abs() * 2.0).clamp(0.0, 1.0);
            let alpha = (edge * edge * ends * 255.0) as u8;
            data.extend_from_slice(&[255, 255, 255, alpha]);
        }
    }
    image(WIDTH, HEIGHT, data)
}

/// A flake: a soft round grain with a bright heart. A six-armed crystal is
/// what a flake looks like in a photograph, but at the few pixels one covers
/// on screen the arms are noise — what reads as snow is a bright speck with a
/// halo, denser in the middle and gone by the edge.
fn flake() -> Image {
    const SIZE: u32 = 32;
    let mut data = Vec::with_capacity((SIZE * SIZE * 4) as usize);
    for y in 0..SIZE {
        for x in 0..SIZE {
            let p = Vec2::new(
                (x as f32 + 0.5) / SIZE as f32 - 0.5,
                (y as f32 + 0.5) / SIZE as f32 - 0.5,
            ) * 2.0;
            let radius = p.length();
            let halo = smoothstep(1.0, 0.15, radius).powf(1.6);
            let heart = smoothstep(0.45, 0.0, radius) * 0.5;
            let alpha = ((halo + heart).min(1.0) * 255.0) as u8;
            data.extend_from_slice(&[255, 255, 255, alpha]);
        }
    }
    image(SIZE, SIZE, data)
}

/// A ring of water: bright at a radius of about a third, gone by the edge and
/// hollow in the middle, which is what a drop's crown looks like from above.
fn ring() -> Image {
    const SIZE: u32 = 64;
    let mut data = Vec::with_capacity((SIZE * SIZE * 4) as usize);
    for y in 0..SIZE {
        for x in 0..SIZE {
            let p = Vec2::new(
                (x as f32 + 0.5) / SIZE as f32 - 0.5,
                (y as f32 + 0.5) / SIZE as f32 - 0.5,
            ) * 2.0;
            let radius = p.length();
            // A soft band, fading both ways from a bright rim. The rim is
            // thick on purpose: a splash is seen at ten degrees off the ground
            // and a hairline would be a single pixel of aliasing.
            let band = (1.0 - ((radius - 0.60) / 0.34).abs()).clamp(0.0, 1.0);
            let outer = smoothstep(1.0, 0.86, radius);
            let alpha = (band.powf(1.2) * outer * 255.0) as u8;
            data.extend_from_slice(&[255, 255, 255, alpha]);
        }
    }
    image(SIZE, SIZE, data)
}

fn image(width: u32, height: u32, data: Vec<u8>) -> Image {
    Image::new(
        Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    )
}

fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
