//! The original wind indicator and compass.
//!
//! Carnivores 2 draws both as *near models*: the real `WIND.CAR` vane and
//! `COMPAS.3DF` dial, lit flat, placed a fixed distance in front of the eye and
//! projected from their own anchor points. `DrawPostObjects` is the whole of it:
//!
//! ```c
//! VideoCX = WinW / 5;
//! VideoCY = WinH - (WinH * 10 / 23);
//! CreateMorphedModel(WindModel.mptr, &WindModel.Animation[0], (int)(Wind.speed*50.f), 1.0);
//! RenderNearModel(WindModel.mptr, -10, -37, -96, 192, CameraAlpha-Wind.alpha, 0);
//!
//! VideoCX = WinW - (WinW / 5);
//! VideoCY = WinH - (WinH * 10 / 23);
//! RenderNearModel(CompasModel, +8, -38, -96, 192, CameraAlpha, 0);
//! ```
//!
//! `RenderNearModel` rotates the model by the caller's heading and then adds
//! `x0, y0, z0`, so both dials lie flat *below* the eye: they read as squashed
//! ellipses, the compass turning so that the direction you face is at the top,
//! the vane turning with the wind. The vane's single `Wind` clip is one pose per
//! unit of wind speed — `speed * 50` is a time in milliseconds into a 21-frame,
//! 20 fps clip — which is how the original shows the wind's force: the stronger
//! the wind, the further the arrow is extended. Both are dropped in optic mode
//! and while Caps Lock is on (`KeyboardState[VK_CAPITAL] & 1`).

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use bevy::light::NotShadowCaster;
use bevy::prelude::*;

use crate::game::binocular::Binoculars;
use crate::game::climate::Climate;
use crate::game::dino::{self, Model};
use crate::game::player::Player;
use crate::game::terrain::MapKind;
use crate::game::weapon;
use crate::game::{HuntSession, HuntWorld};
use crate::states::HuntSelection;

/// `RenderNearModel`'s `z0`: the models sit 96 model units in front of the eye.
const NEAR_DEPTH: f32 = 96.0 / 128.0;
/// One model unit in metres. The originals double the coordinates at load
/// (`x, y, z -> 2x, 2y, -2z`) and the world is 128 units to the metre, which is
/// the same 0.015625 the scenery loader applies.
const MODEL_UNIT: f32 = 2.0 / 128.0;
/// `Wind.speed` never leaves this range (`AnimateProcesses`).
const WIND_MIN: f32 = 4.0;
const WIND_MAX: f32 = 18.0;
/// The near-model pass draws over the world.
const DIAL_DEPTH_BIAS: f32 = 1000.0;
/// `RenderNearModel(..., 192, ...)`: the dials are shaded at 192/256.
const DIAL_LIGHT: f32 = 192.0 / 256.0;
/// How much of the frame's height a dial's width covers. The original compass
/// is 0.30 of a 480-line screen wide (the dial's 35 model units at `z0`,
/// projected with `CameraW`); the port's eye is wider, which reads the same
/// model a little larger, so the dials are drawn at 0.24 of the height to keep
/// the original's footprint.
const DIAL_HEIGHT: f32 = 0.24;

/// Where the vane lands in the frame, as fractions of the width and height.
/// `WinW / 5` moved by `x0 = -10` over the original's `CameraW = 0.625 * WinW`,
/// and `13/23` of the height moved by `y0 = -37` over `CameraH = 0.8333 * WinH`
/// (the original's 4:3 frame).
const WIND_SCREEN: Vec2 = Vec2::new(0.1349, 0.8864);
/// The compass's `WinW - WinW / 5` anchor moved by `x0 = +8`, `y0 = -38`.
const COMPASS_SCREEN: Vec2 = Vec2::new(0.8521, 0.8951);
/// The distance below the eye each dial is drawn at, as a fraction of `z0`:
/// the original's `y0` of 38 and 37 units, set a little lower so the dials
/// touch the bottom of the frame as they do there — the port's wider eye would
/// otherwise leave them hovering above it. Together with `z0` it is the angle
/// they are seen from, which is what squashes them.
const COMPASS_DROP: f32 = 44.0 / 96.0;
const WIND_DROP: f32 = 43.0 / 96.0;

#[derive(Component)]
pub struct CompassDial {
    /// The model's width in metres, used to keep its share of the frame.
    width: f32,
}

#[derive(Component)]
pub struct WindDial {
    model: Arc<Model>,
    mesh: Handle<Mesh>,
    width: f32,
}

/// The dials' own state: whether the hunter has them switched on, and the
/// wander of the wind they report.
#[derive(Resource)]
pub struct Dials {
    shown: bool,
    seed: u64,
    tick: u32,
}

impl Default for Dials {
    fn default() -> Self {
        Self {
            // Caps Lock starts off, so both dials are up.
            shown: true,
            seed: 0x00C2_1D1A1,
            tick: 0,
        }
    }
}

pub fn spawn(
    mut commands: Commands,
    selection: Res<HuntSelection>,
    camera: Query<Entity, With<Player>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
) {
    let Ok(camera) = camera.single() else {
        return;
    };
    let kind = selection
        .map_area()
        .map_or(MapKind::Carnivores2, |(kind, _)| kind);
    let directory = PathBuf::from(kind.data_root());

    let Some(path) = find(&directory, "COMPAS.3DF") else {
        warn!("no COMPAS.3DF in {}", directory.display());
        return;
    };
    let compass = match fs::read(&path)
        .map_err(|error| format!("{}: {error}", path.display()))
        .and_then(|data| parse_3df(&data))
    {
        Ok(compass) => compass,
        Err(error) => {
            warn!("could not load the compass: {error}");
            return;
        }
    };
    let mesh = meshes.add(compass.mesh());
    let texture = images.add(compass.image());
    commands.spawn((
        HuntWorld,
        NotShadowCaster,
        CompassDial {
            width: compass.width(),
        },
        Mesh3d(mesh),
        MeshMaterial3d(materials.add(dial_material(texture, false))),
        Transform::from_xyz(0.0, 0.0, -NEAR_DEPTH),
        Visibility::Hidden,
        ChildOf(camera),
    ));

    let Some(path) = find(&directory, "WIND.CAR") else {
        warn!("no WIND.CAR in {}", directory.display());
        return;
    };
    let wind = match dino::load_file(&path) {
        Ok(wind) => wind,
        Err(error) => {
            warn!("could not load the wind indicator: {error}");
            return;
        }
    };
    let texture = images.add(if wind.opacity {
        dino::build_keyed_texture(&wind)
    } else {
        dino::build_texture(&wind)
    });
    // The vane's long axis is its fore-and-aft line, so its size in the frame
    // is the larger of its two horizontal extents. Measuring only the width
    // shrank a vane that reads along Z and left it out of scale beside the
    // compass.
    let width = footprint(&wind);
    let corners: Vec<usize> = (0..wind.vertices.len()).collect();
    let mesh = meshes.add(dino::build_mesh_part(&wind, &corners));
    commands.spawn((
        HuntWorld,
        NotShadowCaster,
        WindDial {
            model: wind.clone(),
            mesh: mesh.clone(),
            width,
        },
        Mesh3d(mesh),
        MeshMaterial3d(materials.add(dial_material(texture, wind.opacity))),
        Transform::from_xyz(0.0, 0.0, -NEAR_DEPTH),
        Visibility::Hidden,
        ChildOf(camera),
    ));
}

/// The dials are unlit, drawn over the world and culled like every other near
/// model: the originals mirror Z at load, which reverses the winding.
fn dial_material(texture: Handle<Image>, keyed: bool) -> StandardMaterial {
    StandardMaterial {
        base_color: Color::srgb(DIAL_LIGHT, DIAL_LIGHT, DIAL_LIGHT),
        base_color_texture: Some(texture),
        perceptual_roughness: 1.0,
        unlit: true,
        // Both dials are nearly flat models drawn from above, and the vane's
        // faces wind the opposite way from the compass's: culling either side
        // drew it inside out. Showing both faces of a two-sided dial costs
        // nothing at this size.
        cull_mode: None,
        depth_bias: DIAL_DEPTH_BIAS,
        alpha_mode: if keyed {
            AlphaMode::Mask(0.5)
        } else {
            AlphaMode::Opaque
        },
        ..default()
    }
}

/// Caps Lock toggles both dials, as it does in the originals.
pub fn toggle(keys: Res<ButtonInput<KeyCode>>, mut dials: ResMut<Dials>) {
    if keys.just_pressed(KeyCode::CapsLock) {
        dials.shown = !dials.shown;
    }
}

/// `AnimateProcesses`: on every other frame the wind wanders a little, and its
/// force is held between 4 and 18.
pub fn drift(mut session: ResMut<HuntSession>, mut dials: ResMut<Dials>) {
    dials.tick = dials.tick.wrapping_add(1);
    if dials.tick % 2 == 0 {
        session.wind_angle += si_rand(&mut dials.seed, 16) / 4096.0;
        session.wind_speed += si_rand(&mut dials.seed, 400) / 6400.0;
    }
    session.wind_speed = session.wind_speed.clamp(WIND_MIN, WIND_MAX);
}

pub fn update(
    session: Res<HuntSession>,
    dials: Res<Dials>,
    climate: Res<Climate>,
    binoculars: Res<Binoculars>,
    camera: Query<(&Transform, &Projection), With<Player>>,
    mut compass: Query<
        (&CompassDial, &mut Transform, &mut Visibility),
        (Without<WindDial>, Without<Player>),
    >,
    mut wind: Query<
        (&WindDial, &mut Transform, &mut Visibility),
        (Without<CompassDial>, Without<Player>),
    >,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    let Ok((camera, projection)) = camera.single() else {
        return;
    };
    let Projection::Perspective(perspective) = projection else {
        return;
    };
    let (yaw, _, _) = camera.rotation.to_euler(EulerRot::YXZ);

    let half_height = (perspective.fov * 0.5).tan();
    let half_width = half_height * perspective.aspect_ratio.max(0.1);
    // The frame's height in metres at the dials' depth.
    let frame_height = 2.0 * half_height * NEAR_DEPTH;

    // `if (BINMODE || OPTICMODE) goto SKIPWIND`.
    let visible = if dials.shown
        && !binoculars.active
        && !weapon::scoped(session.weapon, session.weapon_state)
    {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    };

    for (dial, mut transform, mut visibility) in &mut compass {
        // `RenderNearModel(CompasModel, ..., CameraAlpha, 0)`.
        let scale = DIAL_HEIGHT * frame_height / dial.width;
        place(&mut transform, COMPASS_SCREEN, COMPASS_DROP, -yaw, half_width, scale);
        *visibility = visible;
    }

    // `CreateMorphedModel(..., (int)(Wind.speed * 50), 1.0)`: fifty
    // milliseconds of the vane's clip per unit of wind speed.
    let seconds = session.wind_speed.clamp(WIND_MIN, WIND_MAX) * 0.05;
    for (dial, mut transform, mut visibility) in &mut wind {
        // `RenderNearModel(WindModel, ..., CameraAlpha - Wind.alpha, 0)`.
        // `Wind.alpha` is the one wind the originals have: the vector the rain,
        // the clouds and the animals' noses all read. Here the climate keeps
        // that vector (the dials' opening heading plus the veer and the gusts),
        // so the vane turns with the weather the hunter actually feels instead
        // of holding the heading it was given at the start of the hunt.
        let scale = DIAL_HEIGHT * frame_height / dial.width;
        place(
            &mut transform,
            WIND_SCREEN,
            WIND_DROP,
            -yaw - climate.wind_heading(),
            half_width,
            scale,
        );
        *visibility = visible;

        let animation = dial.model.find_animation(&["wind"]).unwrap_or(0);
        let pose = dial.model.pose(animation, seconds, false);
        // `pose` is already in metres, the same units the mesh and the
        // transform's scale are worked out in.
        let positions: Vec<[f32; 3]> = pose
            .iter()
            .map(|vertex| [vertex[0], vertex[1], -vertex[2]])
            .collect();
        if let Some(mut mesh) = meshes.get_mut(&dial.mesh) {
            mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
        }
    }
}

/// Puts a dial's origin where the original put it: `RenderNearModel` works in
/// model units, so the vane and the dial keep their own `x0` offset from the
/// `WinW / 5` and `WinW - WinW / 5` anchors and their own `y0` below the eye.
///
/// The vertical offset is the original's `y0` at `z0` rather than a screen
/// fraction: both dials are flat rings lying below the eye, and the angle they
/// are seen at is what squashes them, so keeping their geometry keeps the
/// original's shallow ellipse. The port's eye has a wider vertical field of
/// view than the originals' fixed 4:3 projection, which puts them a little
/// higher in the frame than the originals did, and keeps their near edge on
/// screen.
fn place(
    transform: &mut Transform,
    screen: Vec2,
    drop: f32,
    heading: f32,
    half_width: f32,
    scale: f32,
) {
    transform.translation = Vec3::new(
        (screen.x - 0.5) * 2.0 * half_width * NEAR_DEPTH,
        -drop * NEAR_DEPTH,
        -NEAR_DEPTH,
    );
    transform.scale = Vec3::splat(scale);
    transform.rotation = Quat::from_rotation_y(heading);
}

/// How much of the frame a CAR dial takes up: its larger horizontal extent, in
/// metres, so a vane that reads along Z is sized like one that reads along X.
fn footprint(model: &Model) -> f32 {
    let span = |axis: usize| {
        let far = model
            .vertices
            .iter()
            .fold(f32::MIN, |far, vertex| far.max(vertex[axis]));
        let near = model
            .vertices
            .iter()
            .fold(f32::MAX, |near, vertex| near.min(vertex[axis]));
        far - near
    };
    span(0).max(span(2))
}

/// `siRand(n)`: a value between `-n` and `n`.
fn si_rand(seed: &mut u64, n: i32) -> f32 {
    *seed ^= *seed << 13;
    *seed ^= *seed >> 7;
    *seed ^= *seed << 17;
    let unit = (*seed >> 40) as f32 / (1u64 << 24) as f32;
    (unit * 2.0 - 1.0) * n as f32
}

/// Finds a file in `directory` whatever case its name is written in: Ice Age
/// ships the vane as `Wind.car`.
pub(super) fn find(directory: &Path, name: &str) -> Option<PathBuf> {
    let entries = fs::read_dir(directory).ok()?;
    entries.flatten().map(|entry| entry.path()).find(|path| {
        path.file_name()
            .and_then(|file| file.to_str())
            .is_some_and(|file| file.eq_ignore_ascii_case(name))
    })
}

/// A standalone 3DF model: a 16-byte header (`VCount`, `FCount`, bone count,
/// texture bytes), 64-byte faces, 16-byte vertices, 48-byte bones, then the
/// texture, always 256 pixels wide.
pub(super) struct Dial3df {
    vertices: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    uvs: Vec<[f32; 2]>,
    texture: Vec<u8>,
    width: u32,
    height: u32,
    /// The first vertex of each kept face and that face's flags. A 3DF face
    /// carries the same `sfOpacity` / `sfTransparent` bits a CAR face does.
    parts: Vec<(usize, u16)>,
}

impl Dial3df {
    fn mesh(&self) -> Mesh {
        self.mesh_where(|_| true)
    }

    /// The same geometry, keeping only faces whose flags match. The binoculars'
    /// plate is two layers: an opaque body and translucent panels.
    pub(super) fn mesh_where(&self, keep: impl Fn(u16) -> bool) -> Mesh {
        let mut vertices = Vec::new();
        let mut normals = Vec::new();
        let mut uvs = Vec::new();
        let mut indices = Vec::new();
        for &(start, flags) in &self.parts {
            if !keep(flags) {
                continue;
            }
            let base = vertices.len() as u32;
            for offset in 0..3 {
                vertices.push(self.vertices[start + offset]);
                normals.push(self.normals[start + offset]);
                uvs.push(self.uvs[start + offset]);
                indices.push(base + offset as u32);
            }
        }
        let mut mesh = Mesh::new(
            bevy::mesh::PrimitiveTopology::TriangleList,
            bevy::asset::RenderAssetUsages::default(),
        );
        mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, vertices);
        mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
        mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uvs);
        mesh.insert_indices(bevy::mesh::Indices::U32(indices));
        mesh
    }

    /// The texture with its black texels keyed out, for `sfOpacity` faces.
    pub(super) fn keyed_image(&self) -> Image {
        let mut texture = self.texture.clone();
        for pixel in texture.chunks_exact_mut(4) {
            if pixel[0] == 0 && pixel[1] == 0 && pixel[2] == 0 {
                pixel[3] = 0;
            }
        }
        self.image_of(texture)
    }

    /// The model's average Z, so a model whose depth is baked into its
    /// vertices (the binoculars' plate sits at +216) can be re-centred.
    pub(super) fn mean_z(&self) -> f32 {
        if self.vertices.is_empty() {
            return 0.0;
        }
        self.vertices.iter().map(|vertex| vertex[2]).sum::<f32>() / self.vertices.len() as f32
    }

    pub(super) fn image(&self) -> Image {
        self.image_of(self.texture.clone())
    }

    fn image_of(&self, texture: Vec<u8>) -> Image {
        let mut image = Image::new(
            bevy::render::render_resource::Extent3d {
                width: self.width,
                height: self.height,
                depth_or_array_layers: 1,
            },
            bevy::render::render_resource::TextureDimension::D2,
            texture,
            bevy::render::render_resource::TextureFormat::Rgba8UnormSrgb,
            bevy::asset::RenderAssetUsages::default(),
        );
        image.sampler = bevy::image::ImageSampler::nearest();
        image
    }

    /// The dial's width in metres.
    fn width(&self) -> f32 {
        let far = self
            .vertices
            .iter()
            .fold(f32::MIN, |far, vertex| far.max(vertex[0]));
        let near = self
            .vertices
            .iter()
            .fold(f32::MAX, |near, vertex| near.min(vertex[0]));
        far - near
    }
}

pub(super) fn parse_3df(data: &[u8]) -> Result<Dial3df, String> {
    let word = |offset: usize| -> Result<u32, String> {
        let slice = data
            .get(offset..offset + 4)
            .ok_or_else(|| "read past the end of the 3DF".to_string())?;
        Ok(u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
    };
    let float = |offset: usize| -> Result<f32, String> { Ok(f32::from_bits(word(offset)?)) };

    let vertices_count = word(0)? as usize;
    let faces_count = word(4)? as usize;
    let bones_count = word(8)? as usize;
    let texture_size = word(12)? as usize;

    let faces_start = 16;
    let vertices_start = faces_start + faces_count * 64;
    let texture_start = vertices_start + vertices_count * 16 + bones_count * 48;
    if texture_start + texture_size > data.len() {
        return Err("geometry is out of bounds".to_string());
    }

    let width = 256usize;
    let height = (texture_size / 2 / width) as u32;
    if height == 0 {
        return Err("model has no texture".to_string());
    }

    let mut rest = Vec::with_capacity(vertices_count);
    for vertex in 0..vertices_count {
        let at = vertices_start + vertex * 16;
        rest.push([
            float(at)? * MODEL_UNIT,
            float(at + 4)? * MODEL_UNIT,
            -float(at + 8)? * MODEL_UNIT,
        ]);
    }

    let mut texture = Vec::with_capacity(width * height as usize * 4);
    for pixel in 0..(width * height as usize) {
        let at = texture_start + pixel * 2;
        let value = u16::from_le_bytes([data[at], data[at + 1]]);
        texture.push((((value >> 10) & 0x1f) as u32 * 255 / 31) as u8);
        texture.push((((value >> 5) & 0x1f) as u32 * 255 / 31) as u8);
        texture.push(((value & 0x1f) as u32 * 255 / 31) as u8);
        texture.push(255);
    }

    let mut vertices = Vec::with_capacity(faces_count * 3);
    let mut normals = Vec::with_capacity(faces_count * 3);
    let mut uvs = Vec::with_capacity(faces_count * 3);
    let mut parts = Vec::with_capacity(faces_count);
    for face in 0..faces_count {
        let at = faces_start + face * 64;
        let corners = [word(at)?, word(at + 4)?, word(at + 8)?];
        if corners.iter().any(|&corner| corner as usize >= vertices_count) {
            continue;
        }
        let points = corners.map(|corner| Vec3::from(rest[corner as usize]));
        let normal = (points[1] - points[0])
            .cross(points[2] - points[0])
            .normalize_or_zero();
        // `TFace` ends with its flags, as a CAR face does.
        let flags = u16::from_le_bytes([data[at + 36], data[at + 37]]);
        parts.push((vertices.len(), flags));
        for corner in 0..3 {
            let u = word(at + 12 + corner * 4)? as f32;
            let v = word(at + 24 + corner * 4)? as f32;
            // `CorrectModel`: texture coordinates are 8.8 fixed point.
            vertices.push(points[corner].to_array());
            normals.push(normal.to_array());
            uvs.push([u / 256.0, v / 256.0]);
        }
    }

    if vertices.is_empty() {
        return Err("model has no drawable geometry".to_string());
    }

    Ok(Dial3df {
        vertices,
        normals,
        uvs,
        texture,
        width: width as u32,
        height,
        parts,
    })
}
