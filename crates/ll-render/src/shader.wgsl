// Lighterlands world renderer.
//
// World units: 1 = one map cell. X = map x, Z = map y, Y = up.

struct Globals {
    view_proj: mat4x4<f32>,
    // xz: horizontal unit vector from focus towards the camera; w: floor edge mode (0–2)
    cam_back: vec4<f32>,
    // xz: horizontal camera-right unit vector
    cam_right: vec4<f32>,
    // x, z: focus point; z: cutaway enabled; w: lighting enabled
    focus: vec4<f32>,
    // x: world units per screen pixel horizontally (1/S), y: vertical (1/(S·cos pitch)),
    // z: the residual light floors and walls never fall below (render.rs `RESIDUAL_LIGHT`;
    // 0 = pitch black), w: time
    params: vec4<f32>,
    // rgb: the base light (render.rs `ambient(World::daylight)`: 0 at night and in
    // dungeons); w: how much the light field adds (1 at night and in dungeons, 0 by day,
    // when every cell is fully lit)
    ambient: vec4<f32>,
    // x: unused; y: level width in cells (floor image mapping); z: 1 = ground around the
    // level (the floor image's last layer); w: light map texels per cell
    light_count: vec4<u32>,
};

@group(0) @binding(0) var<uniform> g: Globals;
@group(0) @binding(1) var samp: sampler;
@group(1) @binding(0) var floor_tex: texture_2d_array<f32>;
@group(1) @binding(1) var wall_tex: texture_2d_array<f32>;
@group(1) @binding(2) var atlas: texture_2d<f32>;
// the sim's light field, light_count.w texels per cell (render.rs `light::lightmap`)
@group(1) @binding(3) var light_map: texture_2d<f32>;
// per cell: bit 0 west edge closed, bit 1 north edge closed (`light::wall_bits`); the
// cutaway (`cut::CutMask`): bit 2 west edge cut, bit 3 north edge cut, bit 4 tall stairs cut
@group(1) @binding(4) var wall_map: texture_2d<u32>;

// A cell's closed edges; off the map everything is closed.
fn cell_walls(c: vec2<i32>) -> u32 {
    let d = vec2<i32>(textureDimensions(wall_map));
    if (any(c < vec2<i32>(0)) || any(c >= d)) {
        return 3u;
    }
    return textureLoad(wall_map, c, 0).r;
}

// One straight step from cell c by s (one of ±x, ±y): is its edge open?
fn straight_open(c: vec2<i32>, s: vec2<i32>) -> bool {
    if (s.x == 1) {
        return (cell_walls(c + vec2<i32>(1, 0)) & 1u) == 0u;
    } else if (s.x == -1) {
        return (cell_walls(c) & 1u) == 0u;
    } else if (s.y == 1) {
        return (cell_walls(c + vec2<i32>(0, 1)) & 2u) == 0u;
    }
    return (cell_walls(c) & 2u) == 0u;
}

// One step from cell c by d (each −1, 0 or 1): the sim's step_open (a diagonal passes if
// either L-shaped path is open).
fn step_open(c: vec2<i32>, d: vec2<i32>) -> bool {
    if (d.x == 0 || d.y == 0) {
        return straight_open(c, d);
    }
    let dx = vec2<i32>(d.x, 0);
    let dy = vec2<i32>(0, d.y);
    return (straight_open(c, dx) && straight_open(c + dx, dy))
        || (straight_open(c, dy) && straight_open(c + dy, dx));
}

// The light field at floor point p (cells), seen from cell `home`: bilinear over the four
// texels around p, keeping only those in `home` or a cell one open step from it, so no
// light crosses a wall (light.rs `sample` is the same on the CPU).
fn field_at(p: vec2<f32>, home: vec2<i32>) -> vec3<f32> {
    let sub = i32(g.light_count.w);
    let t = p * f32(sub) - 0.5;
    let i0 = vec2<i32>(floor(t));
    let f = t - floor(t);
    let dims = vec2<i32>(textureDimensions(light_map));
    var acc = vec3<f32>(0.0);
    var sum = 0.0;
    for (var k = 0; k < 4; k = k + 1) {
        let o = vec2<i32>(k & 1, k >> 1u);
        let ti = i0 + o;
        let wx = select(1.0 - f.x, f.x, o.x == 1);
        let wy = select(1.0 - f.y, f.y, o.y == 1);
        let cell = vec2<i32>(floor(vec2<f32>(ti) / f32(sub)));
        let d = cell - home;
        if (max(abs(d.x), abs(d.y)) > 1) {
            continue;
        }
        if ((d.x != 0 || d.y != 0) && !step_open(home, d)) {
            continue;
        }
        if (all(ti >= vec2<i32>(0)) && all(ti < dims)) {
            acc = acc + wx * wy * textureLoad(light_map, ti, 0).rgb;
        }
        sum = sum + wx * wy;
    }
    return acc / max(sum, 0.0001);
}

// The light at floor point p seen from its own cell: the day's base light plus the light
// field (nothing at night or in a dungeon where no light reaches: black). What objects get.
fn light_at(p: vec2<f32>) -> vec3<f32> {
    if (g.focus.w < 0.5) {
        return vec3<f32>(1.0);
    }
    let home = vec2<i32>(floor(p));
    return g.ambient.rgb + g.ambient.w * min(field_at(p, home), vec3<f32>(1.0));
}

// The light of floors and walls: light_at, never below the residual light (params.z), as
// retail's dark cells keep a faint outline of the art (party.md, Drawing). A max, not a
// sum: lit areas are untouched, and only what lies below the residual is raised to it.
fn surface_light_at(p: vec2<f32>) -> vec3<f32> {
    return max(light_at(p), vec3<f32>(g.params.z));
}

// ---------------------------------------------------------------- world (floors + walls)

struct WorldIn {
    @location(0) pos: vec3<f32>,
    @location(1) uv: vec2<f32>,
    // x: layer, y: kind (0 floor, 1 wall, 2 stairs far side: one-sided wall,
    // 3 stairs wireframe face), z: texture rows / 48 (walls), face extent along uv.y (3)
    @location(2) info: vec3<f32>,
    // floor: x = 1 on a tall-stairs cell, zw = cell centre; wall: doorway window
    // (along0, along1, h0, h1) with along = x + z (none when h0 > h1); kinds 2/3: zw = the
    // stairs cell centre
    @location(3) aux: vec4<f32>,
    // walls: the face's horizontal normal (x, z), either side; else 0
    @location(4) nrm: vec2<f32>,
};

struct WorldOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) info: vec3<f32>,
    @location(2) world: vec3<f32>,
    @location(3) aux: vec4<f32>,
    @location(4) nrm: vec2<f32>,
};

@vertex
fn vs_world(v: WorldIn) -> WorldOut {
    var o: WorldOut;
    o.clip = g.view_proj * vec4<f32>(v.pos, 1.0);
    o.uv = v.uv;
    o.info = v.info;
    o.world = v.pos;
    o.aux = v.aux;
    o.nrm = v.nrm;
    return o;
}

@fragment
fn fs_world(v: WorldOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    let layer = i32(v.info.x + 0.5);
    let stairs_cut = (cut_bits(vec2<i32>(floor(v.aux.zw))) & 4u) != 0u;
    if (v.info.y > 2.5) {
        // tall stairs in the cutaway: orange edges of the ramp's three rectangles
        if (!stairs_cut) {
            discard;
        }
        let e = 0.06;
        let ext = v.info.z;
        if (min(min(v.uv.x, 1.0 - v.uv.x), min(v.uv.y, ext - v.uv.y)) > e) {
            discard;
        }
        return vec4<f32>(0.86, 0.42, 0.10, 1.0);
    }
    var c: vec4<f32>;
    if (v.info.y < 0.5) {
        // floor: the level's floor image in original screen pixels (assets::floor_canvas):
        // X = 16(x + z), Y = 8(z − x + level width); one layer per floor edge mode. Each
        // pixel is whole, owned by the tile the original draws there.
        let p = vec2<f32>(16.0 * (v.world.x + v.world.z), 8.0 * (v.world.z - v.world.x + f32(g.light_count.y)));
        let ip = vec2<i32>(floor(p));
        let dims = vec2<i32>(textureDimensions(floor_tex));
        c = vec4<f32>(0.0);
        if (all(ip >= vec2<i32>(0)) && all(ip < dims)) {
            c = textureLoad(floor_tex, ip, i32(g.cam_back.w + 0.5), 0);
        }
        if (c.a < 0.5 && g.light_count.z == 1u) {
            // the ground around the level: its seamless tile repeats on the diamond lattice
            // (period 32×16; cells' tops sit 8 pixels off the lattice rows)
            let t = vec2<i32>(((ip.x % 32) + 32) % 32, (((ip.y + 8) % 16) + 16) % 16);
            c = textureLoad(floor_tex, t, i32(textureNumLayers(floor_tex)) - 1, 0);
        }
        if (c.a < 0.5 || (v.aux.x > 0.5 && stairs_cut)) {
            c = vec4<f32>(0.0, 0.0, 0.0, 1.0);
        }
    } else {
        if (v.info.y > 1.5 && (!front || stairs_cut)) {
            discard;
        }
        // the stairs' doorway, cut through its wall
        let along = v.world.x + v.world.z;
        if (along > v.aux.x && along < v.aux.y && v.world.y > v.aux.z && v.world.y < v.aux.w) {
            discard;
        }
        // wall: uv.x along the edge from the cell's top vertex, uv.y from the top
        let rows = v.info.z * 48.0;
        let ip = vec2<i32>(i32(clamp(v.uv.x * 16.0, 0.0, 15.0)), i32(clamp(v.uv.y * rows, 0.0, rows - 1.0)));
        c = textureLoad(wall_tex, ip, layer, 0);
        // cutaway: walls between the leader and the camera keep only their outline
        if (v.info.y < 1.5 && wall_cut(v.world, v.nrm)) {
            // keep a 2-original-pixel orange line where the wall meets the floor, drawn the
            // same in any light, as retail's colour-11 cut sprite (party.md, Drawing)
            if (v.uv.y < 1.0 - 2.0 / rows) {
                discard;
            }
            return vec4<f32>(0.86, 0.42, 0.10, 1.0);
        }
        if (c.a < 0.5) {
            discard;
        }
    }
    // a wall face is lit by the cell in front of it, on the side it is seen from (as
    // retail's; party.md, Drawing)
    var lp = v.world.xz;
    if (dot(v.nrm, v.nrm) > 0.25) {
        let side = select(-1.0, 1.0, dot(v.nrm, g.cam_back.xz) >= 0.0);
        lp = lp + v.nrm * side * 0.02;
    }
    return vec4<f32>(c.rgb * surface_light_at(lp), 1.0);
}

// ---------------------------------------------------------------- sprites

struct SpriteIn {
    @location(0) anchor: vec3<f32>,
    // pixel rect relative to the anchor: x0, y0 (bottom), x1, y1 (top); y up
    @location(1) rect: vec4<f32>,
    @location(2) uvr: vec4<f32>,
    // x: tint (0 normal, 1 hidden-debug, 2 hovered-debug)
    // y: billboard: depth bias towards the camera; wall decal / torch: offset off the wall
    // z: mode — 0 upright imposter, 1 floor decal, 2/3 sheared decal on a wall along X/Z,
    //    4/5 straightened decal on a wall along X/Z, 6/7 upright imposter whose depth is taken
    //    from its wall (along X/Z) so it can never cut into it (torches),
    //    8/9 stairs ramp rising towards −Z / +X (y: rise at the far edge, px),
    //    10 floor decal like 1, clipped to the cell around its anchor,
    //    15 a horizontal rectangle y px above the floor, rect in cells along x and z (a box's top),
    //    12 a pipe: a ribbon facing the camera along a run (railings; see vs_sprite),
    //    13 a black strip on the floor along a run (a pipe's shadow),
    //    14 an upright card fixed to the original view (motion.zw: its right vector):
    //       a flat picture standing in the world, e.g. a monitor on a desk
    // w: 1 = stays visible in the cutaway (doors draw their own outline frame there),
    //    2 = unused (was: one painter's depth for the whole sprite)
    //    3 = stairs ramp, drawn black from behind; 4 = stairs doorway, see-through from behind;
    //    5 = stairs side: see-through from behind, depth pushed back so the ramp always wins
    @location(3) extra: vec4<f32>,
    // doors (straightened closed frame on a wall along X/Z, modes 4/5): x kind (0 none,
    // 1 slide along the edge, 2 lift into the lintel, 3 swing on the hinge at the rect's
    // start, 4 fade out in place), y open amount 0–1, z slide direction ±1
    @location(4) motion: vec4<f32>,
    // its light: read at (x, z) (cells); z = 1 drawn unlit (a shining emitter); w: on a wall
    // along X (1) or Z (2), read from the side it is seen from
    @location(5) light: vec4<f32>,
    // danger signs (ll_sim::danger): fire fraction, melee fraction, 1 all but unkillable
    @location(6) fx: vec4<f32>,
    // the whole sprite's atlas rect (both parts of a split upright), for the rings' edge test
    @location(7) bounds: vec4<f32>,
};

struct SpriteOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) world: vec3<f32>,
    // the tint, mode and keep flags (SpriteIn's extra x, z, w), in one to stay within the
    // stages' variable limit
    @location(2) tmk: vec3<f32>,
    // danger signs and the sprite's atlas rect (its edge texels take the rim)
    @location(3) @interpolate(flat) fx: vec4<f32>,
    @location(4) @interpolate(flat) uvr: vec4<f32>,
    @location(5) @interpolate(flat) anchor: vec3<f32>,
    // doors: position in the closed door's rect after the motion (px along, px up), the
    // rect's along range and top (clip to the doorway), and the motion kind
    @location(6) door: vec2<f32>,
    @location(7) @interpolate(flat) door_rect: vec4<f32>,
    // upright imposters: walls of the anchor's cell to clip at (bits: 1 north, 2 south,
    // 4 west, 8 east), so a card wider than its object never pokes through a wall
    @location(8) @interpolate(flat) walls: u32,
    // pipes (mode 12): world position, the knee (x, y, z, knee bits; see rail_layout in
    // render.rs) and the profile (v at the upper side, v at the lower side, half width, u)
    @location(9) wpos: vec3<f32>,
    @location(10) @interpolate(flat) knee: vec4<f32>,
    @location(11) @interpolate(flat) prof: vec4<f32>,
    @location(12) @interpolate(flat) light: vec4<f32>,
};

// Inverse of the original projection (screen = ((x+y)·16, (y−x)·8) per cell, vertical
// 1/params.y px per unit); px.y is "up" from the anchor in original pixels.
fn place(mode: i32, anchor: vec3<f32>, px: vec2<f32>, off: f32) -> vec3<f32> {
    if (mode == 1 || mode == 10) {
        // flat on the floor, `off` above the floor fixtures' layer: floor fixtures (pressure
        // plates, pits, exits; off 0) lie lowest at 0.002, under the flat-lying foot of an
        // upright object (0.003) and under other floor decals (off 0.002: 0.004)
        let a = (px.x / 16.0 + px.y / 8.0) * 0.5;
        let b = (px.x / 16.0 - px.y / 8.0) * 0.5;
        return anchor + vec3<f32>(a, 0.002 + off, b);
    } else if (mode == 15) {
        // a horizontal rectangle `off` px above the floor: px is (x, z) in cells from the anchor
        return anchor + vec3<f32>(px.x, off * g.params.y, px.y);
    } else if (mode == 2) {
        // sheared, on a wall running along X (drawn '/'): +x goes up-right on screen
        let a = px.x / 16.0;
        return anchor + vec3<f32>(a, (px.y - 8.0 * a) * g.params.y, off);
    } else if (mode == 3) {
        // sheared, on a wall running along Z (drawn '\\')
        let b = px.x / 16.0;
        return anchor + vec3<f32>(off, (px.y + 8.0 * b) * g.params.y, b);
    } else if (mode == 4 || mode == 6) {
        // straightened, on a wall along X
        return anchor + vec3<f32>(px.x / 16.0, px.y * g.params.y, off);
    } else if (mode == 5 || mode == 7) {
        // straightened, on a wall along Z
        return anchor + vec3<f32>(off, px.y * g.params.y, px.x / 16.0);
    } else if (mode == 8) {
        // stairs ramp, anchored at the cell centre: from the floor at +½ Z up to `off` px at
        // −½ Z. Solve px = (16(a+b), 8(a−b) + h) with h = off·(½ − b).
        let b = (px.x * 0.5 - px.y + off * 0.5) / (16.0 + off);
        let a = px.x / 16.0 - b;
        return anchor + vec3<f32>(a, off * (0.5 - b) * g.params.y, b);
    } else if (mode == 9) {
        // mirror image of mode 8: up to `off` px at +½ X, h = off·(½ + a)
        let a = (px.x * 0.5 + px.y - off * 0.5) / (16.0 + off);
        let b = px.x / 16.0 - a;
        return anchor + vec3<f32>(a, off * (0.5 + a) * g.params.y, b);
    }
    // upright imposter. Parts below the anchor (an object's front base) lie flat on the floor
    // towards the camera instead of standing below it: the inverse of the original projection
    // (a floor point d nearer is d·sin30 lower on screen, a height h is h·cos30 higher), so
    // the default view is unchanged and walls hide them like anything else on the floor.
    // Sprites crossing the ground line are split into two instances, so each stays planar.
    let side = anchor + g.cam_right.xyz * (px.x * g.params.x) + g.cam_back.xyz * off;
    if (px.y < 0.0) {
        // the flat-lying base: an object's at 0.003 (over floor fixtures, under floor decals);
        // a creature's (off 0.04, render.rs CREATURE_OFFSET) at 0.005, over everything on
        // the floor, so a member on a chest's spot never flickers against its base
        let foot = select(0.003, 0.005, off > 0.03);
        return side + g.cam_back.xyz * (-px.y * g.params.y * 1.7320508) + vec3<f32>(0.0, foot, 0.0);
    }
    return side + vec3<f32>(0.0, px.y * g.params.y, 0.0);
}

@vertex
fn vs_sprite(@builtin(vertex_index) vi: u32, s: SpriteIn) -> SpriteOut {
    var corners = array<vec2<f32>, 6>(
        vec2<f32>(0.0, 0.0), vec2<f32>(1.0, 0.0), vec2<f32>(1.0, 1.0),
        vec2<f32>(0.0, 0.0), vec2<f32>(1.0, 1.0), vec2<f32>(0.0, 1.0));
    let c = corners[vi];
    let px = vec2<f32>(mix(s.rect.x, s.rect.z, c.x), mix(s.rect.y, s.rect.w, c.y));
    let mode = i32(s.extra.z + 0.5);
    var o: SpriteOut;
    var world: vec3<f32>;
    if (mode == 14) {
        world = s.anchor + vec3<f32>(s.motion.z, 0.0, s.motion.w) * (px.x * g.params.x)
            + vec3<f32>(0.0, px.y * g.params.y, 0.0);
        o.clip = g.view_proj * vec4<f32>(world, 1.0);
    } else if (mode == 12 || mode == 13) {
        // a run from the anchor by (rect.x, motion.x px up, rect.y), starting rect.z px above
        // the floor; rect.w: width (12: on screen, px; 13: on the floor, cells). Both ends
        // reach half a width further and are rounded (in fs_sprite), so pieces overlap. 12
        // faces the camera with its profile's first texel on the right of its direction on
        // screen: a round pipe from any direction. At a knee (extra.y: knee bits; motion.zw:
        // the knee's x, z) fs_sprite mitres it with the other pipes meeting there. 13 lies flat
        // on the floor.
        let d = vec3<f32>(s.rect.x, s.motion.x * g.params.y, s.rect.y);
        let len = max(length(d), 0.0001);
        let ax = d / len;
        var side: vec3<f32>;
        var hw: f32;
        let to_cam = g.cam_back.xyz * 0.8660254 + vec3<f32>(0.0, 0.5, 0.0);
        if (mode == 12) {
            side = cross(ax, to_cam);
            side = side / max(length(side), 0.0001);
            hw = s.rect.w * 0.5 * g.params.x;
        } else {
            side = vec3<f32>(-ax.z, 0.0, ax.x);
            hw = s.rect.w * 0.5;
        }
        let along = mix(-hw, len + hw, c.x);
        let across = mix(-hw, hw, c.y);
        world = s.anchor + vec3<f32>(0.0, s.rect.z * g.params.y + 0.004, 0.0) + ax * along + side * across;
        o.clip = g.view_proj * vec4<f32>(world, 1.0);
        o.door = vec2<f32>(along, across);
        o.door_rect = vec4<f32>(len, hw, 0.0, 0.0);
        o.wpos = world;
        let knee_h = (s.rect.z + s.motion.x) * g.params.y + 0.004;
        o.knee = vec4<f32>(s.motion.z, knee_h, s.motion.w, s.extra.y);
        o.prof = vec4<f32>(s.uvr.y, s.uvr.w, hw, s.uvr.x);
    } else if (mode == 6 || mode == 7) {
        // shape of an upright imposter at the anchor; depth of the point where its view ray
        // meets the plane `extra.y` off the wall on the torch's side. Exact per vertex (the
        // projection is orthographic): from the torch's side it is always just in front of
        // the wall, from the other side always behind it.
        world = place(0, s.anchor, px, 0.0);
        o.clip = g.view_proj * vec4<f32>(world, 1.0);
        let n = select(vec3<f32>(1.0, 0.0, 0.0), vec3<f32>(0.0, 0.0, 1.0), mode == 6);
        let plane = dot(n, s.anchor) + s.extra.y;
        let to_cam = g.cam_back.xyz * 0.8660254 + vec3<f32>(0.0, 0.5, 0.0);
        var den = dot(n, to_cam);
        if (abs(den) < 0.05) {
            den = select(-0.05, 0.05, den >= 0.0);
        }
        let on_plane = world + to_cam * ((plane - dot(n, world)) / den);
        o.clip.z = (g.view_proj * vec4<f32>(on_plane, 1.0)).z;
    } else if (s.motion.x > 0.5) {
        // doors: move the closed door; the fragment shader clips it to the doorway
        let t = s.motion.y;
        var p = px;
        if (s.motion.x < 1.5) {
            p.x = p.x + s.motion.z * t * (s.rect.z - s.rect.x);
        } else if (s.motion.x < 2.5) {
            p.y = p.y + t * (s.rect.w - s.rect.y);
        }
        world = place(mode, s.anchor, p, s.extra.y);
        if (s.motion.x > 2.5 && s.motion.x < 3.5) {
            // swing 90° about the vertical hinge at the rect's start (the cell corner (x, y)),
            // into the cell as the original does: from the north edge towards +Z, from the
            // west edge towards +X
            let hinge = place(mode, s.anchor, vec2<f32>(s.rect.x, p.y), s.extra.y);
            let a = length(world - hinge);
            let th = t * 1.5707964;
            if (mode == 4) {
                world = hinge + vec3<f32>(a * cos(th), 0.0, a * sin(th));
            } else {
                world = hinge + vec3<f32>(a * sin(th), 0.0, a * cos(th));
            }
        }
        o.clip = g.view_proj * vec4<f32>(world, 1.0);
        o.door = p;
        // (a fading door keeps its open amount in z)
        o.door_rect = vec4<f32>(s.rect.x, s.rect.z, select(s.rect.w, t, s.motion.x > 3.5), s.motion.x);
    } else {
        world = place(mode, s.anchor, px, s.extra.y);
        o.clip = g.view_proj * vec4<f32>(world, 1.0);
    }
    if (mode == 10) {
        // a floor fixture (pressure plate, pit, exit) or a flat picture on the floor (low,
        // descending stairs) never hides what stands on the floor: its cell reaches nearer
        // the camera than a figure standing in it (a member climbing down the stairs stands
        // in theirs), so its depth is pushed a quarter cell back along the view (the floor
        // itself writes none; a wall in front of it still hides it)
        let to_cam = g.cam_back.xyz * 0.8660254 + vec3<f32>(0.0, 0.5, 0.0);
        o.clip.z = (g.view_proj * vec4<f32>(world - to_cam * 0.25, 1.0)).z;
    }
    if (s.extra.w > 4.5) {
        // away from the camera along the view direction (pitch 30°)
        let to_cam = g.cam_back.xyz * 0.8660254 + vec3<f32>(0.0, 0.5, 0.0);
        o.clip.z = (g.view_proj * vec4<f32>(world - to_cam * 0.06, 1.0)).z;
    }
    o.uv = vec2<f32>(mix(s.uvr.x, s.uvr.z, c.x), mix(s.uvr.w, s.uvr.y, c.y));
    o.world = vec3<f32>(world.x, max(world.y, 0.4), world.z);
    o.tmk = vec3<f32>(s.extra.x, s.extra.z, s.extra.w);
    o.anchor = s.anchor;
    o.light = s.light;
    o.fx = s.fx;
    o.uvr = s.bounds;
    o.walls = select(0u, u32(s.motion.w + 0.5), mode == 0 && s.motion.x < 0.5);
    if (s.motion.x < 0.5 && mode != 12 && mode != 13) {
        o.door = vec2<f32>(0.0);
        o.door_rect = vec4<f32>(0.0);
    }
    return o;
}

// The cutaway's bits of cell c (`cut::CutMask`: 1 west edge, 2 north edge, 4 tall stairs);
// none off the map.
fn cut_bits(c: vec2<i32>) -> u32 {
    let d = vec2<i32>(textureDimensions(wall_map));
    if (any(c < vec2<i32>(0)) || any(c >= d)) {
        return 0u;
    }
    return (textureLoad(wall_map, c, 0).r >> 2u) & 7u;
}

// Is the west edge (west) or the north edge of cell c cut?
fn edge_cut(c: vec2<i32>, west: bool) -> bool {
    return (cut_bits(c) & select(2u, 1u, west)) != 0u;
}

// Is the wall at point p, with horizontal normal n, cut? A wall across x is a west edge.
fn wall_cut(p: vec3<f32>, n: vec2<f32>) -> bool {
    if (abs(n.x) > abs(n.y)) {
        return edge_cut(vec2<i32>(i32(round(p.x)), i32(floor(p.z))), true);
    }
    return edge_cut(vec2<i32>(i32(floor(p.x)), i32(round(p.z))), false);
}

// Is the wall a decal of mode m (2–7: even along X, a north edge; odd along Z, a west edge)
// anchored at a hangs on cut?
fn decal_cut(m: f32, a: vec3<f32>) -> bool {
    let along_z = (i32(m + 0.5) & 1) == 1;
    if (along_z) {
        return edge_cut(vec2<i32>(i32(round(a.x)), i32(floor(a.z))), true);
    }
    return edge_cut(vec2<i32>(i32(floor(a.x)), i32(round(a.z))), false);
}

// Screen direction (right, up) of a world direction, unit length (0 if seen end-on).
fn screen_dir(d: vec3<f32>, right: vec3<f32>, up: vec3<f32>) -> vec2<f32> {
    let q = vec2<f32>(dot(d, right), dot(d, up));
    let l = length(q);
    if (l < 0.001) {
        return vec2<f32>(0.0);
    }
    return q / l;
}

// A pipe at a knee: the pipes meeting there (the post and the runs) are mitred. Each fragment
// belongs to the pipe whose direction from the knee is nearest on screen; the others discard
// it. Within half an original pixel of a mitre line both pipes draw the same average of their
// colours, so the seam is soft whichever is in front. Each pipe's colours lie across it with
// the profile's first texel on the right of its direction (knee bit 5+m: along its outward
// direction from the knee, else against it).
fn knee_colour(v: SpriteOut, own: vec3<f32>) -> vec3<f32> {
    let bits = u32(v.knee.w + 0.5);
    let to_cam = g.cam_back.xyz * 0.8660254 + vec3<f32>(0.0, 0.5, 0.0);
    let right = g.cam_right.xyz;
    let up = normalize(cross(to_cam, right));
    let rel = v.wpos - v.knee.xyz;
    let q = vec2<f32>(dot(rel, right), dot(rel, up));
    let ql = length(q);
    if (ql < 0.00001) {
        return own;
    }
    let qn = q / ql;
    var dirs = array<vec3<f32>, 5>(
        vec3<f32>(0.0, -1.0, 0.0), vec3<f32>(1.0, 0.0, 0.0), vec3<f32>(-1.0, 0.0, 0.0),
        vec3<f32>(0.0, 0.0, 1.0), vec3<f32>(0.0, 0.0, -1.0));
    var best_own = -2.0;
    var own_d = vec2<f32>(0.0);
    var best_other = -2.0;
    var other_m = 0u;
    var other_d = vec2<f32>(0.0);
    for (var m = 0u; m < 5u; m = m + 1u) {
        if (((bits >> m) & 1u) == 0u) {
            continue;
        }
        let d = screen_dir(dirs[m], right, up);
        if (length(d) < 0.5) {
            continue;
        }
        let sc = dot(qn, d);
        if (((bits >> (10u + m)) & 1u) != 0u) {
            if (sc > best_own) {
                best_own = sc;
                own_d = d;
            }
        } else if (sc > best_other) {
            best_other = sc;
            other_m = m;
            other_d = d;
        }
    }
    if (best_other < -1.5 || best_own < -1.5) {
        return own;
    }
    let n = own_d - other_d;
    if (length(n) < 0.001) {
        return own;
    }
    // distance from the mitre line, positive on this pipe's side, in original pixels
    let dist = dot(q, normalize(n)) / g.params.x;
    if (dist < -0.5) {
        discard;
    }
    if (dist > 0.5) {
        return own;
    }
    // the other pipe's colour here: its direction of travel, and across it on screen
    var travel = dirs[other_m];
    if (((bits >> (5u + other_m)) & 1u) == 0u) {
        travel = -travel;
    }
    // as vs_sprite lays a pipe's colours across it
    let side = normalize(cross(travel, to_cam));
    let t = clamp(dot(rel, side) / v.prof.z * 0.5 + 0.5, 0.0, 1.0);
    let other = textureSampleLevel(atlas, samp, vec2<f32>(v.prof.w, mix(v.prof.y, v.prof.x, t)), 0.0).rgb;
    return mix(own, other, 0.5 - dist);
}

// Is there art at atlas point `q`: inside the sprite's rect `r` (u0, v0, u1, v1) and opaque?
fn sprite_art(q: vec2<f32>, r: vec4<f32>) -> bool {
    let lo = min(r.xy, r.zw);
    let hi = max(r.xy, r.zw);
    return all(q >= lo) && all(q <= hi) && textureSampleLevel(atlas, samp, q, 0.0).a >= 0.5;
}

// The danger glow at a point `uv` outside the art (fx: fire, melee and toughness
// fractions; r the sprite's atlas rect): its colour and coverage, alpha 0 for none. A
// renderer's effect, not pixel art: the distance from the point (at screen resolution) to
// the nearest art texel's square, searched as far as it reaches (`DANGER_REACH_MAX` at most), the glow fading
// over `DANGER_RADIUS`. Its colour mixes the three dangers as light: red for melee, green
// for toughness, blue for fireballs (the user, 2026-12-22), normalised so the strongest is
// full, then darkened by the other dangers mixed in (`DANGER_DARKEN`: a tough brute a deep
// yellow, all three at the top nearly black, the deadliest look); its opacity the
// strongest of the three (`DANGER_ALPHA` at the art's edge for the game's most dangerous).
// Each danger adds to the glow as a layer of its own (the user, 2026-12-22: all three mixed
// were hardly visible beside one alone): its share of the radius (`DANGER_RADIUS` × its
// fraction, so all three reach three times as far) and of the opacity (layers over each
// other: 1 − Π(1 − `DANGER_ALPHA` × √fraction)).
const DANGER_REACH_MAX: i32 = 9;
const DANGER_RADIUS: f32 = 2.8;
const DANGER_ALPHA: f32 = 0.27;
// How far each further kind of danger takes the glow toward black (two: 1 − this, three:
// 1 − twice this).
const DANGER_DARKEN: f32 = 0.42;

fn danger_glow(uv: vec2<f32>, r: vec4<f32>, fx: vec4<f32>) -> vec4<f32> {
    // the fractions on a compressed scale (square roots), so the middle of the range shows
    // (the user, 2026-12-22: a fifth of the top in melee and fire, deadly for its level,
    // had no glow at all), the top staying at the top
    let rgb = sqrt(vec3<f32>(fx.y, fx.z, fx.x));
    let top = max(rgb.r, max(rgb.g, rgb.b));
    if (top <= 0.0) {
        return vec4<f32>(0.0);
    }
    let radius = DANGER_RADIUS * (rgb.r + rgb.g + rgb.b);
    let reach = min(i32(ceil(radius)), DANGER_REACH_MAX);
    let dims = vec2<f32>(textureDimensions(atlas));
    let p = uv * dims;
    let lo = min(r.xy, r.zw) * dims;
    let hi = max(r.xy, r.zw) * dims;
    let base = floor(p);
    var dmin = 1e3;
    for (var dy = -reach; dy <= reach; dy++) {
        for (var dx = -reach; dx <= reach; dx++) {
            let t = base + vec2<f32>(f32(dx), f32(dy));
            if (any(t < floor(lo + 0.001)) || any(t + 1.0 > ceil(hi - 0.001))) {
                continue;
            }
            if (textureLoad(atlas, vec2<i32>(t), 0).a < 0.5) {
                continue;
            }
            // to the texel's square
            let q = max(max(t - p, p - (t + 1.0)), vec2<f32>(0.0));
            dmin = min(dmin, length(q));
        }
    }
    let fall = 1.0 - smoothstep(0.0, radius, dmin);
    if (fall <= 0.0) {
        return vec4<f32>(0.0);
    }
    // the layers' opacity over each other
    let clear = (1.0 - DANGER_ALPHA * rgb.r) * (1.0 - DANGER_ALPHA * rgb.g)
        * (1.0 - DANGER_ALPHA * rgb.b);
    // the more kinds of danger, the darker (mixed as light, all three went white): the
    // other dangers (0 to 2, as they are, so two weak ones darken little) take the colour
    // toward black
    let others = rgb.r + rgb.g + rgb.b - top;
    let value = 1.0 - DANGER_DARKEN * others;
    return vec4<f32>(rgb / top * value, (1.0 - clear) * fall);
}


// A sprite pixel's colour under the scene's light (fs_sprite, fs_glow): from the light
// field at its point or its cell's centre, the brighter; on a wall from the side it is seen
// from; a shining emitter unlit.
fn sprite_shade(v: SpriteOut, colour: vec3<f32>) -> vec3<f32> {
    var rgb = colour;
    if (v.light.z < 0.5) {
        var lp = v.light.xy;
        // on a wall: from the cell on the side it is seen from
        if (v.light.w > 1.5) {
            lp.x = floor(lp.x + 0.5) + select(-0.02, 0.02, g.cam_back.x >= 0.0);
        } else if (v.light.w > 0.5) {
            lp.y = floor(lp.y + 0.5) + select(-0.02, 0.02, g.cam_back.z >= 0.0);
        }
        // the brighter of its point and its cell's centre: an object in a lit cell is never
        // black for standing at the cell's dim edge; one in a dark cell stays black, a black
        // shape against the faint dark floor (retail's silhouette; party.md, Drawing). What
        // hangs on a wall (doors, decals, torches) is lit like the wall, residual included.
        var lt = max(light_at(lp), light_at(floor(lp) + vec2<f32>(0.5)));
        if (v.light.w > 0.5) {
            lt = max(lt, vec3<f32>(g.params.z));
        }
        rgb = rgb * lt;
    }
    return rgb;
}

// The danger glow around a monster (`danger_glow`), composited over the frame after the
// sprites, in its own pass in gamma space: alpha-blended, depth-tested but not written, in
// its own colour but only as opaque as the light on the monster (no light of its own),
// clipped at its cell's walls as the sprite is; the art itself is left to fs_sprite.
@fragment
fn fs_glow(v: SpriteOut) -> @location(0) vec4<f32> {
    if (v.fx.x + v.fx.y + v.fx.z == 0.0 || sprite_art(v.uv, v.uvr)) {
        discard;
    }
    if (v.walls != 0u) {
        let cell = floor(v.anchor.xz);
        let ci = vec2<i32>(cell);
        let p = v.world.xz;
        if (((v.walls & 1u) != 0u && p.y < cell.y && !edge_cut(ci, false))
            || ((v.walls & 2u) != 0u && p.y > cell.y + 1.0 && !edge_cut(ci + vec2<i32>(0, 1), false))
            || ((v.walls & 4u) != 0u && p.x < cell.x && !edge_cut(ci, true))
            || ((v.walls & 8u) != 0u && p.x > cell.x + 1.0 && !edge_cut(ci + vec2<i32>(1, 0), true))) {
            discard;
        }
    }
    let ring = danger_glow(v.uv, v.uvr, v.fx);
    // as faint as the light on it: in the dark there is nothing to see, not even a dark halo
    let lt = sprite_shade(v, vec3<f32>(1.0));
    // (full from a third of full light, so a torch-lit monster glows as a sunlit one)
    let a = ring.a * clamp(3.0 * max(lt.r, max(lt.g, lt.b)), 0.0, 1.0);
    if (a <= 0.004) {
        discard;
    }
    // its own colour, its opacity following the light (so it shows by hue on a light floor
    // and a dark one alike, and is gone in the dark); the target is viewed without its sRGB
    // suffix, so the blend runs in gamma space, and the colour is given as seen (sRGB): its
    // darkening by mixed dangers looks as dark as it says (in linear light a half-dark mix
    // came out a pale khaki, all but white)
    return vec4<f32>(ring.rgb, a);
}

@fragment
fn fs_sprite(v: SpriteOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    var c = textureSampleLevel(atlas, samp, v.uv, 0.0);
    // pipes and their shadows: rounded ends (door: along, across; door_rect: length, half width)
    if (v.tmk.y > 11.5 && v.tmk.y < 13.5) {
        let a = v.door.x;
        let e = select(select(0.0, a - v.door_rect.x, a > v.door_rect.x), a, a < 0.0);
        if (e * e + v.door.y * v.door.y > v.door_rect.y * v.door_rect.y) {
            discard;
        }
    }
    if (v.tmk.y > 12.5 && v.tmk.y < 13.5) {
        return vec4<f32>(0.0, 0.0, 0.0, 1.0);
    }
    if (v.tmk.y > 11.5 && v.tmk.y < 12.5 && v.knee.w > 0.5) {
        c = vec4<f32>(knee_colour(v, c.rgb), 1.0);
    }
    // upright objects: nothing beyond a wall of their own cell, where that wall is drawn (in
    // the cutaway it is just an outline, and the original shows the whole object)
    if (v.walls != 0u) {
        let cell = floor(v.anchor.xz);
        let ci = vec2<i32>(cell);
        let p = v.world.xz;
        if (((v.walls & 1u) != 0u && p.y < cell.y && !edge_cut(ci, false))
            || ((v.walls & 2u) != 0u && p.y > cell.y + 1.0 && !edge_cut(ci + vec2<i32>(0, 1), false))
            || ((v.walls & 4u) != 0u && p.x < cell.x && !edge_cut(ci, true))
            || ((v.walls & 8u) != 0u && p.x > cell.x + 1.0 && !edge_cut(ci + vec2<i32>(1, 0), true))) {
            discard;
        }
    }
    // doors: a sliding door shows only inside its doorway (the part inside the wall would
    // fight with it), a lifted portcullis only below the lintel
    let dk = v.door_rect.w;
    if (dk > 0.5 && dk < 1.5 && (v.door.x < v.door_rect.x || v.door.x > v.door_rect.y)) {
        discard;
    }
    if (dk > 1.5 && dk < 2.5 && v.door.y > v.door_rect.z) {
        discard;
    }
    // a fading door (force field) thins out in an ordered dither on its own pixel grid
    if (dk > 3.5) {
        let q = vec2<u32>(floor(v.door) - 4.0 * floor(v.door / 4.0));
        let bayer = array<f32, 16>(0.0, 8.0, 2.0, 10.0, 12.0, 4.0, 14.0, 6.0, 3.0, 11.0, 1.0, 9.0, 15.0, 7.0, 13.0, 5.0);
        if (v.door_rect.z * 16.0 > bayer[q.y * 4u + q.x] + 0.5) {
            discard;
        }
    }
    // the stairs ramp (opaque, filled past its edges) and cell-centred floor decals (mode
    // 10) are clipped to their cell
    if (v.tmk.y > 7.5 && v.tmk.y < 10.5) {
        let d = abs(v.world.xz - v.anchor.xz);
        if (max(d.x, d.y) > 0.5) {
            discard;
        }
    }
    // stairs pieces are painted on the side the original shows. Every such face is
    // counter-clockwise at the default view, so `front` tells which side we see. From behind,
    // the doorway (keep 4) and side (keep 5) are see-through; the ramp (keep 3) is solid.
    if (v.tmk.z > 2.5 && !front) {
        if (v.tmk.z > 3.5) {
            discard;
        }
        if (c.a < 0.5) {
            discard;
        }
        return vec4<f32>(0.0, 0.0, 0.0, 1.0);
    }
    // a sprite grown for its danger glow (`danger_glow`, drawn by fs_glow) shows only its
    // art here: its grown margin samples other sprites in the atlas
    if (c.a < 0.5 || (v.fx.x + v.fx.y + v.fx.z > 0.0 && !sprite_art(v.uv, v.uvr))) {
        discard;
    }
    // objects on a wall that is cut away disappear with it (doors switch to their outline)
    if (v.tmk.y > 1.5 && v.tmk.y < 7.5 && v.tmk.z < 0.5 && decal_cut(v.tmk.y, v.anchor)) {
        discard;
    }
    var rgb = sprite_shade(v, c.rgb);
    if (v.tmk.x > 1.5) {
        rgb = mix(rgb, vec3<f32>(1.0, 0.85, 0.2), 0.5);
    } else if (v.tmk.x > 0.5) {
        rgb = mix(rgb, vec3<f32>(0.3, 0.6, 1.0), 0.55);
    }
    return vec4<f32>(rgb, 1.0);
}
