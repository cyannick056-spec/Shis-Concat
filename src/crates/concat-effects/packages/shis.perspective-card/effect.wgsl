// SPDX-License-Identifier: AGPL-3.0-or-later
// Shis: Tarjeta 3D oscilante; original procedural GPU effect.
struct Params { amount: f32, speed: f32, tilt: f32, light: f32, scale: f32 }

fn effect(uv: vec2<f32>) -> vec4<f32> {
    let a = params.amount * 0.01;
    let t = frame.time * params.speed * 6.2831853;
    let turn = sin(t) * params.tilt * 0.017453293 * a;
    let roll = sin(t + 0.7) * 0.045 * a;
    let asp = vec2<f32>(frame.size.x / max(frame.size.y, 1.0), 1.0);
    let q = (uv - vec2<f32>(0.5)) * asp;
    let p = vec2<f32>(q.x * cos(roll) + q.y * sin(roll), q.y * cos(roll) - q.x * sin(roll)) / asp;
    let k = mix(1.0, params.scale * 0.01, a);
    let d = max(cos(turn) + p.x * sin(turn) * 0.75, 0.35);
    let source_uv = vec2<f32>(p.x / (k * d), p.y / k * (1.0 + p.x * sin(turn) * 0.75)) + vec2<f32>(0.5);
    if (any(source_uv < vec2<f32>(0.0)) || any(source_uv > vec2<f32>(1.0))) { return vec4<f32>(0.0); }
    let c = sample(source_uv);
    let sheen = (source_uv.x + source_uv.y * 0.18 - (0.5 + sin(t) * 0.35)) / 0.12;
    let shine = exp(-sheen * sheen);
    return vec4<f32>(c.rgb + vec3<f32>(shine * params.light * 0.004 * a), c.a);
}
