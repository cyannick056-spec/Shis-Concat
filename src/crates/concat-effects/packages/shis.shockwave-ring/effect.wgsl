// SPDX-License-Identifier: AGPL-3.0-or-later
// Shis: Onda de choque; original procedural GPU effect.
struct Params { amount: f32, x: f32, y: f32, duration: f32, distortion: f32, tint: f32 }

fn effect(uv: vec2<f32>) -> vec4<f32> {
    let t = clamp(frame.clip_time / max(params.duration, 0.1), 0.0, 1.0);
    let origin = vec2<f32>(params.x, params.y) * 0.01;
    let asp = vec2<f32>(frame.size.x / max(frame.size.y, 1.0), 1.0);
    let q = (uv - origin) * asp;
    let r = length(q);
    let radius = 0.04 + t * max(asp.x, 1.0) * 0.92;
    let d = r - radius;
    let fade = (1.0 - t) * smoothstep(0.0, 0.06, t);
    let crest = exp(-d * d / 0.00033);
    let wave = exp(-d * d / 0.004) * sin(d * 110.0);
    let shift = q / max(r, 0.001) / asp * wave * fade * params.distortion * 0.00045;
    let c = sample(clamp(uv - shift, vec2<f32>(0.0), vec2<f32>(1.0)));
    let tint = mix(vec3<f32>(0.37, 0.85, 1.0), vec3<f32>(1.0, 0.56, 0.16), params.tint * 0.01);
    return vec4<f32>(mix(c.rgb, tint, crest * fade * params.amount * 0.01), c.a);
}
