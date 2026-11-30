//! The sky and the weather drawn in front of it.
//!
//! The originals paint one sky per island: `RenderSkyPlane` lays a gradient
//! behind the world and a sun model rides on it, and the island's cloud sheet
//! is the only cloud there is. This port draws the sky with a shader instead —
//! a dome around the camera carries the gradient, the sun and moon, stars at
//! night and a raymarched cloud slab — but it is keyed by the same palette, so
//! the look of each original area survives the upgrade.
//!
//! The weather overlay is a quad inside the camera's near plane: the shader
//! lays rain streaks or snowflakes over the frame, which keeps a blizzard
//! cheap and independent of how much world is on screen.

use bevy::light::NotShadowCaster;
use bevy::pbr::{ExtendedMaterial, MaterialExtension};
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, ShaderType};
use bevy::shader::ShaderRef;

use crate::game::climate::{self, Climate};
use crate::game::player::Player;
use crate::game::{HuntSession, HuntWorld};

/// Radius of the sky dome, in metres. Inside the camera's far plane and far
/// past the draw distance, so the world always draws in front of it.
const SKY_RADIUS: f32 = 4_000.0;
/// Altitudes of the cloud slab, in metres: high enough to stand under, low
/// enough for the parallax to read as real weather.
const CLOUD_BASE: f32 = 900.0;
const CLOUD_TOP: f32 = 2_100.0;
/// Distance of the precipitation quad from the eye, in metres.
const WEATHER_DEPTH: f32 = 3.0;

#[derive(ShaderType, Clone, Copy, Debug, Default)]
pub struct SkyParams {
    pub sun: Vec4,
    pub moon: Vec4,
    pub zenith: Vec4,
    pub horizon: Vec4,
    pub sun_colour: Vec4,
    pub cloud_light: Vec4,
    pub cloud_shade: Vec4,
    pub clouds: Vec4,
}

#[derive(Asset, AsBindGroup, Reflect, Debug, Clone, Default)]
pub struct SkyExtension {
    #[uniform(120)]
    #[reflect(ignore)]
    pub params: SkyParams,
}

impl MaterialExtension for SkyExtension {
    fn fragment_shader() -> ShaderRef {
        "shaders/sky.wesl".into()
    }
}

pub type SkyMaterial = ExtendedMaterial<StandardMaterial, SkyExtension>;

/// The live sky material and the drift the clouds have picked up from the wind.
#[derive(Resource)]
pub struct SkySurface {
    pub material: Handle<SkyMaterial>,
    drift: f32,
}

/// Builds the dome around the camera.
pub fn spawn(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<SkyMaterial>>,
    camera: Query<Entity, With<Player>>,
) {
    let Ok(camera) = camera.single() else {
        return;
    };
    let mesh = meshes.add(Sphere::new(SKY_RADIUS).mesh().ico(4).expect("icosphere"));
    let material = materials.add(SkyMaterial {
        base: StandardMaterial {
            base_color: Color::WHITE,
            unlit: true,
            cull_mode: None,
            ..default()
        },
        extension: SkyExtension::default(),
    });
    commands.spawn((
        HuntWorld,
        NotShadowCaster,
        Mesh3d(mesh),
        MeshMaterial3d(material.clone()),
        Transform::IDENTITY,
        Visibility::default(),
        ChildOf(camera),
    ));
    commands.insert_resource(SkySurface {
        material,
        drift: 0.0,
    });
}

/// Hands the shader the sun, the moon and the palette for this moment.
pub fn update(
    time: Res<Time>,
    climate: Res<Climate>,
    session: Res<HuntSession>,
    surface: Option<ResMut<SkySurface>>,
    mut materials: ResMut<Assets<SkyMaterial>>,
) {
    let Some(mut surface) = surface else {
        return;
    };
    let Some(mut material) = materials.get_mut(&surface.material) else {
        return;
    };
    let palette = climate.palette();
    let sun = climate.sun_direction();
    let moon = climate.moon_direction();
    let (coverage, density, elapsed) = climate.clouds();
    let (heading, speed) = climate::wind(&session);

    // Clouds drift with the wind the dials show: its heading and strength both
    // move the noise field. The drift is in metres of world space, so a force
    // of ten covers three hundred metres in half a minute at cloud height.
    let drift = time.delta_secs() * speed * 0.6;
    surface.drift += drift;
    let drift = surface.drift.rem_euclid(1_000.0);

    let linear = |colour: Color| {
        let colour = colour.to_linear();
        Vec3::new(colour.red, colour.green, colour.blue)
    };
    let zenith = linear(palette.zenith);
    let horizon = linear(palette.horizon);
    let sun_colour = linear(palette.sun);
    let cloud_light = linear(palette.cloud_light);
    let cloud_shade = linear(palette.cloud_shade);

    // The sun's disc fades out as it dips below the horizon; the moon takes
    // over once it is up.
    let sun_up = ((sun.y + 0.08) * 6.0).clamp(0.0, 1.0);
    let moon_up = ((moon.normalize().y + 0.08) * 6.0).clamp(0.0, 1.0);

    let params = SkyParams {
        sun: sun.extend(sun_up),
        moon: moon.normalize().extend(moon_up * 0.9),
        zenith: zenith.extend(palette.stars),
        horizon: horizon.extend(coverage),
        sun_colour: sun_colour.extend(density),
        cloud_light: cloud_light.extend(elapsed),
        cloud_shade: cloud_shade.extend(drift),
        clouds: Vec4::new(CLOUD_BASE, CLOUD_TOP, heading, speed),
    };
    material.extension.params = params;
}

#[derive(ShaderType, Clone, Copy, Debug, Default)]
pub struct WeatherParams {
    pub clock: Vec4,
    pub wind: Vec4,
    pub tint: Vec4,
}

#[derive(Asset, AsBindGroup, Reflect, Debug, Clone, Default)]
pub struct WeatherExtension {
    #[uniform(130)]
    #[reflect(ignore)]
    pub params: WeatherParams,
}

impl MaterialExtension for WeatherExtension {
    fn fragment_shader() -> ShaderRef {
        "shaders/weather.wesl".into()
    }
}

pub type WeatherMaterial = ExtendedMaterial<StandardMaterial, WeatherExtension>;

/// The live precipitation material.
#[derive(Resource)]
pub struct WeatherOverlay(pub Handle<WeatherMaterial>);

/// Marks the precipitation quad so its transform can follow the camera.
#[derive(Component)]
pub struct WeatherQuad;

/// Hangs the precipitation quad just inside the near plane, in front of the eye.
pub fn spawn_weather(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<WeatherMaterial>>,
    camera: Query<Entity, With<Player>>,
) {
    let Ok(camera) = camera.single() else {
        return;
    };
    let material = materials.add(WeatherMaterial {
        base: StandardMaterial {
            base_color: Color::WHITE,
            unlit: true,
            alpha_mode: AlphaMode::Blend,
            cull_mode: None,
            // Draw over the world and the weapon: the weather is in the way.
            depth_bias: 4_000.0,
            ..default()
        },
        extension: WeatherExtension::default(),
    });
    commands.spawn((
        HuntWorld,
        WeatherQuad,
        NotShadowCaster,
        Mesh3d(meshes.add(Rectangle::new(1.0, 1.0))),
        MeshMaterial3d(material.clone()),
        Transform::from_xyz(0.0, 0.0, -WEATHER_DEPTH),
        Visibility::Hidden,
        ChildOf(camera),
    ));
    commands.insert_resource(WeatherOverlay(material));
}

/// Sizes the quad to the current lens and feeds it the weather.
pub fn update_weather(
    time: Res<Time>,
    climate: Res<Climate>,
    session: Res<HuntSession>,
    overlay: Option<Res<WeatherOverlay>>,
    mut materials: ResMut<Assets<WeatherMaterial>>,
    camera: Query<(&Projection, &Transform), (With<Player>, Without<WeatherQuad>)>,
    mut quad: Query<(&mut Transform, &mut Visibility), With<WeatherQuad>>,
) {
    let Some(overlay) = overlay else {
        return;
    };
    let Some(mut material) = materials.get_mut(&overlay.0) else {
        return;
    };
    let Ok((projection, camera_transform)) = camera.single() else {
        return;
    };
    let Projection::Perspective(perspective) = projection else {
        return;
    };
    let aspect = perspective.aspect_ratio.max(0.1);
    let height = 2.0 * WEATHER_DEPTH * (perspective.fov * 0.5).tan() * 1.06;
    let rain = climate.rain();
    let snow = climate.snow();
    let active = rain > 0.005 || snow > 0.005;
    for (mut transform, mut visibility) in &mut quad {
        transform.translation = Vec3::new(0.0, 0.0, -WEATHER_DEPTH);
        transform.scale = Vec3::new(height * aspect, height, 1.0);
        transform.rotation = Quat::IDENTITY;
        *visibility = if active {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
    }

    // The slant follows the wind across the view: the heading turned into the
    // camera's own left/right axis.
    let (heading, speed) = climate::wind(&session);
    let to_eye = camera_transform.rotation.inverse();
    let wind = Vec3::new(heading.sin(), 0.0, -heading.cos());
    let across = to_eye * wind;
    let tint = if snow > rain {
        Color::srgb(0.96, 0.97, 1.0)
    } else {
        Color::srgb(0.70, 0.77, 0.86)
    }
    .to_linear();

    material.extension.params = WeatherParams {
        clock: Vec4::new(time.elapsed_secs(), rain, snow, aspect),
        wind: Vec4::new(
            across.x * (speed / 8.0).clamp(0.2, 2.0),
            across.z * (speed / 8.0).clamp(0.2, 2.0),
            0.0,
            0.0,
        ),
        tint: Vec4::new(tint.red, tint.green, tint.blue, 1.0),
    };
}
