// SPDX-License-Identifier: AGPL-3.0-or-later
// Shis: Foco cinematográfico; original procedural GPU effect.
struct Params { amount: f32, x: f32, y: f32, radius: f32, softness: f32, desaturate: f32 }

fn effect(uv: vec2<f32>) -> vec4<f32> {
    let c = sample(uv);
    let aspect = frame.size.x / max(frame.size.y, 1.0);
    let q = (uv - vec2<f32>(params.x, params.y) * 0.01) * vec2<f32>(aspect, 1.0) / max(1.0, aspect);
    let r = params.radius * 0.007;
    let fade = max(0.015, r * params.softness * 0.01);
    let edge = smoothstep(r, r + fade, length(q));
    let w = edge * params.amount * 0.01;
    let gray = vec3<f32>(luma(c.rgb));
    let rgb = mix(c.rgb, mix(c.rgb, gray, params.desaturate * 0.01) * 0.30, w);
    return vec4<f32>(rgb, c.a);
}
