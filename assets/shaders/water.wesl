// Sea surface.
//
// The plane sits over the map's water cells at their own height; the baked cell
// texture says which pixels are water and how deep it is. Shallows are pale and
// clear, open water is dark and opaque, foam breaks along the shore, and the
// surface fades into the same haze colour the world uses.

import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
    mesh_view_bindings::view,
};

struct WaterParams {
    half: f32,
    cells: f32,
    time: f32,
    level: f32,
    fog_start: f32,
    fog_end: f32,
    pad0: f32,
    pad1: f32,
    sun: vec4<f32>,
    fog_colour: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(110)
var surface: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(111)
var surface_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(112)
var<uniform> params: WaterParams;

const CELL_SIZE: f32 = 2.0;
/// Must match `water::MAX_DEPTH`.
const MAX_DEPTH: f32 = 32.0;

struct Surface {
    depth: f32,
    water: bool,
}

fn surface_at(world: vec2<f32>) -> Surface {
    let uv = (world + vec2<f32>(params.half)) / (params.cells * CELL_SIZE);
    let sample = textureSampleLevel(
        surface,
        surface_sampler,
        clamp(uv, vec2<f32>(0.0), vec2<f32>(1.0)),
        0.0,
    );
    return Surface(sample.r * MAX_DEPTH, sample.g > 0.5);
}

/// Height of the swell at a world point.
fn swell(world: vec2<f32>, t: f32) -> f32 {
    let long = sin(world.x * 0.42 + t * 1.15) * cos(world.y * 0.31 - t * 0.9);
    let cross = sin(world.y * 0.95 + world.x * 0.22 + t * 1.7);
    let chop = sin(world.x * 2.3 - t * 2.6) * cos(world.y * 1.9 + t * 1.3);
    let ripple = sin(world.x * 5.7 + world.y * 3.1 - t * 3.4)
        * cos(world.y * 6.3 - world.x * 2.9 + t * 2.7);
    let fine = sin(world.x * 11.3 - world.y * 9.7 + t * 4.1)
        * cos(world.y * 13.1 + t * 3.3);
    return long * 0.10 + cross * 0.04 + chop * 0.012 + ripple * 0.010 + fine * 0.003;
}

@fragment
fn fragment(in: VertexOutput) -> FragmentOutput {
    let world = in.world_position.xz;
    let ground = surface_at(world);

    // The surface only exists over the map's water cells.
    if !ground.water {
        discard;
    }
    let depth = ground.depth;

    let time = params.time;
    var colour = mix(
        vec3<f32>(0.17, 0.34, 0.33),
        vec3<f32>(0.015, 0.075, 0.125),
        saturate(depth / 9.0),
    );

    // Surface normal from the swell's slope.
    let e = 0.3;
    let h0 = swell(world, time);
    let hx = swell(world + vec2<f32>(e, 0.0), time);
    let hz = swell(world + vec2<f32>(0.0, e), time);
    let normal = normalize(vec3<f32>((h0 - hx) / e, 1.0, (h0 - hz) / e));

    let to_view = view.world_position.xyz - in.world_position.xyz;
    let distance = length(to_view);
    let view_dir = to_view / max(distance, 0.001);

    // Sun glint, along the light the sky is lit by: the sun by day, the moon at
    // night, and dimmer under cloud.
    let light_dir = params.sun.xyz;
    let half_vector = normalize(light_dir + view_dir);
    let glint = pow(max(dot(normal, half_vector), 0.0), 190.0);
    colour += vec3<f32>(1.0, 0.95, 0.82) * glint * 2.2 * params.sun.w;

    // Fresnel sky reflection: stronger at grazing angles.
    let fresnel = 0.02 + 0.35 * pow(1.0 - saturate(dot(normal, view_dir)), 5.0);
    colour = mix(colour, vec3<f32>(0.52, 0.63, 0.74), fresnel * 0.5);

    // Foam along the shoreline, moving with the swell. The distance field only
    // knows how far the shore is, so a pond is shallow everywhere: keep the
    // lace to the first metre and a half or a small lake turns white.
    let foam = 1.0 - saturate(depth / 1.6);
    let lace = 0.65 + 0.35 * sin(world.x * 2.7 + world.y * 1.9 + time * 2.2);
    colour = mix(colour, vec3<f32>(0.84, 0.88, 0.86), foam * foam * lace * 0.30);

    var alpha = mix(0.34, 0.86, saturate(depth / 7.0));
    alpha = max(alpha, fresnel * 0.75);
    alpha = max(alpha, foam * 0.22);

    let fog = saturate((distance - params.fog_start) / max(params.fog_end - params.fog_start, 1.0));
    colour = mix(colour, params.fog_colour.rgb, fog);
    alpha = max(alpha, fog * 0.92);

    var out: FragmentOutput;
    out.color = vec4<f32>(colour, alpha);
    return out;
}
