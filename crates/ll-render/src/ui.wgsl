// Screen-space UI overlay: one panel image drawn at an integer scale, nearest-sampled, and
// optionally a backdrop around it at screen resolution (`Backdrop`, ui.rs).

// r: the panel's top-left and size in target pixels; screen: the target's size and (z) the
// whole panel's opacity; solid, fade: the backdrop's reach beyond each side (left, top,
// right, bottom) in target pixels, at full alpha and then fading out; colour: the backdrop's
// (linear) colour and alpha (0: none).
struct U { r: vec4<f32>, screen: vec4<f32>, solid: vec4<f32>, fade: vec4<f32>, colour: vec4<f32> };

@group(0) @binding(0) var img: texture_2d<f32>;
@group(0) @binding(1) var<uniform> u: U;

struct Out {
    @builtin(position) pos: vec4<f32>,
    // the panel's coordinates: 0..1 across it, beyond on the backdrop
    @location(0) local: vec2<f32>,
};

@vertex
fn vs(@builtin(vertex_index) i: u32) -> Out {
    var corners = array<vec2<f32>, 6>(
        vec2<f32>(0.0, 0.0), vec2<f32>(1.0, 0.0), vec2<f32>(1.0, 1.0),
        vec2<f32>(0.0, 0.0), vec2<f32>(1.0, 1.0), vec2<f32>(0.0, 1.0));
    let c = corners[i];
    // the quad covers the backdrop too (no backdrop: exactly the panel, local = c)
    let lo = u.solid.xy + u.fade.xy;
    let span = u.r.zw + lo + u.solid.zw + u.fade.zw;
    let px = u.r.xy - lo + c * span;
    var o: Out;
    o.pos = vec4<f32>(px.x / u.screen.x * 2.0 - 1.0, 1.0 - px.y / u.screen.y * 2.0, 0.0, 1.0);
    o.local = (c * span - lo) / u.r.zw;
    return o;
}

@fragment
fn fs(v: Out) -> @location(0) vec4<f32> {
    let on = all(v.local >= vec2<f32>(0.0)) && all(v.local < vec2<f32>(1.0));
    if (on || u.colour.a <= 0.0) {
        let size = vec2<f32>(textureDimensions(img));
        let ip = vec2<i32>(clamp(v.local * size, vec2<f32>(0.0), size - 1.0));
        let c = textureLoad(img, ip, 0);
        if (c.a <= 0.0) {
            discard;
        }
        return vec4<f32>(encode(c.rgb), c.a * u.screen.z);
    }
    // the backdrop: how far past its solid part, in fade widths, per axis
    let p = v.local * u.r.zw;
    let before = (-p - u.solid.xy) / max(u.fade.xy, vec2<f32>(1e-4));
    let after = (p - u.r.zw - u.solid.zw) / max(u.fade.zw, vec2<f32>(1e-4));
    let t = length(max(max(before, after), vec2<f32>(0.0)));
    let a = u.colour.a * u.screen.z * (1.0 - smoothstep(0.0, 1.0, t));
    if (a <= 0.0) {
        discard;
    }
    return vec4<f32>(encode(u.colour.rgb), a);
}

// Linear light to sRGB: the target is viewed without its sRGB suffix, so the blend runs in
// gamma space, as the art is seen (ui.rs, `gamma_view`).
fn encode(c: vec3<f32>) -> vec3<f32> {
    let lo = c * 12.92;
    let hi = 1.055 * pow(max(c, vec3<f32>(0.0)), vec3<f32>(1.0 / 2.4)) - 0.055;
    return select(hi, lo, c <= vec3<f32>(0.0031308));
}
