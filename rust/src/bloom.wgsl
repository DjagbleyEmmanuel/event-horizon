// Downsample + blur the main frame into a 1/8-size bloom texture.
@group(0) @binding(0) var src: texture_2d<f32>;
@group(0) @binding(1) var samp: sampler;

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
    let dims = vec2<f32>(textureDimensions(src));
    let uv = pos.xy / dims;
    let px = 1.0 / dims;
    var c = vec3<f32>(0.0);
    var wsum = 0.0;
    for (var y: i32 = -2; y <= 2; y = y + 1) {
        for (var x: i32 = -2; x <= 2; x = x + 1) {
            let o = vec2<f32>(f32(x), f32(y));
            let w = exp(-dot(o, o) / 4.0);
            c = c + textureSample(src, samp, uv + o * px * 2.0).rgb * w;
            wsum = wsum + w;
        }
    }
    return vec4<f32>(c / wsum, 1.0);
}
