// Sea surface.
//
// The plane sits over the map's water cells at their own height; the baked cell
// texture says which pixels are water and how far they are from land. The
// surface is shaded the way open water reads in daylight: a body colour that
// absorbs red with depth, a sky reflection that grows at grazing angles and
// follows the horizon, a tight sun glitter on the wave slopes, and foam where
// the swell meets the shore. The long swell is a real vertex displacement, so
// the horizon and the waterline move; the chop and ripples stay in the normals.
// The wave detail thins with distance, so the far sea does not shimmer into
// noise.

import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
    mesh_view_bindings::view,
};

struct WaterParams {
    half: f32,
    cells: f32,
    time: f32,
    level: f32,
    fog_density: f32,
    fog_end: f32,
    pad0: f32,
    pad1: f32,
    sun: vec4<f32>,
    fog_colour: vec4<f32>,
    /// rgb = the colour the sky reflects, w = spare.
    sky: vec4<f32>,
    /// xy = the wind's heading (unit), z = its speed in metres a second,
    /// w = how far the sun is up. A calm day and a gale do not make the same
    /// sea, and neither does the dark.
    wind: vec4<f32>,
    /// The originals' own `WaterR/G/B/A`, in bytes over 255: the shallow body
    /// colour all three games start with. The deep colour is a shade of it.
    tint: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(110)
var surface: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(111)
var surface_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(112)
var<uniform> params: WaterParams;

const CELL_SIZE: f32 = 2.0;
/// Must match `water::MAX_DEPTH`. Red holds the distance to dry land scaled by
/// this, which is the shader's stand-in for depth: the height map stores the
/// sea bed as zero, so the shore distance is what tells shallows from open sea.
const MAX_DEPTH: f32 = 32.0;

struct Surface {
    /// Metres to dry land, to a maximum of `MAX_DEPTH`.
    depth: f32,
    /// How far into a water cell the point is: 1 wet, 0 dry, and a fraction
    /// across the filtered edge between them.
    water: f32,
}

fn surface_at(world: vec2<f32>) -> Surface {
    let uv = (world + vec2<f32>(params.half)) / (params.cells * CELL_SIZE);
    let sample = textureSampleLevel(
        surface,
        surface_sampler,
        clamp(uv, vec2<f32>(0.0), vec2<f32>(1.0)),
        0.0,
    );
    return Surface(sample.r * MAX_DEPTH, sample.g);
}

/// The slope one train of swells makes at a point: a directional sine, its
/// gradient taken analytically so the normal is exact at every pixel.
fn train_slope(p: vec2<f32>, t: f32, dir: vec2<f32>, freq: f32, speed: f32, amp: f32) -> vec2<f32> {
    let phase = dot(p, dir) * freq + t * speed;
    return dir * cos(phase) * amp * freq;
}

/// Turns a heading by an angle, so every train can be set against the wind
/// instead of against the world's axes.
fn turn(dir: vec2<f32>, angle: f32) -> vec2<f32> {
    let c = cos(angle);
    let s = sin(angle);
    return vec2<f32>(dir.x * c - dir.y * s, dir.x * s + dir.y * c);
}

/// Hash and value noise for the foam. The ground shader has the same pair; the
/// water cannot sample that material's field, so it carries its own.
fn hash21(p: vec2<f32>) -> f32 {
    var q = fract(p.xyx * 0.1031);
    q += dot(q, q.yzx + 33.33);
    return fract((q.x + q.y) * q.z);
}

fn noise2(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let a = hash21(i);
    let b = hash21(i + vec2<f32>(1.0, 0.0));
    let c = hash21(i + vec2<f32>(0.0, 1.0));
    let d = hash21(i + vec2<f32>(1.0, 1.0));
    return mix(mix(a, b, u.x), mix(c, d, u.x), u.y);
}

/// The wind's heading, or the old fixed heading when the climate hands over a
/// dead calm with no direction at all.
fn wind_dir(wind: vec2<f32>) -> vec2<f32> {
    return select(vec2<f32>(0.62, 0.78), wind, length(wind) > 0.001);
}

/// The long swell the mesh is actually lifted by. Its wavelength is chosen for
/// the grid (`water::STEP` is four metres); the finer trains stay in the
/// normals where a vertex cannot carry them.
fn swell_height(p: vec2<f32>, t: f32, wind: vec2<f32>, speed: f32) -> f32 {
    let sea = saturate(speed / 18.0);
    let dir = wind_dir(wind);
    var height = 0.0;
    // The primary swell: a hundred-metre train, longer and flatter in a calm,
    // shorter and steeper in a gale.
    height += sin(dot(p, dir) * (0.055 + 0.010 * sea) + t * (0.50 + 0.35 * sea))
        * (0.22 + 0.26 * sea);
    // A cross swell to break the repeat up, at forty-five metres.
    height += sin(dot(p, turn(dir, 0.78)) * 0.125 + t * 0.85)
        * (0.08 + 0.10 * sea);
    return height;
}

/// The slope of that same long swell, so the displaced silhouette and the
/// shading agree.
fn swell_slope(p: vec2<f32>, t: f32, wind: vec2<f32>, speed: f32) -> vec2<f32> {
    let sea = saturate(speed / 18.0);
    let dir = wind_dir(wind);
    var slope = vec2<f32>(0.0);
    slope += train_slope(p, t, dir, 0.055 + 0.010 * sea, 0.50 + 0.35 * sea, 0.22 + 0.26 * sea);
    slope += train_slope(p, t, turn(dir, 0.78), 0.125, 0.85, 0.08 + 0.10 * sea);
    return slope;
}

/// The waves that shape the surface: long swells with a cross sea over them,
/// chop, and two fine ripples. Each finer train fades out before its wavelength
/// falls under a pixel, which is what keeps the distance from sparkling.
///
/// The trains run down the wind, not down fixed axes: turning the wind turns
/// the sea with it. Its speed does the rest — a flat calm is one long low swell
/// and almost nothing else, and a gale stacks short steep crests on top of it.
fn wave_slope(p: vec2<f32>, t: f32, distance: f32, wind: vec2<f32>, speed: f32) -> vec2<f32> {
    let near = 1.0 - saturate((distance - 40.0) / 180.0);
    let mid = 1.0 - saturate((distance - 120.0) / 320.0);
    // Nothing to a gale: the strength the sea is worked up to.
    let sea = saturate(speed / 18.0);
    let dir = wind_dir(wind);

    var slope = vec2<f32>(0.0);
    // The long swell, running down the wind, and the cross sea over it at an
    // angle so crests cross instead of lining up.
    slope += train_slope(p, t, dir, 0.115 + 0.04 * sea, 0.75 + 0.55 * sea, 0.42 + 0.30 * sea);
    slope += train_slope(p, t, turn(dir, 0.95), 0.29, 1.15, 0.13 + 0.22 * sea);
    // Chop, the short steep work the wind raises.
    slope += train_slope(p, t, turn(dir, -0.55), 0.70, 1.9, 0.05 + 0.20 * sea) * mid;
    // Fine ripples, only close in, and only when there is wind to raise them.
    slope += train_slope(p, t, turn(dir, 1.35), 1.9, 2.9, 0.012 + 0.030 * sea) * near;
    slope += train_slope(p, t, turn(dir, -1.9), 4.1, 4.4, 0.006 + 0.012 * sea) * near;
    return slope;
}

struct WaterVertex {
    // The sea mesh is drawn at the identity transform: its positions already
    // are world positions.
    @location(0) position: vec3<f32>,
};

@vertex
fn vertex(in: WaterVertex) -> VertexOutput {
    var out: VertexOutput;
    let p = in.position.xz;
    let ground = surface_at(p);
    // The swell is a shape only in open water. Fading it out as the water
    // shallows keeps a crest from cutting through the bank, and leaves the
    // one reading the rest of the game uses (`SeaSurface::height`) where it
    // was: a splash still lands on the cell's own level.
    let lift = swell_height(p, params.time, params.wind.xy, params.wind.z)
        * smoothstep(0.4, 3.0, ground.depth);
    let world = vec3<f32>(p.x, in.position.y + lift, p.y);
    out.position = view.clip_from_world * vec4<f32>(world, 1.0);
    out.world_position = vec4<f32>(world, 1.0);
    out.world_normal = vec3<f32>(0.0, 1.0, 0.0);
    return out;
}

@fragment
fn fragment(in: VertexOutput) -> FragmentOutput {
    let world = in.world_position.xz;
    let ground = surface_at(world);

    // The mask is one byte a cell, sampled with the filter, so its edge is a
    // fraction of a cell wide. A hard threshold on it cut the shoreline along
    // the 2 m cell grid — a staircase against the bank — so the surface fades
    // out over that fraction of a cell and meets the ground instead.
    let edge = smoothstep(0.18, 0.62, ground.water);
    if edge <= 0.001 {
        discard;
    }
    let depth = ground.depth;
    let time = params.time;

    let to_view = view.world_position.xyz - in.world_position.xyz;
    let distance = length(to_view);
    let view_dir = to_view / max(distance, 0.001);

    // Surface normal from the trains' slopes, plus the long swell the vertex
    // stage lifted the mesh by. The slope is capped so a steep train never
    // turns the surface over.
    let swell = swell_slope(world, time, params.wind.xy, params.wind.z)
        * smoothstep(0.4, 3.0, depth);
    let slope = wave_slope(world, time, distance, params.wind.xy, params.wind.z) + swell;
    let normal = normalize(vec3<f32>(-clamp(slope.x, -0.7, 0.7), 1.0, -clamp(slope.y, -0.7, 0.7)));

    let light = normalize(params.sun.xyz);
    let sun_up = saturate(light.y * 4.0);
    let ndotl = saturate(dot(normal, light));

    // The water body: the originals' own shallow tint, taken darker and bluer
    // as the water deepens. Red goes first with depth, which is what leaves the
    // open sea blue. The two shades are daytime ones: with the sun down there
    // is only the moon and the sky's grey left, so the whole surface goes down
    // with it instead of glowing through the night.
    let shallow = params.tint.rgb;
    let deep = params.tint.rgb * vec3<f32>(0.10, 0.16, 0.28);
    var body = mix(shallow, deep, saturate(depth / 7.0));
    // Light scattered back out of the top few metres, leaning to the sun.
    body += vec3<f32>(0.030, 0.075, 0.062) * ndotl * saturate(depth / 3.0);
    let daylight = params.wind.w;
    body *= mix(0.08, 1.0, daylight);

    // Sky reflection, stronger at grazing angles (Schlick's approximation). The
    // reflected ray picks its colour from the horizon or the zenith, so the
    // water carries the sky's own gradient instead of one flat blue.
    let fresnel = 0.02 + 0.98 * pow(1.0 - saturate(dot(normal, view_dir)), 5.0);
    let reflected_dir = reflect(-view_dir, normal);
    // The horizon is hazy, but mostly sky: a pure haze horizon turned the lake
    // a pale grey, because most of the surface is seen at a grazing angle. The
    // gradient is deliberately shallow — the zenith still shows, without
    // turning every wave facet into a white band.
    let horizon_sky = mix(params.fog_colour.rgb, params.sky.rgb, 0.80);
    let sky_reflection = mix(
        horizon_sky,
        params.sky.rgb,
        saturate(reflected_dir.y),
    );
    var reflected = sky_reflection * mix(0.12, 1.0, daylight);
    // The sun's own path on the water: a broad warm lane below it.
    reflected += vec3<f32>(0.10, 0.09, 0.06)
        * pow(saturate(dot(reflected_dir, light)), 8.0)
        * sun_up * params.sun.w * 0.35;
    var colour = mix(body, reflected, clamp(fresnel * 0.95, 0.0, 0.80));

    // Sun glitter: one tight lobe on the wave facets and a broad sheen under
    // it, both following the sun the sky is lit by and dimming with it.
    let half_vector = normalize(light + view_dir);
    let ndoth = max(dot(normal, half_vector), 0.0);
    let glitter = pow(ndoth, 720.0) * 5.0 + pow(ndoth, 70.0) * 0.18;
    colour += vec3<f32>(1.0, 0.95, 0.82) * glitter * params.sun.w * sun_up;

    // ---- Shore foam, breakers and swash ---------------------------------
    // The mask's red channel is the distance to dry land, so its gradient
    // points out to sea. Reading it four ways gives the direction the swell
    // runs in when it reaches the bank, which is what makes the foam roll in
    // instead of ringing the island.
    let e = 1.6;
    let dx = surface_at(world + vec2<f32>(e, 0.0)).depth
        - surface_at(world - vec2<f32>(e, 0.0)).depth;
    let dz = surface_at(world + vec2<f32>(0.0, e)).depth
        - surface_at(world - vec2<f32>(0.0, e)).depth;
    let grad = vec2<f32>(dx, dz);
    let seaward = select(vec2<f32>(0.62, 0.78), normalize(grad), length(grad) > 1e-4);

    let sea = saturate(params.wind.z / 18.0);
    // Two octaves of value noise, drifting with the wind, break the foam up.
    let grain = noise2(world * 0.85 + params.wind.xy * time * 0.18) * 0.65
        + noise2(world * 2.9 - params.wind.xy * time * 0.35) * 0.35;

    // Breakers: crests every six metres, rolling shoreward with the swell.
    // They belong to the last few metres of water, not the whole pond: the
    // mask's "depth" is distance to the bank, and a small lake is nowhere
    // more than a dozen metres from one, so a wide surf field whitened it.
    let roll = fract((dot(world, seaward) + time * (0.35 + 0.30 * sea)) / 6.0);
    let band = smoothstep(0.10, 0.0, roll) * smoothstep(0.55, 0.85, grain);
    let surf = smoothstep(0.5, 1.2, depth) * (1.0 - smoothstep(2.0, 5.0, depth));
    let breakers = band * surf * (0.20 + 0.55 * sea);

    // The swash: the thin sheet that runs up the shingle and back.
    let run_up = 0.5 + 0.5 * sin(dot(world, seaward) * 1.3 - time * 1.5 + depth * 0.8);
    let swash = smoothstep(0.9, 0.03, depth) * run_up;

    // The shoreline lace, broken by the same grain and stronger when the swell
    // is working.
    let lace = smoothstep(1.8, 0.1, depth)
        * (0.35 + 0.65 * grain)
        * (0.45 + 0.40 * sea);

    let white = clamp(lace * 0.45 + breakers * 0.55 + swash * 0.40, 0.0, 0.75);
    let foam = vec3<f32>(0.80, 0.85, 0.83) * mix(0.22, 1.0, daylight);
    colour = mix(colour, foam, white);

    // Whitecaps: the crests the wind tears white. A crest is where the surface
    // is steepest, and they only appear once there is wind enough to raise
    // them, which is what makes a gale's sea read as white and a calm one not.
    let cap_wind = saturate((params.wind.z - 5.0) / 11.0);
    let caps = smoothstep(0.34, 0.72, length(slope)) * cap_wind;
    colour = mix(colour, foam * 1.05, caps * 0.7);

    var alpha = mix(0.30, 0.92, saturate(depth / 8.0));
    alpha = max(alpha, fresnel * 0.85);
    alpha = max(alpha, white * 0.45);
    alpha = max(alpha, caps * 0.55);

    let fog = saturate(1.0 - exp(-distance * params.fog_density));
    colour = mix(colour, params.fog_colour.rgb, fog);
    alpha = max(alpha, fog * 0.92);
    // Thinned to nothing at the very edge, so the sheet leaves no hard line
    // where it meets the bank — the fog term above would otherwise keep the
    // shoreline opaque all the way to the last water cell.
    alpha *= edge;

    var out: FragmentOutput;
    out.color = vec4<f32>(colour, alpha);
    return out;
}
