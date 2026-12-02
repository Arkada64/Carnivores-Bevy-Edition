// Sky dome.
//
// One inverted sphere around the eye draws the whole sky, and everything in it
// follows from the sun: `SkyParams` carries its direction and the four colours
// the climate derives from its elevation (zenith, horizon, sun, cloud lit and
// cloud shaded), so a hunt at dawn, a noon hunt and a night hunt need no sky of
// their own — the same dome is repainted as the clock moves, and a weather front
// only has to grey those four colours and fill the cloud sheets in.
//
// The discs have real angular size, stars sit on a spherical grid, and the
// clouds are two sheets projected onto fixed altitudes rather than a raymarched
// slab: a sheet keeps its features in perspective, where a thin slab smears them
// into streaks along the view.

import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
    mesh_view_bindings::view,
};

struct SkyParams {
    // xyz = sun direction from the eye (unit), w = how far the disc shows.
    sun: vec4<f32>,
    // xyz = moon direction, w = disc strength.
    moon: vec4<f32>,
    // rgb = zenith colour, w = star strength.
    zenith: vec4<f32>,
    // rgb = horizon colour, w = cloud coverage (0 = clear sky).
    horizon: vec4<f32>,
    // rgb = the sun's own colour, w = cloud opacity scale.
    sun_colour: vec4<f32>,
    // rgb = sunlit cloud, w = seconds since the hunt loaded.
    cloud_light: vec4<f32>,
    // rgb = shaded cloud, w = spare.
    cloud_shade: vec4<f32>,
    // x = low sheet altitude, y = high sheet altitude, z and w = the sheets'
    // drift in metres (x and z of it), as the climate has integrated it.
    clouds: vec4<f32>,
    // x = how bright the horizon band is, y = 0 clear to 1 storm,
    // z, w = spare.
    air: vec4<f32>,
    // rgb = the sunset colour, w = how far the horizon is pulled towards it.
    dusk: vec4<f32>,
    // rgb = the colour fog and snow fade the world into, w = how much of the
    // sky that veil swallows.
    haze: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(120)
var<uniform> params: SkyParams;

// ---------------------------------------------------------------- noise

fn hash21(p: vec2<f32>) -> f32 {
    var q = fract(p.xyx * 0.1031);
    q += dot(q, q.yzx + 33.33);
    return fract((q.x + q.y) * q.z);
}

fn hash31(p: vec3<f32>) -> f32 {
    var q = fract(p * 0.1031);
    q += dot(q, q.zyx + 31.32);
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

/// Octaves of value noise, each turned a little against the last so the lattice
/// never lines up into straight edges.
fn fbm2(p: vec2<f32>) -> f32 {
    var value = 0.0;
    var amplitude = 0.5;
    var q = p;
    for (var i = 0; i < 5; i++) {
        value += amplitude * noise2(q);
        q = mat2x2<f32>(1.6, 1.2, -1.2, 1.6) * q + vec2<f32>(17.3, 9.7);
        amplitude *= 0.5;
    }
    return value;
}

/// The cloud field: a big lumpy body with a smaller field warping its edges, so
/// the puffs billow instead of reading as faceted blobs. `t` lets the field
/// itself change shape, so a sheet drifts and evolves rather than sliding past
/// like a painted backdrop.
fn cloud_field(p: vec2<f32>, t: f32) -> f32 {
    let warp = vec2<f32>(
        noise2(p * 0.45 + vec2<f32>(0.0, t * 0.020)),
        noise2(p * 0.45 + vec2<f32>(t * 0.017, 9.2)),
    ) - 0.5;
    // A slow second warp, turning against the first, is what makes the edges
    // boil the way cumulus does on a windy day.
    let curl = vec2<f32>(
        noise2(p * 0.21 - vec2<f32>(t * 0.011, 0.0)),
        noise2(p * 0.19 + vec2<f32>(0.0, t * 0.009) + 4.7),
    ) - 0.5;
    return fbm2(p + warp * 1.2 + curl * 0.8 + vec2<f32>(t * 0.006, -t * 0.0045));
}

/// The furthest a cloud sheet is sampled, in metres: past this it fades
/// into the haze rather than being stretched flat along the horizon.
const HORIZON_DISTANCE: f32 = 24000.0;

// ---------------------------------------------------------------- clouds

struct Cloud {
    colour: vec3<f32>,
    alpha: f32,
};

/// One sheet of cloud at a fixed altitude, seen in perspective.
fn cloud_sheet(
    dir: vec3<f32>,
    eye: vec3<f32>,
    altitude: f32,
    scale: f32,
    opacity: f32,
    sun_dot: f32,
) -> Cloud {
    let rise = altitude - eye.y;
    if (rise <= 0.0 || dir.y <= 0.004) {
        return Cloud(vec3<f32>(0.0), 0.0);
    }
    // How far along the ray this sheet lies. The sheet is cut off at a
    // horizon distance; clamping the *angle* instead held one sample still
    // straight down a column of sky, which is what drew the clouds as
    // vertical streaks above the treeline.
    let t = min(rise / max(dir.y, 0.004), HORIZON_DISTANCE);
    // The sheet's own displacement in metres, which the climate integrated as
    // the wind blew — a vector, so the deck does not jump when the heading
    // veers. The two sheets ride it at different speeds: the high, thin deck
    // runs faster than the low one. The clock in `cloud_light.w` feeds the
    // field's own evolution.
    let shear = 1.0 + 0.6 * saturate(altitude / 3000.0);
    let shift = vec2<f32>(params.clouds.z, params.clouds.w) * shear;
    let clock = params.cloud_light.w;
    let p = (eye.xz + dir.xz * t + shift) * scale;

    // Clear skies keep only the fattest lobes; a storm fills the sheet in. The
    // low deck is the one that should read as weather, so it fills in first.
    let coverage = params.horizon.w;
    let n = cloud_field(p, clock);
    let base = select(0.74, 0.60, altitude < 2000.0);
    let threshold = mix(base, 0.22, coverage);

    // Fair weather builds cumulus: separate blobs with crisp, billowing edges
    // and blue between them. A front fills the sky with stratus: one smooth
    // sheet with no gaps. `params.air.y` is how far the weather has gone from
    // clear to storm, so it is what picks between the two, and the coverage
    // does the rest — a sky that is already full cannot show gaps.
    let convection = saturate((1.0 - params.air.y) * (1.0 - coverage) * 1.7);
    // A finer octave carved off the base is what turns a smooth lumpy sheet
    // into cauliflower tops; a stratus deck keeps its smooth edge.
    // Bigger lobes than the base field: at the low sheet's scale a finer octave
    // on top of it was grain, not cloud, and it crawled as the deck moved.
    let billow = fbm2(p * 1.6 + vec2<f32>(clock * 0.012, clock * -0.009)) - 0.5;
    let shaped = n + billow * 0.17 * convection;
    let edge = mix(0.26, 0.09, convection);
    let body = smoothstep(threshold, threshold + edge, shaped);
    if (body <= 0.002) {
        return Cloud(vec3<f32>(0.0), 0.0);
    }

    // The sheet's own shadow, found by sampling it a little towards the sun:
    // where that sample is denser than here, this part of the cloud is in shade.
    let to_sun = normalize(params.sun.xyz + vec3<f32>(0.0, 0.30, 0.0)).xz;
    let shadow = cloud_field(p + to_sun * 0.55, clock);
    let lit = saturate(0.55 - (shadow - n) * 3.6);

    // Thin edges turned towards the sun catch a silver lining.
    let rim = pow(saturate(sun_dot), 8.0) * (1.0 - body) * 1.6;
    // A cumulus is lit from its top and grey underneath, and the light reaches
    // further down the side of it the higher it sits in the sky. A stratus
    // deck has no top to catch it, so it keeps one flat tone.
    // A cumulus is bright on top and grey under its belly; a stratus deck has
    // no top to catch the light, so it keeps one flat tone.
    let crown = mix(0.74, 1.14, convection * saturate(dir.y * 2.2));
    var shade = mix(params.cloud_shade.rgb, params.cloud_light.rgb, lit) * crown;
    shade += params.cloud_light.rgb * rim;

    // Sheets thin out into the haze where they meet the horizon, and fade
    // where the horizon distance cut them off, so the cut never shows as a
    // seam across the sky.
    let fade = smoothstep(0.03, 0.20, dir.y)
        * (1.0 - smoothstep(HORIZON_DISTANCE * 0.72, HORIZON_DISTANCE, t));
    return Cloud(shade, saturate(body * opacity) * fade);
}

// ---------------------------------------------------------------- sky

fn sky_colour(dir: vec3<f32>, eye: vec3<f32>) -> vec3<f32> {
    let up = dir.y;
    let above = saturate(up);
    let sun_dot = max(dot(dir, params.sun.xyz), 0.0);

    // How much of the sky is on the sun's side, for the afterglow to lean into.
    let side = normalize(vec2<f32>(dir.x, dir.z) + vec2<f32>(0.0001, 0.0));
    let sun_side = normalize(vec2<f32>(params.sun.xz) + vec2<f32>(0.0001, 0.0));
    let toward = pow(0.5 + 0.5 * dot(side, sun_side), 3.0);

    // Base gradient: the haze at the horizon, the zenith colour above it,
    // curved so the change crowds towards the horizon the way a real sky's does.
    var colour = mix(params.horizon.rgb, params.zenith.rgb, pow(above, 0.42));
    colour = mix(colour, params.horizon.rgb * 0.94, saturate(-up * 5.0));

    // Afterglow: the sunset colour, leaning to the sun and dying out within the
    // first twenty degrees or so. It is a band, not a wash — overhead the sky
    // keeps its blue while the west burns.
    let afterglow = saturate(params.dusk.w * toward * exp(-above * 7.5) * 0.95);
    colour = mix(colour, params.dusk.rgb, afterglow);

    // The horizon band: pale by day, warm at dusk, and wider towards the sun.
    let lean = 0.35 + 0.65 * pow(sun_dot, 3.0);
    let band = exp(-above * 11.0) * params.air.x * (0.45 + 0.55 * params.sun.w) * lean;
    colour += mix(params.horizon.rgb, params.sun_colour.rgb, 0.6) * band * 0.5;

    // Sun: a disc of about half a degree, a tight halo and a wide glow.
    let disc = smoothstep(0.999960, 0.999995, sun_dot);
    let halo = pow(sun_dot, 620.0) * 2.2 + pow(sun_dot, 34.0) * 0.16;
    let clear = 1.0 - 0.8 * params.air.y;
    colour += params.sun_colour.rgb * (disc * 22.0 + halo) * params.sun.w * clear;

    // Moon: a smaller, cooler disc with a soft ring, and no phase to draw.
    let moon_dot = max(dot(dir, params.moon.xyz), 0.0);
    let moon_disc = smoothstep(0.999940, 0.999990, moon_dot);
    let moon_glow = pow(moon_dot, 1800.0) * 0.9 + pow(moon_dot, 120.0) * 0.06;
    let moon = vec3<f32>(0.86, 0.90, 1.0);
    colour += moon * (moon_disc * 6.0 + moon_glow) * params.moon.w * clear;

    // Stars: round dots on a fine spherical grid, twinkling, thinning towards
    // the horizon where the air is thickest.
    if (params.zenith.w > 0.01) {
        let p = dir * 240.0;
        let cell = floor(p);
        let offset = fract(p) - 0.5;
        let seed = hash31(cell);
        let bright = step(0.9968, seed);
        let dot = smoothstep(0.30, 0.05, length(offset)) * bright;
        let twinkle = 0.55 + 0.45 * sin(params.cloud_light.w * 1.9 + seed * 61.0);
        let fade = smoothstep(0.02, 0.30, above);
        colour += vec3<f32>(0.92, 0.94, 1.0) * dot * twinkle * fade * params.zenith.w * 2.4;
    }

    // Clouds over the sun and the stars, so they really do pass in front.
    let opacity = params.sun_colour.w;
    let high = cloud_sheet(dir, eye, params.clouds.y, 1.0 / 1900.0, opacity * 0.42, sun_dot);
    let low = cloud_sheet(dir, eye, params.clouds.x, 1.0 / 760.0, opacity * 0.92, sun_dot);
    var cloud_colour = high.colour * high.alpha;
    var cloud_alpha = high.alpha;
    cloud_colour = low.colour * low.alpha + cloud_colour * (1.0 - low.alpha);
    cloud_alpha = low.alpha + cloud_alpha * (1.0 - low.alpha);
    colour = mix(colour, cloud_colour / max(cloud_alpha, 0.0001), cloud_alpha);

    // Fog: the sky itself is swallowed. The veil is thickest at the horizon and
    // thins overhead, which is what a fog bank looks like from inside it.
    let murk = params.haze.w;
    if (murk > 0.001) {
        let veil = murk * (0.35 + 0.55 * exp(-above * 2.5));
        colour = mix(colour, params.haze.rgb, saturate(veil));
    }

    // Sheet lightning. A bolt is not drawn: from underneath, what a storm shows
    // is its own cloud deck lit from inside, brightest where the clouds are
    // thickest, with the clear sky around them taking only the edge of it.
    let flash = params.air.z;
    if (flash > 0.001) {
        let inside = 0.15 + 0.70 * cloud_alpha;
        colour += vec3<f32>(0.46, 0.54, 0.78) * flash * inside;
    }

    return colour;
}

@fragment
fn fragment(in: VertexOutput) -> FragmentOutput {
    let eye = view.world_position.xyz;
    let dir = normalize(in.world_position.xyz - eye);
    var colour = sky_colour(dir, eye);

    // A little noise on the output: a sky this smooth bands on an 8-bit target.
    let grain = hash21(in.position.xy + fract(params.cloud_light.w) * 91.0) - 0.5;
    colour += vec3<f32>(grain) * (1.4 / 255.0);

    var out: FragmentOutput;
    out.color = vec4<f32>(max(colour, vec3<f32>(0.0)), 1.0);
    return out;
}
