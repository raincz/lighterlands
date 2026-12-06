# Engine: the game, the editor and the shared crates

```
cargo sl --level 3                                     # Shadowlands in the editor (bakes from gamedata/ first if needed)
cargo sw --level 5                                     # Shadoworlds in the editor
cargo sl --level 3 --focus 38,44 --lit --shot out.png  # headless PNG
cargo play --game sw                                   # the game
tools/render_check.sh record | check                   # pixel regression check (below)
```
- **Aliases** (`.cargo/config.toml`): `cargo sl` / `cargo sw` run the editor (`ll-editor`) with `--game shadowlands` / `--game shadoworlds`, `cargo play` runs the game (`lighterlands`), and `cargo import` runs the importer.
- **Choosing the game:** `--game G` (`sl`/`sw` for short; default Shadowlands) opens `assets/baked/G/`, baked or updated from `gamedata/G/` first when its fingerprint doesn't match (importer.md).
- **Choosing a bake:** `--data DIR` opens one directly, as it is. Its `bake.json` names the game, and the engine reads the game from there, never from the flag.
- `--help` lists all options.

Rebaking is automatic. With `--data`, the front end still checks `bake.json` → `format` against `BAKE_FORMAT` and refuses an older bake.

## Crates
- **`ll-sim`**: deterministic world simulation, built only from the baked format.
  - **Retail types:** the sim and the renderer branch only on an object's behaviour components (`behaviour.rs`, bake `types.json`: motion, gate input, removes wall, transport, frame cycle, light, never drawn, secret, monster, solid, trigger, touch (pit / teleporter / plate), pit- and teleport-proof, deferred hide, sentient (retail's creature bit), pursuit speed-up, ranged attacks, missile) and its `Mount` (wall, edge, floor, upright, wall_upright, rail, box), which the importer's game profile assigns. The `Archetype` (door_swing, lever, teleporter, monster…) is the profile's label, kept for debugging, tests and the editor, like the retail type id and name. Runs at a fixed tick (`TICK_HZ` = 12.5, a placeholder until play-testing: the rate is ours to choose, design.md; retail rates in party.md).
  - Levels: tiles with wall faces and blocked edges.
  - Objects: hidden/shown state, on/off state, door edges.
  - The gate/event engine: `logic.rs`, a port of `$2D9C`/`$2B8C` including the bit-8 re-arm flag, in retail order (object tick, input signals, event pass, gate pass; an event with delay D runs on the (D+1)-th pass), with self-resets (`$2B46`) and the re-arm by levers and doors. Departures: no queue limit, a released revert-on-release gate applies its inverse once (from level start), bricks re-arm their own gate (deviations.md D-G3, D-G4, D-G6).
  - **Collision** (`collision.rs`): retail's wall test `$9B98`, exact (asymmetric box edges, the 16-case segment table), and one object scan for every mover (`step_check`): the party's `$98F4` (members skip each other) and the monsters' `$9942` (party members first, as objects 0–3, solid). Strict overlap, triggers marked touched, solids block unless already overlapping at the old position; for monsters a trigger blocks per the record's avoid flags (pits, teleporters, plates) or always (stairs, exits).
  - **Triggers** (movement.md, Pits, teleporters, floor switches): woken by a touch, by every gate show/hide and by their INIT at every level entry. Pits scan 4 ticks (0x60 box): members fall (script `$10`'s 5 frames, then `rand_range(5, 20)` damage from `Rules::falls` and the landing spot), anything else is moved, creatures with HP 0. Teleporters catch (frozen) then send the next tick: 22 ticks of hidden transit on the same level, none across levels; members land on their quarter-cell spot, creatures get a new 8×8 territory outside their own; a gate hide is deferred one tick and sends only what was caught. Plates weigh for 4 ticks after a touch (members ×4) and keep their state otherwise (D-O8 open). An object sent to another level joins that level's object list (built if never visited); its old record stays, `gone`, so gate indices hold (D-O12). The view follows the leader to its new level at the end of the tick.
  - **The party** (`party.rs`): for now only the wizard (design.md, Wizard mode), kept in `World::party`, not in a level's object list. It walks as a retail member: an 8-way direction with retail's truncating sectors, one 45° turn per tick or one 0x20 step on the 1/8-cell lattice, stopping at the first wall or solid. Stairs and exits take it at once to their destination's landing spot (retail first plays the climb); shown teleporters send it and open pits drop it, as retail members. Orders: `order_walk`, `order_stop`, `move_member_to` (teleport).
  - Levels persist: a level left keeps its objects, walls, gates and pending events, frozen until it is entered again (D-G2).
  - Doors open and close their cell edge.
  - **Monster AI** (`monster.rs`, monsters.md, The AI): retail's states 0–8, the members of `World::party` on the level as targets. The AI runs every `+0x10 + 1` ticks (`$FA96`). Wandering: the d16 decision (`$151F8`; a d16 turn is a one-tick pause), 16-unit steps with retail collision and the territory box, the walk script run only after a step that went through, a blocked walk turning 90° once, a walk into a living member targeting it. Look (state 3) scans every `(10 − n)·4` look ticks: a living member on the level, inside the territory and in the cell line of sight (`light::line_of_sight`, `$15770`, within `+0x2C`) is targeted. Chase (5): greedy cardinal steps (x until within a quarter cell, then y), melee within half a cell, the ranged roll from 4 cells with its cooldown, giving up (look) at any block but a living member, which it targets for melee. Pursuit (6) when sight is lost: straight on for up to 127 steps, with the speed-up (`$15554`). Melee (7): cooldown `10 − aggr`, the reach probe (`$11514`), script 2 with the blow on event 1. Ranged (8): script 6, the release on event 1 (see Combat). The light-zone step (`$15316`): a light-bound monster in its wanted light steps out of it only chasing or pursuing, when the RNG state's low 3 bits are 0. A member walking into a creature alerts it (`monster_alert`). Death: HP 0 plays script 3 at period 1; its event 2 frees the record (kept in place as `gone`) and drops the carried item. Departures: D-M3 (melee keeps its target), D-M4 (no reach through walls), D-M5/D-M6 (alerts reset a leftover script; scripts wrap at their end), D-M8 (any exit from pursuit undoes the speed-up), D-F1 (the alert leaves the member alone).
  - **Combat** (`combat.rs`, combat.md, monsters.md Combat formulas): a melee blow (`$15142`) whose target is still in reach runs `to_hit` (`$115BE`) through `World::rules`: the monster's attack, halved outside its wanted light, against the member's `armour`; the d100 roll steps the RNG and the damage (`$151B8` class, the armour band cut) reads the state it left, as retail. Members take hits as pending damage (`World::damage_member`), counted whole in `Member::damage_taken`, before FORCE would soak its share (members have no HP or FORCE yet). A ranged release draws `((rng & $15) + 1) mod 3` and fires the first attack the type has (`attacks`): one fireball (`$155C2`) or a volley of three spread by `volley_spread` (`$1569C`), of power attack + 3, from the monster's position at the target's (`vec_toward`, 64 units a tick on an axis). Missiles (`missile`, `tfireb+$A4`) fly through the object scan until a wall, a solid (members included) or a stairs/exit blocks them, then burst: area damage (`area_effect` `$143C2`, the 13-cell diamond cut by walls, `d − (d/4)·f`) on the members and creatures (`sentient`, HP ≠ 0) of this level only (D-S1), then burst frames every 2nd tick. Spent missiles' slots are reused, nothing else's. Monster HP: `damage_monster` (down to 0; death on its next AI tick), `kill_monster`. Carried items (`carried`, record `+0x14` bit 0: monster loot, container contents) aren't drawn or picked, follow their carrier on every step and through pits and teleporters (`api_86`; plates still weigh them), and drop at the death, snapped to 1/8 cell and nudged off walls (`$113AC`, `$9860`). Events aimed at a freed record are skipped (D-G1).
  - **Cell light** (`light.rs`): per cell 0 dark, 1 dim, 2 bright, recomputed every tick from the emitters' record light (`glow`: torches, teleporters' and altars' one-cell dim marks, lit monsters) and outdoors the day's base light, spread by design.md's model (D-L2, D-L3: bright where 16·d ≤ I, dim one cell further, within the source's line of sight; torches give retail's exact patches). Play reads it (the light-zone step); the renderer doesn't yet (D-L1).
  - The animation-script interpreter (events cleared each step, scripts wrapping at their end: D-M6).
  - **Rules as data** (`rules/`): `Rules` compiled in from `crates/ll-sim/rules/<game>.toml` (retail Amiga values, each citing balance.md; Shadoworlds `inherits = "shadowlands"`; no runtime override, the editor changes values in memory), clamped lookup tables (`Table`, `Bands`), the per-game `GameRules` trait (to-hit, damage, spell damage, FORCE soak) and a generated Markdown rulebook (`rulebook::render`). The world holds the game's `GameRules` (`World::rules`, `game_rules(game)`): combat and falls go through it.
  - The original's LFSR random generator.
- **`ll-render`**: the wgpu renderer (world, objects, sky, supersampling), its camera, asset loading, the message overlay (`ui`), headless capture (`capture`, `save_png`) and the window surface (`surface`). Shared by both front ends; headless rendering works on lavapipe.
- **`ll-input`**: input to commands, shared so the editor can play with the game's controls: the cursor picker (`pick`), what a click means (`Command`: read, travel, operate), the free camera's keys (`CameraControl`), zoom and view reset.
- **`ll-editor`** (from the old `ll-client`): the debug viewer, growing into the editor (design.md, Front ends). All debug controls, `--shot` and the headless debug flags.
- **`lighterlands`**: the game. Without a party yet, a lit camera over the running world on the game's start level (`bake.json` `start_level`); signs can be read. `--level` and `--shot` are developer switches. **`--wizard [--at X,Y]`** plays the wizard (`cargo play --wizard --level 3 --at 22.5,49.5`): the view follows it, WASD / arrows walk it relative to the screen, a click walks it to the floor point (or reads a sign). The **wizard panel** (top right, a plaque-style menu, `ui::Style::Menu`) shows the wizard's step size in percent of a cell per tick (retail 12.5, i.e. `0x20`; `<` / `>` or `,` / `.` change it by 2.5 up to 50, the last step of a walk clamped to the target) and the damage it has taken in all (`Member::damage_taken`: falls, monster blows and missiles, before FORCE), then, under a rule, picks a cursor tool: 1 TELEPORT, 2 OPERATE (any lever, switch, plate, lock, slot, door or secret wall, no checks), 3 INSPECT (`World::describe`: state, parameters, gate wiring, pending events), 4 DAMAGE (the clicked monster loses 25 HP through `World::damage_monster`, Shift+click kills it with `kill_monster`; it dies as from any hit: death script, freed, loot dropped). The selected tool is drawn inverted and the cursor turns into a crosshair; clicking it or pressing its number again, or Esc, returns to the normal cursor. `--tool N` starts with a tool selected.
- **Simulation tests** (`crates/ll-sim/tests/`, helpers in `tests/common/`) pin retail behaviour, quirks included, each citing the doc section or emulator case it reproduces and the deviations.md ID where we depart. Settings: a retail level from the bake (`wizard_on(level, x, y)`, `by_id`), or a small synthetic level from a cell map (`synthetic`, `wizard_in`: `#` is rock), the Rust counterpart of `tools/testmap.py`. With the wizard, most emulator findings become scenario tests: put it somewhere, act, assert.
- **Pixel check:** `tools/render_check.sh record` renders 15 headless shots (both games, both binaries, the wizard panel, lighting, cutaway, hidden objects, door motion, hover, a sign) into `assets/render-check/golden/`; `check` renders them again and compares byte for byte. Record before a change that must keep the picture, check after.

## Rendering
- **Camera:** orthographic, pitch 30° (the original's 2:1 projection), rotatable yaw. `DEFAULT_YAW` (−45°: map x up-right, map y down-right) at zoom 1 reproduces the original pixel grid exactly.
- **Floors:** one quad per cell. The fragment shader maps world positions to the level's floor image in original screen pixels (see floor tile edges below), so floors rotate as true 3D without resampling the art.
- **Walls:** two-sided vertical quads on cell edges; the stored (`\\`) face goes on edges along y, the mirrored face on edges along x. Height comes from the unsheared row count.
- **Cutaway** (`C`): wall fragments between the focus point and the camera are discarded, leaving a 2-pixel orange line where the wall meets the floor (`cam_back` / `cam_right` test in the shader). Wall objects on cut walls disappear. In both retail games a cut door switches to its own outline frames (state | 4), while a cut wall is replaced by a fixed sprite (a base line, or in Shadoworlds palette 0 a wireframe; below).
  - **Retail Shadowlands** also cuts a fixed block relative to the leader, not every viewer-side wall. Confirmed in the emulator (`R4_shadoworlds_1`).
    - The routine is SKR `$C6FC`: a 6x6 block toward the viewer, plus corridor extensions of up to 6 cells.
    - A screen diamond 25 rows tall clips it. The view is larger than Shadoworlds' (315 synced view cells).
    - A cut wall is drawn as a fixed orange 2-pixel diagonal base line (16x8 sprites `$21AB0` / `$21A70`, colour 11). Our orange base line matches this look.
    - Our `cam_back` / `cam_right` test cuts beyond the 6-cell block, so it over-cuts in Shadowlands too.
  - **Retail Shadoworlds** cuts a fixed block around the leader, recomputed at every view setup. Confirmed in the emulator (`R3_shadoworlds_1`, `R3_shadoworlds_2`, `R3-shadoworlds/c3`, `c4`).
    - It cuts only the north walls of rows y+1..y+5 and the west walls of columns x..x-4.
    - Along open corridors the cut reaches up to 6 cells: north (east edges) and east (north edges).
    - A screen-fixed diamond about 21 cells wide clips it (`$E2FE`, `$E432`, `$E382`, `$E3DA`; bitmap `$E0EE`).
    - So level 5's east wall (column 50) is never cut, even at the south-east corner (`R2_shadoworlds_2`, `R2-shadoworlds/c3/cut-0..4.png`).
    - Our `cam_back` / `cam_right` test cuts every viewer-side wall in view, so beyond the 6-cell block it cuts more than retail.
  - Retail draws a cut wall as one of two fixed one-bitplane sprites, chosen by the level's palette word (`$4252`, `$B8B0`):
    - Palette 0: a see-through dotted wireframe of the whole wall (top line, base line, vertical dotted lines), sprites `$275F4` / `$27644`.
    - Any other palette: the base line only, sprites `$27694` / `$276E4`.
    - Seen at the level 12 start (wireframe, `R1-shadoworlds/c1/zoom-start.png`) and on level 5 (base line, `R2-shadoworlds/c3/cut-0..4.png`). Our orange base line stands in for both (see shadoworlds.md).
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
  - **Railings** (Shadoworlds type 77, mount `rail`; bake format 12):
    - **Kit:** a pipe rail in the air on posts, drawn per cell, with its shadow drawn on the floor.
    - **Split:** each frame is split by `iso::split_rail`:
      - **shadow:** the black pixels with nothing opaque beside them (the rail uses black only as a one-pixel outline);
      - **posts:** column runs long enough to be a rail crossing a post, plus their outline and base plate;
      - **rail:** the rest.
    - **Measured per type:**
      - the rail height: the median of the posts' foot-to-rail distance, 11 px;
      - the shadow's screen offset from the rail, (2, 9) px;
      - the pipe's **profile**: the 4 colours a post shows across its middle rows (a straight cut through an upright pipe, so its true width, 4 px). Reversed, it gives reddish on top, then light grey, white, and dark grey below, as the original rail is shaded. It is baked as a 1-texel-wide column per palette (`profile.pP.png`). The rail's own pixels aren't used: cut along the 2:1 line, they give a stretched, doubled sequence.
    - **Runs:** `iso::rail_runs` lays the rail's pixels onto its plane and finds the centre lines along map x and map z. They are snapped to the type's common lines, so neighbouring pieces meet exactly.
    - **Knees:** each post's foot is laid on the floor and moved onto the rail lines it stands under. A run ending near a post ends exactly at it; runs crossing a post (T-pieces) pass through.
    - **Drawing:** the rail's image is not drawn at all; drawn through the projection, its 2:1 pixel steps broke up when rotated.
      - **Pipes** (sprite mode 12): every run is a ribbon facing the camera, textured with the profile, so it looks round from any side. Its colours lie across it with the profile's first texel on the right of its direction. Both ends reach half a width further and are rounded, so pieces overlap smoothly.
      - **Chains:** collinear runs of neighbouring pieces form a chain (`rail_layout` in render.rs). Each chain runs away from the knee at one end, so its colours match the post there exactly. At the knee at its other end, the colours meet the post mirrored: the reddish and dark edges swap sides, while the white line, near the middle, carries on.
      - **Knees (mitres):** at a post, the pipes meeting there are mitred: the post and every run ending at or passing through it. Each fragment belongs to the pipe whose direction from the knee is nearest on screen, so the seams are the half-angle lines, from any view. Within half an original pixel of a seam, both pipes draw the same average of their two colours, so the seam is a soft 1-pixel blend whichever pipe wins the depth test. Corners and T-pieces (three or four pipes) work the same way.
      - **Shadows** (mode 13): a black strip on the floor along each run, 1/8 cell wide (the drawn shadow's two rows). It is moved by the fixed light offset that the drawn shadow's screen offset implies.
      - **Posts:**
        - Each post is a pipe too: upright, from just above its base plate to the rail's height, at its place on the rail line, mitred with the rail at the knee.
        - Its colours run dark grey, white, light grey, reddish from left to right, as the post's pixels are.
        - Only the base plate stays the original image (3 px up; below the foot it lies on the floor).
    - **At the default view** it closely matches the original railing.
  - **Furniture boxes** (mount `box`, per frame from the game profile; bake format 19): desks, beds and the filing cabinet in Shadoworlds; the wooden table in Shadowlands (`ttable` frame 0, 1.38 × 0.63 cells, 12 px high).
    - **Fit** (`iso::box_fit`): an axis-aligned box from the frame's silhouette (without its shadow) and its feet.
      - The leftmost and rightmost columns give the left and right top corners: the footprint's size and proportions.
      - **Legs** (the lowest pixels near the far left and right lie inside the outermost columns): they are the feet of the back-left and right legs, at diagonally opposite corners. Their floor points give the centre, and where they stand inside the footprint gives the legs' inset under the top, per axis. The Shadowlands table: 1.38 × 0.63 cells, 12.5 px high, legs in by 0.03 (x) and 0.09 (z).
      - **A solid box** (the outermost columns reach the floor): its art flattens the bottom corners, so the lowest row, the front corner on the floor, places it.
      - With the centre on the floor known, the top corners give the top's height.
      - Earlier versions placed tables from their lowest pixel taken as the box's front corner. It is the front leg's foot, standing in under the top, so the top sat towards the original viewer and slid off its rear legs when turned a quarter; a single inset for both axes still left it a little forward along z.
    - **Pixels** (`iso::box_pixels`): each pixel's view ray is cast at the box. It is either the top, the side along map z (at −x, drawn `\`), the side along map x (at +z, drawn `/`), or above the box (something standing on it).
    - **Shadow** (`iso::outer_shadow`): black with nothing of the object beside it *and connected to the outside of the image*, except short dark gaps with the object right above and below (a stool's leg under its seat, drawn in black), plus its soft edge: Shadowlands draws its shadows' border in a near-black teal, so near-black colours touching the shadow join it (and don't count as the object beside a black pixel). Enclosed black is part of the object (the cabinet's handle groove, the monitor's screen). Shadow on the top face (the monitor's) is filled from the nearest top pixel. Shadow on the floor or seen through the sides is dropped, so the floor shows under a desk.
    - **Drawing:**
      - the top is a rectangle over the footprint at its height (sprite mode 15), textured by `iso::box_top_rect`: 32 texels per cell, each coloured from the pixel where that point of the top shows at the original view, or from the nearest top pixel where that one isn't the top (the outline at the silhouette, under the monitor). Drawn as the frame's pixels on a plane, its pixel-stepped edges left see-through gaps or overhung the sides as it turned;
      - the two shown sides are straightened onto their planes (modes 4 and 5). The legs' planes stand in from the top's edge by the fit's per-axis **inset** (table tops overhang their legs); on the top's edge, the legs landed off their corners, and with the copies a corner got two legs.
      - **Slab and legs** (`iso::box_sides`): each shown side is split. Its top rows, filled across most of the face, are the top's thickness (slab, apron) and go on the top's edge plane; the rest (legs, rails) goes on the inset plane. With the whole side inset, the top's rim had no thickness and showed jagged holes.
      - **One leg per corner:** the copies on the opposite planes leave out the leg at their first end, since the other shown side already draws that corner's leg. Otherwise each hidden corner got two legs a pixel or two apart, visible even at the original view through the open underside. The side along map z also gives up its columns at the front corner below the slab: that leg belongs to the side along map x.
      - Single-pixel holes in the slab rows (where the shadow removal took the apron's dithered dark pixels) are filled from the left.
      - **Open:** legs are flat images on the side planes, so seen nearly edge-on (e.g. 120° from the original view) they thin to slivers. Upright cards at the corners, like the railing posts, would keep their width.
      - the two the original never shows are copies over the same span on the opposite planes. Seen from outside they are mirrored, which is how a symmetric piece of furniture looks.
      - What stands on top (the monitor; fewer than 8 stray pixels count as top) is a flat picture standing where its base meets the top, facing the original view (sprite mode 14, an upright card whose right vector is fixed to the original view's). It is exact at the original view and foreshortens as the view turns, like a flat object. Its lowest part, drawn over the top face, is painted on the top. A billboard turning with the camera made the monitor look like it came apart; painting it all on the top put its upper part past the desk's back edge, where a neighbouring desk covered it.
      - A box reaching past a wall of its cell (by its fit) is moved back inside, whole.
    - At the original view it matches the sprite, except that the drawn shadow is gone.
  - **Shadowless frames** (per frame from the game profile): baked without their drawn shadow (`iso::outer_shadow`), otherwise ordinary cards. Shadoworlds' chairs and Shadowlands' three-legged stool (`tcolumn` frame 4), which turn well as cards.
  - **Imposters** for everything else (monsters, items): upright cylindrical billboards.
    - **Below the ground line:** the part of the image below an object's ground point (its front base) lies flat on the floor towards the camera, by the inverse of the original projection. The default view is unchanged, and walls hide it like anything on the floor. Sprites crossing the ground line are drawn as two instances so each stays planar. Floors still never write depth, as in the original.
    - **Wall clipping:** a card is wider than most objects' footprints, so near a wall it would poke through to the other side. Cards are clipped at the walls and closed doors of their own cell, except where the cutaway removes that wall (there the original shows the whole object).
  - **Torches:** imposters at their wall line that always face you.
    - **Side:** the data encodes it by convention. The original only shows south faces of X-walls and west faces of Z-walls, so frame 0–3 torches sit on the wall line at (x.5, y.0) and belong to its south face, and frame 4–7 torches sit at (x.875, y.5), on the west face of the wall at x + 1.
    - **Depth:** each vertex takes the depth of the point where its view ray meets the plane 0.03 off the wall on the torch's side. From that side the torch is always just in front of the wall; from the other side the wall always hides it.
      - An earlier version used the same pixel offset *along* the wall instead. That disagreed with the billboard at oblique angles: the torch poked through to the outside (seen on level 2's map edge) and got cut by the wall from inside.
    - **Light:** each torch's light sits 0.15 off the wall on the torch's side, ready for wall occlusion. In the original, walls block light, diagonal corners included (party.md, Spreading).
  - Image sets: `facing_map[dir]` from the module (pixel bank per direction). Monsters use their heading relative to the camera (+2 directions per 90° of yaw); other objects use their stored direction (e.g. door orientation).
- **No floor outside the level** (a deliberate deviation, decided by the bake):
  - The map stores only north and west walls per cell, so the outer walls on the east and south edges stand on the inner edges of the last column and row. The first column never has a wall. The level proper is columns 1 to w−2 and rows 0 to h−2, in both games: no level has a wall or an object outside it (save Shadowlands level 1's two signs, placed beyond the map).
  - The original draws the floor of those border cells: Shadowlands a one-cell ring of floor outside the outer walls, Shadoworlds a strip of station floor around space. The bake gives them no floor (`floor` −1); the walls stored in them stay.
- **Beyond the level: the originals' beyond tile** (levels.md). Both games draw one tile on the edge ring and everything beyond the map: Shadowlands a fixed tile from its program, Shadoworlds a floor tile its level record names (`games::Beyond`). The bake shows it as endless ground, or as the sky when it is a sky tile:
  - **Ground** (Shadowlands; Shadoworlds 7–11, 13, 14): one large floor quad under the level; the floor shader samples the ground tile (the floor image's last layer, repeating on the diamond lattice) wherever the level has no floor pixel. It lights and turns like floor. Shadowlands' is the "dirt" speckle in the level's palette (source colours, as the original draws it); Shadoworlds' is a level floor tile at full light (on 7–9 the level's own floor, so the level blends into it; 10 and 11 use each other's, the original's choice).
  - **Sky** (Shadoworlds' station levels 1–6 and 12): the starfield around the stations is ordinary floor tiles in the map (tile 22), also the beyond tile. The profile names it a sky tile; the bake gives those cells no floor and the level a `sky` background, the tile reassembled into a seamless rectangle. The renderer draws it behind everything, unlit, at the world's pixel scale, in every pixel without floor, beyond the map too, as the PC version shows (stars where the map has its edge strip of station floor, behind level 12's elevator).
  - **Parallax:** the sky drifts by a small fraction of the world's scroll, `sky_drift` tiles (default 3, `--sky-drift N`) while the view crosses the level, and turns with the view about the screen centre, smoothly by the yaw (the drift is measured in the unturned view, so turning doesn't slide it). The originals keep it still.
- **The view stays over the level:** the camera focus is clamped to the level proper (x in [1, w−1], y in [0, h−1]) every frame and at start, whatever moved it (keys, teleports, `--focus`).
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
  - Shadoworlds (`tests/shadoworlds.rs`, skipped without a bake):
    - every level loads and runs;
    - monsters stay inside walls;
    - every transport lands inside its level, and all 12 populated levels are reachable from level 1;
    - a lever drives its gate.
- Screenshots: level 3 at the original angle, rotated 15°/70°, lit; level 1 in all 4 tile variants.
- The switch from retail type ids to archetypes (bake format 10) left 29 screenshots pixel-identical: every level, plus rotated, lit, hidden-shown, mid-door and no-cutaway views.

## Known gaps (next steps)
- **The cutaway cuts walls that hide nothing** (user, 2026-12-06): it is a fixed wedge from the focus towards the camera (`cut_away()` / `in_cutaway`), so it also nibbles walls beside or beyond the character, e.g. a wall north-west of it. The point of the cut is to show what walls would hide; a wall whose floor in front is fully visible must never be cut. Proposed rule (to confirm with the user, after phase 4c): cut a wall fragment only if the view ray through it, continued to the floor behind it, lands within a region of interest around the focus (a disc of about 2–3 cells). Then only walls that really hide that region are cut, at any yaw, along the outline the region throws onto them. Retail's fixed block is no model to follow here.
- Light occlusion by walls (shadows), and tuning of torch radii and falloff.
- Two light models: the renderer still lights from torches' `light` component (point lights through walls), while play reads the sim's cell light (`light.rs`, which has every emitter, teleporters included). design.md wants one field (D-L1). The cell light has no day/night cycle yet (outdoor levels are always day: base light 2), and torches don't burn. Party light (LIGHT, carried torches) waits for the inventory; meanwhile the wizard carries a full torch's light (`$24`, `party::WIZARD_LIGHT`), which play sees (light-bound monsters come to it) and the renderer draws at the wizard; the focus debug light shows only without a party.
- Combat, not yet: members have no hit points or FORCE (`Member::alive` is always true), so dying members, bones and the D-K13 block can't arise; the party's own attacks (melee, bow, thrown items, spells) don't exist, so only missiles, area damage and the wizard's DAMAGE tool hurt monsters. The strike attack (`$15620`, `tlightin` at the target; no retail module has it) does nothing. Missiles don't light their cell, have no height, and fire no sounds; no sounds at all (blow, hurt, alert, death), and no hurt detection (`+0x2E`, D-M7). Freeze isn't modelled. The death drop doesn't do retail's frame reset for items with module `+0x24` bit 3 (`$11408`). Container contents don't follow a container through a pit or teleporter (`contents_follow`).
- Shadoworlds' AI changes (shadoworlds-mechanics.md, Monsters: its own AI generator, the hurt reaction and first-tick aggro (D-W3), the chase gate for ranged monsters, the 4-attack table, ±32 steps for some modules) aren't modelled: its monsters run Shadowlands' AI.
- Triggers, not yet: container contents following a pit or teleporter (`contents_follow`); thrown items; height (airborne objects); bones ×4 on plates; a plate's gate/use request path (`tfswitch+$60-$88`, the debug OPERATE still toggles it, and its next weigh overrides); sounds.
- Worth an emulator check (user's play, 2026-12-06): crows (`monster5`, sight 1) notice a member only in their own cell, so they almost never bite; and a monster fireball's burst hits every creature in its diamond, so monsters next to the target (the shooter included) take it, which kills level-6 skeletons crowding the wizard. Both follow monsters.md as read; neither is confirmed for these cases.
- Small open points from the phase 4c review: missiles have no height, so pits and plates leave them alone only because `tfireb` is pit-proof and spawned balls weigh 0 (retail skips airborne objects, movement.md); a monster without animation scripts (Shadoworlds `teggs`) never lands a blow; `monster_alert` skips dying monsters (retail keys this on the death script, with the same outcome); the pit and teleporter scans skip carried items (movement.md doesn't say whether retail does; harmless, the item follows its carrier).
- The tick rate: `TICK_HZ` is a placeholder, to be tuned by play-testing (design.md).
- Pre-drawn 3D objects other than stairs (tables, columns, fountains, …) are still one fixed view.
- Facing for single-image objects is fixed (expected).
- Shadoworlds: see shadoworlds.md for what is not mapped yet (UI font, the new types, light sources).
