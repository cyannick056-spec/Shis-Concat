// SPDX-License-Identifier: AGPL-3.0-or-later
// Shis: Estela gráfica; original procedural GPU effect.
struct Params { amount: f32, distance: f32, angle: f32, speed: f32, tint: f32 }

fn shis_layer(uv: vec2<f32>) -> vec4<f32> {
    if (any(uv < vec2<f32>(0.0)) || any(uv > vec2<f32>(1.0))) { return vec4<f32>(0.0); }
    return sample_premultiplied(uv);
}
fn effect(uv: vec2<f32>) -> vec4<f32> {
    let c = sample_premultiplied(uv);
    let a = params.angle * 0.017453293;
    let aspect = vec2<f32>(frame.size.x / max(frame.size.y, 1.0), 1.0);
    let offset = vec2<f32>(cos(a), sin(a)) / aspect * params.distance * 0.01 * (0.7 + 0.3 * sin(frame.time * params.speed * 6.2831853));
    let first = shis_layer(uv - offset * 0.55);
    let second = shis_layer(uv - offset);
    let tint = mix(vec3<f32>(0.15, 0.78, 1.0), vec3<f32>(1.0, 0.27, 0.62), params.tint * 0.01);
    let amount = params.amount * 0.01;
    let behind = (first * 0.50 + second * 0.27) * amount * (1.0 - c.a);
    let front = mix(c.rgb, c.rgb * 0.85 + (first.rgb + second.rgb) * tint * 0.15, amount * 0.42 * c.a);
    let alpha = c.a + behind.a;
    let rgb = front + behind.rgb * tint;
    return vec4<f32>(rgb / max(alpha, 1e-6), alpha);
}
