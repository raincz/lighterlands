# Movement and collision (retail, Amiga SKR)

How everything that moves in retail Shadowlands moves and collides: monsters, party members, projectiles, thrown and dropped items, and objects carried off by pits and teleporters. This page documents the original only; decisions about the reimplementation belong in design.md.

Addresses refer to the Amiga SKR main program (`amiga-prog-4c42ea3d`, loaded at `$1000`); `tpit+$58` means offset `$58` in `tpit.obj` as `tools/dismod.py` prints it. Names come from [symbols/shadowlands-amiga-skr.sym](symbols/shadowlands-amiga-skr.sym). Positions are in 1/256 cell. "Box" means footprint half-extents.

**Confidence.** Statements without a tag were read from the code and checked instruction by instruction by an independent reviewer. **[inferred]** means reasoned from code and data but not fully traced. **[needs-emulator]** means it can only be settled at runtime; these are collected at the end with breakpoints.

## Summary

- **Retail has object collision.** Every step runs an object scan after the wall test. A mover is blocked by an object whose module class word (`+0x24`) has bit 15 set and whose box overlaps the mover's box at the new position. The one exception: the two already overlapped at the mover's old position.
  - **Solid:** all monsters except `trat`, the party, `ttable`, `tcolumn`, `ttree`, `tstairs`, `texit`.
  - **Not solid:** chests, items, doors, pits, floor switches, teleporters, rats.
- **Monsters** are blocked by walls, solid objects (including party members), stairs and exits, and, depending on flags in each record, by pits, teleporters and floor switches. When a monster walks into a living party member, it targets that member.
- **Party members** never block each other. They are blocked by walls and by every other solid object. Walking into stairs climbs them and walking into an exit transports the party.
- **Projectiles** stop on walls and on solid objects. The shooter is spared only by the old-position rule.
- **Height** (`+0x06`) plays no part in collision.
- **Walls** are tested with an asymmetric box rule (see [Wall test](#wall-test-box_wall_check-9b98)). Monsters with a full-cell box can't enter one-cell corridors at all.
- **`$CD5A` is not a movement check.** It is the mouse "screen point → floor" pick, which decides whether a click is a valid target. The level's outer walls are what closes it.

## Data the movement code reads

**Object record:**

| Field | Meaning |
|---|---|
| `+0x02` / `+0x04` | x / y |
| `+0x06` | signed height in screen pixels; drawn as a y offset (`$D752`) |
| `+0x08` | facing 0–7; bit 1 swaps the box axes |
| `+0x09` | transit timer |
| `+0x0C` | module |
| `+0x10` / `+0x11` | tick period / countdown |
| `+0x1B` | relative level (≠ 0: not on this level) |
| `+0x07`, `+0x14`, `+0x15` | state bits (per mover, below) |

**Module (type) fields:**

| Field | Meaning |
|---|---|
| `+0x20` / `+0x1E` | box half-extent x / y. Swapped when record `+0x08` bit 1 is set (`$986C`, `$9900`, `$9938`, `$152BA`). |
| `+0x24` | class word. Bit 15 = **solid**; bit 3 = transport (stairs, exit). |
| `+0x27` | bit 5 creature; bit 4 projectile; bit 3 excluded from pit scans; bit 1 excluded from teleporter scans |
| `+0x36` | bit 3 = **trigger on contact** |

| Module | Box x/y | `+0x24` | `+0x27` | `+0x36` |
|---|---|---|---|---|
| `tplayer` (party, built into main at `$18906`) | 40/40 | 8000 | 00 | 00 |
| `monster1`, `monster4`, `tlyncher` | 80/80 | 8000 | 20/28 | 50/70 |
| other monsters | 40/40 | 8000 (+bit 2 light: `monster3`, `tfireman`) | 20/28 | various, never bit 3 |
| `trat` | 40/40 | **0000** | 00 | 10 |
| `ttable` | 80/60 | C000 | 08 | 0 |
| `tcolumn` | 40/40 | C000 | 0A | 0 |
| `ttree` | 60/60 | C000 | 0A | 0 |
| `tstairs`, `texit` | 80/80 | C008 | 0A | 08 |
| `tpit` | 80/80 | 4008 | 0A | 08 |
| `tfswitch` | 80/80 | 4000 | 0B | 08 |
| `ttele` | 40/40 | 4404 | 0E | 08 |
| `tchest` | 40/40 | 0100 | 00 | 01 |
| `tfireb`, `twaterb`, `freeze`, `mine`, `tpcloud` | 40/40 | 0 or 0004 | 18 | 0 |
| `tmissile`, `tnonmat`, `tunlock` | 30/30 | 0 or 0004 | 18 | 0 |
| `tlightin` | 40/40 | 0004 | 18 | 0 |

**Map flags** (`$34B4C`, 64 bytes per row; row offsets from the word table `$330B4`):
- At load, `$3E24` stores `(planeA & 0x30) << 2`, and `$3E38` copies bit 7 → bit 3 and bit 6 → bit 2.
- **Collision reads only bits 2 and 3.** Bit 2 = the edge on the cell's low-x side, bit 3 = the edge on its low-y side. Doors toggle these bits (objects.md).
- **Bits 0–1 are the cell's light level:** 0 dark, 1 dim, 2 bright (party.md). The renderer shades floors and walls with them, and the monster light-zone step reads them.

**Reference position** `$33F46`/`$33F48` (`$FE8(a6)`): every mover writes its position before the step into this global (`$14CCE`, `$103D8`, `$10B7C`, `$D9C0`, and the projectile ticks). The object scan reads it for the "already overlapping" exemption.

## Wall test: `box_wall_check` `$9B98`

The function is api `$10E`.
- **Inputs:** d0/d1 = centre, d2/d3 = half-extents (only their low bytes are used).
- **Output:** Z=1 free, Z=0 blocked. a1 is always −1, meaning "a wall" to callers. On a block d7 = 4·k, with k computed below.

It computes four crossing bits from the **low bytes** (sub-cell position) only (`$9BBA-$9BDC`):
```
k = 0
if (xl + hx) carries out of the byte and the result != 0 : k |= 1    ; reaches cell x+1
if (xl - hx) borrows, or == 0                             : k |= 2    ; reaches cell x-1
if (yl + hy) >= 0x100                                     : k |= 4    ; reaches cell y+1
if (yl - hy) borrows                                      : k |= 8    ; reaches cell y-1
jump table $9BE6 + 4k
```
**The box edges are asymmetric.**
- Touching the low-x edge (`xl == hx`) or the high-y edge (`yl + hy == 0x100`) counts as reaching the neighbour.
- Touching the high-x edge or the low-y edge does not.

The 16 cases test exactly the wall segments that lie inside the box, including all four segments at a shared corner. Any one set bit blocks. In the table below, `B(o,b)` = bit b of the map-flag byte at offset o from the cell, and `A(o)` = bits 2|3 of that byte.

| k | reaches | tests |
|---|---|---|
| 0 | — | free |
| 1 | +x | B(+1,2) |
| 2 | −x | B(0,2) |
| 3 | ±x | B(0,2) B(+1,2) |
| 4 | +y | B(+$40,3) |
| 5 | +x+y | B(+1,2) B(+$40,3) A(+$41) |
| 6 | −x+y | B(0,2) A(+$40) B(+$3F,3) |
| 7 | ±x+y | B(0,2) B(+$3F,3) A(+$40) A(+$41) B(+1,2) |
| 8 | −y | B(0,3) |
| 9 | +x−y | A(+1) B(−$3F,2) B(0,3) |
| 10 | −x−y | A(0) B(−1,3) B(−$40,2) |
| 11 | ±x−y | A(0) A(+1) B(−1,3) B(−$40,2) B(−$3F,2) |
| 12 | ±y | B(0,3) B(+$40,3) |
| 13 | +x±y | A(+1) A(+$41) B(−$3F,2) B(0,3) B(+$40,3) |
| 14 | −x±y | A(0) A(+$40) B(−$40,2) B(−1,3) B(+$3F,3) |
| 15 | all | A(0) A(+1) A(+$41) A(+$40) B(−$40,2) B(−1,3) B(−$3F,2) B(+$3F,3) |

There is no map-extent test: the outer walls close the level.

**Consequence for big monsters.** A box of 0x80 always reaches a neighbour on both axes.
- In a one-cell corridor, a 0x40 box fits only at `xl ∈ [0x41, 0xC0]`. A 0x80 box (`monster1`, `monster4`, the Lyncher) fits nowhere.
- So they can never enter a cell walled on two opposite sides, and can't stand centred next to a wall on a cell's low-x or high-y edge.
- All 43 placed 0x80 monsters start in open ground, according to an exact model of `$9B98` run on the baked levels (the reviewer didn't re-run it).

Other users of `$9B98`, without an object scan:
- `tpcloud` (box 0x40) and `tunlock` (0x20), which pass the box explicitly;
- the melee reach probes `$114D0` (party) and `$11554` (monsters), see monsters.md;
- the drop nudge `$9860`.

## Object scans

| Entry | What it does |
|---|---|
| `$9942` | walls, then objects 0..N (`$995A`), box from d2/d3 |
| `$992C` (api `$FE`) | the same, but the box always comes from the mover's module; the caller's d2/d3 are overwritten |
| `$98F4` | walls, then objects **4..N**: the party step check, which skips the four party members |
| `$994E` (api `$BA`) | walls + solid objects, skipping a0 and a6. Nothing in main or any module uses it. |
| `$9B2A` (api `$62`) | party members or creatures overlapping a box; used only by `mine` |
| `$9AC0` | creatures, solid, not dying; used by the party's melee reach |

Return values: Z=1 means free. Z=0 means blocked, with a1 = the blocking object, or −1 for a wall.

**Trigger marking happens first:** the scan sets the trigger's `+0x07` bit 7 before any mover test, so every mover that overlaps a trigger wakes it, blocked or not.

**The scan loop** (`$9966-$99C6`), for each candidate a1 (the mover is a0):
```
skip if a1 == a0; skip if type(a1) < 0 (hidden); skip if a1.+0x1B != 0 (other level)
skip unless module(a1).+0x36 bit 3 (trigger) or module(a1).+0x24 bit 15 (solid)
(ox,oy) = a1's box, swapped by a1.+0x08 bit 1
overlap iff |a1.x - x| < ox + d2 and |a1.y - y| < oy + d3        ; strict
```
**On overlap** (`$99C8-$9A4E`):
```
if trigger:
    bset #7, a1.+0x07                  ; "touched": wakes the trigger's own tick
    if mover is a party member (type 0): goto SOLID
    pit (0x17) or mine (0x2A): blocked iff mover.+0x14 bit 1
    teleporter (0x14):         blocked iff mover.+0x14 bit 4
    floor switch (0x13):       blocked iff mover.+0x07 bit 1
    stairs, exit:              blocked
    (these blocks are final: no old-position exemption)
SOLID:
    not solid -> next candidate
    if a1 also overlaps the mover's box at the reference position $33F46: next   ; may separate
    blocked, a1 = this object
```
- The scan stops at the first blocker, so triggers later in the table aren't marked on that call.
- `mine` has `+0x36 = 0`, so the mine case is dead code.
- **What the scan ignores:**
  - height: no test of `+0x06`;
  - transit: objects in teleport transit (`+0x09`) still block;
  - death: a dying monster blocks until its death script removes it. A dying party member blocks during its death animation. After that its record becomes type `$FFFF` and stops blocking (combat.md).

**Who blocks whom** **[inferred]** from the scan rules and the class table:

| Mover \ other | party | monster | rat | table/column/tree | stairs/exit | pit | teleporter | floor switch | chest/item/door |
|---|---|---|---|---|---|---|---|---|---|
| monster | block | block | pass | block | block | iff mover `+0x14` b1 | iff `+0x14` b4 | iff `+0x07` b1 | pass |
| party member | pass | block | pass | block | climb / transport | pass, marks | pass, marks | pass, marks | pass |
| projectile | block | block | pass | block | block | pass\* | pass\* | pass\* | pass |
| thrown item | block | block | pass | block | block | pass | pass | pass | pass |

\* The launch code clears the projectile's `+0x14` and `+0x07`, so the trigger flags are never set.

"Block" between two solids always carries the exemption: if they already overlap at the mover's old position, they don't block.

## Monsters

**Rate.** The object loop (`$FA96-$FAE6`) ticks an object only when its countdown `+0x11` is 0, then reloads it from `+0x10`.
- So the monster AI, and with it each step, runs every `+0x10 + 1` game ticks. In the data `+0x10` is 0, 1 or 2.
- Script command `87 t` sets `+0x10 = t`.
- Freezing adds to `+0x11` (monsters.md).

**Step table** (`$152F4`, copy at `$1541E`), facing → (dx, dy) in 1/16 cell: 0 (0,−16), 1 (16,−16), 2 (16,0), 3 (16,16), 4 (0,16), 5 (−16,16), 6 (−16,0), 7 (−16,−16). In practice monsters only face cardinals (monsters.md).

**Plain step** (`$15296`):
```
(nx,ny) = pos + step[facing]
box = module (+0x20,+0x1E), swapped if facing bit 1
if !territory(nx,ny): blocked, a1 = -1           ; $15474, centre point only
if $9942(nx,ny,box) blocked: blocked, a1 = blocker or -1
pos = (nx,ny); api_86 ($FCB8): the carried item follows
```
The territory test checks `home_x·256 ≤ nx < (home_x + range_x)·256`, and the same for y. Home is at `+0x1E/+0x1F`, range at `+0x12/+0x13`, both in cells.

**Light-zone step** (`$15316`). It applies to monsters with `+0x07` bit 5. Let L(c) = map flags of cell c & 3 ≠ 0, and *wanted* = `+0x07` bit 2.
```
if L(current) != wanted: set +0x07 bit 6; step freely (plain step)
else: clear +0x07 bit 6
      if L(destination centre) == wanted: plain step
      elif ($35379 & 7) == 0 and chasing ($15314 != 0): plain step   ; ~1/8, only in chase/pursuit
      else: blocked, a1 = -1
```
- `$35379` is the low byte of the shared RNG state, read **without** stepping the generator. So the "1 in 8" depends on whatever drew a random number last.
- `+0x07` bit 6 halves the monster's attack in the to-hit roll (monsters.md).
- **Data.** 144 of 235 monster records have bit 5, every one of them with bit 2. Taken literally: they roam freely while their cell has light bits 0, but once in a cell with bits ≠ 0 they won't step back into a 0 cell, except now and then while chasing.
- With bits 0–1 = light (0 dark), this means **light-sensitive monsters keep to lit cells**: a torch-lit or daylit area holds them. In darkness they roam freely, at half attack.
- **Confirmed in play** (DOS, retail-checks M1). An Anubis kept within the party's torchlight stayed inside the lit area and inside its territory box, pacing at the box's edge. When the party came within reach, it went straight for them and attacked.

**Step outcome** (the AI's reaction is described in monsters.md):
- A blocked step returns a1 = the blocker, or −1 for walls, territory and the light rule.
- Only "a1 is a living party member" gets special handling: the monster targets that member.

**Trigger avoidance in the data.**
- `+0x14 = 0x12` (avoids pits and teleporters) on 151 of 235 records. The rest: `0x00` ×72, `0x08` ×6, `0x02` ×3, `0x1A` ×2, `0x10` ×1.
- `+0x07` bit 1 (avoids floor switches) on 153.
- 63 records have neither (trat 17, monster1 17, monster7 11, tmummy 7, monster6 5, monster2 3, monster5 2, tvalk 1). These walk onto all three.
- A creature caught by a pit gets HP 0 and is moved to the pit's destination (`tpit+$170-$178`).
- Whether anything changes these bits at runtime: **[needs-emulator]**.

**Monster vs monster.** All monsters except rats are solid, so they block each other. Two already overlapping may move apart (or through each other) until they separate. Rats block nothing but are blocked by solids.

**Scripts don't move monsters.** Script commands `80`/`81`/`82` add to x/y/z with no collision test (`$11308`, `$11312`, `$1131C`). No monster script uses them on purpose. But `monster7`'s script 6 has no terminator and runs on into the module's tick code, whose bytes decode as `80` commands. Whether retail ever plays it past its end: **[needs-emulator]**.

## Party members

The party members are objects 0–3: type 0, module `tplayer`, box 0x40, solid.
- `+0x16` points to a control block ("ctrl"):

  | ctrl field | Meaning |
  |---|---|
  | `+0x00` / `+0x02` | walk target |
  | `+0x04` | target object |
  | `+0x08..` | 17 inventory slots |
  | `+0x30` | blocked counter |
  | `+0x32` | map-cell pointer |
  | `+0x3C` | strength |
  | `+0x44` | damage taken |
  | `+0x5C` | level |
  | `+0xA0` | carried weight |

- `$358E0` points to the leader (the controlled member).
- `$B5F8` is a constant table of the four member pointers.

**Commands.** UI handlers build a 16-byte command (`$339C0`: word cmd, word member, x, y, …). `$138CE` queues it (6 entries at `$33960`).
- Each tick `$13492` dispatches the queue. A command is taken off the queue *before* the test that the member's script `+0x1C` is < 2 (idle or walking), so **commands for a busy member are dropped**, not deferred.
- **Walk** (command 0, `$13508`) sets `+0x14` bit 1 and the ctrl target. The other walk-like commands also set action bits and a target object.
- **Attack** (command 6) also starts the walk and sets `+0x10` to 0 or 2.
- Click positions come from the pick (`$CA64`), already rounded to 1/8 cell.

**Walking** (`$1028E`, each tick for a member with script 0/1 and `+0x14` bit 1):
```
if +0x07 bit 1 was set (bclr): arrive
if +0x23 (detour countdown) != 0: count down; if still != 0 goto DETOUR
if an action is set: follow ctrl.+04 target (cancel if hidden or carried; a fixed target, module +0x24 bit 14, isn't followed)
d = (ctrl target & $FFE0) - pos; if d == 0: arrive
dir = ((atan256(d) + 0x40) & 0xE0) >> 5        ; 8-way
if dir != facing: turn 45° toward it; return    ; a member turns or steps, never both
DETOUR: if +0x23: try the direct cardinal toward the target first ($98F4); take it if free
STEP ($10B4C); inventory follows ($10A5A); cell-change hooks ($10470)
if blocked this tick: clear the action bits; arrive (stop walking)
```
- **Step** (`$10B4C`): 0x20 per axis on the facing (`$10C94`), or 0x10 when overloaded (`+0x07` bit 6, `$10CEE`). The test is `$98F4`, which ignores the other party members.
- **Lattice.** Targets and steps are multiples of 0x20, so members move on a 1/8-cell lattice. When overloading ends, x and y are snapped to it again.
- The 8-way binning truncates rather than rounds **[inferred]**: direction 2 (+x) covers [0°, 45°) towards +y.
- **When blocked:**
  - **Wall:** ctrl `+0x30` += 1, then the detour.
  - **Stairs:** the member climbs. Followers are sent to the stairs. Facing = stairs frame × 2, `+0x1D` = the same, script 0x0B. The position is set into the stairs (`$10C18`: frame 0 (+0x20,+0xC0), 1 (−0xD0,+0x30), 2 (0,−0x60), 3 (+0x70,+0x10)). Then it falls into the blocked path. The level change comes at the end of the script, in `party_land` (`$FF6A` → `$FF84` → `$FFC0`).
  - **Exit:** sound 0x17. The member moves to the exit's destination (`+0x16/+0x18`) at a fixed quarter-cell spot per member (`$10C10`: (0x40,0x40) (0xC0,0x40) (0x40,0xC0) (0xC0,0xC0)), on the exit's level `+0x12`.
  - **Creature:** `monster_alert` `$1527A` makes the creature target this member (state 5, unless it is already in melee). With an attack order, the member faces the creature and takes it as its target.
  - **In every case** the member stops walking.
- **Detour** (`$10DA0`). It applies to every follower, and to the leader only when its action targets a creature.
  - It picks the side perpendicular to the main direction to the target: −x/+x when the target lies mainly along y, −y/+y otherwise. The side is the one toward the member being followed.
  - It walks that way for `(rand & 7) + 6` ticks (doubled when `+0x10 ≠ 0`), trying the direct cardinal first each tick.
- **Encumbrance** (`$E178`): weight = Σ `+0x1A` of the 17 slots. It includes the contents of containers (types 2 and 0x0F) recursively, and bones count ×4. The total goes to ctrl `+0xA0`. Overloaded when weight > `(strength + 30)·4`, with a byte add for strength + 30.

**Formation** (`$10EF4`, every tick while the leader has `+0x14` bit 5):
- Two 4×4 grids at `$35356` hold member numbers. They are copied from a preset bank (`$3529A`, chosen in the inventory screen).
- A follower's target = the **leader's current position** + its grid offset from the leader, rotated by the leader's facing (`$10FDA`, 0x80 = 1.0), & `$FFE0`. One grid step = half a cell.
- **Skipped:** members on another level, in transit, busy, or whose cell isn't visible.
- **The rest** get `+0x07` bit 3 and a queued walk.
- **Stairs** (when the `$10FD6` byte ≥ 0): every follower goes to the stairs.
- Once a follower stops walking, it copies the leader's facing.
- How the UI fills the grids: **[needs-emulator]**.

**Landing** (`party_land` `$FF84`):
- **After a fall** (script 0x10): damage `$11922(5, 0x14)` is added to ctrl `+0x44`.
- **Then, for falls and stairs alike:** position = the target object's `+0x16/+0x18`, at the quarter-cell spot per member (`$FFFC`), on level `+0x12`.

## Pits, teleporters, floor switches

These are woken by movers: the object scan sets their `+0x07` bit 7 on contact. `$FB28` sets the bit on every trigger after a gate "show" action, so they all rescan.

- **Pit** (`tpit+$58`). After a touch it scans for 4 ticks with a box of 0x60 against each object's module box.
  - **Skipped:** hidden objects, other level, airborne (`+0x06 ≠ 0`), in transit, carried, wall-mounted, and module `+0x27` bit 3. That bit is set on `monster3`, `monster4`, `monster5`, the Lyncher and tables, so **those never fall into pits**.
  - **A party member:** sound 0x1F, the fall script 0x10, position = the pit's own position; it lands later (see Landing).
  - **Anything else:** moved to the pit's destination and level. A creature also gets HP 0. A creature's territory is **not** updated.
- **Teleporter** (`ttele+$88`). It works in two phases.
  - **First overlap:** sets the object's `+0x14` bits 2 and 7. Bit 7 makes the object loop skip the object's tick and freezes a thrown item.
  - **Later overlap** (bit 2 already set): teleport.
    - The object gets `+0x14` bit 3 (hidden) and 22 ticks of transit, then the destination position.
    - **To another level:** transit 0. Projectiles are destroyed; other objects go through `api_8e`.
    - Sound 0x17.
    - **Party members:** quadrant spots (`ttele+$24C`); their state is reset.
  - The teleporter re-arms itself on every overlap, so it keeps scanning while anything stands on it. Height isn't tested: airborne objects are teleported too. Neither is transit: an object still flagged from a previous teleport can be sent on at once.
  - A gate hide is deferred one tick, then sends whatever is already in phase 1. Every gate show/hide wakes all triggers on the level, so a teleporter that appears under something sends it (interaction.md).
  - **Creatures** go through `api_3a` (`$FC72`): if the landing point is outside the creature's territory, the territory becomes an 8×8 box at (cell − 4), clamped at 0.
- **Transit** (`$FD3E`): `+0x09` counts down instead of the object's tick. At 2, bits 7 and 3 of `+0x14` clear (the object reappears). At 0, bit 2 clears and the light is recomputed.
- **Floor switch** (`tfswitch+$122`). It sums `+0x1A` of the objects overlapping its 0x40 box, ×4 for bones and party members, skipping airborne objects and objects in transit. It is pressed while `+0x16 ≤ sum ≤ +0x18`.
  - It rescans only for 4 ticks after a touch.
  - **[inferred]** An item taken off the plate without anything touching it leaves the switch as it was.

## Projectiles

- **Launch** (`$140B2`):
  - velocity in `+0x16/+0x18`, built by `$13844`, which scales (dx, dy) to a length using `max + min/4`;
  - height `+0x06` = 6 for most spell projectiles (freeze, mine and lightning 0, poison cloud 8), 8 for arrows;
  - the trigger flags `+0x14`/`+0x07` cleared.
  - Monster ranged attacks: monsters.md.
- **Fireball** (`tfireb+$E8`):
  - **Each tick:** `$33F46` = position, then api `$FE` with its module box 0x40.
  - **When blocked** (wall or solid object): sound 0x16, burn frames, and area damage (api `$B2`, pattern `$6A(a6)`) of `+0x1E` at the impact cell.
  - The shooter isn't hit only because the old-position exemption applies at launch **[inferred]**.
- **Arrow** (`tmissile`, from the party bow `$105AA`):
  - **Damage:** `$1076C[min(15, d)]` = 4 8 12 16 16 20 20 20 24 24 24 24 28 28 28 28. It starts one step ahead and waits `+0x29` ticks.
  - **Box:** 0x30.
  - **On a creature or party member with HP ≠ 0:** damage = `+0x1E − armour[(+0x22)/10]` (table `tmissile+$126`), applied only if > 0.
- **`twaterb`** moves like the fireball. **`freeze`** moves every 2nd game tick and steps half a velocity on impact. **`tnonmat`** vanishes on walls with no effect (magic.md).
- **`tpcloud` and `tunlock`** test walls only, so they pass through objects. `tunlock` stops on a lever or lock.
- **Triggers:** projectiles are non-party movers with their trigger flags cleared. They explode on stairs and exits, fly over pits and switches (marking them), and can be teleported.

## Thrown and dropped items

**Throw** (command 5, `$135BA`):
- **Velocity:** 0x40 toward the target.
- **Flight time:** `octlen(d) >> 6` ticks, capped at `max(6, R[strength] − (weight/4 − 4))`. R (`$13695`) runs 8…25 for strength 1–99; R[0] reads a variable.
- **Slot:** one of 8 at `$358E6` (14 bytes: timer, vx, vy, object, thrower). The item gets height 0x12.

**Flight** (`$D96A`, every game tick):
- **Move:** new position = position + velocity, through `$9942` with a fixed **0x40** box (not the item's own).
- **Hits:**
  - a creature loses `rand(1..4)` HP (1 if the item weighs < 4), clamped at 0;
  - a party member adds the same to ctrl `+0x44`.
- **On a hit or a wall:** velocity 0, timer capped at 8.
- **Height:** follows `$DAA8[timer]` (0 3 6 9 12 15 17 18 18…).
- **Landing:** when the timer runs out, the position is snapped to 1/8 cell and sound 0x11 plays.
- **Teleporter:** slots whose item has `+0x14` bit 7 (teleporter phase 1) are frozen.

**A quirk in the flight scan.** The scan's mover register is the *slot*, not the item (`$D96A`).
- Self-exclusion never matches, but item classes are neither solid nor triggers, so the item is skipped anyway.
- The trigger tests read slot bytes instead of item flags. Byte 7 = byte 1 of the item pointer (`0x04`, bit 1 clear), and byte `0x14` = the high byte of the next slot's pointer (0).
- So thrown items pass over pits, teleporters and switches, and stop on stairs and exits.
- **Exceptions:** slot 7 reads beyond the array (`$3595C`). On its last tick (timer 0) the slot counts as a party member **[needs-emulator]**.
- **Teleporters catch thrown items:** the flight marks the teleporter, its scan freezes the item, and the next tick sends it. On the same level the item reappears after the transit and keeps flying with its remaining velocity and time (interaction.md).

**Dropped items:**
- **Monster death** (`api_8a` `$113AC`): the carried item, which has followed the monster on every step via `api_86` `$FCB8`, is snapped to 1/8 cell. Then `$9860` nudges it 0x20 away from any wall that a thin probe finds on each of its four sides. There is no object test.
- **Party member death** (`$1004C`): the inventory is laid out in the member's cell at x = 0x60…0xC0, y = 0x40…0xA0.

## Height

`+0x06` is the only height. It is drawn as a screen-y offset, and is set by:
- thrown items (up to 0x12), arrows (8), spell projectiles (6);
- script command `82`;
- `$D940`, which clears it.

Only the pit and floor-switch scans test it. Collision, teleporters and damage ignore it. A crow's apparent height is in its sprite frames (monsters.md).

## Needs an emulator

| Question | How |
|---|---|
| A light-sensitive monster refusing to leave light | break at `$153EA`; in play: lure an Anubis from a torch-lit area into darkness |
| Formation presets: what the inventory-screen choices look like | break at `$E082`, dump `$3529A`; in play: screenshot each formation |
| Walking speed: the party's `+0x10` | watch `+0x10/+0x11` of objects 0–3 while walking |
| Does the AI ever change monster `+0x14` bits 1/4, `+0x07` bits 1/2/5? | break at `$99E8`, `$99FA`, `$9A0C` |
| `$1527A` writes `$0100` into the bumping *party member's* `+0x1C` | watch member `+0x1C` at `$1528E` |
| Floor switch staying on after an item is taken off | watch `tfswitch` `+0x14` bit 4 after a pickup |
| Thrown item from slot 7 / on its last tick over a pit | watch `$3595C` at `$99E8`; break at `$99D6` |
| `monster7` script 6 running past its end | break at `$11278` with type 37 and `+0x1C = 6`; watch `+0x1D` past 0x0C |
| A dying party member blocking monsters (only during its death animation) | break at `$9A4E` with a1 = object 0–3 and HP 0 |
