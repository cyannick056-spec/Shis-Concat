// SPDX-License-Identifier: AGPL-3.0-or-later
// Shis: Enfoque miniatura; original procedural GPU effect.
struct Params { amount: f32, position: f32, width: f32, angle: f32, radius: f32 }

fn effect(uv: vec2<f32>) -> vec4<f32> {
    let c = sample_premultiplied(uv);
    let a = params.angle * 0.017453293;
    let q = (uv - vec2<f32>(0.5, params.position * 0.01)) * vec2<f32>(frame.size.x / max(frame.size.y, 1.0), 1.0);
    let d = abs(dot(q, vec2<f32>(sin(a), cos(a))));
    let fade = smoothstep(params.width * 0.005, params.width * 0.005 + 0.28, d) * params.amount * 0.01;
    let r = params.radius * fade * max(frame.size.y / 1080.0, 0.6);
    let delta = vec2<f32>(r) / max(frame.size, vec2<f32>(1.0));
    var sum = c * 4.0;
    for (var i = 0; i < 8; i++) {
        let t = f32(i) * 0.785398163;
        let tap = vec2<f32>(cos(t), sin(t));
        sum += sample_premultiplied(uv + tap * delta);
        sum += sample_premultiplied(uv + tap * delta * 0.45) * 1.5;
    }
    let mean = sum / 24.0;
    let out = mix(c, mean, fade);
    return vec4<f32>(out.rgb / max(out.a, 1e-6), out.a);
}
