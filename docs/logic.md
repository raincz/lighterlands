# Puzzle logic: gates (`express.pak`) and the event queue

The name probably means "logic expressions". Byte-identical on DOS and Amiga SKR. Parser: `ll_formats::logic`; baked as `logic/NN.json`.

Verified on all 13 populated levels (370 gates):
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
   - **Not satisfied**, with revert-on-release: clear fired and queue the inverse action immediately.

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

### What is wired to what (all levels)
- Inputs: floor switch 107, lock 75, lever 68, wall switch 68, coin slot 59, brick 35.
- Targets: pits 74, sliding doors (tnsdoor/tsdoor/tsdoor1) 122, teleporters 34, signs 24, doors 21, destroyable walls 18, exits 11, monsters 19 (spawned with "show"), items (keys, food, coins, flasks, chests…) about 30.
- Most common actions: show 167, on 139, hide 37, toggle 18.

### Multi-input puzzles
17 gates need ALL of several inputs: locks in pairs and triples, lever pairs, and weight plates. A typical plate puzzle is level 4 gate 7:
- **Trigger:** plates 10293–10295 at (51.5, 20.5 / 23.5 / 26.5), each needing weight 80–3999 (a person).
- **Chain:** they pulse lever 10297. That lever shows teleporters 10298–10300 on the plates for 24 ticks (whoever stands there is sent away) and reveals key 10289 after 8 ticks.
- **Elsewhere:** levels 2 and 9 have 4-plate versions. In the debug viewer a click turns a plate on and it stays on, so clicking all of them solves the gate. Covered by `level4_plate_puzzle_and_secret_passage`.

Level 4's secret passage (destroyable wall 10407 at (39.5, 6)) is not part of that puzzle: gate 27 fires it from a single wall brick, 10406 at (32.5, 0).

### Notable wiring
- **Level 1, a hidden shortcut:** floor switch 10933 at (11.5, 21.5) is invisible (saved state bit 3) and needs a total weight of exactly 2, which is one food ration; party members are far heavier. With one ration on it, it shows teleporter 10269 (→ level 11 (37.25, 31.375)) and, 8 ticks later, chest 12491 holding a book (50 charges), a sword (99) and 2 × 50 coins. The level 11 landing room has a visible teleporter on to level 7 (45.125, 1.75). This looks like a developers' test route left in the data. The destination field is encoded like every other teleporter's.
- **Transports use absolute levels:** the pit tick moves objects to `+0x16/+0x18` with level change `+0x12 − $297C` (the current level). For the party, the landing code at `$FF84` sets the member's position from the pit and its level (`+0x5C` of its control block) from the pit's `+0x12`. Level 4's pits and teleporters all lead within level 4 (one connected region of 3,540 cells). Its two forced exits lead within a separate closed 246-cell area. Teleporter 11752 leads from a sealed 18-cell pocket out into the main region.

## Per-type parameters read by module code

| Type | Fields |
|---|---|
| stairs (5), exit (13), teleporter (20), pit (23) | `+0x12` destination level (0-based), `+0x16`/`+0x18` destination x/y (1/256 cell). All 244 point inside their target level. Teleporters and pits move everything within 0x40 / 0x60 units; party members falling in a pit get state `+0x1C = 0x1000`. |
| floor switch (19) | pressed while the total weight on it is within `+0x16`…`+0x18` |
| lock (9), key (4) | byte `+0x20` key code; the used object must be a key with the same code. Code 0x0E also clears engine flag `$3E(a6)`. |
| coin slot (21) | coins still needed per coin frame 0/1/2 at `+0x1A` / `+0x21` / `+0x20`; on when all reach 0 |
| torch (1) | `+0x1E` fuel (−1 every 46 ticks while lit), `+0x23` light value, `+0x15` bit 6 lit, bit 3 wall-mounted; runtime timer in `+0x12` |
| lever, lock, sign, slot, door… | wall-mounted: the frame range (lever ≥4) or `+0x0B` bits pick the wall; init snaps the sub-cell position to the wall edge and caches a map-cell pointer in `+0x16` (runtime) |
| doors | opening toggles the cell's "edge blocked" bits (2/3) in the map flags array |

## Open
- **Key code 5:** 4 locks but only 2 keys in the whole game. Every other code has at least as many keys as locks, so a complete path through the game very likely exists. Code 5 may be a deliberate forced choice (open 2 of 4). Low priority; it matters only once we confirm whether `$9E(a6)` consumes the key.
- Key code 14 (the special lock) is carried only by the Lyncher (999 HP), see monsters.md.
