//! The sky and the weather drawn in front of it.
//!
//! The port draws its own sky; none of it comes from the games' cloud sheets.
//! The climate works the colours out from the sun's elevation and the weather's
//! grey, and this module hands them to a shader on a dome around the camera: a
//! gradient with a horizon band, sun and moon discs of real angular size, stars,
//! and two sheets of cloud at fixed altitudes. The dome is hung on every 3D view
//! — a hunt, the menu backdrop, the lodge — so the port has one sky everywhere.
//!
//! The falling weather is not drawn here: `precip.rs` keeps real drops and
//! flakes in the world around the hunter, so they have parallax and fall the
//! way the wind takes them instead of being painted onto the lens.

use bevy::light::NotShadowCaster;
use bevy::pbr::{ExtendedMaterial, MaterialExtension};
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, ShaderType};
use bevy::shader::ShaderRef;

use crate::game::climate::Climate;
use crate::game::player::Player;
use crate::game::HuntWorld;

/// Radius of the sky dome, in metres. Inside the camera's far plane and far
/// past the draw distance, so the world always draws in front of it.
const SKY_RADIUS: f32 = 4_000.0;
/// Altitudes of the two cloud sheets, in metres: a low deck the parallax reads
/// in, and a high thin one for depth.
const CLOUD_LOW: f32 = 1_250.0;
const CLOUD_HIGH: f32 = 2_700.0;

/// How much faster the dome's cloud sheets ride than the wind at the hunter's
/// feet. A deck is drawn in its own metres, and a sheet crossing its own width
/// once a minute at the surface wind reads as a painted sky; this is the factor
/// that makes the deck visibly move.
const CLOUD_DRIFT: f32 = 5.0;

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
    /// x = horizon-band glow, y = 0 clear to 1 storm, z and w spare.
    pub air: Vec4,
    /// rgb = the sunset colour, w = how far the horizon is pulled towards it.
    pub dusk: Vec4,
    /// rgb = the colour fog and snow fade the world into, w = how much of the
    /// sky that veil swallows.
    pub haze: Vec4,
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

/// The live sky material.
#[derive(Resource)]
pub struct SkySurface {
    pub material: Handle<SkyMaterial>,
}

/// Builds the dome around the camera on entering a hunt.
pub fn spawn(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<SkyMaterial>>,
    camera: Query<Entity, With<Player>>,
) {
    let Ok(camera) = camera.single() else {
        return;
    };
    attach(&mut commands, &mut meshes, &mut materials, camera);
}

/// Hangs the dome on any camera: a hunt's, the menu backdrop's or the lodge's,
/// so every 3D view in the port looks at the same sky.
pub fn attach(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<SkyMaterial>,
    camera: Entity,
) {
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
    commands.insert_resource(SkySurface { material });
}

/// Hands the shader the sun, the moon and the palette for this moment.
pub fn update(
    climate: Res<Climate>,
    surface: Option<ResMut<SkySurface>>,
    mut materials: ResMut<Assets<SkyMaterial>>,
) {
    let Some(surface) = surface else {
        return;
    };
    let Some(mut material) = materials.get_mut(&surface.material) else {
        return;
    };
    let palette = climate.palette();
    let sun = climate.sun_direction();
    let moon = climate.moon_direction();
    let (coverage, density, elapsed) = climate.clouds();

    // Clouds drift with the wind the hunter set, veered and gusted by the
    // weather — a blizzard's deck crosses the sky far faster than a calm day's.
    // The climate keeps the metres, so the ground's cloud shadows move under
    // the same clouds rather than drifting apart from them.
    //
    // The sheets are read in their own metres, so the climate's ground drift is
    // stretched for the dome: at the ground's own rate a deck crosses its own
    // width about once a minute, which reads as a still sky. Cloud decks move
    // several times the surface wind, so the dome's drift is scaled up; the
    // shadows on the ground keep the surface rate they should have.
    // The drift is a vector, not a length. Handing the shader the distance and
    // letting it walk that distance along *today's* heading made the deck jump
    // the moment the wind veered, and by hundreds of metres once a hunt had
    // drifted a while — the sky that shivered and hung still. The climate
    // integrates the metres itself, so its own vector is what crossed the sky.
    let drift = climate.drift() * CLOUD_DRIFT;
    // A touch across the wind, so a deck does not slide along a single rail.
    let across = Vec2::new(-drift.y, drift.x) * 0.28;
    let shift = drift + across;

    let linear = |colour: Color| {
        let colour = colour.to_linear();
        Vec3::new(colour.red, colour.green, colour.blue)
    };
    let zenith = linear(palette.zenith);
    let horizon = linear(palette.horizon);
    let haze = linear(palette.fog);
    let sun_colour = linear(palette.sun);
    let cloud_light = linear(palette.cloud_light);
    let cloud_shade = linear(palette.cloud_shade);

    // The sun's disc fades out as it dips below the horizon; the moon takes
    // over once it is up.
    let sun_up = ((sun.y + 0.08) * 6.0).clamp(0.0, 1.0);
    let moon_up = ((moon.normalize().y + 0.08) * 6.0).clamp(0.0, 1.0);

    let visibility = climate.draw_range().1;
    let murk = (1.0 - visibility / 1_000.0).clamp(0.0, 0.9);

    let params = SkyParams {
        sun: sun.extend(sun_up),
        moon: moon.normalize().extend(moon_up * 0.9),
        zenith: zenith.extend(palette.stars),
        horizon: horizon.extend(coverage),
        sun_colour: sun_colour.extend(density),
        cloud_light: cloud_light.extend(elapsed),
        cloud_shade: cloud_shade.extend(0.0),
        clouds: Vec4::new(CLOUD_LOW, CLOUD_HIGH, shift.x, shift.y),
        // z is the lightning flash: the dome lights its cloud sheet with it.
        air: Vec4::new(palette.glow, palette.overcast, palette.lightning, 0.0),
        dusk: linear(palette.dusk).extend(palette.dusk_amount),
        haze: haze.extend(murk),
    };
    material.extension.params = params;
}
