# Shadoworlds mechanics compared with Shadowlands (retail, Amiga)

How the sequel's game logic differs from Shadowlands. The Shadowlands docs ([movement.md](movement.md), [monsters.md](monsters.md), [combat.md](combat.md), [magic.md](magic.md), [party.md](party.md), [interaction.md](interaction.md), [logic.md](logic.md)) are the baseline. Media, archives and the type table are in [shadoworlds.md](shadoworlds.md). This page describes the original only.

Addresses are the Shadoworlds Amiga main program (`sw-amiga-prog-c560ce7c`, loaded at `$1000`) unless marked **SL**. Names come from [symbols/shadoworlds-amiga.sym](symbols/shadoworlds-amiga.sym). "File NN" is `objects/NN.json` of the bake (1-based); the game's level index is NN − 1.

**Confidence.** Statements without a tag were read from the code and checked by an independent reviewer. Some parts of the draft weren't re-traced by the reviewer; they are tagged **[unreviewed]**. **[inferred]** and **[needs-emulator]** as elsewhere.

## Summary
- **Same engine.** 337 of 564 Shadowlands routines are identical apart from addresses, including all gate and event code, every object scan and the wall test, LOS, territory, the AI's wander states and the party walk.
  - The engine API block is at `$3C862`, entry for entry like SL `$32F5E`, plus one new slot: `$2C` hatches a pod alien.
  - Control blocks are `$B6` bytes (SL `$A2`).
- **No magic.** All spell code survives but can't be reached: no scroll is placed, and the book is a first-aid kit. **Guns replace it:** a gun body plus a barrel, or the pistol, each shot costing a charge. Recharge machines and batteries for a head lamp are new.
- **No FORCE pool and no water.** Food only.
- **Experience still works,** with steeper thresholds. The tech (magic) level can never rise.
- **Monsters react to being hurt,** and, through a kept setup bug, almost all of them turn on the party on their first tick.
- **Stasis pods hatch when lit.**
- **Pacing is SL's** on the Amiga (≥ 3 frames per tick). On a stock A500 a tick takes between 3 and about 8 frames, depending on the level and the action. The hub runs at 4 frames per tick (about 12.5 ticks/s), which matches the "20 SECONDS" plaques.

## Program and pacing
- **Entry** (`$1A82A`): relocates the image block by `+$15364`, copies the saved-state block (templates, ctrl blocks, globals) to runtime `$3E69E..$401F0`, and clears the rest. Initial values of runtime `A` in that block are at image `A − $3E69E + $57B00`.
- **a6 globals:** some sit `$24` lower than in SL (map flags `$1BCA(a6)`); others moved (current level `$24D0(a6)`, SL `$297C(a6)`; collision reference `$FC4(a6)` = `$3D826`).
- **Other globals:** object table `$40FF0`, leader `$3ED38`, current level `$3ED32`, dead mask `$3ED35`, event queue `$3E786`, use queue `$3E966`, script events `$3D620`, light dirty `$3C974`, frame counter `$3C8A2`.
- **New game** starts on level index 11 (file 12, the tutorial corridor). The placement routine (`$3D48`) is Shadowlands' `party_place_start` but reads the cell from (pointer `$1B596`) + `$2803A`, and also sets each member's `+0x1B` and ctrl `+0x5C` to 11 **[static, unreviewed]**; where that buffer comes from isn't traced (if it is `sprites.pak`, as in Shadowlands, the cell is (5, 2)).
- **Main loop and game tick:** the same order as SL (party.md). The game tick ends with one new step: the visor sync (below). Only the first scroll step runs a game tick (without events or gates); the game stalls about 1.82 s, as in SL.
- **Level change:** `sub_1570` runs 11 ticks of `use_queue_run` + `game_tick_objects` under the old current level (called from `$1AA58`, `$1AD8E` and the save at `$185DE`). Then `main_loop` is re-entered; its `sub_1ACB2` runs `sub_1B0A0`, which mutes api `$EE` (`$2CCE6`) while game ticks run (`$1B0D0`) until `$E14A` ≥ 25. Measured 15–42 ticks (R3-sound 3).
- **Pacing:** the flip `$1B388` waits ≥ 3 frames (≤ 16.7 ticks/s on PAL), like SL. It waits for frame_count (`$3C8A2`) ≥ 3, clears it, swaps the buffers and then waits for the next vblank (`$1B438` → `wait_vblank` `$1B308`); the next tick's work starts there. So a tick lasts max(3, ceil(work)) frames, and a small amount of extra work can move it from 3 to 4 frames. The frame interrupt `$E1F4` is the only frame counter in play; a second handler, `$1932E`, is never installed. The object loop clears `+0x15` bit 7 ("drawn unshaded") before each module tick, so flashes last one object tick.
- **Measured rate:** on an emulated stock A500 (PAL), in emulated time, near each level's densest monster group (two runs each; ranges are run to run):

  | Level | Ticks/s | Frames per tick (average / max) |
  |---|---|---|
  | file 12 (start) | 16.7 | 3.0 / 3 (the cap) |
  | file 04 (hub) | 12.5 | 4.0 / 4 |
  | file 08 | 11.8–13.6 | 3.7–4.2 / 6–8 |
  | file 05 | 9.6 | 5.2 / 7–10 |
  | file 09 | 10.2–11.7 | 4.3–4.9 / 8–12 |
  | file 03 | 7.5–8.4 | 5.9–6.7 / 15–16 |

  On files 08, 09 and 03 the party was being shot at with HP held at 999, so those rates include fights that would normally have ended. The fight spots vary by about 0.6 frame per tick between runs with the fight's intensity (0.6 to 3.5 shots in the air on average). Confirmed in the emulator (R4-4, `tools/retail_cases/R4_shadoworlds_mechanics_4.py`): a hook at the flip `$1B388` adds work = (frame_count − 1) × 313 + beam line and a histogram of frames per tick at every flip, so the figures are emulated time; 150 ticks to converge, 300 measured, at the R1-2 spots. Warp on or off gave the same 3.0 on file 12. The earlier host-clock figures (R1-2) held for files 12, 04, 05 and 08, but were too slow for files 09 (8.1/s) and 03 (6.6/s). The hub figure is also confirmed by T9.

  **What costs the time is the fight, not drawing the scene.** Split at the same spots (frames per tick, average / max):

  | Condition | file 09 | file 03 |
  |---|---|---|
  | fight | 4.66 / 8 (10.7/s) | 7.73 / 15 (6.5/s) |
  | projectiles removed every 10 ms | 3.61 / 4 (13.9/s) | 4.97 / 6 (10.1/s) |
  | monsters frozen (`+0x11` held at 255), no shots | 3.0 / 3 (16.7/s) | 3.99 / 4 (12.5/s) |
  | monsters hidden | — | 3.0 / 3 (16.7/s) |

  So the fight's projectiles cost about 1 frame per tick on file 09 and about 2.8 on file 03, and live monster AI about 0.6 and 1. A tick takes a whole number of frames (at least 3), so these are averages of 3-, 4- and 5-frame ticks. Party HP held at 999; 2–4 monsters within 9 cells; 1.2–2.9 shots in the air on average during the fight. Confirmed in the emulator (R2-5, R2-7, R2-8, `tools/retail_cases/R2_shadoworlds_mechanics_5.py`, `_7.py`, `_8.py`).

  **File 03's frozen monsters cost drawing.** Monsters inside the drawn view window (within about 9 cells of the leader) are drawn even in dark cells where nothing shows on screen. Each costs about 25 PAL lines (1.6 ms) per tick, about 0.3 frame for the four near ones. Marking them not drawn (`+0x14` bit 3, which the draw-list builder skips at `$FBE8`–`$FBF0`) removes the cost as fully as hiding them. Far monsters and light rebuilds cost nothing measurable (`light_dirty` `$3C974` was never seen set while they were frozen). The rest of the tick's work there is already close to 3 frames, so the small extra pushes the tick to 4. Confirmed in the emulator (R3-10, R3-7, R3-8, `tools/retail_cases/R3_shadoworlds_mechanics_10.py`, `_7.py`, `_8.py`): a breakpoint on the flip read frame_count and the beam line, work = (frames − 1) × 313 + line. Mean work per tick (30 ticks each, one run): all drawn 1055 lines, all marked not drawn 959, all hidden 952; only the near ones not drawn 961, only the far ones 1055. A PC profile differed only in the vblank wait `$1B308` (24.7 % against 6.7 %), which is the rounding up to whole frames. Absolute work values differ between runs, so only differences within one run are compared.

  **The all-hidden baseline on file 03 has two levels:** about 868 PAL lines per tick (3 frames) or about 952 (4 frames). It is not set by the leader, the view, the facing or the debugger: the same leader, position and facing gave both, and a UAE breakpoint on `$1B388` measured the same work as the hook over the same ticks (867.8 against 868.5). Object-table occupancy (148 live, 21 hidden) and `light_dirty` (0) did not change. The level switches with no input: it dropped from 952 to 868 after about 80 ticks in one run, stayed at 952 for 480 ticks in another and dropped right after two portrait clicks, and dropped at the first leader change in a third. Within the globals block `$3E69E`–`$401F0` and the ctrl blocks only countdowns (ctrl `+0x8A`/`+0x8E`, the food and regeneration timers) and counters changed between the levels. Seen in the emulator (R4-5, R4-7, R4-8, `tools/retail_cases/R4_shadoworlds_mechanics_7.py`, `_8.py`); R3-9's 4.0 frames with every monster hidden is the 952 level, not host load. The cause is open (see below).
- **The plaques:** text 10570–10572, "JUNGLE / ICE / DESERT TELEPORT – 20 SECONDS AFTER ACTIVATION", file 04. Their gates use delay 30 (240 ticks); the pad appears about 241 ticks after the pull and sends about 243 ticks after it. **The pad flashes about 19.5 s after the pull**, so the plaques describe the real Amiga speed. Confirmed in the emulator (T9, `tools/retail_cases/T9.py`).
  - **DOS `SW.EXE`** paces at ≥ 3 VGA-retrace frames per tick (party.md, unreviewed), which would be faster than that.
- **Day and night** (`$CEEA`): the same four phases and base light as SL, but **30 / 1625 / 30 / 1625 ticks**. They apply only when the level record's word `+0x24` ≠ 0 and the level index ≠ 4, which is **levels 7, 8, 9 (files 08–10)**. The phase counter itself runs on every level.
  - Confirmed in the emulator (W9, `tools/retail_cases/W9.py`, `W9b.py`): file 08 is full daylight in phase 1 and dark in phase 3 (faint tree outlines, the party unseen). File 05 looks the same in every phase: its palette word is 2, but level index 4 is excluded. The hub (word 0) never changes.

## Movement
- **Same:** collision, the object scans, the party walk, detours, formation, pits and transit.
- **Monster step size per module:** module `+0x3C` bit 0 selects a ±32 step table (twice SL's ±16). Set on `monster1`, `monster4`, `tfireman`.
- **Bigger catch areas:** teleporters scan and are boxed `$60` (SL `$40`); the thrown-item flight scan uses `$60`.
- **Transit end and gate hide** wake all triggers on the level (`$116CA`).
- **Projectiles:** party gun shots fly at `$80` per tick (SL arrow `$40`); monster shots at `$40`.

## Monsters
**Same:** the AI `$175DA` and its states 0–4, 6 and 7, the d16 tables, LOS, territory, the pursuit speed-up, and `monster_alert` (still writing to the member's script).

**Changes:**
- **Separate AI random generator** `$17EF8` (own state `$17F10`, `$12345678`) for decisions, the blocked-walk turn, the hurt and alert sounds and the scan's start member. The ranged roll, the chase gate and the attack choice use the global one (`$1B4CA`, state `$3E77E`).
- **Hurt reaction** (`$18278`). When a monster's HP low byte changed and it is in state < 5, it targets the **nearest** living member on the level (`|dx| + |dy|`) and goes to state 5, with the ranged cooldown cleared.
- **First-tick aggro.** The SL setup bug that never initialises `+0x2E` is kept (`$3F5E`), and now feeds the hurt reaction. 87 of the 100 monster records start with `+0x2E` ≠ their HP's low byte. On their first tick they target the nearest member:
  - if that member is outside the territory, the monster drops back to looking;
  - if it is inside but not visible, the monster pursues it for up to 128 ticks.

  **Free roamers** (whole-level territory) therefore head for the party on level entry, and those that reach it fight (below). Only the 13 `monster7` records are pre-set.

  Confirmed in the emulator (W2, `tools/retail_cases/W2.py`): on files 02 and 05 every free roamer goes to state 6 (pursue unseen) on its first AI tick, targeting the nearest member; monsters whose territory doesn't hold the party go to state 3 (look). The pursuit is straight and a blocked step ends it, so only roamers with a clear path (within about 7 cells there) reach the party. Distant ones move 1–8 cells toward it, hit a wall and fall back to looking or wandering.
- **Chase:**
  - ranged threshold `T = ((10 − (aggr + 1))·8 + $0A) & $FF`, so a fire chance of 68–96 %;
  - **ranged monsters advance on only ¼ of their chase ticks** (`rng & 3 ≠ 0` → no step, no melee test).
  - Confirmed in the emulator (W3, `tools/retail_cases/W3.py`): a tanubis with the may-fire bit, 7 cells from the party, stepped about once per 9 chase ticks and fired after about every 78 chase ticks (≈ 6 s). It never reached melee in 600 ticks. The same monster without the bit stepped about once per 2 ticks and was fighting in melee after 218 ticks.
- **Four ranged attacks** (module `+0x37` bits 0–3; `k = ((rng & $15) + 1) mod 4`, then the next set bit):

  | Bit | Spawns | Damage |
  |---|---|---|
  | 0 | `tflame` | attack + 8 |
  | 1 | `tfraz` | attack + 6 |
  | 2 | `tmissile` (bullet) | attack + 6 |
  | 3 | `tlaser1` (area) | attack + 5 |

  The monster is drawn unshaded on the firing tick.
- **Shots on melee blows:** `monster1` and `monster4` (module `+0x37` bit 4, table `$17B10`) also fire a `tfraz` on every melee blow that finds its target in reach, hit or miss.
- **Death explosions:** modules with `+0x37` bit 7 (`monster1`, `monster4`, `monster5`, `tmummy`) spawn a harmless `tlightin` flash when their death script ends.
- **Animation bytecode:** 17 opcodes (`$80–$90`, table `$132A2`), SL 11. New:
  - `$8B` branch on a UI bit;
  - `$8C` unsigned branch;
  - `$8D` / `$8E` set event bit 1 / 0;
  - `$8F` set ctrl `+0x3A` bit 2;
  - `$90` both.
- **Module table:**

  | Module | Box | `+0x27` | `+0x37` | `+0x3C` | Ranged | Notes |
  |---|---|---|---|---|---|---|
  | monster1 (drone) | 60 | 20 | 98 | 1 | `tlaser1` | double speed, shoots on blows, explodes, lit frames |
  | monster2 (snake) | 40 | 20 | 00 | 0 | — | |
  | monster3 | 40 | 28 | 00 | 0 | — | lost its light |
  | monster4 (probe) | 60 | 20 | 90 | 1 | none | double speed, shoots on blows, explodes; no longer immune to pits |
  | monster5 (mech) | 80 | 28 | 88 | 0 | `tlaser1` | explodes |
  | monster6 (larva) | 40 | 20 | 00 | 0 | — | |
  | monster7 (soldier) | 40 | 20 | 08 | 0 | `tlaser1` | |
  | tmummy (droid) | 80 | 28 | 88 | 0 | `tlaser1` | explodes |
  | trat (burrower) | 60 | 28 | 00 | 0 | — | **solid creature in SW** |
  | tfireman (pod alien) | 40 | 20 | 01 | 1 | (`tflame`) | lost its light; pod aliens never fire (`+0x07` cleared at spawn) |
  | tvalk, tanubis (android) | 40 | 20 | 08 | 0 | `tlaser1` | |
  | tlyncher | 80 | 28 | 04 | 0 | bullets | unplaced; the only undead |
  | talien2, talien3 | 80 | 28 | 08 | 0 | `tlaser1` | talien3 = the final boss |

  `+0x07` bit 7 (may fire) is set on 12/15 tanubis, 4/5 tvalk, 1/2 monster1, 12/16 monster5, 7/7 tmummy, 13/13 monster7, 4/5 talien2, 1/1 talien3, and no monster4.
- **999-HP records:** monster5 ×1, tmummy ×3, monster7 ×6, trat ×2, talien2 ×5, talien3 ×1.
- **Free roamers** (HP 30): monster6 ×17, monster2 ×4, monster3 ×3, tvalk ×4, trat, tanubis, monster7 ×1.
  - **They are weak, not harmless.** A `monster6` (attack 0) that reaches a member goes to melee (state 7) and hits for 1 or 2 HP about every 30 ticks. Longer gaps of 60 or 90 ticks are misses, as expected for to-hit 50 + 2·0 − (0 − 25) = 75 % against armour 0. An idle party never fights back, so one roamer kills a default member (16–20 HP) in about 750 ticks and the whole party in about 3500. Confirmed in the emulator (R1-6, R1-8, `tools/retail_cases/R1_shadoworlds_mechanics_6.py`, `_8.py`).
  - **The file 05 corridor** (x 27, y 16–22): roamer 10915 (start (34.25, 8.13)) reaches an idle party standing at (27.5, 19.5) about 5800 ticks after arrival. It kills member 0 at tick 6615, member 1 at 7365 and the last at 9381 ("YOU HAVE FAILED"). Before that the party is untouched (R1-1, 3000 ticks). Confirmed in the emulator (R1-8). After lever 10628 was used, though, roamer `monster6` 10914 (start (21.875, 8.0)) was in melee with the party about 630–730 ticks later in 2 of 3 runs (R3-3).
    - **The lever, the door and the strips do not draw it.** With both RNG states seeded at the level switch and the pods hidden, runs with and without the lever gave byte-identical histories and end positions for all five free roamers. Dormant pods draw nothing from the RNG (visible and hidden pods gave the same result without the lever). Only hatched aliens change the roamers' paths, by drawing from the shared AI generator (`$17EF8`, state `$17F10`).
    - **The early arrival is a scan at the corridor's north mouth.** Free roamers scan every 40 look ticks. In seed `A1B2C3D4` with the lever, 10914 wandered east along y 8 to (27,8) and switched to chase (state 5, target 3) 347 ticks after the lever, about 11.5 cells straight up corridor x 27 (sight is 15 cells); melee began 671 ticks after the lever. Without the lever the same seed passed (27,8) between scans and walked on east.
    - Seeded tallies: melee with the lever in 1 of 6 runs, without it in 0 of 8 (1500–2500 ticks each). Confirmed in the emulator (R4-1, `tools/retail_cases/R4_shadoworlds_mechanics_1.py`).
  - The cell marked `l` there is the wall lever `tlever` 10628 at (27.875, 21.5). Its gate 9 opens the pod-room door 10598 after 16 ticks, and gates 21–23 show the light strips 11102–11104; both revert on release. The strips light the pod room and so hatch its pods. An alien hatched behind the closed door stayed inside the pod room for 2500 ticks and did no damage only because the door was shut (R1-7); in the open it fights (see Stasis pods).
  - **File 05's east side** (48.5, 12.5), reached by transit: roamer `monster6` 10916 (start (47.375, 5.75)) is in melee within 250 ticks of arrival. Alone, it kills an idle party in about 4600 ticks, one member at a time (deaths at t+910, 1691, 3698, 4626). It was the only monster or projectile within 3 cells at each of the 57 HP losses; no pod alien was involved. Confirmed in the emulator (R2-1, `tools/retail_cases/R2_shadoworlds_mechanics_1.py`).

## Combat and guns
- **Same:** to-hit, party to-hit, the strength bonus, condition scaling, the d100 table, the monster damage table and the armour band cut. Melee weapons are byte-identical to SL (only the sword is placed).
- **No FORCE:** damage comes straight off HP (`$134AA`).
- **Melee** (`party_melee_tick` `$121AC`): a miss is silent (SL's miss sound is a nop at `$12244`). A hit requests `$10` with an item in the hand and `$11` bare-handed. `$11` (sample 17) is masked on SW Amiga, so fist hits are silent. Confirmed in the emulator (R2-sound 2b: the `$11` request from `$12240` left the play count unchanged).
- **Swings are shorter than SL's.** The party module is a data module at `$1B7C4` (script table at `+$45A` = `$1BC1E`); the member's period is 1 (`$12124`), so one script frame takes 2 ticks. The arrive code picks script 2 when the hand holds anything, script `$12` when it is empty (`$12112`–`$1214C`):

  | Script | Bytes at | Frames | Swing every | Blow at |
  |---|---|---|---|---|
  | 2 (any weapon) | `$1BEA0` | 7 | 14 ticks (SL 16) | start + 7 (SL + 11) |
  | `$12` (empty hand) | `$1BE50` | 6 | 12 ticks (SL 14) | start + 3 |

  All weapons share script 2, so the cadence depends only on whether the hand is empty. The weapon swing no longer shows facing 7 (its jump entries are `83 00`, face 0). Confirmed in the emulator (R3-2, `tools/retail_cases/R3_shadoworlds_mechanics_2.py`): with sword 11241 against `monster6` 10916 on file 05, swings started every 14 ticks (nine intervals) with blows at start + 7; bare-handed, every 12 ticks with blows at start + 3.
- **A melee attack order can't be cancelled by a walk order.** While the member swings (script `$12`), `cmd_process` drops every command: any script ≥ 2 other than `$11`/`$0C` (`$15A1C`–`$15A3C`); the entry is cleared either way (`$15A00`). Between swings or during the approach (script 0 or 1) the walk is accepted, but `cmd_walk` (`$15A78`) only sets `+0x14` bit 1 and ctrl `+0`/`+2` and leaves record `+0x15` bit 4 and ctrl `+4` alone. On the next walk tick `party_walk_tick` sees the order bit with a valid target (`$11E68`–`$11E92`) and copies the target's position over the walk target (`$11ED6`–`$11EDC`). The order ends only when the target is dead, hidden or carried (`$11EA4`), a swing finds it at 0 HP (`$1228C`), the gun stops (`$13068`), or a new attack command can't attack (`$15CC6`/`$15CEA`). Same code as SL (`$102B8`–`$10312`, `cmd_walk` `$13508`). Confirmed in the emulator (R2-3, `tools/retail_cases/R2_shadoworlds_mechanics_3.py`; R1-4): a fist-armed member alternated 11 ticks of script `$12` with 1 tick of script 0; 20 walk orders over 200 ticks all landed in a swing and never moved it. Once the monster died the order bits cleared, and a walk 30 ticks later was carried out at once.
- **Guns** (command 6, `$15C74`):
  - the **pistol** (`tbow`, 29) refuses at charge 0;
  - a **gun body** (`tstock`, 65) in the hand with a **barrel** (`tbarrel`, 66) in slot 1 fires with script `$0C`;
  - anything else doesn't attack.

  Aim is 8-way.
- **An attack command is continuous fire.** `gun_reaim` (`$12F6C`) restarts the fire script at every event 0 until the target's HP is 0, the hand item's charge is 0, or the hand is empty. Confirmed in the emulator (W5).
- **A walk order does not interrupt a volley.** A firing member accepts a command only on the ticks when its fire script sets ctrl `+0x3A` bit 2 (cleared every tick); other commands are dropped. An accepted walk only sets the walk bit (`+0x14` bit 1) and the target. `gun_reaim` ignores the walk bit, so the member fires on until the target dies or the charge runs out, then walks to the ordered spot. Confirmed in the emulator (W6, `tools/retail_cases/W6.py`, `W6b.py`): 67 walk orders over a 200-tick volley never moved the member; with charge 6, an order accepted at tick ≈ 10 was carried out only from tick 118, after the charge ran out.
- **Each shot** (`$12CDC`) takes one charge (byte `+0x1E`) of the hand item, **before** the allocation, so a full object table still costs a charge. It also gives combat XP +20. Burst mode (ctrl `+0x3A` bit 3) fires at half speed with a reload counter. Measured with body frame 1 (W5): a frame-0 barrel fires a `tmiss1` about every 6 ticks, barrel frame 1 about every 11–13, barrel frame 2 a `tgrenade` about every 13. The shot's sound comes from the gun sound table `$12F5A`, indexed by the spawned projectile's type − `$43` (`$12DAC`–`$12DB4`), not by the hand item. Type 67 (`tflame`, burst with body frame 0) plays `$0A` at the start of the next tick: `gun_sound_tick` (`$131AE`) is the first call of `sub_1AC32` (`$1AC32`), which `main_loop` (`$1A996`) calls at `$1A9F6`, before `game_tick_objects` at `$1A9FE`. (`$1042C`/`$1059C` belong to the second loop `sub_10386`, entered only when `$3ED30` is set; it was not hit in normal play, checked with debugger breakpoints in R3-sound.) Any other type plays `$09` exactly 4 ticks after the shot, on channel slot 2 for types 68, 72 and others, slot 0 for types 69–71, 73 and 74. Confirmed in the emulator (R2-sound 2): a burst (body 1, barrel 0) fired at ticks 1, 5, then every 6, each sound at shot + 4; pistol shots came about every 19 ticks, sounds at + 4. Pending shot sounds are flushed at `$131D8`.
- **Two guns on one target:** when two members of the 2×2 block fire at the same monster, one of them often stops after 0–1 shots or never fires (pistol on member 2 beside a `tflame` on member 1; member 3's burst beside member 1's `tflame`; member 0's `tflame` when member 1's burst command came 1–3 ticks later). Seen in the emulator (R3-sound 1, volleys C/D, without party HP held).
  - **The member that stops has been shot by its neighbour.** In the 2×2 block, an east-column member (1 or 3) firing west shoots through the west-column member in its row ([combat.md](combat.md), friendly fire). Each `tmiss1` burst shot took 6 HP off member 0, which died 13–16 ticks in, went to script 3 (death) and stopped firing. A `tflame` from member 1 hit diagonal member 2 for 1–6 HP once the aim went slightly off-axis, and killed the pistol member after 111–115 ticks. The second attack command does not interfere: with party HP held at 999, both guns fired for the whole 150-tick window (`tflame` 74 and burst 25 shots, member 0 hit on every burst shot; `tflame` 74 and pistol 8 shots, the pistol about every 19 ticks). Confirmed in the emulator (R4-2, R4-6, `tools/retail_cases/R4_shadoworlds_mechanics_2.py`, `_6.py`).
- **The gun table** (`$1307A`, damage `$1316A`):

  | Body frame | Projectile | Barrel frame 2 | Barrel frame 0 | Damage with barrel 0 / 1 / 2 |
  |---|---|---|---|---|
  | 0 | `tflame` | `tflame1` (area) | burst | 6 / 12 / 15 |
  | 1 | `tmiss1` | `tgrenade` (area) | burst | 6 / 6 / 12 |
  | 2 | `tlaser` | `tlaser1` (area) | burst | 8 / 8 / 15 |
  | 3 | `tfraz` | `tfraz` (starts a frame later) | `tfraz1`, burst | 6 / 5 / 10 |
  | pistol | `tmissile` | — | — | 4 |

  Barrel frame 1 only changes damage. Removing the barrel mid-burst would read a `$FFFF` damage **[inferred]**.
- **Direct hits** (`tflame`, `tfraz`, `tfraz1`, `tlaser`, `tmiss1`, `tmissile`): damage `+0x1E − T[defence/10]`, with T the SL arrow table `0 0 1 1 2 3 4 5 5 6 7 0`, and no roll, XP or alert.
  - `tflame` and `tfraz1` do at least 1; the others nothing when ≤ 0.
  - **The pistol does 2 at defence 40–49, 1 at 50–59, nothing from 60.** Confirmed in the emulator (W5, `tools/retail_cases/W5.py`): 0 at defence 60, 2 at 45, 4 at 0.
  - Defence ≥ 120 reads past the table.
  - A non-burst `tflame` or `tfraz1` can hit the same blocker twice.
- **Area projectiles** (`tflame1`, `tgrenade`, `tlaser1`): sfx `$0D`, then the SL area effect with the mine callback (no element modifiers), party included.
- **Recharging:** `twcharge` (76, "WEAPON RECHARGE POINT") refills a battery, gun body or pistol to full. **Each of the 3 machines has one charge.** The first use refills to capacity and switches the machine to frame 7 with `+0x14` bit 3 set; later uses do nothing. Its `+0x1E`/`+0x1F` bytes are not touched. Confirmed in the emulator (W8, `tools/retail_cases/W8.py`).
- **Experience** (`$190CE`):
  - combat XP from swings, hits and shots;
  - thresholds 300, 800, 1200, 1600, 2000, 2400, 2800, 3200, 3600 (tech 400, 800 … 3600);
  - the same gains as SL.

  **The tech level never rises:** only the unreachable spell code adds tech XP.
- **Bones** weigh 1. The **altar** (41, "REGENESIS ROOM") only revives dead members from their bones. 3 altars, with 3, 3 and 1 uses; one is shown by a coin slot.
- **Weapons in the data:**

  | Item | Count | Notes |
  |---|---|---|
  | gun bodies | 11 | frames 0–3 |
  | barrels | 12 | frames 0–2 |
  | pistols | 3 | |
  | batteries | 11 | |
  | swords | 4 | |

  Some lie in file 01's unreachable starfield stash (2 pistols, a body, 2 barrels, a battery). Level 4's monsters carry bodies and barrels. The start level has a sword and a battery in chest 11236.

## Magic: present but unreachable
- All 15 spell handlers, the cast command, the cast scripts and the area-effect code survive.
- Casting needs module `+0x25` bit 6: only `tscroll` has it, and none is placed. `tbook` lost it; in SW it is a first-aid kit holding flasks.
- The SL spell modules are kept but unused, except `tlightin` (rewritten as a harmless flash, used for monster explosions).

## Party, light, consumables
- **Templates:** HACKER, SOLDIER, SCOUT, MERC, with exactly SL's numbers. Character creation exists (`$1D1F4`, changed) **[unreviewed]**.
- **Metabolism:** food only. The water countdown is gone, so water stays 70. Regeneration every 700 ticks (100 asleep) still needs food > 0 and raises strength, or HP once strength is full.
- **Consumables** (`$12350`) **[unreviewed]**:
  - flasks by frame: 1 food +20, 2 HP +20, 3 strength +12 for 1300 ticks, 4 strength +6, ≥ 5 food +40;
  - food adds its `+0x1E`;
  - no water, armour or FORCE potions;
  - fountains (black wall screens) do nothing when examined.
- **Head lamp** (new):
  - **Toggle:** holding the panel button over 30 interrupt calls (SL's torch hold, ≈ 0.6 s) toggles ctrl `+0x2A` bit 7, only with a charged battery in the inventory. The button is the panel figure's head.
  - **Panel figure:** head = examine cursor (mode `$A`), left arm = attack/use (mode 6), right arm = walk (mode 2), legs = mode 4. Mode table `$C32E`.
  - **Battery use:** one charge every 128 ticks; when none is left the lamp goes off.
  - **Light:** it lights cells around a beam point `+0xA2`. The area depends on the beam's distance d from the member that owns it, d = max(|dx|, |dy|) + min(|dx|, |dy|)/4 (the beam cell's integer position against the member's exact position; `light_member` `$D006`–`$D030`):

    | d (cells) | Lit |
    |---|---|
    | < 2 | the beam cell only, bright (`$D15E`) |
    | 2–3 | the beam cell bright, its 8 neighbours dim (spread `$0A`, `$D17C`) |
    | 3–4 | a 3×3 block, dim (`$DF9C` with `$0A`) |
    | ≥ 4 | a radius-2 diamond of 13 cells, dim (`$DF9C` with `$14`) |

    A dim spread raises each cell one step (dark to dim, dim to bright), and walls cut it like any other light. The light itself has no range limit: a poked beam point at d = 10 still lit the full diamond. In play the beam point stays within the leader's visible set (see Beam aim), so d stays within about 6–7. So the beam must be at least 2 cells from the member to light more than its own cell. Confirmed in the emulator (R1-3, `tools/retail_cases/R1_shadoworlds_mechanics_3.py`).
  - **Beam aim:** ctrl `+0xA6` is the map cell under the mouse pointer while the cursor is in examine or attack/use mode (handlers `$C3A8`/`$C534` → `$DE30`), even with the lamp off. An idle leader's beam point takes it the same tick and the visor turns toward it (`$DE50`). In walk mode and while the leader walks the beam stays put; it does not follow the walk target or the facing. Switching the lamp on starts the beam on the member's own cell (`$C108`–`$C136`). Confirmed in the emulator (W7, `tools/retail_cases/W4_W7.py`).
    - **Only visible cells.** Both handlers turn the pointer into a cell (`sub_e666` at `$C3CA`, carry set = off the map) and test bit 7 of the cell's `map_slots` byte (light-plane cell + [`$3E438`], `$C3DA`–`$C3E6` and `$C560`–`$C57C`); when it is clear they skip the call at `$C3EA` to `beam_set_target` (`$DE30`). That bit is the SL visibility set (party.md): LOS from the leader's cell, cut by walls and closed doors, up to about 6 cells. So the beam can't light anything behind a closed door or wall. Confirmed in the emulator (R2-2, R2-6, `tools/retail_cases/R2_shadoworlds_mechanics_2.py`, `_6.py`): pointer sweeps over the whole view (about 1300 points) never put `+0xA6` on a cell outside the visible set. With door 10598 shut, 10 cells were reachable, none past the door; once lever 10628 opened it, the rows behind it became visible and reachable.
  - **Non-leaders** aim at the cell of their ctrl `+4` target object while they hold an attack order (record `+0x15` bit 4, set by the attack command; `$DF52`–`$DF84`). The beam follows the target's cell every tick and lights it. Without an attack order the beam stays where it last was, which is the member's own cell from lamp-on. A walking leader, or one outside examine and attack/use modes, uses the same rule. Confirmed in the emulator (R1-4, `tools/retail_cases/R1_shadoworlds_mechanics_4.py`): the beam tracked a monster 20–30 cells away and raised its cell from dim to bright.
- **Torches** still burn and light, but are no longer weapons. 20 placed; each level-4 side-room chest holds one.
- **Visor overlay:** each member owns a type-63 `tvisor` record that follows its position, facing and frame every tick. It is drawn unshaded unless the member's cell is dark and neither a flash nor the head lamp is on **[inferred: the helmet glow]**.
- **Light strips** (`tstrip`, 62) are lit emitters (`$24`) shown and hidden by gates (24 targets). `tnumbers` (75) is a wall marker; `tpipes` (77) is solid furniture.

## Interaction and puzzles
- **Unchanged code:** gates and events (including the latch, the every-pass revert and the brick's next-gate re-arm bug), `tfswitch`, `tlswitch`, `tpit`, `tdoor`, `tnsdoor`, `destroy`, `tkey` (9 icons), coins, food, `ttree`.
- **Sounds changed:** the main program's effect ids (api `$EE` table `$2CCE8`) differ from SL's; the SW variant table `$2CD90` also differs from SL's.
  - wall removal (brick, slot, lock) `$0C` (SL: brick `$09`, slot `$0A`, lock `$01`);
  - exit step (teleporter) `$13`, requested once for each member it moves, all in the same tick (return address `$53D46` = `ttele`+`$282`; R4-sound 1);
  - on arrival, `tsdoor` (+`$1D2`, return `$5477E`) and `tnsdoor` (+`$CE`, return `$54F4C`) request `$00` in the first mute ticks (on level 11 at mute ticks +3 and +12, twice each); the post-transit mute drops them. The module table `module_ptrs` `$1B5C0` is indexed by type × 4, type 0 first (`$11A6`–`$11AE`);
  - level-up `$1C` = sample 13 on slot 2;
  - typed text box `$0B`, once per character (`$2C14`).
  - no footstep sound (SW has no anim-event-3 test; SL's is at `$FEE8`) and no throw sound.
- **The code-14 lock still plays the ending:** the boss `talien3` 11163 (999 HP, defence 90, file 11) carries the code-14 key 11169 for lock 11158.
  - **The ending routine:** the main loop (`$1AAA0`) tests `game_running` bit 7; when it is clear it jumps to `$1904A`. That routine loads `end.dat` (name at `$1909A`) through `$5188` into the buffer at (`$3E698`), plays it with `$18D4A` and then loops forever (`bra.s *` at `$19098`). `$18D4A` sits in a `dc` block of the listing and is not disassembled.
- **Show on a freed record:** `event_show` (`$33FC`–`$3424`) has SL's unguarded `tst.w (a0); bpl; not.w (a0)` with no `$FFFF` check, and its target lookup `sub_34B0` (`$34B0`–`$34C8`) takes the first id match with no type test. So a show event on a freed record (a consumed item or a dead monster) revives it as type 0, as in SL. Code read only.
  - **Not reachable in retail SW.** The only gates (show, or hide with a revert) that show a killable or consumable target are file 03's gates at byte offsets 570 and 584 of the gate list (lever 10509 → `monster4` 10504 and 10506). Both are mode 0. `gate_fire` (`$3588`) sets mode bit 1 and returns at once if it was already set (`$3592`–`$3598`); only `gate_revert`, which needs mode bit 0, clears it. The gate list is one in-memory copy (`cur_gate_list` set at `$42B2`), so the fired bit survives level changes and each gate fires once per game, at the first "on", while both monsters are still hidden and alive. The other show targets (barrel 10383, stock 10384, chest 11086, the altar, the strips, the teleporters) are never consumed or killed. Confirmed in the emulator (R4-3, `tools/retail_cases/R4_shadoworlds_mechanics_3.py`): both monsters killed, the party left the plate and came back, the lever cycled off and on 3 times; 10506 stayed type −1 and 10504's slot was reused.
- **Signs** blink: a show starts the blink, a hide only blanks the screen.
- **Sliding doors** slide in 8 frames, one per tick (SL 4 frames every 3rd tick).
- **Portcullis doors** (`tnsdoor`, code identical to SL's): an "on" opens frames 0→3 and an "off" closes 3→0, one frame per door tick (every 3rd game tick). The tick stops at frame & 3 = 0 or 3 (`+$140`–`+$154`) and blocks the edge only at frame 0 (`+$128`–`+$13E`), so frame 3 is open.
  - **A gate's revert undoes a direct "on".** While lever 10628 is off, its gate 9 (revert-on-release, mode 1) queues the inverse "off" (action 5) for door 10598 on every evaluation (`$355C`–`$3566` → `gate_revert` `$361A`). An "on" queued directly for the door opens it (frame 3 after 9 ticks), and the next "off" closes it again (frame 0 after 18 ticks, `+0x14` = `$20`). With gate 9's mode cleared, the same "on" opened the door and it stayed open. Confirmed in the emulator (R3-1, `tools/retail_cases/R3_shadoworlds_mechanics_1.py`).
- **Teleporters** animate in 3 frames.
- **Specimen tubes** (`tcolumn` frames 9–11) animate; other furniture is never ticked.
- **Stasis pods** (`teggs`, 78; solid, ignored by pits and teleporters).
  - **Hatching:** a pod hatches after its cell has been **lit, bright or dim, for 10 consecutive pod ticks** (20 game ticks); darkness resets the count (pod `+0x2A`). The hatching frames 3,3,4,3,4,…,4 take 13 pod ticks (26 game ticks). Then the pod plays sfx 3, shows the empty frame 5 and spawns the alien, 46 game ticks after the cell was first lit. Unlit pods only wobble (frames 0-1-2-1). Confirmed in the emulator (R1-3).
  - **The alien:** `$181BC` (api `$2C`) spawns a type-58 alien at (x − `$40`, y + `$40`): HP 40, attack 3, `+0x07` = 0, whole-level territory. It never fires, but it fights in melee.
  - **Alien melee:** damage class `+0x23` = 0 (0–2), attack `+0x24` = 3, so to-hit is 50 + 6 + 25 = 81 % against armour 0. `+0x25` = `$99` (aggression 9, no melee cooldown) and period `+0x10` = 0 (AI every tick), so it strikes every 5 ticks. Measured: 1 or 2 HP per damaging blow (82 and 76 of 159 blows in 1500 ticks), gaps of 5 ticks, or 10/15/20 after misses and 0-damage hits; about 0.16 HP per tick, so a default member dies in about 10 s. It stays in state 7 on its first target. Confirmed in the emulator (R2-4, `tools/retail_cases/R2_shadoworlds_mechanics_4.py`).
  - **Late first scan:** it spawns with scan counter `+0x2A` = 0 and state countdown `+0x28` = 0 (`$18252`, `$1825A`). Its first walk can last up to 255 steps until it is blocked. Its first look tick wraps the scan counter to 255 (`$177BC`), so the first scan comes after 256 look ticks. Look is picked on 4 of 16 decisions (table `$17B90`) and counts 3 ticks each (`$177B0`–`$177C0`), so that is about 1400–1900 game ticks after hatching. Later scans come every 4 look ticks (reload `$17F6A`). Its HP low byte goes into `+0x2E`, so it has no hurt-reaction aggro either.
    - A party **in the pod room** is met first by a walk bump, 290–500 ticks after hatching (5 runs), and the first blow lands 5–15 ticks later.
    - A party **behind the opened door** (4 or more cells away) is acquired only by scans, 1360–1900 ticks after hatching. The first blow lands about 1600–2600 ticks after hatching, because the straight chase is often blocked and drops back to look (3 runs, 12 aliens).
    - Confirmed in the emulator (R3-3, `tools/retail_cases/R3_shadoworlds_mechanics_3.py`; R2-4b).
  - Hatching by the head-lamp beam and the alien are confirmed in the emulator (W4, `tools/retail_cases/W4_W7.py`, `W4b.py`; it fired nothing in 600 ticks). In W4 the beam on the leader's own cell, or 1–2 cells from the leader, did not hatch a neighbouring pod in 300 ticks: at d < 2 only the beam cell itself is lit (see Head lamp).
  - **Where:** 26 pods (file 05 ×4, 06 ×10, 11 ×12). Light (a lamp, the head-lamp beam, a strip) wakes them.

### The hub teleporter (file 04)
This is the user's "modular teleporter": four plates, three switch rooms.
- **The pad:** floor plates 10522–10525 at (61.5, 23.5 / 25.5 / 27.5 / 29.5). They are **not** inputs of the teleporter gates; each only lights a strip beside it.
- **Three side rooms**, each behind a lifting door with a card reader, holding a wall brick (the switch), a plaque and a chest:

  | Room | Reader (code) | Brick | Plaque | Key for the reader | Destination |
  |---|---|---|---|---|---|
  | x 61–62 | 10554 (2) | 10546 | JUNGLE | 11010, in chest 11011 on file 07 | level 7 (file 08) |
  | x 58–59 | 10553 (1) | 10547 | ICE | 10839, in chest 10511 on file 03 | level 6 (file 07) |
  | x 55–56 | 10556 (0) | 10548 | DESERT | 10838, on the floor of file 06 | level 9 (file 10) |

- **Wiring:**
  - a reader opens its door 16 ticks after the key is used (keys are consumed);
  - each brick (self-reset after 1 tick) feeds four gates that **show its own four hidden teleporters, one per plate, after 240 ticks**, with revert-on-release.
- **The destination is whichever brick was pulled.** Anyone on the plates when they appear should be sent there **[inferred]**; in one run only a member walking on was sent (open: "Which members a shown teleporter takes").
  - **Sequence:** brick on at T → the gate is latched, show queued → the show runs at T+241 and releases the latch, and the released gate queues the hide → T+242: members on the plates enter phase 1, and the hide is deferred → T+243: the pad hides itself and sends everyone in phase 1.
  - **Every elevator** (delay 3) works the same way: shown at T+25, sent at T+27.
  - **The elevator door** closes and reopens on its own. Measured on file 04 (elevator brick 10583, door 10582): the close fires at T+17, the door is shut at T+26 and at once takes the revert's "open". It reopens from T+29 and is fully open at T+35, behind the "Please Wait" box. The jump happens in the 1–2 ticks the door is shut. The revert-on-release open is re-queued on every pass; the door takes it as soon as its close animation ends. Confirmed in the emulator (W1, `tools/retail_cases/W1.py`).
  - **Re-pulling** a brick during the 240-tick wait does nothing (the gate is latched).
  - **If two sets appear on a plate at the same tick,** the later-indexed teleporter sends the member: DESERT beats JUNGLE, and ICE never gets to scan.
- **Implied progression [inferred]:** key 1 (file 03) → ICE → file 07 holds key 2 → JUNGLE → file 08; key 0 (file 06) → DESERT → file 10.

## Needs an emulator (and how to see it by playing)

| Question | In play |
|---|---|
| File 03 baseline work | With every monster hidden on file 03, the work per tick sits at about 868 or about 952 PAL lines (3 or 4 frames) and switches between them with no input (see Pacing). Which routine costs the extra ~85 lines? (tried in round 4: leader, view, facing, debugger mode, object-table occupancy, `light_dirty` and the globals/ctrl blocks ruled out (R4-5, R4-7, R4-8); next step: in one run, take a PC profile during a 952 window and during an 868 window and diff them, and identify the RAM at `$3E5C9`–`$3E5F8` and `$3E646`–`$3E689`, below the saved-state block, which changed when the level dropped (a sound or replay channel state is one candidate)) |
| `tflame` sparing the member in front | In the 2×2 block, member 1's `tflame` hit diagonal member 2 rather than member 0 directly in front of it (R4-2 g5, R4-6). Does the `tflame` spawn offset or the off-axis 8-way aim spare the member in front? A hit trace of the projectile's collision test would show it. |
| Which members a shown teleporter takes | With the teleporter shown under three standing members and member 3 walking onto it from the next cell, only member 3 was sent (to level 11, with no level change). The three standing members were not moved, even after two re-shows, and the party stayed split (R4-sound 2). Which members does a shown SW teleporter take, and when? |
