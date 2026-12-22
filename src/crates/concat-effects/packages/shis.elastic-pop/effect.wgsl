// SPDX-License-Identifier: AGPL-3.0-or-later
// Shis: Entrada elástica; original procedural GPU effect.
struct Params { amount: f32, duration: f32, bounce: f32, start_size: f32, fade: f32 }

fn effect(uv: vec2<f32>) -> vec4<f32> {
    let t = clamp(frame.clip_time / max(params.duration, 0.1), 0.0, 1.0);
    let a = params.amount * 0.01;
    if (t >= 1.0 || a <= 0.0) { return sample(uv); }
    let ease = 1.0 - pow(1.0 - t, 3.0);
    let bounce = sin(t * 12.566371) * pow(1.0 - t, 2.0) * params.bounce * 0.003 * sin(t * 3.14159265);
    let base = mix(params.start_size * 0.01, 1.0, ease) + bounce;
    let scale = vec2<f32>(mix(1.0, base * (1.0 + bounce), a), mix(1.0, base * (1.0 - bounce * 0.65), a));
    let p = (uv - vec2<f32>(0.5)) / max(scale, vec2<f32>(0.05)) + vec2<f32>(0.5);
    if (any(p < vec2<f32>(0.0)) || any(p > vec2<f32>(1.0))) { return vec4<f32>(0.0); }
    let c = sample(p);
    let opacity = mix(1.0, smoothstep(0.0, 0.3, t), a * params.fade * 0.01);
    return vec4<f32>(c.rgb, c.a * opacity);
}
