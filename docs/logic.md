# Puzzle logic: gates (`express.pak`) and the event queue

The name probably means "logic expressions". Identical on DOS and Amiga SKR except for 3 bytes: level 6 gate 24 (four levers 10759–10762 → pulse 12300) has the levers' self-reset delays 35 / 32 / 27 on the Amiga and **80 / 56 / 40 on DOS** (the fourth, 16, is the same). DOS runs its event passes at about 7 per second of real time against the Amiga's ≤ 16.7 (about 12 measured on a stock A500, retail-checks E2), so the port seems to have widened this timed window by hand. Parser: `ll_formats::logic`; baked as `logic/NN.json`.

Verified on all 13 populated levels (372 gates in the baked data):
- every gate input and target resolves to an object id on that level
- every input object's output fields point back at exactly the gates that list it
- each level's table ends exactly at the next level's offset

## File
```
+0x00  14 × u16  offset of each level's gate list, relative to +0x1C
+0x1C  gate lists; each list ends with a gate whose flags byte (+1) is 0xFF
```
The game points `$33000` at the current level's list (`$3990`). Objects refer to gates by **byte offset within their level's list**.

## Gate (0x0E + 4·(n−1) bytes, n = 1..8 inputs)
```
+0       u8   input bits (runtime: cleared every tick, then re-set by inputs that are on)
+1       u8   low 3 bits: n − 1
+2       u8   mode: bit0 revert-on-release, bit1 fired (runtime), bit2 ALL inputs (else ANY), bit3 latched
+3       u8   unused (0)
+4       n × { u16 source object id ; u16 self-reset delay }   (delay ≠ 0: the source toggles itself
                                                                 back after that many ticks)
end−6    u16  target object id
end−4    u16  action (low nibble)
end−2    u8   delay (×8 ticks) before the action
end−1    u8   if ≠ 0: inverse action this many ×8 ticks after the first (timed doors etc.)
```

### Evaluation (`$2D9C`, every tick)
1. `$2AEA` clears every gate's input bits.
2. Each input object that is currently on calls `$2B0E`, which sets its bit in every gate it lists in its output fields (`+0x22, +0x24, +0x1E, +0x12`). The input types are lever, brick, lock, wall switch, floor switch and coin slot.
3. For each gate not latched: it is satisfied if ANY bit is set, or, in ALL mode, if all n bits are set.
   - **Satisfied** and not yet fired: mark fired, queue the action after `delay×8` ticks. If `revert ≠ 0`, also queue the inverse action after `(delay+revert)×8`. A non-zero trailer latches the gate.
   - **Not satisfied**, with revert-on-release: clear fired and queue the inverse action with delay 0. `$2E90` doesn't test "fired", so this happens on **every** evaluation pass while the gate is released and not latched, not just once (see Timing).

### Event queue (`$3537E`, 48 entries of 10 bytes: delay, target id, action, source gate, level)
When an event comes due on the current level (`$2B8C`), the target object is looked up by id and the action is applied (jump table `$2C02`):

| code | action | effect on target |
|---|---|---|
| 0, 1 | toggle | request a state change (`+0x14` bit 6) |
| 2 | hide | type negated (object disappears), unless the module re-shows it |
| 3 | show | negative type made positive (object appears; sound 0x15 for some classes) |
| 4 | on | request a change only if currently off |
| 5 | off | request a change only if currently on |
| 6 / 7 | pulse if off / on | start the animation (`+0x14` bit 1) only if off / on |

Bit 0 pairs each action with its inverse (2↔3, 4↔5, 6↔7); revert uses the inverse.

Events also carry a **re-arm flag in bit 8 (0x100)**. When the event runs, it clears the source gate's latch. The original sets this flag with byte-sized `bset #0` on the high byte of the word variables `$2E8C`/`$2E8E`; that's easy to misread as bit 0. Rules:
- delay without revert: the main action carries the flag
- with revert: the inverse action carries it

The source gate word is only meaningful for events queued by a gate firing (`$2E08`). The revert-on-release path (`$2E90`) never sets `d3`, so its inverse events carry a stale word (0, 14 and $FFFC seen in `tools/retail_cases/R2_logic_1.py`). This is harmless: those events never carry the re-arm flag.

### What is wired to what (all levels)
- Inputs: floor switch 107, lock 75, lever 68, wall switch 68 (a light sensor, interaction.md), coin slot 59, brick 35.
- Targets: pits 74, sliding doors (tnsdoor/tsdoor/tsdoor1) 122, teleporters 34, signs 24, doors 21, destroyable walls 18, exits 11, monsters 19 (spawned with "show"), items (keys, food, coins, flasks, chests…) about 30.
- Most common actions: show 167, on 139, hide 37, toggle 18.

### Multi-input puzzles
17 gates need ALL of several inputs: locks in pairs and triples, lever pairs, and weight plates. A typical plate puzzle is level 4 gate 7:
- **Trigger:** plates 10293–10295 at (51.5, 20.5 / 23.5 / 26.5), each needing weight 80–3999 (a person).
- **Chain:** they pulse lever 10297. That lever shows teleporters 10298–10300 on the plates for 24 ticks (whoever stands there is sent away) and reveals key 10289 after 8 ticks.
- **Elsewhere:** levels 2 and 9 have 4-plate versions. In the debug viewer a click turns a plate on and it stays on, so clicking all of them solves the gate. Covered by `level4_plate_puzzle_and_secret_passage`.
- **Taking an item off a plate:** lifting the item never releases the plate by itself. The take wakes the plate when the taker arrives, but the take script lifts the item about 11 ticks later, after the plate's 4-tick rescan. The taker, standing within 0x80 of the plate centre, counts in the weight sum (×4) and keeps it pressed; a plate released during a take is released by where the taker stands. Confirmed in the emulator (`tools/retail_cases/R1_movement_4.py`, see movement.md).
- **A plate can stay pressed with nothing on it:** a plate's state can outlive the weight on it (a monster that dies on it, `tools/retail_cases/R2_movement_2.py`, see movement.md). A revert-on-release gate fed by such a plate stays on until something touches the plate, a gate show or hide on the level wakes it, or the level is entered again (every plate's INIT runs at each level load and re-weighs it; confirmed in the emulator, `tools/retail_cases/R3_movement_1.py`).
  - The gate change at level re-entry (a revert-on-release hide, or a show on press) happens inside the muted, undrawn settle. The player sees only the end state, with no sound. A delayed action (delay × 8) also lands in the settle unless it is longer than the settle. Confirmed in the emulator (`tools/retail_cases/R4_movement_1.py`).
  - A pit can also leave a plate pressed: an item taken off the plate from the pit's far side is gone without the plate being rescanned (`R3_movement_1.py`, lane Q3).
  - The reverse holds too: an item delivered onto a plate by a pit or teleporter does not press it until the next touch or level entry.

Level 4's secret passage (destroyable wall 10407 at (39.5, 6)) is not part of that puzzle: gate 27 fires it from a single wall brick, 10406 at (32.5, 0). It frees the party from an inescapable room reached by one of the two stairs from level 3. **Works on the Amiga**, confirmed in the emulator (retail-checks O18, `tools/retail_cases/O18.py`): the brick is on 3 ticks after the pull, gate 27 (delay 1) gives `destroy` 10407 its request 9 ticks later, and in that tick the map flags of cell (39, 6) go from 0x88 to 0x00 (the north-edge wall bits cleared). The party then walks out through (39.5, 6). **Broken in DOS** (seen in play): pushing the brick does nothing. DOS has the same data here: the object lists (all levels), level 4's gates and level 4's map are byte-identical to the Amiga. So the fault is in DOS code: in `TYPES/TDESTROY.OVR` (code read, no DOS run). Its tick has lost the jump that picks the wall edge. The Amiga `destroy.obj` tick (+$E8) does `tst.b $5(a0); beq; bset #0,d1`: edge bit 0 (west wall of the next cell) is set only for frames 4-7. DOS (+$D4) has `test byte [si+4],0xFF` and then an unconditional `or bl,1` (bytes `f6 44 04 ff 80 cb 01`, no `je`). Byte +4 on DOS is the Amiga's +5 (little-endian words). So every DOS `destroy` queues the west edge of its cell. The INIT (+$AE) keeps its `je` and is correct. The brick and gate 27 are not at fault, and the DOS wall removal matches the Amiga's `$2A22`/`$2A7C`/`$2AAA` (`MAIN.EXE` load image 0x3140 process, 0x3180 far queue routine, 0x3193 clear). Wall 10407 is a north-edge wall (frame 0), so DOS clears west-edge bits that cell (39, 6) doesn't have (plane A $20, north only) and the wall stays. The user's old copy, which shows the bug, is byte-identical to the `MAIN.EXE` in `gamedata/`, and gamedata holds only one `TDESTROY.OVR`, so every DOS copy we know of has it.

- **Every frame 0-3 secret wall stays shut on DOS:** 9 of the 18: level 3 10411; level 4 10343 and 10407; level 9 11224, 11269, 11270, 11273, 11274 and 12133. Level 9's 11274 at (31, 28) also has a real west wall (plane A $30), so DOS opens that west wall instead of the north one. The frames 4-7 walls (level 7 12354-12356, level 10 11312-11315, 11362, 11363) work on DOS. **Confirmed in DOSBox** (`tools/retail_cases/R2_logic_4.py`, `R2_logic_5.py`; each retail level installed as DOS level 1, DOS flags plane read from guest RAM):
  - The toggle events reach every wall (its `+0x14` ends $48, request taken), and all 9 frame 0-3 walls keep their north bits.
  - 11274 clears the west wall of (31, 28): $FC -> $A8 on DOS, against $FC -> $54 on the Amiga (`tools/retail_cases/R2_logic_3.py`, same setup: all four members on plate 11299, chain plate -> brick 11271 -> gates 286-328). On the Amiga (31, 26), (32, 26) and (32, 28) go to 0; on DOS they keep their north bits.
  - The frames 4-7 walls on level 7 (12354-12356, cells (4, 0..2)) open on DOS (west bits cleared). The level 10 run did not finish, but its walls are the same frames 4-7 case.
  - The DOS flags plane has the Amiga layout (64-byte rows) and sits 8192 bytes before plane B in memory.
- **`MAIN.EXE` anchors for further DOS tracing** (from its relocations): code segments 0x0000 and 0x0FF4, data segment 0x1251; the leader number is DS:0x4818 and the leader pointer DS:0x481A. The Amiga leader table `$11DD8` appears verbatim at CS:0x912A, which ties DOS code to the Amiga listing.

### Notable wiring
- **Level 1, a hidden shortcut:** floor switch 10933 at (11.5, 21.5) is invisible (saved state bit 3) and needs a total weight of exactly 2, which is one food ration; party members are far heavier. With one ration on it, it shows teleporter 10269 (→ level 11 (37.25, 31.375)) and, 8 ticks later, chest 12491 holding book 12045 (scrolls LIGHT, LIGHT, FIREBALL), sword 12048 at condition 99 (+25 to-hit, full 1–20 damage; an ordinary sword otherwise) and a silver and a gold coin. **Confirmed in play** (DOS) and in the emulator (Amiga, retail-checks O17, `tools/retail_cases/O17.py`): one ration thrown onto the spot opens the route. The teleporter appears 1 tick after the ration lands, the chest 8 ticks after that. The throw needs a clear flight path: thrown from (12.25, 17.25) with a member standing just south, the ration dropped at the thrower's feet. The user found the route leads towards the final level in a few steps, through heavily defended landing rooms. It looks meant for a single character: one ration is the trigger, and a lone member can carry the chest's gear down and solo the rest. The level 11 landing room has a visible teleporter (11825) on to level 7 (45.125, 1.75), with a code-0 key (12025) lying just in front of it: the teleporter lands at level 7's lock 12024, which the key opens (door 10808 into the woods). The same room is the very end of level 11's ordinary route, so the woods door is the way back from level 11, and level 5's fourth code-0 key is a spare (found in play by the user, 2026-12-21; level 7's sign 12023, "THE MUMMIES GUARD THE KEY TO THE WOODS", beside the lock, isn't about this key). This looks like a developers' test route left in the data. The destination field is encoded like every other teleporter's.
- **Key code 5:** keys are consumed (`api_9e`). Level 4's only code-5 key opens one of three code-5 locks, each opening a different door: a forced choice. Level 2 has one code-5 lock and one code-5 key (interaction.md).
- **Key code 14:** the only key is 12418 on level 13, carried by the Lyncher 12263 (999 HP, monsters.md): it sits at the Lyncher's position (28.75, 27.625) and its record holds the Lyncher's id (0x2FE7). The only lock is 12419 at (40.875, 33.5), also on level 13. Opening it clears `$32F9C`, the ending.
- **Level 3, "DO NOT PULL":** lever 10116 at (41.5, 55) beside the plaque 10117 feeds two one-shot gates (mode 0, ANY): "show" monster7 10118 after 48 ticks and 10119 after 56, each with a revert of 144 ticks, so each is hidden again about 9 s after it appears (at 16.7 ticks a second). Both are stored hidden and inactive, attack 90, aggression 9, firing fireballs. The gates' fired bit is never cleared (no revert-on-release), so pulling again does nothing: the ambush happens once a game. Each carries a sword (10121, 10122, `carries_id`, lying at its position as the Lyncher's key does), a prize the party can't realistically win in the time they show. Retail's design, kept as is (the user, 2026-12-20).
- **Transports use absolute levels:** the pit tick moves objects to `+0x16/+0x18` with level change `+0x12 − $297C` (the current level). For the party, the landing code at `$FF84` sets the member's position from the pit and its level (`+0x5C` of its control block) from the pit's `+0x12`. Level 4's pits and teleporters all lead within level 4 (one connected region of 3,540 cells). Its two forced exits lead within a separate closed 246-cell area. Teleporter 11752 leads from a sealed 18-cell pocket out into the main region.

## Per-type parameters read by module code

| Type | Fields |
|---|---|
| stairs (5), exit (13), teleporter (20), pit (23) | `+0x12` destination level (0-based), `+0x16`/`+0x18` destination x/y (1/256 cell). All 244 point inside their target level. Teleporters and pits move everything within 0x40 / 0x60 units; party members falling in a pit get state `+0x1C = 0x1000`. |
| floor switch (19) | pressed while the total weight on it is within `+0x16`…`+0x18` |
| lock (9), key (4) | byte `+0x20` key code; the used object must be a key with the same code. Code 0x0E also clears engine flag `$3E(a6)`. |
| coin slot (21) | coins still needed per coin frame 0/1/2 at `+0x1A` / `+0x21` / `+0x20`; on when all reach 0 |
| torch (1) | `+0x1E` fuel (−1 every 46 torch ticks = 92 game ticks while lit, carried or loose; never on a wall; party.md), `+0x23` light value, `+0x15` bit 6 lit, bit 3 wall-mounted; runtime timer in `+0x12` |
| lever, lock, sign, slot, door… | wall-mounted: the frame range (lever ≥4) or `+0x0B` bits pick the wall; init snaps the sub-cell position to the wall edge and caches a map-cell pointer in `+0x16` (runtime) |
| doors | opening toggles the cell's "edge blocked" bits (2/3) in the map flags array |

## Open
None.

### Undecidable from retail
The design calls on these are recorded in design.md ("Monsters and retail bugs: where we leave retail"); this list keeps the retail facts.

- Reimplementation: what does a show, toggle, on or off event do when its target record is freed (consumed key, coin or food, or a dead monster)? Retail brings it back as type 0 (a key) or crashes (monster7, the level 5 ambush); there is no non-crashing retail behaviour to copy for the monster case. Design call: skip events on freed records (proposed), or keep the type-0 revival for items and only guard the crash.
  - Update (round 3): there is a retail precedent. The DOS port skips show on freed records (Timing and loss rules), so "skip events on freed records" matches DOS for show. The remaining choice is only whether toggle, on, off and pulse on a freed record are also skipped (on both ports they only set bits in `+0x14` of a dead record).

## Timing and loss rules
All reviewed (wave 4, `$2D70`, `$2B8C`, `$2D40`, `$2D9C`).
- **Order per main-loop iteration:** the use queue is drained, then due events run, then gates are evaluated. Gate inputs were collected during the game tick earlier in the same iteration. So a gate that fires queues its event *after* this iteration's event pass.
- **Due test:** `subq.w #1; bcc skip`. An event with delay D runs on the **(D+1)-th** event pass after it was queued: delay 0 runs in the next iteration, and a gate delay byte d runs `8d + 1` iterations after the gate fired. Once it has run, the entry's delay word is `$FFFF`, the free marker.
- **Other levels:** an entry whose level differs from the current one is skipped before the decrement. **Pending events of a level the party has left are frozen** and resume when it returns. The queue is not cleared at level entry, only for a new game (a load restores it from `saved.dat`).
- **Target lookup** (`$2D26`-`$2D3E`): the first object with that id (`+0x26`), with no level, hidden, carried or type test.
  - A freed record (type $FFFF, from `object_consume` `$2EF4` for keys in locks, coins and food, or from monster death `$154CA`) keeps its id until `object_alloc` (`$11142`/`$11170`) reuses the slot (it writes $FFFF to `+0x26`; it takes the lowest free slot from index 4, so any allocation, e.g. a projectile, can remove the stale id), the level is left or the game is saved (packing skips $FFFF records, `$10FC`-`$1102`), or `objtab_trim_tail` (`$DF4C`) drops a freed last record.
  - Hide on a freed record does nothing (`bmi` at `$2C5C`). **Show on it turns it into type 0** (`tst.w; bpl; not.w` at `$2C96`-`$2C9A`), and the record is live again.
  - **DOS guards show against freed records:** the DOS show action (`MAIN.EXE` 0x32EC; jump table at 0x335B, event pass at 0x337C) does `cmp word [si],-1; je ret` (0x3300, bytes `83 3c ff 74 e6`) before the `not`, so a show on a $FFFF record does nothing. DOS frees dead monsters (0x43F1, mirror of `$154CA`) and consumed items (0x356C, mirror of `$2EF4`) to $FFFF in the same way. So on DOS a used key is not revived, and the level 5 ambush below cannot crash: re-showing via sensors 10611/10612 only brings back the monsters still alive (code read, no DOSBox run). Hide (0x32C3) and the toggle, on, off and pulse actions match the Amiga.
  - Confirmed in the emulator (`tools/retail_cases/R2_logic_1.py`, synthetic gate): a used key re-shown comes back as a type-0 record still flagged carried (`+0x14` bit 0), drawn at its last position, and nothing else happens for 200+ ticks. A killed monster7 re-shown comes back and runs its death script past its end (`+0x1C` $0310..$031D), and the machine crashes 19 ticks later with Guru Meditation #0000000B (the `anim_op_jt` overrun of retail-checks E4, `$112C0`-`$112CE`).
  - **Reachable in retail on level 5** (`tools/retail_cases/R2_logic_2.py`, unmodified data): light sensors 10611/10612 feed gate 608 (mode 1, pulse lever 10620), and lever 10620 feeds gates 524-566 (mode 1, show monster7 10616-10619, delay 0). Carry a lit torch to (28.5, 55.5) so the monsters appear, kill one, take the light away (the live ones are hidden) and bring it back: the dead one becomes type 0 and the game crashes about 19 ticks after the reshow.
  - Only the level 5 mode-1 show gates 524-594 (monster7 10614-10619, via levers 10620/10621, both driven by sensors 10611/10612) can re-show a killable or consumable target. Every gate that shows a key, food, coin, flask or scroll is mode 0 or 4 and fires once (`$2E08` `bset #1` stays set without revert-on-release), and its target is hidden until then, so it can't be consumed first.
  - **Shadoworlds has no reachable re-show.** Its only killable show targets (file 03 gates at 570 and 584, monster4 10504/10506) are mode-0 one-shot gates. The gate list is one persistent in-memory copy (`cur_gate_list`, set at SW `$42B2`), so a fired bit survives level changes.
- **Queue full:** 48 entries. A new event is silently dropped when none is free.
- **Self-reset events** (`$2B66`): queued once per state change of the input, with the delay word used as **raw ticks** (not ×8).
- **The latch:** a gate whose action has a non-zero delay or revert is latched (mode bit 3) when it fires. A latched gate is skipped by the evaluation entirely, including the revert path. The delayed event carries the re-arm flag and releases the latch when it runs.
- **Revert on release floods the queue.** Every unlatched, released revert-on-release gate re-queues its inverse (delay 0) on every pass. Each such entry runs and frees itself on the next pass, so the steady load is one entry per released gate. The inverse is reapplied every pass, which matters when a second gate shows or turns on the same target.
  - **Shadoworlds shows the same flood** (confirmed in the emulator, `tools/retail_cases/R3_shadoworlds_mechanics_1.py`): file 05 gate 9 (lever 10628 -> "on" tnsdoor 10598, revert-on-release) queues an action-5 (off) event for the door on every tick while the lever is off. A directly queued "on" opens the door, and the flood closes it about 9 ticks after it is fully open. Clearing the gate's mode bit 0 stops the flood.
  - Per level file: 02: 6, 03: 8, 04: 9, 05: 21, 06: 15, 08: 13, 09: 14, **10: 34**. On level 10, 34 of the 48 entries are taken most of the time, leaving 14 for delayed actions. Confirmed in the emulator (retail-checks E7, `tools/retail_cases/E7.py`): with the party idle on level 10, the queue peaks at exactly 34 busy entries, all delay 0, all inverses (hide on 31 targets, off on 3: 11301, 11302, 11477). Over half the samples show 34. A delayed action is dropped only when more than 14 other events are pending at once; no drop was seen or provoked.
  - **Live-object check** (`tools/retail_cases/R1_logic_2.py`, confirmed in the emulator): lever 11303 and brick 11311 fired in one tick raise the queue from 34 to a peak of 40 (gates 0/1 add 2 actions + 2 reverts, the brick adds 4 toggles on 11312-11315, and the latched revert-on-release gates drop their flood entries while latched). It falls to 38, then 34, and to 32 once the lever stays on. Only gate passes and self-resets queue events (callers of `$2D40`: `$2B80`, `$2E72`, `$2E86`, `$2EB6`).
  - Net load per input on level 10 (none has a self-reset delay): lever 11303 +2, brick 11311 +4, lock pair 11355+11356 +6 (gates 8, 9, 55-58; up to 48 ticks), plate 11320 +2, plate 11321 +1, light switch 11304 +2, plate 11360 +2, light switch 11370 +2, lever 12422 +1, coin slot 11565 +2 (its chain adds more later). Revert-on-release plates add nothing net.
  - These inputs lie up to 50 cells apart and most events live 8 ticks, so only four members acting together can stack them. One member opening both locks within 24 ticks while the others pull brick 11311 and lever 11303 in the same 8 ticks peaks at 46. Adding plate 11320 (weight 1200, more than three bare members) reaches exactly 48. A delayed action is then lost only if one more entry exists, and the only other source is events frozen from a level left with delayed events pending. Ordinary play stays at or below about 40; no drop happens.
- **Lost at a level change or a save:** `level_store_objects` (`$1320`) first lands every thrown item, then **frees every event whose delay word is exactly 0** (any level). An event due on the next pass is lost.
  - **Confirmed in the emulator** (retail-checks P10, `tools/retail_cases/P10.py`; debugger trace `tools/retail_cases/R1_logic_1.py`): a plate shows hidden food through a delay-0 gate. With the exit 3/8 cell past the plate centre, the show is lost and the food is still hidden on return. The press and the departure are in different ticks:
    - The plate is pressed in game tick N with the member standing on it. The `tfswitch` weight scan (+$122) counts objects whose centre is strictly within 0x80 of the plate centre. Members (objects 0-3) tick before the plate in `game_tick_objects` (`$FA96` loop), so the scan sees their position from the same tick.
    - In tick N+1 the member's next step hits the exit (scan `$98F4`) and the exit bump (`$10BBA`) moves it at once. `party_level_arrive` (`$11D48`) sets its `+0x1B` to the new level in the same call.
    - The all-away level switch (`$17D20`) runs in that same main-loop iteration, before its event pass, so the delay-0 event queued by iteration N's gate pass is freed.
    - A departure in tick N+2 or later is safe: the event runs in iteration N+1. With the exit 1/2 cell past the plate centre the departure comes 2 ticks after the press and the food is there on return.
- **Use queue:** 5 entries, a full queue drops the request. It is drained every main-loop iteration, every inventory-loop iteration and every settle tick, and cleared at level entry.
- **Scrolling:** a viewport scroll stops the game for about 1.9 s. Only its first step runs a game tick, and that iteration skips the use queue, events and gates (party.md, Time; confirmed in the emulator, E2).

## Object side
How each input type turns on and off, the per-object effect of each action, the self-reset delays, lever and door re-arming, and the brick re-arm bug are in [interaction.md](interaction.md). No Shadoworlds gate targets a brick (187 gates scanned), so the terminator-overrun variant of that bug occurs in neither game's data.
