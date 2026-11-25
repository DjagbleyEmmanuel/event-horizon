// Present pass: main image + additive bloom, converted to the surface's colour space.
@group(0) @binding(0) var main_tex: texture_2d<f32>;
@group(0) @binding(1) var bloom_tex: texture_2d<f32>;
@group(0) @binding(2) var samp: sampler;
@group(0) @binding(3) var<uniform> p: vec4<f32>; // x = bloom, y = target is sRGB

@vertex
fn vs_main(@builtin(vertex_index) vi: u32) -> @builtin(position) vec4<f32> {
    var pts = array<vec2<f32>, 3>(
        vec2<f32>(-1.0, -1.0),
        vec2<f32>(3.0, -1.0),
        vec2<f32>(-1.0, 3.0),
    );
    return vec4<f32>(pts[vi], 0.0, 1.0);
}

@fragment
fn fs_main(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let dims = vec2<f32>(textureDimensions(main_tex));
    let uv = pos.xy / dims;
    var c = textureSample(main_tex, samp, uv).rgb;
    let b = textureSample(bloom_tex, samp, uv).rgb;
    c = c + b * p.x;
    if (p.y > 0.5) {
        c = pow(max(c, vec3<f32>(0.0)), vec3<f32>(2.2));
    }
    return vec4<f32>(c, 1.0);
}
