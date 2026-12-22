// SPDX-License-Identifier: AGPL-3.0-or-later
// Shis: Marco de cristal; original procedural GPU effect.
struct Params { amount: f32, width: f32, shine: f32, speed: f32, tint: f32 }

fn effect(uv: vec2<f32>) -> vec4<f32> {
    let c = sample(uv);
    let pixel = max(frame.size, vec2<f32>(1.0));
    let p = min(uv, vec2<f32>(1.0) - uv) * pixel / min(pixel.x, pixel.y);
    let edge = min(p.x, p.y);
    let w = params.width * 0.01;
    let band = 1.0 - smoothstep(w * 0.83, w, edge);
    let l1 = (edge - w * 0.15) / max(w * 0.055, 0.001);
    let l2 = (edge - w * 0.82) / max(w * 0.045, 0.001);
    let line = exp(-l1 * l1) + exp(-l2 * l2);
    let phase = fract(frame.time * params.speed * 0.2);
    let sheen = (uv.x + uv.y - phase * 2.0) / 0.14;
    let sweep = exp(-sheen * sheen) * params.shine * 0.01;
    let tint = mix(vec3<f32>(0.6, 0.84, 1.0), vec3<f32>(1.0, 0.76, 0.4), params.tint * 0.01);
    let lit = mix(c.rgb * (1.0 - band * 0.19), tint, clamp(line * 0.62 + band * (0.13 + sweep * 0.52), 0.0, 1.0));
    return vec4<f32>(mix(c.rgb, lit, params.amount * 0.01), c.a);
}
