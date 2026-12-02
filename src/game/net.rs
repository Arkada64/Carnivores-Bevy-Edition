//! First-pass multiplayer: two hunters on the same island over a direct UDP
//! link.
//!
//! `CARNY_NET=host:7000` opens a hunt as the host, `CARNY_NET=join:192.168.1.4:7000`
//! joins one; without it the game is single-player and none of this runs. The
//! host learns the peer's address from its first packet, so no server, no
//! lobby and no port forwarding beyond the one UDP port are needed on a LAN.
//!
//! This pass carries what a hunter looks like, not what he does: position,
//! heading, the gun in his hands and whether he is alive. Each game still runs
//! its own island, its own animals and its own score. The remote hunter is the
//! map's own `HUNTER1.CAR`, so a C2 hunt shows the C2 hunter; when his state
//! says he is dead the model is removed and the same death body the local
//! hunter gets is laid at the spot, animated by `player::death_body_anim`.

use std::collections::HashMap;
use std::net::{SocketAddr, ToSocketAddrs, UdpSocket};
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use bevy::prelude::*;

use crate::game::animals;
use crate::game::dino::{self, Model};
use crate::game::mobile;
use crate::game::weapon;
use crate::game::{HuntSession, HuntWorld};
use crate::states::{HuntSelection, Screen};

/// Protocol version. Two builds only talk when this matches.
pub const VERSION: u8 = 1;
/// How often the socket thread sends the last state it was given.
const TICK: Duration = Duration::from_millis(50);
/// A peer that has sent nothing for this long is dropped from the world.
const TIMEOUT: Duration = Duration::from_secs(5);
const MAGIC: [u8; 4] = *b"CRNY";
/// `MAGIC`, version, position, yaw, pitch, speed, weapon, flags.
pub const PACKET: usize = 4 + 1 + 12 + 4 + 4 + 4 + 1 + 1;

/// A hunter's state on the wire.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HunterState {
    /// Feet position, in metres.
    pub position: Vec3,
    /// Camera heading and pitch, radians.
    pub yaw: f32,
    pub pitch: f32,
    /// Horizontal speed, m/s, so the peer can tell walking from standing.
    pub speed: f32,
    /// The gun in hand, an armoury index.
    pub weapon: u8,
    pub dead: bool,
    pub raised: bool,
    /// The hunter has left the hunt; the peer removes him at once.
    pub gone: bool,
}

impl Default for HunterState {
    fn default() -> Self {
        Self {
            position: Vec3::ZERO,
            yaw: 0.0,
            pitch: 0.0,
            speed: 0.0,
            weapon: 0,
            dead: false,
            raised: false,
            gone: false,
        }
    }
}

pub fn encode(state: &HunterState) -> [u8; PACKET] {
    let mut bytes = [0u8; PACKET];
    bytes[0..4].copy_from_slice(&MAGIC);
    bytes[4] = VERSION;
    let mut at = 5;
    for value in [
        state.position.x,
        state.position.y,
        state.position.z,
        state.yaw,
        state.pitch,
        state.speed,
    ] {
        bytes[at..at + 4].copy_from_slice(&value.to_le_bytes());
        at += 4;
    }
    bytes[at] = state.weapon;
    bytes[at + 1] =
        u8::from(state.dead) | u8::from(state.raised) << 1 | u8::from(state.gone) << 2;
    bytes
}

pub fn decode(bytes: &[u8]) -> Option<HunterState> {
    if bytes.len() != PACKET || bytes[0..4] != MAGIC || bytes[4] != VERSION {
        return None;
    }
    let mut at = 5;
    let mut number = || {
        let value = f32::from_le_bytes(bytes[at..at + 4].try_into().ok()?);
        at += 4;
        Some(value)
    };
    let position = Vec3::new(number()?, number()?, number()?);
    let yaw = number()?;
    let pitch = number()?;
    let speed = number()?;
    let weapon = bytes[at];
    let flags = bytes[at + 1];
    Some(HunterState {
        position,
        yaw,
        pitch,
        speed,
        weapon,
        dead: flags & 1 != 0,
        raised: flags & 2 != 0,
        gone: flags & 4 != 0,
    })
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Role {
    #[default]
    Off,
    Host,
    Client,
}

/// The link to the other hunter.
#[derive(Resource)]
pub struct Net {
    role: Role,
    /// The local hunter's latest state, sent by the socket thread.
    outbox: Arc<Mutex<Option<HunterState>>>,
    /// The newest state received from the peer.
    inbox: Arc<Mutex<Option<HunterState>>>,
    seen: Arc<Mutex<Option<Instant>>>,
    /// The address the host listens on, or the host the client joined.
    address: String,
}

impl Default for Net {
    fn default() -> Self {
        Self {
            role: Role::Off,
            outbox: Arc::new(Mutex::new(None)),
            inbox: Arc::new(Mutex::new(None)),
            seen: Arc::new(Mutex::new(None)),
            address: String::new(),
        }
    }
}

impl Net {
    pub fn role(&self) -> Role {
        self.role
    }

    pub fn active(&self) -> bool {
        self.role != Role::Off
    }

    pub fn address(&self) -> &str {
        &self.address
    }

    /// Hosts on `address` (`0.0.0.0:7000` reaches the LAN).
    pub fn host(address: &str) -> Result<Self, String> {
        let socket = UdpSocket::bind(address).map_err(|error| error.to_string())?;
        let bound = socket
            .local_addr()
            .map(|addr| addr.to_string())
            .unwrap_or_else(|_| address.to_string());
        Self::start(Role::Host, socket, None, bound)
    }

    /// Joins a host at `address`, an `ip:port` or a resolvable name.
    pub fn join(address: &str) -> Result<Self, String> {
        let target: SocketAddr = address
            .to_socket_addrs()
            .map_err(|error| error.to_string())?
            .next()
            .ok_or_else(|| format!("{address} did not resolve"))?;
        let socket = UdpSocket::bind("0.0.0.0:0").map_err(|error| error.to_string())?;
        Self::start(Role::Client, socket, Some(target), target.to_string())
    }

    fn start(
        role: Role,
        socket: UdpSocket,
        peer: Option<SocketAddr>,
        address: String,
    ) -> Result<Self, String> {
        socket
            .set_nonblocking(true)
            .map_err(|error| error.to_string())?;
        let net = Self {
            role,
            outbox: Arc::new(Mutex::new(None)),
            inbox: Arc::new(Mutex::new(None)),
            seen: Arc::new(Mutex::new(None)),
            address,
        };
        let outbox = net.outbox.clone();
        let inbox = net.inbox.clone();
        let seen = net.seen.clone();
        std::thread::Builder::new()
            .name("carny-net".into())
            .spawn(move || pump(socket, peer, outbox, inbox, seen))
            .map_err(|error| error.to_string())?;
        Ok(net)
    }

    /// Hands the local hunter's state to the socket thread.
    pub fn publish(&self, state: HunterState) {
        if let Ok(mut outbox) = self.outbox.lock() {
            *outbox = Some(state);
        }
    }

    pub fn latest(&self) -> Option<HunterState> {
        self.inbox.lock().ok().and_then(|inbox| *inbox)
    }

    pub fn last_seen(&self) -> Option<Instant> {
        self.seen.lock().ok().and_then(|seen| *seen)
    }

    /// Feeds a state in as if the peer had sent it, for the scenario runner.
    #[cfg(debug_assertions)]
    pub fn feed(&self, state: HunterState) {
        if let Ok(mut inbox) = self.inbox.lock() {
            *inbox = Some(state);
        }
        if let Ok(mut seen) = self.seen.lock() {
            *seen = Some(Instant::now());
        }
    }
}

/// Reads whatever the peer sent, and answers with the last state published.
fn pump(
    socket: UdpSocket,
    mut peer: Option<SocketAddr>,
    outbox: Arc<Mutex<Option<HunterState>>>,
    inbox: Arc<Mutex<Option<HunterState>>>,
    seen: Arc<Mutex<Option<Instant>>>,
) {
    let mut buffer = [0u8; 64];
    loop {
        loop {
            match socket.recv_from(&mut buffer) {
                Ok((length, from)) => {
                    let Some(state) = decode(&buffer[..length]) else {
                        continue;
                    };
                    // The host learns its one peer from the first packet; a
                    // client only listens to the host it joined.
                    if peer.is_none() {
                        peer = Some(from);
                    }
                    if peer != Some(from) {
                        continue;
                    }
                    if let Ok(mut inbox) = inbox.lock() {
                        *inbox = Some(state);
                    }
                    if let Ok(mut seen) = seen.lock() {
                        *seen = Some(Instant::now());
                    }
                }
                Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => break,
                Err(_) => break,
            }
        }
        if let Some(peer) = peer {
            let state = outbox.lock().ok().and_then(|outbox| *outbox);
            if let Some(state) = state {
                let _ = socket.send_to(&encode(&state), peer);
            }
        }
        std::thread::sleep(TICK);
    }
}

/// Reads `CARNY_NET` and opens the link, if one was asked for.
pub fn connect(mut commands: Commands) {
    let Ok(spec) = std::env::var("CARNY_NET") else {
        return;
    };
    let spec = spec.trim();
    if spec.is_empty() {
        return;
    }
    let (role, rest) = spec.split_once(':').unwrap_or((spec, ""));
    let rest = rest.trim();
    let net = match role {
        "host" => {
            let address = if rest.is_empty() {
                "0.0.0.0:7000".to_string()
            } else if rest.contains(':') {
                rest.to_string()
            } else {
                format!("0.0.0.0:{rest}")
            };
            Net::host(&address)
        }
        "join" => {
            let address = if rest.is_empty() {
                "127.0.0.1:7000".to_string()
            } else {
                rest.to_string()
            };
            Net::join(&address)
        }
        other => {
            warn!("CARNY_NET={other:?}: use host:PORT or join:HOST:PORT");
            return;
        }
    };
    match net {
        Ok(net) => {
            info!(role = ?net.role(), address = %net.address(), "multiplayer link open");
            if net.role() == Role::Host {
                info!(
                    "join with CARNY_NET=join:<this machine's LAN address>:{}",
                    port_of(net.address())
                );
            }
            commands.insert_resource(net);
        }
        Err(error) => warn!("multiplayer disabled: {error}"),
    }
}

fn port_of(address: &str) -> &str {
    address.rsplit(':').next().unwrap_or(address)
}

/// The remote hunter's live model.
#[derive(Component)]
pub struct RemoteHunter {
    /// The gun model currently in his hands, as a child entity.
    gun: Option<Entity>,
    gun_index: Option<usize>,
    /// Where his right hand is in the CAR's bind pose, in model units.
    hand: Vec3,
    /// Walk phase, in radians, advanced by his speed.
    phase: f32,
    model: Arc<Model>,
    /// Every mesh of the body and the corners it draws, so the stride can put
    /// the vertices back when he stops.
    parts: Vec<(Handle<Mesh>, Vec<usize>)>,
    /// Whether the meshes are currently posed by a stride.
    walking: bool,
}

/// Marks the body laid down when the remote hunter was killed.
#[derive(Component)]
pub struct RemoteCorpse;

/// The local hunter's state, sent to the peer every frame.
pub fn send_local(
    net: Res<Net>,
    player: Query<(&Transform, &crate::game::player::Player)>,
    session: Res<HuntSession>,
) {
    if !net.active() {
        return;
    }
    let Ok((transform, player)) = player.single() else {
        return;
    };
    let dead = session.health <= 0.0;
    let (yaw, pitch, _) = transform.rotation.to_euler(EulerRot::YXZ);
    let eye = player.head / crate::game::player::UNITS_PER_METRE;
    // A dead hunter's camera orbits his body, so the body's spot is sent, not
    // the camera's.
    let position = if dead {
        session.death_at
    } else {
        transform.translation - Vec3::Y * eye
    };
    net.publish(HunterState {
        position,
        yaw,
        pitch,
        speed: player.velocity.length(),
        weapon: session.weapon as u8,
        dead,
        raised: !dead
            && matches!(
                session.weapon_state,
                weapon::DRAWING | weapon::READY | weapon::RELOADING
            ),
        gone: false,
    });
}

/// Ends this hunt's presence, so the peer removes the hunter now rather than
/// waiting for the timeout.
pub fn leave(net: Res<Net>, session: Res<HuntSession>) {
    if !net.active() {
        return;
    }
    net.publish(HunterState {
        position: session.death_at,
        weapon: session.weapon as u8,
        dead: session.health <= 0.0,
        gone: true,
        ..default()
    });
}

/// Spawns, moves and removes the remote hunter from the newest state.
#[allow(clippy::too_many_arguments)]
pub fn apply_remote(
    mut commands: Commands,
    net: Res<Net>,
    time: Res<Time>,
    selection: Res<HuntSelection>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
    mut hunters: Query<(Entity, &mut RemoteHunter, &mut Transform)>,
    corpses: Query<Entity, With<RemoteCorpse>>,
    mut guns: ResMut<GunArt>,
    mut session: ResMut<HuntSession>,
) {
    // An inactive link has nothing to draw; the scenario runner can still feed
    // a state in to check the presentation without a second process.
    if !net.active() && !(cfg!(debug_assertions) && net.last_seen().is_some()) {
        return;
    }
    let Some(seen) = net.last_seen() else {
        return;
    };
    let Some(state) = net.latest() else {
        return;
    };
    let stale = seen.elapsed() > TIMEOUT;
    let hunter = hunters.iter_mut().next().map(|(entity, _, _)| entity);

    if state.gone || stale {
        session.remote_present = false;
        if let Some(entity) = hunter {
            commands.entity(entity).despawn();
        }
        for corpse in &corpses {
            commands.entity(corpse).despawn();
        }
        session.remote_corpse = false;
        return;
    }

    if state.dead {
        // The hunter's model goes and the map's own hunter body is laid where
        // he fell, exactly as the local death does.
        session.remote_present = false;
        if let Some(entity) = hunter {
            commands.entity(entity).despawn();
        }
        if corpses.is_empty() {
            session.remote_corpse = true;
            let kind = selection
                .map_area()
                .map(|(kind, _)| kind)
                .unwrap_or(crate::game::terrain::MapKind::Carnivores);
            spawn_corpse(
                &mut commands,
                kind,
                state.position,
                &mut meshes,
                &mut materials,
                &mut images,
            );
        }
        return;
    }

    for corpse in &corpses {
        commands.entity(corpse).despawn();
    }
    session.remote_corpse = false;

    let Ok((entity, mut remote, mut transform)) = hunters.single_mut() else {
        let Ok(model) = load_hunter(selection.as_ref()) else {
            return;
        };
        session.remote_present = true;
        let art = animals::art_from_model(&model, &mut materials, &mut images);
        let mesh = animals::build_animal_mesh(&art, &mut meshes);
        let cutout = mesh.cutout.clone();
        commands
            .spawn((
                HuntWorld,
                RemoteHunter {
                    gun: None,
                    gun_index: None,
                    hand: hand_point(&art.model.vertices, art.model.height)
                        .unwrap_or(Vec3::new(0.18, 0.54, 0.0)),
                    phase: 0.0,
                    model: art.model.clone(),
                    parts: mesh.parts.clone(),
                    walking: false,
                },
                Mesh3d(mesh.mesh),
                MeshMaterial3d(mesh.material),
                Transform::from_translation(state.position)
                    .with_rotation(facing(state.yaw))
                    // The hunter CAR's own bounding height is 1.25 m; the
                    // original's eye sits at 1.72, so the body is brought up to
                    // human height.
                    .with_scale(Vec3::splat(1.45)),
            ))
            .with_children(|parent| {
                if let Some((material, part)) = cutout {
                    parent.spawn((Mesh3d(part), MeshMaterial3d(material)));
                }
            });
        return;
    };

    session.remote_present = true;
    transform.translation = state.position;
    transform.rotation = facing(state.yaw);
    // The hunter CAR has no walk clip — only death falls and the per-animal
    // "eaten by" poses — so the stride is made from its own vertices: legs and
    // arms swing about their joints, weighted so hips and shoulders stay put.
    let walking = state.speed > 0.35;
    remote.phase += time.delta_secs() * (4.0 + state.speed * 2.6);
    let bob = walking
        .then(|| remote.phase.sin() * 0.035)
        .unwrap_or(0.0);
    transform.translation.y += bob;
    // The arm carrying the gun does not swing: the fist stays where the gun's
    // grip is, so the prop does not walk through it.
    let holding = (state.raised && remote.gun_index.is_some()).then_some(1.0);
    if walking || remote.walking {
        let posed = if walking {
            stride(&remote.model, remote.phase, holding)
        } else {
            remote.model.vertices.clone()
        };
        for (handle, corners) in &remote.parts {
            if let Some(mut mesh) = meshes.get_mut(handle) {
                mesh.insert_attribute(
                    Mesh::ATTRIBUTE_POSITION,
                    corners
                        .iter()
                        .map(|&corner| posed[corner])
                        .collect::<Vec<_>>(),
                );
            }
        }
        remote.walking = walking;
    }

    let index = state.weapon as usize;
    if remote.gun_index != Some(index) {
        if let Some(gun) = remote.gun.take() {
            commands.entity(gun).despawn();
        }
        remote.gun_index = Some(index);
        remote.gun = spawn_gun(
            &mut commands,
            index,
            remote.hand,
            &mut meshes,
            &mut materials,
            &mut images,
            &mut guns,
        );
        if let Some(gun) = remote.gun {
            commands.entity(entity).add_child(gun);
        }
    }
    if let Some(gun) = remote.gun {
        commands.entity(gun).insert(if state.raised {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }
}

fn facing(yaw: f32) -> Quat {
    Quat::from_rotation_y(yaw)
}

/// Where the hunter's right hand is in the CAR's bind pose, in model units.
///
/// The CAR has no skeleton, only per-vertex frames, so the hand is found
/// geometrically: the arms are the only part of the body more than 12 % of its
/// height out from the middle, and the lowest of those vertices is the fist.
/// That point is where the gun's grip is put.
fn hand_point(vertices: &[[f32; 3]], height: f32) -> Option<Vec3> {
    let height = height.max(0.1);
    let mut arm: Vec<Vec3> = vertices
        .iter()
        .map(|vertex| Vec3::from(*vertex))
        .filter(|vertex| vertex.x > height * 0.12 && vertex.y < height * 0.82)
        .collect();
    if arm.is_empty() {
        return None;
    }
    arm.sort_by(|a, b| a.y.total_cmp(&b.y));
    let low = arm[0].y;
    let fist: Vec<Vec3> = arm
        .into_iter()
        .filter(|vertex| vertex.y < low + height * 0.04)
        .collect();
    Some(fist.iter().sum::<Vec3>() / fist.len() as f32)
}

/// A still stride for a walking hunter, from the model's bind vertices.
///
/// With no walk clip in the CAR, the legs below the hips and the arms below the
/// shoulders are turned about their own joints, each side half a cycle behind
/// the other, most at the hands and feet and not at all at the joints
/// themselves. `holding` is the side whose arm carries the gun: that arm is
/// left alone, so the fist stays on the grip. It will not fool a close look, but
/// at the distance another hunter is seen it reads as walking rather than
/// sliding.
fn stride(model: &Model, phase: f32, holding: Option<f32>) -> Vec<[f32; 3]> {
    let height = model.height.max(0.1);
    let hip = height * 0.5;
    let shoulder = height * 0.82;
    // Where the arm stops being a torso and where its fist is.
    let arm = height * 0.12;
    let fist = height * 0.4;
    let swing = |point: Vec3, pivot: Vec3, angle: f32| {
        let relative = point - pivot;
        let (sin, cos) = angle.sin_cos();
        Vec3::new(
            relative.x,
            relative.y * cos - relative.z * sin,
            relative.y * sin + relative.z * cos,
        ) + pivot
    };
    model
        .vertices
        .iter()
        .map(|vertex| {
            let point = Vec3::from(*vertex);
            let side = if point.x < 0.0 {
                0.0
            } else {
                std::f32::consts::PI
            };
            let held = holding.is_some_and(|holding| point.x * holding > 0.0);
            if point.y < shoulder && point.y > fist && point.x.abs() > arm {
                if held {
                    return point.to_array();
                }
                // Squared, so the shoulder end of the arm barely moves and the
                // fist carries the swing.
                let reach = ((shoulder - point.y) / (shoulder - hip)).clamp(0.0, 1.0);
                let pivot = Vec3::new(point.x.signum() * height * 0.26, shoulder, 0.0);
                swing(point, pivot, -(phase + side).sin() * 0.38 * reach * reach).to_array()
            } else if point.y < hip {
                let weight = ((hip - point.y) / hip).clamp(0.0, 1.0);
                let pivot = Vec3::new(point.x.signum() * height * 0.1, hip, 0.0);
                swing(point, pivot, (phase + side).sin() * 0.5 * weight).to_array()
            } else {
                point.to_array()
            }
        })
        .collect()
}

fn load_hunter(selection: &HuntSelection) -> Result<Arc<Model>, String> {
    let kind = selection
        .map_area()
        .map(|(kind, _)| kind)
        .unwrap_or(crate::game::terrain::MapKind::Carnivores);
    dino::load_named(kind, &["HUNTER1.CAR"])
}

/// Lays the remote hunter's body down with the map's own hunter model and the
/// death fall the local hunter uses.
fn spawn_corpse(
    commands: &mut Commands,
    kind: crate::game::terrain::MapKind,
    at: Vec3,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    images: &mut Assets<Image>,
) {
    let Some(body) = crate::game::player::lay_body(
        commands, kind, at, 0.0, None, meshes, materials, images,
    ) else {
        return;
    };
    commands.entity(body).insert(RemoteCorpse);
}

/// The triangles of a near model that are the gun rather than the hands.
///
/// A first-person weapon CAR carries the hunter's hand and forearm as part of
/// the model, painted in the left quarter of its texture (u 0.01-0.25 in both
/// the 256-pixel classic sheet and the 512-pixel phone one): on the shotgun it
/// is the arm that works the fore-end, on the phone's revolver both fists on the
/// grip. On the shoulder those limbs would be a skin-coloured sail, so their
/// triangles are dropped.
fn gun_corners(model: &Model) -> Vec<usize> {
    const HAND_ISLAND: f32 = 0.27;
    let mut corners = Vec::new();
    for (triangle, uvs) in model.uvs.chunks_exact(3).enumerate() {
        let u = (uvs[0][0] + uvs[1][0] + uvs[2][0]) / 3.0;
        if u < HAND_ISLAND {
            continue;
        }
        let first = triangle * 3;
        corners.extend(first..first + 3);
    }
    if corners.is_empty() {
        return (0..model.vertices.len()).collect();
    }
    corners
}

/// Gun models already built, by armoury index: a hunt can see the same gun
/// change hands more than once.
#[derive(Resource, Default)]
pub struct GunArt {
    /// Mesh, material and the scale that makes the cropped gun a sensible
    /// length on a body 1.45 times the model's own height.
    built: HashMap<usize, Option<(Handle<Mesh>, Handle<StandardMaterial>, f32)>>,
}

fn spawn_gun(
    commands: &mut Commands,
    index: usize,
    hand: Vec3,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    images: &mut Assets<Image>,
    cache: &mut GunArt,
) -> Option<Entity> {
    if index >= crate::game::armoury::len() {
        warn!(index, "remote gun index is outside the armoury");
        return None;
    }
    let art = cache.built.entry(index).or_insert_with(|| {
        let data = weapon::data(index);
        // A gun that exists only on the phones has no classic CAR; its model
        // comes out of the APK the same way the view model takes it.
        let model = if !data.model.is_empty() {
            match dino::load_file(Path::new(data.model)) {
                Ok(model) => model,
                Err(error) => {
                    warn!(index, gun = data.model, %error, "remote gun did not load");
                    return None;
                }
            }
        } else if let Some(name) = data.mobile {
            match mobile::weapon(mobile::Game::IceAge, name) {
                Ok(art) => art.model,
                Err(error) => {
                    warn!(index, gun = name, %error, "remote phone gun did not load");
                    return None;
                }
            }
        } else {
            warn!(index, "remote gun has no model");
            return None;
        };
        let art = animals::art_from_model(&model, materials, images);
        let corners = gun_corners(&model);
        // The near model is the gun as the first-person pass draws it: the eye
        // is its origin and the gun stands in front of it. Its left texture
        // quarter is the arm that holds it. The prop is that same geometry
        // without the arm, gripped where a fist would take it, turned onto the
        // body's forward. The draw clip's last frame is the raised pose the
        // near view shows.
        let mut posed = model.pose(0, 10.0, false);
        // The gun's longest line, for sizing it for a body rather than for the
        // camera.
        let mut far = (0usize, 0usize, 0.0f32);
        for (i, &first) in corners.iter().enumerate() {
            for &second in &corners[i + 1..] {
                let a = Vec3::from(posed[first]);
                let b = Vec3::from(posed[second]);
                let distance = a.distance_squared(b);
                if distance > far.2 {
                    far = (first, second, distance);
                }
            }
        }
        // The barrel is the gun's longest line, and its muzzle is the end
        // farther from the near model's eye, which is the origin — the near
        // view stands the gun in front of it. Turning that end onto the body's
        // forward (-Z) works whatever axis the CAR was built on, and the roll
        // is rolled back until the model's own +Y, its top, is upright again.
        let muzzle = if Vec3::from(posed[far.0]).length_squared()
            >= Vec3::from(posed[far.1]).length_squared()
        {
            far.0
        } else {
            far.1
        };
        let breech = if muzzle == far.0 { far.1 } else { far.0 };
        let barrel =
            (Vec3::from(posed[muzzle]) - Vec3::from(posed[breech])).normalize_or_zero();
        let mut turn = if barrel == Vec3::ZERO {
            Quat::IDENTITY
        } else {
            Quat::from_rotation_arc(barrel, Vec3::NEG_Z)
        };
        let up = turn * Vec3::Y;
        if Vec2::new(up.x, up.y).length() > 0.1 {
            turn = Quat::from_rotation_z(-up.x.atan2(up.y)) * turn;
        }
        for vertex in &mut posed {
            *vertex = (turn * Vec3::from(*vertex)).to_array();
        }
        // Where a fist takes it: a third of the way up from the butt, on the
        // gun's centre line and low in its cross-section, the way a trigger
        // hand sits under the stock. The near models carry no hand there to
        // measure, only the arm on the fore-end.
        let (mut min, mut max) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
        for &corner in &corners {
            let vertex = Vec3::from(posed[corner]);
            min = min.min(vertex);
            max = max.max(vertex);
        }
        let grip = Vec3::new(
            (min.x + max.x) * 0.5,
            min.y + (max.y - min.y) * 0.25,
            max.z - (max.z - min.z) * 0.3,
        );
        for vertex in &mut posed {
            *vertex = (Vec3::from(*vertex) - grip).to_array();
        }
        // A near model is sized for the camera, not the world: the classic guns
        // are already metres, the phone's revolver is 4.6 units of arm at a
        // 0.065 view scale, which leaves a three-centimetre gun. Fit the gun to
        // a length a hunter could actually carry.
        let length = far.2.sqrt() * data.near_scale;
        let fit = if length < 0.2 {
            0.42 / length.max(0.01)
        } else if length > 1.35 {
            1.15 / length
        } else {
            1.0
        };
        info!(index, length, fit, "remote gun model loaded");
        Some((
            meshes.add(dino::build_posed_part(&model, &corners, &posed)),
            art.material,
            data.near_scale * fit / 1.45,
        ))
    });
    let (mesh, material, scale) = art.clone()?;
    Some(
        commands
            .spawn((
                // The near model is designed for the camera pass, but it is the
                // gun's only mesh in the data, so it becomes the shoulder prop
                // the originals never had to draw.
                Mesh3d(mesh),
                MeshMaterial3d(material),
                // The gun was turned onto the body's forward when it was
                // built; it only has to be put at the point his fist reaches.
                Transform::from_translation(hand).with_scale(Vec3::splat(scale)),
            ))
            .id(),
    )
}

/// Registered by `HuntPlugin`.
pub fn plugin(app: &mut App) {
    app.init_resource::<Net>()
        .init_resource::<GunArt>()
        .add_systems(Startup, connect)
        .add_systems(
            Update,
            (send_local, apply_remote).run_if(in_state(Screen::Hunt)),
        )
        .add_systems(OnExit(Screen::Hunt), leave);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_hand_is_the_lowest_of_the_arm() {
        // A stub body: a torso down the middle, one arm on each side, a head.
        let mut vertices = Vec::new();
        for step in 0..10 {
            let y = step as f32 * 0.12;
            vertices.push([0.0, y, 0.0]);
            vertices.push([0.2, y + 0.4, 0.0]);
            vertices.push([-0.2, y + 0.4, 0.0]);
        }
        let hand = hand_point(&vertices, 1.2).expect("a hand");
        assert!(hand.x > 0.0, "the hand is on the right: {hand:?}");
        assert!((hand.y - 0.4).abs() < 0.06, "at the bottom of the arm: {hand:?}");
        assert!(hand_point(&[[0.0, 0.5, 0.0]], 1.2).is_none());
    }

    #[test]
    fn probe_hunter() {
        let model = dino::load_named(crate::game::terrain::MapKind::Carnivores, &["HUNTER1.CAR"])
            .expect("hunter");
        println!("height={:.3} corners={}", model.height, model.vertices.len());
        for animation in &model.animations {
            println!(
                "  clip {:?} fps={} frames={}",
                animation.name,
                animation.fps,
                animation.frames.len()
            );
        }
        let mut min = Vec3::splat(f32::MAX);
        let mut max = Vec3::splat(f32::MIN);
        for vertex in &model.vertices {
            let v = Vec3::from(*vertex);
            min = min.min(v);
            max = max.max(v);
        }
        println!("bbox {min:?} .. {max:?}");
        let h = model.height;
        for band in 0..10 {
            let lo = h * band as f32 / 10.0;
            let hi = h * (band + 1) as f32 / 10.0;
            let (mut count, mut span, mut far) = (0, 0.0f32, Vec3::ZERO);
            let (mut zmin, mut zmax) = (f32::MAX, f32::MIN);
            for vertex in &model.vertices {
                let v = Vec3::from(*vertex);
                if v.y >= lo && v.y < hi {
                    count += 1;
                    if v.x.abs() > span {
                        span = v.x.abs();
                        far = v;
                    }
                    zmin = zmin.min(v.z);
                    zmax = zmax.max(v.z);
                }
            }
            println!(
                "y {lo:.2}..{hi:.2} n={count} max|x|={span:.3} at {far:?} z {zmin:.2}..{zmax:.2}"
            );
        }
        for side in [1.0f32, -1.0] {
            println!("side {side}");
            for band in 0..24 {
                let lo = h * band as f32 / 24.0;
                let hi = h * (band + 1) as f32 / 24.0;
                let arm: Vec<Vec3> = model
                    .vertices
                    .iter()
                    .map(|v| Vec3::from(*v))
                    .filter(|v| v.y >= lo && v.y < hi && v.x * side > 0.16)
                    .collect();
                if arm.is_empty() {
                    continue;
                }
                let mut xmin = f32::MAX;
                let mut xmax = f32::MIN;
                let (mut zmin, mut zmax) = (f32::MAX, f32::MIN);
                let mut sum = Vec3::ZERO;
                for v in &arm {
                    xmin = xmin.min(v.x * side);
                    xmax = xmax.max(v.x * side);
                    zmin = zmin.min(v.z);
                    zmax = zmax.max(v.z);
                    sum += *v;
                }
                let centre = sum / arm.len() as f32;
                println!(
                    "  y {lo:.2}..{hi:.2} n={} x {xmin:.2}..{xmax:.2} z {zmin:.2}..{zmax:.2} centre {centre:?}",
                    arm.len()
                );
            }
        }
    }

    #[test]
    fn state_round_trips() {
        let state = HunterState {
            position: Vec3::new(12.5, -3.25, 99.0),
            yaw: 1.25,
            pitch: -0.5,
            speed: 3.75,
            weapon: 4,
            dead: true,
            raised: true,
            gone: false,
        };
        let bytes = encode(&state);
        assert_eq!(bytes.len(), PACKET);
        assert_eq!(decode(&bytes), Some(state));
    }

    #[test]
    fn foreign_packets_are_ignored() {
        assert_eq!(decode(b"hello"), None);
        let mut bytes = encode(&HunterState::default());
        bytes[4] = VERSION + 1;
        assert_eq!(decode(&bytes), None);
        bytes[4] = VERSION;
        bytes[0] = b'X';
        assert_eq!(decode(&bytes), None);
    }

    #[test]
    fn two_hunters_exchange_state() {
        let host = Net::host("127.0.0.1:0").expect("host");
        let port: u16 = host
            .address()
            .rsplit(':')
            .next()
            .and_then(|port| port.parse().ok())
            .unwrap_or(0);
        assert_ne!(port, 0, "the OS gave the host no port");
        let client = Net::join(&format!("127.0.0.1:{port}")).expect("join");
        let theirs = HunterState {
            position: Vec3::new(4.0, 1.0, -2.0),
            yaw: 0.5,
            weapon: 2,
            raised: true,
            ..default()
        };
        client.publish(theirs);
        let mut got = None;
        for _ in 0..80 {
            std::thread::sleep(Duration::from_millis(25));
            if let Some(state) = host.latest() {
                got = Some(state);
                break;
            }
        }
        assert_eq!(got, Some(theirs));
    }
}

