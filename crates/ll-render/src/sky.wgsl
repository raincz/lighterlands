// The sky behind a level (Shadoworlds' starfield): a seamless image repeated in screen space at
// the world's pixel scale, turning with the view about the screen centre and drifting slowly
// with the camera (parallax), unlit.

@group(0) @binding(0) var sky: texture_2d<f32>;
@group(0) @binding(1) var samp: sampler;
// [0] xy: drift offset in target pixels, z: target pixels per image pixel (the zoom),
//     w: rotation in radians (screen angle, clockwise positive as on screen)
// [1] xy: screen centre in target pixels
@group(0) @binding(2) var<uniform> u: array<vec4<f32>, 2>;

@vertex
fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    // fullscreen triangle, at the far plane
    let p = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
    return vec4<f32>(p * 2.0 - 1.0, 1.0, 1.0);
}

@fragment
fn fs(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let size = vec2<f32>(textureDimensions(sky));
    // undo the view's rotation: the sky content seen at `pos` sat at R(-a)(pos - centre)
    let a = -u[0].w;
    let d = pos.xy - u[1].xy;
    let r = vec2<f32>(cos(a) * d.x - sin(a) * d.y, sin(a) * d.x + cos(a) * d.y);
    return textureSample(sky, samp, (r - u[0].xy) / (u[0].z * size));
}
