// Box-filter downsample for supersampling: averages factor×factor source texels per pixel.
// Texel values are linear (sRGB views decode on load, encode on store), so this averages light.

@group(0) @binding(0) var src: texture_2d<f32>;
@group(0) @binding(1) var<uniform> factor: vec4<u32>;

@vertex
fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    // fullscreen triangle
    let p = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
    return vec4<f32>(p * 2.0 - 1.0, 0.0, 1.0);
}

@fragment
fn fs(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let s = factor.x;
    let base = vec2<u32>(pos.xy) * s;
    var c = vec4<f32>(0.0);
    for (var y = 0u; y < s; y = y + 1u) {
        for (var x = 0u; x < s; x = x + 1u) {
            c = c + textureLoad(src, vec2<i32>(base + vec2<u32>(x, y)), 0);
        }
    }
    return c / f32(s * s);
}
