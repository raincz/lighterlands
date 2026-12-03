// Screen-space UI overlay: one panel image drawn at an integer scale, nearest-sampled.

// x, y: top-left in target pixels; z, w: size in target pixels
struct Rect { r: vec4<f32>, screen: vec4<f32> };

@group(0) @binding(0) var img: texture_2d<f32>;
@group(0) @binding(1) var<uniform> u: Rect;

struct Out {
    @builtin(position) pos: vec4<f32>,
    @location(0) local: vec2<f32>,
};

@vertex
fn vs(@builtin(vertex_index) i: u32) -> Out {
    var corners = array<vec2<f32>, 6>(
        vec2<f32>(0.0, 0.0), vec2<f32>(1.0, 0.0), vec2<f32>(1.0, 1.0),
        vec2<f32>(0.0, 0.0), vec2<f32>(1.0, 1.0), vec2<f32>(0.0, 1.0));
    let c = corners[i];
    let px = u.r.xy + c * u.r.zw;
    var o: Out;
    o.pos = vec4<f32>(px.x / u.screen.x * 2.0 - 1.0, 1.0 - px.y / u.screen.y * 2.0, 0.0, 1.0);
    o.local = c;
    return o;
}

@fragment
fn fs(v: Out) -> @location(0) vec4<f32> {
    let size = vec2<f32>(textureDimensions(img));
    let ip = vec2<i32>(clamp(v.local * size, vec2<f32>(0.0), size - 1.0));
    let c = textureLoad(img, ip, 0);
    if (c.a < 0.5) {
        discard;
    }
    return c;
}
