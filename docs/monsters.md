# Monsters

Monster types: `monster1`–`monster7` (31–37) and `tmummy`, `trat`, `tfireman`, `tvalk`, `tanubis`, `tlyncher` (56–61). All share one engine AI (`monster_ai` `$14CCE`, api `$6E`), called from each module's tick. The modules contribute sprites, animation scripts, class flags and sounds; none has AI code of its own.

Addresses refer to Amiga SKR main (canon). Names come from [symbols/shadowlands-amiga-skr.sym](symbols/shadowlands-amiga-skr.sym). Movement and collision are in [movement.md](movement.md).

**Confidence.** Statements without a tag were read from the code and checked instruction by instruction by an independent reviewer. **[inferred]** means reasoned from code and data but not fully traced. **[needs-emulator]** means it can only be settled at runtime (list at the end).

## Record fields (per instance)

| Field | Meaning | Source |
|---|---|---|
| +0x07 | bit 1 avoid floor switches; bit 2 wanted light; bit 4 pursuit speed-up active; bit 5 light-sensitive; bit 6 outside its wanted light (halves attack); bit 7 can attack at range | `$9A0C`, `$15316`, `$15554`, `$14F3E` |
| +0x08 | facing 0–7; only cardinals in practice | AI, script cmds 83/88/89 |
| +0x0A / +0x0B | frame (word; the frame byte is +0x0B) | interpreter `$11278` |
| +0x10 / +0x11 | tick period / countdown: the AI runs every `+0x10 + 1` game ticks; +0x11 also holds a freeze | object loop `$FA96` |
| +0x12 / +0x13 | territory size x / y (cells) | `$15474` |
| +0x14 | bit 1 avoid pits; bit 4 avoid teleporters | `$99E8`, `$99FA` |
| +0x15 | bit 6 lit (light emitters) | `$154B4`, `$B6A8` |
| +0x16 | object id of the **carried item**, dropped on death (−1 none); +0x18 caches its table offset. All 80 resolve to items at the monster's position (keys, food, weapons, coins…). | `$113AC`, data cross-check |
| +0x1A | weight (as for every object) | floor switch |
| +0x1B | level (absolute 0-based in the file; relative at runtime) | — |
| +0x1C / +0x1D | current animation script / position | interpreter `$11278` |
| +0x1E / +0x1F | territory corner (cell x / y) | `$15474` |
| +0x20 | **hit points** (999 = a boss value) | damage routines |
| +0x22 | defence (high byte) | to-hit `$115BE` |
| +0x23 | melee damage class (index into `$151B8`) | `$1517A` |
| +0x24 | attack skill: to-hit, and ranged damage (projectile damage = attack + 3) | `$115BE`, `$155C2` |
| +0x25 | high nibble n: **party-scan interval** `(10 − n)·4` look ticks (not a speed); low nibble **aggression** | `$155AA`, `$14F4A`, `$15190` |
| +0x28 | state countdown | `$151F8` |
| +0x29 | **AI state**: 0 walk, 1 turn left, 2 turn right, 3 look, 4 dying, 5 chase, 6 pursue unseen, 7 melee, 8 ranged | jump table `$14D24` |
| +0x2A | scan countdown | `$14E92` |
| +0x2B | targeted party member | — |
| +0x2C | **sight range** in cells (the line of sight reaches `+0x2C − 1` cells) | `$15746` |
| +0x2D | light value of light-emitting monsters | `$B6A8` |
| +0x2E | low byte of HP at the last tick (hurt detection) | `$14CD6` |
| +0x2F | ranged-attack cooldown | `$14F4A` |

**Initial values.** All 235 monster records start with state 0, `+0x28 = 1`, `+0x2A = 1`, `+0x2B = 0`, `+0x1C = $0100`, facing 0, `+0x2E = 0`, `+0x2F = 0`. The level-setup code at `$3772` meant to initialise `+0x2E` tests the wrong pointer (`a1` has already moved to the init handler), so it never does.

**Data groups:**
- **"Free roamers"** (76 records, `+0x12 = $4040`, home (0,0)): their territory is the whole level. All have `+0x25 = 0` (scan every 40 look ticks, aggression 0), `+0x2C = $10` and `+0x10 = 1`. 9 of them are stored hidden; gates spawn them with "show".
- **The other 159** have a real box. Mostly `+0x25 = $99` and `+0x2C = $40`; 15 have `+0x25 = 0` and 13 have `+0x2C = $10`.
- **Scan-interval nibble:** 9 on 137 records, 0 on 92, 6 on 2, and 4, 5, 7 and 8 once each.
- **Sight range:** `$40` (140 records, 63 cells), `$10` (89, 15 cells), `$01` (6, all `monster5`, which sees only its own cell).
- **`monster5`** (8 records): HP 1 or 30, attack 0. Harmless ambient creatures, probably the crows **[inferred]**.

## Module fields used by the AI

| Module | Box `+0x20`/`+0x1E` | `+0x24/25` | `+0x27` | `+0x36` | `+0x37` | Sounds blow/alert/hurt/death (`+0x38..3B`) |
|---|---|---|---|---|---|---|
| monster1 | 80/80 | 80 00 | 20 | 50 | 00 | – – – – |
| monster2 | 40/40 | 80 00 | 20 | 10 | 00 | – – – – |
| monster3 | 40/40 | 80 04 | 28 | 10 | 01 | 08 – – 0e |
| monster4 | 80/80 | 80 00 | 28 | 50 | 01 | 10 07 06 05 |
| monster5 | 40/40 | 80 00 | 28 | 10 | 00 | 08 – – 0e |
| monster6 | 40/40 | 80 00 | 20 | 50 | 00 | – – – – |
| monster7 | 40/40 | 80 00 | 20 | 30 | 01 | 10 07 06 05 |
| tmummy | 40/40 | 80 00 | 20 | 60 | 01 | 10 07 06 05 |
| trat | 40/40 | 00 00 | 00 | 10 | 00 | – – – – |
| tfireman | 40/40 | 80 04 | 20 | 50 | 01 | 10 07 06 05 |
| tvalk | 40/40 | 80 00 | 20 | 50 | 01 | 0f 07 06 05 |
| tanubis | 40/40 | 80 00 | 20 | 50 | 04 | 10 07 06 05 |
| tlyncher | 80/80 | 80 00 | 28 | 70 | 04 | 10 07 06 05 |

- **`+0x24` bit 7:** solid (movement.md). Rats aren't.
- **`+0x25` bit 2:** emits light, with the value from record `+0x2D` while `+0x15` bit 6 is set (monster3, tfireman).
- **`+0x27` bit 5 "creature":** area effects and freeze apply, a party bump alerts, light comes from `+0x2D`. Rats lack it, so they are immune to area effects and are never alerted.
- **`+0x27` bit 3:** pits ignore the object. `monster3`, `monster4`, `monster5` and the Lyncher **never fall into pits**.
- **`+0x36`:**
  - bit 4 enables the pursuit speed-up (every monster but tmummy);
  - bit 6 selects per-facing frame tables in the draw routine;
  - bit 5 = **undead** (monster7, tmummy, tlyncher): the UNDEAD bolt hurts them, and they are immune to the poison cloud (magic.md).
- **`+0x37`:** bits 0–2 select the ranged attacks; bit 7 gives immunity to freeze (no monster has it).
- **Sounds:** `$FF` means none.
- **Module ticks.** Every tick is `jsr $6E(a6)`.
  - `monster3`, `tfireman` and `tlyncher` also set the light-recompute flag `$33070` when the cell changes (`tlyncher` although it emits no light).
  - `monster5` saves and restores its position but does nothing with it.
  - `monster7` has an init handler that is a bare `rts`.
- **No instances:** `monster3` doesn't appear in any level.

## The AI (`$14CCE`)

### Rate and freeze
- **Rate.** The object loop (`$FA96-$FAE6`) skips hidden objects, objects on another level, objects in transit and objects with `+0x14` bit 7. Otherwise, when `+0x11` is 0 it reloads it from `+0x10` and calls the tick; when it isn't 0, it decrements it.
  - So the AI runs every `+0x10 + 1` game ticks: 1, 2 or 3 in the data.
  - **All AI counters below count AI ticks.**
- **Freeze.** The freeze projectile's area callback (`$1451E`, installed into `$3314A` by `freeze.obj`) adds the projectile's power `+0x1E` to `+0x11`, saturating at 255.
  - It applies to every hit object that isn't a party member and whose module lacks `+0x37` bit 7.
  - A frozen monster isn't ticked at all: no AI, no animation, no death handling. If it reaches 0 HP while frozen, it keeps standing until the freeze runs out **[inferred]**.
- **Area pattern** (`$143C2` + `$14542`): a 13-cell diamond of radius 2 around the impact cell, **minus the cells cut off by walls**. Edge tests from `$145C0` remove a distance-1 cell and the distance-2 cell behind it, or only the distance-2 cell.
  - Only party members and creatures with HP ≠ 0 are affected.

### Top level
```
monster_ai(a0):
  $33F46 = position                                ; reference for this tick's collision
  if HP != 0 and lowbyte(HP) != +0x2E:             ; hurt
      +0x2E = lowbyte(HP); if hurt sound: play it with probability 1/2
  if death_check(): return
  state_table[+0x29]()
```
- Being hit **doesn't change the state**; it only plays the hurt sound.
- Only the low byte of HP is compared.
- **First tick:** `+0x2E` starts at 0, so on its first tick a monster with a hurt sound plays it with probability 1/2.

**Death** (`$154B4`):
```
if script == 3 (dying):
    run the script; when it raises event bit 2: type = $FFFF (record freed),
    relight if +0x15 bit 6, drop the carried item (api_8a)
    return "handled"
if HP == 0: state 4, script 3, +0x10 = 1 (death animation every 2nd game tick), death sound
```

**Random numbers.** One shared 32-bit LFSR at `$35376`: `x <<= 1; if no carry out, x ^= $1D872B41` (`$1862E`; copies at `$15524`, inline in `to_hit` and elsewhere).
- Callers use the low bits of the new state.
- The whole game draws from this one stream, so call order matters for exact replay.
- The program image holds `$DFF0BFF0`. Seeding at power-on, new game and load: **[needs-emulator]**.

### Wandering: states 0–3
**Decision** (`$151F8`): `+0x28 −= 1`; while it isn't 0, the current state continues. When it reaches 0, a d16 roll picks the next state:

| d16 | State | `+0x28` | Script |
|---|---|---|---|
| 0–7 | 0 walk | 8 | 1 (walk) |
| 8–9 | 1 turn left | 1 | 0 |
| 10–11 | 2 turn right | 1 | 0 |
| 12–15 | 3 look | 4 | 0 |

The script restarts only if it changes. The decision tick does nothing else.

- **State 0, walk** (`$14E26`): one step per AI tick on the current facing (movement.md), advancing the walk script only after a successful step. A walk lasts 7 step attempts.
  - **Blocked by a living party member:** target that member, state 5.
  - **Blocked by anything else:** `+0x28 = 2` and state 1 or 2 (random), so one 90° turn on the next tick, then a new decision.
- **States 1/2, turn** (`$14E60`/`$14E72`): facing ∓ 2, but only while the countdown hasn't expired.
  - Entered from the d16 table (`+0x28 = 1`), the countdown expires at once, so **a d16 "turn" never turns**: it is a one-tick pause.
  - Only a blocked walk produces a real turn.
- **State 3, look** (`$14E86`): plays script 0 for 3 ticks.
  - **Idle scripts that turn.** For monster4, monster7, tmummy, tanubis and tlyncher (and tfireman, tvalk), script 0 turns 90° every few script ticks: left with 129/256, right with 127/256. This is the only place idle turning happens.
  - **Scan counter.** `+0x2A` counts down here. At 0 it reloads to `(10 − n)·4` and the monster **scans for the party**.

### Sensing
**Scan** (`$14EA2`):
1. It runs only if some living party member on this level stands **inside the monster's territory** (`$1543E`).
2. Then, with probability 1/4, the alert sound plays, before any sight test. So the monster can be heard whenever someone is in its box, seen or not.
3. Starting from a random member, it takes the first member that is in the box and **visible**: target it (`+0x2B`), state 5, script 1.

There is **no facing cone, no light test, no hearing** and no distance test beyond the sight range.

**Line of sight** (`$15746` → `$15770`, also exported as api `$F2`): a cell-level trace from the monster's cell to the target's cell.
```
dx, dy = cell difference; n = max(|dx|,|dy|), m = the other
slope = ((m+1) << 15) / (n+1); acc = slope >> 1
repeat n times:
    range -= 1; if range == 0: not visible           ; range = +0x2C
    acc += slope; if acc bit 15: clear it, diagonal step; else straight step
    blocked edge crossed: not visible
visible
```
- **What blocks:** a straight step tests the one edge it crosses (map-flag bits 2/3: walls and closed doors). A diagonal step passes if **either** L-shaped path around the corner is open.
- **What doesn't:** objects, light and sub-cell positions.
- **Range:** visible iff the path is clear and `n < +0x2C`.

**Territory** (`$15474`): inside iff `corner·256 ≤ position < (corner + size)·256` on both axes, signed.
- **What it gates:** every step's destination, the scan, and target validity. So **a monster never leaves its box, even while chasing**, and drops a target that leaves it.
- **The exception: teleporters.** A creature teleported outside its box gets a new 8×8 box at (cell − 4), clamped at 0 (`api_3a` `$FC72`). Pits don't do this.

### Chase, pursuit, attacks
**Target valid** (`$15242`): on this level, HP ≠ 0, inside the territory.

**State 5, chase** (`$14F26`):
```
if target invalid: state 3, +0x28 = aggr/2 + 1, reset scan counter; return
if not visible: face dir4(target - self); state 6, +0x28 = $80; pursuit speed-up; return
if +0x07 bit 7 and distance n >= 4 cells and +0x2F == 0:
    T = ((10 - (aggr+1))·8 + $14) & $FF; +0x2F = T
    if random byte > T: state 8 (ranged); return
if +0x07 bit 7: +0x2F -= 1 (signed: a value >= $81 is cleared at once)
dx, dy = target - self
if |dx| <= $80 and |dy| <= $80: state 7 (melee), +0x28 = 0; return
facing = |dx| <= $40 ? (dy >= 0 ? south : north) : (dx >= 0 ? east : west)
step: moved -> run the walk script
      blocked by a living party member -> target it, state 7
      blocked otherwise -> state 3, +0x28 = 3, reset scan counter (gives up)
```
- **Steering is greedy and cardinal:** along x until within a quarter cell, then along y. There is **no obstacle avoidance and no pathfinding**.
  - A blocked chase step (wall, solid object, territory edge, light rule) ends the chase. The monster re-acquires the party only through a later scan.
  - The facing is set before the step, so a blocked monster still faces the party.
- **Melee range** is Chebyshev ≤ `$80` (half a cell) between centres. The `$70` tests at `$14FCA`/`$14FD6` can't be reached.
- **Ranged roll.** Aggression a = 0…9 gives T = 92, 84, …, 20, so the fire chance is `(255 − T)/256`: 64 % at a = 0, 92 % at a = 9. Values a ≥ 12 would wrap; no record has a ≥ 10.
  - After a failed roll the next one comes T visible-chase ticks later; after a successful one, T + 1.
  - The first sighting at ≥ 4 cells rolls at once.
  - `+0x07` bit 7 is set on 60 records, all of modules with ranged attacks (monster4 ×6, monster7 ×22, tanubis ×22, tfireman ×4, tlyncher, tvalk ×5).

**State 6, pursue unseen** (`$1505C`):
- It walks **straight on** in the direction set on entry, for at most 127 steps.
- **Stops:** when it sees the target again (back to state 5), when it is blocked, when the target becomes invalid, or when time runs out.
- **On stopping:** state 3, `+0x28 = aggr/2 + 1`, scan counter reset. A block by a party member retargets.
- **Speed-up** (`$15554`). On entry, if aggr ≥ 8, the module has `+0x36` bit 4 and `+0x10 ≠ 0`: `+0x10 −= 1` (it thinks faster) and `+0x07` bit 4 is set. A normal exit undoes it.
  - In the data this affects only the 9 tanubis records (1 → 0).
  - **Leak:** if pursuit is left through a party bump instead, the speed-up stays until the next normal exit.

**State 7, melee** (`$150C6`):
```
if +0x28 != 0: frame 0; +0x28 -= 1; if still != 0: return       ; cooldown
if script != 2:
    face dir4(target) (a turn costs a tick)
    if a party member is in reach (first of 0..3): target it, script 2
    else: state 5, script 1
    return
run script 2
event bit 1 (the blow): if the target is still in reach: blow sound, to_hit with $151B8[+0x23]
event bit 0 (end): script 1, +0x28 = 10 - aggr
```
- **No roll, no state exit.** There is no aggression roll; after a blow the monster stays in melee and re-tests reach after its cooldown of `9 − aggr` idle ticks.
- **Validity.** Target validity isn't re-checked in this state, and the blow test doesn't check the target's HP.
- **Reach probe** (`$11514`): a 1-unit-thick slab just outside the monster's front face. A party member is in reach if its 0x40 box touches it (`|Δ| ≤ $40 + half-extent`).
- **Quirk at walls.** When the slab touches a wall edge, the probe skips member 0 and tests the rest against a stale, huge reach (roughly the map row × 256).
  - The 0x80 monsters (monster1, monster4, the Lyncher) hit this whenever they stand centred in front of a wall.
  - With the blow test the loop ends at once, so no blow lands. With the member search, members 1–3 can be "in reach" from far away.
  - **[needs-emulator]** before anyone reproduces it.

**State 8, ranged** (`$14D48`):
1. Turn to face the target (a tick per turn), setting `+0x2B` again.
2. Play script 6.
3. On event bit 1, fire.
4. On event bit 0, back to chase.

- **Choosing the attack.** The random draw `k = ((rng & $15) + 1) mod 3` gives P(k = 0, 1, 2) = 3/8, 2/8, 3/8. k then advances to the next bit set in module `+0x37`, and that attack fires (`$14E1A`).
- **No re-check at release:** there's no sight or validity test between the roll and the release, so the shot aims at the target's position at the release frame.
- **Attacks** (`$155C2`, `$15620`, `$1569C`). Each allocates a free record (`$11120`, from index 4; nothing happens if the table is full). Damage `+0x1E` = attack + 3; the shooter is in `+0x20`.

| `+0x37` bit | Routine | What it fires | Modules |
|---|---|---|---|
| 0 | `$155C2` | one `tfireb` at about `$40` units per tick toward the target | monster3, monster4, monster7, tmummy, tfireman, tvalk |
| 1 | `$15620` | `tlightin` placed directly **at the target's position** | none |
| 2 | `$1569C` | **three** `tfireb`: the first as above, plus two at about ±8° and 0.88× speed (`$14900`) | tanubis, tlyncher |

  The two extra fireballs of bit 2 keep the first one's facing, and both are skipped if fewer than two more slots are free. This is the **Lyncher's volley**, and the **Anubis's** too.
  - **Confirmed in play** (DOS): Anubises fire volleys like a gatling gun the moment the party arrives on level 11.
  - The code explains the rate. All 24 Anubis records have aggression 9, so a roll fires with 92 % chance and the cooldown is about 21 chase ticks. Each Anubis in sight fires three fireballs per volley, and a level with several of them fills the air.

### Reactions to the party
- **`monster_alert` `$1527A`.** It is called when a party member walks into a creature (`$10CBC`) and when a member's melee finds a creature in front of it (`$107C2`).
  - Unless the monster is already in melee (state 7), it targets that member and goes to state 5. The monster's script isn't changed.
  - It also writes `$0100` to the **party member's** `+0x1C`, not the monster's. That looks like a register slip. It replaces the member's script with walking, which cuts the first swing against a monster short (combat.md) **[needs-emulator]**.
  - **Misses alert too:** the member's swing calls it before the hit roll.
  - **Leftover script.** A monster alerted out of state 3 or 8 keeps its script. The chase runs it after each step, so an idle script with turns, or a ranged script running into the death script's bytes, plays on during the chase. A later ranged attack then resumes the stale script position.
- **Ranged and area hits never alert** a monster. They only change HP (hurt sound) or freeze it.
- **No fleeing**, and no low-HP behaviour anywhere.
- **Rats** can never be alerted: they aren't creatures, and the party's melee probe ignores them.

## Combat formulas
- **To-hit** (`$115BE`): `clamp(50 + 2·attack − (defence − 25), 1, 99)` against a d100 roll (table `$1165A`). Attack is halved when record `+0x07` bit 6 is set, which for monsters means outside their wanted light.
- **The roll** uses the d100 table `$1165A`: a roll of 99 always hits and 1 always misses (combat.md has the real hit rates).
- **Melee damage** by class `+0x23` (table `$151B8`, inclusive **min..max** for `rand_range`):
  `(0,2) (1,3) (0,6) (1,5) (0,10) (0,20) (0,30) (0,40) (8,50) (8,60) (10,70) (10,80) (10,90) (10,100) (50,200) (100,300)`
  The damage is then cut by the member's armour band (÷20 / ÷10 / ÷6 / ÷5 for armour 31–50 / 51–75 / 76–98 / 99+) and goes into the member's pending damage (combat.md).
- **Area damage** (spells and explosions): the area pattern above, `d − (d/4)·falloff`. It has no level test, and party members are hit too. The element modifiers on module `+0x25` bits 1/7 exist but no module has those bits. Exact callbacks: magic.md.
- **The party's side** (weapons, to-hit, armour, the FORCE pool, death): combat.md.

## Animation scripts (module `+0x02`)
Module `+0x02` holds the offset of a table of up to 7 word offsets, one per script, followed by the bytecode. Script roles:
- 0 idle (look state)
- 1 walk (walk, chase, pursue)
- 2 melee
- 3 death
- 6 ranged (the same bytes as 2 except for monster7)

The interpreter `$11278` clears the event bits `$33D40`, then runs commands until it outputs one frame.

| Byte | Meaning |
|---|---|
| `00–7F` | show frame n (written as a word to `+0x0A`), `+0x1D += 1`, return |
| `80 d` / `81 d` / `82 d` | x / y / height += d (no collision test) |
| `83 f` | facing = f |
| `84 d` | jump: `+0x1D += d + 2` |
| `85 s` | switch to script s and **continue in the same call** (an unused slot would run the offset table) |
| `86 b` | raise event bit b: 0 attack script finished, 1 blow lands / projectile released, 2 death animation finished |
| `87 t` | `+0x10 = t`, `+0x11 = 0`: sets the tick period. It doesn't advance `+0x1D`, so the next call starts on the argument byte. No monster script uses it. |
| `88` / `89` | turn left / right (facing ∓ 2) |
| `8A p d` | if p ≥ random byte, jump to (position of 8A) + 2 + d, else continue at +3 (p = `$80`: jump with 129/256) |

- **No terminator.** After the last frame, the position runs on into the next script's bytes. The AI switches script on event bit 0.
- **monster7's script 6** has no ending and runs into the module's tick code.

**Timing.** The tick that sets script 2 or 6 runs no script. For example, the Lyncher's script 2 is `03 03 04 86 01 05 06 86 00 06`: frames on script ticks 1–3, the blow (event 1) on the 4th, the end (event 0) on the 6th.

Decoded scripts (frame numbers; `rnd-turn` = the random idle turn; `[evN]` = event bit N):
```
monster1  s0 0 0 0 0          s1 1 2 3       s2 0 4 4 5 [ev1] 5 4 [ev0] 4            s3 5 5 [face0] 6 6 7 7 8 8 9 [ev2] 9
monster2  s0 0 0 0 0          s1 1 2 3 4     s2 5 5 6 6 7 [ev1] 7 7 [ev0] 6 6        s3 0 1 0 1 [ev2] 0
monster3  s0 6 7 8            s1 0 1 2 0 3 4 s2=s6 0 0 5 6 7 [ev1] 7 8 8 7 6 5 [ev0] 5 s3 0 1 0 1 [ev2] 0
monster4  s0 0 0 rnd-turn     s1 0 1 2 1     s2=s6 3 3 4 4 3 [ev1] 3 5 5 [ev0] 5     s3 [face7] 0 6 6 7 7 8 8 9 9 [ev2] 9
monster5  s0 5 6              s1 0 1 2 1 0 3 4 3  s2 0 0 5 6 7 [ev1] 7 8 8 7 6 5 [ev0] 5  s3 [face7] 7 9 10 11 [ev2] 11 0
monster6  s0 0 0 0 0          s1 0 1 0 1     s2 1 2 [ev1] 2 [ev0] 2                  s3 [face7] 1 3 4 [ev2] 4
monster7  s0 0 0 rnd-turn     s1 0 1 2 1 0 3 4 3  s2 0 5 6 7 [ev1] 7 6 5 [ev0] 5  s6 similar, unterminated  s3 [face0] 8 8 8 9 10 11 12 12 12 12 [ev2] 12
tmummy    s0 0 0 rnd-turn     s1 0 1 2       s2=s6 3 3 4 [ev1] 5 5 4 [ev0] 4        s3 [face7] 0 6 6 7 7 8 8 9 9 10 [ev2] 10
trat      s0 2 2 2            s1 0 1 0 1     s2 0 0 2 [ev1] 2 [ev0] 0                s3 [face7] 0 0 3 4 5 [ev2] 5
tfireman  s0 0 1 2 rnd-turn   s1 3 4 3 5 6 5 s2=s6 7 7 8 8 [ev1] 7 9 [ev0] 9         s3 [face7] 0 10 10 11 11 12 12 13 [ev2] 13
tvalk     s0 1 0 2 rnd-turn   s1 3 4 3 5 6 5 s2=s6 7 8 [ev1] 8 7 9 9 [ev0] 9         s3 [face7] 0 10 10 11 11 12 12 13 13 14 [ev2] 14
tanubis   s0 0 0 rnd-turn     s1 0 1 0 2 3 2 s2=s6 4 4 5 5 [ev1] 4 6 6 [ev0] 6       s3 [face7] 0 7 7 8 8 9 9 10 10 11 [ev2] 11
tlyncher  s0 0 0 rnd-turn     s1 0 1 2       s2=s6 3 3 4 [ev1] 5 6 [ev0] 6           s3 [face7] 0 7 7 8 8 9 9 [ev2] 9
```

## Facings
- **Cardinals in practice.** Every monster starts with facing 0, and every AI turn is ±2 or a cardinal (`dir4_toward` `$13B2C`). So monsters face only 0/2/4/6, except after a death script's `83 7`.
  - Ties in `dir4_toward`: SE → south, NE → north, SW → west, NW → north; (0,0) → south.
- **Four image sets only.** Pixel banks come in direction pairs, and the blitter (`$D7CA`..) has no mirroring.
- **8 image sets** exist only for the projectiles and spell effects (`tfireb`, `tmissile`, `twaterb`, `tnonmat`, `tunlock`) and `tplayer`.
- **4 image sets** for all monsters, crows included. Their 12 frames per set are a flap cycle, an attack and gliding poses; the banking can look like a diagonal turn.
- **Crow shadow:** crow frames include the bird's ground shadow, far below it. That matters once monsters get real heights.

## Notable instances
- **The Lyncher** (`tlyncher`, level 13): 999 HP, attack 90, defence 90, damage class 15 (100–300), territory = the whole level. It carries the only **code-14 key**. Opening the code-14 lock (12419, level 13) plays the ending: the lock clears `$32F9C` and the main loop jumps to the end sequence (party.md).
  - **Volleys.** Its ranged attack is the three-fireball volley (`+0x37` bit 2). **Confirmed in play** (retail-checks M12, longplay): volleys of three, aimed at the party. The code aims the middle ball at the target member's position at release, with the other two about ±8° to either side.
  - **Movement checks don't matter for it.** Level 13 has no one-cell corridors and no pits, and it doesn't wander far. So its full-cell box and pit immunity never show in play.
  - **Box.** It has a full-cell box, so it can't enter one-cell corridors (movement.md).
  - **Freeze.** It can be frozen (no `+0x37` bit 7). The intended approach, according to the user's playthrough knowledge: freeze it, then melee it with late-game weapons (40–50 per hit with the right character).
- **Past the Lyncher,** level 13 has six `monster4` (likely the "minotaur-like" creatures; 87–201 HP, attack 40–90, damage up to 100–300) guarding the way to the final door. This matches the user's recollection.
- **Other 999-HP monsters:** `monster2` (27 instances), `monster6` ×6, `tfireman` ×3, `monster7` ×2, `monster4` ×1.

## Port differences in the scripts (open)
The DOS modules' script blocks differ from the Amiga ones in a few bytes beyond the word table (which is little-endian on DOS), in both games:
- most monsters' first `8A 80 d` has d = 3 on DOS and 4 on the Amiga (monster4, monster7, tanubis, tfireman, tlyncher, tmummy, tvalk). With the Amiga interpreter's semantics, d = 3 lands mid-instruction, so this looks like a DOS bug (to confirm against the DOS interpreter);
- padding bytes between the table and the code, and one trailing byte (monster5; tfireman's block is a byte shorter on DOS).

## Open
- **Game tick rate:** at most 16.7 game ticks per second on PAL (party.md); the real rate on a stock A500 is **[needs-emulator]**.
- **RNG seeding:** at power-on, new game and load; watch `$35376`. **[needs-emulator]**
- **Party fields the AI reads:** `+0x27` as the member index, `+0x20` as alive, `+0x1C == 3` as "not a melee target". Dump `$44E20..$44EDF` in play.
- **Quirks to confirm before reproducing them** (all **[needs-emulator]**):
  - the reach probe against a wall: break at `$11560` with Z=1; read d4 and the a1 returned at `$115A6`;
  - `$1527A` writing the member's `+0x1C` (statically it cuts the member's first swing short, combat.md);
  - a frozen monster dying late (`$154EC`);
  - the hurt sound on the first tick (`$14D06`).
- **Sounds are not positional** (sound.md: fixed volume, channels 2+3).
