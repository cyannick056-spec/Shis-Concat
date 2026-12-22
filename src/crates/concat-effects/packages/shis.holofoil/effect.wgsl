// SPDX-License-Identifier: AGPL-3.0-or-later
// Shis: Lámina holográfica; original procedural GPU effect.
struct Params { amount: f32, speed: f32, angle: f32, bands: f32, shine: f32 }

fn effect(uv: vec2<f32>) -> vec4<f32> {
    let c = sample(uv);
    let a = params.angle * 0.017453293;
    let pos = dot(uv - vec2<f32>(0.5), vec2<f32>(cos(a), sin(a)));
    let phase = 6.2831853 * (pos * params.bands - frame.time * params.speed * 0.2 + 0.09 * sin(uv.y * 9.0));
    let hue = vec3<f32>(0.55) + 0.45 * cos(vec3<f32>(phase, phase + 2.0944, phase + 4.1888));
    let spec = pow(0.5 + 0.5 * sin(phase * 1.5 + 0.4), 12.0) * params.shine * 0.01;
    let foil = mix(c.rgb, c.rgb * 0.68 + hue * 0.40, 0.8) + vec3<f32>(spec * 0.42);
    return vec4<f32>(mix(c.rgb, foil, params.amount * 0.01), c.a);
}
