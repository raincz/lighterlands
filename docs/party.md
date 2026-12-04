# The party, time and light (retail, Amiga SKR)

The party's records, characters, food and sleep, inventory, commands, light and the day, level changes, saving and the end of the game. Fighting and dying are in [combat.md](combat.md), spells in [magic.md](magic.md), walking and formation in [movement.md](movement.md), using objects in [interaction.md](interaction.md). This page describes the original only.

Addresses refer to the Amiga SKR main program. Names come from [symbols/shadowlands-amiga-skr.sym](symbols/shadowlands-amiga-skr.sym).
- **Relocated block:** code inside the block the entry code relocates (copied from `$33148` upward, displacement `$1FBD8`) is cited by its image address.
- **Startup copy:** the data at runtime `$35296..$44020` is copied at startup from image `$4E7EE..`, so its initial values sit at image `A − $35296 + $4E7EE`.

**Confidence.** Statements without a tag were read from the code and checked by an independent reviewer. **[inferred]** means reasoned but not fully traced. **[needs-emulator]** means runtime only (list at the end).

## Summary
- **The game runs at most 16.7 ticks per second** on PAL: one tick per main-loop iteration, and a buffer flip that waits at least 3 frames. Slow drawing makes it slower.
- **Light is per cell:** 0 dark, 1 dim, 2 bright. The renderer shades floors and walls with it.
  - **Sources:** lit objects (torches, carried or on walls), the LIGHT spell, and daylight. The party has no light of its own.
  - **Day and night** exist only on the outdoor levels 1, 7 and 13.
- **Torches** burn only when not on a wall: about 3 minutes for a 36-fuel torch.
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
8. scroll: while the view scrolls (a 6-step counter `$12898`), the iteration does one scroll step with its own drawing and flip, then starts over. **Game ticks keep running during a scroll, but damage, the use queue, events and gates are skipped** (`$1289A`; the same in Shadoworlds);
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
- **Interrupt:** the frame interrupt is `$C612`, a level-1 interrupt raised by the copper at line `$10`. It counts frames and runs the mouse/UI handler `$AAEE` (always in UI mode 8, otherwise only when `$31C5C` is 0).
- **Flip:** `$18554` waits until at least 3 frames have passed since the previous flip. So one game tick takes **at least 60 ms (≤ 16.7 ticks/s on PAL)**, longer when drawing is slow. The real rate on a stock A500 is **[needs-emulator]**.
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
  - That it is called once per main-loop iteration is **[inferred]**.

## Light

**Map flag bits 0–1 = light: 0 dark, 1 dim, 2 bright.** Nothing writes 3.
- **Rendering.** `draw_floor` picks the floor tile copy at slot base + `(bits << 8)`, and those copies are made with the remap tables `$3AF0`/`$3B00`/`$3B10` (dark, dim, full; levels.md). Walls read the same bits.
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

A lit object that moves without any of these leaves its old light pattern behind.

**`light_reset`.** On outdoor levels (palette index `$3381C == 1`: levels 1, 7, 13) every cell gets the day phase's base light. Everywhere else every cell gets 0.

**`light_sources`:**
- **Members** (on this level, not in transit) with a LIGHT spell running light their cell with the spell's current intensity.
- **Objects 4..N:** visible, here, not in transit, a light emitter (module `+0x25` bit 2) and lit (`+0x15` bit 6).
  - **Intensity:** `+0x23`, or `+0x2D` for creatures.
  - **One-cell mark** (record `+0x07` bit 3): dim if `+0x15` bit 1, else bright.
  - **Otherwise** the light spreads.
- **Carried objects aren't skipped,** and a carried object's position is its holder's. So a lit torch anywhere in a member's inventory, even inside a carried chest, lights that member's cell.

**Spreading** (`$B7EC`). A fixed tree at `$B932` holds, per cell, a threshold and children in 8 directions. Thresholds grow by about `$10` per cell of distance.
- Intensity I makes a cell bright when I ≥ its threshold. A cell that fails the threshold becomes dim, unless it is already bright, and the spread stops there.
- Walls block, including diagonal corners (a diagonal passes if either L-shaped path is open).
- **So:** a bright disc of radius ≈ I/16 cells and a one-cell dim rim. Light never darkens a cell.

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

**Visibility uses the same tree** (`$C3A4`, intensity `$50` from the leader's cell): 113 cells in open ground, cut by walls. It ignores light.
- **Clicks:** a click on a cell outside this set is ignored.
- **Formation:** followers outside it aren't moved.
- **Portraits:** members outside it are dimmed.

It is recomputed when the view recentres and when the leader changes cell.

**The member light flag** (ctrl `+0x2A` bit 0, `$E2C0`) is set while a LIGHT spell runs or a lit emitter is in slots 0–15. Its only effect: such a member sets `light_dirty` when changing cell. A lit torch inside a carried chest lights the cell but doesn't set the flag, so the light may lag behind the member **[inferred, needs-emulator]**.

**Reading needs light.** Examining a sign in a cell with light 0 draws the message box in colour 7 on colour 7: unreadable **[inferred: colour effect]**.

### Day and night
`$B608`, at the start of every game tick:
- It counts a phase countdown down; at 0 it advances the phase (`$358C8`, 0–3) and sets `light_dirty`.
- **Phase lengths** (`$B63E`): dawn 60, day 16250, dusk 60, night 16250 ticks.
- **Base light per phase:** 1, 2, 1, 0.
- **New game:** the game starts at the beginning of day. A save keeps the phase.
- **A full cycle** is 32,620 ticks (≥ 32.6 minutes at full speed).
- **Effect:** only the outdoor levels show it.

### Torches
- **The module:** box 40, class `$6905` (carryable, wall-mountable, melee 1–8, emitter), weight 3.25 kg.
- **Placed torches:** 113, all lit and wall-mounted, fuel 36 (102 of them) or 99 (11), plus 3 hidden.
- **Burning** (`ttorch+$112`, every 2nd game tick): a lit torch that is carried, or lies loose, loses 1 fuel per 46 torch ticks = **92 game ticks**. On a wall it never burns. A 36 torch lasts 3220 ticks (≈ 3.2 min), a 99 torch 9016 (≈ 9 min).
- **Light by fuel** (table `ttorch+$28A`):

  | Fuel | ≥ 20 | 16–19 | 8–15 | 3–7 | 2 | 1 |
  |---|---|---|---|---|---|---|
  | Light | `$24` | `$20` | `$16` | `$0E` | 0 (own cell only) | out |

  A burnt-out torch (fuel 1) can't be relit; an altar refills it.
- **Lighting and putting out** (`$A88E`): hold the attack/use panel button for more than 30 interrupt calls (≈ 0.6 s **[inferred]**) with a torch in hand. A lit torch fades out by 16 per tick; an unlit one fades in to its level.
- **Other ways a torch goes out:** putting it in a chest, and the DARKNESS spell.

## The party's records

**Member record** (objects 0–3; see combat.md for the combat fields):

| Field | Meaning |
|---|---|
| `+0x02` / `+0x04` | position. A new game puts the party on the start cell at quarter-cell spots. |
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

All four start with food 70, water 70, FORCE 70, armour 0, no XP, empty slots, facing 4, and the countdowns 600/500/700.

**DOS port difference** (seen in play, then found in the data): `MAIN.EXE`'s record templates (both copies, `0x10EEE` and `0x186BC`, by the name's file offset) give every member **current HP 20**, while max HP stays 16 / 20 / 17 / 18. So three members start above their maximum. Regeneration leaves the excess alone (it only adds while HP < max), and the healing potion or HEAL caps at max, so healing an overmax member lowers HP. The Amiga templates have HP = max. The same templates also give every member **combat level 1** (record `+0x24`; DOS data `0x1D50E` + `0x30·n`), where the Amiga has 1, 2, 2, 1. The intended 1/2/2/1 survives in both versions in ctrl `+0x3A`, a field nothing reads.

**Character creation** (relocated code `$38B04`). The first time a member's creation panel is shown, its four sliders are randomised:
1. Each slider gets `(rng mod 100) + 1`.
2. A target total T = `(rng mod 51) + 125` is drawn.
3. The sliders are raised or lowered one point at a time, round-robin, until they sum to T.

The sliders map onto combat level 1–3, magic level 1–3, strength 5–20 and HP 10–30 (combat.md). A shared total of 125–175 means a strong character is weak elsewhere. Editing the sliders, entering names and choosing faces weren't traced **[needs-emulator]**. Portraits (`faces.dat`) are loaded only on a fresh start and saved with the game.

## Food, water, rest
**Metabolism** (`$FB62`, each game tick, for living members on this level):

| Countdown | Awake | Asleep | Effect |
|---|---|---|---|
| food | 600 | 60 | food −1 |
| water | 500 | 50 | water −1 |
| regeneration | 700 | 100 | food and water both > 0: strength +3 up to max, then HP +3 up to max |

- **Starvation:** if food or water is 0, the regeneration tick takes strength instead (−1, or −3 if both are 0, down to 1). At strength 1 the same amount becomes damage (through FORCE; combat.md).
- **Dead or away members** don't eat, drink or heal; their countdowns freeze.
- **From 70,** food lasts 42,000 ticks and water 35,000 (about 42 and 35 minutes at full speed).
- **Sleep** (`$E250`, an inventory-screen button): asleep bit, script `$13`, tick period `$22` (every 35 game ticks), the fast countdowns above.
  - An asleep member can't take commands. Monsters can still target it.
  - **Waking:** damage that gets past FORCE, or any main-view panel button. The wake half of the script plays, then the member is idle.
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
- **Carry sync** (`$10A5E`, every step, take, landing): every carried item, and the contents of carried chests and books, takes the member's position, level and transit. Carried bones drag their dead member along.
- **Encumbrance** (`$E178`, every tick, all four):
  - **Weight:** the sum of the 17 slots, plus container contents recursively, with bones ×4.
  - **Overloaded:** weight > `(strength + 30)·4`. The member then walks at half step.
  - **Strength:** the current value counts, so potions raise capacity and starvation lowers it.
  - **Bones:** carrying a dead member's bones (90 kg) overloads anyone with strength ≤ 59.
- **The inventory screen** (`$E5AA`, opened by clicking a portrait with the other mouse button) runs its own loop. Game ticks, damage, light and gates continue; there is no 3D view and no level change.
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
| 2 put down | `$1353E` | walk, then put the hand item down | mode 5, a point within one cell |
| 3 operate | `$13562` | walk, then a use request without an item | mode 3, a lever or brick |
| 4 use on | `$1358E` | walk, then a use request with the hand item | mode 6, an altar, fountain, lock or slot (interaction.md) |
| 5 throw | `$135BA` | throw the hand item (movement.md) | mode 5, a point at least one cell away |
| 6 attack | `$136FA` | combat.md | mode 6 |
| 7 examine / consume | `$1379C` | read a sign, drink at a fountain, eat or drink an item | mode `$A` |
| 8 cast | `$137C2` | magic.md | mode 6 with a spell item |

**Cursor modes** (table `$AB9C`): 0 idle, 1, 2/4 walk, 3 take/operate, 5 put/throw, 6 attack/use/cast, 7 member unavailable, 8 modal, 9 "button held", `$A` examine, `$B` inventory, `$C` ring rotation.

**Panel buttons** (table `$A800`). Every press first wakes the leader and **cancels its pending action**: it clears the walk and action bits, bow mode and the arrived bit, and resets the script unless the leader is asleep (`$AA28`).

| Button | Effect |
|---|---|
| 0 / 1 | rotate the inventory ring |
| 2 | walk cursor (clears the formation-leader bit) |
| 3 | attack/use cursor; held with a torch in hand: light or put it out |
| 4 | put/throw cursor if there is a hand item in mode 6, else the take cursor |
| 5 | walk in formation (formation-leader bit set) |
| 6 | eat or drink the hand item now; otherwise the examine cursor |

**Choosing the leader.** Clicking a portrait makes that member the leader, even if it is dead or unavailable (then the cursor mode is 7).
- **A dead leader:** `party_member_died` doesn't pick a new leader, but in DOS control passes to another member as soon as the body drops (seen in play). So some other path does it **[open]**.
- **A leader who leaves the level** while others remain is replaced by the lowest-numbered member still present.

## Levels, saving, the end
**Changing level is per member.** Stairs, exits, pits and teleporters each hand over one member (movement.md).
- **Landing** (`party_land`): sets ctrl `+0x5C` = the destination level, then `api_96` (`$11D48`).
- **Back on the current level:** the away bit is cleared.
- **On another level:** `+0x1B` = the difference, the carried items follow, and the away bit is set. The member stays in the global object table, frozen: no tick, no metabolism, no light, invisible to anything that tests `+0x1B`. Its effect timers still run.
- **If all four are away,** the level switches to that level.
- **If the leader left,** the lowest-numbered member still present becomes leader.
- **Dead members are never "away".** A party with a dead member whose bones stay behind can change level only through the leader check below **[inferred, needs-emulator]**.

**Level switch** (`$17D20`, `$18006`):
- **Packing:** the current level's objects 4..N are packed back into the in-memory `sprites.pak` buffer (thrown items are landed first).
- **Loading:** "Please Wait…", then the new level is loaded: record, map, tiles, gates, objects. Every object's `+0x1B` is rebased.
- **The leader-level check:** runs when the leader changes, after falls, on level entry, and after some clicks. If the leader's level isn't the current one, the game switches. **So clicking the portrait of a member on another level takes the game there.**

**Saving** (`$159E8`, from the inventory screen): it checks or formats the save disk ("SAVE", "MS" mark), copies objects 0–3 into the templates, packs the current level, and writes **`saved.dat` = runtime `$35296`, 60,810 bytes**. The block holds:
- the templates and ctrl blocks;
- faces;
- the state variables;
- every level's object list as modified;
- the gate/logic buffer.

It is the **only file the game ever writes**: `mmapNNN.pak` is never written, so map edge bits are rebuilt from the saved door objects on level entry **[inferred, needs-emulator]**.

**Loading** (`$1604E`): it checks the "MS" mark, reads `saved.dat`, waits up to `$5DB` frames or until the **Help** key is pressed (not a click), then starts as usual (templates → objects 0–3, load level `$358DA`).
- **A new game** instead loads `sprites.pak`, `express.pak` and the faces, and places the party on the start cell.
- **The title menu** appears only on the first entry. Every later restart (game over, Quit) loads `saved.dat`, so there's no in-game way to start a new game. A reboot prompt (`$17E5C`, "Are You Sure You Wish To Reboot?") exists, but no caller was found.

**Winning.** Using the code-14 key on the code-14 lock (level 13: lock 12419, key 12418, carried by the Lyncher) clears `$32F9C` (`tlock`, `sf $3E(a6)`). After the next flip the main loop jumps to `$163D2`, which:
1. waits 150 frames;
2. loads `end.dat`;
3. plays the ending;
4. **hangs**.

Confirmed in play (DOS): the code-14 lock plays the ending.

**Losing:** combat.md (all four dead → "YOU HAVE FAILED IN YOUR QUEST" → load the saved game).

## Keyboard
The keyboard interrupt (`$16620`) writes `$FF` into `$4A3C + raw code` on key-down and 0 on key-up. The game polls single bytes. Key names assume the standard Amiga layout; the raw codes are certain.

| Raw | Key | Effect |
|---|---|---|
| `$23` | F | toggle footstep sounds (`$17F0E`, starts on) |
| `$25` | H | **pause**: "PAUSED", no game tick, event or metabolism runs until H again |
| `$45` | Esc | switch between the two portrait layouts |
| `$50..$54` | F1..F5 | choose formation preset 0..4 (ignored with the walk cursor; the lowest wins if several are down) |
| `$44` | Return | confirm a one-button dialog |
| `$5F` | Help | end the wait after loading a saved game |

Character creation reads Shift, Return and Backspace for name entry.

## Formations
**Presets.** The formation is two 4×4 grids of member numbers, copied from a bank of 5 presets (`$3529A`, 32 bytes each; current preset `$35354`). F1–F5 or the inventory's five preset buttons choose one. The current grids are written back into the old preset first, so **edits are kept per preset** and saved with the game.

Initial presets (grid cell = member + 1; row 0 is the front when the leader faces north):

| Preset | Grid 1 | Grid 2 | Shape |
|---|---|---|---|
| 0 | `.1..` / `.2..` / `.3..` / `.4..` | empty | single file, member 0 in front |
| 1 | `....` / `.12.` / `.34.` / `....` | empty | 2×2 block |
| 2 | `1234` / `....` / `....` / `....` | empty | line abreast |
| 3 | `....` / `.12.` / `....` / `....` | `....` / `.34.` / `....` / `....` | two separate pairs |
| 4 | `1..2` / `....` / `....` / `3..4` | empty | wide square |

- **Only the grid holding the leader moves** (movement.md). With preset 3, walking in formation moves only the leader's pair.
- **The editor** (inventory screen, the two grids at y 131–164). Click a marker to lift it; click an empty cell to drop it, or an occupied one to swap. Closing the inventory while holding a marker puts it back.
  - **Retail bug:** after a swap, closing writes the held marker over the member just placed. One member then ends up in neither grid and no longer follows (`$F168`, `$E970`).

## Level persistence
- **Packing** (`$100A`, at a level switch). Records are compacted into a work buffer in this order:
  1. carried items, with container contents;
  2. objects on other levels;
  3. the current level's objects.

  All references are rewritten, and levels become absolute. Only group 3 is crunched into the level's slot of the in-memory `sprites.pak` bank. **Carried items and objects sent to other levels stay in the global table** across the switch. An object sent to another level waits there until the party arrives.
- **Renumbering.** Object indices change at every level switch and every save. Inventory slots and container contents are rewritten. A monster finds its carried item again by id.
- **Saving** packs *every* object into the current level's list, writes `saved.dat`, then unpacks again. So it also:
  - lands every thrown item;
  - drops zero-delay events (logic.md);
  - applies pending wall removals;
  - renumbers every object.
- **Level entry** (`$17F8C`), in order:
  1. clear the use queue and the wall-removal list;
  2. load the level;
  3. set every record's weight from its module (`+0x26`), except the input types whose `+0x1A` is a parameter;
  4. run the module init handlers;
  5. clear the command queue (commands issued just before a level change are lost);
  6. run the settling ticks with **all sound muted**.
- **Secret passages persist through `destroy`.** It never clears its request bit, and its init re-runs its tick on every level load and after a load, so an opened wall is removed again, silently during the settling ticks. Doors rebuild their edges through their own init.
- **Housekeeping:** each iteration trims one trailing free record from the object count. A wall removed by `destroy` disappears one iteration after its event, after the flip. Clicks are ignored while the leader dies, revives, climbs stairs or falls.

## Needs an emulator (and how to see it by playing)

| Question | In play |
|---|---|
| **Ticks per second** | Time a full food bar running out (600 ticks per point, 42,000 in all): ≈ 42 min at 16.7 ticks/s, longer if the game runs slower. A torch (3220 ticks) or a LIGHT spell (magic.md) is quicker to time. |
| Day and night | On level 1, time day (≈ 16 min at full speed), the short dusk (≈ 4 s), night and dawn. Dungeons never change. |
| Torch light | In a dark dungeon a lit torch in hand brightens about a 5×5 diamond with a dimmer rim. |
| Torch burn | A wall torch (36) carried lit burns out in ≈ 3 minutes, dimming in steps near the end; one left on a wall never burns down. |
| Torch toggle | Hold the attack/use panel button about half a second with a torch in hand: it lights or goes out with a short fade. |
| Torch in a carried chest | Does the light follow the character smoothly, or lag until something else happens? |
| Sleep | A sleeping, hurt character heals about 7× faster and gets hungry about 10× faster; any action button wakes it. |
| Character creation | Do the four bars always sum to the same total; does moving one move another? |
| Dead leader | When the controlled character dies, does control pass on? |
| Split party | Send one character down stairs alone: the view stays; clicking its portrait switches level and the others freeze. |
| Bones left behind | Leave a dead member's bones and take the other three downstairs: does the level change? |
| Reading in the dark | Examine a sign in a dark corridor: is the box black and unreadable? |
| Doors after loading | Open a door, save, reload: is it still open? (Secret walls: reopened silently by `destroy` at load.) |
| Zero-delay event lost at a level change | Step on a plate that instantly shows something and leave the level in the same step: on return the effect never happened. |
| Formation editor bug | Lift a marker, drop it on another member's cell (swap), close the inventory: one member is in no grid and stops following. |
| Pause | H freezes everything; F toggles footsteps; F1–F5 change formation. |
