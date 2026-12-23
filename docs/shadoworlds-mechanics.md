# Shadoworlds mechanics compared with Shadowlands (retail, Amiga)

How the sequel's game logic differs from Shadowlands. The Shadowlands docs ([movement.md](movement.md), [monsters.md](monsters.md), [combat.md](combat.md), [magic.md](magic.md), [party.md](party.md), [interaction.md](interaction.md), [logic.md](logic.md)) are the baseline. Media, archives and the type table are in [shadoworlds.md](shadoworlds.md). This page describes the original only.

Addresses are the Shadoworlds Amiga main program (`sw-amiga-prog-c560ce7c`, loaded at `$1000`) unless marked **SL**. Names come from [symbols/shadoworlds-amiga.sym](symbols/shadoworlds-amiga.sym). "File NN" is `objects/NN.json` of the bake (1-based); the game's level index is NN − 1.

**Confidence.** Statements without a tag were read from the code and checked by an independent reviewer. **[inferred]** and **[needs-emulator]** as elsewhere. Addresses in the relocated block (`$1A82A` copies image `$3CA4C..$59652` up by `$15364`) are given as runtime addresses; image = runtime − `$15364`, and image = file offset of the program + `$1000`.

## Summary
- **Same engine.** 337 of 564 Shadowlands routines are identical apart from addresses, including all gate and event code, every object scan and the wall test, LOS, territory, the AI's wander states and the party walk.
  - The engine API block is at `$3C862`, entry for entry like SL `$32F5E`, plus one new slot: `$2C` hatches a pod alien.
  - Control blocks are `$B6` bytes (SL `$A2`).
- **No magic.** All spell code survives but can't be reached: no scroll is placed, and the book is a first-aid kit. **Guns replace it:** a gun body plus a barrel, or the pistol, each shot costing a charge. Recharge machines and batteries for a head lamp are new.
- **No FORCE pool and no water.** Both stay at 70 and do nothing. Food only, and a NUTRIENT flask fills it to 70.
- **No character creation.** The boot menu offers the Default Squad (Shadowlands' quick-start party under new names) or Choose Squad: four of 18 much stronger pre-made operatives.
- **Experience still works,** with steeper thresholds. The tech (magic) level can never rise, and nothing reads it.
- **Game over offers a reboot** (a real reset, so a new game) or a load.
- **Monsters react to being hurt,** and, through a kept setup bug, almost all of them turn on the party on their first tick.
- **Stasis pods hatch when lit.**
- **Pacing is SL's** on the Amiga (≥ 3 frames per tick). On a stock A500 a tick takes between 3 and about 8 frames, depending on the level and the action. The hub runs at 4 frames per tick (about 12.5 ticks/s), which matches the "20 SECONDS" plaques.

## Program and pacing
- **Entry** (`$1A82A`): relocates the image block by `+$15364`, copies the saved-state block (templates, ctrl blocks, globals) to runtime `$3E69E..$401F0`, and clears the rest. Initial values of runtime `A` in that block are at image `A − $3E69E + $57B00`.
- **a6 globals:** some sit `$24` lower than in SL (map flags `$1BCA(a6)`); others moved (current level `$24D0(a6)`, SL `$297C(a6)`; collision reference `$FC4(a6)` = `$3D826`).
- **Other globals:** object table `$40FF0`, leader `$3ED38`, current level `$3ED32`, dead mask `$3ED35`, event queue `$3E786`, use queue `$3E966`, script events `$3D620`, light dirty `$3C974`, frame counter `$3C8A2`.
- **New game** starts on level index 11 (file 12, the tutorial corridor), cell (5, 2): see Starting a game.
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

## Starting a game
There is **no character creation**. After the language box the boot menu offers a ready-made party, a pick from 18 pre-made operatives, or a load.

- **Boot menu** (`boot_menu` `$5200E`, text `$522DE`): "Shadoworlds / 1) Choose Squad / 2) Default Squad / 3) Load a Saved Game". The language box before it (text `$52342`) stores the choice (0–4) in `$1B5BE`, which picks the text file (table `$4164`). The menu runs only on the first entry (`$1ACB0` bit 7, `$1A8B4`); every later restart through `$1A864` loads. The result goes to `$1012` (`$1A8F4`):

  | Button | `$1012` | Then |
  |---|---|---|
  | Choose Squad | 1 | the squad screen, a new game, the save prompt |
  | Default Squad | −1 (`$522D6`) | a new game at once, "Ready To Play [OK]" |
  | Load a Saved Game | 0 (`$520C8`–`$520D0`) | `load_game` `$18C0A`, "Ready To Play [OK]" |

  **Default Squad is Shadowlands' quick start** ([party.md](party.md)): no screen and no save prompt. It and the menu's Load set `$1EFF` (`$522D8`, `$520CA`; a load sets it again at `$18C8E`), so the main loop's first pass shows "Ready To Play [OK]" (`$1A9D8`–`$1A9F2`, text `$1ADEC`).
- **New game setup** (`$1A96C`–`$1A97A`, when `$1012` ≠ 0):
  - `load_game_data` `$40C8` loads `palettes.dat`, `sprites.pak` (to buffer (`$1B596`) + `$28000`) and `express.pak` (+ `$33048`), and sets day phase 1, phase countdown 1625 and tick 0. **`faces.dat` is loaded only for the Default Squad** (`$4126`–`$4138`, into `party_faces` `$3EDB0`); Choose Squad writes the faces itself.
  - **Placement** (`party_place_start` `$4D36`, = SL `$42AC`): the start cell is `sprites.pak` bytes `$3A`/`$3B` (buffer + `$2803A`), **(5, 2)**. Members 0–3 go to the quarter spots (`$40`, `$40`), (`$C0`, `$40`), (`$40`, `$C0`), (`$C0`, `$C0`) of it (table `$4D84`) with record `+0x1B` and ctrl `+0x5C` = 11, and the current level becomes 11 (`$1A97A`): **file 12, the tutorial corridor**. Confirmed in the emulator (PARTY1): positions (`$540`, `$240`), (`$5C0`, `$240`), (`$540`, `$2C0`), (`$5C0`, `$2C0`).
  - `party_from_templates` `$4D8C` (every start and load) copies the record templates `$3E988` into objects 0–3 and sets the party module (`$1B7C4`) and the ctrl pointers (`$3EA48` + n·`$B6`). `$4E14` then marks the leader (ctrl `+0x2B` bits 1 and 6, `+0xAB` cleared: its microphone swings down); it also runs after every inventory close (`$1AACA`).
  - **No starting equipment:** all 17 slots (ctrl `+0x08..+0x28`) are `$FFFF` in the templates. A sword and a battery wait in chest 11236 on the start level.
- **The save prompt after Choose Squad** (`new_squad_save_prompt` `$18536`; `$18533` is set by the boot menu and cleared when the squad screen ends, and the main loop's first entry tests it at `$1A9AC`):
  1. "You Should Save The Game / Since These Are New Characters. / Do You Want To ? [Yes][No]" (`$1896E`);
  2. No → "Warning! Characters / Will Be Lost If Game / Is Not Saved! [Save][Continue]" (`$189C2`); Continue starts play;
  3. Yes or Save → "Please Insert Disk / For Game Save. [Ok][Cancel]" (`$10660`); Ok saves, Cancel goes back to the warning.

  The wording is Shadowlands' creation exit (party.md). Game ticks have already run behind it (the level-entry mute ticks). Confirmed in the emulator (PARTY1): the first box at tick 43.

### The Default Squad
Record templates `$3E988` (4 × `$30`) and ctrl templates `$3EA48` (4 × `$B6`), both in the saved-state block (initial values at image `$57DEA` and `$57EAA`); names at ctrl `+0x7C`.

| # | Name | Combat level (record `+0x24`) | Tech level (ctrl `+0x3B`) | Strength = max (ctrl `+0x3C`/`+0x4C`) | HP = max (record `+0x20`, ctrl `+0x50`) |
|---|---|---|---|---|---|
| 0 | HACKER | 1 | 2 | 14 | 16 |
| 1 | SOLDIER | 2 | 1 | 20 | 20 |
| 2 | SCOUT | 2 | 2 | 17 | 17 |
| 3 | MERC | 1 | 2 | 12 | 18 |

- **All four:** food, water and FORCE 70 (ctrl `+0x41`/`+0x40`/`+0x52`), armour 0, XP 0, facing 4, weight 90; countdowns food 600, water 500, regeneration 700 (`+0x8A`/`+0x8C`/`+0x8E`).
- **These are Shadowlands' MAGICIAN, WARRIOR, ORC and PRIEST under new names** ([party.md](party.md)): every stat byte equals SL's templates (SL image `$4EAD8`/`$4EB98`). Only these differ:
  - the records' module and ctrl pointers, and the names;
  - ctrl `+0x3A`: 0 (SL 1/2/2/1, an unread copy of the combat levels);
  - the panel placement (ctrl `+0x54..+0x59`) and the inventory portrait x (`+0x78`: 16, SL 272). The template values are stale: `party_portrait_layout` `$13C66` (from `$4E02`, every start) rewrites `+0x54`/`+0x56`/`+0x58` ([shadoworlds-ui.md](shadoworlds-ui.md));
  - the longer ctrl block: `+0xA2..+0xB5` (beam, visor, hand-slot fields) are 0.
- **No bios** exist for the four, in either version; the program's histories belong to the roster.
- **DOS `SW.EXE`** (template copies at file 0x15C52/0x15D12 and 0x1CB50/0x1CC10): the same numbers, but record HP 16/20/20/20, so SCOUT and MERC start 3 and 2 HP over their maximum. (SL DOS has all four at 20 and every combat level 1, party.md.)

### Choose Squad: the roster
**The player picks four of 18 pre-made operatives** with fixed stats and may rename them. There are no sliders, randomiser or face editor as in Shadowlands' creation. The code is in the relocated block (`$5200E`–`$52D34`); cursor mode `$D`, set at `$520E4`, has the click handler `$528BE` (entry 13 of the mode table `$C32E`). Seen in the emulator (PARTY1).
- **Screen:**
  - left: a vertical strip of three portraits (the candidate in the middle, its neighbours above and below, dithered, `$5254A`), an up arrow, a down arrow, CANCEL and START MISSION with a disk icon;
  - right: four slot panels at y 0/50/100/150, labelled STRENGTH, HEALTH, COMBAT, TECH, CONFIRM, NAME:, HISTORY:, AGE:. A filled slot shows the portrait at (144, 50n + 2), the four stats as two-digit numbers at x 124 (`$52826`), the name at (215, 50n + 4), four history lines at x 227 and the age (0 prints "??").
- **Zones** (`$52A68`, x, y, w, h):

  | Zone | Rect | Action |
  |---|---|---|
  | 0–3 | (91, 39/89/139/189, 34, 7) | CONFIRM slot 0–3 |
  | 4 | (28, 5, 16, 8) | up arrow: previous candidate |
  | 5 | (28, 146, 16, 8) | down arrow: next candidate |
  | 6 | (5, 159, 51, 10) | CANCEL: back to the previous slot |
  | 7 | (48, 178, 16, 16) | START MISSION |

- **Rules:**
  - The strip starts on candidate 0 and wraps 0 ↔ 17; a scroll moves one portrait (45 rows) in steps.
  - **CONFIRM** reacts only on the slot being filled (`$52824`) and not while the strip scrolls. It stores the candidate (`$5265A`), writes the edited name to ctrl `+0x7C` (centred when shorter than 8, `$52B76`), presets the next slot to the next candidate not yet chosen and moves on. **A candidate can't be chosen twice** (`$52968`–`$52980`). Confirming slot 3 ends the screen.
  - **START MISSION with slots left** fills them with the strip's candidate and the next ones in roster order, under their roster names, and ends the screen. Confirmed in the emulator (PARTY1): one down-arrow click, then START MISSION, gave STEVENS, ANGEL, YOKO, CLARK.
  - **Names:** the field starts as the roster name (`$52BCE`; 8 characters, trailing spaces kept: "ANGEL   "). Keys go through `$52C44`: Return accepts, Backspace deletes, the rest through the key map `$2BB68` (A–Z, digits, punctuation, space; the shifted map is identical, as in SL), repeating after 11 frames. Where typed letters land is **[needs-emulator]** (see the table at the end).
- **On exit** (`$52280`–`$522C4`):
  - each chosen portrait (45 rows) is copied into `party_faces` at row 4 (`$3EDB0` + n·`$510` + `$60`); rows 0–3 and 49–53 stay as they were (zero in a fresh program);
  - `$523A0` writes strength and max strength (ctrl `+0x3C`/`+0x4C`), HP and max HP (record `+0x20`, ctrl `+0x50`), combat level (record `+0x24`) and tech level (ctrl `+0x3B`) from the roster. Everything else stays as in the template: food, water and FORCE 70, armour 0, XP 0, no items. Confirmed in the emulator (PARTY1).

**The roster data** (relocated block): names `$53A68` (18 × 8 bytes), stats `$53AF8` (18 × 4 bytes: strength, HP, combat level, tech level), portraits `$53B40` (18 × `$438`), histories `$58730` (18 × 4 lines of 22 bytes: 21 characters, then `$01` as a line break, 0 after the 4th line), ages `$58D60` (18 bytes, 0 = "??"). DOS `SW.EXE` holds the same names (file 0x16884), stats (0x253C8), ages (0x25410) and histories (from 0x161D0).

| # | Name | Strength | HP | Combat | Tech | Age | History (condensed; printed in capitals) |
|---|---|---|---|---|---|---|---|
| 0 | GT 3790 | 23 | 52 | 2 | 1 | 27 | Operative after Gene War. Strong ability at following orders. IQ below 6. |
| 1 | STEVENS | 27 | 54 | 3 | 6 | 91 | Gene War hero. Cloned after death. High leadership ability. Can breathe helium. |
| 2 | ANGEL | 20 | 48 | 1 | 3 | ?? | History vague. Proved herself in service in '07 war. Prone to flashbacks. |
| 3 | YOKO | 17 | 39 | 2 | 5 | 17 | Shy computer techno. Expert in her field, dislikes all ginger lifeforms. |
| 4 | CLARK | 22 | 44 | 1 | 4 | 21 | Expert with gadgets. Dangerously curious about hi-technology. Lost 4 fingers. |
| 5 | SMITH | 30 | 56 | 3 | 2 | 40 | After prison release joined team. Does not like taking orders. Natural killer. |
| 6 | NATASHA | 22 | 40 | 2 | 4 | 32 | Merc who proved a tough leader. Good general ability. Had transneural lobotomy. |
| 7 | JADE | 24 | 48 | 2 | 5 | 28 | Gene troop developed after GT-3790. A good ability in tech. Speaks 112 languages. |
| 8 | YUK-HA | 19 | 38 | 1 | 5 | 21 | Maths techno turned merc. Expert in forms of unarmed combat. IQ 442. |
| 9 | TRACY | 23 | 44 | 2 | 2 | 26 | Renegade squad team member after Gene War. Has implanted neural networks. |
| 10 | KAM | 26 | 50 | 2 | 1 | 35 | Symbiotic lifeform. Renegade soldier. Expert in warfare tactics. Has no fear. |
| 11 | WANDA | 25 | 48 | 2 | 1 | 30 | Fought in Gene War. Angel's sister. Has psychotic implants in cerebellum. |
| 12 | ASHLEY | 28 | 40 | 3 | 1 | 42 | Gene War hero and ex leader of team. He is good at armed combat but rebellious. |
| 13 | BRUNO | 25 | 51 | 3 | 3 | 97 | Xenomorph. Hero in both Gene Wars. Operates pure fuzzy logic. |
| 14 | BRUNI | 23 | 53 | 2 | 1 | 61 | Female computer expert. Mysterious ESP link with animal lifeforms. |
| 15 | VIC | 20 | 45 | 2 | 6 | 30 | Rebel leader in Gene War. Expert in both weapons & computers. Siamese twin. |
| 16 | SA-2190 | 32 | 50 | 3 | 5 | ?? | Securidroid issued during start of Gene War. Runs on bugged program code. |
| 17 | JOHN | 29 | 46 | 3 | 2 | 52 | Computer technician. Low level soldier. Registered clinically insane. Happygolucky. |

- **The roster is far stronger than the Default Squad:** HP 38–56 against 16–20, strength 17–32 against 12–20, combat 1–3 against 1–2. Tech 1–6 has no effect (see Party).
- **Portraits:** a dog-like head for GT 3790, a cyborg for STEVENS, green-skinned faces for BRUNO and BRUNI, a robot head for SA-2190; the others are human (KAM dark-skinned).

### Portrait and squad-screen art
| Data | Where | Format |
|---|---|---|
| Default Squad faces | `faces.dat`, 5,184 bytes (= DOS `G.BLK` 4) | 4 × 1,296 bytes: 48×54, 4 bitplanes ST interleaved: each row is three 16-pixel groups of four plane words (plane 0 first), 24 bytes a row. The faces left to right: blue-haired, dark-skinned bald, light bald, dark flat-top |
| Roster faces | `$53B40` (image `$3E7DC`), 18 × `$438` bytes | 48×45, the same layout (45 rows × 24 bytes) |
| Faces palette | `$52662` (image `$3D2FE`), 16 words | ST, 3 bits a gun: `000 123 120 346 421 310 764 000 777 453 531 510 231 013 667 210`. Installed when the squad screen opens (`$5204E` stores it in `$175D0`). It suits both face sets **[inferred: the faces' own palette]** |
| Squad screen | `$52EF6` (image `$3DB92`) | Pack-Ice ("Ice!", packed length 2,930, unpacked 32,000; [compression.md](compression.md)): a 320×200 4-plane screen in the same 16-pixel-group layout, split into Amiga planes `$1F40` apart by `$FD5A` |
| Faces in play | `party_faces` `$3EDB0`, 4 × `$510` | 48×54 as `faces.dat`, inside the saved-state block, so saves carry them. The main screen shows them remapped into the panel palette ([shadoworlds-ui.md](shadoworlds-ui.md)) |

DOS keeps the roster faces and the squad screen in `G.BLK` 0 ([shadoworlds.md](shadoworlds.md)).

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

  Aim is 8-way: the fire scripts have an entry per aim, their poses drawn at facing 0, which the command sets ([shadoworlds.md](shadoworlds.md), Types: the gun poses).
- **An attack command is continuous fire.** `gun_reaim` (`$12F6C`) restarts the fire script at every event 0 until the target's HP is 0, the hand item's charge is 0, or the hand is empty. Confirmed in the emulator (W5).
- **A walk order does not interrupt a volley.** A firing member accepts a command only on the ticks when its fire script sets ctrl `+0x3A` bit 2 (cleared every tick); other commands are dropped. An accepted walk only sets the walk bit (`+0x14` bit 1) and the target. `gun_reaim` ignores the walk bit, so the member fires on until the target dies or the charge runs out, then walks to the ordered spot. Confirmed in the emulator (W6, `tools/retail_cases/W6.py`, `W6b.py`): 67 walk orders over a 200-tick volley never moved the member; with charge 6, an order accepted at tick ≈ 10 was carried out only from tick 118, after the charge ran out.
- **The cadence** (`party_gun_tick` `$12174`, run on the member's ticks while its script is `$11` or `$0C`) **[static]**, matching W5 tick for tick in our sim:
  - The command sets the member's tick period to 2 (`+0x10` = `$200`: every 3rd game tick, the first on the next tick) and the script entry; each member tick steps the script once (`anim_script_run` `$13238`).
  - The script's ops (handler table `$132A2`): `$90` raises event 1 and sets ctrl `+0x3A` bit 2 (the tick a firing member accepts a command, above), `$8D` raises event 1 alone, `$8E` event 0, `$8F` sets the bit alone.
  - At event 1 the member gains 20 combat XP (`$12186`) and shoots (`gun_fire_shot`); a member tick without event 1 counts the burst reload (ctrl `+0x6B`) down (`$12192`). At event 0 `gun_reaim` restarts the run: it re-enters the aim's entry, steps it at once and sets the period 2 again, except in burst mode.
  - So the pistol fires 10 ticks after the command, then every 19 (W5: 10, 29, 48). A pistol of frame ≠ 0 (BERETTA, TAZER) repeats the shot pose with two `$8D` before the `$90`: three shots a run, 6 ticks apart (10, 16, 22, then 35 …). A gun body without burst: 13 ticks after the command, then every 13 (W5: `tgrenade` at 13, 26).
  - **Burst** (barrel frame 0): its entries are the shot frame alone (`90 f 8E 00`), and its re-aim (`$12FD4`) only re-enters the entry and puts back the frame and facing before the step (`$13234`/`$13236`), leaving the period 0: one step every tick, event 1 every 2nd tick. A shot event in burst mode fires only with the reload count at 0 and sets it to 1 (body frames 0 and 3) or 4 (`gun_burst_reload` `$13182`); otherwise it counts it down. So body frames 1 and 2 fire 1 and 5 ticks after the command, then every 6 (W5: 1, 5, then every 6); frames 0 and 3 every 2 ticks.
  - The XP comes at every shot event, also at those a burst skips: a burst gun earns 20 XP every 2nd tick while it fires.
- **Each shot** (`$12CDC`) takes one charge (byte `+0x1E`) of the hand item, **before** the allocation, so a full object table still costs a charge; at 0 it stays 0 and the shot still goes (the command and the re-aim refuse at 0, so only a frame ≠ 0 pistol's later shots of a run can do this). Burst mode (ctrl `+0x3A` bit 3, set or cleared by each shot's gun table) fires at half speed with the reload counter. Measured with body frame 1 (W5): a frame-0 barrel fires a `tmiss1` about every 6 ticks, barrel frame 1 about every 11–13, barrel frame 2 a `tgrenade` about every 13. The shot's sound comes from the gun sound table `$12F5A`, indexed by the spawned projectile's type − `$43` (`$12DAC`–`$12DB4`), not by the hand item. Type 67 (`tflame`, burst with body frame 0) plays `$0A` at the start of the next tick: `gun_sound_tick` (`$131AE`) is the first call of `sub_1AC32` (`$1AC32`), which `main_loop` (`$1A996`) calls at `$1A9F6`, before `game_tick_objects` at `$1A9FE`. (`$1042C`/`$1059C` are in the inventory screen's loop `$10386`, which runs game ticks while the screen is open; it is entered by right-clicking a face ([shadoworlds-ui.md](shadoworlds-ui.md)), so R3-sound's breakpoints there were never hit.) Any other type plays `$09` exactly 4 ticks after the shot, on channel slot 2 for types 68, 72 and others, slot 0 for types 69–71, 73 and 74. Confirmed in the emulator (R2-sound 2): a burst (body 1, barrel 0) fired at ticks 1, 5, then every 6, each sound at shot + 4; pistol shots came about every 19 ticks, sounds at + 4. Pending shot sounds are flushed at `$131D8`.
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
- **The projectile** (`gun_fire_shot` `$12D38`–`$12E26`) **[static]**: type and damage (`+0x1E`) from the table; velocity toward the target (or the clicked point) at `$80` a tick (`$12F48`), `$40` in burst mode; facing the 8-way aim; `+0x28` = 20 in burst mode (else 0), `+0x2A` = `$FF` for the late `tfraz`, `+0x29` = 3; tick period 0 (every game tick); position the member's plus a muzzle offset by aim from a table per projectile type (`$12E30` pistol, `$12E58` `tflame`, `$12E80` `tmiss1`, `$12EA8` `tlaser`, `$12ED0` `tlaser1`, `$12EF8` `tflame1` and `tfraz`, `$12F20` `tgrenade` and `tfraz1`: ±`$10` on each axis, and a drawn height `+0x06`). Each type's module tick then:

  | Type | Waits | Flies at frames | Hit | Fades, removed at |
  |---|---|---|---|---|
  | `tmissile`, `tmiss1` | `+0x29` (3 ticks), first step in the 3rd | 1 | direct | 2–4, 5 |
  | `tlaser` | `+0x29`, then frame 1 | 2, 3, 1 … | direct | 5, 6, 7 |
  | `tfraz` | `+0x29`, then frame 1 (2 if late) | 1 (2) | direct | 3–10, 11 |
  | `tflame`, `tfraz1` | none | 0; in burst mode 1, 2 … (removed at 14 / 13 in flight: a range of 13 / 12 steps) | direct, at least 1 | the frame on to 14 / 13 |
  | `tflame1` | 1 tick, then frame 1 | 1, 2 | area at frame 2 | 3–6, 7 |
  | `tlaser1` | 1 tick, then frame 1 | 2, 3, 4, 1 … | area at frame 4 | 5–7, 8 |
  | `tgrenade` | 1 tick, then frame 1 | 2 … 8, 1 … | area at frame 9 | 10–12, 13 |

  All step through the object scan (api `$FE`, the module's box: `$30` for `tfraz`, `$40` the others). A non-burst stream (`tflame`, `tfraz1`) moves to frame 1 at a hit and may fly and hit again from there; from frame 2 it fades. An area burst lights its cell from the module's table by frame (`+0x23` `$64` down to `$18`: `tflame1+$2C8`, `tlaser1+$312`, `tgrenade+$44D`). Our sim flies them all this way (`ll_sim::guns`), without the drawn height.
- **Direct hits** (`tflame`, `tfraz`, `tfraz1`, `tlaser`, `tmiss1`, `tmissile`): damage `+0x1E − T[defence/10]`, with T the SL arrow table `0 0 1 1 2 3 4 5 5 6 7 0`, and no roll, XP or alert.
  - `tflame` and `tfraz1` do at least 1; the others nothing when ≤ 0.
  - **The pistol does 2 at defence 40–49, 1 at 50–59, nothing from 60.** Confirmed in the emulator (W5, `tools/retail_cases/W5.py`): 0 at defence 60, 2 at 45, 4 at 0.
  - Defence ≥ 120 reads past the table.
  - A non-burst `tflame` or `tfraz1` can hit the same blocker twice.
- **Area projectiles** (`tflame1`, `tgrenade`, `tlaser1`): sfx `$0D`, then the SL area effect with the mine callback (no element modifiers), party included.
- **Recharging:** `twcharge` (76, "WEAPON RECHARGE POINT") refills a battery, gun body or pistol to full. **Each of the 3 machines has one charge.** The first use refills to capacity and switches the machine to frame 7 with `+0x14` bit 3 set; later uses do nothing. Its `+0x1E`/`+0x1F` bytes are not touched. Confirmed in the emulator (W8, `tools/retail_cases/W8.py`).
  - Its tick (`twcharge+$EE`) **[static]**: at rest (frame & 3 = 0) a use request with type 81, 65 or 29 sets frame + 1, spends a use (record `+0x12`, 1 in all three; `+$182`: at 0 frame | 3, its light off) and copies the item's `+0x1F` into `+0x1E`; anything else is refused. A spent machine (frame & 3 = 3) ignores every use. Frames 1 and 2 would animate with sfx 1, which no machine reaches. Its init lights it (`+0x23` = `$14`) unless spent.
  - Retail's attack/use cursor (`cursor_attack_use` `$C534`) attacks with a pistol, a gun body with its barrel, a melee weapon or an empty hand in the hand, and builds the use (command 4) only otherwise: a pistol or a barrelled gun body can't be used on the machine from the cursor (W8 queued command 4 directly). Ours offers the use (deviations.md D-C29).
- **Experience** (`party_level_up` `$190CE`, every tick, all four members; the structure of SL `$16464`):
  - combat XP from swings (+20), melee hits (+2 × damage) and gun shots (+20);
  - thresholds `$190AA`: 300, 800, 1200, 1600, 2000, 2400, 2800, 3200, 3600, indexed by min(level, 9) − 1 (tech `$190BC`: 400, 800 … 3600);
  - when XP **exceeds** the threshold: sfx `$1C`, the level-up highlight timers (ctrl `+0x98`/`+0x9A`/`+0x9E`) = 600, combat level +1 (cap 99), XP −= threshold, **max strength + rand(4..8)** (cap 99) and **max HP + rand(5..12)** (cap 999). Current values aren't raised. `rand_range` `$1397C` reads the RNG word `$3E77E` without stepping it, so both rolls of one level-up use the same word, as in SL;
  - a tech level-up would give max HP + rand(3..10).

  **The tech level never rises:** only `add_magic_xp` `$1922A`, called only from the unreachable spell code, adds tech XP (ctrl `+0x38`). A burst gun earns 20 XP at every shot event, every 2nd tick, the skipped ones too (above): 300 XP in 30 ticks of firing, so gunners level fast **[static]**.
- **Sleep pose:** the party's script `$13` (module `+$45A` table) is `[face0] 74 74 [jmp −4]` asleep (frame 74, sitting), then the wake `74 74 7 7 [ev0] [face4] 0`; the same structure as Shadowlands' (combat.md, Party animation scripts).
- **Bones** (the DNA POD) weigh 1. The **altar** (41, "REGENESIS ROOM") only revives dead members from their pods (see Death, game over, saving).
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
- **The party:** four members, the Default Squad or four picked from the roster (see Starting a game). Their panels and the inventory screen are in [shadoworlds-ui.md](shadoworlds-ui.md).
- **What each stat does:**

  | Field | In Shadoworlds |
  |---|---|
  | HP (record `+0x20`, max ctrl `+0x50`) | as SL; damage comes straight off HP (`party_apply_damage` `$134AA`) |
  | strength (ctrl `+0x3C`, max `+0x4C`) | as SL: the melee strength bonus, carrying capacity (`party_encumbrance` `$1000E`), regeneration |
  | combat level (record `+0x24`) | as SL: party to-hit (`$137B4`); gun shots have no roll |
  | tech level (ctrl `+0x3B`) | **no effect.** Read only by the unreachable spell code (`$1BD0`, `$C766`, `$C78C` against `spell_min_level` `$1649A`; `$1681A`–`$17ED8`), the inventory screen's TECH LVL and the level-up |
  | food (ctrl `+0x41`) | metabolism and regeneration |
  | water (ctrl `+0x40`) | **always 70:** the only write left, at `$123FC`, is unreachable. Regeneration still tests it |
  | FORCE (ctrl `+0x52`) | never read for damage; copied into and out of the DNA POD only |
  | armour (record `+0x22`) | as SL, but no shield is placed, so it stays 0 |

- **Metabolism** (`party_metabolism` `$11704`, members on the current level with HP ≠ 0):
  - **food** −1 every 600 ticks (60 asleep), not below 0;
  - **regeneration** every 700 ticks (100 asleep): with food > 0 (and water > 0, always true) strength +3 up to max, or HP +3 once strength is full;
  - **starving** (food 0): −1 strength per 700 ticks down to 1, then the same 1 goes to pending damage (`+0x44`), so 1 HP per 700 ticks. SL's −3 case needs food and water both 0 (word `+0x40`), which can't happen;
  - the water countdown (`+0x8C`) is never touched.

  From 70, food lasts 42,000 ticks: about 42 minutes at 16.7 ticks/s, 56 at 12.5 **[inferred from the pacing table]**. A HACKER (strength 14, HP 16) then starves to death in about 13 × 700 + 16 × 700 = 20,300 more ticks.
- **Consumables** (`party_consume` `$12350`; given through the inventory screen's injector, [shadoworlds-ui.md](shadoworlds-ui.md)):
  - **Flasks** (type 30). An empty one (frame 0) is refused. Otherwise sfx `$12` (slot 0; masked, silent), and the effect by frame (names from the frame list at `$1CCE`):

    | Frame | Name | Effect |
    |---|---|---|
    | 1 | NUTRIENT | **food = 70** (see below) |
    | 2 | HEALTH | HP +20, cap max HP |
    | 3 | STRENGTH | strength +12, cap 99; strength timer `+0x76` += 1300 |
    | 4 | STRENGTH | strength +6, cap 99; timer += 1300 |
    | ≥ 5 | NUTRIENT | **food = 70**; the frame becomes frame − 5 |

    The flask stays as an EMPTY flask (frame 0, except frames above 5). The amounts are fixed; SL scaled them by the flask's power `+0x1E`. When the strength timer runs out, strength is set to max (`$16726`–`$16738`), even if it was below max, as in SL. No water, armour or FORCE potions.
  - **A NUTRIENT flask fills food to 70.** The code means food + 20 (+ 40 for frame ≥ 5), capped at 70 (`$1239C`: `move.b $41(a1),d0; add.b d1,d0; cmpi.w #$46,d0`), but d0's high byte is never cleared. The injector enters with d0 = the held object's pointer (`$109C8`), so d0.w is `$10xx`, above 70, and food is set to 70. That holds for every object below offset `$7010` of the object table, which covers normal play. Confirmed in the emulator (NUT1): food 10 → 70 (frame 5) and 10 → 70, then 69 after a food tick (frame 1); a HEALTH flask took HP 5 → 18, the maximum.
  - **Any other consumable** (`$1240A`): sfx `$12` (slot 2), food += its `+0x1E` (cap 70; this path clears d0), and the item is destroyed. No food item (SL type 27, BREAD … CARROT, names still in the table) is placed.
  - **In the data:** 14 flasks, all power 50: EMPTY ×1, NUTRIENT ×8, HEALTH ×3, STRENGTH (frame 3) ×2. Reachable:
    - file 01, chest 10982: NUTRIENT, HEALTH;
    - file 02, MEDI KIT 10310: STRENGTH, 4 × NUTRIENT, HEALTH;
    - file 04, the hub's side-room chests 11270 / 11271 / 11272: NUTRIENT / STRENGTH / HEALTH.

    The other three (two NUTRIENT and the empty one) lie in file 01's unreachable starfield stash. **So the game holds 6 reachable NUTRIENT flasks, each a full refill for one member.**
  - Fountains (black wall screens) do nothing when examined. Used with an EMPTY flask (the attack/use cursor, or the take/operate hand's use) they refill it as NUTRIENT (shadoworlds.md, Types: 38) [static].
- **Head lamp** (new):
  - **Toggle:** holding the panel button over 30 interrupt calls (SL's torch hold, ≈ 0.6 s) toggles ctrl `+0x2A` bit 7, only with a charged battery in the inventory. The button is the panel figure's head.
  - **Panel figure** (one shared figure acting for the leader; zones `$1504C`, mode table `$C32E`): head = examine (mode `$A`; held: head lamp), screen-left arm = attack/use (mode 6; held with a torch in the hand: light or put out the torch), screen-right arm = take/operate (mode 3), screen-right leg = walk (mode 2), screen-left leg = walk in formation (mode 4). Confirmed in the emulator (UI1). Details in [shadoworlds-ui.md](shadoworlds-ui.md).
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
  - `sw_visor_sync` `$1014` [static], per member each game tick: a member on another level hides its visor. Otherwise the visor copies the member's `+0x14` bit 2, is hidden (bit 3) when the member's HP is 0, its `+0x09` (copied) isn't 0 or the member is hidden, and gets `+0x15` bit 7 (unshaded), cleared again unless the member's light cell (ctrl `+0x32`) is dim or bright, the member itself is unshaded, or ctrl `+0x2A` bit 7 (the head lamp) is set. The position is always copied. The frame and facing are copied except for the leader standing idle (script 0, or not animating and not attacking) in cursor mode 6 or 10 (attack/use, examine), whose visor keeps the facing `beam_follow_leader` (`$DE50`) gives it, turned toward the beam; also not while ctrl `+0x2B` bit 0 is set (not decoded).
  - The visor module has pictures only for the stand and walk frames (0–4) and the gun poses (13–57, 62–74, 77–92); in the take, death and fall poses none is drawn and the body's own head shows.
- **Light strips** (`tstrip`, 62) are lit emitters (`$24`) shown and hidden by gates (24 targets). `tnumbers` (75) is a wall marker; `tpipes` (77) is solid furniture.

## Winning [static]
- **The trigger:** the code-14 lock 11158 on file 11 (20.5, 4.0), whose key 11169 the type-80 boss `talien3` 11163 carries. Opening it clears `game_running` `$3C8A0` (API block +`$3E`, Shadowlands' `$32F9C`); after the next flip `main_loop` `$1AAA0` jumps to `ending_run` `$1904A` (assets/analysis/sw/drafts/cinematics.md).
- **Amiga:** no wait as Shadowlands' 150 frames: a fade out (16 vblanks), the screen cleared, `end.dat` loaded, a fade in, the 50 frames forward once at 14 vblanks each (0.28 s), the palette blanked, then `bra.s *`: it hangs on black. Silent, unskippable.
- **DOS:** the main loop counts word `[0xE]` (starting at 50, never written) down once a pass while `[0x3500]` (the API slot) is 0, so the ending comes 50 game ticks after the lock; then the animation, "Mission Over!" and back to DOS. A key cuts it.
- Ours: `World::won` (rules `ending_key_code = 14`), then the ending (design.md, Intro and ending).

## Death, game over, saving
- **Death** (`party_make_bones` `$12AE2`, as SL): a new type-12 object, the **DNA POD**, takes the member: `+0x1E`/`+0x1F` = FORCE + 1, `+0x29` = the member number, `+0x22` = the member, weight from module 12 `+0x26`; the dead-mask bit is set (`$12B5E`) and the member record becomes type −1.
  - **The death reset** `$164AA` (from `$11C42`) clears the level-up, light and boost timers and sets strength to max and armour to 0. It clears ctrl `+0x2A` bit 0, Shadowlands' torch flame, not bit 7, the head lamp; only `$C108` and `$1662C` touch bit 7. Sleep (`$10106`) also clears only bit 0. Whether a dead or sleeping member's lamp keeps using its battery is **[needs-emulator]** (see the table at the end).
  - **The pod shows its member:** its tick (`tbones` + `$76`) sets frame = member number **[needs-emulator]**, and its four inventory icons are capsules in the member colours.
- **Regenesis** (`altar.obj` tick + `$EE`) **[needs-emulator]**:
  - **only a DNA POD is taken.** Anything else is ignored and costs no use. Shadowlands' altar also recharged items and containers; that job went to the recharge machine;
  - a pod: sfx `$01`, one use spent (+ `$12`; at 0 the frame becomes `| 3` and the use bit is cleared), the member placed at the altar with **HP 1**, the pod taken out of its slot, every member's ctrl `+0x2B` bit 1 set (panel redraw);
  - on the pod's next tick (`tbones` + `$BE`): the member becomes type 0, facing 0, frame `$3C` (SL `$20`), script 5, `+0x14 &= $77`, FORCE = pod `+0x1E` − 1, and the pod is freed;
  - so the member returns with HP 1, strength at max (the death reset), and food, XP and levels as before;
  - **3 altars:** file 02 (10662) and file 06 (11304), and 11081 on file 04, hidden until the coin slot shows it; 3, 3 and 1 uses.
- **Game over** (main loop `$1AB10`):
  1. When the dead mask is `$0F`, a count of 40 passes runs down (`$1ABA2`).
  2. The message box shows "YOU HAVE FAILED IN YOUR QUEST. / CLICK MOUSE BUTTON" (`$1ABD2`, `$1F86`).
  3. Then a requester: "Do You Wish To : [Reboot][Load Saved Game]" (`$1AC06`).
     - **Reboot** → "Are You Sure You Wish To Reboot ? [Yes][No]" (`$1ABA6`). Yes → `move.w #$2700,sr; jmp $FC0000`: a Kickstart reset, back to the intro and the boot menu, **so a new game is possible**. No → back to the first requester.
     - **Load Saved Game** → `$1012` = 0 and a restart at `$1A864`, which loads.

  Shadowlands VF has the same menu ([sources.md](sources.md)); SL SKR goes straight to a load and has the reboot text with no caller ([party.md](party.md)). DOS `SW.EXE` quits to DOS instead ([shadoworlds.md](shadoworlds.md), Ending (DOS)).
- **Saving** (`save_game` `$18576`; from the inventory screen's disk button, "Save or Load ? [Save][Load][Cancel]" `$10FF0`, then "Please Insert Disk / For Game Save. [Ok][Cancel]" `$10660`; also from the save prompt above):
  1. It checks the save disk for its mark (`$19810`). On failure: "Please Insert Disk To Save Your Game On! (Put Blank Disk In Df0: If You Have Not Saved Before) [Retry][Cancel Save]"; then "Disk Needs To Be Initialised ! [Do It][Retry][Cancel Save]" (it formats and writes the "MS" mark, `$533E`), or "Do Not Use This Disk To Save Your Game! …" for a disk with other data.
  2. **Every save first runs 11 game ticks of the current level** (`level_change_old_ticks` `$1570` with `$1246` set; `$18532` is cleared on each entry, `$18588`): thrown items land, the visors are freed, the level is packed. Then objects 0–3 are copied into the record templates (`$185E6`–`$185F8`).
  3. "Please Wait… Saving Game", and **two files**:
     - `saved.dat`: runtime `$3E69E`, `$1B52` (6,994) bytes: the templates, ctrl blocks, faces, globals, event and use queues and the RNG state;
     - `saved1.dat`: buffer (`$1B596`) + `$28000`, `$D048` (53,320) bytes: the in-memory `sprites.pak` (45,128, every level's objects), then `express.pak` (8,192, the gate buffer).

     Shadowlands writes one `saved.dat` of 60,810 bytes (party.md).
  4. "Game Saved." or "Save Failed Due To Corrupt Disk. [Retry][Cancel Save]"; then the current level is reloaded from the packed data (`$4E30`, `$3E62`, `$154A`) and the inventory screen returns.

  So the world runs on for 11 ticks behind each save's dialogs **[needs-emulator]**.
- **Loading** (`load_game` `$18C0A`): without the "MS" mark it loops on "Please Insert A / Saved Game Disk! [Ok]" with **no way to cancel** (`$18C94` → `$18C1C`). Then "Please Wait… Loading Saved Game", both files, a wait of up to `$5DB` frames or until **Help** (raw `$5F`, key byte `$558D`), then "Ready To Play". The same wait as SL.
  - **From the inventory screen:** "Warning! Current Game Will Be Lost If You Click On Load! [Cancel][Load]" (`$11014`). Load leaves the screen (`$104F8` clears `$190A8` bit 7), and the main loop then shows the game-over requester "Do You Wish To : [Reboot][Load Saved Game]" (`$1AABE` → `$1AB54`), not a load.
- **DOS `SW.EXE`** saves `*.sav` files with a slot list and a drive/directory picker **[inferred: from its strings only]**.

## Interaction and puzzles
- **Unchanged code:** gates and events (including the latch, the every-pass revert and the brick's next-gate re-arm bug), `tfswitch`, `tlswitch`, `tpit`, `tdoor`, `tnsdoor`, `destroy`, `tkey` (9 icons), coins, food, `ttree`.
- **Sounds changed:** the main program's effect ids (api `$EE` table `$2CCE8`) differ from SL's; the SW variant table `$2CD90` also differs from SL's.
  - wall removal (brick, slot, lock) `$0C` (SL: brick `$09`, slot `$0A`, lock `$01`);
  - exit step (teleporter) `$13`, requested once for each member it moves, all in the same tick (return address `$53D46` = `ttele`+`$282`; R4-sound 1);
  - on arrival, `tsdoor` (+`$1D2`, return `$5477E`) and `tnsdoor` (+`$CE`, return `$54F4C`) request `$00` in the first mute ticks (on level 11 at mute ticks +3 and +12, twice each); the post-transit mute drops them. The module table `module_ptrs` `$1B5C0` is indexed by type × 4, type 0 first (`$11A6`–`$11AE`);
  - level-up `$1C` = sample 13 on slot 2;
  - typed text box `$0B`, once per character (`$2C14`).
  - footsteps: `$11A68` requests `$11` (slot 6) for the leader when script-event bit 3 (`$3D620`) is set and the F key's flag `$1AC31` is on (default `$FF`; F toggles it). `$11` is masked on SW Amiga ([sound.md](sound.md), Masked ids), so footsteps are silent and leave no trace in the play count;
  - no throw sound.
- **The code-14 lock still plays the ending:** the boss `talien3` 11163 (999 HP, defence 90, file 11) carries the code-14 key 11169 for lock 11158.
  - **The ending routine:** the main loop (`$1AAA0`) tests `game_running` bit 7; when it is clear it jumps to `$1904A`. That routine loads `end.dat` (name at `$1909A`) through `$5188` into the buffer at (`$3E698`), plays it with `$18D4A` and then loops forever (`bra.s *` at `$19098`). `$18D4A` sits in a `dc` block of the listing and is not disassembled.
- **Show on a freed record:** `event_show` (`$33FC`–`$3424`) has SL's unguarded `tst.w (a0); bpl; not.w (a0)` with no `$FFFF` check, and its target lookup `sub_34B0` (`$34B0`–`$34C8`) takes the first id match with no type test. So a show event on a freed record (a consumed item or a dead monster) revives it as type 0, as in SL. Code read only.
  - **Not reachable in retail SW.** The only gates (show, or hide with a revert) that show a killable or consumable target are file 03's gates at byte offsets 570 and 584 of the gate list (lever 10509 → `monster4` 10504 and 10506). Both are mode 0. `gate_fire` (`$3588`) sets mode bit 1 and returns at once if it was already set (`$3592`–`$3598`); only `gate_revert`, which needs mode bit 0, clears it. The gate list is one in-memory copy (`cur_gate_list` set at `$42B2`), so the fired bit survives level changes and each gate fires once per game, at the first "on", while both monsters are still hidden and alive. The other show targets (barrel 10383, stock 10384, chest 11086, the altar, the strips, the teleporters) are never consumed or killed. Confirmed in the emulator (R4-3, `tools/retail_cases/R4_shadoworlds_mechanics_3.py`): both monsters killed, the party left the plate and came back, the lever cycled off and on 3 times; 10506 stayed type −1 and 10504's slot was reused.
- **Two credit slots can never be paid (level data) [static].** The credit slot's counters follow the card's frame as Shadowlands' coins (frame 0 PLATINUM `+0x1A`, 1 GOLD `+0x21`, 2 GREEN `+0x20`; [interaction.md](interaction.md), `tslot`). The levels hold three cards, all on file 02: GREEN 10382 (in crate 10293 at (26.125, 1.0), with key 10268), GREEN 11315 (30.0, 33.875) and GOLD 11316 (29.875, 33.625); nothing makes a card at run time. The slots: 10381 (file 02, 1 green: shows barrel 10383 and stock 10384), 11321 (file 03, 1 gold: toggles destroy 10513), 11319 (file 01, 1 platinum: shows crate 11086 with ECM stock 11087 and SHOT BARREL 11088) and 11322 (file 04, 1 platinum: shows the regenesis altar 11081). No platinum card exists, so crate 11086 and altar 11081 stay hidden and one green card is spare: likely a card placed with the wrong frame (as Shadowlands' bread shop's price, interaction.md). Amiga levels only; DOS and Atari not checked. Not fixed: left for the play-testing clean-up (the user, 2026-12-19).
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
| Head lamp after death or sleep | Death and sleep clear only ctrl `+0x2A` bit 0, not the lamp's bit 7. Switch a member's head lamp on, then let it die or put it to sleep: does its battery keep draining, and does it come back from regenesis with the lamp lit? |
| DNA POD and regenesis | A dead member's pod should show that member's colour. Put a pod into a regenesis machine: one use is spent and the member returns with 1 HP and full strength. Put any other item in: nothing happens and no use is spent. |
| A save's 11 ticks | Save beside a moving monster: when the inventory screen returns it should have moved a little. |
| Squad-screen names | In Choose Squad, type a name into a slot: where do the letters land, and what does Backspace do at the start of the field? |
