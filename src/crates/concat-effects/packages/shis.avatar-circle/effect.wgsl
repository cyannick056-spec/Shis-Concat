// SPDX-License-Identifier: AGPL-3.0-or-later
// Shis: Avatar circular; original procedural GPU effect.
struct Params { x: f32, y: f32, radius: f32, softness: f32, border: f32, tint: f32 }

fn effect(uv: vec2<f32>) -> vec4<f32> {
    let c = sample(uv);
    let pixel = max(frame.size, vec2<f32>(1.0));
    let k = min(pixel.x, pixel.y);
    let p = (uv - vec2<f32>(params.x, params.y) * 0.01) * pixel;
    let radius = k * params.radius * 0.01;
    let d = length(p) - radius;
    let aa = max(0.65, params.softness * max(k / 720.0, 0.6));
    let matte = 1.0 - smoothstep(-aa, aa, d);
    let border = params.border * max(k / 720.0, 0.6);
    let band = smoothstep(-border - aa, -border + aa, d) * select(0.0, 1.0, border > 0.0);
    let color = mix(vec3<f32>(0.75, 0.92, 1.0), vec3<f32>(1.0, 0.72, 0.36), params.tint * 0.01);
    return vec4<f32>(mix(c.rgb, color, band), c.a * matte);
}
