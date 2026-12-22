// SPDX-License-Identifier: AGPL-3.0-or-later
// Shis: HUD de objetivo; original procedural GPU effect.
struct Params { amount: f32, x: f32, y: f32, radius: f32, grid: f32, tint: f32 }

fn effect(uv: vec2<f32>) -> vec4<f32> {
    let c = sample(uv);
    let asp = vec2<f32>(frame.size.x / max(frame.size.y, 1.0), 1.0);
    let q = (uv - vec2<f32>(params.x, params.y) * 0.01) * asp;
    let r = params.radius * 0.005;
    let w = max(1.2 / max(frame.size.y, 1.0), 0.0007);
    let p = abs(q);
    let corner = max((1.0 - smoothstep(w, w * 2.0, abs(p.x - r))) * step(r * 0.58, p.y) * step(p.y, r + w), (1.0 - smoothstep(w, w * 2.0, abs(p.y - r))) * step(r * 0.58, p.x) * step(p.x, r + w));
    let cross = (1.0 - smoothstep(w, w * 2.0, min(p.x, p.y))) * (1.0 - smoothstep(r * 0.07, r * 0.10, max(p.x, p.y)));
    let grid = abs(fract(uv * asp * 12.0) - vec2<f32>(0.5));
    let lines = (1.0 - smoothstep(0.009, 0.022, min(grid.x, grid.y))) * params.grid * 0.003;
    let tick = max(max(corner, cross), lines);
    let color = mix(vec3<f32>(0.21, 0.93, 1.0), vec3<f32>(1.0, 0.60, 0.21), params.tint * 0.01);
    return vec4<f32>(mix(c.rgb, color, clamp(tick * params.amount * 0.01, 0.0, 1.0)), c.a);
}
