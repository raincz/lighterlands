# The party, time and light (retail, Amiga SKR)

The party's records, characters, food and sleep, inventory, commands, light and the day, level changes, saving and the end of the game. Fighting and dying are in [combat.md](combat.md), spells in [magic.md](magic.md), walking and formation in [movement.md](movement.md), using objects in [interaction.md](interaction.md). This page describes the original only.

Addresses refer to the Amiga SKR main program. Names come from [symbols/shadowlands-amiga-skr.sym](symbols/shadowlands-amiga-skr.sym).
- **Relocated block:** code inside the block the entry code relocates (copied from `$33148` upward, displacement `$1FBD8`) is cited by its image address.
- **Startup copy:** the data at runtime `$35296..$44020` is copied at startup from image `$4E7EE..`, so its initial values sit at image `A − $35296 + $4E7EE`.

**Confidence.** Statements without a tag were read from the code and checked by an independent reviewer. **[inferred]** means reasoned but not fully traced. **[needs-emulator]** means runtime only (list at the end).

## Summary
- **The game runs at most 16.7 ticks per second** on PAL: one tick per main-loop iteration, and a buffer flip that waits at least 3 frames. Slow drawing makes it slower: a stock A500 runs about 12 ticks per second in dungeons and 11.5 outdoors. Each view scroll stops the game for about 1.9 s.
- **Light is per cell:** 0 dark, 1 dim, 2 bright. The renderer shades floors and walls with it.
  - **Sources:** lit objects (torches, carried or on walls), the LIGHT spell, and daylight. The party has no light of its own.
  - **Day and night** exist only on the outdoor levels 1, 7 and 13.
- **Torches** burn only when not on a wall: about 4.4 minutes for a 36-fuel torch.
- **The four pre-made characters** are MAGICIAN, WARRIOR, ORC and PRIEST, each starting with food, water and FORCE at 70 and armour 0.
- **Metabolism.** Food lasts 42,000 ticks and water 35,000. Every 700 ticks a fed member regenerates strength, then HP. Sleep makes everything ×7–10 faster.
- **Inventory:** a 16-slot ring with slot 0 as the hand, plus a shield slot. Capacity = strength + 30 kg.
- **Level changes are per member.** Members who leave are parked, frozen, on their level. The game switches only when all four have left, or when the leader is elsewhere.
- **Winning:** opening the code-14 lock on level 13 plays the ending.
- **Losing:** all four dead.
- **There is no new-game restart:** after a game over or Quit, the game loads `saved.dat`.

## Time

**Main loop** (`$17CE8`, one iteration):
1. input;
2. palette;
3. **`game_tick_objects` `$FA52`**;
4. view pointers;
5. light recompute if dirty;
6. view caches;
7. draw;
8. scroll: when the view starts to scroll (a 6-step counter `$12898`), the iteration does the first step with its own drawing and flip, skips damage, the use queue, events and gates (`$1289A`; the same in Shadoworlds), and starts over. **Steps 5..1 then run in a loop inside the scroll routine** (`$12980–$12A48`, loop `$129EE–$12A3E`). Each step waits for the interrupt-driven step flag `$12C80` (about 16 frames per step), and the loop never calls `game_tick_objects`. The frame counter `$C5A4` is reset every frame during a scroll. **So a scroll stops the game for 1.84–1.92 s with one game tick in all** (confirmed in the emulator, E2; `tools/retail_cases/E2.py`). Shadoworlds stalls the same way: scroll counter `$14B76`, 1.82 s and 0–1 tick per scroll; its frame counter `$3C8A2` keeps counting during the scroll (confirmed in the emulator, R1_party_7; `tools/retail_cases/R1_party_7.py`). The scroll routine also recomputes the light itself (see Light);
9. level switch / leader-level check;
10. apply damage and portraits;
11. once per level entry, `$DB8A`;
12. use queue, due events, gates (`$2D70`);
13. the flip;
14. **the win check** (`$17D8E`);
15. the inventory screen if requested;
16. the game-over check.

**The game tick** `$FA52`, in order:
1. time of day `$B608`;
2. metabolism `$FB62`;
3. level-ups;
4. the command queue;
5. member effect timers (all four, dead or away too);
6. encumbrance;
7. clear gate inputs;
8. thrown items;
9. clear the members' follower bits;
10. **the object loop** (skip hidden or away; transit countdown; skip frozen; tick when the countdown is 0);
11. followers that have stopped copy the formation leader's facing.

**Pacing.**
- **Interrupt:** the frame interrupt is `$C612`, a level-1 interrupt raised by the copper at line `$10`. It counts frames and runs the mouse/UI handler `$AAEE` (always in UI mode 8, otherwise only when `$31C5C` is 0). So a view click acts on the button press, not the release: in a press-and-hold the cast script started while the button was still down (confirmed in the emulator, R1_magic_2b).
- **During a scroll stall only the interrupts run.** Three handlers are installed (`$179B8–$179DE`); every other autovector points to `$166FC`, which only acknowledges.
  - **L1, the frame interrupt** `$C612`: frame counters, the scroll steps (`sub_12B3E`), copper and bitplane words, Paula silence, `$C5A4`, the mouse counters (`sub_DBA0`) and the UI handler `$AAEE`. The scroll never sets `$31C5C`, so the UI handler keeps running.
  - **L2, the keyboard** `$165E2`: `key_table` and the last raw key `$169A8`.
  - **L6, CIA-B** `$16672`: timer A runs the coroutine `$16AB8` (a disk loader **[inferred]**); the TOD alarm runs `$4F84` (a replay routine **[inferred]**).
  - No game tick, event, metabolism or AI runs. The UI handler still takes clicks: a portrait click during a scroll changes the leader at once, with the scroll counter still running down (confirmed in the emulator, R1_party_3; `tools/retail_cases/R1_party_3.py`).
  - **A floor click during a scroll** queues its walk at once (`ui_mode_walk` `$B060–$B090`, inside the interrupt). The point is picked against the view origin `$18446` of that moment, which moves one cell per scroll step, so it matches the picture on screen. The command runs in the first tick after the stall and replaces the walk that started the scroll (confirmed in the emulator, R2_party_2; `tools/retail_cases/R2_party_2.py`).
  - **A held button repeats walks.** The walk handler tests the button level (`ui_block+$119` bit 1, set from CIA-A PRA bit 6 every frame at `$DC0E–$DC1C`), not a press, so it queues one walk per frame while the button is down: an 80 ms click queued 2–4 identical walks during a scroll (R2_party_2).
  - **Only walk and attack repeat.** `cmd_enqueue` (`$138CE`) takes the first free entry of 6 and drops the command if the queue is full. After queueing, take/operate (`$B17A`), use-on (`$AE96`) and cast (`$AF80`, and the book-page rotation `$AFFC`) set cursor mode 9 (wait for the release, then back to the saved mode). Put/throw (`$B5AA`) and examine (`$ACDA`) set mode 0. So each of these queues once per press. `ui_cmd_attack` (`$AF90–$AFD8`, an empty hand or a weapon, torch or bow) sets no mode, so a held button queues command 6 on every frame, as walk does.
  - Confirmed in the emulator (R3_party_1, R3_party_1b, R3_party_1c): attack held 4 s queued 142 commands with the cursor staying in mode 6. Take held 3 s queued 1 command, the cursor went 3 → 9 at once and back to 3 on release. Throw held 3 s queued 1 command, the cursor went 5 → 0, and the dagger was thrown once. Examine held on a ration consumed it once and dropped the cursor to 0.
  - **Effect of a held attack.** In normal melee there is none: held or clicked, a punch lands every 13–14 ticks. Against a monster whose blows are cut short (the member is outside its territory, combat.md), each new command 6 runs during the re-arrive walk, and `cmd_attack_melee` (`$13736`) writes 0 to `+0x10`/`+0x11`, clearing the tick period of 1 that the cut blow left. So held punches come every 5–6 ticks instead of 7–9 (R3_party_1c: HP 250 → 210 held vs 250 → 237 clicked over 8 s).
  - **With a bow a held button changes nothing.** The 432 commands queued in 12 s are all dropped by `cmd_process` (`$134C2`), because the shooter's script stays `$11` for the whole volley: the re-aim `party_bow_reaim` (`$1074A`) only rewrites `+0x1D` and `+0x10`. Shots still come every 25 ticks (8 in 200 ticks) and cost 1–3 charges each, as with one click. Confirmed in the emulator (R4_party_2; `tools/retail_cases/R4_party_2.py`): click, 12 s hold and a second click gave the same pattern.
- **Flip:** `$18554` waits until at least 3 frames have passed since the previous flip. So one game tick takes **at least 60 ms (≤ 16.7 ticks/s on PAL)**, longer when drawing is slow.
- **Measured rate** (FS-UAE A500: cycle-exact 68000, chip RAM plus 512K slow RAM; E2, `tools/retail_cases/E2.py`):

  | Situation | Ticks per second |
  |---|---|
  | near-empty view (the 3-frame cap) | 16.7 |
  | inventory screen | 15.4–16.6 |
  | dungeon (level 2), standing / walking | 12.4 / 12.0–12.1 |
  | outdoors (level 1, start spot), standing | 11.5–11.7 |
  | outdoors, leader walking between scrolls | 10.2–10.5 |
  | a walk that scrolls the view | 7.6–8.3 |

  The same on a 512K-chip-only A500 (no slow or fast RAM): 11.4–11.6 outdoors, 12.3–12.4 on level 2 (confirmed in the emulator, R1_party_1; `tools/retail_cases/R1_party_1.py`; only quick start and one level change were run on that machine).

  Later runs agree (sound.md): walking on level 1 after a quick start gave 13–16 frames per 3 ticks (about 10–11.5 ticks/s). An empty test level runs at exactly the 3-frame cap: 250 ticks in 750 frames, 16.67 ticks/s, and 9 frames between footsteps 3 ticks apart (confirmed in the emulator, R2_party_3; `tools/retail_cases/R2_party_3.py`). An earlier figure of 2.7 frames per tick came from a polling method that reads `$283F0` before the last frame of each sound request.

  **Shadoworlds (Amiga)** runs at the 3-frame cap on light levels: 16.6 ticks/s standing at the start of level 12 (R1_party_7), and 13.4–13.9 on walks with one scroll. On busy levels during fights it drops to about 6.5–10 ticks/s (shadoworlds-mechanics.md).

  So one tick is about 0.083 s in dungeons. Durations in seconds below use about 12 ticks per second (11.5 outdoors).
- **Inventory screen:** its loop waits 3 frames per iteration too.
- **Level entry:** the game runs silent "settling" ticks until 50 frames have passed, so their number depends on the CPU.
- **Tick counter:** `$358CA` counts ticks, but nothing reads it.

### Timing in the DOS versions
Read by hand from the executables; not yet independently reviewed.
- **Shadowlands DOS (`MAIN.EXE`).** It reprograms PIT channel 0 to divisor `$5D38` (≈ 50.0 Hz, the Amiga's PAL frame rate) and hooks int 8 (`0x7E8F`, `0x7EC4`). The handler counts frames in `[$C548]`. **Nothing paces the main loop.**
  - **Gated:** only the use-queue/event/gate step (the counterpart of `$2D70`, `0x36A2`) checks the counter, and runs only when ≥ 7 counts have passed (≈ 7.1 per second), otherwise it is skipped.
  - **Unpaced:** object ticks, movement and AI run as fast as the CPU allows, while event and gate timing follows the wall clock. That matches DOSBox running it unplayably fast at high cycles.
- **Shadoworlds DOS (`SW.EXE`).** The timer is phase-locked to the VGA vertical retrace: the handler at `0x892E` alternates PIT divisors `$2FEE` and `$0AF0` and waits on the VGA status port. It counts one frame per retrace in `[$A6E8]`.
  - **The wait:** the routine at `0x3353` **busy-waits until ≥ 3 frames have passed**, then drains the use queue and runs the event/gate step.
  - **Result:** the same "at least 3 frames per tick" as the Amiga, but against VGA refresh (70 Hz in 320×200 modes **[inferred]**), so ≤ 23.3 ticks per second and effectively constant on any machine fast enough.
  - It is called once per main-loop iteration (load image `0xB6A`; image offsets are file offsets − `0x400`).
  - Its interrupt cycles three states (PIT `$2FEE`, `$0AF0`, a retrace wait on `3DAh` bit 3) and counts once per cycle; its BIOS chain constant `$4284` implies 70.07 Hz, one count per VGA frame. On a real 8253 in mode 3 the cycle might take two frames (35 Hz, ≤ 11.7 ticks/s): not settled **[inferred]**.
- **The walk step is the same in every version:** 0x20 per axis per tick (1/8 cell). SL DOS step routine at load image `0x6785` (file offsets − `0x200`), table DS:`$D85A` (8 × ±0x20, then the overloaded ±0x10 table); SW DOS at image `0x4BF6`, table DS:`$B9B0`. The walk tick turns 45° or steps, never both, as on the Amiga. So the DOS versions differ from the Amiga only in ticks per second.
- **Measured in DOSBox 0.74-3** (the leader walking in the open; GOG's DOSBox setting `cycles=auto` means 3000 fixed cycles for these real-mode games):

  | Game, DOS | Cycles | Ticks/s | Cells/s along an axis |
  |---|---|---|---|
  | Shadowlands, level 1 start | 1500 | 10.4 | 1.30 |
  | Shadowlands | 3000 / auto | 19.7 | 2.47 |
  | Shadowlands | 6000 | 40.9 | 5.1 |
  | Shadoworlds, start corridor | 1500 | 11.3 (CPU-bound) | 1.41 |
  | Shadoworlds | auto | 23.3 (the cap) | 2.92 |
  | Shadoworlds | max | 23.7 | 2.97 |

  Shadowlands DOS speed follows the CPU (DOSBox cycles) linearly: it has no rate of its own. Shadoworlds DOS is capped at 70 Hz / 3; at GOG's cycles the CPU-bound rate is about the cap, so busy scenes likely fall below it **[inferred]**.

## Light

**Map flag bits 0–1 = light: 0 dark, 1 dim, 2 bright.** Nothing writes 3.
- **Rendering.** The bits pick one of three pre-remapped copies of each floor and wall tile, and decide whether an object is drawn or blacked out. A dark cell is black but for faint detail in two near-black colours, and what stands in it is a black shape (see Drawing below).
- **Monsters.** The monster light-zone rule (movement.md) therefore means: light-sensitive monsters keep to lit cells.

**When light is recomputed.** `light_dirty` (`$33070`) is consumed once per main-loop iteration: `light_reset` `$B70E`, then `light_sources` `$B646`. It is set by:
- the day phase changing;
- show/hide events;
- torches being lit, put out, or burning low (a torch with fuel < 20 sets it **every** torch tick);
- thrown items landing;
- the end of a transit;
- a member that carries light changing cell;
- deaths, spells, lit monsters moving, level entry;
- the door, altar, pit, teleporter, `tnonmat` and Lyncher modules.

Every view scroll also recomputes the light directly: the scroll routine calls `light_reset` (`$129AC`) and `light_sources` (`$129B0`) at its start and clears `light_dirty` (`$12A8E`).

A lit object that moves without any of these leaves its old light pattern behind.

**`light_reset`.** On outdoor levels (palette index `$3381C == 1`: levels 1, 7, 13) every cell gets the day phase's base light. Everywhere else every cell gets 0.

**`light_sources`:**
- **Members** (on this level, not in transit) with a LIGHT spell running light their cell with the spell's current intensity.
- **Objects 4..N:** visible, here, not in transit, a light emitter (module `+0x25` bit 2) and lit (`+0x15` bit 6).
  - **Intensity:** `+0x23`, or `+0x2D` for creatures.
  - **One-cell mark** (record `+0x07` bit 3): dim if `+0x15` bit 1, else bright.
  - **Otherwise** the light spreads.
- **Carried objects aren't skipped,** and a carried object's position is its holder's. So a lit torch anywhere in a member's inventory lights that member's cell. In real play a lit torch can't be inside a chest: dropping it into a carried chest's slot puts it out at once (`+0x15` `$48` → `$08`), and it stays out and doesn't burn (confirmed in the emulator, P3; `tools/retail_cases/P3.py`).

**Spreading** (`$B7EC`). A fixed tree at `$B932` holds, per cell, a threshold and children in 8 directions. Thresholds grow by about `$10` per cell of distance.
- Intensity I makes a cell bright when I ≥ its threshold. A cell that fails the threshold becomes dim, unless it is already bright, and the spread stops there.
- Walls block, including diagonal corners (a diagonal passes if either L-shaped path is open).
- **So:** a bright disc of radius ≈ I/16 cells and a one-cell dim rim. Light never darkens a cell.
- **The tree's format** (`light_spread_node` `$B80E`): a node is a mask byte (bit 7 N, 6 NE, 5 E, 4 SE, 3 S, 2 SW, 1 W, 0 NW; edge tests `$B86A`), a threshold byte, then one word per set bit from bit 7 down: the child node's offset from `$B932`, or a negative word for a leaf. The root (`$FF`, threshold 0) always makes the source's own cell bright. A leaf child is made bright with no threshold of its own, once its parent passed and the edge is open. The dim test reads the cell's bits as they were before this spread reached it, so dim never overwrites bright **[static]**.
- **Per cell, in open ground,** the tree reduces to two thresholds per offset from the source: the cell is bright when I ≥ B, dim when D ≤ I < B (D is the parent's threshold), dark below D. Both tables are symmetric under mirroring and swapping x and y. They reach 15 cells (I up to `$E2`), and a cell's level only rises with I. B is close to 16 × distance: never more than 1 above it, and up to 23 below it at the far diagonals. The quadrant (x right, y down, hex), computed from the tree and matching every count in the table below and the captures:

  ```
  B   x=0  1  2  3  4  5  6  7  8  9  a  b  c  d  e  f      D   x=0  1  2  3  4  5  6  7  8  9  a  b  c  d  e  f
  y=0   00 10 20 30 40 50 60 70 80 90 a0 b0 c0 d0 e0 e0          00 00 10 20 30 40 50 60 70 80 90 a0 b0 c0 d0 e0
    1   10 17 24 33 33 52 61 71 81 91 a1 b1 c1 d1 e1 e1          00 00 17 24 33 40 52 61 71 80 91 a1 b1 c1 d1 e1
    2   20 24 2d 3a 48 56 65 74 74 94 a3 b3 c3 d2 e2 e2          10 17 17 2d 3a 48 56 65 74 81 94 a3 b3 c1 d2 e2
    3   30 33 3a 44 44 5d 6b 7a 89 98 a7 b6 c6 d5 d5 e2          20 24 2d 2d 44 48 5d 6b 7a 89 98 a7 b6 c3 d5 e2
    4   40 33 48 44 5b 66 73 81 8f 9e ac bb ca da d5             30 33 3a 44 44 5b 66 73 81 8f 98 ac bb c6 d5
    5   50 52 56 5d 66 71 7d 8a 97 a5 b3 c1 c1 df da             40 40 48 48 5b 5b 71 7d 8a 97 9e b3 c1 ca da
    6   60 61 65 6b 73 7d 88 94 a0 ad bb c8 d7 d7 df             50 52 56 5d 66 71 71 88 94 97 a5 b3 c8 d7 df
    7   70 71 74 7a 81 8a 94 9e aa b6 ad bb de de                60 61 65 6b 73 7d 88 88 94 a0 ad bb c8 de
    8   80 81 74 89 8f 97 a0 aa b5 c1 cd da da de                70 71 74 7a 81 8a 94 94 9e aa b6 cd da de
    9   90 91 94 98 9e a5 ad b6 c1 cc d7 d7 da                   80 80 81 89 8f 97 97 a0 aa b5 c1 d7 da
    a   a0 a1 a3 a7 ac b3 bb ad cd d7 e2 e2                      90 91 94 98 98 9e a5 ad b6 c1 cc e2
    b   b0 b1 b3 b6 bb c1 c8 bb da d7 e2 e2                      a0 a1 a3 a7 ac b3 b3 bb cd d7 e2 e2
    c   c0 c1 c3 c6 ca c1 d7 de da da                            b0 b1 b3 b6 bb c1 c8 c8 da da
    d   d0 d1 d2 d5 da df d7 de de                               c0 c1 c1 c3 c6 ca d7 de de
    e   e0 e1 e2 d5 d5 da df                                     d0 d1 d2 d5 d5 da df
    f   e0 e1 e2 e2                                              e0 e1 e2 e2
  ```
  Behind walls the result depends on which tree paths stay open, so a cell can stay dark where an unobstructed straight line would reach it. The cell bits are all the game keeps: no intensity per cell is stored anywhere, so the 0/1/2 result is the whole of retail's light field.

| Intensity | Bright cells | Dim cells | Source |
|---|---|---|---|
| < `$10` | 1 | 8 | a torch at fuel 2–7 |
| `$10`–`$16` | 5 | 8 | a torch at fuel 8–15 |
| `$20` | 13 | 16 | a torch at fuel 16–19 |
| `$24` | 21 | 16 | a torch at fuel ≥ 20 |
| `$30` | 29 | 24 | LIGHT, magic level 1–3 |
| `$40` | 57 | 24 | LIGHT, level 4–5 |
| `$60` | 113 | 40 | LIGHT, level ≥ 6 |
| `$80` | 205 | 48 | a fireball burst |

Confirmed in the emulator for torches (P1; `tools/retail_cases/P1_P2.py`, at night on level 1, where the base light is 0 as in a dungeon): at fuel 36 the bright patch is a 5×5 square minus its 4 corners (rows 3-5-5-5-3, centred on the holder's cell) with a one-cell dim rim of 16. Against a north wall it is cut to 13 bright and 9 dim. At fuel 13 it is 5 bright and 8 dim.

**The final room (level 13) has no special light; what lights it up is the day.** Seen in a longplay: the room is dark at night and "lights up" when the party walks in. Level 13 is an outdoor level (palette index 1), so the day phase sets its base light.
- **Night** (`tools/retail_cases/FINALROOM.py`, monsters hidden): its two east-wall torches keep about 20 of its 49 cells bright, and a carried torch (21 bright cells) brings it to 38 bright, 9 dim, 2 dark. The two lights simply add up in a small room. The level holds no other emitters, and `light_sources` has no level-specific case.
- **Across a dawn** (`tools/retail_cases/FINALROOM_DAY.py`, the party inside without light, the night cut short by poking the countdown): at night the room is 22 dark, 7 dim, 20 bright and the party is drawn as black shapes. The tick dawn begins every cell is at least dim (29 dim, 20 bright: the torches' patch over the dawn's base light) and the party shows. When day begins, 60 ticks later, all 49 cells are bright, as they are by day before the night was poked. Confirmed in the emulator.
- **So** the longplay's room most likely lit up because dawn came while the party walked in: a dawn lights the whole room within one tick, and the day follows about 5 s later **[inferred]**: the longplay's clock wasn't read, but nothing else in the game lights the room.
- **Harness note:** the light grid read while the game recomputes it can show a half-done state (all base light with no torch patch, or the old rows below the new ones); those reads were one tick long and are left out above.

**Visibility uses the same tree** (`$C3A4`, intensity `$50` from the leader's cell): 113 cells in open ground, cut by walls. Its extent is x/y within 6 of the leader's cell, rows 1-7-9-11-11-11-13-11-11-11-9-7-1. The visible bit is bit 7 of `map_slots` (`map_flags` + `$34B58`, `$C3FE`), not of the light/flags plane. It ignores light: the set is identical in total darkness (palette 0), with LIGHT at level 4 and with a lit torch in hand (confirmed in the emulator, R1_magic_1).
- **Clicks:** a click on a cell outside this set is ignored. Shadoworlds' head-lamp beam aim obeys the same rule: its cursor handlers test the same `map_slots` bit 7 (SW `$C3E0`/`$C576`; shadoworlds-mechanics.md).
- **Formation:** followers outside it aren't moved.
- **Portraits:** members outside it are dimmed.

It is recomputed when the view recentres and when the leader changes cell.

**The member light flag** (ctrl `+0x2A` bit 0, `$E2C0`) is set while a LIGHT spell runs or a lit emitter is in slots 0–15. Its only effect: such a member sets `light_dirty` when changing cell. Lifting a lit torch onto the cursor clears the flag at once.
- **A lit torch inside a carried chest** lights the cell but doesn't set the flag, so the light lags. This is reachable only by a RAM edit (see above). Seen in the emulator with the torch relit by poke: at fuel ≥ 20 the lit patch stays where it was while the carrier walks, and catches up only when the view scrolls, exactly when the scroll counter `$12898` goes from 6 to 5 (R1_party_6 memwatch, R1_party_9; `tools/retail_cases/R1_party_9.py`). At fuel < 20 the torch's own tick sets `light_dirty` (`ttorch+$1BE`), so it follows within 1–2 ticks. The torch burns there normally, and the chest is not an emitter.
- **Harness note:** P1, P2, P3 and P8 ran with `light_dirty` poked to `$FFFF`. `light_update` (`$180EA`) only decrements it, so the light was recomputed every tick until the first scroll cleared it.

**Reading needs light.** Examining a sign in a cell with light 0 draws the message box in colour 7 on colour 7: solid black, with no readable text. The same sign by day shows its text on the usual beige box (confirmed in the emulator, P8; `tools/retail_cases/P8.py`; the box and the light test: [ui.md](ui.md), Messages).
- **Shadoworlds** draws its examine box with a black interior, a blue bevelled frame (highlight `$68E`) and green text (`$262`). The game is paused while it is shown (tick 166 held for 1.5 s; shadoworlds.md).

### Drawing

The picture shows exactly the three cell levels. Nothing is shaded per pixel and nothing blends between cells: each floor tile and wall face is one of three pre-remapped copies, and each object is drawn either in its own colours or as a black shape.

**The three copies.** At level load every resident floor tile (slot `$300` bytes) and wall tile (slot `$780`) is decoded, copied three times, and each copy remapped through one 16-entry index table (`$3D3A`; floors at `$3BD4`, walls at `$3CF6`). Copy 0 uses `$3AF0` (dark), copy 1 `$3B00` (dim), copy 2 `$3B10` (full). The same bytes are in DOS `MAIN.EXE` at 0x1FBBA. **[static]**

| source index | 0 | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 10 | 11 | 12 | 13 | 14 | 15 |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| dark `$3AF0` | 0 | 7 | 7 | 1 | 7 | 7 | 1 | 1 | 7 | 7 | 15 | 15 | 7 | 15 | 15 | 1 |
| dim `$3B00` | 0 | 7 | 1 | 3 | 1 | 14 | 2 | 2 | 7 | 15 | 10 | 5 | 7 | 5 | 5 | 2 |
| full `$3B10` | 0 | 1 | 3 | 8 | 2 | 8 | 3 | 12 | 7 | 5 | 6 | 14 | 15 | 4 | 10 | 9 |

- **The full table is not one-to-one** (sources 3 and 5 both become 8, sources 2 and 6 both 3), and the dim colour of each pair differs. So the dim picture can't be computed from the full-light colours alone; it needs the tile's source indices, i.e. its own copy.
- **Dark is near black.** The dark table sends every colour to 7, 1 or 15. In all five Shadowlands palettes colour 7 is black and colours 1 and 15 are near black, no channel above 2 of 7 (ST `$011` dark teal and `$210` dark brown in palette 0, the dungeons; `$110` and `$210` in palette 1, outdoors). In the captures (LIGHT, below) level 1 at night is 75 % black, 20 % (68,34,0) and 4 % (34,34,0), mean luminance 12 against 72 by day; a dark dungeon is mostly (0,34,34) dark teal and black, mean luminance 17–19 (the Amiga shows the ST colours doubled into 4 bits). What stays is a faint outline of the floor pattern and the wall courses.
- **Dim** keeps the art readable in darker, hue-shifted colours (level 1 at dawn: mean luminance 43). **Full** is the art's natural look.

**Floors** (`draw_floor` `$9FB4`, its full pass `$A08C`): the cell's bits pick the copy at the floor slot + `bits << 8`. A cell outside the level proper (view class `$278BA+$140` bit 7 clear) instead draws the beyond tile `$26B12` with no remap at all: its source colours 7 and 15, black and dark brown, at every light level and time of day. **[static]**; seen in the LIGHT captures (the brown speckle in the corner of the dungeon shots).

**Walls** (`draw_walls_full` `$A13A`, `draw_walls_incremental` `$A1E2`): per view cell, the cell's bits pick the copy offset 0, `$280` or `$500` (`$A132`), and with it the cell draws its own north wall and the west wall of the cell east of it (x+1). These are the two faces the fixed view sees: the north edge's face turned to +y and the west edge's face turned to −x. **So every visible wall face is lit by the cell in front of it**, on the side it faces; the cell behind the wall plays no part. A corridor's far wall is lit by the corridor; its near wall shows the light of the cells outside the corridor (in the captures it is cut away near the party). Cut walls (the colour 11 line, `$A344`/`$A35E`) are drawn the same at any light. **[static]**, consistent with every capture.

**Objects** (`draw_object` `$D76E` → the blitters at `$6150`, `$62AC` and their clipped and party variants, which all make the same test): the light is that of the object's own cell (map flags at the record's `+0x02`/`+0x04` cell, kept in `$62AA`). **[static]**, confirmed in the emulator (LIGHT).
- **Light 1 or 2:** drawn normally, in its own colours. Objects have no dim version: a member, a monster or an item in a dim cell looks exactly as in a bright one.
- **Light 0:** a silhouette. The blit builds a mask from the four planes and fills it with planes 0–2 set and plane 3 clear (`$68F2`/`$6C08` → `$8B9E`/`$8F7A`, minterms `$DFC` and `$D0C`): colour 7, black. Members, monsters, trees and items in the dark are black shapes, seen against the dark floor's teal or brown outline (FINALROOM, LIGHT).
- **Never blacked out:** modules with class byte `+0x24` bit 2 (class word bit 10, `$614F`): the doors (`tdoor`, `tnsdoor`, `tsdoor`, `tsdoor1`) and the teleporter; and records with `+0x15` bit 7 (drawn unshaded: spell projectiles, monster fireballs, a casting member; magic.md). In the captures a closed door in a dark cell shows its planks and studs in full colour beside members drawn black.
- **An object in teleporter contact** (record `+0x14` bit 2, `$614E`) takes another path at any light: a silhouette in colour 8 (`$8B8E`, `$8F6A`: planes 0–2 clear, plane 3 set), a pale colour in every palette (`$677` in palette 0) **[static]**.
- Lit emitters light their own cell (a one-cell mark or a spread with a bright centre), so a lit torch or fireball is never blacked out.
- **Not affected by light:** the panels, portraits, cursor and the cut lines.

**Shadoworlds** draws the same way (floor `$B126`, the object test at `$F31A`/`$F41A`) with its own three tables at `$4416`/`$4426`/`$4436` (made by `$46AA`; DOS `SW.EXE` 0x2447A). Its tile art uses another index space, so Shadowlands' tables give it wrong colours (its station grid comes out green instead of blue). Its beyond tile is drawn as copy 0 of the level's beyond floor tile, the dark copy (`$4586` stores the slot base; `$B140`) **[static]**. Its never-blacked-out modules are the same doors, the teleporter and `fountain` (class `$4E00`).

| source index | 0 | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 10 | 11 | 12 | 13 | 14 | 15 |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| dark `$4416` | 0 | 7 | 7 | 7 | 7 | 3 | 2 | 12 | 7 | 2 | 7 | 7 | 7 | 15 | 5 | 13 |
| dim `$4426` | 0 | 2 | 7 | 15 | 7 | 14 | 3 | 3 | 7 | 15 | 13 | 2 | 2 | 5 | 4 | 6 |
| full `$4436` | 0 | 12 | 13 | 11 | 2 | 8 | 14 | 1 | 7 | 5 | 6 | 3 | 15 | 4 | 10 | 9 |

**Reference captures** (`tools/retail_cases/LIGHT.py`, `LIGHT_L1.py`; screenshots, the light bits of a block of cells per scene, the visible set and the raw map flags in `assets/analysis/skr/checks/LIGHT/<scene dir>/log.txt`). Confirmed in the emulator:
- **`corridor/`** (retail level 2's tiles and palette as level 1, walls redrawn: a one-cell corridor with a lit wall torch at fuel 36): `corridor.png`, the torch lights 5 bright cells and 2 dim, along the corridor only. The walls' faces and floor show the three copies side by side; members in the bright and the dim cells are drawn alike; the far member, in the dark, is a black shape. `corridor_dark.png`: the torch out, everything dark.
- **`room/`** (a 10×11 room with a closed door in its east wall): `room_torch.png`, the leader holds a lit torch: 21 bright, 16 dim (the 5×5-less-corners patch and its rim), a member in the dark drawn black while the door in the dark is drawn in colour; an item in a dim cell in colour. `room_dark.png`: total darkness, all four members black shapes, the door still in colour. `room_light60.png`: the leader's LIGHT at `$60`: the room fills (96 bright, 11 dim in the block, nothing outside its walls).
- **`l1/`** (retail level 1 at the start, monsters hidden): `day.png` all bright, `dawn.png` all dim (base light 1), `night.png` all dark with the party and the trees as black shapes, `night_torch.png` the leader's torch: 21 bright, 16 dim.

### Day and night
`$B608`, at the start of every game tick:
- It counts a phase countdown (`$358CE`) down; at 0 it advances the phase (`$358C8`: 0 dawn, 1 day, 2 dusk, 3 night) and sets `light_dirty`.
- **Phase lengths** (`$B63E`): dawn 60, day 16250, dusk 60, night 16250 ticks.
- **Base light per phase:** dawn 1, day 2, dusk 1, night 0.
- **New game:** the game starts at the beginning of day: phase 1 with countdown 16250 (set at `$3846`). A save keeps the phase.
- **A full cycle** is 32,620 ticks. On level 1 (about 11.5 ticks per second) day and night last about 23 minutes each, dusk and dawn about 5 s, the full cycle about 47 minutes.
- All of this is confirmed in the emulator (T5; `tools/retail_cases/T1_T8.py`): day to dusk and dusk to night were timed on an idle run, dawn and dusk measured at 60 ticks, and the night view is dark except near the wall torches.
- **Effect:** only the outdoor levels show it. On level 2 a natural dusk and night (the countdown run out) changed no light bit and no pixel (T5; confirmed in the emulator, R1_party_3), as `light_reset` applies the phase only when `$3381C` == 1.

### Torches
- **The module:** box 40, class `$6905` (carryable, wall-mountable, melee 1–8, emitter), weight 3.25 kg.
- **Placed torches:** 113, all lit and wall-mounted, fuel 36 (102 of them) or 99 (11), plus 3 hidden.
- **Burning** (`ttorch+$112`, every 2nd game tick): a lit torch that is carried, or lies loose, loses 1 fuel per 46 torch ticks = **92 game ticks**. On a wall it never burns.
  - **A 36 torch lasts 35 burn steps:** 3220 ± 8 ticks from pick-up, since the first step comes at the phase of the torch's own counter (84 ticks after the take in one run), then one every 92 ticks exactly. It goes out 8 ticks after reaching fuel 1. That is about 4.4 minutes at 12 ticks per second. A 99 torch lasts about 9016 ticks, about 12 minutes.
  - Confirmed in the emulator (T3; `tools/retail_cases/T1_T8.py`): 3212–3228 ticks over three runs, the light steps below, and a wall torch left at fuel 36 throughout.
  - **A frozen torch never burns.** A lit torch frozen by a hidden teleporter (`+0x14` bit 7) keeps its fuel, in the air or carried, because its tick is skipped at `$FAAC` (confirmed in the emulator, R3_interaction_2; interaction.md).
  - **Fighting** with a torch wears its fuel on top of the burning, and an unlit torch wears without burning (combat.md).
- **Light by fuel** (table `ttorch+$28A`):

  | Fuel | ≥ 20 | 16–19 | 8–15 | 3–7 | 2 | 1 |
  |---|---|---|---|---|---|---|
  | Light | `$24` | `$20` | `$16` | `$0E` | 0 (own cell only) | out |

  At fuel 1 the lit bit (`+0x15` bit 6) clears. A burnt-out torch (fuel 1) can't be relit; an altar refills it. A torch at fuel 2 can still be relit.
- **Lighting and putting out** (`$A88E`): hold the attack/use panel button with a torch in hand. The hold counter `$A95A` counts interrupt calls and fires past 30: about 0.6 s, or about 11 game ticks. The latch `$A958` allows one toggle per hold.
  - **Putting out:** the intensity fades by 16 per game tick (36 → 20 → 4 → 0), then the lit bit clears.
  - **Lighting:** the lit bit is set at once with intensity 0, then the intensity rises by 16 per tick to its level (0 → 16 → 32 → 36).
  - The lit patch follows within the same tick. Confirmed in the emulator (P2; `tools/retail_cases/P1_P2.py`).
- **Other ways a torch goes out:** putting it in a chest (confirmed, P3), and the DARKNESS spell.
- **Taking a wall torch frees a monster it holds.** A light-bound monster held by a wall torch is freed when the torch is taken (confirmed in the emulator, R4_monsters_3; monsters.md).

## The party's records

**Member record** (objects 0–3; see combat.md for the combat fields):

| Field | Meaning |
|---|---|
| `+0x02` / `+0x04` | position. A new game puts the party on the start cell at quarter-cell spots: `party_place_start` (`$42AC`) reads the cell from `$37012`/`$37013`, bytes `$3A`/`$3B` of `sprites.pak` (in the unused tail of its chunk index): cell (12, 17) on level 1; members 0–3 at (`$40`, `$40`), (`$C0`, `$40`), (`$40`, `$C0`), (`$C0`, `$C0`) in it **[static]**. |
| `+0x07` | b0 bow mode, b1 arrived, b3 formation follower this tick, b5 asleep, b6 overloaded |
| `+0x0C` | module `tplayer` (`$18906`) |
| `+0x14` | b1 walking, b4 take action, b5 formation leader, b6 put-down action |
| `+0x15` | b0 operate, b2 … with the hand item, b4 attack, b5 examine/consume, b6 casting, b7 drawn unshaded |
| `+0x16` | ctrl pointer |
| `+0x1A` | weight 90 (22.5 kg); ×4 on floor plates |
| `+0x1B` | relative level (0 = here) |
| `+0x23` | detour countdown |

**Control block** (additions to combat.md):

| Field | Meaning |
|---|---|
| `+0x08..+0x26` | slots 0–15, a ring; slot 0 = the hand |
| `+0x2A` | b0 emits light; b1/b2 the action's wall side (north/west); b3 examine two-step toggle; b4/b5 light rising/fading; b6 casting from a book |
| `+0x2C` / `+0x2E` | put-down point |
| `+0x32` | map-flag cell pointer of the member |
| `+0x54..+0x58` | portrait position in the view |
| `+0x5C` | **absolute level** of the member |
| `+0x78` / `+0x7A` | portrait position in the inventory screen |
| `+0x7C..+0x83` | name, 8 characters |
| `+0x90..+0x96` | character-creation sliders |
| `+0xA0` | carried weight (1/4 kg) |
| `+0x3A`, `+0x4E`, `+0x4F`, `+0x6A` | hold values in the templates; no reader found |

**DOS uses the same layout** (confirmed in play with a memory editor): records with stride `0x30`, HP at `+0x20` (DOS data address `0x1D4EA` + `0x30·n`), and control blocks with stride `0xA2`, FORCE (the DOS sheet's "energy") at `+0x52` (blocks at `0x1D260` + `0xA2·n`).
- **DOS globals** (`MAIN.EXE` image offsets, file − `$200`; combat.md): dead mask `[$4817]`, leader number / pointer `[$4818]` / `[$481A]`, level-leave mask `[$4800]`, object table `DS:$61BA`. The game-over countdown at `$0845` runs 40 iterations, as on the Amiga.

**Where they live.**
- **Working copies:** objects 0–3 at `$44E20`.
- **Persistent copies:** the record templates `$35580` and the ctrl blocks `$35640`, both inside the saved block. Every game start or load copies the templates into objects 0–3 (`$42EA`); saving copies them back.

**Global state** (all saved):

| Address | Meaning |
|---|---|
| `$358DA` | current level (0-based) |
| `$358DE` / `$358E0` | leader number / leader record |
| `$358D0` | member shown in the inventory screen |
| `$358DC` | portrait "unavailable" mask (cell not visible, except the leader; plus away members) |
| `$358DD` | dead mask |
| `$3557C` | away mask (member on another level) |
| `$3557D` / `$3557E` | level change pending / target |
| `$35356` | active formation, 2 × 16 bytes, copied from a preset bank (`$3529A`, preset `$35354`) chosen in the inventory screen |
| `$358C8` / `$358CA` / `$358CE` | day phase / tick counter / phase countdown |

**The template party** (image `$4EAD8`/`$4EB98`):

| # | Name | Combat level | Magic level | Strength (= max) | HP (= max) |
|---|---|---|---|---|---|
| 0 | MAGICIAN | 1 | 2 | 14 | 16 |
| 1 | WARRIOR | 2 | 1 | 20 | 20 |
| 2 | ORC | 2 | 2 | 17 | 17 |
| 3 | PRIEST | 1 | 2 | 12 | 18 |

**Names from the manual** (manual cross-reference, [manual.md](manual.md), The party): it names three of the four chosen adventurers, Rathor ("a powerful cleric": PRIEST), Helver and Nanock (of Duannar), without saying which template is which; Helver as MAGICIAN and Nanock as WARRIOR is a weak guess.

All four start with food 70, water 70, FORCE 70, armour 0, no XP, empty slots, facing 4, and the countdowns 600/500/700.

**DOS port difference** (seen in play, then found in the data): `MAIN.EXE`'s record templates (both copies, `0x10EEE` and `0x186BC`, by the name's file offset) give every member **current HP 20**, while max HP stays 16 / 20 / 17 / 18. So three members start above their maximum. Regeneration leaves the excess alone (it only adds while HP < max), and the healing potion or HEAL caps at max, so healing an overmax member lowers HP. The Amiga templates have HP = max. The same templates also give every member **combat level 1** (record `+0x24`; DOS data `0x1D50E` + `0x30·n`), where the Amiga has 1, 2, 2, 1. The intended 1/2/2/1 survives in both versions in ctrl `+0x3A`, a field nothing reads.

**Character creation** (relocated code `$38B04`). The first time a member's creation panel is shown, its four sliders are randomised:
1. Each slider gets `(rng mod 100) + 1`.
2. A target total T = `(rng mod 51) + 125` is drawn.
3. The sliders are raised or lowered one point at a time, round-robin, until they sum to T.

The sliders map onto combat level 1–3, magic level 1–3, strength 5–20 and HP 10–30 (combat.md). A shared total of 125–175 means a strong character is weak elsewhere.
- **The sliders can't be edited.** Clicking or dragging on the bars changes nothing; nothing writes ctrl `+0x90..+0x96` except the randomiser.
- **The '?' box** above the bars re-rolls all four with a new total T (`sub_38be0`, also reached from `$33806`). So totals differ between characters and between rolls, and within one roll the four always sum to T. The first-showing roll happens once per member (`sub_38dbc`, `bset` at `$53320`).
- **The RNG isn't seeded from time:** the roll sequence was the same in two separate boots.
- Confirmed in the emulator (P5; `tools/retail_cases/P5.py`): 13 totals from 129 to 165, each the sum of its four values.
- **Names** (`$38E22–$38FB4`): the player types into an 8-character field ("type name" box). Keys come from the last raw key `$169A8`: a key is taken on the second frame it is held, then repeats every 11 frames. A name can hold A–Z, the digits (main row and keypad 1–9), space and `- = \ [ ] ; ' , . /`; the name font is upper case only and draws `\` as £. Shift selects the map at `$27222`, but it is identical to `$271B2`, so Shift changes nothing (Shift+Q gave Q, Shift+1 gave 1). The keypad's 0 . / * - + Enter, the ` key (raw 0 means no key, `$38EEE–$38EF6`) and the cursor keys give nothing (confirmed in the emulator, R2_party_4; `tools/retail_cases/R2_party_4.py`). Backspace (`$41`) deletes the last character; typing past 8 overwrites the 8th. Return (`$44`) writes the field into ctrl `+0x7C`, centred and space-padded ("TEST" → "  TEST  "); the field keeps its text and can be edited and committed again. Another member's portrait starts that member with an empty field. Confirmed in the emulator (R1_party_8; `tools/retail_cases/R1_party_8.py`).
- **Faces:** the upper four of the five icons left of the bars are face-part selectors. A left click cycles one part forward and rebuilds the portrait in place in `party_faces` (`$35958`; `$3365E` composes 1440 bytes per member from the part words at runtime `$534DC`, 10 bytes per member). Right clicks do nothing. Icon 0 (top) changes word 4, icon 1 word 2, icon 2 word 3, icon 3 word 1 (7 → `$FFFF` → 0). Confirmed in the emulator (R1_party_8). The fifth icon (a dagger) has no click zone: the creation zone table (runtime `$5348A`, image `$338B2`) holds ten zones, the four portraits, the '?' box (214, 0), the four face icons (x 122) and "Enter the Shadowlands" (252, 98). The dagger, at about (132, 120), is outside them all. Word 0 selects part 0, the 60-row base head (runtime `$5352C`, a single frame), drawn first: no icon changes it and every member has 0 (image `$33904`). Member 0 has six hair styles (R1_movement_1; movement.md).
- **Leaving creation** asks "save the game since these are new characters?" (yes/no), then warns "characters will be lost if game is not saved" (save/continue) (R1_movement_1).
- Portraits (`faces.dat`) are loaded only on a fresh start and saved with the game.

## Food, water, rest
**Metabolism** (`$FB62`, each game tick, for living members on this level):

| Countdown | Awake | Asleep | Effect |
|---|---|---|---|
| food | 600 | 60 | food −1 |
| water | 500 | 50 | water −1 |
| regeneration | 700 | 100 | food and water both > 0: strength +3 up to max, then HP +3 up to max |

- **Starvation:** if food or water is 0, the regeneration tick takes strength instead (−1, or −3 if both are 0, down to 1). At strength 1 the same amount becomes damage (through FORCE; combat.md).
- **Dead or away members** don't eat, drink or heal; their countdowns freeze.
- **From 70,** food lasts 42,000 ticks and water 35,000: about 57 and 48 minutes in dungeons (12.2 ticks per second), about 60 and 50 minutes outdoors (11.5). One food point is about 49 s.
- Confirmed in the emulator (T4; `tools/retail_cases/T1_T8.py`): in an idle new game food first dropped at tick 601 and then exactly every 600 ticks, water at 501 and every 500. With both at 0, starvation drained strength and then HP until all four died.
- **Sleep** (`$E250`, the inventory screen's eye button, (125, 165)): asleep bit `+0x07` bit 5, script `$13`, tick period `$22` (every 35 game ticks), the fast countdowns above.
  - An asleep member can't take commands. Monsters can still target it.
  - **Leaving the inventory screen doesn't wake it.**
  - **Waking:** damage that gets past FORCE, or any main-view panel button of that member. The wake half of the script (`$1308`/`$1309`, about 10 ticks) plays, then the member is idle.
  - Confirmed in the emulator (P4; `tools/retail_cases/P4.py`): asleep, a hurt WARRIOR at full strength gained HP +3 every 100 ticks (5 → 20 in about 500 ticks), food dropped every 60 ticks and water every 50; a panel-button click woke it at once.
- **There is no other rest, and no poison or disease status.**

**Eating and drinking** (`$10904`):
- **Food** adds its `+0x1E` to food (cap 70) and is destroyed. Most food has 50 (72 of the 75 active rations; inactive ones on levels 4 and 8 hold 4–50).
- **A flask's frame** chooses the potion. Drinking turns it into an empty flask (frame 0):

  | Frame | Potion |
  |---|---|
  | 1 | water = 70 |
  | 2 | FORCE + power (cap 70) |
  | 3 | strength + power/4 (cap 99) for 1300 ticks |
  | 4 | armour + power/4 (cap 99) for 1200 ticks |
  | 5 | HP + power (cap max) |

  - In the data (all power 50): empty ×7, water ×3, FORCE ×3, strength ×4, armour ×3, heal ×3.
  - Drinking plays sfx `$0B`, eating sfx `$12`.
- **Ways to eat or drink:**
  - panel button 6, with the item in hand (immediate);
  - the inventory "mouth" zone;
  - examining food or a flask on the floor: the member walks there and plays the eating script.
- **Fountains:** examining one sets water to 70. Using an empty flask on one fills it with water. Fountains never run dry (32 active, on levels 2–11).

## Inventory
- **Units:** weights are in 1/4 kg; the panel prints "WEIGHT: 000.00 KG."
- **Slots:** 16 slots, 0–15, form a ring with slot 0 as the hand. Slot 16 holds a shield. There are no other worn or belt slots.
  - The inventory screen draws the hand at (140, 48) and slots 1–15 as a backpack grid.
  - Beside each portrait it shows that member's hand and shield boxes.
- **Picking up** (`$13B96`): the new item goes into the hand, and the old hand item moves to the first free slot.
  - **Full pack:** the old hand item is put down where the new one was. A torch taken from a wall swaps into the wall sconce.
  - There is no weight test; encumbrance only slows.
  - **Quirk:** the carried bit is set before the hidden test, so a failed take of a hidden object leaves it marked carried.
- **Putting down** (`$13CA2`): the hand item goes to the clicked point. Slots 1–15 then move up, so slot 1 becomes the hand.
  - Only torches can be put on walls.
- **Rotating:** panel buttons 0 and 1 rotate the ring forward or back, one step per click. Empty slots rotate too.
- **Carry sync** (`$10A5E`, every step, take, landing): every carried item, and the contents of carried chests and books, takes the member's position, level and transit. Carried bones drag their dead member along; loose bones do too (Levels, saving, the end).
- **Encumbrance** (`$E178`, every tick, all four):
  - **Weight:** the sum of the 17 slots, plus container contents recursively, with bones ×4.
  - **Overloaded:** weight > `(strength + 30)·4`. The member then walks at half step.
  - **Strength:** the current value counts, so potions raise capacity and starvation lowers it.
  - **Bones:** carrying a dead member's bones (90 kg) overloads anyone with strength ≤ 59.
- **The inventory screen** (`$E5AA`, opened by right-clicking a living member's portrait: UI mode `$B`, `inv_shown_member` `$E312`) runs its own loop. Game ticks, damage, light and gates continue; there is no 3D view and no level change.
  - **Closing it:** it closes when the shown member starts dying or falling. On exit the shown member becomes the leader.
  - **Disk menu** (the third button): "Save or Load ? [Save][Load][Cancel]". Load warns that the current game will be lost, then the main loop shows "Click to load saved game" and loads.
  - **Containers, giving and the FORCE button:** interaction.md.

## Commands and the leader
**The command queue** (`$33960`, 6 entries, one per command):
- **Building:** the cursor modes and panel buttons build the commands, always for the **leader**.
- **Running:** `cmd_process` takes each command off the queue and runs it only if the member's script is < 2. A busy member's command is dropped.

| Command | Handler | What it does | Built by |
|---|---|---|---|
| 0 walk | `$13508` | walk to a point | floor click (modes 2/4); mode-6 click on a party member; formation |
| 1 take | `$13518` | walk, then pick up (script 7/8/9) | mode 3, a carryable item |
| 2 put down | `$1353E` | walk, then put the hand item down | mode 5, a point near the leader (of the two distances, the larger + the smaller / 4 < `$100`, `$B4E4`–`$B506`) |
| 3 operate | `$13562` | walk, then a use request without an item | mode 3, a lever or brick |
| 4 use on | `$1358E` | walk, then a use request with the hand item | mode 6, an altar, fountain, lock or slot (interaction.md) |
| 5 throw | `$135BA` | throw the hand item (movement.md) | mode 5, a point at least one cell away |
| 6 attack | `$136FA` | combat.md | mode 6 |
| 7 examine / consume | `$1379C` | read a sign, drink at a fountain, eat or drink an item | mode `$A` |
| 8 cast | `$137C2` | magic.md | mode 6 with a spell item |

**Cursor modes** (table `$AB9C`): 0 idle, 1, 2/4 walk, 3 take/operate, 5 put/throw, 6 attack/use/cast, 7 member unavailable, 8 modal, 9 "button held", `$A` examine, `$B` inventory, `$C` ring rotation.

**Panel buttons** (table `$A800`; they are zones on the member's panel figure, lit while their cursor mode is on: [ui.md](ui.md)). Every press first wakes the leader and **cancels its pending action**: it clears the walk and action bits, bow mode and the arrived bit, and resets the script unless the leader is asleep (`$AA28`).

| Button | Effect |
|---|---|
| 0 / 1 | rotate the inventory ring |
| 2 | walk cursor (clears the formation-leader bit) |
| 3 | attack/use cursor; held with a torch in hand: light or put it out |
| 4 | put/throw cursor if there is a hand item in mode 6, else the take cursor |
| 5 | walk in formation (formation-leader bit set; the others assemble around the leader at once: Formations) |
| 6 | eat or drink the hand item now; otherwise the examine cursor |

**Choosing the leader.** Clicking a portrait makes that member the leader, even if it is dead or unavailable (then the cursor mode is 7).
- **A dead leader stays leader on the Amiga.** `party_member_died` calls `$101BC`, which for the leader only clears the panel highlight, calls `api_52` and sets the cursor mode to 0. `$358DE`/`$358E0` don't change. Floor clicks move nobody and clicks on the dead leader's portrait do nothing, until the player clicks another member's portrait (confirmed in the emulator, C8; `tools/retail_cases/C8_C11.py`).
  - **Writers of the leader number:** only `$A68A` (a portrait click; member from the hit test `$AABA`), `$E832` (leaving the inventory screen) and `$11DBA` (the leader left the level). The listing also decodes an unreferenced copy of the portrait-click code as data at `$A792`. It is unreachable: nothing in the image refers to it (absolute or PC-relative), the only branch into it comes from inside it, and the code before it ends in `rts` (`$A790`).
  - **DOS is the same.** DOS keeps the leader number at DS:`0x4818` and the pointer at DS:`0x481A`; the leader-by-away-mask table at CS:`0x912A` matches `$11DD8`. Writers (image offsets): `0x8D10`/`0x8D16` (init), `0x292B`–`0x2935` (new-game party setup), `0x90FB`/`0x9105` (leader left the level, via the `0x912A` table), `0xB08E`/`0xB098` (inventory exit; also when the shown member's script is 3 or `$10`, or flag `[0xF756]` is set), `0xEDA8`/`0xEDB2` (portrait click), and `0xEEAB` (pointer refresh). None is death code. The bones code `0x6B92–0x6C0D` mirrors `party_make_bones` and only ORs the dead mask (`0x6BEC`); the leader-left routine `0x909E–0x9110` is driven by the away mask only, as on the Amiga (`$11D48`).
  - Confirmed in DOSBox (R2_party_5; `tools/retail_cases/R2_party_5.py`): with the leader's HP set to 0, the body dropped (script 3, bones after 0.44 s, dead mask 1), and DS:`0x4818` stayed 0 and DS:`0x481A` stayed `$61BA` for 25 s. The away mask and the inventory member DS:`0xCE20` didn't change. An earlier report from play, that control passed on as soon as the body dropped, probably came from player input such as a portrait click **[inferred]**.
  - **DOS input side, also the same.** The death path (`0x5FE4–0x6003`) checks for the leader, clears `[0x481C]`, calls `0xEB2D` (the counterpart of `api_52`) and sets the cursor mode `[0xC40E]` to 0 (the counterpart of `ui_block+$112`). The click dispatch (`0xEEB0–0xEF36`, the counterpart of `$AAEE`) calls a handler per mode from the table at CS:`0xEF43`. The handlers for modes 0 and 1 (`0xEF5F`) are a bare `ret`. A click on the dead leader's own portrait (`0xED8B–0xEDD4`, dead mask `[0x4817]`) sets mode 7, whose handler (`0xEFBD`) only goes back to mode 0 when the button is released. So floor clicks move nobody. The dead record also becomes hidden (type −1, 0.44 s after the death in R2_party_5) and hidden records don't tick **[inferred for DOS]**. R2_party_5's control click on the floor failed for the same reason: after quick start the cursor is idle (mode 0, set at `0x4BB`, or 1 at `0x8D51`) and no walk cursor had been chosen. Code read; not run in DOSBox.
- **Object 4 can't be attacked by clicking.** `ui_cmd_attack` (`$AFBA`, `cmpi.l #$44F10,d2; bcs $AFCE`) treats every record below `$44F10` as a party member and builds a walk. The bound is probably off by one for `$44EE0` (members only) **[inferred]**; it is the only use of `$44F10` in the program.
  - **A creature can be object 4 in real play.** No creature is ever allocated: `object_alloc` (`$11120`) is called only for arrows, bones, spell objects and monster missiles. Packing puts carried items first, then objects on other levels, then the level's records in order (see Level persistence). So an empty-handed party, with nothing parked on other levels, entering a level whose earlier records were all carried off or consumed finds that level's first creature at index 4. A creature sent to another level by a teleporter would also come first.
  - **On retail data only level 2 allows this.** Every other level has a fixed record (stairs, door, slot, tree, sliding door, teleporter) before its first creature. Level 2's first creature, monster7 (record 8), is preceded only by carryable items: 2 chests with a flask, dagger, key and food, then a staff and a stick.
  - Confirmed in the emulator (R4_party_1; `tools/retail_cases/R4_party_1.py`): after a dagger round trip between levels 1 and 2 the monster was object 4 (`$44EE0`). An attack click queued 26 walks and no command 6; the HP stayed 231. The control with the monster at object 5 queued 17 command-6 entries, and the leader punched it from 300 to 231.
- **A leader who leaves the level** while others remain is replaced by the lowest-numbered member still present, dead or alive (P7).

## Levels, saving, the end
**Changing level is per member.** Stairs, exits, pits and teleporters each hand over one member (movement.md).
- **Landing** (`party_land`): sets ctrl `+0x5C` = the destination level, then `api_96` (`$11D48`).
- **Back on the current level:** the away bit is cleared.
- **On another level:** `+0x1B` = the difference, the carried items follow, and the away bit is set. The member stays in the global object table, frozen: no tick, no metabolism, no light, invisible to anything that tests `+0x1B`. Its effect timers still run.
  - **Area effects still hit it.** A blast at its coordinates on the current level hits the away member, and `party_apply_damage` (`$1143A`, which tests only the dead mask) applies the damage at once although the member has no tick (R1_magic_3: FORCE 70 → 42, HP 200 → 174).
  - **It doesn't die while away.** At HP 0 it stays type 0, script 0, dead mask 0 (120+ ticks watched). The death script starts 1 tick after the game switches to its level, and the bones appear 10 ticks later (confirmed in the emulator, R1_magic_3b; magic.md).
  - **Nothing can heal an away member.** Its portrait's inventory button (`$A6CE`) refuses a member with HP 0, dead or away (`$A6F6–$A710`), and so does the inventory screen's member switch (`$EAAE`). Target spells can't pick it (`$B2A4` skips `+0x1B` ≠ 0). Any switch to its level starts its death, including the rest of the party walking down the stairs: switch at tick 1396, death script at 1397, bones at 1406 (confirmed in the emulator, R2_magic_2; `tools/retail_cases/R2_magic_2.py`).
- **If all four are away,** the level switches to that level.
- **If the leader left,** the lowest-numbered member still present becomes leader.
- **Split party,** confirmed in the emulator (P6; `tools/retail_cases/P6.py`): one member who takes the stairs alone lands on the other level (`+0x1B` = 1, its away bit set, ctrl `+0x5C` = the new level). The view stays with the others, its portrait shows the away emblem, and its food countdown freezes. Clicking its portrait switches the level within a tick; the other three become away (`+0x1B` = −1) and freeze.
- **A dead member is never made "away" by landing,** since it doesn't move. So a party whose dead member's bones stay behind can change level only through the leader check below. Confirmed in the emulator (P7; `tools/retail_cases/P7.py`): as the three living members left one by one, the leader passed to the lowest member still on the level, ending with the dead one. The game then stayed on the bones' level (3300+ ticks watched) until a living member's portrait was clicked.
  - **After that switch the dead member is away:** the rebase sets its away bit and `+0x1B` (−1) like any object left on the old level.
  - **Carrying the bones fixes it.** `party_carry_level` (`$11C9C–$11CBE`, from `party_level_arrive`) gives the dead member its carrier's `+0x1B`, away bit and ctrl `+0x5C`. Each level entry re-runs `party_level_arrive` for all four members (`$11C40`, called at `$17FD0`), which clears the away bit of any member whose `+0x5C` is the new level. Confirmed in the emulator (R1_party_4; `tools/retail_cases/R1_party_4.py`): member 3 died on level 2 and was away when the game went back to level 1; member 1 carried the bones up, member 3 arrived with away clear, an altar there revived it with the away and dead masks 0, its food countdown ran again, and it then followed the party normally.
  - **DOS port difference.** DOS `0x909E–0x9129` is `party_level_arrive` and `0x913A` (called only from `0x4DF`) is the `$11C40` recompute. In the slot loop of the carry routine (`0x9161`), bones held directly in a slot get their member's `+0x1B` and ctrl `+0x5C` right, but the away bit uses a constant shift count: `mov cx,0x26; shl al,cl; or [0x4800],al` (`0x9191–0x9198`). On a 286 or later, DOSBox included, the count is masked to 5 bits, so it sets bit 6 (`[0x4800] |= 0x40`) instead of the dead member's bit. On an 8086 it sets nothing. Bones inside a bag use the member number (`mov cx,[di+0x26]`, `0x91E4`).
    - While a carrier is away with bones in a slot, `[0x4800]` can't equal `0x0F` (`0x90C4`, `0x915B`), and the leader-left lookup CS:`[0x912A + mask]` (`0x90EC–0x90F2`) reads past its 16-byte table into code.
    - Every level entry (`0x913A`) clears the mask and re-runs `0x909E` for all four members. That gives the dead member its right bit when its `+0x5C` differs from the current level, but sets bit 6 again for a carrier still away with bones in a slot.
    - **In DOSBox bit 6 has two outcomes.** The table bytes for masks `0x40–0x4F` are code bytes at `0x916A..`, and `[0x4480 + 2n]` holds `$61BA`/`$61EA`/`$621A`/`$624A` only for n 0–3. Mask `0x40` gives member 0.
      - A **non-negative byte writes a garbage leader**: mask `0x43` → leader 92 (`[0x4818]` = `0x5C`), pointer DS:`0000`; mask `0x46` → leader 8, pointer `0xDA68`. Others: `0x42` → 85/`0x400`, `0x45` → 125/0, `0x48` → 53/`0x2D00`, `0x4B` → 2/`0x621A` (a valid member by accident), `0x4C` → 11/`0x5BAE`, `0x4E` → 120/0, `0x4F` → 51/`0x40E6`. Within about 0.15 s the leader-level check reads a level through that pointer and switches to it (`0x2E00` for mask `0x43`, `0x900` for `0x46`). The load fails with "please insert game disk in disk drive"; retry and cancel both lead to "return to dos?", so the game can't go on. It doesn't crash outright.
      - A **negative byte forces a switch** (masks `0x41`, `0x44`, `0x47`, `0x49`, `0x4A`, `0x4D`). When the carrier is the leader and leaves first (mask `0x41`), the game switches at once to its level and leaves the two living members behind on level 0; after the switch the mask is `0x6`.
      - Confirmed in DOSBox (R4_combat_1, R4_combat_2; `tools/retail_cases/R4_combat_1.py`, `R4_combat_2.py`; logs in `assets/analysis/skr/checks/R4-combat/` `g92`, `g8`, `d3l0c0_012`). The control run without bones in a slot handed the leader on normally (0 → 2 → 3 as members 0, 1, 2 arrived) and switched at mask `0x0F`.
  - **Bones that move by themselves do the same.** A pit (`tpit+$194`), a teleporter (`ttele+$342`), a throw (`$DA6A`), a monster's carry (`$FD38`) and a transit end (`$FD74`) all call `contents_follow` (`$13D4A`, `api_9a`). For bones it gives the dead member the bones' position and `+0x1B`, sets ctrl `+0x5C` = current level + `+0x1B`, and runs `party_level_arrive` (`$11D48`): the away bit, a new leader if it was the leader, and a switch if all four are away. Confirmed in the emulator (R2_party_1; `tools/retail_cases/R2_party_1.py`): bones that fell through a pit to level 2 took member 3 with them (`+0x1B` 1, `+0x5C` 1, away mask `$8`). Clicking its portrait switched to level 2, and setting its HP to 1 revived it there (dead mask 0, food countdown running again). When the party went back to level 1 it stayed on level 2, away, its food countdown frozen. A revival never moves a member back: its `+0x5C` is the level it is on.
  - **The bones' tick follows them anywhere.** `party_make_bones` sets the bones' `+0x07` bit 1 (`$110C4`), so their tick (`tbones+$4C–$8A`) runs from the start and copies their position and map-cell pointer (ctrl `+0x32`) into the member every tick, carried or not. Seen in the emulator (R2_party_1): the dead member's position followed the bones in flight and on the floor.

**Level switch** (`$17D20`, `$18006`):
- **Packing:** the current level's objects 4..N are packed back into the in-memory `sprites.pak` buffer. Thrown items are landed first, except those frozen by a teleporter (see Level persistence).
- **Loading:** "Please Wait…", then the new level is loaded: record, map, tiles, gates, objects. Every object's `+0x1B` is rebased.
- **Timing:** the switch runs in the same main-loop iteration as the last member's departure (`$17D20`, after the game tick, before the event pass). The exit bump (`$10BBA`) moves the member and sets `+0x1B` (`party_level_arrive` `$11D48`) within the member's own step. So a zero-delay event is lost when the gate pass of the iteration before the departure queued it (press in tick N, last member leaves in tick N+1). Confirmed by a debugger trace (R1_logic_1; P10; logic.md).
- **The leader-level check:** runs when the leader changes, after falls, on level entry, and after some clicks. If the leader's level isn't the current one, the game switches. **So clicking the portrait of a member on another level takes the game there.**

**Saving** (`$159E8`, from the inventory screen): it checks or formats the save disk ("SAVE", "MS" mark), copies objects 0–3 into the templates, packs the current level, and writes **`saved.dat` = runtime `$35296`, 60,810 bytes**. The block holds:
- the templates and ctrl blocks;
- faces;
- the state variables;
- every level's object list as modified;
- the gate/logic buffer.

The RNG state (`$35376`) is in the block, and every writer of it is an LFSR step, so a load restores it exactly (confirmed in the emulator, R1_party_5; `tools/retail_cases/R1_party_5.py`).

It is the **only file the game ever writes**: `mmapNNN.pak` is never written, so map edge bits are rebuilt from the saved door objects on level entry. Confirmed in the emulator for a door (P9; `tools/retail_cases/P9.py`): a door opened by lever and gate was still open after save and load (frame 2, `+0x14` bit 4), its cell flag rebuilt as `$0A` (open) instead of `$06` (closed), and a member walked through. The door had been poked closed in RAM before the load, so the state came from `saved.dat`.

**The save dialogs** (inventory disk button → Save): "please insert disk for game save" (OK), then "please insert disk to save your game on" (Retry). A blank disk in DF0 is formatted by the game, which then writes `saved.dat`. The tick counter resumes from the saved value after a load.

**Loading** (`$1604E`): it checks the "MS" mark, reads `saved.dat`, waits up to `$5DB` frames or until the **Help** key is pressed (not a click; `$16096–$160A6`), then starts as usual (templates → objects 0–3, load level `$358DA`).
- Confirmed in the emulator (R1_party_5): a load takes about 31.6 s (1582 frames) without a key, and 1.76 s with Help pressed.
- **A new game** instead loads `sprites.pak`, `express.pak` and the faces, and places the party on the start cell.
- **The title menu** appears only on the first entry. Every later restart (game over, Quit) loads `saved.dat`, so there's no in-game way to start a new game. A reboot prompt (`$17E5C`, "Are You Sure You Wish To Reboot?") exists, but no caller was found.

**Winning.** Using the code-14 key on the code-14 lock (level 13: lock 12419, key 12418, carried by the Lyncher) clears `$32F9C` (`tlock`, `sf $3E(a6)`). After the next flip the main loop jumps to `$163D2`, which:
1. waits 150 frames;
2. loads `end.dat`;
3. plays the ending;
4. **hangs**.

The playback (`ending_play` `$16152`) takes d0 = play back afterwards, d1 = repeats, d2 = vblanks a frame (each frame held until the vblank counter `$32F9E` reaches d2, `$163A6`); the win path passes 0, 0, 50: the 66 frames forward once at one a second, silent [static]. Ours: the same timing after the same wait, skippable, then the main menu (D-C34; design.md, Intro and ending).

Confirmed in play (DOS): the code-14 lock plays the ending. Confirmed on the Amiga too (O16; `tools/retail_cases/O16.py`): the key is consumed and the lock opens about 30 ticks after the use command, the ending picture ("the end") appears within about 10 s, and the screen then stays on it. `$32F9C` reads `$80` afterwards: the win check is a `bset #7` (test-and-set, `$17D8E`) that finds the bit clear, sets it and jumps to the ending. Level entry sets the flag to `$FF` (`$17CA4`).

**Losing:** combat.md (all four dead → "YOU HAVE FAILED IN YOUR QUEST" → load the saved game). The game-over screen stops the tick counter (T4).

## Keyboard
The keyboard interrupt (`$16620`) writes `$FF` into `$4A3C + raw code` on key-down and 0 on key-up. The game polls single bytes. Key names assume the standard Amiga layout; the raw codes are certain.

| Raw | Key | Effect |
|---|---|---|
| `$23` | F | toggle footstep sounds (`$17F0E`, starts on: `$FF` → `$00` → `$FF`) |
| `$25` | H | **pause**: "PAUSED", no game tick, event or metabolism runs until H again |
| `$45` | Esc | switch between the two portrait layouts: a bottom row (panel zones at x 0/64/192/256, y 140) and the four corners ((0,16), (256,16), (0,140), (256,140)). The zone table `$12CDC` is rewritten at run time. |
| `$50..$54` | F1..F5 | choose formation preset 0..4 in the formation-walk cursor (mode 4); ignored in the walk cursor (mode 2); the lowest wins if several are down |
| `$44` | Return | confirm a one-button dialog |
| `$5F` | Help | end the wait after loading a saved game (confirmed: about 31.6 s without a key, ended at once by Help; R1_party_5) |

H, F, Esc and F1–F5 are confirmed in the emulator (P12; `tools/retail_cases/P12_P13.py`): during a 3 s pause the tick counter didn't move.

Character creation reads Shift, Return and Backspace for name entry.

## Formations
**Selecting the formation leg** (button 5, `panel_btn_formation` `$A9B4`) gives no order of its own: like every button it first cancels the leader's walk and action (`$AA28`), then sets highlight bit 5, cursor mode 9 → 4 (`$AD38`), the leader's formation-leader bit (`+0x14` bit 5) and clears that bit on the other members of the leader's grid (`formation_single_leader` `$1101A`). The bit alone does the rest: every tick the leader's tick (`$100F6`) runs the formation (`formation_issue` `$10D3E`, movement.md, Formation), whether the leader walks or stands, and each follower gets a walk to its grid spot around the leader's current position, turned by the leader's facing.
- **So the party assembles at once around the leader, who doesn't move.** A follower is skipped that tick (`formation_follow` `$10F46`–`$10F8E`) when it is away (`+0x1B`), asleep (script `$13`), out of the leader's sight (its cell's visibility bit 7 clear, `$10F6A`), has a take or put-down action pending (`+0x14` bits 4, 6), or has `+0x09`, `+0x14` bit 0 or `+0x15` bit 6 set; it joins once none holds.
- **Pressing it again** stops the leader where it is (the walk bit cleared) and the others re-assemble around that spot. The walk cursor (button 2) clears the bit; the others then stay where they are.
- **The leader's other walks drag the formation along:** with the bit set, a walk queued for the leader by anything (here a plain command 0) has the others follow it tick by tick.
- **The bit belongs to the member, not to the leadership** **[static]**. The leader's tick tests only the member's own bit (`$100F6`), so any member holding it runs the formation for its grid. A portrait click (`$A68A`) leaves the bits as they are, so after a leader change the old leader still pulls its grid, the new leader included. A follower handed a formation walk loses its own bit (`$10F90`), and opening the inventory screen clears the leader's (`$A71C`).
- Confirmed in the emulator (FORM; `tools/retail_cases/FORM.py`): preset 0, the members scattered within the leader's sight, the leader at (15.5, 18.5) facing south-east. The tick after the press all three followers were walking (follower bit `+0x07` bit 3); within 22 ticks they stood in single file behind it at (−0.375, −0.375), (−0.75, −0.75), (−1.125, −1.125) and had taken its facing; the leader never moved. Followers out of sight in a first run stayed put until the leader came near. Pressed again while the leader walked east, the leader stopped at once and the three lined up west of it within 12 ticks.

**Presets.** The formation is two 4×4 grids of member numbers, copied from a bank of 5 presets (`$3529A`, 32 bytes each; current preset `$35354`). F1–F5 or the inventory's five preset buttons choose one. The current grids are written back into the old preset first, so **edits are kept per preset** and saved with the game.

Initial presets (grid cell = member + 1; row 0 is the front when the leader faces north):

| Preset | Grid 1 | Grid 2 | Shape |
|---|---|---|---|
| 0 | `.1..` / `.2..` / `.3..` / `.4..` | empty | single file, member 0 in front |
| 1 | `....` / `.12.` / `.34.` / `....` | empty | 2×2 block |
| 2 | `1234` / `....` / `....` / `....` | empty | line abreast |
| 3 | `....` / `.12.` / `....` / `....` | `....` / `.34.` / `....` / `....` | two separate pairs |
| 4 | `1..2` / `....` / `....` / `3..4` | empty | wide square |

- **Grid cells are half a cell apart on the ground:** single file puts members 1/2/3 at 0.5/1.0/1.5 cells behind the leader, the wide square has its corners 1.5 cells apart.
- **Only the grid holding the leader moves** (movement.md). With preset 3, walking in formation moves only the leader's pair; members 2 and 3 stay put.
- All five presets are confirmed in the emulator (P13; `tools/retail_cases/P12_P13.py`).
- **The editor** (inventory screen, the two grids at y 131–164). Click a marker to lift it; click an empty cell to drop it, or an occupied one to swap. Closing the inventory while holding a marker puts it back.
  - **Retail bug:** after a swap, closing writes the held marker over the member just placed (the pointer `$E318` points at that cell; `$F168`, `$E970`). One member then ends up in neither grid and no longer follows.
  - Confirmed in the emulator (P11; `tools/retail_cases/P11.py`): in preset 0, swapping markers 2 and 3 and closing leaves grid 1 as `.1..` / `....` / `.3..` / `.4..`. Member 1 is in neither grid, stays behind on a formation walk, and reopening the inventory shows three markers. The close also leaves `inv_mode` (`$E238`) at 2.

## Level persistence
- **Packing** (`$100A`, at a level switch). Records are compacted into a work buffer in this order:
  1. carried items, with container contents;
  2. objects on other levels;
  3. the current level's objects.

  All references are rewritten, and levels become absolute. Only group 3 is crunched into the level's slot of the in-memory `sprites.pak` bank. **Carried items and objects sent to other levels stay in the global table** across the switch. An object sent to another level waits there until the party arrives.
- **Thrown items frozen by a teleporter** are not landed. `level_store_objects` (`$1320`) grounds frozen items (`$D940` clears their height), then calls `thrown_items_tick` until no unfrozen slot moves (the `$1326` loop). Frozen slots (item `+0x14` bit 7) are skipped, and nothing frees them (`thrown_slots_clear` `$D928` runs only at game start). The 8 slots are freed only by a landing or `thrown_item_cancel`; with all 8 leaked, a throw drops the item at the thrower's feet (confirmed in the emulator, R3_interaction_1; interaction.md).
  - **On the new level** such a slot still holds the old record address, so it flies whatever object now occupies that record, with the remaining velocity and time, carried or not, and can hit things.
  - **The frozen item itself** is packed with its level, still frozen, with no slot. When the party returns, the teleporter's init (`ttele+$64`, run at every level entry) arms it (`+0x07` bit 7), and its first tick sends the item on. Only an item under a teleporter that is hidden at that time stays frozen, until the teleporter is shown again (interaction.md). Confirmed in the emulator (R1_party_2; `tools/retail_cases/R1_party_2.py`): the item stayed frozen for 100 ticks as a control, then within 5 ticks of the party's return it was in transit to the destination. An item frozen in transit finishes its transit. Its slot stayed on the other level, so either way it ends at the destination on the floor instead of finishing its flight (confirmed in the emulator, R1_interaction_4; interaction.md).
  - Confirmed in the emulator (E8; `tools/retail_cases/E8.py`): a dagger frozen by a teleporter during a level switch left its slot alive; on level 2 the slot moved the carried dagger that now held the same record `$40` per tick north until it landed. The original was packed into level 1 still frozen.
  - **The leaked slot is freed on the new level** about 2 ticks after it drives that level's record of the same index once (R4_interaction_2: record 5, a tflask on level 2). The stuck item itself keeps bit 7 with no slot.
- **Renumbering.** Object indices change at every level switch and every save. Inventory slots and container contents are rewritten. A monster finds its carried item again by id.
- **Saving** packs *every* object into the current level's list, writes `saved.dat`, then unpacks again. So it also:
  - lands every thrown item;
  - drops zero-delay events (logic.md);
  - applies pending wall removals;
  - renumbers every object.
  - **Off-level records go with it.** Creatures sent off by a teleporter (`+0x1B` ≠ 0) are saved into the current level's bank with absolute `+0x1B`. After a load they are unpacked with it, still off-level, and return to their own level's bank only once the party has entered and left that level. Confirmed in the emulator (R4_magic_1; `tools/retail_cases/R4_magic_1.py`, saves on level 1 and level 2).
- **Level entry** (`$17F8C`), in order:
  1. clear the use queue and the wall-removal list;
  2. load the level;
  3. set every record's weight from its module (`+0x26`), except the input types whose `+0x1A` is a parameter;
  4. run the module init handlers (`objects_setup_level` `$3734` → `objects_init_level` `$3766`, for records with `+0x1B` = 0 that aren't carried). This happens on every level load, including a re-entry and a load. So an item lying on a pit that was never woken falls through in the first settling ticks: `tpit`'s init sets `+0x07` bit 7, and the item was at the destination 2 ticks later. A save alone runs no init (`game_save` unpacks through `$36A4`/`$12FA` only), so the item stays. Confirmed in the emulator (R3_party_2, R3_party_2b): a dagger on a pit lay there 60 ticks, and 80 more after a save; one tick after the load it was on level 2. A second dagger put there after the load also lay 60 ticks; when member 3 took the stairs and its portrait and then member 0's were clicked (to level 2 and back), the pit's init ran and the dagger fell within 2 ticks;
  5. clear the command queue (commands issued just before a level change are lost);
  6. run the settling ticks with **all sound muted**.
- **Secret passages persist through `destroy`.** It never clears its request bit, and its init re-runs its tick on every level load and after a load, so an opened wall is removed again, silently during the settling ticks. Confirmed across save and load (R1_party_5): the cell, poked back to a wall before the load, was open again after it and the leader walked through. The silence is read from the code (sfx 9 is played inside the muted settling loop), not measured. Doors rebuild their edges through their own init.
- **Housekeeping:** each iteration trims one trailing free record from the object count. A wall removed by `destroy` disappears one iteration after its event, after the flip. Clicks are ignored while the leader dies, revives, climbs stairs or falls (the script mask `$10828`, tested at `$AB14`). Confirmed in the emulator for a pit fall (P17; `tools/retail_cases/P17.py`): the fall is script `$10` and lasts about 5 ticks; a floor click during it is dropped, not queued, since the handler still copies the button state (`$119` → `$11A`) and so uses up the press; after landing the cursor mode is 0.

## Needs an emulator (and how to see it by playing)

| Question | In play |
|---|---|
| Recovering a garbage DOS leader | After the bones bit 6 gives a garbage leader, the failed level load shows "please insert game disk in disk drive". Only retry and cancel were tried (R4_combat_2), and both lead to "return to dos?". Does any other input, such as a portrait click during the dialog, recover the game, or is "return to dos?" always the end? |
