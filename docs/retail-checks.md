# Retail checks: results

Questions the static analysis couldn't settle, and how each was answered. Every answer is folded into the doc named in the last column; this page is the index. Questions still open live in each doc's "Needs an emulator" (or "Open") section.

- **How they were answered.** Unless noted, by an automated test case on the Amiga SKR version (canon), one per ID or group in `tools/retail_cases/`. A few came from the user's play (DOS) or from longplays; those were re-checked on the Amiga where possible.
- **Running a case** (headless FS-UAE under Xvfb, Kickstart from `reference/rom/`):
  - `tools/testmap.py` builds a replacement level 1, from scratch or from a retail level (`Level.from_retail(n)`): map walls, objects, gates and the start cell. It patches them onto a copy of disk 2.
  - `tools/amiga_emu.py` boots to a quick-start game in about 20 s (warp mode). It reads and writes chip RAM while the game runs, queues party commands as the UI builds them (take, operate, use, throw, put, cast, walk), moves the game pointer, takes screenshots and drives the UAE debugger.
  - `.venv/bin/python tools/retail_run.py tools/retail_cases/<ID>.py --slot N` runs one case; `tools/retail_cases/SELFTEST.py` checks the harness itself.
  - Shadoworlds: `tools/sw_amiga_emu.py run WORK tools/retail_cases/<ID>.py --slot N` (M5 original disks).
- **Tick rate.** A stock A500 runs about 11.5–12.2 game ticks per second in normal play (16.7 at most, on a near-empty screen). Seconds below use that rate.
- **Levels** are 1-based as in the docs; coordinates are map cells (x, y).

## Timing
| ID | Question | Result | Doc |
|---|---|---|---|
| ~~T1~~ | ~~How long does LIGHT last?~~ | **Confirmed:** full brightness for 2240 ticks at magic level 0 (≈ 3.1 min), 2560 at 1–2. The release comes 24 ticks after the command, then the light rises 8 per tick; the duration counts only after the rise, then it fades 2 per tick. | magic |
| ~~T2~~ | ~~How long does FREEZE hold a monster?~~ | **Confirmed:** 170 ticks at magic level < 4 and 220 at 4–7, plus the monster's normal step gap. The UI refuses FREEZE below level 4, so in play it is 220 (≈ 18 s). | magic |
| ~~T3~~ | ~~How long does a carried torch burn?~~ | **Confirmed:** a fresh 36-fuel torch goes out 3220 ± 8 ticks after pick-up (≈ 4.4 min), one fuel step every 92 ticks. A torch on a wall never burns. | party |
| ~~T4~~ | ~~How fast do food and water drop?~~ | **Confirmed:** one food point every 600 ticks and one water point every 500. A full bar of 70 lasts ≈ 57–60 min (food) and ≈ 48–50 min (water). | party |
| ~~T5~~ | ~~How long are day, dusk, night and dawn on level 1?~~ | **Confirmed:** 16250 / 60 / 16250 / 60 ticks (≈ 23 min, 5 s, 23 min, 5 s). A new game starts at the start of day. A dungeon ignores the phase. | party |
| ~~T6~~ | ~~How long from click to spell?~~ | **Confirmed:** FIREBALL 18 ticks, HEAL and LIGHT 24, MINE and LIGHTENING 12, counted from the tick that takes the command; a real click may add one tick. | magic |
| ~~T7~~ | ~~Sword swing vs punch: which repeats faster?~~ | **Confirmed:** sword every 16 ticks (blow at +11), punch every 14 (blow at +3), against a monster in melee. | combat |
| ~~T8~~ | ~~How fast do the party and monsters walk?~~ | **Confirmed:** a member takes 8 ticks per cell, diagonals included, plus 1 tick per 45° turn. A monster takes 16 × (tick period + 1) ticks per cell (16, 32 or 48), at best half the party's speed. | movement |
| ~~T9~~ | ~~**Shadoworlds** hub: switch to teleporter flash.~~ | **Confirmed (Amiga M5):** ≈ 19.5 s, so the plaques' "20 SECONDS" hold on a stock A500. The game runs 4 frames per tick there (≈ 12.5 ticks/s); the 3-frame cap isn't reached. | shadoworlds-mechanics |

## Monsters
| ID | Question | Result | Doc |
|---|---|---|---|
| ~~M1~~ | ~~Lure a light-sensitive monster into darkness.~~ | **Partly.** DOS (user): an Anubis held by torchlight stayed in the light. Amiga: it holds only statistically. Each chase step into the dark passes about 1 time in 8, and one Anubis got out after 21 refusals (≈ 800 ticks), then attacked at half strength. Wandering never crosses. | movement |
| ~~M2~~ | ~~Retreat into a one-cell corridor from `monster1` or `monster4`.~~ | **Confirmed:** both stopped at the opening, in a blocked-step and look loop, for 1200 ticks with the party in plain sight; a `monster7` walked in. | movement |
| ~~M3~~ | ~~Let a chasing monster bump into a column, table or monster.~~ | **Confirmed:** it gives up at once (chase → look), re-acquires the party 6–16 ticks later, and gets round only by wandering. | monsters |
| ~~M4~~ | ~~Lead a monster away from its area.~~ | **Confirmed** (DOS, user; Amiga): it drops a target that leaves its box and never crosses the edge. A ranged Anubis neither chases nor fires at a party outside its box. | monsters |
| ~~M5~~ | ~~Break line of sight around a corner.~~ | **Confirmed:** it walks straight on in its last direction for exactly 127 steps, past the corner. | monsters |
| ~~M6~~ | ~~Kill a frozen monster.~~ | **Confirmed:** it stays standing at 0 HP until the freeze ends, then dies. | monsters |
| ~~M7~~ | ~~Do monsters grunt unprovoked?~~ | **Partly:** only monsters that appear after the level has settled (shown by a gate), about half of them. Monsters present at level entry take their first tick while sound is muted. | monsters, sound |
| ~~M8~~ | ~~Walk into a wandering monster.~~ | **Partly:** it turns on the member (chase, then melee on its next AI tick). The write to the member's script is real but harmless on a bump. | monsters, combat |
| ~~M9~~ | ~~Stand beside a big monster facing a wall.~~ | **Confirmed:** with a wall stub at the cell edge it swings at nothing every 20 ticks while it faces the wall, or leaves melee (E5). | monsters |
| ~~M10~~ | ~~Lure `monster4` over an open pit.~~ | **Confirmed:** `monster4` crossed its pit; `monster7` fell, landed with 0 HP and died. | interaction |
| ~~M11~~ | ~~Do monsters' sounds get quieter with distance?~~ | **Answered (longplays):** no falloff; off-screen monsters seemingly not heard. | sound |
| ~~M12~~ | ~~Fight the Lyncher at range.~~ | **Confirmed** (longplays; Amiga): volleys of three balls in one tick, about every 55 ticks (≈ 4.5 s), side balls at −8.6° and +7.5°. | monsters |

## Combat
| ID | Question | Result | Doc |
|---|---|---|---|
| ~~C1~~ | ~~Attack a monster that hasn't noticed you.~~ | **Partly:** the approach bump puts the monster in melee before the first blow lands, so the first swing plays in full. The cut is real for blows on a monster not in melee (e.g. outside its territory): the blow still counts, then the member re-approaches. That gives a sword every 19 ticks and fists every 7. | combat |
| ~~C2~~ | ~~Attack in a corridor or diagonally.~~ | **Seen in play (user, DOS):** members often swing at air or sidestep. **Not reproduced on the Amiga:** diagonal, corridor, wandering and already-fighting monsters, big and small; every blow at 99 % to-hit landed; also not with swords, with four members pushing in, or against an untargetable monster, and the DOS melee code is a 1:1 port (R1_combat_4/6). Cause open. Not to be reproduced (design.md). | combat |
| ~~C3~~ | ~~Order an attack on the farther of two monsters.~~ | **Confirmed** (Amiga): every blow lands on the nearer one; the farther one is never touched. | combat |
| ~~C4~~ | ~~Try to kill a rat.~~ | **Confirmed** (user; Amiga): the attack cursor never offers a rat, a forced attack doesn't swing, the bow doesn't fire. | combat |
| ~~C5~~ | ~~Small hits with the FORCE bar full.~~ | **Confirmed:** FORCE absorbs `min(d/2 + 1, FORCE)`: 1 and 2 cost no HP, 3 costs 1 HP, 20 costs 9. | combat |
| ~~C6~~ | ~~Get hit with the inventory open.~~ | **Refuted:** HP drops by the damage once, as in the view. The sheet shows no damage number; its bars catch up within a second. | combat |
| ~~C7~~ | ~~Equal fall damage.~~ | **Not testable:** members land on different ticks. | combat |
| ~~C8~~ | ~~Let the controlled character die.~~ | **Refuted on the Amiga:** the dead member stays leader; nothing responds until another portrait is clicked. DOSBox showed DOS also keeps the dead leader (R2_party_5); the user's report that DOS passes control at once is unexplained. | party, combat |
| ~~C9~~ | ~~Attack with a lit torch.~~ | **Partly:** 8 damage only at full fuel; damage scales with fuel (≈ 4 at half). Blows also wear 1 fuel in 4, as the code says (R1_balance_1: 35 in 147); C9's 1 in 7 counted fuel-change events, not points. | combat |
| ~~C10~~ | ~~Shoot with the bow.~~ | **Confirmed:** 1–3 charges per shot (8/12/16 damage), the last clamped, and it stops at 1 for good. | combat |
| ~~C11~~ | ~~Lose the last member.~~ | **Confirmed** (user; Amiga): 39 more ticks, then "YOU HAVE FAILED IN YOUR QUEST", then only "load saved game". | combat |
| ~~C12~~ | ~~Resurrect a member at an altar.~~ | **Confirmed:** it appears at the bone carrier's spot in front of the altar. | combat |
| ~~C13~~ | ~~DOS melee damage against strong enemies.~~ | **Explained:** a DOS-only bug makes every party melee hit against defence ≥ 31 deal exactly 1. | combat |

## Magic
| ID | Question | Result | Doc |
|---|---|---|---|
| ~~S1~~ | ~~A FREEZE scroll for a caster below magic level 4.~~ | **Confirmed:** blank icon, the click does nothing and costs nothing. Quick-start levels are 2/1/2/2. | magic |
| ~~S2~~ | ~~FIREBALL forward past a front-row member.~~ | **Confirmed, severe:** it bursts on the caster's spot; every member takes the full blast (57 at level 2), which wipes a fresh party. | magic |
| ~~S3~~ | ~~HEAL during a death animation.~~ | **Refuted as asked:** the death goes on (inventory dropped), but the member revives on the next tick through the bones' revival path. The animation lasts only ~10 ticks, so HEAL must already be running. | magic, combat |
| ~~S4~~ | ~~Start a FIREBALL and drop the scroll.~~ | **Confirmed:** nothing is cast or spent. A scroll swapped into the hand doesn't matter: the stored one is cast. | magic |
| ~~S5~~ | ~~Walk over your own MINE.~~ | **Confirmed:** it explodes on the party (162 to the walker, 42 to the others two cells away). | magic |
| ~~S6~~ | ~~POISON CLOUD on the party and on undead.~~ | **Confirmed:** it kills the party's front row; mummies, `monster7` and the Lyncher take nothing. | magic |
| ~~S7~~ | ~~DARKNESS on a member with a lit torch.~~ | **Confirmed:** only that member's torch goes out. | magic |
| ~~S8~~ | ~~WATERBALL vs FIREBALL on a fire monster.~~ | **Confirmed:** exactly 30 less; no element modifier. | magic |
| ~~S9~~ | ~~LIGHTENING behind a wall corner.~~ | **Refuted:** the cast click needs a visible cell, and a click on a wall face picks the floor in front of it. The spell itself has no line-of-sight test. | magic |
| ~~S10~~ | ~~FIREBALL into a teleporter.~~ | **Confirmed:** it reappears at the destination after 22 ticks and flies on. | magic |
| ~~S11~~ | ~~Caster's facing after a spell.~~ | **Partly:** HEAL, LIGHT, MINE end facing down-left (5); FIREBALL ends facing the cast direction rounded to a cardinal. | magic |
| ~~S12~~ | ~~LIGHT dims gradually (seen in DOS)?~~ | **Refuted on the Amiga:** constant for the whole duration, then a 2-per-tick fade; a recast restores full light. Levels ≥ 18 read past the tables (18: no light; 20: weak and very long), which fits the DOS report. | magic |

## Party, light, inventory
| ID | Question | Result | Doc |
|---|---|---|---|
| ~~P1~~ | ~~Light around a held torch in the dark.~~ | **Confirmed:** 21 bright cells (5×5 without corners) plus 16 dim; less at low fuel. | party |
| ~~P2~~ | ~~Hold the attack button with a torch.~~ | **Confirmed:** after ≈ 0.6 s it lights or goes out with a short fade. | party |
| ~~P3~~ | ~~Lit torch in a carried chest.~~ | **Partly:** in play it can't happen; putting a lit torch in a chest puts it out. Forced by RAM, the light lags. | party |
| ~~P4~~ | ~~Put a hurt member to sleep.~~ | **Confirmed:** heals 7× faster, hungers and thirsts 10× faster; a panel button wakes it, leaving the inventory doesn't. | party |
| ~~P5~~ | ~~Character creation bars.~~ | **Partly:** the bars can't be moved; only '?' re-rolls all four with a new total of 125–175. | party |
| ~~P6~~ | ~~Send one member down stairs alone.~~ | **Confirmed:** the view stays with the others; clicking its portrait switches level and freezes them. | party |
| ~~P7~~ | ~~Leave a dead member's bones, take the others down.~~ | **Confirmed:** the level doesn't change; leadership falls to the dead member until a living portrait is clicked. | party |
| ~~P8~~ | ~~Read a sign in the dark.~~ | **Confirmed:** the box is solid black. | party |
| ~~P9~~ | ~~Open door across save and load.~~ | **Confirmed:** still open; edges rebuilt from the saved door. | party |
| ~~P10~~ | ~~Plate pressed on the step that leaves the level.~~ | **Confirmed:** the effect is lost; one tick earlier is safe. | logic |
| ~~P11~~ | ~~Formation editor: drop a marker on another member.~~ | **Confirmed:** the bug is real; one member ends up in neither grid. | party |
| ~~P12~~ | ~~Keys H, F, Esc, F1–F5, Help.~~ | **Partly:** H pauses, F toggles footsteps, Esc switches the portrait layout, F1–F5 pick presets. Help (host End in FS-UAE) cuts the wait after a load: 1.76 s against 31.6 s (R1_party_5). | party |
| ~~P13~~ | ~~Formation presets.~~ | **Confirmed:** single file, 2×2, line abreast, two pairs (only the leader's pair moves), wide square; markers 0.5 cell apart. | party |
| ~~P14~~ | ~~Right-click to close the inventory holding an item.~~ | **Confirmed:** it lands at the feet of the member it came from. | interaction |
| ~~P15~~ | ~~Hold the FORCE button.~~ | **Confirmed:** once per frame while held, to the FORCE cap; a spent scroll recharges the other way. | interaction |
| ~~P16~~ | ~~Other members' hand boxes.~~ | **Confirmed:** shown within ¾ cell in x and 1 cell in y (inclusive), updated only on a redraw. | interaction |
| ~~P17~~ | ~~Click while falling into a pit.~~ | **Confirmed:** ignored. | party |
| ~~P18~~ | ~~Two sounds at once.~~ | **Refuted:** both play; effects alternate between channel pairs. | sound |
| ~~P19~~ | ~~A door right after another sound.~~ | **Confirmed:** silent if any effect came within 9 frames, so doors opened by a plate or lever are silent. | sound |

## Objects and puzzles
| ID | Question | Result | Doc |
|---|---|---|---|
| ~~O1~~ | ~~Throw across a visible teleporter.~~ | **Confirmed:** caught, reappears ≈ 2 s later at the other end and keeps flying. | interaction |
| ~~O2~~ | ~~Throw over a pit, onto stairs.~~ | **Confirmed:** across the pit; stops dead at stairs. An item whose flight ends on a pit falls in. | movement |
| ~~O3~~ | ~~Level 8 "firegod" torch puzzle.~~ | **Confirmed:** the teleporter shows for 9 ticks; a lit torch through it closes the pits. | interaction |
| ~~O4~~ | ~~Level 10 ambush plates.~~ | **Partly:** three members do nothing, four trigger it, but each plate opens only its own teleporter (one key each). | interaction |
| ~~O5~~ | ~~Level 9 plate: on, off, on again.~~ | **Confirmed:** the walls open the first time only. | interaction |
| ~~O6~~ | ~~Level 8 "3 COINS".~~ | **Confirmed:** the doors open as the third coin's teleporter flashes, ≈ 12 ticks before the coin arrives. | interaction |
| ~~O7~~ | ~~Level 8 "STAND THE SACRIFICE HERE".~~ | **Confirmed:** one member with an empty inventory; a coin spoils it. | interaction |
| ~~O8~~ | ~~Wrong key, wrong coin.~~ | **Confirmed:** nothing happens and the item is kept; the right item later still works. | interaction |
| ~~O9~~ | ~~Level 4 "BREAD - 2 COPPER".~~ | **Confirmed:** it takes 3 copper. | interaction |
| ~~O10~~ | ~~Restore two items at one altar.~~ | **Confirmed:** the first is restored and the altar goes dark; the second does nothing. | interaction |
| ~~O11~~ | ~~Take an item behind a table.~~ | **Confirmed:** the member stops at the furniture without it. | interaction |
| ~~O12~~ | ~~Torch in hand on a lock.~~ | **Confirmed:** the lock can't be selected. | interaction |
| ~~O13~~ | ~~Throw onto a teleporter with the take cursor on it.~~ | **Partly:** the item can skip the transit pause; it sticks in mid-air when the teleporter's hide is timed just after phase 1 (R1_interaction_2). | interaction |
| ~~O14~~ | ~~Sword click on chest contents.~~ | **Refuted:** nothing; the content boxes work only with a chest or book in hand. | interaction |
| ~~O15~~ | ~~Remove an item from a weight plate from the next cell.~~ | **Partly:** the plate stays pressed if the taker never overlaps it, but a normal take nearly always does. | movement |
| ~~O16~~ | ~~Level 13: the code-14 lock.~~ | **Confirmed** (DOS, user; Amiga): the ending plays. | party |
| ~~O17~~ | ~~Level 1 shortcut plate.~~ | **Confirmed** (DOS, user; Amiga): one ration shows the teleporter and the chest. | logic |
| ~~O18~~ | ~~Level 4 hidden brick (32.5, 0).~~ | **Works on the Amiga;** broken in every DOS copy: DOS's `TDESTROY.OVR` lost the jump that picks the wall edge, so no north-edge secret wall ever opens on DOS (objects.md, logic.md). | logic |

## Shadoworlds (Amiga M5)
| ID | Question | Result | Doc |
|---|---|---|---|
| ~~W1~~ | ~~Elevator door.~~ | **Partly:** it closes, the party jumps while it is shut, then it reopens. | shadoworlds-mechanics |
| ~~W2~~ | ~~Harmless roamers.~~ | **Partly:** all react on their first tick, but only those with a clear path of a few cells reach the party. | shadoworlds-mechanics |
| ~~W3~~ | ~~Shooting monsters.~~ | **Confirmed:** they creep in and fire every ≈ 6 s; non-shooters run straight in. | shadoworlds-mechanics |
| ~~W4~~ | ~~Head lamp on a stasis pod.~~ | **Partly:** it hatches a small alien that never shoots. Later runs: it hatches after 10 consecutive lit pod ticks, and the beam lights a diamond set by its distance (R1-3). | shadoworlds-mechanics |
| ~~W5~~ | ~~Burst barrel; pistol vs defence 60.~~ | **Confirmed:** a rapid burst; the pistol does 0 at defence 60. | shadoworlds-mechanics |
| ~~W6~~ | ~~Walk order while firing.~~ | **Refuted:** the volley goes on; the member walks only after it ends. | shadoworlds-mechanics |
| ~~W7~~ | ~~What does the head lamp follow?~~ | **Answered:** the pointer, in the examine and attack/use cursor modes only. | shadoworlds-mechanics |
| ~~W8~~ | ~~A recharge point twice.~~ | **Confirmed:** it works once. | shadoworlds-mechanics |
| ~~W9~~ | ~~Which levels darken?~~ | **Confirmed:** only files 08–10. | shadoworlds-mechanics |

## Emulator only
| ID | Question | Result | Doc |
|---|---|---|---|
| ~~E1~~ | ~~RNG seeding.~~ | **Partly:** one fixed seed (`$89ABCDEF`) at power-on and nothing else, so fresh boots replay identically. Restoring from a save is read from the code, not run. | monsters |
| ~~E2~~ | ~~Real ticks per second on an A500.~~ | **Measured:** 16.7 on a near-empty screen, ≈ 12 in dungeons, 11.5 outdoors (10.2–10.5 walking). Each view scroll stops the game for ≈ 1.9 s, so a walk that scrolls averages 7.6–8.3. | party |
| ~~E3~~ | ~~Do monster trigger-avoid bits change at runtime?~~ | **No.** | movement |
| ~~E4~~ | ~~`monster7` script 6 past its end.~~ | **Crashes the game** (Guru `#0000000B`); reachable by a hit-and-run during its volley. | monsters, movement |
| ~~E5~~ | ~~Reach probe with a stale reach against a wall.~~ | **Confirmed:** the swing at nothing of M9. | monsters |
| ~~E6~~ | ~~Thrown item from slot 7 / last tick over a pit.~~ | **Confirmed:** both behave like the other slots. | movement |
| ~~E7~~ | ~~Revert-on-release flooding the event queue on level 10.~~ | **Confirmed:** 34 of 48 entries busy most of the time; no event lost in practice. (E7's setup left the copied objects off-level; R1_logic_2 repeated it with live objects and measured the same 34.) | logic |
| ~~E8~~ | ~~Teleporter-frozen thrown item across a level change.~~ | **Confirmed:** its slot survives and flies whatever object takes the record next. | party |

## Follow-up rounds
The answers above raised new questions, which were ground out in four more rounds (one agent per doc and round, each followed by a merge into the doc). The cases are `tools/retail_cases/R<round>_<doc>_<n>.py`, about 160 in all; their evidence is under `assets/analysis/skr/checks/R<round>-<doc>/`. Each finding lives in its doc, not here.

- **Still open:** each round answered nearly everything it took on but raised about as many finer questions, so the loop was stopped after round 4 with about 25 left. They are in the docs' "Needs an emulator" and "Open" sections. Most are corner cases of retail bugs, the DOS port or profiling.
- **Undecidable from retail:** questions retail can't settle (bugs with no right answer, intent, missing media) are under "### Undecidable from retail" in balance.md, combat.md, logic.md, monsters.md, shadoworlds.md and sound.md, each with the design call it needs.
