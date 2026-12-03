# Engine (first milestone: debug world viewer)

```
cargo run --release -p ll-import -- extract --out assets reference/amiga/*.adf reference/dos
cargo run --release -p ll-import -- bake assets/dos-781cdbb1 --out assets/baked/dos-781cdbb1
cargo run --release -p ll-client -- --level 3            # window
cargo run --release -p ll-client -- --level 3 --focus 38,44 --lit --shot out.png   # headless PNG
```
`--data` selects another baked source (default `assets/baked/dos-781cdbb1`). `--help` lists all options.

The client checks `bake.json` → `format` against `BAKE_FORMAT` and refuses stale bakes with a "re-run `ll-import bake`" message. Re-bake after pulling changes to the importer.

## Crates
- **`ll-sim`**: deterministic world simulation, built only from the baked format. Runs at a fixed tick (`TICK_HZ` = 12.5, not yet confirmed against the original).
  - Levels: tiles with wall faces and blocked edges.
  - Objects: hidden/shown state, on/off state, door edges.
  - The gate/event engine: `logic.rs`, a port of `$2D9C`/`$2B8C` including the bit-8 re-arm flag.
  - Doors open and close their cell edge.
  - Monster roaming without a party: the original's d16 decision tables (state 0 walk with the walk-cycle script, 1/2 turn, 3 stand and look around), 8-way 16-unit steps, the territory box, and footprint-box collision against wall edges (`Level::box_free`).
  - The animation-script interpreter.
  - The original's LFSR random generator.
- **`ll-client`**: wgpu + winit. Window mode for the laptop; `--shot` renders headless (it works on lavapipe).

## Rendering
- **Camera:** orthographic, pitch 30° (the original's 2:1 projection), rotatable yaw. `DEFAULT_YAW` (−45°: map x up-right, map y down-right) at zoom 1 reproduces the original pixel grid exactly.
- **Floors:** one quad per cell. The fragment shader maps world positions to the level's floor image in original screen pixels (see floor tile edges below), so floors rotate as true 3D without resampling the art.
- **Walls:** two-sided vertical quads on cell edges; the stored (`\\`) face goes on edges along y, the mirrored face on edges along x. Height comes from the unsheared row count.
- **Cutaway** (`C`): wall fragments between the focus point and the camera are discarded, leaving a 2-pixel orange line where the wall meets the floor (`cam_back` / `cam_right` test in the shader). Wall objects on cut walls disappear. Doors instead switch to their own outline frames (state | 4), as in the retail versions.
- **Objects**, by how they're attached (`placement()` in render.rs):
  - **Wall decals:** torches, levers, signs, locks, switches, slots, bricks, fountains, altars, destroyable walls and doors. They stay on their wall at any yaw and disappear when it is cut away.
    - Which wall comes from the position:
      - Frames 0–3 sit mid-edge on an x-edge (`y` fraction 0).
      - Frames 4–7 sit at x + 0.875 against the next y-edge.
      - Doors stand in their edge. Double sliding doors (`tsdoor1`, kind 25, one wing per cell) sit at y + 15/16 and stand in the x-edge at y + 1.
    - **Anchor correction:** the frame offsets are relative to the object's position, and the decal is drawn from its wall anchor. The image is shifted by the anchor's original screen offset, and for straightened copies the shear (±x/2) is accounted for. This put the x.875 decals back on their original pixels; they were 2 px off before.
    - **Straightened:** the bake detects each wall-type frame's slant (±½ px per column) and stores a straightened copy (`ll_formats::iso`). When the slant agrees with the wall, the client draws that copy as a plain rectangle on the wall: clean texels at any angle.
    - Otherwise (torches and other upright objects, odd shapes) the sheared image is mapped through the inverse projection.
  - **Objects the original doesn't draw** (`Object::invisible`, from state bit 3: see objects.md):
    - destroyable walls (secret passages), exits, and three invisible pressure plates (level 1's developer shortcut among them);
    - hidden objects until a gate shows them;
    - with `H` (show hidden) they show tinted and can be clicked in debug mode. When triggered, the sim removes the wall and the renderer rebuilds the world mesh (`Level::walls_version`).
  - **Doors animate in 3D** (an enhancement over the original's shifted frames):
    - The renderer draws each door's straightened closed frame (or its cutaway outline version) on its edge, ignoring the in-between frames.
    - **Motion** (`motion` instance attribute):
      - Sliding doors (tsdoor, tsdoor1) slide sideways in their record direction and are clipped to the doorway, so no part fights with the wall.
      - The portcullis (tnsdoor) rises and is clipped at its top, into the lintel.
      - The swinging door (tdoor) swings 90° on the hinge at its cell's corner, into the cell, as the original does: from its closed edge to the other one.
    - **Timing:** the simulation keeps the original logic (frames, ticks, blocking). The renderer eases a per-door open amount 0–1 towards where the simulation is heading, a full move in 0.5 s, so the motion is smooth.
    - **Bake:** the portcullis's closed frame is straightened with its known orientation, since its bars defeat slant detection.
    - **Debug:** `--door-open T` shows every door at open amount T.
  - **Wall objects with floor parts** (bake format 6):
    - **Fountains:** split along their wall's floor line (`iso::split_floor`). The spout and bowl are straightened onto the wall; the basin in front becomes a `.floor` part laid on the floor like a floor decal.
    - **Altars:** a floating fire bowl with its shadow on the floor (`iso::split_float`, cut at the widest empty row gap). The shadow becomes a `.floor` part. The bowl (`.float`) is an upright imposter anchored on the floor point under the shadow's centre, so it floats in front of the wall at any angle.
    - **Animation:** both cycle 3 frames every other tick (frame 3 of each set is the dry fountain / unlit bowl); the altar's rate is a guess.
  - **Floor decals:** pits, exits, floor switches and flat stairs, laid on the floor plane the same way.
  - **Floor decals:** pits, exits, floor switches and the flat (descending) stairs, laid on the floor plane by inverting the projection. They match the original at the default view and squash with the floor as the view rotates. They use real depth and are clipped to their cell (sprite mode 10): the image's edge pixels straddle the cell boundary and would otherwise peek out in front of a wall there.
  - **Tall stairs as a 3D wedge** (`iso::stairs_wedge`, baked as `.ramp`/`.entry`/`.side` images, bake format 5):
    - **Geometry:** a ramp from the floor at the cell's open front edge up to 21 px (≈1.07 units, ⅔ of the wall) at the back wall. Frame 0 climbs north and frame 1, its mirror image (levels 6 and 11), climbs east.
    - **Split:** every opaque pixel goes to the first piece its view ray hits:
      - the **side** triangle under the ramp (frame 0 west edge, frame 1 south edge);
      - the **ramp**;
      - the **doorway** on the back wall above the ramp.
    - **Drawing:**
      - The ramp samples the original frame through the inverse projection onto its plane (sprite modes 8/9), like floor decals.
      - It is opaque: the bake fills the transparent notches of its stepped silhouette, plus a 2-px margin, from neighbouring pixels (`fill_ramp`), and the shader clips it to its cell. Otherwise the wall behind showed through the notches and slid with parallax as the view turned.
      - At the default view the filled notches now show stone, where the original shows the background.
      - The doorway and the side are straightened onto their walls.
      - All three pieces use real depth.
    - **Behind:** seen from behind, the ramp is solid black and the doorway and side are see-through. The shader tells front from back with `front_facing`: every piece is counter-clockwise at the default view.
    - **Depth:** the side's depth is pushed back (keep 5), so the ramp always wins where the two meet.
    - **Walls:**
      - The real walls stay. From outside they are opaque, except the doorway: it is cut through its wall (a window from the ramp up to the lintel, `door_cols`/`door_top_px`).
      - The far side of the ramp gets a one-sided stone-wall triangle, using the doorway wall's texture, wherever no real wall stands there.
    - **Cutaway:** when the stairs cell is in the cutaway (decided once per cell, on the CPU and in the shader alike), the textured pieces are dropped. The world mesh then shows an orange wireframe of the ramp's three rectangles (slope, back, base) over a black floor.
    - **Default view:** matches the original frame except for the straightened doorway/side edges, which are as soft as ordinary walls (about 30 of 911 pixels).
  - **Imposters** for everything else (monsters, items): upright cylindrical billboards.
    - **Below the ground line:** the part of the image below an object's ground point (its front base) lies flat on the floor towards the camera, by the inverse of the original projection. The default view is unchanged, and walls hide it like anything on the floor. Sprites crossing the ground line are drawn as two instances so each stays planar. Floors still never write depth, as in the original.
    - **Wall clipping:** a card is wider than most objects' footprints, so near a wall it would poke through to the other side. Cards are clipped at the walls and closed doors of their own cell, except where the cutaway removes that wall (there the original shows the whole object).
  - **Torches:** imposters at their wall line that always face you.
    - **Side:** the data encodes it by convention. The original only shows south faces of X-walls and west faces of Z-walls, so frame 0–3 torches sit on the wall line at (x.5, y.0) and belong to its south face, and frame 4–7 torches sit at (x.875, y.5), on the west face of the wall at x + 1.
    - **Depth:** each vertex takes the depth of the point where its view ray meets the plane 0.03 off the wall on the torch's side. From that side the torch is always just in front of the wall; from the other side the wall always hides it.
      - An earlier version used the same pixel offset *along* the wall instead. That disagreed with the billboard at oblique angles: the torch poked through to the outside (seen on level 2's map edge) and got cut by the wall from inside.
    - **Light:** each torch's light sits 0.15 off the wall on the torch's side, ready for wall occlusion. Whether the original's light reaches the far side of a wall is not known yet.
  - Image sets: `facing_map[dir]` from the module (pixel bank per direction). Monsters use their heading relative to the camera (+2 directions per 90° of yaw); other objects use their stored direction (e.g. door orientation).
- **No floor outside the level** (a deliberate deviation):
  - The map stores only north and west walls per cell, so the outer walls on the east and south edges stand one cell inside the map. The original draws the floor of the cells beyond them, a one-cell ring on the east, south and west sides.
  - `outside_cells` marks a border cell outside when a wall separates it from the map's inside:
    - the last column/row: a wall on the cell itself;
    - the first column/row: a wall on the inner neighbour's edge, and none on its own outer edge (else it is an enclosed niche, like level 2's at (18, 0));
    - corners: when a neighbour along the border is outside.
  - No search is needed, and it matches a flood fill from beyond the map on all 14 levels. Level 14 (no walls) has no ring.
- **Floor tile edges** (`G`: retail by default, seamless, grout; `--floor-edges 0-2`):
  - At level load the client blits every cell's 32×16 diamond into one level-wide image in original screen pixels, as the original does (`assets::floor_canvas`). The diamonds tile the plane exactly, with no overlaps and no gaps, so every pixel, including those straddling a cell edge, belongs to one tile.
  - The shader samples that image by global pixel: X = 16(x + z), Y = 8(z − x + level width). Edge pixels stay whole rectangles at any zoom and angle, owned by the right neighbour. Verified pixel-exact against an independent composite at the default view.
  - Before this, each cell sampled only its own tile. Its upper edges overhang by half a pixel, so those transparent texels were drawn as black half-triangles.
  - Two optional variants, computed on that image (the levels mix several floor tiles, so this can't be done per tile):
    - **seamless:** pixels straddling a cell edge are averaged with their 4 neighbours, softening the seams. Floors are also used for grass, forest ground and the like, where seams don't belong.
    - **grout:** those averages taken half-way to black.
- **Tile colours:** the art only looks right through the original's remap tables (see levels.md). The renderer uses variant `l3` (full light) as base colour; `V` cycles 0–3 for comparison.
- **Supersampling:** the scene renders at 3× (default; `--ssaa 1–4`, `M` cycles 1–4; clamped to the GPU's texture limit) into an offscreen target and is box-filtered down in linear space. This removes the moiré and shimmer of nearest-sampled pixel art while moving, and costs nothing that matters.
- **Pixel snapping:** the projection is shifted so the world origin lands on a whole output pixel. At integer zoom and the default yaw every floor texel is then exactly zoom×zoom pixels; verified on the empty level 14, where 1× and 2× are identical on the floor.
  - Walls stay slightly soft: a texel row is a horizontal line in 3D, which projects to a 1:2 slant, whereas the original drew a pixel staircase. Supersampling blends along it.
  - Possible next step: "sharp bilinear" texel sampling (flat texel interiors, a 1-px blend at texel edges).
- **Lighting** (`L`): ambient plus point lights with a bright core and a long dim tail. Sources: lit torches (radius from their light value) and a debug light at the focus. **No occlusion yet**: light passes through walls.

## Controls
Plain camera (every mode):
- `WASD`/arrows: move, at about 1.5 window widths per second at any zoom (Shift ×3 in debug mode)
- `Q`/`E`: rotate freely, except within ±10° of the four right angles (wall lines parallel to the view, where the 4-facing imposters look odd). Those zones are crossed at high speed, and a rotation released inside one coasts out. `FORBIDDEN_HALF_WIDTH` in main.rs.
- `R`: reset
- wheel / `Z`/`X`: zoom
- `Esc`: quit

Debug mode (`F1` toggles; on by default, `--no-debug` starts without it). Everything we add for development goes here; the game mode will later pick its own subset.
- **Mouse:** hovering a usable object (lever, switch, lock, slot, brick, door, sign, stairs, exit, teleporter, pit) tints it yellow and names it in the title. Each object is picked at the middle of its sprite, nearest within about a cell on screen. Left click uses it, reads it (signs) or takes it (transports); gates and events run.
- **Reading:** a sign opens a plaque with its message (`text.json`, keyed by object id) in the original 8×8 font, drawn over the frame 1:1 with the game's pixels at the current zoom (`ui.rs`), shrunk only if the window can't fit it. A click, Enter or Esc closes it.
  - **Pixel shape:** the font's strokes are two columns wide; it is made for pixels half as wide as tall (the Amiga's 640-pixel modes). The scroll is composed in those "hires" pixels: each font row is drawn two rows tall, and glyphs advance a fixed 8 columns (the font carries its own spacing). With square pixels it looks stretched and bold. A 320-wide VGA mode can only show it like that, which probably explains the DOS port's poor legibility; the glyph bytes are identical on both.
  - **Plaque:** as in the original (checked against a longplay), an orange rectangle with faux bevels, light top and left, dark bottom and right, fitted tightly around the monospace text. The colours are picked by eye and still to be matched against a capture.
  - **Scroll:** a parchment style (`ui::Style::Scroll`) is kept for readable scroll items, which come with the party.
  - Level 1 has two signs stacked at (25.875, 17.5) (10014 "BEYOND THIS POINT…", 12068 "THE SHADOWLANDS"); a click reads one of them.
- `U` / `T`: use / take the hovered object
- `[` `]`: level
- `L` lighting, `C` cutaway, `H` show hidden objects (tinted) and tint secret ones (wall bricks, which are drawn to blend into the wall, and destroyable walls), `V` tile variant, `G` floor tile edges (retail / seamless / grout; `--floor-edges 0-2`)
- `Space` pause, `F` ×8 speed, `M` supersampling 1×–4×
- Headless: `--hover X,Y` with `--shot` highlights what a cursor at that pixel would pick; `--use X,Y` operates it before `--ticks` run (e.g. to screenshot a door mid-animation).

## Verified
- Tests:
  - monsters roam 2000 ticks on every level without crossing a wall
  - a lever drives its gate and target (a timed door that opens and closes again)
  - all 13 populated levels are reachable from level 1 through transports, and every destination lands inside its level
- Screenshots: level 3 at the original angle, rotated 15°/70°, lit; level 1 in all 4 tile variants.

## Known gaps (next steps)
- Light occlusion by walls (shadows), and tuning of torch radii and falloff.
- Teleporters glow in the original: their init sets the torches' "lit" bit and light value +0x23 = 20. Only torches emit light here so far; this belongs in the planned "emits light" component (design.md).
- Monster chase and combat (needs the party); monster-to-monster collision; object footprints.
- Floor switches don't sum weights yet (no party, no carried items); pits and teleporters only work through `T`.
- The original tick rate.
- Pre-drawn 3D objects other than stairs (tables, columns, fountains, …) are still one fixed view.
- Facing for single-image objects is fixed (expected).
