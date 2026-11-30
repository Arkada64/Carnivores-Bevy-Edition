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

const CELL_SIZE: f32 = 4.0;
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
    return params.blend_width;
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
    var colour = vec3<f32>(0.0);
    var total = 0.0;

    if params.c1 != 0u {
        // Carnivores 1 has two textures per cell; keep its edge transition
        // narrow so the packed ground still reads as distinct textures.
        colour = cell_colour(own_data, own_flags, local, cell_space);
        total = 1.0;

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
    } else {
        // The other games have one texture per cell. A low mip of the per-cell
        // colour map is a blur over many cells, so the snow line transitions
        // over tens of metres. Multiplying the local texture detail by the
        // ratio of wide colour to own-cell colour keeps the ground pattern.
        let detail = cell_colour(own_data, own_flags, local, cell_space);
        let own_average = textureLoad(cell_colours, clamped_cell(cell), 0).rgb;
        let wide_uv = cell_space / params.cells;
        let wide_average = textureSampleLevel(
            cell_colours,
            cell_colour_sampler,
            wide_uv,
            3.0,
        ).rgb;
        let ratio = clamp(
            wide_average / max(own_average, vec3<f32>(0.02)),
            vec3<f32>(0.25),
            vec3<f32>(2.5),
        );
        colour = detail * ratio;
        total = 1.0;
    }
    colour = colour / total;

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
