// SPDX-License-Identifier: AGPL-3.0-or-later
// Shis: Sombra flotante PNG; original procedural GPU effect.
struct Params { padding: f32, amount: f32, offset_x: f32, offset_y: f32, radius: f32, tint: f32 }

fn shis_padded(uv: vec2<f32>) -> vec2<f32> {
    return (uv - vec2<f32>(0.5)) / max(1.0 - params.padding * 0.02, 0.5) + vec2<f32>(0.5);
}
fn shis_layer(uv: vec2<f32>) -> vec4<f32> {
    let p = shis_padded(uv);
    if (any(p < vec2<f32>(0.0)) || any(p > vec2<f32>(1.0))) { return vec4<f32>(0.0); }
    return sample_premultiplied(p);
}
fn shis_mask(uv: vec2<f32>) -> f32 {
    let p = shis_padded(uv);
    if (any(p < vec2<f32>(0.0)) || any(p > vec2<f32>(1.0))) { return 0.0; }
    return sample(p).a;
}
fn effect(uv: vec2<f32>) -> vec4<f32> {
    let c = shis_layer(uv);
    let px = vec2<f32>(max(min(frame.size.x, frame.size.y) / 720.0, 0.6)) / max(frame.size, vec2<f32>(1.0));
    let p = uv - vec2<f32>(params.offset_x, params.offset_y) * px;
    var accum = shis_mask(p) * 2.0;
    for (var i = 0; i < 8; i++) {
        let a = f32(i) * 0.785398163;
        accum += shis_mask(p + vec2<f32>(cos(a), sin(a)) * px * params.radius);
    }
    let s = accum * 0.1 * params.amount * 0.01 * (1.0 - c.a);
    let tint = mix(vec3<f32>(0.006, 0.008, 0.016), vec3<f32>(0.11, 0.025, 0.006), params.tint * 0.01);
    let alpha = c.a + s;
    return vec4<f32>((c.rgb + tint * s) / max(alpha, 1e-6), alpha);
}
