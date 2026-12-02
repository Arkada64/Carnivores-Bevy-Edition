// Rain and snow, computed in the vertex shader.
//
// The fall used to be thousands of entities: every drop carried a `Transform`,
// a `Visibility` and a `Mesh3d`, and all of them were rewritten every frame so
// that eight thousand drops could fall out of the sky in a straight line. A
// drop's place at time t is its start plus its velocity times t, wrapped into a
// box around the hunter, and that is arithmetic a vertex shader can do for
// free. So the whole fall is now one mesh of quads: each quad carries its
// drop's index, size, speed and phase as an attribute, and this shader turns
// those into a world position, a billboard and a streak.
//
// Nothing here knows where the ground is. A drop below the surface is drawn
// behind the terrain and hidden by the depth test, and the bottom of the column
// fades, so the wrap at its foot never shows. Splash rings are the one part
// still placed by the CPU: they need the height map to know where the water is.

import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
    mesh_view_bindings::view,
};

// x = seconds since the hunt opened, y = how many of the pool are shown,
// z = the gust, w = half the box's width in metres.
@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> clock: vec4<f32>;
// xyz = the hunter's eye, w = 1 for snow.
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var<uniform> eye: vec4<f32>;
// x, z = the wind, in metres a second.
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var<uniform> wind: vec4<f32>;
// x = the column's top above the eye, y = its bottom below, z = how opaque the
// fall is.
@group(constants::MATERIAL_BIND_GROUP) @binding(3) var<uniform> column: vec4<f32>;
// The colour the grain or streak is painted.
@group(constants::MATERIAL_BIND_GROUP) @binding(4) var<uniform> tint: vec4<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(5) var grain: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(6) var grain_sampler: sampler;

struct Grain {
    // The corner of the quad, in its own plane: x across, y along.
    @location(0) corner: vec3<f32>,
    @location(2) uv: vec2<f32>,
    // The drop's seed, carried in the vertex colour: x = its index in the pool,
    // y = its size, z = its speed in metres a second, w = its streak's length
    // factor for rain and its sway's phase for snow. The forward pipeline offers
    // a mesh a fixed set of attributes, and the colour is the one with four
    // floats to spare; nothing paints with it.
    @location(5) seed: vec4<f32>,
};

fn hash(n: f32) -> f32 {
    return fract(sin(n * 78.233) * 43758.5453);
}

/// Brings a value back into `low..high`. The fall wraps its column this way: a
/// drop that leaves the bottom reappears at the top of the same column.
fn wrap(value: f32, low: f32, high: f32) -> f32 {
    return low + fract((value - low) / (high - low)) * (high - low);
}

@vertex
fn vertex(in: Grain) -> VertexOutput {
    var out: VertexOutput;

    // Only a prefix of the pool is shown, so the same mesh serves a drizzle and
    // a squall. The rest of the quads are put behind the far plane, where the
    // clipper drops them for nothing.
    if in.seed.x >= clock.y {
        out.position = vec4<f32>(0.0, 0.0, 2.0, 1.0);
        return out;
    }

    let seconds = clock.x;
    let half = clock.w;
    let snow = eye.w > 0.5;
    let top = eye.y + column.x;
    let bottom = eye.y - column.y;
    let centre = eye.xyz;

    // Where this drop began: scattered towards the hunter, so most of the fall
    // is within a few metres where a drop can be seen at all, and the rest
    // fills the view out to the edge of the box.
    let angle = hash(in.seed.x * 1.7) * 6.2831853;
    let radius = pow(hash(in.seed.x * 2.3), 1.5) * half;
    let start = vec3<f32>(
        centre.x + cos(angle) * radius,
        bottom + hash(in.seed.x * 3.1) * (top - bottom),
        centre.z + sin(angle) * radius,
    );

    var velocity: vec3<f32>;
    // Snow's wander is a *displacement*, not a velocity: a sway added to the
    // velocity is multiplied by the seconds since the hunt opened, so the flake
    // was flung further and further sideways the longer it fell, until it was
    // crossing metres a frame and wrapping about the eye — the fall that looked
    // like it was teleporting. A bounded sine of the clock keeps a flake on a
    // short wandering path however long the storm lasts.
    var wander = vec3<f32>(0.0);
    if snow {
        // A bigger flake sways less.
        let sway = 0.45 / max(in.seed.y, 0.6);
        velocity = vec3<f32>(wind.x * 0.9, -in.seed.z, wind.z * 0.9);
        wander = vec3<f32>(
            sin(seconds * 1.3 + in.seed.w) * sway,
            0.0,
            cos(seconds * 1.1 + in.seed.w * 1.7) * sway * 0.78,
        );
    } else {
        // A drop is heavy: the wind slants it, and a fine drop is carried
        // further across than a fat one.
        let carried = clamp(0.45 - 0.045 * in.seed.y, 0.18, 0.42);
        velocity = vec3<f32>(wind.x * carried, -in.seed.z, wind.z * carried);
    }

    // Where it is now, in the column's own period: horizontal offsets wrap
    // about the eye, the altitude wraps about the column.
    // (The wander above is added here so the wrap sees the whole offset.)
    let travelled = start + velocity * seconds + wander;
    let at = vec3<f32>(
        centre.x + wrap(travelled.x - centre.x, -half, half),
        wrap(travelled.y, bottom, top),
        centre.z + wrap(travelled.z - centre.z, -half, half),
    );

    // A billboard turned to the eye. Both kinds share the basis, so a quad's
    // winding is the same whichever way the wind is blowing.
    let to_eye = normalize(centre - at);
    // A basis across the ray and up it. `normalize` of a zero cross is NaN, and
    // a flake straight overhead gave exactly that: the quad's corners went to
    // infinity and the frame tore with a white sheet. The fallback keeps a
    // side vector for the one case where the up axis is parallel to the view.
    var right = cross(vec3<f32>(0.0, 1.0, 0.0), to_eye);
    let span = length(right);
    right = select(vec3<f32>(1.0, 0.0, 0.0), right / span, span > 1e-4);
    let up = cross(to_eye, right);
    let distance = length(centre - at);

    var offset: vec3<f32>;
    if snow {
        // A flake is drawn at a near-constant angle on screen: a real 5 mm
        // crystal is invisible past a few metres, and a storm that only shows
        // the flakes within arm's reach is not a storm.
        let size = clamp(distance * 0.007 * in.seed.y, 0.012, 0.5);
        offset = (right * in.corner.x + up * in.corner.y) * size;
    } else {
        // A streak lies along its own velocity and faces the eye, so it is
        // drawn tilted exactly as it falls whichever way the wind blows. Its
        // length is a motion blur, so a fat drop at nine metres a second draws
        // a longer streak than a drizzle drop at two.
        let dir = normalize(velocity);
        // The same degenerate case for a drop falling straight at the eye.
        var side = cross(dir, to_eye);
        let spread = length(side);
        side = select(vec3<f32>(1.0, 0.0, 0.0), side / spread, spread > 1e-4);
        // Thin and long, because that is how rain is told from snow at a
        // distance: a short pale dash in a grey sky is a flake.
        let width = max(distance * 0.0035 * (0.8 + 0.06 * in.seed.y), 0.006);
        let length = clamp(distance * 0.030, 0.08, 2.2) * in.seed.w * max(in.seed.z / 9.0, 0.22);
        offset = side * (in.corner.x * width) + dir * (in.corner.y * length);
    }

    let world = at + offset;
    out.position = view.clip_from_world * vec4<f32>(world, 1.0);
    out.world_position = vec4<f32>(world, 1.0);
    out.world_normal = -to_eye;
    out.uv = in.uv;
    return out;
}

@fragment
fn fragment(in: VertexOutput) -> FragmentOutput {
    let texel = textureSample(grain, grain_sampler, in.uv);
    // The foot of the column fades out, so a drop that reaches it goes rather
    // than vanishing. Over a valley the ground is below the column and this is
    // what hides the wrap.
    let foot = eye.y - column.y;
    let edge = smoothstep(foot, foot + 1.5, in.world_position.y);
    // A flake that passes within arm's reach of the eye is drawn at its minimum
    // size, which at ten centimetres out covers half the screen — the white
    // sheet that flickered across the view. Fade the nearest instead: a real
    // flake that close is out of focus and gone.
    let near = smoothstep(0.15, 1.2, length(eye.xyz - in.world_position.xyz));
    return FragmentOutput(vec4<f32>(tint.rgb, texel.a * column.z * edge * near));
}
