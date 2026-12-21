// SPDX-License-Identifier: AGPL-3.0-or-later
// Shis: rounded rectangle matte; sample in linear light, preserve alpha.
struct Params {
    radius: f32,
    softness: f32,
}

fn effect(uv: vec2<f32>) -> vec4<f32> {
    let pixel = max(frame.size, vec2<f32>(1.0));
    let radius = clamp(params.radius, 0.0, 50.0) * 0.01 * min(pixel.x, pixel.y);
    let src = sample_premultiplied(uv);
    let straight = src.rgb / max(src.a, 0.00001);
    if (radius <= 0.0) {
        return vec4<f32>(straight, src.a);
    }
    let half_extent = pixel * 0.5;
    let q = abs((uv - vec2<f32>(0.5)) * pixel) - half_extent + vec2<f32>(radius);
    let dist = length(max(q, vec2<f32>(0.0))) + min(max(q.x, q.y), 0.0) - radius;
    let aa = max(0.5, params.softness * min(pixel.x, pixel.y) / 1080.0);
    let matte = 1.0 - smoothstep(-aa, aa, dist);
    return vec4<f32>(straight, src.a * matte);
}
