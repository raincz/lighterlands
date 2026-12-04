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
- **The party can't hurt rats at all.**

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
| `+0x46` | damage of the last melee hit (shown on the portrait) |
| `+0x48` / `+0x4A` | previous `+0x44` / `+0x46`, for the display |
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
| `ttorch` (1) | **1–8** | 13 | 116 torches: fuel 36 or 99 |
| fists | 1–6 | — | — |
| `tbow` (29) | arrows 4–28 | 10 | 17: charges 50 ×13, 10, 15, 25, 99 |
| `shield` (40) | armour 10–50 by frame | 20 | 10: frames 0, 1, 1, 2, 2, 3, 3, 4, 4, 4 |

- **Module fields:** module `+0x25` bit 0 marks a melee weapon; `+0x27` bit 6 the bow. `+0x28`/`+0x2A` hold the damage min/max.
- **Condition:** a weapon's record `+0x1E` is its condition (max in `+0x1F`). Every swing wears it by 1 with probability 1/4, never below 1. A torch is a melee weapon, and swinging it wears its fuel.
- **Staffs and sticks** are only weak melee weapons; they have nothing to do with magic.
- **Altar:** it restores condition, bow charges and torch fuel.

## The attack

**The click** (`$AF90`, the only builder of command 6):
- **With a weapon or nothing in hand:** command 6 (attack), with the object under the cursor as the target.
- **Target rules:** the target must be object index 5 or higher. A party member under the cursor turns the click into a plain walk. Clicking empty floor gives a target of −1.
- **With a spell item in hand:** the click casts instead (magic.md).

**Command 6** (`cmd_attack` `$136FA`). Like every command, it is dropped if the member is busy (script ≥ 2, movement.md).
- **Fists or a melee weapon:** walk to the target.
- **Bow:** fire, unless its charge is 1 (empty).
- **Any other hand item:** no attack.

**Approach.** The member follows the target's position every tick. It can't overlap a solid creature, so the walk ends with a bump:
- the creature is alerted (`monster_alert`; this happens on any bump, attack order or not);
- the member faces it, and the walk stops.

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
   - Otherwise it takes the **first** creature in table order (objects 4..N) that is solid, not dying, and overlaps the slab.
3. **In reach:** swing (script 2), or punch (script `$12`) with an empty hand. The member's tick period becomes 1, so the script advances every 2nd game tick.
4. **Not in reach:** detour sideways and try again (movement.md).

**Reach gap** **[inferred]**. A 0x40 monster must be within 0x81 of the member's centre, which is touching. Members step in 0x20 and monsters in 0x10, so after a bump the gap is often a little more, and the member sidesteps instead of swinging. 0x80 monsters can be reached from up to 0xC1. **[needs-emulator]**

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
  - weapon swing: the blow lands 11 game ticks after the swing starts, and a new swing starts every **16** ticks;
  - punch: the blow lands after 3 ticks, and a new punch starts every **14**.

  The end handler clears both `+0x10` and `+0x11` (`clr.w $10`), so the member ticks again at once.
- **A target-less attack** (on a floor point) never swings.
- **The first blow on a monster that isn't fighting yet is cut short.** `monster_alert` writes `$0100` to the *member's* script (monsters.md): the rest of the swing never plays. The member walks and turns at its swing tick rate, bumps and re-probes. Later swings, with the monster in melee, run the normal cycle. **[inferred, needs-emulator]**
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

- **Condition scaling** (`$1193A`): `f = condition·256 / max`. Then `lo = max(1, min·f >> 8)` and `hi = max(1, max·f >> 8)`, with hi raised to at least lo. At full condition the module values apply.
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
- **Cadence:** the first arrow comes 6 game ticks after the command, then one every **25**. A shot at a floor point fires once.
- **XP:** +20 per shot. There's no sound for a shot.
- **Bow mode sticks.** `+0x07` bit 0 isn't cleared at the end of a volley. It is cleared by the panel buttons, opening the inventory, transit, a target-less cancel, and death. Changing the hand item probably always passes through one of those **[inferred]**.

**The arrow** (`tmissile`): box 0x30, 0x40 units per tick, no range limit.
- **On hitting a creature or a party member with HP ≠ 0:** damage `+0x1E − armour_table[armour / 10]`, applied only if > 0. The table `tmissile+$126` is `0 0 1 1 2 3 4 5 5 6 7 0` (index 11 reads 0).
- **No roll, no XP, no alert.**
- **Friendly fire:** party members in the line of fire are hit. The shooter is spared only at the start (movement.md).

**Throwing** (movement.md): any thrown item does 1–4 damage (1 if it weighs < 4), whatever it is. No roll, no strength, no XP, no alert.

**Rats are immune to the party** **[inferred]**. `trat` is neither solid nor a creature. The melee probe, arrows and thrown items need a solid target, and area effects need a creature.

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
| Fireball, waterball, lightning, mine | area damage with falloff (magic.md) | no |
| Arrows (friendly fire) | `+0x1E − table[armour/10]` | own table |
| Thrown items | 1–4 | no |
| Pit fall | `rand_range(5, 20)`, no RNG step (members landing together take equal damage) | no |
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
- **FORCE soaking.** With FORCE left, hits of 1–2 are soaked completely: 3 → 1, 10 → 4, 100 → 49 reaching HP.
- **FORCE at a new game:** 70 (the template party, party.md).
- **Refilling FORCE.** Nothing regenerates it. It is refilled by:
  - the FORCE potion (+power, cap 70);
  - revival;
  - the inventory **FORCE button**, which drains a point of condition, charge or fuel from the hand item into FORCE. The same button spends FORCE to recharge scrolls (interaction.md).
- **When it runs.** `$11426` runs after the game tick and the render, and in the inventory screen after every game tick. Pending damage is cleared by the portrait's damage display, so hits during a scroll animation are summed.
  - Whether the inventory screen can apply the same residual twice: **[needs-emulator]**.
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
  - The animation plays at the member's leftover tick rate (slower if it died mid-swing or mid-volley).
- **The death event** (script call 9) runs `party_member_died` `$10024`:
  1. The leader's cursor mode is reset. The leader pointer `$358E0` isn't changed (who leads next: **[needs-emulator]**).
  2. **Bones** (type 12, `tbones`, weight 90) appear at the member's position.
     - They store the FORCE pool + 1 in `+0x1E`/`+0x1F` and point back to the member (`+0x22`).
     - The member becomes type `$FFFF`, so no scan, tick or effect sees it any more. It is no longer solid.
     - Its bit is set in the dead mask `$358DD`.
  3. **The inventory** (all 17 slots) is laid out in the member's cell: x low bytes 0x60…0xC0, y low bytes 0x40…0xA0, row by row.
  4. **Reset** (`$13E3C`): light and boost timers cleared, armour 0, strength = max. ctrl `+0x4D` is left as it was.
- **While dead,** the bones' tick copies their position into the member record, and carried bones drag it along. Bones weigh ×4 on floor switches and in encumbrance.
- **Resurrection** (altar, see objects.md). Using bones on an altar costs one altar charge.
  - **The altar:** sets the member's HP to 1, empties the slot that held the bones, and nudges the bones' sub-cell position.
  - **On the bones' next tick** (`tbones+$5E` copies the bones' position into the member before anything else): the member is type 0 again at the bones' position. The bones still sit at their carrier's position (only their sub-cell byte is nudged), so the member reappears **in the cell of whoever carried the bones**, just in front of the altar. It plays the revival script 5, and FORCE comes back as it was at death. The bones vanish.
  - **Altar charges:** each altar has one use (interaction.md).
  - **What comes back:** HP 1, strength at max, the old FORCE. Food, water and XP are as before. Armour is 0 until a shield is worn.
- **Game over** (`$17DFA`). When all four are dead (`$358DD == $0F`), 40 main-loop iterations later the game shows "YOU HAVE FAILED IN YOUR QUEST. CLICK MOUSE BUTTON" and loads the saved game. There is no new-game restart, and winning is opening the code-14 lock (party.md).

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

## Party animation scripts (`tplayer`, module `$18906`)

| Script | Use | Body (north entry; frames decimal) |
|---|---|---|
| 0 | idle | `0` loop |
| 1 | walk | `1 2 1 [ev3] 3 4 3 [ev3]` (event 3 = footstep) |
| 2 | melee swing | `[face7] 12 12 13 14 15 [ev1] 15 14 [face0] [ev0] 0` |
| 3 | death | `[face5] 0 0 [face0] 28 28 29 30 31 32 [ev2] 32` |
| 5 | revival | `32 32 31 30 29 28 28 [face5] [ev1] 0 0 0` |
| 7–10 | item handling | — |
| `$0B` | stairs | — |
| `$0C`–`$0F` | casting (magic.md) | — |
| `$10` | pit fall | `[face0] 71 72 72 72 72 [ev0] 71` |
| `$11` | bow shot | `[face0] 73 74 [ev1] 74 75 75 75 75 [face1] 0 [face0] [ev0] 0` |
| `$12` | punch | `[face7] [face0] 86 [ev1] 87 87 86 88 88 [face0] [ev0] 0` |
| `$13` | sleep / wake | — |

Scripts with four directional entries start with four `83 f 84 d` jumps, and the tick picks one with `+0x1D` = 0/4/8/12. Facing 7 is shown only during the weapon swing; the bow and punch show facing 0.

## Needs an emulator (and how to see it by playing)

| Question | Breakpoint | In play |
|---|---|---|
| Swing cadence 16 / punch 14 game ticks | `$10576` | Attack with a sword, then bare-handed: punches repeat slightly faster. |
| First swing cut short by the alert | `$1528E`, a0 = member in script 2 | Attack a monster that hasn't noticed you: does the first swing stop early, the character turn and re-approach? |
| Reach gap after a bump | `$10594` | Attack in a corridor: does the character sidestep instead of swinging while touching the monster? |
| The blow hits the creature in front | `$107C2` vs ctrl `+0x04` | Order an attack on the farther of two close monsters: does the nearer one take the hits? |
| Rats are immune | `$9AC0` | Try to kill a rat with sword, bow, thrown items, fireball: it never dies. |
| FORCE soaking | ctrl `+0x52` (`$35692` for member 0) | Do 1–2 damage hits leave HP untouched while the FORCE bar shrinks? |
| Inventory-screen double damage | `$1147E` twice per hit | Get hit with the inventory open: does HP drop by more than shown? |
| Equal fall damage | `$FF90` per member | Walk the party into a pit: do all lose the same HP? |
| Leader death | `$358E0` after `$10024` | Let the controlled character die: does control pass on? |
| Torch as a weapon | `$107B4` | Attack with a lit torch: damage up to 8, and the fuel drops faster. |
| Bow charges | bow `+0x1E` at `$10630` | The bow's number drops by 1–3 per shot and it stops at 1. |
| Game-over delay | `$17E1E` | After the last death, a short pause before the message. |
