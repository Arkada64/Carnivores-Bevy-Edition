// Sky dome.
//
// One inverted sphere around the camera draws the whole sky: the vertical
// gradient (zenith to horizon), the sun's disc and glow, the moon, stars at
// night, and a raymarched cloud layer between two altitudes. Everything the
// frame needs is in `SkyParams`: the climate module keys the colours off the
// time of day, the weather preset and the area's own haze colour, so each
// island keeps the palette its original cloud sheet gave it.

import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
    mesh_view_bindings::view,
};

struct SkyParams {
    // xyz = sun direction from the eye (unit), w = disc strength.
    sun: vec4<f32>,
    // xyz = moon direction, w = disc strength.
    moon: vec4<f32>,
    // rgb = zenith colour, w = star strength.
    zenith: vec4<f32>,
    // rgb = horizon colour, w = cloud coverage (0 = clear sky).
    horizon: vec4<f32>,
    // rgb = sun colour, w = cloud density scale.
    sun_colour: vec4<f32>,
    // rgb = sunlit cloud, w = seconds since the hunt loaded.
    cloud_light: vec4<f32>,
    // rgb = shadowed cloud, w = cloud drift in metres.
    cloud_shade: vec4<f32>,
    // x = cloud base, y = cloud top, z = wind heading, w = wind speed.
    clouds: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(120)
var<uniform> params: SkyParams;

// ---------------------------------------------------------------- noise

fn hash31(p: vec3<f32>) -> f32 {
    return fract(sin(dot(p, vec3<f32>(12.9898, 78.233, 45.164))) * 43758.5453);
}

fn noise3(p: vec3<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let n000 = hash31(i);
    let n100 = hash31(i + vec3<f32>(1.0, 0.0, 0.0));
    let n010 = hash31(i + vec3<f32>(0.0, 1.0, 0.0));
    let n110 = hash31(i + vec3<f32>(1.0, 1.0, 0.0));
    let n001 = hash31(i + vec3<f32>(0.0, 0.0, 1.0));
    let n101 = hash31(i + vec3<f32>(1.0, 0.0, 1.0));
    let n011 = hash31(i + vec3<f32>(0.0, 1.0, 1.0));
    let n111 = hash31(i + vec3<f32>(1.0, 1.0, 1.0));
    let x00 = mix(n000, n100, u.x);
    let x10 = mix(n010, n110, u.x);
    let x01 = mix(n001, n101, u.x);
    let x11 = mix(n011, n111, u.x);
    return mix(mix(x00, x10, u.y), mix(x01, x11, u.y), u.z);
}

/// Four octaves of value noise, biased to fill the range like billowing cloud.
fn fbm(p: vec3<f32>) -> f32 {
    var value = 0.0;
    var amplitude = 0.55;
    var q = p;
    for (var i = 0; i < 4; i++) {
        value += amplitude * noise3(q);
        q = q * 2.07 + vec3<f32>(1.7, 9.2, 3.1);
        amplitude *= 0.5;
    }
    return value;
}

// ---------------------------------------------------------------- clouds

fn cloud_density(p: vec3<f32>) -> f32 {
    let base = params.clouds.x;
    let top = params.clouds.y;
    let height = saturate((p.y - base) / max(top - base, 1.0));
    // Flat base, billowing top.
    let shape = smoothstep(0.0, 0.14, height) * (1.0 - smoothstep(0.55, 1.0, height));
    // The field is sampled in world space at one scale on every axis, stretched
    // vertically only enough to make the puffs wider than they are tall. Giving
    // the slab its own vertical coordinate turned it into a stack of flat
    // sheets, which drew the clouds as long horizontal smears.
    let heading = params.clouds.z;
    let drift = vec2<f32>(cos(heading), sin(heading)) * params.cloud_shade.w;
    let q = vec3<f32>(p.x + drift.x, p.y * 2.2, p.z + drift.y) * 0.0014;
    let n = fbm(q);
    let coverage = params.horizon.w;
    // Clear skies keep only the fattest noise lobes; overcast fills the sky in.
    let threshold = mix(0.66, 0.26, coverage);
    let body = smoothstep(threshold, threshold + 0.18, n);
    return body * shape * params.sun_colour.w;
}

/// How much of the sun reaches a point in the cloud, by marching towards it.
fn cloud_light(p: vec3<f32>) -> f32 {
    var optical = 0.0;
    var q = p;
    var step = (params.clouds.y - params.clouds.x) * 0.08;
    for (var i = 0; i < 4; i++) {
        q += params.sun.xyz * step;
        optical += cloud_density(q) * step * 0.00042;
        step *= 1.7;
    }
    return exp(-optical * 2.4);
}

@fragment
fn fragment(in: VertexOutput) -> FragmentOutput {
    let eye = view.world_position.xyz;
    let dir = normalize(in.world_position.xyz - eye);
    let up = saturate(dir.y);

    // Gradient: the zenith colour overhead, the haze colour at the horizon and
    // below it, with the bend a real sky has.
    var colour = mix(params.horizon.rgb, params.zenith.rgb, pow(up, 0.35));
    let below = saturate(-dir.y * 8.0);
    colour = mix(colour, params.horizon.rgb * 0.92, below);

    // Sun: a tight disc, a bloom around it and a wide haze of scattered light.
    let sun_dot = max(dot(dir, params.sun.xyz), 0.0);
    let sun_glow = pow(sun_dot, 2400.0) * 9.0
        + pow(sun_dot, 180.0) * 0.55
        + pow(sun_dot, 12.0) * 0.12;
    colour += params.sun_colour.rgb * sun_glow * params.sun.w;

    // Moon: smaller, cooler, and only when it is up.
    let moon_dot = max(dot(dir, params.moon.xyz), 0.0);
    let moon_glow = pow(moon_dot, 5200.0) * 5.0 + pow(moon_dot, 320.0) * 0.18;
    colour += vec3<f32>(0.82, 0.87, 1.0) * moon_glow * params.moon.w;

    // Stars: one per cell of a fine grid, twinkling, fading out at the horizon.
    if (params.zenith.w > 0.01) {
        let cell = floor(dir * 320.0);
        let seed = hash31(cell);
        let twinkle = 0.65 + 0.35 * sin(params.cloud_light.w * 1.7 + seed * 47.0);
        let star = step(0.9965, seed) * twinkle * smoothstep(0.02, 0.35, up);
        colour += vec3<f32>(0.95, 0.96, 1.0) * star * params.zenith.w;
    }

    // Volumetric clouds: march the slab between the two altitudes.
    if (params.horizon.w > 0.02 && dir.y > 0.01) {
        let base = params.clouds.x;
        let top = params.clouds.y;
        let near = (base - eye.y) / dir.y;
        let far = (top - eye.y) / dir.y;
        if (near > 0.0 && far > near) {
            let steps = 26;
            let dt = (far - near) / f32(steps);
            var transmittance = 1.0;
            var lit = vec3<f32>(0.0);
            for (var i = 0; i < steps; i++) {
                let t = near + dt * (f32(i) + 0.5);
                let p = eye + dir * t;
                let density = cloud_density(p);
                if (density > 0.003) {
                    let direct = cloud_light(p);
                    // Silver lining: thin edges towards the sun light up.
                    let rim = pow(1.0 - direct, 2.0) * pow(sun_dot, 4.0) * 0.6;
                    let shade = mix(
                        params.cloud_shade.rgb,
                        params.cloud_light.rgb * (0.65 + 1.1 * direct) + params.sun_colour.rgb * rim,
                        saturate(direct * 1.2),
                    );
                    let alpha = 1.0 - exp(-density * dt * 0.0012);
                    lit += shade * alpha * transmittance;
                    transmittance *= 1.0 - alpha;
                    if (transmittance < 0.015) {
                        break;
                    }
                }
            }
            colour = colour * transmittance + lit;
        }
    }

    var out: FragmentOutput;
    out.color = vec4<f32>(colour, 1.0);
    return out;
}
