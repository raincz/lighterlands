# Magic (retail, Amiga SKR)

How spells are cast, what every spell and spell-effect object does, and the shared area-effect code. Combat, damage application and experience are in [combat.md](combat.md); collision in [movement.md](movement.md). This page describes the original only.

Addresses refer to the Amiga SKR main program; `tfireb+$E8` means offset `$E8` in `tfireb.obj`. Names come from [symbols/shadowlands-amiga-skr.sym](symbols/shadowlands-amiga-skr.sym). Ticks are game ticks unless stated. "ctrl" is a member's control block (combat.md). p = scroll power (`+0x1E`), L = the caster's magic level (ctrl `+0x3B`).

**Confidence.** Statements without a tag were read from the code and checked by an independent reviewer. **[inferred]** means reasoned but not fully traced. **[needs-emulator]** means runtime only (list at the end). **Confirmed in the emulator** means a run on Amiga SKR in FS-UAE showed it; the ID is the item in retail-checks.md, and the case is in `tools/retail_cases/`. On a stock A500 the game runs about 11.5–12.2 game ticks per second (retail-checks E2), so 12 ticks is about one second.

## Summary
- **Spells are scrolls; there is no mana.** (manual: "parchments" and "spellbooks"; it says a cast drains a parchment only partly, which the code doesn't do: [manual.md](manual.md), Magic.)
  - A scroll (`tscroll`, 16) holds its spell in record `+0x29` (0–14) and its power in `+0x1E` (max `+0x1F`; every placed scroll is 50/50).
  - Casting sets `+0x1E = 1`, meaning "spent". The altar restores it.
- **A spell book** (`tbook`, 15) holds up to 6 scrolls as pages. Casting from it casts the current page, then turns the page. A click on an unusable page only turns the page.
- **Only the leader casts.** The spell item must be in the leader's hand, and the leader clicks in the view.
  - The requirement is magic level ≥ 0 for FIREBALL and LIGHT, ≥ 4 for every other spell (`$13E2C`). The quickstart party has magic levels 2 / 1 / 2 / 2 (MAGICIAN, WARRIOR, ORC, PRIEST), so at the start only FIREBALL and LIGHT can be cast. Confirmed in the emulator (retail-checks S1).
  - No failure roll and no range check. The clicked cell must be visible from the leader, but the spell itself has no line-of-sight test (see The click).
- **Damage formula:** `D = (p + 4)/2 · (L/3 + 1)`. FIREBALL adds 30; MINE triples it.
- **Area spells** hit a 13-cell, wall-occluded diamond with falloff, **party members included**, and without checking which level a target is on.
- **"Undead"** are the modules with `+0x36` bit 5 (`monster7`, `tmummy`, `tlyncher`):
  - the UNDEAD bolt hurts them, and heals every other creature and (by half) party members;
  - they are immune to POISON CLOUD.
- **Elements make no difference** in Shadowlands. The fire/water modifiers exist in code, but no module has the resistance bits.
- **Every cast gives magic XP** = p + 20.

## Casting

**The click** (`$AD80-$AE2A`, `$AEB6`).
- `$B00E` is set when the leader's hand item has module `+0x25` bit 6. Only `tbook` and `tscroll` have it.
- **Clicking an altar** with it uses the item on the altar instead (command 4).
- **Otherwise:**
```
if book:
    s = book.+12 (current page)
    empty, spent, or $13E2C[spell] > L: turn the page; no cast
    source = scroll s
else (scroll): spent or too high a level: nothing; source = the scroll
queue command 8: (member, clicked floor point, source scroll, object under the cursor)
turn the page: +12 <- +18 <- +1C <- +20 <- +22 <- +24 <- old +12
```
- **Too high a level** (`ui_attack_or_cast` `$AF3C-$AF52`: `$13E2C[spell]` against ctrl `+0x3B`, jumping to `$AF80`): no command is built, nothing is spent, no XP. The hand icon is a blank parchment. **Confirmed in the emulator** (retail-checks S1, `tools/retail_cases/S1.py`): a magic-level-2 leader with a FREEZE scroll clicked the floor three times with no effect; at level 4 the same click cast it.
- **Only visible cells.** The click is refused unless the picked cell has the visibility bit (map_slots bit 7, set by `visibility_flood` `$C3A4`; tested at `$AD80-$AD8C`). Nothing is queued or spent.
- **The visible set doesn't depend on light.** It is 113 cells in open ground: x and y within 6 of the leader's cell, rows 1-7-9-11-11-11-13-11-11-11-9-7-1 cells wide. `visibility_flood` runs with a fixed intensity `$50` from the leader's cell. It is the same in a dark dungeon, with LIGHT and with a torch in hand. So unlit cells drawn black can be clicked and struck up to about 6 cells away. **Confirmed in the emulator** (`tools/retail_cases/R1_magic_1.py`): on a level with palette 0 (all light 0), LIGHTENING clicks on dark cells 3, 5 and 6 cells east of the leader cast; 7 cells east was refused, with nothing cast or spent. LIGHT at L 4 (102 cells lit) and a lit torch left the 113-cell grid unchanged.
- **A click on a wall face** picks the floor cell in front of the wall (`ui_wall_click`), not the floor drawn behind it.
- So MINE, LIGHTENING and POISON CLOUD can only be aimed at visible cells, and a spot behind a wall can't be struck in play. The spells themselves have no line-of-sight test: a command 8 injected with a hidden target point struck there in full. **Confirmed in the emulator** (retail-checks S9, `tools/retail_cases/S9.py`): six clicks on non-visible cells cast nothing; clicks behind a box wall and a wall corner struck in front of the wall, and the wall occluded the blast (0 damage to the monster behind); the injected casts did 54 to each hidden monster.
- **The object under the cursor** (`$B284`) is chosen by scanning from the highest object index down; the first match wins. It must be on this level and within `max + min/4 ≤ $80` of the clicked point.
- **Candidates:** party members, creatures, and any item whose module `+0x24` has bit 1 (unless it is carried).

**Command 8** (`cmd_cast` `$137C2`; dropped if the member is busy):
- stores the target point, the scroll and the target object in ctrl;
- velocity = `vec_toward(target − member, $40)`. Clicking the caster's own spot gives (0, `$40`), so the spell flies south.
- starts the cast script `$13E1C[spell]` with tick period 2, so the script advances every 3rd game tick, starting this tick;
- sets the casting bits.

**Release** (`$13F8C`, on script event 1):
1. If the caster's **hand slot is empty** now, nothing is cast: no effect, no cost, no XP. Otherwise the stored scroll is cast whatever the hand holds. Spent state and level aren't re-checked. **Confirmed in the emulator** (retail-checks S4, `tools/retail_cases/S4.py`): with the FIREBALL scroll moved to the backpack 3 or 15 ticks after the command, nothing was cast; with a LIGHT scroll swapped into the hand, the FIREBALL was still cast and its scroll spent, the LIGHT scroll untouched. In play the hand can only be emptied mid-cast in the inventory screen: every panel button cancels the leader's action (party.md).
2. A book in the hand is turned one page, whether or not the spell then works.
3. The spell handler `$13FE8[spell]` runs.

Successful handlers mark the scroll spent (`+0x1E = 1`) and give magic XP p + 20. Handlers that give up (no free object slot; a target spell without a party member as target) cost nothing.

When the object table is full, the allocator shows "No free sprites! [Oh No!]".

**Cast scripts** (`tplayer`). The release comes `3·(step − 1)` game ticks after the tick that takes the command off the queue. The button press (not the release) queues the command, from the frame interrupt (`ui_mouse_handler` `$AAEE`, cast path `$AD80` to `ui_attack_or_cast` `$AF54`), and it is taken on the next game tick. The animation is the only cooldown.
- **Confirmed in the emulator** (`tools/retail_cases/R1_magic_2b.py`, `R1_magic_2c.py`, `R1_magic_2d.py`): counted from the tick in progress at the press, the cast script started 1 tick later, sometimes 2. Which one depends on the press's phase within the tick plus host input latency, not on the screen point (the same point gave 1 and 2 on different tries). The effect came 12 (MINE, LIGHTENING) or 18 (FIREBALL, POISON CLOUD) ticks after the script start, so 13–14 and 19–20 ticks after the press. With the button held, the script started while it was still down.

| Script | Spells | Release (step / game ticks) | End step (ticks after the click) | Facing after |
|---|---|---|---|---|
| `$0C` | LIGHT, ARMOUR, HEAL, STRENGTH, DARKNESS | 9 / 24 (≈ 2.0 s) | 10 (28) | 5 |
| `$0D` | FIREBALL, FREEZE, WATERBALL, both MULTIs, UNLOCK, UNDEAD | 7 / 18 (≈ 1.5 s) | 11 (31) | the cast direction rounded to a cardinal, 0 / 2 / 4 / 6 (`dir4_toward & 6`, `$13834-$1383E`) |
| `$0E` | MINE, LIGHTENING | 5 / 12 (≈ 1.0 s) | 6 (16) | 5 |
| `$0F` | POISON CLOUD | 7 / 18 | 9 | 5 |

- **Confirmed in the emulator** (retail-checks T6, S11; `tools/retail_cases/T1_T8.py`, `S11.py`) for `$0C`, `$0D` and `$0E`. Measured from the command entering the queue: FIREBALL appeared after 19 ticks, HEAL changed HP after 25, MINE and LIGHTENING appeared after 13. `$0F` confirmed (`tools/retail_cases/R1_magic_2b.py`): POISON CLOUD appeared 18 ticks after the command was taken (19–20 after a real click).
- A FIREBALL cast north-west left the caster facing 0; one cast east, 2. Every cast script starts "facing 5, frame 0, facing 0" and writes the final facing on its last step.
- **Facing 0 isn't a pose.** The cast frames (`$36-$46`) are single images placed past the eight `$500`-byte direction banks. The draw (`$D762-$D76E`) adds the bank offset module `+0x0E[facing]` (tplayer: 0, `$500`, … `$2300`), so they draw correctly only at facing 0. Poking facing 2 or 4 while frame `$41` was shown drew a wrong image (`tools/retail_cases/R1_magic_5.py`).
- Script `$0D` picks one of four variants by the cast direction (jump table at `$18DE5`). They differ only in a follow-through frame (`$43` N, `$44` E, `$45` S, `$46` W) and the final facing (0 / 2 / 4 / 6).
- The death script 3 and the revival script 5 use the same facing-0 step.

## The spells

| # | Spell | Handler | Creates | Power `+0x1E` (p = 50, L 0–2 / 3–5 / 6–8 / 9–11) | Where |
|---|---|---|---|---|---|
| 0 | FIREBALL | `$14046` | `tfireb` | D + 30 = 57 / 84 / 111 / 138 | from the caster |
| 1 | LIGHT | `$14108` | — | see below | target member |
| 2 | ARMOUR | `$141AE` | — | see below | target member |
| 3 | MINE | `$14284` | `mine` | 3D = 81 / 162 / 243 / 324 | clicked point, snapped to 1/8 cell, any visible cell |
| 4 | FREEZE | `$14312` | `freeze` | min(255, p·k + 120), k = 1 / 2 / 3 for L < 4 / < 8 / ≥ 8 → 170 / 220 / 255 | from the caster |
| 5 | HEAL | `$141E6` | — | see below | target member |
| 6 | STRENGTH | `$1424C` | — | see below | target member |
| 7 | WATERBALL | `$146A4` | `twaterb` | D = 27 / 54 / 81 / 108 | from the caster |
| 8 | DARKNESS | `$1474A` | — | — | target member |
| 9 | LIGHTENING | `$147A8` | `tlightin` | D | at the clicked point, no flight |
| 10 | POISON CLOUD | `$14840` | `tpcloud` | life 6p = 300; decay `+0x25` = 3 / 2 / 1 for L < 4 / < 8 / ≥ 8 | flies to the clicked point |
| 11 | MULTI FIREBALL | `$1492E` | 3 × `tfireb` | D (no +30) | from the caster |
| 12 | MULTI WATERBALL | `$149E4` | 3 × `twaterb` | D | from the caster |
| 13 | UNLOCK | `$14A98` | `tunlock` | not set | from the caster |
| 14 | UNDEAD | `$14B1A` | `tnonmat` | D | from the caster |

**Launching** (`projectile_launch` `$140B2` and its copies):
- position = the caster;
- height 6 (FREEZE, MINE and LIGHTENING 0; POISON CLOUD 8);
- the trigger flags `+0x14`/`+0x07` cleared;
- the shooter in `+0x20` (no spell module reads it);
- speed about `$40` per object tick along an axis, 48 (`$30`) per axis diagonally.

**MULTI balls.** The first ball is as normal. The two extra ones are copies of it (so they keep its facing), with velocities rotated by ±8.13° and scaled to 0.884× (`$14900`, `7/8·v ± 1/8·perp(v)`). The divisions are arithmetic shifts (`asr`), so they round toward minus infinity. MULTI FIREBALL (`$1492E`) uses the same `$14900` routine as the monster volleys in monsters.md.
- **MULTI FIREBALL:** if the third ball can't be allocated, the second is freed too, and one ball flies.
- **MULTI WATERBALL** doesn't free it. That leaves a half-built type-`$2C` record with stale fields in the table **[inferred: only near the object limit]**.

**Target spells** (LIGHT, ARMOUR, HEAL, STRENGTH, DARKNESS) need a party member (type 0) as the object under the cursor, the caster included. Otherwise nothing happens and nothing is spent.
- They don't test HP. A dying member, still type 0 during its death animation, can be targeted. A dead one is type `$FFFF` and can't.
- **HEAL on a dying member** doesn't stop the death, but brings the member straight back. The death animation (script 3) takes only about 10 ticks from HP 0 to the death event, so the HEAL (released 24–25 ticks after the click) must already be running.
  - A HEAL that lands during the animation restores HP and spends the scroll. The animation still plays out and the death event runs: the member is type `$FFFF` for one tick and drops its whole inventory on the floor. On the next tick it is type 0 again and plays the revival script 5, through the same path as the altar revival (combat.md, Death and resurrection): FORCE as at death, strength at max, XP unchanged, no altar charge used, no bones left, dead mask 0.
  - A HEAL that lands after the death event does nothing and costs nothing.
  - **Confirmed in the emulator** (retail-checks S3, `tools/retail_cases/S3.py`): victims killed 19 and 22 ticks after the HEAL command had HP restored at +25 and revived at +30 and +33.
  - **The revival is the bones' tick** (`tbones+$4C`). Party bones always have `+0x07` bit 1 (`party_make_bones` `$110C4`) and `+0x22` = the member. Every tick the bones copy their position into the member and clear its pending damage (ctrl `+0x44`, `+0x46`). If the member's HP is non-zero (`tbones+$8E`), they make it type 0 with facing 0, frame `$20` and script 5, set FORCE to bones `+0x1E` − 1 (the FORCE at death), and remove themselves (type `$FFFF`). `party_revive_done` `$100B2` clears the dead bit at script 5's event 1. The altar's HP 1 and a HEAL during the death animation both revive through this test.
- **HEAL:** HP += p/2, p, 2p or 3p for L < 3 / < 6 / < 9 / ≥ 9, plus 1–8, capped at max HP.
- **ARMOUR and STRENGTH** (`$14622`). The amount and duration depend on L:

  | L | Amount | Duration (ticks) | p = 50 |
  |---|---|---|---|
  | < 3 | p/10 + 1..8 | 2p | 6–13, 100 |
  | 3–5 | p/8 + 9..16 | 3p | 15–22, 150 |
  | 6–8 | p/6 + 17..24 | 4p | 25–32, 200 |
  | ≥ 9 | p/4 + 17..24 | 5p | 29–36, 250 |

  - ARMOUR adds the amount to record `+0x22`, STRENGTH to ctrl `+0x3C`, each capped at 99, and adds the duration to their timers.
  - Repeated casts stack.
  - At expiry the base value returns (armour = worn shield, strength = max), discarding any other change.
- **LIGHT:** intensity `$1418A[L]` and duration `(p + $1419C[L] + 20)·32` ticks.

  | L | 0 | 1–2 | 3 | 4–5 | 6–9 | 10–13 | 14–17 |
  |---|---|---|---|---|---|---|---|
  | intensity | `$20` | `$30` | `$30` | `$40` | `$60` | `$60` | `$60` |
  | duration (p = 50) | 2240 | 2560 | 2880 | 2880 | 3200 | 3520 | 3840 |

  - **Sequence.** The release comes 24 ticks after the command is taken. The light rises by 8 per tick to the intensity (4 ticks to `$20`, 6 to `$30`). The duration counter (ctrl `+0x6C`) only starts once the rise is over: `party_effects_tick` skips it while ctrl `+$2A` bit 4 is set (`$13F48`). It then holds the intensity for the whole duration and fades by 2 per tick (16 ticks from `$20`, 48 from `$60`), plus one tick to clear the flags.
  - **Real time:** 2240 ticks is about 3.1 minutes at the measured 11.5–12.2 ticks per second (about 2.2 minutes only at the 16.7 cap).
  - Intensity depends only on the caster's level; the scroll's power sets only the duration. Recasting during a running or fading light adds the duration and raises the intensity only if the new one is higher; it never lowers it. A recast during the fade rises back to full intensity and runs a full duration.
  - **Confirmed in the emulator** (retail-checks T1, S12; `tools/retail_cases/T1_T8.py`, `S12.py`): full brightness held for exactly 2240 ticks at level 0, 2560 at level 1 and 3200 at level 6 (intensity 96 constant throughout). A recast at fade intensity 14 rose back to 96 and ran another 3200.
  - **From magic level 18 the tables run into other bytes.** Intensity and duration then come from unrelated data, often a weak light for a very long time, or none. A cheated magic level breaks LIGHT this way. Measured: level 18 gives intensity 0 (no light); level 20 gives intensity `$0A` for 5664 ticks.
  - A report from DOS play of LIGHT dimming gradually, with a recast staying dim, doesn't match this code at levels up to 17. It fits a cheated magic level of 18 or more, or another light source.
- **DARKNESS:** ends the target's spell light and puts out every lit torch in its 16 inventory slots. Torches inside containers stay lit.
  - Only the lit bit (`+0x15` bit 6) is cleared; the torch keeps its light value `+0x23`. Other members' torches, the caster's included, stay lit and keep burning. **Confirmed in the emulator** (retail-checks S7, `tools/retail_cases/S7.py`).

**Party effect timers** (`$13EA6`, every tick for each member):
- The sheet-highlight timers count down.
- **While the member's light is rising or fading,** the routine returns early. The light duration, the armour timer and the strength timer then don't run, so boosts last longer by the rise and fade time. The light duration not running during the rise is confirmed in the emulator (retail-checks T1).

## The area effect

**`area_effect`** (`$143C2`, api `$B2`): centre cell, power d, and a callback set by the caller in `$3314A`.
```
area_occlude(centre)                          ; 13 entries (x, y, falloff f)
for every object (index 0..N):
    skip hidden; skip non-party objects that aren't creatures (module +0x27 bit 5); skip HP == 0
    if its cell is one of the remaining entries: callback(object, f)
```
**There is no level test, no transit test and no height test.** Objects of other levels are in the same table, so a creature or member elsewhere standing on the same cells is hit.
- **Confirmed in the emulator** (`tools/retail_cases/R1_magic_3.py`, `R1_magic_3b.py`): a member left on level 2 by the stairs, standing at the same coordinates as a LIGHTENING strike on level 1 (L 4, D = 54), took the full 54 (FORCE 70 → 42, HP −26). It was applied at once, though the member was away (`party_apply_damage` `$1143A` tests only the dead mask). A creature with `+0x1B` = 1 on an f1 cell lost 41, like the level-1 control.
- **An away member brought to HP 0** this way stays type 0 with HP 0 and doesn't die while away, because it gets no tick. When the game switches to its level (a portrait click), the death script starts 1 tick later and the bones appear at +10.
  - **Nothing can save it.** The inventory button on its portrait refuses a member that is away or at HP 0 (`$A6F6-$A710`), and switching members inside the inventory screen refuses away members (`$EAAE`). So no potion, food or give reaches it. A HEAL click on its coordinates finds no target, because the cursor pick skips other levels (`$B2A4`). Away members don't regenerate, and the altar revives only the dead.
  - **Any switch to its level starts the death,** not only the portrait click. It can only be put off by never entering that level. After it dies it is revived normally (bones, altar; combat.md).
  - **Confirmed in the emulator** (`tools/retail_cases/R2_magic_2.py`): the right-click that opened member 1's inventory did nothing on the away member. A HEAL clicked on its visible coordinates cast nothing and spent nothing (the same click on member 1 healed 54). After 400 ticks it was still at HP 0. When the other three walked down the stairs one by one, the level switched at t1396, the death script started at t1397 and the bones appeared at t1406.
- In play the exposed objects are away members, their carried items (not creatures, so skipped), and creatures sent off by a teleporter (not by a pit) while the current level has an object of their type (see below).
- **Level-sent creatures.** A pit gives a creature HP 0 when it carries it off (`tpit+$178`), and the area effect skips HP 0 (`$143EA`), so a pit-fallen creature is never hit. A teleporter that sends a creature to another level leaves its HP alone (`ttele+$228-$25A`). The creature stays in the table, visible, at the destination coordinates with `+0x1B` ≠ 0, and a blast there on the level it left hits it in full.
  - **Confirmed in the emulator** (`tools/retail_cases/R2_magic_1.py`): a monster7 sent by a copy of teleporter 10698 (`+0x1B` 6, HP 300) lost 54 to a LIGHTENING at L 4 on its destination cell (f0). A monster1 dropped by a copy of pit 10085 (`+0x1B` 2, HP 0) was skipped. The level-1 control at f1 lost 41.
  - **The carried item goes along.** After the move both modules call api `$86` (`carried_item_follow` `$FCB8`; `tpit+$18A`, `ttele+$37A`), which copies the creature's position and `+0x1B` to its carried item. `contents_follow` (`tpit+$1A0`) then moves any contents.
  - **How long it stays in the table.** Until the party has been on the creature's own level and left it again. On every level change `level_pack_objects` (`$100A`) keeps all off-level records (`+0x1B` ≠ 0) in the table (`pack_offlevel_objects` `$1240`). Only records with `+0x1B` = 0 go into the departing level's bank (`pack_level_objects` `$10EA`, `level_store_current` `$138A`, freed by `objtab_free_n` `$144A`).
    - `+0x1B` is re-based on every switch (`objects_level_absolute` `$12D4`, `objects_rebase_level` `$12FA`): a creature on level 7 has 6 while the party is on level 1 and 5 while it is on level 2.
    - Leaving the level it was sent from doesn't remove it.
    - When the party enters the creature's level, it becomes an ordinary object there (`+0x1B` = 0) and ticks. When the party leaves that level, it is stored with that level and leaves the table.
    - **Save and load keep it.** `game_save` sets `level_pack_all_flag` (`$15A48`), so `level_store_all` (`$13B8`) packs every record 4..N, off-level ones included with `+0x1B` made absolute (`$12D4`), into the current level's bank. A load unpacks that bank and rebases `+0x1B` (`$12FA`). The creature comes back off-level, not ticking, at its destination with its saved HP, and it is still exposed while its module is loaded. It then follows the normal rule: ordinary once the party enters its level, stored with that level when the party leaves. Nothing is lost or duplicated.
    - **Confirmed in the emulator** (`tools/retail_cases/R4_magic_1.py`): saves on level 1 and on level 2, with HP poked in RAM before each load, restored MT7 (`+0x1B` 6, then 5) and MT2 (`+0x1B` 1) with their saved HP. They didn't move over 40 ticks. LIGHTENINGs at MT7's destination after each load did 54 (300 → 246 on level 1, 246 → 192 on level 2, 192 → 138 back on level 1). MT2, which had become ordinary on level 2, was gone from the table after the return to level 1. The module pointer `+0x0C` was refreshed per level (`$00053BCE` on level 1, `$0005309E` on level 2).
  - **It can be hit from any level, a third one included, but only while its module is loaded.** `sub_39a0` (`$39A0`) loads modules only for types that have an object on the current level (`$39D6` tests `+0x1B`). It sets every other `module_ptrs` entry to `$FFFFFFFF` (`$3A04`), and `objects_load` (`$3EAE`) copies that into each record's `+0x0C`. With that pointer the creature test (`btst #5,$27(a1)` at `$143E2`) reads byte `$26`, which is `$51` (part of the trace vector `$000351C6`). Bit 5 of `$51` is clear, so the creature is skipped.
    - So a level-6 monster7 sent to level 7 can be struck at (33.6,32.4) only from levels that have monster7s of their own.
  - **Confirmed in the emulator** (`tools/retail_cases/R3_magic_1.py`, `R3_magic_1b.py`): monster7 MT7 was sent to level 7 and MT2 to level 2 by copies of 10698.
    - On level 1 a LIGHTENING at MT2's destination did 300 → 246.
    - After the exit to level 2, MT7's `+0x1B` went 6 → 5 and MT2's 1 → 0, and MT2 walked about.
    - On level 2, which has 7 monster7s, a LIGHTENING at MT7's destination (20.5,20.5) did 300 → 246 at f0.
    - Back on level 1 by the stairs, MT2 was no longer in the table and MT7 was, with `+0x1B` = 6.
    - In `R3_magic_1b`, after the same round trip, two LIGHTENINGs at MT7's cell on level 1 did 0 damage: its record's `+0x0C` was `$FFFFFFFF` (a `ttele`'s was `$000536DC`). Before the trip level 1 still held both monster7s, so the module was loaded and the first strike hit. `R3_magic_2` read `$24-$27` = `00 03 51 C6`.
  - **A pit-fallen creature dies normally** on its first tick at the destination. `monster_death_check` (`$154B4`; the test at `$154E6`) sees HP 0 and sets state 4, script `$0300` and the death sound. The death script runs every 2nd tick. At event bit 2 the record is freed and `monster_drop_item` (`$113AC`) drops the item at the creature's own position, now the destination, snapped to 1/8 cell. It clears the carried bit and sets `+0x14` bit 5 (`$113E6-$11402`). There is no XP: the death path has no XP code, and XP comes only from swings and hits (combat.md).
    - On a same-level pit this happens on the next tick.
    - On a cross-level pit (10085/10086) the creature and its item wait on the destination level, not ticking, until the party enters it. The death then starts on the first tick, which falls in the muted settle ticks after a level switch, so the death sound isn't heard (monsters.md, `level_settle_ticks`) **[inferred]**.
    - **Confirmed in the emulator** (`tools/retail_cases/R3_magic_1.py`): a monster1 (HP 300) carrying a key, dropped by a same-level pit, was freed (state 4, script `$030E`) by t323 at its destination (20.5,12.5), and the key lay there with `+0x14` = `$20`. A monster1 carrying a key, dropped by a copy of pit 10085 to level 2, sat at HP 0 with its key beside it (`+0x1B` 1, key `+0x14` `$01`). After the exit to level 2 at t454 it entered state 4 at t455, ran scripts `$0301`-`$030B` every 2 ticks, and was freed at t474; the key lay at the destination with `+0x14` = `$20`.
  - **In the retail data** the only pits to another level are 10085 and 10086 (level 2 to 3). The teleporters to another level are 10269 (level 1 to 11, stored hidden), 10698 (6 to 7), 11825 (11 to 7) and 12022 (12 to 13). Near 11825 and 12022 every creature has `+0x14` = `$12` (avoids teleporters). Free roamers that can use one: on level 6, 15 monster7 and the Valkyrie 12228 (`+0x14` = 0) with 10698; on level 1, monster5 11642 and 11659 with 10269 once it is shown. Their destinations on the source level, (33,32) and (37,31), are open ground the party can reach.
  - **Level-6 roamers don't wander into 10698.** Confirmed in the emulator (`tools/retail_cases/R3_magic_2.py`, `R3_magic_2b.py`): three warp runs of level 6 (40000, 57450 and 60000 ticks) with the party walled into its arrival cell, the last with the swinging doors 10699-10701 on the x = 32 approach removed. No roamer took 10698. The closest came 5.75 cells (monster7 10806, by t8150) and never closer; the group 10710-10716 stayed 13.8 cells or more away. The roamers drift and end up pressed into corners. Several did take level 6's hidden trap teleporters 11784, 11770 and 11797 (interaction.md).
    - **A chase the party leads does put one on it.** 10698 (32.5,1.5) lies on the x = 32 line of the doorways (32,7), (32,12) and (32,17). Chase steering is greedy and cardinal (x first until |dx| ≤ `$40`, then y), and the roamers have `+0x14` = 0. So a roamer that follows the party up the open corridor, by chase or by pursuit when it loses sight, while a member stands at (32.5,0.5) north of the teleporter, walks onto it. A member one cell off the line, at (31.5,0.5), draws the roamer west into a wall, and it gives up. The doors 10699-10701 start closed and must have been opened.
    - **Confirmed in the emulator** (`tools/retail_cases/R4_magic_2.py`, doors and the guard 12253 replaced by coins as in `R3_magic_2b`). Roamer 10806, chasing a member at (32.5,0.5) from (32.8,8.1), was sent at t741. Roamer 10807 followed member 0 from (32.5,24.5) up the whole corridor, by chase and pursuit, and was sent after about 740 ticks, while member 0 went round the teleporter by (31.5,2.5) and (31.5,0.5). Each arrived at (33.625,32.375) still in state 5, its HP unchanged (`+0x1B` 6, as level 6 was loaded as level 1). The control, with the member at (31.5,0.5), wasn't sent in 400 ticks. The party moves about 4 times faster than a roamer (0.125 against about 0.031 cell per tick).
    - One that goes through arrives on level 7 at (33.625,32.375) with `+0x1B` = 1, its HP unchanged and its carried item with it. It doesn't tick until the party enters level 7, then acts as a normal level-7 monster (its territory is 64×64 from (0,0)) and is stored with level 7 when the party leaves.

**The pattern** (offsets `$14608`, f from `$145E2`):
```
               (0,-2) f3
     (-1,-1) f2 (0,-1) f1 (1,-1) f2
(-2,0) f3 (-1,0) f1 (0,0) f0 (1,0) f1 (2,0) f3
     (-1,1) f2  (0,1) f1  (1,1) f2
               (0,2) f3
```
**Occlusion** (`$14542`), for each of N, E, S, W:
- A wall between the centre and the distance-1 cell drops both that cell and the distance-2 cell behind it.
- A wall between the distance-1 and distance-2 cells drops only the latter.
- A diagonal cell is dropped unless one of the two L-shaped paths to it is open.

Walls are map-flag edge bits, closed doors included.

**Callbacks.** Each computes `e = d − (d/4)·f`:

| Callback | api | Used by | Modifier by the target's module `+0x25` |
|---|---|---|---|
| `$14440` | `$6A` | fireball, lightning | bits 1+7: none; bit 1: e/2; bit 7: e/4 |
| `$14490` | `$56` | waterball | bits 1+7: 2e; bit 1: e + e/4; bit 7: e + e/2 |
| `$144F0` | `$5E` | mine | none |
| `$1451E` | `$5A` | freeze | party skipped; `+0x37` bit 7 skipped; `+0x11 = min(255, +0x11 + d)`; **no falloff** |
| `$144EC` | `$66` | nothing | stops the scan |

- **Who takes the damage:** party members take `e` into pending damage (combat.md: FORCE, no armour); creatures lose it from HP, clamped at 0.
- **The modifiers do nothing here:** no Shadowlands module has bit 1 or bit 7 of `+0x25`, so fire and water both apply ×1. **Confirmed in the emulator** (retail-checks S8, `tools/retail_cases/S8.py`): against a `tfireman` (module `+0x25` = `$04`) one caster at L 4 did 84 with FIREBALL and 54 with WATERBALL at f0, exactly the +30 FIREBALL bonus apart.
- **Example** (p = 50, L = 0): a fireball's 57 does 57 / 43 / 29 / 15 at f = 0 / 1 / 2 / 3.
- **Example** (p = 50, L = 4): a MINE's 162 does 162 at f0 and 42 at f3. Confirmed in the emulator (retail-checks S5, `tools/retail_cases/S5.py`): a member who walked onto a mine took 162 (FORCE 70 → 0, HP −92); the other three, two cells away, took 42 each.
- **No to-hit, no armour and no alert** for any spell (monsters.md).

## Effect objects

| Module | Box | Moves | On impact | Light |
|---|---|---|---|---|
| `tfireb` | 40 | every tick, `api $FE` (stops on walls and solid objects) | sfx `$16`; area (`$14440`) centred on its **current, pre-step cell**; burst frames 2–11 every 2 ticks, removed at 12 | in flight marks its cell bright; burst `$80 $40 $30 $20 $10`, then out |
| `twaterb` | 40 | as the fireball | sfx `$1B`; area (`$14490`); burst like the fireball | none |
| `freeze` | 40 | every 2nd tick (tick period 1), `api $FE` (its module box: the `$20` loaded at `freeze+$BA` is overwritten by `box_check_obj` `$992C`); frames 0–3 wrap, so it flies until blocked | steps half a velocity, then area freeze (`$1451E`) around that cell; frames 4–6, removed at 7; no sound. In T2 the monster stood about 1.5 cells from the caster and stopped the ball 8 ticks after it appeared (26 after the command), about half a cell in front of the caster | none |
| `tnonmat` (UNDEAD) | 30 | every tick, `api $FE` | **wall: removed, no effect.** Object: party member HP += d/2 (capped at max); undead creature HP −= d; other creature **HP += d, no cap**; non-creature nothing | in flight marks its cell dim; burst 8 |
| `tunlock` | 30 | every tick, walls only (`$9B98`, box `$20`) | hits the first lever (6) or lock (9) whose box overlaps: a lever gets a toggle request; a lock opens only if its code is `$0F` (then `+0x1C = 0` and a toggle request, so the lock opens without a key). Burst frames 1–6. | none |
| `tpcloud` | 40 | flies `+0x12` object ticks (every 3rd game tick), walls only | then sits: see below | none |
| `tlightin` | 40 | doesn't move | on its 3rd object tick (every 2nd game tick): sfx `$16`, area (`$14440`) at the clicked cell, whatever lies between caster and target; removed at frame 13 | `$10`, then `$28 $28 $28 $20 $18 $10 $08 $08`, then a bright one-cell mark (value 0 sets `+0x07` bit 3; `spell_lightning` `$147A8` clears `+0x14` and sets only `+0x15` bits 6 and 7, so bit 1, dim, is clear), then out |
| `mine` | 40 | doesn't move | arms over 15 ticks (frames 0→3), then checks **every** tick for a party member or creature overlapping (`$9B2A`, box `$40`): burst, area (`$144F0`) at its cell; frames 4–14. The party sets it off too (confirmed, retail-checks S5) | none |

- **Teleporters.** Fireballs, waterballs, freeze balls and UNDEAD bolts move through the normal object scan, so they can be teleported (movement.md). The poison cloud and the UNLOCK bolt test walls only and never touch triggers.
  - **Confirmed in the emulator** (retail-checks S10, `tools/retail_cases/S10.py`): a FIREBALL reaching a visible teleporter was marked on first contact (`+0x14` = `$84`), moved to the destination the next tick, hidden in transit for 22 ticks, then reappeared and flew on with its old velocity until it burst on a wall.
- **Poison cloud** (`tpcloud+$64`), once in place:
  - **Each object tick:** `+0x1E −= decay`, and every object within ±`$C0` on both axes is hurt by `(rng & 1) + 4 − decay`.
    - It checks the level, but not walls or HP.
    - It skips non-creatures and undead, but not the party.
  - **When the life runs out,** the cloud dissipates over 4–5 ticks.
  - **For p = 50:** 101 / 151 / 301 damaging ticks of 1–2 / 2–3 / 3–4.
  - **A cloud with decay ≥ 5 would heal.** Spells only set 1–3.
  - **Confirmed in the emulator** (retail-checks S6, `tools/retail_cases/S6.py`), at L 4: clouds on a mummy, a monster7 and the Lyncher (HP 200 each) did them no harm, while a non-undead control monster went from 200 to 0. A cloud one cell south of the party killed the front row (HP 200 and FORCE 70 both to 0, so at least 270 damage each over the cloud's life); the back row, 1.25 cells away, was untouched.
- **UNLOCK's side test** reads the bolt's own y sub-cell byte where it probably meant the target's. In practice it requires the bolt's cell x ≤ the target's **[inferred]**.
  - Code-`$0F` locks: 8 in the data; code-`$0F` keys: 12.
  - No UNLOCK scroll exists in the levels.
- **One-cell light ignores `+0x23`.** With record `+0x07` bit 3 set, the light code `$B7B8` only marks the cell, dim with `+0x15` bit 1, bright otherwise. The "5" written by the launchers is never read.
- **Effect objects inherit the weight of the record they reuse.** `object_alloc` (`$11120`) writes only `+0x26`, so `+0x1A` (weight) is whatever the freed record held. This holds for every `object_alloc` user except bones. The weight resets to the module's 0 at the next level load. **Confirmed in the emulator** (`tools/retail_cases/R4_movement_2.py`): a MINE cast into a dead monster1's record weighed 152 and pressed a 100..200 floor switch (movement.md).
- **`+0x15` bit 7** (set on spell projectiles, monster fireballs and a casting member) draws the object unshaded **[inferred]**.

## Casting items and the altar
- **Module `+0x04` is the inventory icon, not a use handler.**
  - If `+0x04` is negative, code at `module − value` returns the 16×16 icon (`$11C18`).
  - The scroll's code shows a blank icon when the scroll is spent, or when its holder's magic level is too low; otherwise the spell's icon (`$13E0C`). Confirmed in the emulator for the level case (retail-checks S1): a FREEZE scroll in a level-2 hand is a blank parchment, and shows its rune at level 4.
  - The book shows open when it is in the sheet member's hand and `$358D4` bit 0 is set.
- **Scroll names** (`$1902`): a scroll is named by its spell only if the selected member has the level for it, else "SCROLL".
- **The altar and books.** Using a book on an altar recharges **every** non-empty page in one go (`+0x1E = +0x1F`), one altar charge per page, until the altar runs dry. A single item, a scroll included, is recharged for one charge.
  - A book's own `+0x1E` (50) is never read; the scrolls are the charges.
- **The FORCE button** in the inventory screen spends a member's FORCE to recharge scrolls, one charge per point, and fills FORCE by draining equipment (interaction.md).

**Scrolls in the data** (36, all power 50):

| Spell | Count | Where (level) |
|---|---|---|
| FIREBALL | 8 | 01 (book), 03 (book, chest, loose), 05 (chest), 06 (×2 in a book), 08 |
| LIGHT | 4 | 01 (×2 in a book), 02, 03 (hidden) |
| ARMOUR | 2 | 09, 11 |
| MINE | 2 | 04, 09 |
| FREEZE | 4 | 03 ×2, 04, 11 |
| HEAL | 4 | 03, 04, 06, 09 |
| WATERBALL | 1 | 04 |
| DARKNESS | 4 | 09, 10 ×3 |
| LIGHTENING | 3 | 06, 09, 11 |
| POISON CLOUD | 1 | 03 (hidden) |
| MULTI FIREBALL | 2 | 06, 11 |
| MULTI WATERBALL | 1 | 06 |
| STRENGTH, UNLOCK, UNDEAD | 0 | — |

**Books and their pages:**

| Level | Book | Pages |
|---|---|---|
| 01 | #12045 | LIGHT, LIGHT, FIREBALL |
| 03 | #10126 | FIREBALL |
| 03 | #10196 | FREEZE, HEAL |
| 04 | #10347 | MINE, FREEZE, HEAL |
| 04 | #10399 | empty |
| 06 | #12320 | FIREBALL, FIREBALL, LIGHTENING, MULTI FIREBALL, MULTI WATERBALL, HEAL |
| 09 | #12238 | ARMOUR, MINE, DARKNESS |
| 09 | #12388 | HEAL |
| 10 | #11466 | DARKNESS ×3 |
| 11 | #12488 | LIGHTENING, MULTI FIREBALL |
| 11 | #12489 | ARMOUR, FREEZE |

## Consequences worth knowing
- **Friendly fire from a neighbour.** A projectile starts on the caster. Any member beside the caster in the ball's direction isn't covered by the old-position exemption: the one in front, and on a diagonal cast also the side neighbour. The ball stops at once and explodes on the caster's own cell, hitting the whole party at f0.
  - At L 0–2 that is 57 to every member: 28 HP each after FORCE, enough to wipe a fresh party. In the quickstart formation (member 1 east of member 0, member 2 south) member 0 can't cast east, south, or on a diagonal other than north-west without this (the diagonals **[inferred]** from the side-neighbour rule; north-east confirmed below).
  - **Confirmed in the emulator** (retail-checks S2, `tools/retail_cases/S2.py`): member 0 cast south past member 2; the ball burst on the spot 20 ticks after the command and all four lost FORCE 70 → 41 and 28 HP. A north-east cast blocked by the member beside the caster killed an unboosted quickstart party. A cast with nobody in the way flew 0.25 cell per tick and did no party damage.
- **The shooter isn't spared by its own blast** **[inferred]**. The area effect ignores the shooter field, so a monster firing at a target right next to it is caught in the explosion. **Seen in play** (DOS, level 11): an Anubis that closed in on the party apparently killed itself with its own fireballs.
- **Explosions are centred on the projectile's cell,** not the target's **[inferred]**. A fireball stopped by a monster in the next cell gives that monster ¾ (orthogonal) or ½ (diagonal) of the damage.
- **A projectile can fly through a creature coming at it.** The flight's object scan exempts whatever already overlapped the projectile at its old position (movement.md, the reference position), and the projectile is no exception: that is what lets it leave its caster. A creature that steps into the ball's box between two of the ball's steps is then never seen, and the ball flies on through it. The freeze ball steps only every 2nd tick, so it is the one that misses most, and its burst does no harm, so a burst on the wall far behind freezes nothing. A fireball or waterball that passes through still splashes the creature when it bursts within reach behind it. **[static, played in our simulation:** a creature walking at the caster at 16 or 32 units a tick was passed through by 6 and 2 of 16 freeze balls; fireballs and waterballs went through as often but did damage in 12–13 of 16; standing creatures were hit every time. Not run in the emulator.] The user ran into it with FREEZE (2026-12-23).
- **Freezing** stops a monster for `power` game ticks plus its normal step gap (monsters.md): 220 ticks (about 18 s) at L 4–7, 255 from L 8. The 170 of the formula for L < 4 never happens in play, because the click refuses FREEZE below L 4. A creature is frozen only if it is in the 13-cell diamond around the point where the ball was stopped (half a step past it). The ball flies until a wall or an object blocks it (`freeze+$7C`), so a creature 4 cells away is frozen when nothing stands between; in T2 the target 1.5 cells away stopped the ball half a cell in front of the caster **[needs-emulator]** for a longer flight. **Confirmed in the emulator** (retail-checks T2, `tools/retail_cases/T1_T8.py`): 220 at L 4 stood still for 222 ticks between steps; an injected cast at L 3 gave 170 and 172.
- **A frozen monster killed stays standing** until the freeze runs out, then dies on the next tick. The party's melee alert still sets its state and target, but nothing runs. **Confirmed in the emulator** (retail-checks M6, `tools/retail_cases/M6.py`): HP 0 at t439, standing until the freeze ended at t627, death state at t628, record freed 21 ticks later.

## `destroy` (not a spell)
No spell refers to type `$27`. `destroy` is woken by a gate.
- **Its tick** queues the cell address and edge (api `$7E` → list `$2A92`).
- **`$2A22` then:** sfx 9, clears the edge's map-flag bits (north: 3, 7, 5; west: 2, 6, 4), and redraws. See objects.md.

## Sounds
| Event | Effect |
|---|---|
| Fireball impact, lightning strike | `$16` |
| Waterball impact | `$1B` |
| Lock opened (by its own tick) / lever | `$01` / `$0C` |
| Magic level-up | `$1C` |
| Wall removed | `$09` |
| Casting, freeze, mine, poison cloud, UNDEAD, UNLOCK bolt | none |

## Needs an emulator (and how to see it by playing)

| Question | In play |
|---|---|
| Party arriving on a waiting roamer | A roamer sent by 10698 waits, unticked, on (33.625,32.375), which is also where the party lands when it takes 10698. When the party (or one member) teleports onto that occupied cell, does the arrival overlap the monster7, get blocked or stuck in transit, or does the monster attack at once? Test: `R4_magic_2` V2, then walk member 0 onto 10698. |
| Save on a level with the module, load on one without | A strike at a teleported creature needs its module loaded on the current level. Does a save made while its module is loaded, then loaded on a level where it isn't, leave the record's `+0x0C` at `$FFFFFFFF` (immune), as on a level switch? Expected from `sub_39a0`/`objects_load` running on every load, but measured only for level switches (`R3_magic_1b`). Test: `R4_magic_1`, save on a level with monster7s, load it while on a level without them, read `+0x0C`, then strike. |
