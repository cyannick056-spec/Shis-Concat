// SPDX-License-Identifier: AGPL-3.0-or-later
// Shis: Bokeh flotante; original procedural GPU effect.
struct Params { amount: f32, speed: f32, size: f32, density: f32, tint: f32 }

fn effect(uv: vec2<f32>) -> vec4<f32> {
    let c = sample(uv);
    let asp = vec2<f32>(frame.size.x / max(frame.size.y, 1.0), 1.0);
    let g = (uv * asp + vec2<f32>(0.02, frame.time * params.speed * 0.04)) * params.density;
    let base = floor(g);
    var glow = vec3<f32>(0.0);
    for (var j = -1; j <= 1; j++) {
        for (var i = -1; i <= 1; i++) {
            let cell = base + vec2<f32>(f32(i), f32(j));
            let h = hash(cell, 13.0);
            let center = cell + vec2<f32>(hash(cell, 3.0), hash(cell, 7.0));
            let r = length(g - center) / ((0.06 + params.size * 0.003) * (0.45 + 0.55 * h));
            let disc = (1.0 - smoothstep(0.60, 1.0, r)) * (0.55 + 0.45 * smoothstep(0.45, 0.8, r));
            let color = mix(vec3<f32>(0.35, 0.68, 1.0), vec3<f32>(1.0, 0.60, 0.29), clamp(params.tint * 0.01 + (h - 0.5) * 0.35, 0.0, 1.0));
            glow += color * disc * (0.10 + 0.18 * h);
        }
    }
    let a = clamp(glow * params.amount * 0.01, vec3<f32>(0.0), vec3<f32>(0.9));
    return vec4<f32>(c.rgb + (vec3<f32>(1.0) - clamp(c.rgb, vec3<f32>(0.0), vec3<f32>(1.0))) * a, c.a);
}
