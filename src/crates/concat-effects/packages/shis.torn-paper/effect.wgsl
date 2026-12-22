// SPDX-License-Identifier: AGPL-3.0-or-later
// Shis: Borde de papel rasgado; original procedural GPU effect.
struct Params { depth: f32, frequency: f32, border: f32, warmth: f32 }

fn shis_tear(t: f32, seed: f32) -> f32 {
    let f = params.frequency;
    return 0.48 + 0.24 * sin(t * f * 6.2831853 + seed) + 0.16 * sin(t * f * 13.5 + seed * 2.1) + 0.08 * sin(t * f * 31.8 + seed * 0.7);
}
fn effect(uv: vec2<f32>) -> vec4<f32> {
    let c = sample(uv);
    let pixel = max(frame.size, vec2<f32>(1.0));
    let k = min(pixel.x, pixel.y);
    let d = params.depth * 0.01;
    let left = uv.x * pixel.x / k - d * shis_tear(uv.y, 2.0);
    let right = (1.0 - uv.x) * pixel.x / k - d * shis_tear(uv.y, 6.0);
    let top = uv.y * pixel.y / k - d * shis_tear(uv.x, 9.0);
    let bottom = (1.0 - uv.y) * pixel.y / k - d * shis_tear(uv.x, 11.0);
    let edge = min(min(left, right), min(top, bottom));
    let aa = 1.2 / k;
    let matte = smoothstep(-aa, aa, edge);
    let paper = (1.0 - smoothstep(params.border * 0.008, params.border * 0.01 + aa, edge)) * select(0.0, 1.0, params.border > 0.0);
    let color = mix(vec3<f32>(0.97), vec3<f32>(0.88, 0.74, 0.53), params.warmth * 0.01);
    return vec4<f32>(mix(c.rgb, color, paper), c.a * matte);
}
