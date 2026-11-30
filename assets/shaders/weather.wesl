// Precipitation.
//
// A quad held in front of the eye draws the falling weather in screen space:
// slanted rain streaks in cells that scroll with the wind, or drifting flakes
// that sway as they fall. Both fade in with the weather's intensity, so the
// same overlay covers a drizzle and a blizzard.

import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
    mesh_view_bindings::view,
};

struct WeatherParams {
    // x = seconds, y = rain, z = snow, w = aspect.
    clock: vec4<f32>,
    // x = wind across the view, y = wind along it, zw free.
    wind: vec4<f32>,
    // rgb = streak colour, w = 1 while the overlay is in use.
    tint: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(130)
var<uniform> params: WeatherParams;

fn hash21(p: vec2<f32>) -> f32 {
    return fract(sin(dot(p, vec2<f32>(12.9898, 78.233))) * 43758.5453);
}

@fragment
fn fragment(in: VertexOutput) -> FragmentOutput {
    let uv = in.uv;
    let time = params.clock.x;
    let aspect = max(params.clock.w, 0.5);
    var alpha = 0.0;

    // Rain: three layers of near-vertical streaks, slanted by the wind.
    if (params.clock.y > 0.01) {
        let slant = params.wind.x * 0.12;
        for (var layer = 0; layer < 3; layer++) {
            let scale = 26.0 + 18.0 * f32(layer);
            let speed = 3.2 + 1.4 * f32(layer);
            let cell = vec2<f32>(
                uv.x * scale * aspect + uv.y * slant * scale,
                uv.y * scale + time * speed,
            );
            let id = floor(cell);
            let f = fract(cell);
            let pick = hash21(id + f32(layer) * 17.0);
            if (pick > 0.82) {
                let column = 0.25 + 0.5 * hash21(id + 3.0);
                let streak = smoothstep(0.09, 0.0, abs(f.x - column))
                    * smoothstep(0.0, 0.12, f.y)
                    * smoothstep(1.0, 0.55, f.y);
                alpha += streak * 0.42 * params.clock.y;
            }
        }
    }

    // Snow: three layers of flakes that sway and fall slowly.
    if (params.clock.z > 0.01) {
        for (var layer = 0; layer < 3; layer++) {
            let scale = 46.0 + 26.0 * f32(layer);
            let speed = 0.55 + 0.3 * f32(layer);
            let sway = vec2<f32>(
                sin(time * 0.6 + f32(layer) * 2.1) * 0.35,
                sin(time * 0.9 + f32(layer) * 1.3) * 0.15,
            );
            let cell = vec2<f32>(
                uv.x * scale * aspect + params.wind.x * 0.6,
                uv.y * scale + time * speed,
            ) + sway;
            let id = floor(cell);
            let f = fract(cell) - 0.5;
            let pick = hash21(id + f32(layer) * 29.0);
            if (pick > 0.76) {
                let radius = 0.16 + 0.16 * hash21(id + 5.0);
                alpha += smoothstep(radius, 0.0, length(f) * 1.6) * 0.5 * params.clock.z;
            }
        }
    }

    var colour = params.tint.rgb;
    // Rim of the eye: let the weather thin out towards the edges of the frame.
    let edge = smoothstep(0.75, 0.35, length(uv - vec2<f32>(0.5)) * 1.4);
    alpha *= mix(0.65, 1.0, edge);

    var out: FragmentOutput;
    out.color = vec4<f32>(colour, saturate(alpha));
    return out;
}
