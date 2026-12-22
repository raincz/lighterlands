# Monsters

Monster types: `monster1`–`monster7` (31–37) and `tmummy`, `trat`, `tfireman`, `tvalk`, `tanubis`, `tlyncher` (56–61). All share one engine AI (`monster_ai` `$14CCE`, api `$6E`), called from each module's tick. The modules contribute sprites, animation scripts, class flags and sounds; none has AI code of its own.

**The manual's names** (manual cross-reference, [manual.md](manual.md), Names): `tlyncher` the Overlord (Cthul Tol Anuin, "The Keeper"), `monster4` Minotaurs, `monster1` Hell Hounds [inferred from the sprite], `tanubis` Annubi, `tvalk` Valkyrie, `tfireman` Incendera ("burning men"), `monster7` and `tmummy` the Undead (skeletons, mummies), `trat` rats, `monster6` scorpions, `monster2` snakes. `monster5` (crows) and `monster3` are not named. `monster3`, seen spawned in play (the user, 2026-12-15): drawn like the crow but much faster, with oddly coloured (seemingly corrupted) art; perhaps a firebird or phoenix left out of the levels for its look. Our names table calls it FIREBIRD.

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
| +0x2B | targeted party member (party record `+0x27`, the member index) | — |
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
- **Game tick rate:** about 11.5–12.2 game ticks per second on a stock A500 (retail-checks E2, party.md). The rat bite cadence measured in R1_monsters_1 (30 ticks per bite at real speed) agrees.
- **Rate.** The object loop (`$FA96-$FAE6`) skips hidden objects, objects on another level, objects in transit and objects with `+0x14` bit 7. Otherwise, when `+0x11` is 0 it reloads it from `+0x10` and calls the tick; when it isn't 0, it decrements it.
  - So the AI runs every `+0x10 + 1` game ticks: 1, 2 or 3 in the data.
  - **All AI counters below count AI ticks.**
- **Freeze.** The freeze projectile's area callback (`$1451E`, installed into `$3314A` by `freeze.obj`) adds the projectile's power `+0x1E` to `+0x11`, saturating at 255.
  - It applies to every hit object that isn't a party member and whose module lacks `+0x37` bit 7.
  - A frozen monster isn't ticked at all: no AI, no animation, no death handling. If it reaches 0 HP while frozen, it keeps standing until the freeze runs out.
  - Confirmed in the emulator (retail-checks M6, `tools/retail_cases/M6.py`): a monster7 frozen for 200 ticks at t427 was punched to 0 HP at t439. It stood there with 0 HP until the freeze ran out at t627, entered the death state on the next tick and was freed 21 ticks later.
  - A party melee hit still alerts a frozen monster (state 5, target set); that only matters if it survives the freeze.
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
  - Monsters present when a level is entered take that tick during the muted settling ticks (`level_settle_ticks` `$182AE` sets `sfx_mute` until 50 frames have passed), so it is never heard.
  - The settle is undrawn, but every object ticks through it, monsters included (`settle_tick` `$182DE` → `game_tick_objects`). The number of settle ticks depends on the level's per-tick cost: 30 on level 2 (below), 262 on a 10-object test level.
  - This holds for every entry, stairs and exits included, not only the level start: each runs `level_enter` `$17F8C` → `level_settle_ticks`. Confirmed in the emulator (retail-checks R1-sound 3, `tools/retail_cases/R1_sound_3.py`): after walking through an exit, 3 of 7 monster7s requested their grunt in the first settle ticks (0–2), and all 3 requests were dropped. Also confirmed by `tools/retail_cases/R1_monsters_3.py`: exit to level 2 at t413, 30 muted settle ticks there (t414–t443), all 7 monster7 had `+0x2E` = low byte of HP after the settle, and the sfx counter `$28456` didn't move during the settle or the 40 ticks after.
  - Shadoworlds (Amiga) does the same: monsters present at entry take their first tick inside the post-transit mute (`sub_1B0A0`), so their first-tick hurt sound is lost. Confirmed in the emulator (R4-sound 1): a mon_hurt `$06` requested in the first mute tick on level 0 was dropped.
  - Only monsters that appear later, shown by a gate, can grunt: half of them do, within a tick or two of appearing.
  - Confirmed in the emulator (retail-checks M7, `tools/retail_cases/M7.py`): 38 grunts in 72 first ticks of shown Anubises; no sound from 6 mummies present at level start.
- **Sounds are not positional** (sound.md: fixed volume, channels 2+3).

**Death** (`$154B4`):
```
if script == 3 (dying):
    run the script; when it raises event bit 2: type = $FFFF (record freed),
    relight if +0x15 bit 6, drop the carried item (api_8a)
    return "handled"
if HP == 0: state 4, script 3, +0x10 = 1 and +0x11 = 0 (one word write, $154F8: death animation every 2nd game tick), death sound
```
- **A freed record keeps its fields.** Death writes only type `$FFFF` and keeps `+0x26` (the object id, `$154CA`) and the rest of the record, script 3 included.
- **Pit deaths.** A pit sets HP to 0, so a pit-fallen creature starts dying on its first tick at the destination and drops its carried item there. Confirmed in the emulator (`tools/retail_cases/R3_magic_1.py`): state 4 at t455, freed at t474, key at the destination. For a cross-level pit that first tick falls in the muted settle ticks after the party arrives, so the death sound is lost [inferred].
  - **Revived monster7 crashes.** A later "show" event on that id turns the type back to 0 and the record resumes its death script (`+0x1C` `$0310`..`$031D`). For monster7 that runs on into garbage frames (78, 117) and Guru `#0000000B` about 19 ticks later. Confirmed in the emulator (`tools/retail_cases/R2_logic_2.py`). It is reachable on level 5 through the light-sensor ambush 10614–10619 (logic.md).

**Random numbers.** One shared 32-bit LFSR at `$35376`: `x <<= 1; if no carry out, x ^= $1D872B41` (`$1862E`; copies at `$15524`, inline in `to_hit` and elsewhere).
- Callers use the low bits of the new state.
- The whole game draws from this one stream, so call order matters for exact replay.
- **Seed.** At power-on the startup code copies an initial block over the save block `$35296` (`$17B44`–`$17B58`). That sets the state to `$89ABCDEF` (image bytes at `$4E8CE`) and overwrites the `$DFF0BFF0` that the program image holds at `$35376`.
- **Nothing else seeds it:** no timer, no input. Every other write to `$35376` is an LFSR step (`$115F0`, `$117A2`, `$11848`, `$15524`, `$1553C`, `$1862E`).
  - Confirmed in the emulator (retail-checks E1, `tools/retail_cases/E1.py`): two boots reached the same state (`$427C34A8`, 42 draws after the seed, at the first tick of a quick start) and replayed the same stream tick for tick while idle.
  - Draws happen only in game logic (0–4 per tick while idle), not per frame. So play depends only on the inputs and the ticks at which they arrive.
- **Load.** `$35376` lies inside the saved block (`$35296 + $E0`), so a loaded game resumes the saved state (read from the code; not run, as the harness has no save disk).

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
- **Acquisition is by scan, so timing matters.** Shadoworlds example: on SW file 05, roamer monster6 10914 found an idle party about 11.5 cells down a straight 1-wide corridor only when one of its 40-look-tick scans fell while it stood at the corridor mouth (27,8). Passing the mouth between scans never acquired it (R4-1, seed A1B2C3D4, no lever).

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
  - Confirmed in the emulator (retail-checks M4, `tools/retail_cases/M4.py`). A monster7 chasing the party went to look in mid-room the moment the party left its box. It then wandered up to the box edge and never past it.
  - **No shots from outside the box either.** A ranged Anubis with the party in plain sight 22+ cells away, but outside its box, neither chased nor fired for about 1500 ticks. As soon as members entered the box it chased and fired (three `tfireb` in one tick).
- **The exception: teleporters.** A creature teleported outside its box gets a new 8×8 box at (cell − 4), clamped at 0 (`api_3a` `$FC72`). Pits don't do this.
  - A creature teleported to another level keeps its HP, and area spells cast on the level it left can still strike it at its destination coordinates (area effects have no level test; `tools/retail_cases/R2_magic_1.py`).
  - **Pits hide a creature from area spells.** A pit sets the creature's HP to 0 (`tpit` `+$178`), and the area effect skips HP 0, so no area spell reaches it afterwards (R2_magic_1).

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
  - Example: the level-6 free-roaming monster7s (`+0x14` = 0, HP 30) follow the party up the x = 32 corridor onto teleporter 10698 when a member stands on that line north of it. Confirmed in the emulator (`R4_magic_2`): a roamer went chase, then pursue (state 6, straight on), then chase again over about 18 cells.
  - A blocked chase step (wall, solid object, territory edge, light rule) ends the chase. The monster re-acquires the party only through a later scan.
  - Confirmed in the emulator (retail-checks M3, `tools/retail_cases/M3.py`): a monster7 chasing into a column, a table or an idle monster went to look at once. It re-acquired the party at the next scan, 6–16 game ticks later (scan nibble 9), and was blocked again within one step. It got round only after wandering had moved it off the line, about 70–170 ticks later.
  - **The light rule** (movement.md, light-zone step) lets a chase or pursue step into an unwanted cell through about 1 time in 8, so light holds a light-loving monster only for a while. Wandering never crosses. Confirmed in the emulator (retail-checks M1, `tools/retail_cases/M1.py`): an Anubis at the edge of torchlight was refused the step into the dark 21 times in about 800 ticks (chase, blocked, look, scan, chase). It then got through and walked the dark to the party, with `+0x07` bit 6 set (half attack).
    - **Escape rate measured** (`tools/retail_cases/R1_monsters_2.py`, three RNG streams; the bypass test `$15316`–`$153E8` reads `$35379 & 7`): 25 escapes in 257 attempts, about 1 in 10 (95 % CI 6–13 %), consistent with 1/8. The refusal runs look geometric (0 to 33, mean 9), with no sign of correlation between tries. One escape took about 540 game ticks (about 45 s) for a chasing Anubis at the torchlight edge.
    - M1's 21 is the first run of the fixed quick-start RNG stream. Nothing draws from the RNG while the monster is hidden, so runs started 12 or 15 ticks later gave the same 21; other streams needed a poked LFSR state.
    - **Pursuit gets no extra chances.** A refused pursue step ends the pursuit (`$15078` → `monster_pursue_drop` `$1509E`: state 3, `+0x28 = aggr/2 + 1`, speed-up undone), as a refused chase step ends the chase (`$14FEC`–`$14FFE`). Both make one bypass attempt per entry, with the same 1/8 test (`$153EA`: `$35379 & 7 == 0` and `monster_chasing_flag` `$15314`, set at `$14FE0` in chase and `$1506E` in pursue). Re-acquisition needs a scan that sees the target, so a party out of sight past the edge gets at most one pursuit attempt each time sight is lost.
      - Confirmed in the emulator (`tools/retail_cases/R2_monsters_3.py`, one setup, one attempt per trial): 41 escapes in 385 attempts (10.6 %) in pursuit, 45 in 390 (11.5 %) in chase.
    - **The dark is no refuge right at the edge.** The light test checks only the destination cell, and melee starts at |dx|, |dy| ≤ `$80`. So a light-bound monster in the last lit cell bites a member standing within half a cell of the boundary, at full attack (it stands in its wanted light, so `+0x07` bit 6 is clear).
      - Confirmed in the emulator (`tools/retail_cases/R2_monsters_2.py`, retail rat `$2F23`, period 2): 267 bites in 12000 ticks from the lit cell next to the member, never entering the dark.
      - **Two cells into the dark** only the bypass gets the monster there: one attempt per scan cycle (refused → look, scan counter reloaded), about one per 890 game ticks for a period-2 rat. In four RNG streams it escaped after 1, 2 and 8 attempts (538, 1641 and 7814 ticks); the quick-start stream made 18 refused attempts in 16000 ticks with no escape. In the dark it bites with bit 6 set (half attack, 0 for a rat).
  - The facing is set before the step, so a blocked monster still faces the party.
- **Melee range** is Chebyshev ≤ `$80` (half a cell) between centres. The `$70` tests at `$14FCA`/`$14FD6` can't be reached.
- **Ranged roll.** Aggression a = 0…9 gives T = 92, 84, …, 20, so the fire chance is `(255 − T)/256`: 64 % at a = 0, 92 % at a = 9. Values a ≥ 12 would wrap; no record has a ≥ 10.
  - After a failed roll the next one comes T visible-chase ticks later; after a successful one, T + 1.
  - The first sighting at ≥ 4 cells rolls at once.
  - `+0x07` bit 7 is set on 60 records, all of modules with ranged attacks (monster4 ×6, monster7 ×22, tanubis ×22, tfireman ×4, tlyncher, tvalk ×5).

**State 6, pursue unseen** (`$1505C`):
- It walks **straight on** in the direction set on entry, for at most 127 steps.
  - Confirmed in the emulator (retail-checks M5, `tools/retail_cases/M5.py`): a monster7 that lost sight when the party turned off a corridor walked straight on, past the opening the party had taken, for exactly 127 steps. It then looked and wandered, and found the party again only by a later scan.
- **Stops:** when it sees the target again (back to state 5), when it is blocked, when the target becomes invalid, or when time runs out.
- **On stopping:** state 3, `+0x28 = aggr/2 + 1`, scan counter reset. A block by a party member retargets.
- **Speed-up** (`$15554`). On entry, if aggr ≥ 8, the module has `+0x36` bit 4 and `+0x10 ≠ 0`: `+0x10 −= 1` (it thinks faster), the countdown `+0x11` takes the new period (`$15578`), and `+0x07` bit 4 is set. A normal exit undoes it.
  - Any monster meeting the three conditions gets it (in the emulator a monster7 and a monster1 given `+0x10 = 1` did, retail-checks M5). In the retail records only the 9 tanubis records meet all three (1 → 0): every other record with aggression ≥ 8 has `+0x10 = 0` or is a tmummy.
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
- **Target re-picked every bite cycle.** The reach search makes the lowest-index member in the front slab the target each time. A target that walks away is replaced at once if another member is then in front (`tools/retail_cases/R2_balance_3.py`, t497); otherwise the monster chases it (`R2_balance_1.py`).
- **Reach probe** (`$11514`): a 1-unit-thick slab just outside the monster's front face. A party member is in reach if its 0x40 box touches it (`|Δ| ≤ $40 + half-extent`). It tests the party record's `+0x1B` (level) and skips a member whose `+0x1C` is 3 (dying script, `$11568`–`$11574`).
- **Party fields the AI reads:** `+0x27` (member index; the word `+0x26` is 0..3), `+0x20` (HP ≠ 0 = alive, target validity `$15242`) and `+0x1C` (script 3 = dying). Confirmed by a dump of the party records in play (`tools/retail_cases/R1_monsters_3.py`): `+0x26` = 0000/0001/0002/0003, HP 16/20/17/18 at `+0x20`, `+0x1C` = 0 when idle.
- **Quirk at walls.** When the slab touches a wall edge, the probe skips member 0 and tests the rest against a stale, huge reach (roughly the map row × 256).
  - The 0x80 monsters (monster1, monster4, the Lyncher) hit this whenever they stand centred in front of a wall.
  - With the blow test the loop ends at once, so no blow lands. With the member search, members 1–3 can be "in reach" from far away.
  - Confirmed in the emulator (retail-checks M9 and E5, `tools/retail_cases/M9.py`, `E5.py`). A monster4 centred in front of a wall stub, in melee on member 0:
    - the member search hit the wall (Z=1 at `$11560`) with a stale d4 of `$0FFE`, about the slab's y. It skipped member 0 and returned member 1, 4–11 cells away (`$115A6`), so the monster retargeted member 1 and played its swing;
    - the blow test then hit the wall too and found nobody (`$115A2`): no blow sound, no damage;
    - after the cooldown it faces `dir4` toward the new target. If that still faces the wall (M9: member 1 exactly diagonal, the tie gives north), it swings at nothing every 20 ticks for as long as that lasts. Otherwise (E5) the next search finds nobody and it goes back to chase, and to look if the new target is outside its box.
  - Without the wall the same setup chased and hit normally.
  - **How it arises in play.** A `$80` monster can't chase into this spot: its step box hits the wall first (`$9942` tests walls before objects; touching counts as crossing), and it gives up. The `$80` monsters (monster1, monster4, tlyncher) do start on a `$20` sub-cell lattice and step 16 units, so the centred position on one axis is reachable. It only gets there when a member engages it from the side of such a wall corner.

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
| 0 | `$155C2` | one `tfireb` toward the target, speed parameter `$40`: `vec_toward` (`$13844`) truncates (dx·16)/len, so 64 units per tick on an axis, 60 up to about 15° off it, 48 per axis on a diagonal (M12 measured 60 on a slightly off-axis shot) | monster3, monster4, monster7, tmummy, tfireman, tvalk |
| 1 | `$15620` | `tlightin` placed directly **at the target's position** | none |
| 2 | `$1569C` | **three** `tfireb` in one tick: the first as above, plus two side balls at about ±8° and 0.88× speed (`volley_spread` `$14900`, below) | tanubis, tlyncher |

  The two extra fireballs of bit 2 keep the first one's facing, and both are skipped if fewer than two more slots are free. This is the **Lyncher's volley**, and the **Anubis's** too.
  - **Side-ball velocities** (`volley_spread` `$14900`). They come from the first ball's `+0x16`/`+0x18` after `projectile_launch` (`$15722`–`$1573A`). For first-ball velocity v = (vx, vy), ball A starts from (vy, −vx) and ball B from (−vy, vx), and each goes through three rounds of c = (c + v) >> 1 with `asr`.
    - Exactly, that is 7/8·v ± 1/8·perp(v): ±atan(1/7) = ±8.13° at √50/8 = 0.884× speed.
    - The asymmetry is only the `asr` rounding (toward minus infinity): a component that starts negative rounds away from zero, a positive one toward zero. Example: v = (60, 0) (slightly off-axis) gives (52, −8) and (52, 7), so −8.75° and +7.66°; on an axis, v = (64, 0) gives (56, ±8), exactly ±8.13°. Other directions give other offsets of up to about a degree (M12 measured −8.6° and +7.5°).
    - The same routine serves the player's multi-fireball spell (`spell_multi_fireball` `$1492E`, via `$149C8`/`$14A82`).
  - **Confirmed in play** (DOS): Anubises fire volleys like a gatling gun the moment the party arrives on level 11. On the Amiga they fire only while the party is inside their box (retail-checks M4); level 11's Anubis boxes are large (x 43–53, y 8–32).
  - The code explains the rate. All 24 Anubis records have aggression 9, so a roll fires with 92 % chance and the cooldown is about 21 chase ticks. Each Anubis in sight fires three fireballs per volley, and a level with several of them fills the air.

### Reactions to the party
- **`monster_alert` `$1527A`.** It is called when a party member walks into a creature (`$10CBC`) and when a member's melee finds a creature in front of it (`$107C2`).
  - Unless the monster is already in melee (state 7), it targets that member and goes to state 5. The monster's script isn't changed.
  - It also writes `$0100` to the **party member's** `+0x1C`, not the monster's. That looks like a register slip. It replaces the member's script with walking. Seen in the emulator (retail-checks M8 and C1, `tools/retail_cases/M8.py`, `C1.py`):
    - **Bump.** On a plain walk into a monster the blocked step sets the member idle in the same tick, so nothing shows. With an attack order it only restarts the walk cycle before the approach goes on. The monster turns on the member: state 5, then melee on its next AI tick.
    - **Swing.** The swing-time alert comes after the reach probe, so the blow itself counts (XP, hit roll, damage), but the follow-through is cut: the member plays a few walk frames, re-arrives and swings again. It happens only while the monster isn't in melee (state 7) when the blow lands. Weapon swings are cut the same way as punches.
    - **So normally no swing is cut:** the approach bump alerts the monster first, and it reaches state 7 before the first blow lands. Every blow is cut against a monster that can't take the member as a target (member outside its box) or can't act (frozen), and the first few against a slow monster (combat.md has the timings).
    - **Pinned by repeated alerts.** An alert on a monster that can't take the member as a target sends it to state 5, which drops at once to look (`$15040`) with `+0x28 = (aggr >> 1) + 1`. It must wait that many look ticks before its next d16 decision, and the next blow alerts it again. Only low-aggression or fast-ticking monsters get a step in between: about aggr ≤ 5 at period 1, ≤ 1 at period 2, any at period 0. Confirmed in the emulator (`tools/retail_cases/R2_combat_3.py`): aggr 9 at periods 1 and 2 stayed pinned; aggr 0 at periods 1 and 2 and aggr 9 at period 0 drifted.
      - **Census.** Of the 154 attackable boxed creature records (rats excluded), 123 drift when hit from outside their box (period 0, period 1 with aggression ≤ 5, or period 2 with aggression ≤ 1). 103 of those 123 have at least one box edge with no wall on it. In `tools/retail_cases/R3_combat_1.py` monster7 `$2ED1` (level 2, period 0, aggression 9) came to a member standing 1.75 cells outside its west edge and engaged it before the member's first blow.
    - Confirmed in the emulator (retail-checks R1, `tools/retail_cases/R1_combat_5.py`, `R1_movement_7.py`):
      - a monster walking into a standing member gives state 5 and then state 7 before the member's first blow, even at AI period 2 (every 3rd game tick), so that swing isn't cut;
      - with a sword against a free monster (in melee) a swing came every 16 ticks, never cut;
      - against a frozen monster (left in state 5 by the alert) every sword swing was cut at the blow (script 2 → 1, damage still dealt), and the next swing came 19 ticks after the last. Punches were cut every time, one every 9 ticks.
    - **Why never in melee.** `monster_alert` starts with `cmpi.b #7,$29(a1)` / `beq $15294`, and that one branch skips the `$0100` write as well as the target change. The swing calls the alert at `$107C2`, after the reach probe and before `party_to_hit` (`$107C6`); nothing in between reads the hand item (the fist/weapon split is inside `party_to_hit`, `$11774`). A monster that walks into a member doesn't go through the alert either: a wandering one goes to state 5 (walk step), a chasing one straight to state 7 (chase step). Either way it is in state 7 before the member's first blow (R1_combat_5 above), so the member's swings aren't cut.
  - **Misses alert too:** the member's swing calls it before the hit roll.
  - **Leftover script.** A monster alerted out of state 3 or 8 keeps its script. The chase runs it after each step (`$15004`), so an idle script with turns, or a ranged script running into the death script's bytes, plays on during the chase. Its events are ignored there (no shot, no state change). A later ranged attack then resumes the stale script position: `$14D48` resets the script only if `+0x1C` isn't 6.
    - **Only scripts 0 and 6 can be carried into the chase.** Script 2 is set only in melee (`$1511E`), melee is left only via `$15126` (script reset to `$0100`) or death, `monster_alert` skips state 7, and no monster script uses op `$85` (set script, `$11342`).
    - Every monster's script 2 also runs on past its `86 00` end event into script 3 (death) and then into code. That matters only if the script is played elsewhere: melee always switches to script 1 on event 0 (`$1519A`).
    - **For monster7 this crashes the game** (see Animation scripts). It takes a hit-and-run during a monster7's ranged animation: a member bumps or hits it before the release, then stays more than half a cell away, so the monster keeps stepping instead of entering melee (which resets the script). About 9–14 chase steps are enough.
    - Confirmed in normal play, with no pokes during the trial (retail-checks R1, `tools/retail_cases/R1_movement_6.py`). A member bumped the monster diagonally during the volley, and then ran off at 90°. The bump was timed so that the alert fell on a tick without the monster's AI. By the monster's next AI tick the member was at (+`$50`, −`$A0`), out of melee range. The chase ran the stale script 6 on, and the machine crashed (Guru `#0000000B`) about 9 chase steps after the alert.
    - If the alert falls on a tick where the monster's AI also runs, the monster steps into melee range before the member moves, enters state 7 and resets the script: no crash (3 trials).
- **Ranged and area hits never alert** a monster. They only change HP (hurt sound) or freeze it.
- **No fleeing**, and no low-HP behaviour anywhere.
- **Rats** can never be alerted: they aren't creatures, and the party's melee probe ignores them.
  - Confirmed in the emulator (retail-checks C4, `tools/retail_cases/C4.py`): the attack cursor never offers a rat. A forced attack command walks the member onto the rat, where it stands without swinging (rat HP unchanged). The bow doesn't fire at a rat.
  - **Rats still bite.** They find the party on their own (almost always by a scan, see Time to engage), chase it, reach state 7 and use the ordinary melee (`$150C6`): on script 2's event 1, `melee_reach` (`$15156`), then `melee_damage` (`$1517A`) with damage class 0 (0–2 per bite) and `to_hit` with attack 0, so about 79 % of bites hit a member with armour 0. `party_apply_damage` (`$1143A`) applies it.
    - **Cadence.** Aggression 0 gives a cooldown of 10 AI ticks plus 5 AI ticks of script 2: a bite every 15 AI ticks. That is every 30 game ticks (about 2.5 s) for the 17 period-1 rat records (free roamers, whole-level box) and every 45 for the 5 period-2 records (boxed, light-bound, `+0x07 = $26`); 22 rat records in all. Confirmed in the emulator: the boxed period-2 rats bite every 45 game ticks exactly (`tools/retail_cases/R2_monsters_2.py`, 342 bites, no other gap).
    - **Time to engage.** The rat's initial `+0x2A = 1` makes its first look tick a scan.
      - In sight (≤ 15 cells, clear line), it acquires at its first look state, 3–253 game ticks after appearing (median about 20). It then walks a cell per 32 game ticks (16 units per AI tick), so the first bite comes about 32·(d − 0.5) + 12 ticks after acquisition: 15–460 ticks at 1 cell, 300–500 at 10, 430–630 at 14.
      - Out of sight, the next scan is 40 look ticks later (about 560 game ticks), and it succeeds only once wandering has brought the rat into range: 250–3000+ ticks at 20–30 cells, and a quarter of the trials had no bite in 4 minutes.
      - Confirmed in the emulator (`tools/retail_cases/R2_monsters_1.py`, retail rat `$2F1F`, 8 trials per distance): every one of 53 acquisitions came from state 3 (a scan). `tools/retail_cases/R2_balance_4.py` agrees (first melee 45–108 ticks from 2 cells, 462–692 from 15) and saw 46 scans and 1 walk bump in 47 detections, so in open rooms the scan wins.
      - **Walk bump vs scan.** A wandering monster that walks into a living member targets it (state 0 → 5) with no scan. How much that matters depends on the scan nibble (`+0x25` high nibble). Confirmed in the emulator (`tools/retail_cases/R3_monsters_2.py`, a 1-cell L corridor, party standing 1 or 2 cells round the corner, 30 trials each):
        - a nibble-0 rat (`$2F1F`; the free roamers and the rats, 92 records, scan every 40 look ticks) found the party by bumping in 17/30 (1 cell round) and 20/30 (2 cells round), detection after 114–2120 ticks. It often bumped after walking in plain view: at 2 cells every bump was at (30,19), after 2 cells down the open arm;
        - a nibble-9 monster7 (137 records, scan every 4 look ticks) found it by a scan in 29/30 and 30/30, as soon as it had line of sight from the corner cell or just before it.
        - So walk bump is a main acquisition path only for nibble-0 monsters in corridors and at corners. For the common `$99` monsters it is rare everywhere.
    - **Light-bound rats in the retail data.** On level 3 both boxed rats' boxes (`$2F38`, `$2F39`) are fully lit by wall torches. On level 2, `$2F1E`'s 1×9 box is all dark (it roams freely with bit 6 set), and `$2F22`/`$2F23` have partly lit boxes. The edge rule above (Chase) applies to them.
      - **They end up held in the light.** Wandering crosses dark to lit but never lit to dark (wandering clears `monster_chasing_flag` `$15314` at `$14E2C`, so the bypass never applies), so a partly lit box is a one-way drift. Confirmed in the emulator (`tools/retail_cases/R3_monsters_1.py`, 8 RNG streams, party outside both boxes): `$2F22` (1×8 box at (44,39), lit x 48–51 from wall torch 10087) reached the lit cells after 210–290 game ticks; `$2F23` (9×15 box at (54,32), 22 lit cells at x 59–62, y 39–45 from wall torch 11688) reached them after 1640–11390 ticks (median about 4700, about 6.5 min; worst about 16 min).
      - Neither stepped back into the dark in the 4000+ ticks after (0 lit → dark moves in 16 rat-runs). Inside the patch they keep moving over every lit cell.
      - Wall torches don't burn (party.md, Torches), so the trap lasts while the torch is on the wall. With the torch in place only the chase bypass gets a rat out, and that needs the party inside the box. So a player arriving more than a few minutes after entering level 2 meets `$2F22` at x 48–51 and `$2F23` in the torch-lit east end of its box.
      - **Taking the torch frees it at once.** Confirmed in the emulator (`tools/retail_cases/R4_monsters_3.py`, rat `$2F23` poked into its patch, ttorch 11688, party in the room but outside the box):
        - Control: with the torch on the wall it stayed on lit cells for 3000 ticks (301 polls, 15 lit cells, 0 dark).
        - Torch taken and put out (a real take command by member 0; the lit bit is cleared as the panel-button hold does): every box cell read light 0. The rat's next step came from a dark cell, so L(current) = 0 isn't the wanted light: bit 6 set, plain step (`$15372`–`$1537A` bset #6, bra `$153D8`). It left the old patch at once and roamed 10 cells outside it, bit 6 set on every poll (801 and 1201 polls in two runs). So with the box dark it roams the whole box at half attack.
        - Torch taken and kept lit: carried to (55.1,48.5) it lit 3 box cells at (54..56,45..46). The rat roamed 25 cells outside the old patch (bit 6 on 1108 of 1201 polls), drifted into the new party-lit patch at t+940 and was held there until t+1870, when the carried torch burnt down (fuel < 20 shrinks the patch) and the cell went dark.
    - **Light-bound monsters in the retail data** (all 144 records with `+0x07` bit 5). Census by the light at level entry: each of the 13 levels booted as level 1, light plane dumped, each box flood-filled from the monster's cell through plane-A walls (closed doors and solid objects ignored). Source: `tools/retail_cases/R4_monsters_1.py` (`R4_LEVEL=1..13`).
      - **By day: 54 partly lit, 62 all dark, 28 all lit.**
      - **All lit (28).** Mostly the outdoor levels by day, where the base light is 2: L1 crows ×4, L7 ×12, L13 ×7. In dungeons: L3 rats `$2F38`/`$2F39` and L10 monster2 `$2C58`–`$2C5A` (box (22,3) 4×1).
      - **All dark (62).** They never meet light, so they roam freely with `+0x07` bit 6 set (half attack) for good.
      - **Partly lit (54).** These drift into the light and stay there:

| Level | Records |
|---|---|
| 2 (10) | monster7 `$2DA7`, `$2740`, `$2751`, `$2768` (hidden), `$27AB`, `$27AD` (hidden), `$27F8`, `$2ED1`; rats `$2F22`, `$2F23` |
| 3 (3) | monster7 `$27BC`, `$27BF`; tvalk `$2F3A` |
| 4, 5, 6 | monster4 `$2FDB`; monster7 `$2E58`; monster4 `$2FDD` |
| 8 (3) | monster2 `$2B3A`; tmummy `$2E71`, `$2E72` |
| 9 (9) | monster2 `$2BAF`, `$2BB0`, `$2BB1`, `$2BCC`, `$2C1D`, `$2C1E`, `$2C1F`; monster6 `$2F63`; tanubis `$3063` |
| 10 (10) | monster2 `$2C7A`–`$2C7F`; tanubis `$3069`, `$3080`, `$307F`; tmummy `$2E95` |
| 11 (10) | monster2 `$2F4E`; monster6 `$2F4F`, `$2F50`; tanubis `$30AC`–`$30B2` |
| 12 (6) | tfireman `$2FF0`, `$2FF1`, `$2FF2`, `$2FF6`; monster4 `$2FF3`, `$2FF4` |

      - **Drift confirmed for non-rats** (`tools/retail_cases/R4_monsters_2.py`). L11 tanubis `$30AD`, `$30AC` and `$30AE` (scan nibble 9, period 1, party outside their boxes, everything else hidden) first entered the lit patch at t+530, t+7920 and t+10780. None moved lit → dark in the 4000+ ticks after, and each then wandered every lit cell of its patch.
      - **Teleporter single-cell traps (13 of the 54).** The only lit cell is a teleporter's dim cell (ttele has the lit bit and light `$14`): the monster2 groups `$2BAF`–`$2BB1` and `$2C1D`–`$2C1F` (L9) and `$2C7A`–`$2C7F` (L10), and monster4 `$2FDD` (L6). All have `+0x14 = $12` (they avoid teleporters), so the 0x40-box monster2s are held in one cell beside it (whether full-box monster4 `$2FDD` can reach its cell at all is open). Confirmed in the emulator (R4_monsters_2, L10 group: 999 HP, period 0, box (57,56) 6×7, teleporter `$2C79` at (62.5,56.5)): `$2C7C` reached the teleporter cell at t+90 and `$2C7B` at t+490. Each stood at x 62.000, touching the teleporter's box but never teleported, and stayed in that one cell for the rest of the 30000-tick run (2992 and 2952 polls). `$2C7A` never reached it in 30000 ticks.
      - **tfireman** (L12): its patch includes its own emitted light [inferred: it may never be bound].
      - **Outdoor levels at night** (phase 3 poked): 11 of L7's 12 and 6 of L13's 7 have partly lit boxes (torch patches only), the Lyncher included (49 lit cells of 3906). All 4 L1 crows are in all-dark boxes.
    - **FORCE first.** FORCE soaks `min(d/2 + 1, FORCE)`, so with FORCE ≥ 2 every bite of 1–2 is soaked completely. A rat drains FORCE first (about 0.8 a bite at armour 0) and only then HP. FORCE 70 lasts about 90 bites (about 3.7 min); after that a 20-HP member dies in about a minute (combat.md).
    - **Nothing stops it.** State 7 has no exit while someone is in reach, and the party can't hurt rats. This is the party death seen in C4.
  - Confirmed in the emulator (retail-checks R1, `tools/retail_cases/R1_combat_1.py`, `R1_balance_2.py`, `R1_balance_3.py`, `R1_monsters_1.py`). In R1_monsters_1 (the retail rat record `$2F1F`: period 1, whole-level box, `+0x25 = 0`, HP 30), 50 bites came exactly 30 ticks apart. With FORCE 70 and armour 0, 28 of 49 bites did damage, FORCE fell 39 and HP never dropped. With FORCE poked to 0, member 1 went from 20 to 0 HP in about 28 bites (t1915–t2755, one +3 regeneration in between), and the rat moved on to member 3 at its next reach search.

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
- **monster7's script 6** has no ending and runs into the module's tick code, and that **crashes the game**. Script 6 is `00 05 06 07 86 01 07 06 05 86 00 05`; the tick code after it is `4E 75 2A 6E 00 6E 4E 95`.
  - In a normal ranged attack event 0 ends the script before that. Only a stale script 6 in the chase (Leftover script) runs on.
  - It shows seven garbage frames (78, 117, 42, 110, 0, 110, 78). Then `$95` is op `$15`, beyond the 11 entries of `anim_op_jt` (`$112D2`). Entry 21 is the long `$11400008`, `$400008` on a 24-bit A500, and the jump there ends in Guru Meditation `#0000000B`.
  - Confirmed in the emulator: by a poked alert during the volley (retail-checks E4, `tools/retail_cases/E4.py`), and in normal play by a timed hit-and-run (retail-checks R1, `tools/retail_cases/R1_movement_6.py`; see Leftover script).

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
- **Death poses in one set only.** A module with a frame table per direction pair (`+0x36` bit 6) has its death frames only in the table of the pair its death script turns to, and the script always turns first (`83 7` → the 4th pair, `83 0` → the 1st). Frame table lengths per pair, Shadowlands Amiga [static]:

  | Module | Tables (offsets) | Frames per pair | Death frames (s3) |
  |---|---|---|---|
  | monster1 | 8, 88, 168, 248 | 10, 10, 10, 10 | 5–9 at face 0 |
  | monster4 | 8, 56, 104, 152 | 6, 6, 6, 10 | 6–9 at face 7 |
  | monster6 | 8, 8, 32, 32 | 3, 3, 5, 5 | 3–4 at face 7 |
  | tanubis | 8, 8, 64, 64 | 7, 7, 12, 12 | 7–11 at face 7 |
  | tfireman | 8, 88, 168, 248 | 10, 10, 10, 14 | 10–13 at face 7 |
  | tlyncher | 8, 64, 120, 176 | 7, 7, 7, 10 | 7–9 at face 7 |
  | tmummy | 8, 56, 104, 152 | 6, 6, 6, 11 | 6–10 at face 7 |
  | tvalk | 8, 88, 168, 248 | 10, 10, 10, 15 | 10–14 at face 7 |

  So each death is drawn from one direction only. The Lyncher's frames 7–9 (32, 28 and 20 rows) are its dissolving spirit, and they end at the last byte of the module. Its 4th set's cast frames 3–6 have their own pictures too (46 and 45 rows tall, against 34–41 in the other sets). Shadoworlds' directional monsters are laid out the same way (e.g. talien3 10, 10, 10, 17).
  - The other modules (monster2, monster3, monster5, monster7, trat) have a single frame table, so every frame exists in all four sets.
- **8 image sets** exist only for the projectiles and spell effects (`tfireb`, `tmissile`, `twaterb`, `tnonmat`, `tunlock`) and `tplayer`.
- **4 image sets** for all monsters, crows included. Their 12 frames per set are a flap cycle, an attack and gliding poses; the banking can look like a diagonal turn.
- **Crow shadow:** crow frames include the bird's ground shadow, far below it. That matters once monsters get real heights.

## Notable instances
- **The Lyncher** (`tlyncher`, level 13; manual: the Overlord, Cthul Tol Anuin, "The Keeper", [manual.md](manual.md)): 999 HP, attack 90, defence 90, damage class 15 (100–300), territory = the whole level. It carries the only **code-14 key**. Opening the code-14 lock (12419, level 13) plays the ending: the lock clears `$32F9C` and the main loop jumps to the end sequence (party.md).
  - **Volleys.** Its ranged attack is the three-fireball volley (`+0x37` bit 2). The middle ball aims at the target member's position at release, with the other two at about ±8° (skewed by the rounding, see Attacks).
  - Confirmed in the emulator (retail-checks M12, `tools/retail_cases/M12.py`): the retail Lyncher record fired 16 volleys in 900 ticks while 4 or more cells away, every one three `tfireb` created in one tick, about every 52–57 ticks (about 4.5 s). The middle ball flew at 60 units per tick straight at the party (slightly off an axis; 64 on one, see the ranged table), the others at 53.6. Each carries damage attack + 3 and the shooter's table offset in `+0x20`.
  - **Movement checks don't matter for it.** Level 13 has no one-cell corridors and no pits, and it doesn't wander far. So its full-cell box and pit immunity never show in play.
  - **Box.** It has a full-cell box, so it can't enter one-cell corridors (movement.md).
  - **Freeze.** It can be frozen (no `+0x37` bit 7). The intended approach, according to the user's playthrough knowledge: freeze it, then melee it with late-game weapons (40–50 per hit with the right character).
- **Past the Lyncher,** level 13 has six `monster4` (the Minotaurs: manual cross-reference, [manual.md](manual.md); 87–201 HP, attack 40–90, damage up to 100–300) guarding the way to the final door. This matches the user's recollection.
- **Other 999-HP monsters:** `monster2` (27 instances), `monster6` ×6, `tfireman` ×3, `monster7` ×2, `monster4` ×1.

## Port differences in the scripts
The DOS modules' script blocks differ from the Amiga ones in a few bytes beyond the word table (which is little-endian on DOS), in both games:
- most monsters' first `8A 80 d` has d = 3 on DOS and 4 on the Amiga (monster4, monster7, tanubis, tfireman, tlyncher, tmummy, tvalk; e.g. DOS `TYPES/MONSTER4.OVR` at 0x144: `8a 80 03 89 84 f8 88 84 f5`). This is **not a data bug**: it matches the DOS interpreter.
  - DOS `MAIN.EXE`'s 8A handler (image offset 0x523F; image = file + 0x200; dispatcher 0x51A6, table at 0x5260) continues in the same call at 8A + 3 + d but stores `+0x1D += d + 2`, i.e. 8A + 2 + d. The Amiga handler (`$11384`) does both at 8A + 2 + d.
  - So DOS d = 3 reaches the same `88` turn-left op as the Amiga's d = 4, and the 129/256 left turn works on DOS too. With d = 4 DOS would skip the turn.
  - Side effect on DOS: `+0x1D` lags a byte, the `84` loop jump after the turn stores `$FF`, and the next frame's increment wraps it to 0. So after every left turn the idle script's first frame plays one extra tick (monster4 s0 shows three 0-frames instead of two).
  - The DOS `84`, `85`, `86`, `88`/`89` handlers (0x51F3, 0x5203, 0x5214, 0x5225/0x5232) agree with the Amiga. Shadoworlds DOS wasn't checked.
- padding bytes between the table and the code, and one trailing byte (monster5; tfireman's block is a byte shorter on DOS).

## Open
- **Needs an emulator:**
  - Outdoor levels at night: do the light-bound monsters standing in dark cells (L7 monster1/monster4, L13 monster4 and the Lyncher, L1 crows) roam freely with `+0x07` bit 6 set, so the Lyncher's attack 90 becomes 45 in the to-hit roll? And are those inside a torch patch at dusk held there until dawn? Needs a run on L13 (or L7) with the phase poked to night, checking bit 6 on the Lyncher and its to-hit against a member.
  - Is the cell a tfireman (L12, 4 records, `+0x07 = $A6`, own light via `+0x25` bit 2) steps into always lit by its own light, so the light-zone rule never binds it? Or does its light lag a tick (light_dirty is set only on a cell change), so it is held at a patch edge? Needs a run on L12 with the torches removed.
  - Can monster4 `$2FDD` (L6, 0x80 box, avoids teleporters) ever reach its only lit cell (32,1), the cell of ttele 29CA? Or does its full-cell box always overlap the teleporter there, so its box is in effect all dark? The L10 monster2s (0x40 box) did reach theirs.
  - Does any gate show hidden torches, or open and close doors, so that a box's lit or reachable part changes during play? The census used the light plane at level entry and walls only (closed doors and solid objects ignored).

### Undecidable from retail
The design calls on these are recorded in design.md ("Monsters and retail bugs: where we leave retail"); this list keeps the retail facts.

- **Does ordinary play reach the reach-probe wall quirk** (a centred `$80` monster in melee beside a wall end)? The quirk is a stale-register bug, so whether play reaches it doesn't change what to do. A `$80` monster can't walk into the spot (E5); only a side engagement next to a wall end produces it.
  Design call: whether melee reach treats a wall touching the slab as "nobody in reach" for every member (the evident intent) or reproduces the stale-reach retargeting of far members 1–3.
- **The monster7 crash.** Answered for retail: normal play reaches it by a timed hit-and-run (R1_movement_6), and retail behaviour is a crash, which no reimplementation should copy. What the scripts should do instead can't be read from retail.
  Design call: how to treat the stale script after an alert: (a) reset to the walk script on alert (cleanest), or (b) keep the leftover script but stop at the script's end or wrap to its start, keeping the cosmetic leftover frames without the crash.
