import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
    mesh_view_bindings::view,
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{alpha_discard, apply_pbr_lighting, main_pass_post_lighting_processing},
};

struct TerrainParams {
    half: f32,
    blend_width: f32,
    cells: f32,
    c1: u32,
    fog_top: f32,
    fog_strength: f32,
    // How much snow lies on the ground, 0..1.
    snow: f32,
    pad: f32,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(100)
var ground: texture_2d_array<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(101)
var ground_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(102)
var cell_indices: texture_2d<u32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(103)
var cell_flags: texture_2d<u32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(104)
var<uniform> params: TerrainParams;
@group(constants::MATERIAL_BIND_GROUP) @binding(105)
var cell_colours: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(106)
var cell_colour_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(107)
var<uniform> fog_colour: vec4<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(108)
var<uniform> snow_colour: vec4<f32>;
// xy = metres the cloud field has drifted, z = how strongly it shadows.
@group(constants::MATERIAL_BIND_GROUP) @binding(109)
var<uniform> cloud: vec4<f32>;

// ---------------------------------------------------------------- noise
//
// The cloud shadows and the snow's broken edges need a field, and a ground
// shader cannot sample the sky's: this is the same value noise the dome uses,
// at the scale of a hillside rather than a cloud sheet.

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

fn fbm2(p: vec2<f32>) -> f32 {
    var value = 0.0;
    var amplitude = 0.5;
    var q = p;
    for (var i = 0; i < 4; i++) {
        value += amplitude * noise2(q);
        q = mat2x2<f32>(1.6, 1.2, -1.2, 1.6) * q + vec2<f32>(17.3, 9.7);
        amplitude *= 0.5;
    }
    return value;
}

// One map cell is 2 m, the size `terrain.rs` lays the mesh out at. This constant
// used to say 4, from before the height scale was worked out: the shader then
// sampled the per-cell index map on a grid twice the size of the mesh, so every
// cell's ground texture landed in the wrong place and the colour patchwork that
// followed printed the cell grid on the hillside as visible seams.
const CELL_SIZE: f32 = 2.0;
// Half of a diagonal blend band in (x + y) units. The diagonal gets a narrower
// band than cell edges so the two textures stay readable inside a cell.
const DIAGONAL_HALF_SPAN: f32 = 0.0883883;
// Valley mist is invisible up close and fully built up this far out.
const MIST_START: f32 = 45.0;
const MIST_FAR: f32 = 420.0;

fn clamped_cell(cell: vec2<i32>) -> vec2<i32> {
    let limit = i32(params.cells) - 1;
    return clamp(cell, vec2<i32>(0), vec2<i32>(limit));
}

fn cell_indices_at(cell: vec2<i32>) -> vec4<u32> {
    return textureLoad(cell_indices, clamped_cell(cell), 0);
}

fn cell_flags_at(cell: vec2<i32>) -> u32 {
    let value = textureLoad(cell_flags, clamped_cell(cell), 0);
    return value.x | (value.y << 8u);
}

fn texture_pair(data: vec4<u32>) -> vec2<u32> {
    return vec2<u32>(
        data.x | (data.y << 8u),
        data.z | (data.w << 8u),
    );
}

/// Quarter-turn the sampling UV around the world origin. Because the ground
/// texture repeats every cell, this is the same as sampling a pre-rotated
/// image, but uses one array layer per texture instead of four.
fn rotate_uv(uv: vec2<f32>, rotation: u32) -> vec2<f32> {
    let turns = rotation & 3u;
    if turns == 0u {
        return uv;
    }
    if turns == 1u {
        return vec2<f32>(-uv.y, uv.x);
    }
    if turns == 2u {
        return -uv;
    }
    return vec2<f32>(uv.y, -uv.x);
}

fn sample_texture(base: u32, rotation: u32, uv: vec2<f32>) -> vec3<f32> {
    return textureSample(
        ground,
        ground_sampler,
        rotate_uv(uv, rotation),
        i32(base),
    ).rgb;
}

/// Colour of one cell at a world-space sample point. `local` is the point in
/// cell coordinates and may lie outside 0..1 when sampling an edge neighbour.
/// Carnivores 1 cells are split along the b-c diagonal and crossfade across it.
fn cell_colour(
    data: vec4<u32>,
    flags: u32,
    local: vec2<f32>,
    uv: vec2<f32>,
) -> vec3<f32> {
    let pair = texture_pair(data);
    let rotation = flags & 3u;

    if params.c1 == 0u {
        return sample_texture(pair.x, rotation, uv);
    }

    // Without the reverse flag the lower triangle is the first texture; with
    // it the two textures swap triangle sides. This matches the original mesh.
    let reverse = (flags & 0x40u) != 0u;
    let primary = select(pair.x, pair.y, reverse);
    let secondary = select(pair.y, pair.x, reverse);
    let a = sample_texture(primary, rotation, uv);
    let b = sample_texture(secondary, rotation, uv);

    let split = local.x + local.y;
    // Keep the diagonal transition 1.5 m wide even when cell edges use a
    // wider snow/dirt fade, so both textures stay readable inside a cell.
    let half_span = min(params.blend_width, 3.0) * DIAGONAL_HALF_SPAN;
    if half_span <= 0.0001 {
        return select(a, b, split >= 1.0);
    }
    let t = clamp((split - 1.0) / (2.0 * half_span) + 0.5, 0.0, 1.0);
    return mix(a, b, t);
}

fn cells_match(a: vec4<u32>, a_flags: u32, b: vec4<u32>, b_flags: u32) -> bool {
    let a_pair = texture_pair(a);
    let b_pair = texture_pair(b);
    var same = a_pair.x == b_pair.x && a_pair.y == b_pair.y;
    // A different quarter turn has a different pattern, so crossfade it too.
    if ((a_flags ^ b_flags) & 3u) != 0u {
        same = false;
    }
    if params.c1 != 0u && ((a_flags ^ b_flags) & 0x40u) != 0u {
        same = false;
    }
    return same;
}

/// Carnivores 1 packs two textures into each cell, so keep its edge blend
/// narrow; the other games can afford a wider snow/dirt fade.
fn edge_blend_width() -> f32 {
    if params.c1 != 0u {
        return min(params.blend_width, 2.0);
    }
    // Under a third of a cell: enough to hide the line where one texture meets
    // another, short enough that a cell is still its own texture.
    return min(params.blend_width, 0.6);
}

@fragment
fn fragment(
    in: VertexOutput,
    @builtin(front_facing) is_front: bool,
) -> FragmentOutput {
    let world = in.world_position.xz;
    let cell_space = (world + vec2<f32>(params.half)) / CELL_SIZE;
    let cell = vec2<i32>(floor(cell_space));
    let local = fract(cell_space);

    let own_data = cell_indices_at(cell);
    let own_flags = cell_flags_at(cell);
    var colour = cell_colour(own_data, own_flags, local, cell_space);
    var total = 1.0;

    // A cell whose neighbour carries a different ground texture fades into it
    // over a short band on the shared edge. Meeting on a hard line is what made
    // a run of one texture along a hillside read as a patchwork of rectangles;
    // the band is narrow enough that each cell still reads as its own texture.
    var directions = array<vec2<i32>, 4>(
        vec2<i32>(-1, 0),
        vec2<i32>(1, 0),
        vec2<i32>(0, -1),
        vec2<i32>(0, 1),
    );
    var distances = array<f32, 4>(
        local.x,
        1.0 - local.x,
        local.y,
        1.0 - local.y,
    );

    for (var index = 0u; index < 4u; index = index + 1u) {
        let neighbour = cell + directions[index];
        let neighbour_data = cell_indices_at(neighbour);
        let neighbour_flags = cell_flags_at(neighbour);
        let distance = distances[index] * CELL_SIZE;
        let edge_width = edge_blend_width();
        if distance < edge_width
            && !cells_match(own_data, own_flags, neighbour_data, neighbour_flags)
        {
            let step = vec2<f32>(
                f32(directions[index].x),
                f32(directions[index].y),
            );
            // The point expressed in the neighbour's own cell coordinates.
            let neighbour_local = local - step;
            let neighbour_colour = cell_colour(
                neighbour_data,
                neighbour_flags,
                neighbour_local,
                cell_space,
            );
            let weight = 1.0 - distance / edge_width;
            colour += neighbour_colour * weight;
            total += weight;
        }
    }
    colour = colour / total;

    if params.c1 == 0u {
        // The later games have one texture per cell. A low mip of the per-cell
        // colour map is a blur over many cells, so the snow line transitions
        // over tens of metres. Multiplying the local texture detail by the
        // ratio of wide colour to near colour keeps the ground pattern.
        //
        // The wide mip is a blur over a hundred metres; the local one is a blur
        // over a couple of cells. Dividing one by the other fades the detail
        // toward the wide colour without stepping at a cell edge. Reading the
        // base level as the local average instead multiplied every cell by
        // whatever texture it happened to carry, which drew the cell grid as
        // flat squares of lighter and darker ground.
        let wide_uv = cell_space / params.cells;
        let near_average = textureSampleLevel(
            cell_colours,
            cell_colour_sampler,
            wide_uv,
            1.0,
        ).rgb;
        let wide_average = textureSampleLevel(
            cell_colours,
            cell_colour_sampler,
            wide_uv,
            3.0,
        ).rgb;
        let ratio = clamp(
            wide_average / max(near_average, vec3<f32>(0.02)),
            vec3<f32>(0.35),
            vec3<f32>(2.2),
        );
        colour = colour * ratio;
    }

    // Snow settles on whatever faces the sky, thicker where the fall is
    // heavier and broken up by the ground's own bumps so it is not a flat wash.
    // An Ice Age island keeps some all hunt; a temperate one never does.
    if (params.snow > 0.001) {
        let up = saturate(in.world_normal.y);
        let grain = 0.6 * noise2(in.world_position.xz * 0.09)
            + 0.4 * noise2(in.world_position.xz * 0.37 + vec2<f32>(3.1, 1.7));
        let settle = clamp(
            params.snow * smoothstep(0.25, 0.72, up) * (0.55 + 0.45 * grain),
            0.0,
            1.0,
        );
        colour = mix(colour, snow_colour.rgb, settle);
    }

    // Cloud shadows: the field the dome draws its clouds with, sampled on the
    // ground and drifting with them. Under a front the island goes dappled.
    if (cloud.z > 0.001) {
        let p = (in.world_position.xz + cloud.xy) * 0.0024;
        let shade = smoothstep(0.46, 0.74, fbm2(p)) * cloud.z;
        colour *= 1.0 - shade * 0.45;
    }

    var pbr_input = pbr_input_from_standard_material(in, is_front);
    pbr_input.material.base_color = vec4<f32>(colour * in.color.rgb, 1.0);
    pbr_input.material.base_color = alpha_discard(
        pbr_input.material.flags,
        pbr_input.material.alpha_cutoff,
        pbr_input.material.base_color,
    );

    var out: FragmentOutput;
    out.color = apply_pbr_lighting(pbr_input);
    out.color = main_pass_post_lighting_processing(pbr_input, out.color);

    // Air pools in the low ground: the closer to sea level, the thicker the
    // mist, and it only builds up with distance so the ground at your feet
    // stays clear. Distance fog is Bevy's, applied on top of this.
    let to_view = view.world_position - in.world_position.xyz;
    let depth_ramp = saturate((length(to_view) - MIST_START) / MIST_FAR);
    let height_mist = 1.0 - saturate(in.world_position.y / max(params.fog_top, 0.001));
    let mist = saturate(height_mist * height_mist * params.fog_strength * depth_ramp);
    out.color = vec4<f32>(mix(out.color.rgb, fog_colour.rgb, mist), out.color.a);
    return out;
}
