// SPDX-License-Identifier: AGPL-3.0-or-later
// Shis: Líneas de velocidad manga; original procedural GPU effect.
struct Params { amount: f32, x: f32, y: f32, density: f32, speed: f32, reach: f32, tint: f32 }

fn effect(uv: vec2<f32>) -> vec4<f32> {
    let c = sample(uv);
    let q = (uv - vec2<f32>(params.x, params.y) * 0.01) * vec2<f32>(frame.size.x / max(frame.size.y, 1.0), 1.0);
    let r = length(q);
    let angle = atan2(q.y, q.x) / 6.2831853 + 0.5;
    let t = frame.time * params.speed;
    let lane = angle * floor(params.density);
    let id = floor(lane);
    let seed = hash(vec2<f32>(id, 3.0), 21.0);
    let line = 1.0 - smoothstep(0.035, 0.14 + seed * 0.10, abs(fract(lane) - 0.5));
    let start = 0.60 - params.reach * 0.004 + seed * 0.21;
    let streak = smoothstep(start, start + 0.08, r) * (0.55 + 0.45 * sin(t * 5.0 + seed * 14.0 + r * 24.0));
    let tint = mix(vec3<f32>(0.85, 0.96, 1.0), vec3<f32>(1.0, 0.69, 0.26), params.tint * 0.01);
    return vec4<f32>(mix(c.rgb, tint, line * streak * params.amount * 0.01), c.a);
}
