// SPDX-License-Identifier: AGPL-3.0-or-later
// Shis: Cómic entintado; original procedural GPU effect.
struct Params { amount: f32, ink: f32, levels: f32, width: f32, color: f32 }

fn effect(uv: vec2<f32>) -> vec4<f32> {
    let c = sample(uv);
    let px = vec2<f32>(params.width * max(frame.size.y / 1080.0, 0.6)) / max(frame.size, vec2<f32>(1.0));
    let dx = luma(sample(uv + vec2<f32>(px.x, 0.0)).rgb) - luma(sample(uv - vec2<f32>(px.x, 0.0)).rgb);
    let dy = luma(sample(uv + vec2<f32>(0.0, px.y)).rgb) - luma(sample(uv - vec2<f32>(0.0, px.y)).rgb);
    let edge = smoothstep(0.035, 0.25, length(vec2<f32>(dx, dy))) * params.ink * 0.01;
    let n = max(params.levels - 1.0, 2.0);
    let saturated = mix(vec3<f32>(luma(c.rgb)), c.rgb, 1.0 + params.color * 0.012);
    let q = floor(clamp(saturated, vec3<f32>(0.0), vec3<f32>(1.0)) * n + 0.5) / n;
    let stylized = mix(saturated, q, 0.72) * (1.0 - edge * 0.9);
    return vec4<f32>(mix(c.rgb, stylized, params.amount * 0.01), c.a);
}
