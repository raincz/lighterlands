# Combat, damage and the party's life (retail, Amiga SKR)

How the party fights, how members take damage, die and come back, and how experience raises them. The monster side (AI, monster blows, ranged attacks) is in [monsters.md](monsters.md), spells in [magic.md](magic.md), and movement and collision in [movement.md](movement.md). This page describes the original only.

Addresses refer to the Amiga SKR main program; `tmissile+$126` means offset `$126` in `tmissile.obj`. Names come from [symbols/shadowlands-amiga-skr.sym](symbols/shadowlands-amiga-skr.sym).
- A **game tick** is one pass of `game_tick_objects` `$FA52`.
- An object's own tick runs every `+0x10 + 1` game ticks.
- A **script call** is one call of the animation interpreter for that object.

**Confidence.** Statements without a tag were read from the code and checked by an independent reviewer. **[inferred]** means reasoned but not fully traced. **[needs-emulator]** means runtime only (list at the end).

## Summary
- **Attacking is a command.** Clicking a creature with a weapon (or nothing) in hand makes the member walk up to it and swing until that object's HP is 0. Only the leader's clicks create commands; followers never attack on their own.
- **The blow hits whatever creature is directly in front of the member**, not necessarily the one clicked.
- **To-hit:** `clamp(50 + 2·combat level − (defence − 25) + condition bonus, 1, 99)` against a d100 table. A roll of 99 always hits and 1 always misses.
- **Damage:** weapon `rand(min..max)` scaled by the weapon's condition, plus a strength bonus of −10…+40, minus a cut that depends on the defender's armour band.
- **Armour is the shield** (10–50) plus potions and spells.
- **Damage taken** is soaked partly by a FORCE pool, then comes off HP.
- **Death** leaves bones (an item) and the member's inventory on the floor. An altar brings the member back with 1 HP. When all four are dead: "YOU HAVE FAILED IN YOUR QUEST".
- **Experience** comes from swinging and hitting, not from kills. Levels raise maximum strength and HP.
- **The party can't hurt rats at all, but rats hurt the party:** one 0–2 bite per 30 ticks (45 for period-2 rats), drained from FORCE first.

## Records

### Party member record (objects 0–3)

| Field | Meaning |
|---|---|
| `+0x00` | type: 0 alive, `$FFFF` after the death animation |
| `+0x07` | bit 0 bow mode; bit 1 "arrived" (the next walk tick ends the walk); bit 5 asleep; bit 6 overloaded |
| `+0x08` | facing |
| `+0x10` / `+0x11` | tick period / countdown: 0 walking, 1 during a melee swing, 2 during a bow volley, `$22` asleep |
| `+0x14` / `+0x15` | action bits: `+0x14` bit 1 walking; `+0x15` bit 4 attack order, bit 6 casting |
| `+0x1C` / `+0x1D` | animation script / position |
| `+0x20` | **HP** (word) |
| `+0x22` | **armour** (byte, ARMOUR) |
| `+0x24` | **combat level** (byte, COMBAT LVL) |
| `+0x26` | member number 0–3 (monsters read the low byte `+0x27`) |

### Control block ("ctrl", record `+0x16` → `$35640 + n·$A2`)

| Field | Meaning |
|---|---|
| `+0x00` / `+0x02` | walk target (the target object's position while following it) |
| `+0x04` | target object (−1 none) |
| `+0x08` | slot 0 = **hand** (weapon, bow, spell item) |
| `+0x08..+0x26` | slots 0–15 |
| `+0x28` | slot 16 = **armour slot** (shields only) |
| `+0x2A` | flags: bit 0 emits light, bits 4/5 light rising/fading, bit 6 casting from a book |
| `+0x30` | blocked counter (walking) |
| `+0x36` / `+0x38` | combat XP / magic XP (words, saturating) |
| `+0x3B` | magic level (MAGIK LVL) |
| `+0x3C` / `+0x4C` | strength / max strength |
| `+0x40` / `+0x41` | water / food, 0–70 |
| `+0x44` | **pending damage** |
| `+0x46` | damage the member dealt in melee, added by `party_to_hit` at `$11828`/`$118C2` (shown on the portrait) |
| `+0x48` | copy of `+0x44` made at `$12308` before clearing it; the portrait shows damage taken from it |
| `+0x4A` | previous `+0x46`, for the display |
| `+0x4D` | armour of the worn shield |
| `+0x50` | max HP |
| `+0x52` | **FORCE** pool, 0–70 (shown as a bar on the sheet) |
| `+0x5A` | facing of the current swing |
| `+0x66` / `+0x68` | shot / cast velocity |
| `+0x6C..+0x6F` | light spell: duration, current, target |
| `+0x70` / `+0x76` | armour / strength boost timers (game ticks) |
| `+0x8A` / `+0x8C` / `+0x8E` | food / water / regeneration countdowns |
| `+0x98..+0x9E` | 600-tick highlight timers of sheet labels after a level-up |

## Weapons

| Module | Damage min–max | Weight | In the data (count: condition) |
|---|---|---|---|
| `tsword` (11) | 1–20 | 10 | 4: 23, 50 ×2, 99 |
| `taxe` (49) | 5–20 | 8 | 1: 33 |
| `tdaxe` (50) | 5–30 | 10 | 8: 50 ×4, 69, 99 ×3 |
| `thammer` (51) | 1–15 | 10 | 10: 50 ×9, 70 |
| `tdagger` (53) | 1–6 | 10 | 3: 50 |
| `tstaff` (54) | 1–3 | 10 | 1: 50 |
| `tstick` (55) | 1–3 | 6 | 7: 50 |
| `ttorch` (1) | **1–8** (8 only at full fuel) | 13 | 116 torches: fuel 36 or 99 |
| fists | 1–6 | — | — |
| `tbow` (29) | arrows 4–28 | 10 | 17: charges 50 ×13, 10, 15, 25, 99 |
| `shield` (40) | armour 10–50 by frame | 20 | 10: frames 0, 1, 1, 2, 2, 3, 3, 4, 4, 4 |

- **Module fields:** module `+0x25` bit 0 marks a melee weapon; `+0x27` bit 6 the bow. `+0x28`/`+0x2A` hold the damage min/max.
- **Condition:** a weapon's record `+0x1E` is its condition (max in `+0x1F`). Every swing wears it by 1 when `rng & 3 == 0` (`$107A2`), never below 1.
- **Torch:** a torch is a melee weapon, and its condition is its fuel.
  - A lit torch burns 1 fuel per 92 ticks (C9). Swinging wears it on top of burning, 1 in 4 blows like any weapon (`rng & 3 == 0` at `$107A2`). Confirmed by a breakpoint in the emulator (R1_combat_2, tools/retail_cases/R1_combat_2.py): every roll with low bits 00 wore the torch, and no other did.
  - Measured: 35 wear in 147 blows of a lit torch over 2400 ticks; the fuel fell 61 = 26 burnt + 35 worn (R1_balance_1). With four other RNG seeds an unlit torch wore 67 times in about 312 blows, 0.215 per blow (R1_combat_3).
  - C9's "about 1 in 7" was a counting error. It counted fuel-change events, not fuel points: 35 events for a 45-point drop, because a burn and a wear on the same tick show as one change. 45 − 20 burnt = 25 worn in about 115 blows, close to 1 in 4.
  - One swing cycle against a still monster draws just 2–4 RNG values (mostly 2: the wear roll and the to-hit roll), and the stream is fixed from the boot seed. So a fixed test replays nearly the same stretch of it, and a short run can land on a poor one (13 of 90 rolls in R1_combat_2).
  - Burning and wear are independent. The torch's tick decrements the fuel on its own 46-torch-tick counter (`ttorch+$150..$186`), and nothing overwrites the swing's decrement.
  - An unlit torch doesn't burn but still wears when swung (C9).
  - Damage scales with fuel (condition scaling below): 8 only at full fuel, 7 once one point is gone, 4 at about half. A burning torch hits weaker and weaker; across 110 hits the top was 7 (C9).
- **Staffs and sticks** are only weak melee weapons; they have nothing to do with magic.
- **Altar:** it restores condition, bow charges and torch fuel.

## The attack

**The click** (`$AF90`, the only builder of command 6):
- **With a weapon or nothing in hand:** command 6 (attack), with the object under the cursor as the target.
- **Target rules:** the target must be object index 5 or higher (`$AFBA` `cmpi.l #$44F10`). Anything below, a party member or object 4, turns the click into a plain walk, so object 4 can't be attacked by a click, with melee or a bow. Clicking empty floor gives a target of −1. Confirmed in the emulator (R3_party_1b, tools/retail_cases/R3_party_1b.py).
  - This happens in real play: on retail level 2 a creature sits at object index 4 once the first 8 records have been carried off. Confirmed in the emulator (R4_party_1, tools/retail_cases/R4_party_1.py).
- **Holding the button:** the click doesn't change the cursor mode, so a held button in attack mode re-issues command 6 every frame (29–31 commands in a 0.6 s hold, 4 in an 80 ms click). A busy member (script ≥ 2) drops them; between swings they are accepted. Confirmed in the emulator (R3_interaction_3, tools/retail_cases/R3_interaction_3.py). For the effect on cadence see "Held button" below.
- **With a spell item in hand:** the click casts instead (magic.md).

**Command 6** (`cmd_attack` `$136FA`). Like every command, it is dropped if the member is busy (script ≥ 2, movement.md).
- **Fists or a melee weapon:** walk to the target.
- **Bow:** fire, unless its charge is 1 (empty).
- **Any other hand item:** no attack.

**The order sticks.** A walk order can't call a member off its attack target.
- `cmd_walk` (`$13508`) sets only record `+0x14` bit 1 and ctrl `+0`/`+2` (the walk target).
- `party_walk_tick` (`$1028E`; code at `$102B8`–`$10312`) copies the target's position over the walk target while record `+0x15` bit 4 is set and the target is valid.
- So the order ends only when the target dies, vanishes or is carried. During a swing (script ≥ 2) a new command is dropped anyway.
- **Bump retarget.** A member with an attack order (`+0x15` bit 4) that is blocked by a creature (module `+0x27` bit 5) calls `monster_alert`, then makes the blocker its target (ctrl `+4` := blocker, `$10CD0`), bumps the blocked counter `+0x30` and faces it (`$10CB4`–`$10CEC`). Confirmed in the emulator: an order with target −1 wedged against monster A became an attack on A (R4_interaction_1, tools/retail_cases/R4_interaction_1.py).
- Also confirmed in the emulator on Shadoworlds (R2-3), whose code is the same.

**Approach.** The member follows the target's position every tick. It can't overlap a solid creature, so the walk ends with a bump:
- the creature is alerted (`monster_alert`; this happens on any bump, attack order or not). It goes to chase (state 5) on the member and to melee (state 7) on its next AI tick;
- the member faces it, and the walk stops.
- `monster_alert` also writes `$0100` to the member's script. On a bump this is harmless: the blocked walk sets the member idle in the same tick, and with an attack order it only restarts the walk cycle before the approach goes on. Confirmed in the emulator (M8, tools/retail_cases/M8.py).
- A creature bump with an attack order takes no detour: `party_bump_creature` returns at `$10CEC`, before `$10C6C` and its call of `party_detour`. Every other blocked step does go there: a wall, furniture, or a creature without an attack order. So the leader on its way to a creature detours round a pillar's corner or a table (movement.md, Detour), trying the direct cardinal toward it each tick; its stop at the creature itself leaves the boxes less than a step apart (Reach gap, below). Code reading (`$10B4C`–`$10CEC`, `$10DA0`); not run in the emulator for this. We step along an axis toward the creature instead of the random detour (deviations.md D-C15).

**Arrival** (`$10550`):
1. The facing is rounded to a cardinal.
2. The **reach probe** checks a slab one unit thick just outside the member's front face (`$114AC`).

   | Facing | Slab centre | Half-extents |
   |---|---|---|
   | N | (x, y − 0x41) | 0x38 × 1 |
   | E | (x + 0x40, y) | 1 × 0x38 |
   | S | (x, y + 0x40) | 0x38 × 1 |
   | W | (x − 0x41, y) | 1 × 0x38 |

   - A wall edge inside the slab means nothing is in reach.
   - Otherwise it takes the **first** creature in table order (objects 4..N) that is solid, not dying, and overlaps the slab. Party members (objects 0–3) are never probed, so melee can't hit a member.
   - **Confirmed in the emulator (C3):** ordered to attack the farther of two monsters in a line, the member bumps the nearer one and every blow lands on it (127 damage to 0 in a corridor, 93 to 0 in the open). The ordered target still has HP, so the member keeps fighting the nearer one until it dies (tools/retail_cases/C3.py).
3. **In reach:** swing (script 2), or punch (script `$12`) with an empty hand. The member's tick period becomes 1, so the script advances every 2nd game tick.
4. **Not in reach:** detour sideways and try again (movement.md).

**Reach gap** **[inferred]**. A 0x40 monster must be within 0x81 of the member's centre, which is touching. Members step in 0x20 and monsters in 0x10, so after a bump the gap could be a little more, and the member would sidestep instead of swinging. 0x80 monsters can be reached from up to 0xC1.
- **Not reproduced on the Amiga (C2).** With to-hit at 99 %, bare-handed attacks on still, wandering, already-fighting and corridor monsters, both 0x40 and 0x80, landed 182 of 183 blows, and no member moved after its first blow. A diagonal approach straightens onto a cardinal line before the bump, so the probe finds the creature (tools/retail_cases/C2.py, C2_small.py).
- Air swings and sidesteps were seen in play on DOS. On the Amiga they don't occur with weapons either. Four members with swords pushing in on one monster (0x80 or 0x40) ended up stacked and gave only the 0.8 % misses (7 of 380 blows without damage), and no member moved between blows (R1_combat_4). A monster that can't target the member (every blow cut) took 59 hits of 59 blows (R1_combat_6). Confirmed in the emulator (tools/retail_cases/R1_combat_4.py, R1_combat_6.py).
- **Does the hit monster drift away?** That depends on its aggression and AI period together:
  - every alert (the blow at `$107C2`, the re-arrival bump at `$10CBC`) sets state 5. On the next AI tick `monster_chase_drop` (`$15040`) finds the target invalid, sets `+0x28` = (aggression >> 1) + 1 and state 3;
  - each look tick, `monster_decide` (`$151F8`) counts `+0x28` down. Only at 0 does the d16 roll pick a new state (8/16 walk), and the step comes on the AI tick after that: about (aggression >> 1) + 3 AI ticks after the alert;
  - alerts are at most 11 game ticks apart (the wind-up). So the monster steps only if those AI ticks fit in 11 game ticks: roughly aggression ≤ 5 at period 1, ≤ 1 at period 2, any aggression at period 0.

  | Period | Aggression | Result (900 ticks, 52 blows) |
  |---|---|---|
  | 2 | 9 | pinned: states 3/5 only, no d16 decision |
  | 1 | 9 | pinned: decisions came, but no step before the next alert |
  | 2 | 0 | walked S then E; melee from t646 |
  | 1 | 0 | drifted 1.5 cells S; melee from t532 |
  | 0 | 9 | drifted to (0xFC0, 0x11E0); melee from t490 |

  - When the monster drifts, the member follows it. Once the member's centre is inside the territory, the monster can target it and goes to melee (state 7); the cut stops and swings run at 16.
  - R1_combat_6 stayed pinned only because the harness's `monster()` helper gives aggression 9 at period 1.
  - In the retail data every boxed period-2 monster has aggression 0 or 1 (monster5 ×6, monster7 ×5), so those drift. The commonest boxed setup, period 0 with aggression 9, drifts too.
  - Confirmed in the emulator (R2_combat_3, tools/retail_cases/R2_combat_3.py).
  - **The member is not drawn deep.** The drift lasts only while the member is outside the box. Once its centre crosses the edge, the next alert (a blow or the re-arrival bump) finds a valid target and the monster goes to melee. In retail fights on level 2, attacked across an open box edge from outside, every fight settled with the member's centre 63 units (about a quarter cell) inside the box, and the monster drifted at most `$80`:

    | Monster | Period / aggression | Cut blows | Melee |
    |---|---|---|---|
    | `$2DA7` (monster7) | 1 / 5 | 10 | about 131 ticks after the first blow |
    | `$2740` | 2 / 1 | 1 | 13 ticks after the first blow |
    | `$2ED1` | 0 / 9 | 0 (it came to the member first) | before the first blow |

    Confirmed in the emulator (R3_combat_1, tools/retail_cases/R3_combat_1.py).
  - **In the data,** 123 of the 154 attackable boxed creature records (rats excluded) fit the drift rule, and 103 of those have at least one wall-less box edge to an in-map cell (doors ignored). The 59 free roamers have whole-level boxes and are never cut. How often a player fights from outside a box depends on play.
- DOS's melee tick (`MAIN.EXE` image `$6460`–`$6505`, image = file − `$200`) does the same work in the same order as `$1077C`, and its reach probe (`$4AEC`–`$4B42`) uses the same slab constants. So the DOS effect doesn't come from the swing or probe code; maybe from the unpaced DOS main loop (party.md). Not reproduced on the Amiga (canon).

**The swing** (`$1077C`):
```
on the blow (event 1):
    combat XP += 20                                    ; every swing, hit or not
    hand item: with p = 1/4 and condition != 1: condition -= 1
    if a creature c is in the reach slab (first found):
        monster_alert(c)                               ; before the roll: misses alert too
        if party_to_hit hits with damage d:
            combat XP += 2·d; c.HP = max(0, c.HP − d); sfx $11 (hit); done
    sfx $10 (miss, or nothing in reach)
on the end (event 0):
    if the target exists and its HP != 0: arrive again and swing again
    else: stop
```
- **Cadence:**
  - weapon swing: the blow lands 11 game ticks after the swing starts, and a new swing starts every **16** ticks (about 1.3 s at ~12.2 ticks/s);
  - punch: the blow lands after 3 ticks, and a new punch starts every **14** (about 1.15 s).

  Confirmed in the emulator against a monster in melee (T7, tools/retail_cases/T1_T8.py).

  The end handler clears both `+0x10` and `+0x11` (`clr.w $10`), so the member ticks again at once.
- **A target-less attack** (on a floor point) never swings, unless a creature blocks the walk: the bump retarget above then makes that creature the target (R4_interaction_1).
- **A blow on a monster that isn't in melee (state 7) is cut short.** The alert at `$107C2` writes `$0100` to the *member's* script (monsters.md) after the reach probe. The blow itself counts (XP, roll, damage), but the follow-through doesn't play. The member turns, re-arrives and swings again. The cut applies to weapons as well as fists. Confirmed in the emulator (R1_movement_7, tools/retail_cases/R1_movement_7.py).
  - **Leftover state:** a cut swing never reaches the script's last facing op, so the member is left facing 7 (weapon) or 0 (fist: the punch's `[face7][face0]` come before the blow). The end handler's `clr.w $10` (`$1081C`) doesn't run either, so the tick period stays 1.
  - **Turning:** each member tick (every 2 game ticks) the walk tick computes dir = ((atan256((ctrl target & `$FFE0`) − position) + `$40`) & `$E0`) >> 5 (`$10340`–`$1036C`). If the facing differs, it turns one step and does nothing else that tick: +1 when bit 2 of (facing − dir) is set, −1 otherwise (`$1036E`–`$10394`). Once the facing matches it steps, is blocked by the monster, faces it, arrives and swings again.
  - **Sectors** aren't centred on the directions: each runs 45° clockwise from its direction. Dead east counts as E, slightly north of east as NE; dead south as S, slightly east of south as SE; and so on.
  - **Interval** (game ticks between blows), by the direction from the member to its walk target:

  | Direction | NW | N | NE | E | SE | S | SW | W |
  |---|---|---|---|---|---|---|---|---|
  | Weapon (13 + 2·turns from 7) | 13 | 15 | 17 | 19 | 21 | 19 | 17 | 15 |
  | Fists (5 + 2·turns from 0) | 7 | 5 | 7 | 9 | 11 | 13 | 11 | 9 |

  - C1 (member due north of the monster, target dead S) turns 7-6-5-4, so 19. In R1_combat_6 the target was just north of east (NE), so 17; with the monster at exactly the member's y the same setup gives 19 (R2_combat_3). The earlier fist 7 and 9 were the NE/NW and E/W cases.
  - Confirmed in the emulator for all eight directions with a sword and with fists, including the facings between blows (R2_combat_2, tools/retail_cases/R2_combat_2.py).
  - **Held button:** each repeated command 6 between cut blows runs `cmd_attack_melee`, which clears the leftover tick period 1 (`move.w #0,$10`, `$13736`). So with the button held, fist blows against a cut-short target come every 5–6 ticks instead of 7–9. Full melee is unchanged (14). Confirmed in the emulator (R3_party_1, R3_party_1c, tools/retail_cases/R3_party_1.py, R3_party_1c.py).
    - In full melee held and clicked punches are both 14 ticks apart. Moving the held pointer onto another creature re-aims ctrl `+4` between swings, but the blows keep going to the creature in the reach slab (as in C3). Confirmed in the emulator (R4_interaction_1).

  Normally the first swing isn't affected. The approach bump alerts the monster first, and it reaches state 7 on its next AI tick, before the blow lands. This also holds when the monster walks into the standing member, or meets it while the order is under way, even at AI period 2: its blocked step gives state 5 and its next AI tick gives melee, well before the 11-tick wind-up ends. Every swing then plays in full at 16 ticks (confirmed in the emulator, R1_combat_5, tools/retail_cases/R1_combat_5.py).

  The cut hits every blow against a monster that can't take the member as a target (the member outside its territory), and the first blows against a monster with a slow AI tick. Confirmed in the emulator (C1, T7, M8; tools/retail_cases/C1.py).
- **Killing:** the swing only lowers HP. The monster notices HP 0 on its own next tick and starts its death (monsters.md).

**To-hit and damage** (`party_to_hit` `$1175A`):
```
p = 50 + 2·member.+0x24 − (creature.+0x22 − 25)
if a weapon is in hand: p += condition_bonus(weapon.+0x1E)
p = clamp(p, 1, 99)
r = d100_table[rng & $FF]                            ; $1165A, steps the RNG
miss unless r == 99 or (r != 1 and r <= p)
d = weapon in hand ? rand_range(cond_scale(min, max)) : rand_range(1, 6)
d += strength_bonus(ctrl.+3C); if d < 0: d = 1      ; d == 0 stays 0
if creature.+0x22 >= 31: d −= d / k (band below); if d <= 0: d = 1
```

| Weapon condition | < 11 | 11–25 | 26–75 | 76–90 | 91–98 | ≥ 99 |
|---|---|---|---|---|---|---|
| to-hit bonus | −10 | 0 | +10 | +15 | +20 | +25 |

| Strength | < 11 | 11–30 | 31–50 | 51–75 | 76–90 | ≥ 91 |
|---|---|---|---|---|---|---|
| damage bonus | −10 | 0 | +10 | +20 | +30 | +40 |

| Defender armour/defence | < 31 | 31–50 | 51–75 | 76–98 | ≥ 99 |
|---|---|---|---|---|---|
| damage cut | none | −⌊d/20⌋ | −⌊d/10⌋ | −⌊d/6⌋ | −⌊d/5⌋ |

- **Condition scaling** (`$1193A`): `f = condition·256 / max`. Then `lo = max(1, min·f >> 8)` and `hi = max(1, max·f >> 8)`, with hi raised to at least lo. At full condition the module values apply. The shift truncates, so one point of wear already lowers hi: a 99-condition weapon at 98 has `f = 253`, a torch's 8 becomes 7 and a sword's 20 becomes 19.
- **`rand_range(lo, hi)`** (`$11922`) is `lo + (RNG high word mod (hi − lo + 1))`. It **doesn't step** the generator, so the damage comes from the same RNG state as the hit roll.
- **The d100 table:** 256 entries in 1..99, with six 99s and two 1s. Real hit rates for p = 1, 10, 25, 50, 75, 90, 99: 2.3, 10.9, 25.4, 54.3, 79.3, 91.4, 99.2 %.
- **DOS bug: melee against armour always does 1.** In `MAIN.EXE` the band cut ends with `sub dl,al; sbb dh,0; jg ok; mov dx,1` (`0x4F3E`, fists `0x4FCF`). `jg` tests the flags of the high-byte subtraction, which is zero for any damage under 256, so every party melee hit against a defender with defence ≥ 31 deals exactly 1. Defence 0–30 skips the cut and is unaffected.
  - **Not affected:** arrows (own table), spells and area damage, and monster blows against the party (their cut at `0x4E73` has no such test).
  - **Found** after the user saw a steady 1 against armoured monsters with any weapon, strength or level (retail-checks C13).
  - The Amiga does the cut correctly.
- **Monster melee uses the same rules:** `to_hit` `$115BE`, the d100 table, `$151B8` read as an inclusive min..max, and the same band cut against the member's armour (monsters.md).
- **What doesn't exist:** critical hits, backstab or facing bonuses, height effects, extra XP for kills.
- **Zero-damage hits.** A hit can do 0 when strength < 11, the damage roll is exactly 10, and the target's defence is < 31. 91 hittable monster records have defence 0.
- **New characters** have strength 5–20, so their bonus is −10 or 0.

## Ranged attacks

**Bow** (`party_bow_tick` `$105AA`). It keeps shooting while the target lives.
- **Charges:** each shot costs 1–3 charges (`k ∈ {2,2,3,4}` by a random draw, clamped to the charges; cost k − 1). The bow refuses to fire at 1 charge.
- **Damage:** the arrow's damage is `$1076C[min(15, (combat level + magic level)/2 + k − 2)]` from `4 8 12 16 16 20 20 20 24 24 24 24 28 28 28 28`.
- **Cadence:** the first arrow comes 6 game ticks after the command is picked up (7 after it is given, since it is read on the next tick), then one every **25**. A shot at a floor point fires once.
  - Holding the button doesn't change the volley. Commands are dropped while the script is `$11`, so shots stay 25 ticks apart and cost 1–3 charges each: 432 queued commands in 12 s gave 8 shots per 200 ticks, the same as one click. Confirmed in the emulator (R4_party_2, tools/retail_cases/R4_party_2.py).
- **Confirmed in the emulator (C10):** a 15-charge bow paid 3,1,1,3,2,3,1 (the last clamped) and then stayed at 1 for good. With combat 1 and magic 2 the arrows did 8/12/16 for costs 1/2/3 against defence 0. Bow mode stayed set (tools/retail_cases/C10.py).
- **XP:** +20 per shot. There's no sound for a shot.
- **Bow mode sticks.** `+0x07` bit 0 isn't cleared at the end of a volley. It is cleared by the panel buttons, opening the inventory, transit, a target-less cancel, and death. Changing the hand item probably always passes through one of those **[inferred]**.

**The arrow** (`tmissile`): box 0x30, 0x40 units per tick, no range limit.
- **On hitting a creature or a party member with HP ≠ 0:** damage `+0x1E − armour_table[armour / 10]`, applied only if > 0. The table `tmissile+$126` is `0 0 1 1 2 3 4 5 5 6 7` (indices 0–10); index 11 reads a 0 past its end, then pixel data. No retail defence reaches index 10: party armour is at most 50, monster defence at most 99 (all records). We clamp to index 10 (deviations.md D-T3).
- **No roll, no XP, no alert.**
- **Friendly fire:** party members in the line of fire are hit. The shooter is spared only at the start (movement.md).
  - Shadoworlds example: in the 2×2 block, a gun on an east-column member firing west hits the west-column member in its row (`tmiss1`, 6 HP per shot, about every 6 ticks in burst). A default member dies in 3 shots (Shadoworlds R4-2, R4-6).

**Throwing** (movement.md): any thrown item does 1–4 damage (1 if it weighs < 4), whatever it is. No roll, no strength, no XP, no alert. A thrown item that hits a member adds to its ctrl `+0x44`; a ration added 1 in the emulator (R1_movement_2, tools/retail_cases/R1_movement_2.py).

**Rats are immune to the party.** `trat` is neither solid nor a creature. The melee probe, arrows and thrown items need a solid target, and area effects need a creature.
- **Confirmed in the emulator (C4)** for melee and the bow, and by the user in play. The attack picker (`ui_pick_target_object` `$B284`) never offers a rat. A forced attack command walks the member onto the rat, where it stays in its walk script without swinging. The bow doesn't fire at a rat (tools/retail_cases/C4.py).
- **Rats do bite.** Confirmed in the emulator (R1_combat_1, R1_monsters_1, R1_balance_2, R1_balance_3 in tools/retail_cases/) and by the user in play. A rat is an ordinary melee attacker; not being solid or a creature doesn't affect its own attack.
  - Retail rats have attack 0, defence 0, damage class 0 (0–2), aggression 0 and sight `$10`. Their AI period is 1 (free roamers) or 2 (boxed ones).
  - In melee (state 7, `$150C6`) a rat swings every 15 AI ticks: a cooldown of 10 − aggression, then script 2. That is every 30 game ticks at period 1, 45 at period 2.
  - Against armour 0 the to-hit is 75 (79.3 % real), and a hit does 0, 1 or 2: about 0.8 damage per blow. A shield lowers the to-hit 1:1; the band cut never matters at 2 damage. Confirmed in the emulator: 0.75 → 0.219 HP per bite with armour 0 → 50, over 160 bites each (R2_balance_2).
  - Every 1–2 point hit is soaked by FORCE, so a rat drains FORCE 1:1 first (70 FORCE ≈ 2600 ticks ≈ 3.6 min at period 1) and then takes about 1 HP per 38 ticks. A 10–30 HP member then dies in about 0.5–1.5 min; regeneration (+3 per 700 ticks) can't keep up.
  - Measured at period 1: 24 FORCE and 0 HP in 900 ticks with FORCE 70; 23 HP in 900 ticks with FORCE 0, in 1- and 2-point steps on the blow ticks (30 blows, 17 hurting). Over 2400 ticks: 80 bites exactly 30 ticks apart, costing 62 FORCE and no HP from FORCE 70, or 57 HP from FORCE 0 (R1_balance_2). Other members weren't touched.
  - Measured at period 2 (a boxed rat): bites exactly 45 ticks apart, 13 HP in 900 ticks with FORCE 0 (R1_balance_3); 342 bites, every gap 45 (R2_monsters_2).
  - A free rat in sight bites first about 32·(d − 0.5) + 12 game ticks after it acquires a member d cells away; acquisition comes 3–253 ticks after it appears (median about 20; monsters.md, R2_monsters_1).

## Armour
- **The armour slot** (ctrl slot 16) takes only shields (type 40).
  - **Wearing one** adds `$EEC8[frame]` = 10, 20, 30, 40, 50 to record `+0x22` and stores it in ctrl `+0x4D`.
  - **Taking it off** subtracts it.
  - No other armour exists.
- **Base armour is 0:** the template party starts with 0 (party.md), and death sets it to 0. The sheet shows ARMOUR against ctrl `+0x4D`, coloured equal, lower or higher.
- **Boosts:**
  - the ARMOUR potion: `+0x22 += power/4`, cap 99, for 1200 ticks;
  - the ARMOUR spell (magic.md).

  When the timer runs out, `+0x22` is reset to ctrl `+0x4D`, the shield value alone, discarding any other change.
- **What armour does:** it lowers monster to-hit 1:1 and cuts melee damage by band. Against the arrow it uses its own table. Area spells, the poison cloud, falls and thrown items ignore it.
- **Phantom armour after revival.** Death zeroes `+0x22` but keeps ctrl `+0x4D`, though the shield itself was dropped. If a revived member's potion or spell boost expires before a new shield is worn, `+0x22` becomes the old shield's value. **[inferred]**

## Damage, HP and FORCE

Everything that hurts a member adds to ctrl `+0x44`:

| Source | Amount | Armour applies |
|---|---|---|
| Monster melee | `$151B8` min..max, band cut | yes |
| Rat bite | 0–2, every 30 ticks (45 at AI period 2) | lowers its to-hit |
| Fireball, waterball, lightning, mine | area damage with falloff (magic.md) | no |
| Arrows (friendly fire) | `+0x1E − table[armour/10]` | own table |
| Thrown items | 1–4 | no |
| Pit fall | `rand_range(5, 20)`, no RNG step (members landing on the same tick would take equal damage; in practice the formation makes them land on different ticks) | no |
| Poison cloud | `(rng & 1) + 4 − decay` per cloud tick (magic.md) | no |
| Starvation | +1 (food or water at 0) or +3 (both) per 700 ticks (100 asleep), once strength is down to 1 | no |

**Applying it** (`party_apply_damage` `$1143A`, once per main-loop iteration for each living member):
```
d = ctrl.+44; if d == 0: return
a = min(d/2 + 1, ctrl.+52)            ; FORCE soaks up to half + 1
ctrl.+52 −= a; d −= a
if d <= 0: ctrl.+44 = 0; return       ; fully soaked
ctrl.+44 = d                          ; kept for the portrait number
HP = max(0, HP − d); wake if asleep
```
- **FORCE soaking.** With FORCE left, hits of 1–2 are soaked completely: 3 → 1, 4 → 1, 5 → 2, 10 → 4, 20 → 9, 100 → 49 reaching HP. Confirmed in the emulator with real monster blows and poked damage (C5, tools/retail_cases/C5_C6.py).
- **FORCE at a new game:** 70 (the template party, party.md).
- **Refilling FORCE.** Nothing regenerates it. It is refilled by:
  - the FORCE potion (+power, cap 70);
  - revival;
  - the inventory **FORCE button**, which drains a point of condition, charge or fuel from the hand item into FORCE. The same button spends FORCE to recharge scrolls (interaction.md).
- **When it runs.** `$11426` runs after the game tick and the render, and in the inventory screen after every game tick. Pending damage is cleared by the portrait's damage display. A view scroll stops the game for about 1.9 s; only its first step runs a game tick, with damage skipped, so that tick's hits are applied together with the next tick's (party.md, Time).
  - The inventory screen applies pending damage once, like the main view: `+0x44` is cleared within the same tick. It shows no damage number; HEALTH and FORCE on the sheet catch up within about a second. Confirmed in the emulator (C6).
- **Healing:**
  - the healing potion (+power, capped at max HP);
  - the HEAL spell;
  - the UNDEAD bolt, which heals members by half its power (magic.md);
  - regeneration (below).

**Metabolism** (`$FB62`, each game tick, living members on this level):

| Countdown | Awake | Asleep | Effect |
|---|---|---|---|
| food | 600 | 60 | food −1 |
| water | 500 | 50 | water −1 |
| regeneration | 700 | 100 | if food and water both > 0: strength +3 up to max; once strength is full, HP +3 up to max |

- **Starvation** first takes strength (−1 if one of food or water is empty, −3 if both, down to 1). At strength 1 the same amount goes into damage instead.
- **Sleep.** An inventory button puts the sheet's member to sleep: script `$13`, tick period `$22` (every 35 game ticks), and the faster countdowns above. Damage that gets past FORCE wakes the member, as do the panel buttons.

## Death and resurrection
- **Dying.** A member with HP 0 starts the death script 3, unless it is falling, climbing, sleeping, reviving or casting.
  - During the animation the member is still type 0 and solid, but monsters ignore it: their target needs HP ≠ 0, and their reach probe skips script 3.
  - It still blocks monsters' steps. A monster blocked by it gives up its chase (state 3) instead of targeting it. Confirmed in the emulator (R1_movement_8, tools/retail_cases/R1_movement_8.py).
  - The animation plays at the member's leftover tick rate (slower if it died mid-swing or mid-volley). From HP 0 to the death event it took about 9–10 game ticks in the emulator (S3).
  - **HEAL during the animation** restores HP but doesn't stop the death. The death event still runs (inventory dropped, bones made), and on the next tick the bones revive the member as at an altar, without using a charge (magic.md; S3, tools/retail_cases/S3.py).
- **The death event** (script call 9) runs `party_member_died` `$10024`:
  1. `sub_101BC` clears the panel highlight and resets the leader's cursor mode. The leader number `$358DE` and pointer `$358E0` aren't changed: a dead leader stays leader. Floor clicks move nobody until the player clicks another member's portrait. Confirmed in the emulator (C8, tools/retail_cases/C8_C11.py).
     - The leader number is written only by a portrait click (`$A68A`), leaving the inventory (`$E832`) and the leader leaving the level (`$11DBA`).
     - DOS's code doesn't pass it on either. Its leader variables (`[$4818]` number, `[$481A]` pointer in `MAIN.EXE`) are written only at init, by the portrait click, leaving the inventory and leaving the level. The death path (`$5E88` → `$5FE4`) only resets the cursor, like the Amiga's.
     - Every DOS writer of `[$4818]`/`[$481A]` (image offsets): init `$8D10`/`$8D16`, new-game party setup `$292B`–`$2935`, level leave `$90FB`/`$9105` (from the copy of the leader table at `$912A`), inventory exit `$B08E`/`$B098`, portrait click `$EDA8`/`$EDB2` (tests the dead mask `[$4817]`), and a pointer refresh `$EEAB`. None is on the death path.
     - Confirmed in DOSBox: after the DOS leader's death `[$4818]`/`[$481A]` stayed unchanged for 25 s (bones after 0.44 s, dead mask 1), so DOS keeps the dead leader like the Amiga (R2_party_5). What was seen in play (control passing on as the body dropped) is still unexplained.
  2. **Bones** (type 12, `tbones`, weight 90) appear at the member's position.
     - They store the FORCE pool + 1 in `+0x1E`/`+0x1F` and point back to the member: a long at `+0x22` holds the member's offset in the object table, so the word at `+0x24` is `$0030` for member 1 (`$110F2`; seen in the emulator, C12). `+0x29` holds the member number.
     - The member becomes type `$FFFF`, so no scan, tick or effect sees it any more. It is no longer solid.
     - Its bit is set in the dead mask `$358DD`.
  3. **The inventory** (all 17 slots) is laid out in the member's cell: x low bytes 0x60…0xC0, y low bytes 0x40…0xA0, row by row.
  4. **Reset** (`$13E3C`): light and boost timers cleared, armour 0, strength = max. ctrl `+0x4D` is left as it was.
- **While dead,** the bones' tick (`tbones+$4C`) copies their position into the member record and clears its pending damage (ctrl `+0x44`/`+0x46`) every tick. The tick runs only when the bones' `+0x07` bit 1 is set; `party_make_bones` sets it when the bones are made (`$110C4`), so the copy runs from the start. Carried bones drag the member along. Bones weigh ×4 on floor switches and in encumbrance.
- **Bones on another level.** Carry sync (`$10AA0`–`$10AB2`) moves carried bones with their carrier. On a level switch, `party_carry_level` (`$11C9C`–`$11CBE`) gives the dead member the carrier's `+0x1B`, its away bit and its ctrl `+0x5C`, so the member stays with the party. Revival at an altar on another level works. Confirmed in the emulator (R1_party_4, tools/retail_cases/R1_party_4.py).
  - **DOS: bones carried directly in a slot break the level switch.** The level-leave slot loop (`MAIN.EXE` image `$9191`) does `mov cx,0x26; shl al,cl` where the container loop (`$91E4`) does `mov cx,[di+0x26]`. So the dead member never gets its away bit from a carrier's slot. Bones inside a bag are unaffected.
    - **186+ (and DOSBox):** the count is masked to 6, so the carrier's arrival sets bit 6 (`[$4800] |= $40`) instead of the dead member's bit. The dead member's ctrl `+0x5C` takes the carrier's level and its position follows the bones. Confirmed in DOSBox (R4_combat_1, tools/retail_cases/R4_combat_1.py): with member 3 dead, carrier 1 gives `0x42` and carrier 2 gives `0x44`. The present-member path (`$9110`–`$9129`) clears only the member's own bit, and the mask is zeroed only by the level-entry recompute (`$913A`, called from the level loader at image `$04DF`; it sets bit 6 again for a carrier still away with the bones). So the all-away test (`[$4800] == $0F`, `$90C4`/`$915B`) can't pass, and the level changes only through a negative table byte (below).
    - If the leader arrives after the carrier, the leader-by-away-mask lookup (`cs:[$912A + mask]`, `$90F2`) reads past the 16-entry table into code bytes `$916A`–`$9179` (`00 8b 55 5c 8d 7d 08 8b 35 83 c7 02 0b f6 78 33`). A negative byte (mask `$41`, `$44`, `$47`, `$49`, `$4A`, `$4D`) jumps to `$90CB` and switches the level: e.g. member 3 dead and members 0–2 arrived gives mask `$47`, byte `$8B`. This includes the common case of the leader carrying the bones and arriving first (mask `$41`, byte `$8B`): the level switches at once and leaves the other living members on the old level. Seen in DOSBox with member 3 dead and leader 0 carrying: away mask `0x41`, switch to level 1, then `[$4800]` = `0x06` with members 1 and 2 still on level 0 (R4_combat_1). A positive byte writes a garbage leader number (8, 11, `$35`, `$55`, `$5C`, `$78`, `$7D`) to `[$4818]` and a pointer from `[$4480 + 2n]` to `[$481A]` (`$90FB`–`$9105`); mask `$4B` gives leader 2, the dead member when member 2 is dead.
    - **The garbage leader breaks the game at once.** Within about 0.15 s of the write the current level `[$4814]` becomes garbage, the game tries to load that level and stops at a "please insert game disk" retry/cancel prompt; cancel offers "return to dos?". Speckled corruption shows in the view. It never gets as far as a portrait click. Confirmed in DOSBox (R4_combat_2, tools/retail_cases/R4_combat_2.py), both runs with member 3 dead:

      | Leader, carrier, arrivals | `[$4800]` | `[$4818]` | `[$481A]` | `[$4814]` |
      |---|---|---|---|---|
      | 0, 1, then 1, 0 | `0x42` → `0x43` | `$5C` | 0 (from `[$4538]`) | `$2E00` |
      | 1, 2, then 2, 1 | `0x44` → `0x46` | 8 | `$DA68` (from `[$4490]`) | `$0900` |

      - The writer of `[$4814]` isn't identified. The only absolute writer, image `$07C6`, copies `[$4802]`, which stayed 0. The view centre `[$44C2]`/`[$44C4]` changed in the same tick, so the write probably goes through the garbage leader pointer.
    - Before the carrier arrives the leader hand-off works normally, so it can pass to the dead member (as in P7, party.md) and then nothing switches.
    - **8086:** nothing is set, so the result is always the P7 one (party.md): the leader passes to the dead member, no switch, a portrait click is needed.
    - When the switch does happen, the dead member's ctrl `+0x5C` was still set to the carrier's level (`$919C`–`$919F`), so the recompute on entry clears its bit.
    - Confirmed in DOSBox for three cases (R4_combat_1/2, helper tools/retail_cases/_r4_combat.py; control run with nobody dead switched normally at away mask `0xF`). The full table of dead member × leader × carrier × arrival order is the model in tools/retail_cases/_r3_combat.py. The Amiga (`$11CB0` `bset d0,party_away_mask` with the member number) always switches.
- **Killed while away.** A member away on another level and killed by a blast there dies only after the level switch (R1_magic_3b, tools/retail_cases/R1_magic_3b.py). It can't be prevented: no heal reaches it, its inventory can't be opened, and walking the rest of the party to its level kills it just like a portrait click (R2_magic_2).
- **Resurrection** (altar, see objects.md). Using bones on an altar costs one altar charge.
  - **The altar:** sets the member's HP to 1, empties the slot that held the bones, and nudges the bones' sub-cell position.
  - **On the bones' next tick** (`tbones+$4C` copies the bones' position into the member before anything else): at `tbones+$8E`, if the member's HP isn't 0, it sets type 0, facing 0, frame `$20`, script 5, `+0x14 &= $77` and FORCE = bones `+0x1E` − 1, and removes the bones. So the member is type 0 again at the bones' position. The bones still sit at their carrier's position (only their sub-cell byte is nudged), so the member reappears **in the cell of whoever carried the bones**, just in front of the altar. It plays the revival script 5 (8 ticks), and FORCE comes back as it was at death. The bones vanish.
  - **Confirmed in the emulator (C12):** the carrier stood at (14.5, 10.75) before an altar at (14.5, 10.0). The altar set the member there with HP 1 and nudged the bones' sub-cell y from `$C0` to `$40`; on the next tick the member stood at (14.5, 10.25), the carrier's cell. FORCE came back at 70, the altar's charge went 1 → 0 and the hand slot was emptied (tools/retail_cases/C12.py).
  - **Altar charges:** each altar has one use (interaction.md).
  - **What comes back:** HP 1, strength at max, the old FORCE. Food, water and XP are as before. Armour is 0 until a shield is worn.
- **Game over** (`$17DFA`). When all four are dead (`$358DD == $0F`), 40 main-loop iterations (39 game ticks) later the game shows "YOU HAVE FAILED IN YOUR QUEST", a blank line and "CLICK MOUSE BUTTON" in one message box over the view (`game_over_text` `$17EAC`, ui.md, Messages), with four skull portraits, and the game stops ticking (ui mode 8). A click leads to a "click to load saved game" dialog on a black screen. There is no new-game restart, and winning is opening the code-14 lock (party.md). Confirmed in the emulator (C11).

## Experience and levels
- **Combat XP** (ctrl `+0x36`): +20 per swing or bow shot, +2 × damage per melee hit.
- **Magic XP** (ctrl `+0x38`): +(scroll power + 20) per cast (magic.md).
- **What gives nothing:** kills, arrow hits, throws, taking damage.
- **Level-up** (`party_level_up` `$16464`, every game tick, each member, at most one level of each kind per tick). XP must exceed the threshold strictly. The threshold is subtracted from the XP. Sound `$1C`, and the sheet labels flash for 600 ticks.

| Level (current) | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9+ |
|---|---|---|---|---|---|---|---|---|---|
| combat XP to next | 300 | 800 | 800 | 800 | 1000 | 1200 | 1600 | 1800 | 2000 |
| magic XP to next | 400 | 800 | 800 | 800 | 1000 | 1200 | 1600 | 1800 | 2000 |

- **Gains per combat level:** max strength +4..8 (cap 99) and max HP +5..12 (cap 999).
- **Gains per magic level:** max HP +3..10.
- **Max values only.** Current strength and HP aren't raised; they regenerate.
- **One level-up rolls once.** Both `rand_range` calls of one level-up read the same unstepped RNG word.
- **Level caps:** 99.
- **Combat level 0** (not reachable through creation) would level up at once (its threshold word is `$FFFF`).

**Character creation** (`$38C2A`, inside the block the entry code relocates). Four sliders map onto:

| Stat | Range |
|---|---|
| combat level | 1–3 |
| magic level | 1–3 |
| strength (= max) | 5–20 |
| HP (= max) | 10–30 |

## Sounds

| Event | Effect (pitch slot) |
|---|---|
| Melee hit / miss | `$11` / `$10` |
| Footstep (leader, when enabled; walk script event 3) | `$11` (6) |
| Throw / thrown item lands | `$04` / `$11` (6) |
| Level-up | `$1C` |
| Monster blow | module `+0x38`, played when the reach probe succeeds, before the roll |
| Drink / eat | `$0B` / `$12` (2) |
| Bow shot, arrow hit, party hurt, party death | none |

- **Footsteps** play while walking, one per walk event 3: measured 13–16 video frames apart on retail level 1 and 8–9 on light levels (R1-sound 2r/2; sound.md).
- **DOS effects:** footstep FX 23 CLICK, melee hit 18 HIT, miss 17 SWIPE.

## Party animation scripts (`tplayer`, module `$18906`)

| Script | Use | Body (north entry; frames decimal) |
|---|---|---|
| 0 | idle | `0` loop |
| 1 | walk | `1 2 1 [ev3] 3 4 3 [ev3]` (event 3 = footstep) |
| 2 | melee swing | four entries, each `[face7] a a a+1 a+2 a+3 [ev1] a+3 a+2 [face d] [ev0] 0`: north a = 12 (d = 0), east 16 (2), south 20 (4), west 24 (6) |
| 3 | death | `[face5] 0 0 [face0] 28 28 29 30 31 32 [ev2] 32` |
| 5 | revival | `32 32 31 30 29 28 28 [face5] [ev1] 0 0 0` |
| 7 | item at a north wall | `[face0] 0 0 [face7] 8 8 9 9 [ev1] 9 8 8 [ev0] [face0] 0` |
| 8 | item at the other wall | `[face2] 0 0 [face7] 10 10 11 11 [ev1] 11 10 10 [ev0] [face2] 0` |
| 9, 10 | take / put on the floor (same bytes) | `[face4] 1 1 [face7] 5 5 5 5 6 6 7 [ev1] 7 6 6 5 5 [face4] [ev0] 0` |
| `$0B` | stairs | — |
| `$0C`–`$0F` | casting (magic.md) | — |
| `$10` | pit fall | `[face0] 71 72 72 72 72 [ev0] 71` |
| `$11` | bow shot | four entries, each `[face0] a a+1 [ev1] a+1 a+2 a+2 a+2 a+2 [face 2q+1] 0 [face 2q] [ev0] 0`: north a = 73 (q = 0), east 76 (1), south 79 (2), west 82 (3) |
| `$12` | punch | four entries, each `[face7] jmp` to `[face0] a [ev1] a+1 a+1 a a+2 a+2 [face d] [ev0] 0`: north a = 86 (d = 0), east 90 (2), south 94 (4), west 98 (6) |
| `$13` | sleep / wake | `[face0] 101 102 [jmp −4]` (asleep: frames 101–102, collapsed on the floor, looping at the sleeping member's tick period `$22`), then the wake: `103 103 104 104 [ev0] [face5] 0`. Entering the wake at byte 6 is read from the script's shape **[inferred]** (`leader_wake` `$100DC` sets it) |

Scripts with four directional entries start with four `83 f 84 d` jumps, and the tick picks one with `+0x1D` = 0/4/8/12.
- **The punch is entered like the swing** **[static]**: the arrival (`$10560`–`$10572`) sets `+0x1D` = (facing & 6)·2 before choosing script 2 or, with an empty hand, `$12` (`$1057C`–`$10582`), and the punch has an entry per quarter as the swing has (above), its poses at facing 0 (frames 86–100, four a quarter, three used). An earlier reading of this page listed only the north entry's body and took the punch for single-entry, so the entry looked like a retail bug (D-F6, struck 2026-12-15: the user saw the four punches in DOSBox).

**The bow's run** (`cmd_attack_bow` `$13760`, `party_bow_tick` `$105AA`, `party_bow_reaim` `$1074A`): the command and the re-aim set only the entry, `+0x1D` = dir4 toward the target · 2 (`dir4_toward` `$13B2C`, cardinal: a target to the north-east or dead south-west gets the east or west entry), and the tick period 2 with the countdown 0 (`+0x10` = `$200`). Neither writes the member's facing: only the script's `83` ops do. So every bow pose (73–84, past the direction banks) is drawn at facing 0, the quarter being in the frame numbers, and the run ends turned to the quarter. The run steps every 3rd game tick from the tick the command is picked up: frame a (1 step), a+1 (2; the arrow at the 3rd step, 6 ticks in), a+2 (4), the stand at facing 2q+1 (1), the stand at 2q with event 0 (1), 24 ticks; event 0's re-aim leaves the countdown at 0, so the next run's first step comes on the next tick, 25 after the last. Confirmed in the emulator, tick by tick, for targets due east, north-east and south-west (`tools/retail_cases/BOW.py`): e.g. east, ticks after the command: 1–3 frame 76, 4–9 frame 77 (arrow at 7), 10–21 frame 78, all at facing 0; 22–24 frame 0 at facing 3; 25 frame 0 at facing 2; 26 frame 76 again.

The death (3) and revival (5) scripts show facing 0 for their frames `$1C`–`$20`, like the cast scripts: death writes it before frame 28, and the revival gets it from `tbones+$8E`.

**How a frame is found** (`project_screen`/`draw_object`, `$D74E`–`$D7A4`): `a1` = module + pixel start (`+0x0A`, `$D75C`); unless the record's frame (`+0x0A`) is negative (`$D766`), `a1` += the bank word at `+0x0E` + 2·facing (`+0x08`, `$D762`–`$D76E`); with module `+0x36` bit 6 the frame index is moved into the facing pair's table (`$D776`–`$D786`, monsters); then the frame table entry at `+0x44` + 8·frame gives the offset added to `a1` (`$D78A`–`$D796`), the x and y offsets (`$D798`, `$D79C`) and the height (`$D7A0`). The bank is added to every frame, so a frame's picture depends on the facing it is drawn at.
- **`tplayer`'s layout:** eight `$500`-byte banks at `$0`–`$2300`, each holding frames 0–4 (stand, walk) for one direction at offsets `$0`–`$400`. Frames 5–27 have offsets `$500`–`$1B40`: drawn at facing 7 they land at `$2800`–`$3F3F`, just past bank 7, where the action poses are (5–7 floor take, 8–9 north wall, 10–11 other wall, 12–27 the swing's four directions). Frames from 28 on start at `$3F40`, right after them, and are drawn at facing 0 (death, cast, fall, bow, punch, sleep). So the swing and item poses are right only at facing 7, the others only at facing 0; at any other facing the same frame number reads another bank's walk frames or the middle of a pose (wrapped rows). The scripts always set the right facing. The Amiga program's copy (`$18906`) and DOS `TPLAYER.OVR` have the same banks and frame table.
- **Confirmed in the emulator** (`tools/retail_cases/SWING.py`, member tick held by poke, screen buffers dumped): swings at a monster due north, east, south and west showed facing 7 with frames 13, 17, 21, 25 (entries `+0x1D` 19, 35, 51, 67 after the step); a floor take showed facing 7 frame 6 (script 9) and a north-wall take facing 7 frame 9 (script 7). On screen each frame is the bytes at pixel start + `$2300` + its offset, pixel for pixel (colour 15 shows as 11, a draw-mode detail), while bank 0 + offset matches only 30–55% of its pixels.
- **The frame table carries each frame's own height** (entry `+6`) and the action poses are packed tightly (frame 14 is 38 rows, so frame 15 starts `$130` after it, not `$100`). Read from bank 0, as the bake did before format 32, the poses landed on the `$100`-byte grid of the walk frames, increasingly out of step from frame to frame: a pose cut through the middle, its head wrapped to the bottom.
- **The swing's direction is in the frame numbers,** not the facing: the entry (`+0x1D` = (facing & 6)·2, `$10560`) picks frames 12–15, 16–19, 20–23 or 24–27, all drawn in bank 7's space. The floor take/put has one pose whatever the direction; the wall scripts have one per wall side.
- Monsters use the same scheme: `monster5`, `trat`, `tmummy`, `tfireman`, `tvalk`, `tanubis`, `tlyncher`, `monster4`, `monster6` show their death frames at facing 7 (`83 7`), `monster1` and `monster7` at facing 0; a fireball's burst is drawn at facing 0.

## Needs an emulator (and how to see it by playing)

| Question | Breakpoint | In play |
|---|---|---|
| DOS: after the immediate switch (the leader carries the bones and arrives first, mask `$41` → byte `$8B`), the other living members stay on the old level with their away bits set (`0x06` in R4_combat_1). Do they ever rejoin: do they follow on their own, does clicking their portrait switch back as in P7, or are they stranded? | DOSBox, `[$4800]`/`[$4802]` and the members' `+0x1B` over a longer watch, then a portrait click (`click_game` works in DOSBox) | Carry a dead member's bones in the leader's hand slot and take the stairs with the leader first. |
| DOS: which instruction writes the garbage current level `[$4814]` after a garbage leader pointer? The only absolute writer is image `$07C6` (from `[$4802]`), which stayed 0. Candidates derive the level from the leader record (`+0x1B`) or the view centre. Low priority: the result (disk prompt, then "return to dos?") is known. | DOSBox debugger build or a finer RAM watch on `[$4814]` | — |

### Undecidable from retail
The design calls on these are recorded in design.md ("Monsters and retail bugs: where we leave retail"); this list keeps the retail facts.

- On DOS, what did the player see when "control passed on" after the leader died? The code has no automatic leader change (every writer of `[$4818]`/`[$481A]` is listed above, none on the death path), and DOSBox showed the variables unchanged after the death (R2_party_5); the harness's floor click failed, and the play anecdote itself can't be re-checked from retail. The Amiga is canon (C8). Design call: keep the Amiga behaviour (a dead leader stays leader until a portrait is clicked); a remake could optionally pass control to the next living member as a comfort feature, which is a UX choice, not retail behaviour.
