# Movement and collision (retail, Amiga SKR)

How everything that moves in retail Shadowlands moves and collides: monsters, party members, projectiles, thrown and dropped items, and objects carried off by pits and teleporters. This page documents the original only; decisions about the reimplementation belong in design.md.

Addresses refer to the Amiga SKR main program (`amiga-prog-4c42ea3d`, loaded at `$1000`); `tpit+$58` means offset `$58` in `tpit.obj` as `tools/dismod.py` prints it. Names come from [symbols/shadowlands-amiga-skr.sym](symbols/shadowlands-amiga-skr.sym). Positions are in 1/256 cell. "Box" means footprint half-extents.

**Confidence.** Statements without a tag were read from the code and checked instruction by instruction by an independent reviewer. **[inferred]** means reasoned from code and data but not fully traced. **[needs-emulator]** means it can only be settled at runtime; these are collected at the end. Claims marked "confirmed in the emulator" were run on Amiga SKR in FS-UAE (`tools/retail_run.py`, cases in `tools/retail_cases/`). Tick counts convert at about 11.5–12.2 game ticks per second on a stock A500 (retail-checks E2).

## Summary

- **Retail has object collision.** Every step runs an object scan after the wall test. A mover is blocked by an object whose module class word (`+0x24`) has bit 15 set and whose box overlaps the mover's box at the new position. The one exception: the two already overlapped at the mover's old position.
  - **Solid:** all monsters except `trat`, the party, `ttable`, `tcolumn`, `ttree`, `tstairs`, `texit`.
  - **Not solid:** chests, items, doors, pits, floor switches, teleporters, rats.
- **Monsters** are blocked by walls, solid objects (including party members), stairs and exits, and, depending on flags in each record, by pits, teleporters and floor switches. When a monster walks into a living party member, it targets that member.
- **Party members** never block each other. They are blocked by walls and by every other solid object. Walking into stairs climbs them and walking into an exit transports the party.
- **Projectiles** stop on walls and on solid objects. The shooter is spared only by the old-position rule.
- **Height** (`+0x06`) plays no part in collision.
- **Walls** are tested with an asymmetric box rule (see [Wall test](#wall-test-box_wall_check-9b98)). Monsters with a full-cell box can't enter one-cell corridors at all (confirmed in the emulator, retail-checks M2).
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
- **Confirmed in the emulator** (retail-checks M2, `tools/retail_cases/M2.py`). A `monster4` and a `monster1` chased a party standing in plain sight 5 cells inside a one-cell corridor. Both stopped centred at x = 20.5, in the cell before the corridor's mouth: there the box's +x edge lies exactly on the boundary, which doesn't count as reaching the next cell. The next 1/16 step reaches cell 21, whose west wall (the room wall beside the opening) blocks. Each blocked step put the monster into look; it re-acquired the party at the next scan and was blocked again, for all 1200 ticks of the run. A `monster7` (0x40) walked straight in and reached melee.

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
- **The overlap is strict, so exact touching doesn't count**, unlike the wall test, where touching counts as crossing. Confirmed in the emulator (`tools/retail_cases/R4_monsters_2.py`, `m2_L10a`): L10 `monster2`s `2C7B` and `2C7C` (box 0x40), which avoid teleporters (`+0x14` bit 4), stood at x 62.000, exactly 0x80 from `ttele` `2C79` at x 62.5 (box 0x40), for about 29,500 ticks. They were neither teleported nor blocked from that position.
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
  - death: a dying monster blocks until its death script removes it. A dying party member is still type 0 while its death script (3) plays, and the scan tests neither HP nor script, so it blocks monsters and every other mover until its death event. After that its record becomes type `$FFFF` and stops blocking (combat.md).
  - Confirmed in the emulator (`tools/retail_cases/R1_movement_8.py`). A `monster7` chasing member 0 stopped $80 from dying member 1. Only a living member gets "target it, state 7", so instead the monster gave up its chase (state 3). Each rescan onto another member was blocked again until it wandered off the line. In the control run a living member 1 in the same place was targeted, followed by melee.

**Who blocks whom** **[inferred]** from the scan rules and the class table:

| Mover \ other | party | monster | rat | table/column/tree | stairs/exit | pit | teleporter | floor switch | chest/item/door |
|---|---|---|---|---|---|---|---|---|---|
| monster | block | block | pass | block | block | iff mover `+0x14` b1 | iff `+0x14` b4 | iff `+0x07` b1 | pass |
| party member | pass | block | pass | block | climb / transport | pass, marks | pass, marks | pass, marks | pass |
| projectile | block | block | pass | block | block | pass\* | pass\* | pass\* | pass |
| thrown item | block | block | pass | block | block | pass | pass | pass | pass |

\* The launch code clears the projectile's `+0x14` and `+0x07`, so the trigger flags are never set.

Thrown item vs party "block" is confirmed in the emulator (`tools/retail_cases/R1_movement_2.py`, see [Thrown and dropped items](#thrown-and-dropped-items)).

"Block" between two solids always carries the exemption: if they already overlap at the mover's old position, they don't block.

## Monsters

**Rate.** The object loop (`$FA96-$FAE6`) ticks an object only when its countdown `+0x11` is 0, then reloads it from `+0x10`.
- So the monster AI, and with it each step, runs every `+0x10 + 1` game ticks. In the data `+0x10` is 0, 1 or 2.
- **Speed.** A step is 0x10 (1/16 cell), so a monster walks a cell in 16 × (`+0x10` + 1) ticks: 16, 32 or 48. Even the fastest (`+0x10` = 0, like retail `monster4`) walks at half party speed. Confirmed in the emulator (retail-checks T8, `tools/retail_cases/T1_T8.py`): steps came 1, 2 and 3 ticks apart for periods 0, 1 and 2. No speed-up was seen in chase (state 5); the pursuit speed-up applies only on entering state 6 (monsters.md).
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
- `$35379` is the low byte of the shared RNG state, read **without** stepping the generator.
- **The bypass odds are an independent 1/8 per attempt.** The low 3 bits of the RNG state are the carry bits of its last three steps (`rng_lfsr` `$1862E`: x<<1, eor `$1D872B41` if no carry). Between two attempts by the same monster the RNG always advances at least 3 times, because the monster's own AI and scans draw from it (measured 3 to 94). So each attempt sees fresh bits, and an escape takes about 8 chasing attempts on average.
- Confirmed in the emulator (`tools/retail_cases/R1_movement_5.py`). Six Anubises escaped after 3, 5, 9, 9, 16 and 20 chasing attempts, which took about 100 to 750 ticks (6 passes in 62 chasing attempts).
- Measured over a longer run (`tools/retail_cases/R1_monsters_2.py`): 25 escapes in 257 attempts, about 1 in 10 (95 % CI 6–13 %, consistent with 1/8). Run lengths were geometric, 0 to 33 refusals, mean 9. In M1's setup that is about 45 s per escape.
- The RNG isn't seeded, so a given setup always replays the same way. A rerun of M1's exact setup escaped on the 22nd chasing attempt again: M1's 21 refusals are the first run of the fixed quick-start RNG stream.
- **One bypass attempt per entry.** A refused chase step leaves the chase, and a refused pursue step ends the pursuit too (`$15078` → `$1509E`). Confirmed in the emulator (`tools/retail_cases/R2_monsters_3.py`): 41 escapes in 385 pursuit attempts, against 45 in 390 chase attempts.
- **Melee reaches over the boundary.** The light test checks only the destination cell, and the chase enters melee at |dx|, |dy| ≤ `$80`. So a light-bound monster in the last lit cell can melee a member who stands within half a cell of the boundary in the dark cell beside it, at full attack. Confirmed in the emulator (`tools/retail_cases/R2_monsters_2.py`, PHASE=edge): a `$26` rat at x 19.75 bit a member at x 20.25 267 times and never entered the dark.
- `+0x07` bit 6 halves the monster's attack in the to-hit roll (monsters.md).
- **Data.** 144 of 235 monster records have bit 5, every one of them with bit 2 (census per module in monsters.md). They roam freely while their cell has light bits 0, but once in a cell with bits ≠ 0 they step into a 0 cell only through the 1/8 chase bypass. Confirmed in the emulator over long idle runs (`tools/retail_cases/R3_monsters_1.py`): level-2 rats `$2F22`/`$2F23` entered the lit part of their partly lit boxes after 210–290 and 1640–11390 ticks across 8 RNG streams, with no lit-to-dark move in the 4000+ ticks after.
- With bits 0–1 = light (0 dark), this means **light-sensitive monsters keep to lit cells, but only statistically**. Wandering never crosses into the dark, because the bypass needs chase or pursuit. A monster chasing someone in the dark gets through after a number of refused steps. In darkness it roams freely, at half attack.
- **Confirmed in the emulator** (retail-checks M1, `tools/retail_cases/M1.py`). An Anubis (`+0x07` = `$24`) in a floor-torch-lit area chased a party standing in the dark 10 cells away, in plain sight. It walked to the last lit (dim) cell and was refused the step into the dark 21 times in about 800 ticks (chase, blocked, look, rescan, chase). The 22nd attempt went through; it then walked the dark freely to the party and attacked, with `+0x07` bit 6 (half attack) set. The 21 refusals were bad luck, replayed identically on every run (see above). The DOS observation that an Anubis stayed in the torchlight fits this: it was not watched long enough to see the escape.

**Step outcome** (the AI's reaction is described in monsters.md):
- A blocked step returns a1 = the blocker, or −1 for walls, territory and the light rule.
- Only "a1 is a living party member" gets special handling: the monster targets that member.

**Trigger avoidance in the data.**
- `+0x14 = 0x12` (avoids pits and teleporters) on 151 of 235 records. The rest: `0x00` ×72, `0x08` ×6, `0x02` ×3, `0x1A` ×2, `0x10` ×1.
- `+0x07` bit 1 (avoids floor switches) on 153.
- 63 records have neither (trat 17, monster1 17, monster7 11, tmummy 7, monster6 5, monster2 3, monster5 2, tvalk 1). These walk onto all three.
- A creature caught by a pit gets HP 0 and is moved to the pit's destination (`tpit+$170-$178`). On another level it arrives with HP 0 and `+0x1B` = the relative level; confirmed in the emulator (`tools/retail_cases/R2_magic_1.py`).
- **Nothing changes these bits at runtime.** Confirmed in the emulator (retail-checks E3, `tools/retail_cases/E3.py`): all 11 monster modules, with their retail records' bits, chased and fought the party for 4000 ticks around an open pit, a visible teleporter and a floor switch, with 0 changes. Statically, every engine write to `+0x07`/`+0x14` targets a party record, an item, or a freshly allocated projectile. The teleporter's own marks on a monster are `+0x14` bits 2 and 7, and pursuit uses `+0x07` bit 4; neither touches the avoid or light bits.
- **Spells don't change them either.** In the type modules the only writes to another object's `+0x07`/`+0x14`/`+0x15` are in `ttele`, `tbones` and `tunlock`. `ttele`'s state reset (`ttele+$2C8`/`+$2CE`) runs only for party members (guard at `ttele+$280`), `tbones+$A8` touches the party, and `tunlock+$152` hits locks. `freeze`, `tpcloud`, `mine`, `tfireb`, `twaterb`, `tlightin` and `tnonmat` write only their own record and the target's HP (`+0x20`), ctrl `+0x44` or the freeze counter `+0x11`. The main-side callbacks (`area_effect` `$143C2`, `area_damage_a/b/c` `$14440`/`$14490`/`$144F0`, `freeze_effect` `$1451E`) don't write them.
- Monster records freed on death are reused at once for new objects (e.g. fireballs), so a record index doesn't identify a monster for long.

**Monster vs monster.** All monsters except rats are solid, so they block each other. Two already overlapping may move apart (or through each other) until they separate. Rats block nothing but are blocked by solids.

**Scripts don't move monsters.** Script commands `80`/`81`/`82` add to x/y/z with no collision test (`$11308`, `$11312`, `$1131C`). No monster script uses them on purpose. But `monster7`'s script 6 has no terminator.
- Script 6 is `00 05 06 07 86 01 07 06 05 86 00 05`, followed by the module's tick code `4E 75 2A 6E 00 6E 4E 95`.
- It runs past its end only when `monster_alert` (`$1527A`) knocks the monster out of its ranged attack (state 8) before event 0 and the monster then chases. The alert sets state 5 and the target but leaves `+0x1C`/`+0x1D` alone, and the chase runs the stale script after every successful step (`$15004`) (monsters.md, "Leftover script"). Melee resets the script.
- During the chase events 1 and 0 are ignored (no fireball, no state change). The tick-code bytes play as frames 78, 117, 42, 110, 0, 110, 78. At position 19 the byte `$95` is op `$15`, beyond the 11 entries of `anim_op_jt` (`$112D2`). Entry 21 is the long `$11400008` (code bytes at `$11326`), `$400008` on a 24-bit A500, and the jump there crashes the machine: Guru Meditation #0000000B.
- A stale script 6 also skips the reset when state 8 is entered again (`$14D48` tests `+0x1C == 6`), so a later ranged attack runs on into the code too.
- Confirmed in the emulator with a poked alert (retail-checks E4, `tools/retail_cases/E4.py`).
- **Only scripts 0 and 6 can be carried into the chase, and only script 6 runs on into code.** Script 2 is set only in melee (`$1511E`, `move.w #$200,$1c(a0)`). Melee is left only through `$15126` (state 5 with script `$0100`) or death (`$154EC`/`$106BA`, state 4 with script 3). `monster_alert` skips a monster in state 7 (`$1527A`). No monster script in the 13 modules uses the set-script op `$85` (`$11342`), and no module code writes `+0x1C` or `+0x29`. The other writers of state 5 set `$0100` (`$14E0C`, `$14F12`) or keep a script that can't be 2 (`$15096` pursue → chase; `monster_bumped_party` `$1559C`, called only from walk, chase and pursue). So no engine path leaves state 5 with script 2. Forcing state 5 over a `monster7` in melee (a setup poke) crashed with Guru #0000000B only because `monster7`'s script 2 has no terminator after `86 00`: it runs on into script 3 (the death script, `83 00 …`) and then into the module's code.
- **Confirmed in normal play** (`tools/retail_cases/R1_movement_6.py`), with no pokes during the trial. Chase (`$14F26`) enters melee when |dx| ≤ $80 and |dy| ≤ $80, so the member must get out of that range before the monster's next AI tick.
  - A straight bump or a melee hit can't do it: the member is left at $80 on the bump axis, and the monster enters melee (script reset) on its next AI tick.
  - What works: a diagonal bump during the volley, from (+$90, −$80) relative to the monster, into a `monster7` standing on an odd 1/16 x. The alert must land on a tick when the monster's AI (every 2nd tick at period 1) doesn't also run. The monster steps once along x to (+$80, −$80). The member turns 90° (2 ticks) and steps away, reaching (+$50, −$A0) before the monster's next AI tick.
  - The chase then played the stale script on (positions 7, 8, 9, 12, 13 frame 78, 14 frame 117), and the machine crashed with Guru #0000000B about 9 chase steps after the alert.
  - When the alert landed on an AI tick (3 trials), the monster reached melee 2 ticks later and the script was reset.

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
- **Speed.** One step per tick: 8 ticks per cell, diagonals included (0x20 on both axes, so diagonal walking covers √2 more distance per tick). That is about 0.66–0.69 s per cell. Each 45° turn costs one tick before the first step. The party's `+0x10` stays 0 while walking. Confirmed in the emulator (retail-checks T8, `tools/retail_cases/T1_T8.py`): 8 cells east took 63 moving ticks plus 2 turning ticks; 4 diagonal cells took 31 plus 3.
- **Lattice.** Targets and steps are multiples of 0x20, so members move on a 1/8-cell lattice. When overloading ends, x and y are snapped to it again.
- **Direction** (`$10340-$10394`): dir = ((atan256((target & $FFE0) − pos) + $40) & $E0) >> 5. The binning truncates, so each sector runs 45° clockwise from its direction instead of being centred on it: dead east is E but slightly north of east is NE; dead south is S but slightly east of south is SE.
- **Turning.** While the facing differs from dir, the member turns 45° per member tick and doesn't step: +1 if bit 2 of (facing − dir) is set, else −1. So an opposite direction turns clockwise. Confirmed in the emulator (`tools/retail_cases/R2_combat_2.py`).
- **When blocked:**
  - **Wall:** ctrl `+0x30` += 1, then the detour.
  - **Stairs:** the member climbs. Followers are sent to the stairs. Facing = stairs frame × 2, `+0x1D` = the same, script 0x0B. The position is set into the stairs (`$10C18`: frame 0 (+0x20,+0xC0), 1 (−0xD0,+0x30), 2 (0,−0x60), 3 (+0x70,+0x10)). Then it falls into the blocked path. The level change comes at the end of the script, in `party_land` (`$FF6A` → `$FF84` → `$FFC0`).
  - **Exit:** sound 0x17. The member moves to the exit's destination (`+0x16/+0x18`) at a fixed quarter-cell spot per member (`$10C10`: (0x40,0x40) (0xC0,0x40) (0x40,0xC0) (0xC0,0xC0)), on the exit's level `+0x12`.
  - **Creature:** `monster_alert` `$1527A` makes the creature target this member (state 5, unless it is already in melee). With an attack order, the member faces the creature and takes it as its target.
    - The blocked step also cancels a take, put, operate, use or examine walk (`$10C6C`: ctrl `+0x30` += 1, then `$10402`), the same as furniture does. Confirmed in the emulator with a `monster4` (`tools/retail_cases/R1_interaction_1.py`).
  - **`monster_alert` also cuts swings.** It writes `$0100` into the member's `+0x1C` unless the monster is in melee (state 7). Its only callers are this blocked step (`$10CBC`) and the party's melee blow (`$107C2`, weapon or fist). So a swing is cut at its blow whenever the target isn't in state 7, e.g. a frozen monster (stays in state 5): damage is still dealt, but the script drops from the swing to script 1, position 0 (e.g. 2.37 → 1.0). Confirmed in the emulator (`tools/retail_cases/R1_movement_7.py`): against a frozen monster a sword swung every 19 ticks instead of 16, and a fist every 9 instead of 14. The cut period depends on the turns before the blow (combat.md, direction formula): a weapon takes 13 + 2 × turns from position 7, a fist 5 + 2 × turns from position 0. Against a free monster the approach bump puts it in melee before the first blow, so the sword ran uncut. A monster walking into a member never calls `$1527A`.
  - **In every case** the member stops walking.
- **Detour** (`$10DA0`). It applies to every follower, and to the leader only when its action targets a creature.
  - It picks the side perpendicular to the main direction to the target: −x/+x when the target lies mainly along y, −y/+y otherwise. The side is the one toward the member being followed.
  - It walks that way for `(rand & 7) + 6` ticks (doubled when `+0x10 ≠ 0`), trying the direct cardinal first each tick.
- **Encumbrance** (`$E178`): weight = Σ `+0x1A` of the 17 slots. It includes the contents of containers (types 2 and 0x0F) recursively, and bones count ×4. The total goes to ctrl `+0xA0`. Overloaded when weight > `(strength + 30)·4`, with a byte add for strength + 30.

**Formation** (`formation_issue` `$10D3E` from the leader's tick `$100F6`, `formation_follow` `$10EF4` per follower; every tick while the leader has `+0x14` bit 5, walking or standing, so selecting the formation leg assembles the party at once: party.md, Formations, confirmed in FORM):
- Two 4×4 grids at `$35356` hold member numbers. They are copied from a preset bank (`$3529A`, chosen in the inventory screen).
- A follower's target = the **leader's current position** + its grid offset from the leader, rotated by the leader's facing (`$10FDA`, 0x80 = 1.0), & `$FFE0`. One grid step = half a cell.
- **Skipped:** members on another level, in transit, busy, or whose cell isn't visible.
- **The rest** get `+0x07` bit 3 and a queued walk.
- **Stairs** (when the `$10FD6` byte ≥ 0): every follower goes to the stairs.
- Once a follower stops walking, it copies the leader's facing.
- The presets and the inventory-screen editor are in party.md, "Formations" (confirmed in the emulator, P13 and P11).

**Landing** (`party_land` `$FF84`):
- **After a fall** (script 0x10): damage `$11922(5, 0x14)` is added to ctrl `+0x44`.
- **Then, for falls and stairs alike:** position = the target object's `+0x16/+0x18`, at the quarter-cell spot per member (`$FFFC`), on level `+0x12`.

## Pits, teleporters, floor switches

These are woken by movers: the object scan sets their `+0x07` bit 7 on contact (`$99D0`). `triggers_arm_all` (`$FB28`/`$FB4E`) sets the bit on every trigger after every gate show or hide (`$2C5E`, `$2C9C`), so they all rescan. The INITs of `tpit` (`+$4C`) and `tfswitch` (`+$54`) set it at every level load, a re-entry included (`level_enter` `$17F9A` → `sub_38f6` → `objects_setup_level` `$3974`/`$3734` → `objects_init_level` `$3766`). INIT runs for every record on the level with `+0x1B` = 0 and `+0x14` bit 0 clear (not carried; tests at `$3758`/`$375E`). `game_save` runs no INIT. Confirmed in the emulator (`tools/retail_cases/R3_movement_1.py`, `R3_party_2`, `R3_party_2b`).
- **`objects_setup_level` also resets weights.** At every load it writes `+0x1A` = module `+0x26` for every record (unless module `+0x27` bit 0) (`$3734-$3752`).
  - In the retail data this changes nothing: every non-exempt record already holds its module's `+0x26` (all 1834 records of levels 1–13). The 46 that differ are exempt inputs (`tslot` 24, `tlever` 7, `tlock` 7, `tfswitch` 4, `tbrick` 2, `tlswitch` 2), which the reset skips.
  - Nothing else in main writes `+0x1A` except the bones allocation (`$11118`, = `tbones` `+0x26` = 90). No type module writes it; only `tfswitch+$190` and `tslot+$100` read it. Party members weigh `tplayer` (`$18906`) `+0x26` = 90 throughout (×4 = 360 on a plate).
  - **Reused records are the exception.** `object_alloc` (`$11120-$1117C`) takes the first `$FFFF` record from index 4 and writes only `+0x26` = `$FFFF`. A freed record keeps its old `+0x1A`, and the spell handlers don't set it. So a spawned object in a dead object's record carries that object's weight until the next level load resets it to the module's `+0x26` (0 for every spell module). Confirmed in the emulator (`tools/retail_cases/R4_movement_2.py`): a MINE cast into a dead `monster1`'s record weighed 152 and pressed a 100..200 plate when a member woke it; a MINE in a fresh record weighed 0 and didn't press. After a level round trip both weighed 0 and both plates were released.
- **Off-level types.** An off-level object whose type has no instance on the current level gets module pointer `$FFFFFFFF` (`$39D6`/`$3A04`/`$3EAE`). Code that reads its module fields reads low memory (byte `$26` = `$51` for `+0x27`).
- **Hidden triggers keep the INIT wake bit until shown**, because hidden objects don't tick. Confirmed in the emulator (`tools/retail_cases/R2_movement_2.py` B: a hidden pit read `+0x07` = `$80` before its show).
- **Pits and teleporters move objects without scanning**, at either end. Everything they move goes through `contents_follow` (`tpit+$194-$1A6`, `ttele+$342-$35C`), so bones carry their dead member along (`tools/retail_cases/R2_party_1.py`).
- **A creature's carried item (`+0x16`) goes along.** `tpit+$18A` and `ttele+$37A` call `api_86` (`carried_item_follow` `$FCB8`), which copies the creature's position and `+0x1B` to the item. Confirmed in the emulator (`tools/retail_cases/R3_magic_1.py`): an item went to level 2 with its pit-fallen carrier and was dropped there at the death.

- **Pit** (`tpit+$58`). After a touch it scans for 4 ticks with a box of 0x60 against each object's module box.
  - **Skipped:** hidden objects, other level, airborne (`+0x06 ≠ 0`), in transit, carried, wall-mounted, and module `+0x27` bit 3. The airborne skip also covers an item frozen in flight by a hidden teleporter: it keeps its frozen height, carried or lying, until `thrown_items_ground` (`$D940`) clears it at the next level store (`tools/retail_cases/R4_interaction_2.py`). That bit is set on `monster3`, `monster4`, `monster5`, the Lyncher and tables, so **those never fall into pits**.
  - **A party member:** sound 0x1F, the fall script 0x10, position = the pit's own position; it lands later (see Landing).
  - **Anything else:** moved to the pit's destination and level. A creature also gets HP 0. A creature's territory is **not** updated.
  - **A put-down item doesn't wake a pit.** It lies on the pit until a mover touches the pit or the level is entered again (`tpit` INIT `+$4C`). Confirmed in the emulator (`tools/retail_cases/R2_party_1.py`): bones put on a pit stayed 35+ ticks, then fell within 10 ticks of the wake bit being set. On a level entry or a load it falls during the first settling ticks: the pit reads `+0x07` = `$80`, and the item is at the destination 2 ticks later. A save runs no INIT, so the item stays. Confirmed in the emulator (`tools/retail_cases/R3_party_2.py`, `R3_party_2b.py`).
  - **Pits that lead to another level** in the retail data: 10085 and 10086 (L2 to L3). All others stay on their own level.
- **Teleporter** (`ttele+$88`). It works in two phases.
  - **First overlap:** sets the object's `+0x14` bits 2 and 7. Bit 7 makes the object loop skip the object's tick and freezes a thrown item.
  - **Later overlap** (bit 2 already set): teleport.
    - The object gets `+0x14` bit 3 (hidden) and 22 ticks of transit, then the destination position.
    - **On the same level** a projectile keeps its velocity. Confirmed in the emulator (retail-checks S10, `tools/retail_cases/S10.py`): a FIREBALL was marked on first contact (`+0x14` = `$84`), sent the next tick, hidden for 22 ticks (`+0x14` = `$8C`), then flew on from the destination until it burst on a wall.
    - **To another level:** transit 0. Projectiles are destroyed; other objects go through `api_8e`. A creature keeps its HP, is not hidden, and stays in the table at the destination with `+0x1B` ≠ 0. Confirmed in the emulator (`tools/retail_cases/R2_magic_1.py`; both the pit and the teleporter fired within 5 ticks of the level start, with penned monsters standing on them). Also confirmed for a chasing monster in play (`tools/retail_cases/R4_magic_2.py`): its centre was 0.4375 cell (0x70) from the teleporter's centre when it was sent, on the step from y 1.9375 to 1.875, and it arrived with `+0x1B` 6, still in state 5 (chase).
    - **Teleporters that lead to another level** in the retail data: 10269 (L1 to L11, hidden), 10698 (L6 to L7), 11825 (L11 to L7) and 12022 (L12 to L13).
    - Sound 0x17.
    - **Party members:** quadrant spots (`ttele+$24C`); their state is reset.
  - The teleporter re-arms itself on every overlap, so it keeps scanning while anything stands on it. Height isn't tested: airborne objects are teleported too. Neither is transit: an object still flagged from a previous teleport can be sent on at once.
  - A gate hide is deferred one tick, then sends whatever is already in phase 1. Every gate show/hide wakes all triggers on the level, so a teleporter that appears under something sends it (interaction.md).
  - **Creatures** go through `api_3a` (`$FC72`): if the landing point is outside the creature's territory, the territory becomes an 8×8 box at (cell − 4), clamped at 0.
- **Transit** (`$FD3E`): `+0x09` counts down instead of the object's tick. At 2, bits 7 and 3 of `+0x14` clear (the object reappears). At 0, bit 2 clears and the light is recomputed.
- **Floor switch** (`tfswitch+$122`). It sums `+0x1A` of the objects overlapping its 0x40 box, ×4 for bones and party members, skipping airborne objects and objects in transit. It is pressed while `+0x16 ≤ sum ≤ +0x18`.
  - An item frozen by a hidden teleporter keeps its frozen height (see Pits above), so it weighs 0 on a plate until the next level store grounds it (`tools/retail_cases/R4_interaction_2.py`).
  - Spawned objects at height 0 can press plates with a stale weight (see the weight reset above). Confirmed for MINE (`R4_movement_2`); FREEZE and LIGHTENING, also launched at height 0, should do the same **[inferred]**.
  - It rescans only for 4 ticks after a touch (`+0x28` countdown, set when `+0x07` bit 7 is woken). With the countdown at 0 it keeps its pressed state.
  - **Lifting an item never releases a plate by itself**, and a revert-on-release gate's target stays shown. Confirmed in the emulator (retail-checks O15, `tools/retail_cases/O15.py`; `tools/retail_cases/R1_movement_4.py`).
  - A take does wake the plate: the taker's last walk steps overlap the plate's 0x80 box and set `+0x07` bit 7. But the 4-tick rescan (`+0x28` 3 → 0) ends before the take script (9) lifts the item, about 11 ticks after arrival (script position 16). Nothing rescans after the lift, so the plate stays pressed.
  - What usually releases a plate in a take is the taker's own weight. Items and party members both have box 0x40, so a member counts in the 0x40 sum box while within 0x80 of the plate's centre, ×4. The overlap is strict, |d| < object box + 0x40, so the limit is < 0x80 for members and items. Confirmed in the emulator (`tools/retail_cases/R1_logic_1.py`): a member walking onto a plate centred at y 18.5 pressed it at y 18.875, 3/8 cell before the centre. A taker that stops there pushes the sum out of range before the item is lifted. In R1_movement_4, a taker arriving from the east at 0x60 from the centre released the plate on arrival, 11 ticks before the lift.
  - A taker that stops exactly 0x80 from the centre (an item in the west edge strip of the plate's cell, taken from the west) is outside the sum box, so the plate stays on (O15: 100+ ticks). The same should hold for the north strip taken from the north **[inferred]**.
  - **What re-weighs a plate.** Only these:
    - the object scan marks it (`$99D0`: a mover whose box overlaps its 0x80 trigger box, |d| < 0x80 + mover box);
    - `triggers_arm_all` (`$FB28`, after every gate show/hide);
    - its INIT at every level load (`tfswitch+$54`: `bset #7,+0x07`, `clr.w +0x10`; via `level_enter` `$17F9A` → `sub_38f6` → `objects_setup_level` `$3974`/`$3734` → `$3766`, for every record on the level with `+0x1B` = 0 and `+0x14` bit 0 clear). On its first tick it reloads `+0x28` = 4 and re-weighs. So a plate whose state is stale (pressed by a dead monster or an item carried off, or released under an item that arrived without a scan) is corrected the next time the level is entered, and the change signals its gate then: a release sets `+0x15` bit 1 (`tfswitch+$108-$11A`), a press runs the press path (`+$D8`: frame 1, sfx `$0C`, `+0x15` bit 1, api `$AE`). Confirmed in the emulator (`tools/retail_cases/R3_movement_1.py`): after a round trip to level 2, two stale-pressed plates released (`+0x14` `$00`, `+0x15` `$02`), a stale-released plate with a teleported ration on it pressed, and two correctly pressed plates stayed pressed.
      - **The player neither sees nor hears the re-entry press or release.** INIT, the re-weigh, the gate pass (`gates_evaluate` `$2D9C` via `use_queue_run` `$2D70` in `settle_tick` `$182DE`) and any delay-0 action all run in `level_settle_ticks` (`$182AE`, called from `level_enter` at `$18000`). That loop sets `sfx_mute` (`$28458`) and ticks undrawn until `frame_count` reaches `$32` (`$182C0-$182D4`), then clears the mute (`$182D6`). The first frame drawn already shows the result, and the press sfx `$0C` and any show sounds are dropped. A delayed gate action (delay × 8 ticks) also lands inside the settle unless it is longer than the settle.
      - The settle is 50 frames, not a fixed tick count: 262–263 ticks on a 10-object test level, 30 on retail level 2 (`R1_monsters_3`).
      - Confirmed in the emulator (`tools/retail_cases/R4_movement_1.py`): a stale-pressed plate released on settle tick 1 and its revert-on-release target was hidden the next sample. Two stale-released plates pressed and their show targets appeared, one of them 48 ticks later through a delay-6 action, all while muted. The sfx counter `$28456` didn't move;
    - a gate/use request while it is on (`+0x14` bit 6, `tfswitch+$68`), which re-weighs at once.
  - **A monster killed on a plate leaves it pressed**, with its weight gone. The death removes the record (`$154CA`) and drops its loot (`$154DE` → `api_8a`, snap and wall nudge only); neither scans. Confirmed in the emulator (`tools/retail_cases/R2_movement_2.py` A): a `monster1` (weight 152) on a 100..200 plate, killed by an HP poke as an arrow or spell would, left the plate pressed (`+0x14` `$18`, `+0x28` 0) for 600+ ticks. A member then stepped to 0xA0 from the centre (inside the trigger box, outside the sum box), and the plate released in that tick (`+0x14` `$08`, `+0x15` `$02`). Otherwise it releases at the next level entry (above).
  - **An object that arrives without a scan doesn't press a plate.** A pit or teleporter sets the destination position directly (`tpit+$158-$15E`, `ttele+$21C-$222`) and the transit end (`$FD3E`) only clears flags. None of these touch the plate's `+0x07` bit 7, and only that bit (or a gate request) starts the 4-tick weigh window (`tfswitch+$8A-$92`). So an item delivered onto a plate lies there with the plate released until a mover touches the plate, a gate show/hide wakes all triggers, or the level is entered again. Confirmed in the emulator (`tools/retail_cases/R3_movement_1.py`, lanes D and E): a ration delivered by a pit and one delivered by a teleporter each lay on a 1..3 plate, released, for 150 and about 2200 ticks. A member stepping to 0xA0 from plate D (inside the trigger box, outside the sum box) pressed it in that tick; plate E pressed at the next level entry.
  - **Monster loot is no special case.** The plate scan (`tfswitch+$122-$1A6`) skips hidden, other-level, airborne and in-transit objects, but not carried ones (`+0x14` bit 0). So a monster's carried item is already weighed at the monster's position, and the drop (`$113AC`) only snaps and nudges it (`$113E6`/`$113EE`) without scanning. After the death the plate keeps whatever state it had (R2_movement_2 A). This part is code-read, not run.
  - **An item carried off by a pit or teleporter** releases the plate only if the plate is still in its own 4-tick window. Normally it is, because whatever wakes the trap (a mover touching both, or a gate show/hide waking all triggers) wakes the plate too. Confirmed in the emulator (`tools/retail_cases/R2_movement_2.py` B): a gate showed a pit beside a ration on a 1..3 plate. The pit (object 9) moved the ration the next tick; the plate (object 6) ticks before the pit, so it still weighed the ration that tick and released one tick later.
  - **It can leave the plate pressed.** An item lying on the plate (within 0x80 of its centre) and in a pit's 0xA0 reach while neither scans (put down, or after a hit, R2_movement_1) is taken when a mover touches only the pit's far side. That is within 0xC0 of the pit but not of the plate, and not within 0xA0 of the pit, or the member falls. The plate then stays pressed with nothing on it until a touch, a gate show/hide or the next level entry. Confirmed in the emulator (`tools/retail_cases/R3_movement_1.py`, lane Q3: plate at x 20.5, ration at 20.75, pit at 21.25, member stopping at 21.875). The pit took the ration in that tick, the member didn't fall, and the plate stayed pressed for about 2280 ticks, until the party left the level; it released on re-entry.
  - A member can't do this with a teleporter: its scan box (`ttele+$B4`, 0x40 against the object's 0x40) equals a member's trigger-mark reach (0x80), so a member that wakes it gets sent too **[inferred]**.

## Projectiles

- **Launch** (`$140B2`):
  - velocity in `+0x16/+0x18`, built by `$13844`, which scales (dx, dy) to a length using `max + min/4`;
  - height `+0x06` = 6 for most spell projectiles (freeze, mine and lightning 0, poison cloud 8), 8 for arrows;
  - the trigger flags `+0x14`/`+0x07` cleared.
  - Monster ranged attacks: monsters.md.
- **Fireball** (`tfireb+$E8`):
  - **Each tick:** `$33F46` = position, then api `$FE` with its module box 0x40.
  - **When blocked** (wall or solid object): sound 0x16, burn frames, and area damage (api `$B2`, with the damage callback api `$6A` = `$14440`, the fireball/lightning one; magic.md) of `+0x1E` at the impact cell.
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
- **All 8 slots in use** (possible only through the stuck-item leak below): `cmd_throw` still removes the item from the hand, but it gets no height and no flight and lies at the thrower's feet. Confirmed in the emulator (`tools/retail_cases/R3_interaction_1.py`).
- **One item can own several slots.** `thrown_item_start` (`$DACA`) never checks whether the item already has a slot, and pickup, put and throw don't free one; only `thrown_item_cancel` (`$DB10`) does. An item that keeps `+0x14` bit 7 (teleporter-frozen) can hold several live slots, and once released all of them move it in the same tick. Confirmed in the emulator (`tools/retail_cases/R2_interaction_2.py`): two slots moved it 0.5 cell per tick.
- **A put doesn't reset height** (`+0x06`): a bit-7 item put down after a re-throw lies at height 18 (R2_interaction_2).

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
- So thrown items pass over pits, teleporters and switches, and stop on stairs and exits. The flight still marks the triggers it overlaps, because marking comes before the mover tests.
- **Confirmed in the emulator** (retail-checks O2, `tools/retail_cases/O2.py`; strength-20 member throwing a ration: 16-tick flight, 0x40 per tick):
  - Over a pit the ration crossed at heights 17 to 9 and landed beyond it, not moved.
  - Toward stairs its velocity went to 0 at x 8.75, 0.75 cell short of the stairs' centre (0x80 stairs box + the 0x40 flight box). It kept that x while its height fell 9, 6, 3, 0.
- **Landing on a pit.** An item whose flight ends over a pit falls in: on its last flight tick it is over the pit at height 3, and on the landing tick (height 0) it is already at the pit's destination. The pit skips it only while it is airborne. Confirmed in the emulator (retail-checks O2, E6).
- **What marks the pit** is the flight step's scan (`$D9C8` → `$9966` → `bset #7,+0x07` at `$99D0`). It runs on every flight tick with non-zero velocity (`tst.l $2(a0); beq` at `$D9A6`), the last tick (timer 0) included, before the timer decrement and landing. The landing code from `$DA32` on scans nothing. Confirmed in the emulator (`tools/retail_cases/R1_movement_2.py`, lane E): the pit was marked at x 8.0 (timer 1), 8.25 (timer 0) and 8.5 on the landing tick, with `+0x28` rescans running 3…0. An item whose velocity was zeroed by a hit or a wall no longer scans, so it marks nothing while it falls (up to 8 ticks).
- **An item that hits someone over a pit usually stays on the pit.** The hit zeroes the velocity and caps the timer at 8 (`$DA16-$DA22`), and the falling item no longer scans (`$D9A6`). When the blocker is a party member, the hit tick marks nothing either: members are objects 0–3, so the scan (`$9966`) stops at the member before it reaches the pit. The pit's last mark is therefore the last free flight step, tick T. The pit weighs on T and the 3 ticks after (`+0x28` 3…0, `tpit+$58-$6E`) and skips the item while its height is not 0 (`tpit+$A0`). The item reaches height 0 r ticks after the hit, r = the slot timer at the hit (capped at 8).
  - r ≤ 2: the pit's last scan finds it at height 0 and takes it.
  - r ≥ 3: it lies on the pit at height 0 until a mover touches the pit's trigger box or a gate show/hide wakes all triggers; the pit then takes it at once.
  - Confirmed in the emulator (`tools/retail_cases/R2_movement_1.py`): a strength-20 member threw a ration east at a member standing 0x120 east of a pit's centre; the flight marked the pit at x 8.0…9.0 and the step to 9.25 hit the member, leaving the ration at x 9.0, 0x80 from the pit centre. With r = 2 (target 2.5 cells) the ration was taken on the pit's 4th scan. With r = 3 (2.75 cells) and r = 7 (6 cells) `+0x28` reached 0 at height 3 and 15, and the ration stayed on the pit for 100+ ticks. A member then stepped to 0xA0 from the pit centre (inside the trigger box, outside a member's 0xA0 fall reach): the pit took the ration in that tick, and the member didn't fall.
- **A party member in the throw line blocks the first step.** The flight scan treats party members as solid, and the old-position exemption uses the item's start (the thrower's position). A member 0x80–0xBF ahead overlaps after the first 0x40 step: velocity 0, timer capped at 8, and the member takes the throw's 1–4 damage (1 for a light item) into ctrl `+0x44`. The item then falls at the thrower's feet. A member already overlapping the thrower (e.g. 0x60 away) is exempt and the item passes through. A member diagonally beside the line (0x80, 0x80) isn't touched. Confirmed in the emulator (`tools/retail_cases/R1_movement_2.py`, lanes A–D). This is why O17's ration dropped at the thrower's feet.
- **Slot 7** reads its avoid bits beyond the array: slot + `$14` = `$3595C`, byte 4 of member 0's portrait (`party_faces` `$35958`). Slot 7 is used only when 7 items are already in flight.
  - That byte is `$01`, `$00`, `$00`, `$00` in the four stock portraits (bits 1 and 4 clear). Confirmed in the emulator (retail-checks E6, `tools/retail_cases/E6.py`): a dagger thrown from slot 7 flew over an open pit and landed beyond it, like the slot-0 control.
  - **The creation screen changes it.** Its feature buttons (hair, eyes/mouth, nose, face, brush) rewrite the portrait buffer at `$35958` in place. Member 0's six hair styles give `$3595C` = `$00`, `$3F`, `$01`, `$00`, `$01` (stock), `$00`, and the value stays in the game. Confirmed in the emulator (`tools/retail_cases/R1_movement_1.py`).
  - With `$3F` (bits 1 and 4 set), a slot-7 thrown item stops 0xC0 short of a pit (pit box 0x80 + flight box 0x40) or 0x80 short of a teleporter, and lands there instead of flying over or being teleported. Confirmed in the emulator (`tools/retail_cases/R1_movement_3.py`): the slot-0 control flew over the pit.
- **Last tick** (timer 0): the slot's timer word is 0, so `$99D6` treats it as a party member. That skips only the avoid tests, and pits aren't solid, so nothing changes (E6).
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
| How many settle ticks (`level_settle_ticks` `$182AE`, 50 frames) does each retail level 1–13 run at A500 speed? A 10-object test level ran 262–263 and retail level 2 ran 30. Objects, monster AI included, tick during those undrawn ticks (`game_tick_objects` in `settle_tick` `$182DE`). Can a light level let monsters move or attack for seconds of game time before the first frame? | enter each level at A500 speed and count ticks while `sfx_mute` `$28458` is set; log monster positions and party HP across the settle |
| `object_alloc` (`$11120`) reuses freed records without clearing them, and spell handlers don't write `+0x1A`. Which other fields stay stale from the freed record (e.g. `+0x10/+0x11`, `+0x16`, `+0x1E-+0x2F`), and does any stale value change a spell object's behaviour? | read each spell handler's init for the fields it writes; cast spells into freed monster records and compare with fresh records |
| Can a moving height-0 spell object (a FREEZE ball, which moves through the object scan and so marks plates) with a stale weight press a plate as it passes, and fire a non-reverting gate? | cast FREEZE from a reused heavy record across a plate feeding a latching gate; watch the plate's `+0x14` and the gate |
| Records past the table end were zero in `R4_movement_2`. Can `objtab_trim_tail` (`$DF4C`) leave stale tail records, so that even a "fresh" allocation inherits an old weight? | read `$DF4C`; free the last records of the table, trim, then allocate and read `+0x1A` |
