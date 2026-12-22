// SPDX-License-Identifier: AGPL-3.0-or-later
// Shis: Contorno neón PNG; original procedural GPU effect.
struct Params { padding: f32, amount: f32, width: f32, glow: f32, tint: f32 }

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
    let delta = vec2<f32>(params.width * max(min(frame.size.x, frame.size.y) / 720.0, 0.6)) / max(frame.size, vec2<f32>(1.0));
    var near_alpha = c.a;
    var far_alpha = 0.0;
    for (var i = 0; i < 8; i++) {
        let a = f32(i) * 0.785398163;
        let tap = vec2<f32>(cos(a), sin(a));
        near_alpha = max(near_alpha, shis_mask(uv + tap * delta));
        far_alpha += shis_mask(uv + tap * delta * 2.5) / 8.0;
    }
    let rim = near_alpha * params.amount * 0.01;
    let halo = far_alpha * params.glow * 0.006 * params.amount * 0.01;
    let opacity = clamp(max(rim, halo), 0.0, 1.0);
    let tint = mix(vec3<f32>(0.03, 0.70, 1.0), vec3<f32>(1.0, 0.16, 0.56), params.tint * 0.01);
    let rgb = c.rgb + tint * opacity * (1.0 - c.a);
    let alpha = c.a + opacity * (1.0 - c.a);
    return vec4<f32>(rgb / max(alpha, 1e-6), alpha);
}
