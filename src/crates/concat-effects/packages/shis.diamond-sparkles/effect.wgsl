// SPDX-License-Identifier: AGPL-3.0-or-later
// Shis: Destellos de diamante; original procedural GPU effect.
struct Params { amount: f32, speed: f32, density: f32, size: f32, tint: f32 }

fn shis_star(p: vec2<f32>, radius: f32) -> f32 {
    let a = abs(p) / max(radius, 0.001);
    let diamond = pow(a.x, 0.48) + pow(a.y, 0.48);
    return (1.0 - smoothstep(0.68, 1.0, diamond)) + 0.32 * exp(-dot(a, a) * 8.0);
}
fn effect(uv: vec2<f32>) -> vec4<f32> {
    let c = sample(uv);
    let asp = vec2<f32>(frame.size.x / max(frame.size.y, 1.0), 1.0);
    let grid = uv * asp * params.density;
    let base = floor(grid);
    var light = 0.0;
    for (var j = -1; j <= 1; j++) {
        for (var i = -1; i <= 1; i++) {
            let cell = base + vec2<f32>(f32(i), f32(j));
            let h = hash(cell, 12.0);
            let p = cell + vec2<f32>(hash(cell, 7.0), hash(cell, 31.0));
            let pulse = pow(max(0.0, 0.5 + 0.5 * sin(frame.time * params.speed * (1.0 + h) * 2.5 + h * 34.0)), 4.0);
            light += shis_star(grid - p, (0.04 + params.size * 0.0026) * (0.6 + h * 0.4)) * pulse;
        }
    }
    let color = mix(vec3<f32>(0.7, 0.93, 1.0), vec3<f32>(1.0, 0.79, 0.45), params.tint * 0.01);
    return vec4<f32>(mix(c.rgb, color, clamp(light * params.amount * 0.01, 0.0, 1.0)), c.a);
}
