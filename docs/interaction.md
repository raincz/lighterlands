# Interacting with the world (retail, Amiga SKR)

What the party can do to world objects and how those objects respond: the cursor pickers, walking up to an object, taking, putting, throwing, containers, using items on objects, the wall-mounted inputs, floor plates, doors, pits, teleporters, altars and fountains, plus the puzzles built from them. The gate engine itself is in [logic.md](logic.md), commands and inventory in [party.md](party.md). This page describes the original only.

Addresses refer to the Amiga SKR main program; `tlock+$C2` means offset `$C2` in `tlock.obj`. Names come from [symbols/shadowlands-amiga-skr.sym](symbols/shadowlands-amiga-skr.sym).

**Confidence.** Statements without a tag were read from the code and checked by an independent reviewer. **[inferred]** means reasoned but not fully traced. **[needs-emulator]** means runtime only (list at the end). "Confirmed in the emulator (ID)" means a run of `tools/retail_cases/ID.py` on the Amiga SKR showed it (IDs from retail-checks.md). Tick counts are game ticks; a stock A500 runs about 11.5–12.2 per second.

## Summary
- **There are no "use" handlers in the modules.** Operating an object or using an item on it only queues a **use request**. The request sets the target's `+0x14` bit 6 and `+0x1C` (the used item, or −1), and the target's own tick does the rest.
- **What the party can touch** is decided by three cursor pickers:
  - take/operate: items, levers, bricks;
  - use-on: altar, fountain, lock, slot;
  - examine: signs, fountains, food, flasks.

  **Doors, light switches, plates, pits and teleporters can't be operated directly.** Doors move only through gates.
- **Reaching an object.** The member must arrive *exactly* at the object, or at a point just in front of its wall. Any blocked step cancels the action.
- **Keys and coins are consumed.** Locks and coin slots stay on for ever. A wrong key or coin is refused and kept.
- **`tlswitch` is a light sensor:** on while the cell in front of it is lit.
- **Teleporters work in two phases** and take items, monsters, the party and projectiles.
  - A thrown item crossing one is caught, sent, and keeps flying from the destination.
  - A teleporter that appears under something sends it at once.
- **Level design uses all of this.**
  - **The level 10 ambush:** monsters and two keys sealed in a pocket drop onto the party, one key per plate.
  - **Level 8 throwing puzzles:** a lit torch for the "firegod", single coins sent onto a plate.
  - **Single-use altars**, and a coin slot that charges 3 for "2 COPPER" bread.

## From click to action

**Cursor modes and pickers.** The click handlers (`$AB9C` by cursor mode) accept only left clicks on a visible point inside the level, and build commands for the leader. Each picker scans objects from the highest index down and takes the first match within `max + min/4 ≤ $80` of the click:

| Mode | Picker | Candidates | Command |
|---|---|---|---|
| 3 take/operate | `$B1A0` | carryable items (module `+0x24` bit 8); levers and bricks (`+0x36` bit 2) unless animating | 1 take, or 3 operate |
| 6 attack/use/cast | `$B284` | creatures (and, with a spell item, party members); **altar, fountain, lock, slot** (`+0x24` bit 9) | 4 use on, or attack/cast |
| `$A` examine | `$B396` | signs and fountains (`+0x25` bit 4); food and flasks (`+0x25` bit 5) | 7 (a sign's message: [ui.md](ui.md), Messages) |
| 5 put/throw | — | — | 2 put (near: of the two distances, the larger + the smaller / 4 < `$100`, `$B4E4`–`$B506`) or 5 throw |

- **Common rules:** the pickers skip hidden, carried, other-level objects and the leader.
  - A wall-mounted object needs a click on its wall face; any other object needs a floor click.
  - **Hover highlight:** they also blink the object under the cursor through `+0x14` bit 2, the same bit the teleporter uses for its first phase (see Teleporters).
- **Mode 6 builds command 4** when:
  - the target is an **altar** (any hand item, even none, which the altar ignores);
  - or the hand item is neither a weapon nor a spell item, and the target is a lock, slot or fountain.

  `$AD4C` sets `$B00D` when the hand holds a weapon, a bow or nothing. With `$B00D` set, `$B284` accepts only creatures (module `+0x27` bit 5) and altars; anything else leaves `$B19A` at "none". So an empty hand can't use a lock, slot or fountain either.

  **A torch counts as a weapon** (module `+0x25` bit 0), so it can only be used on an altar. Confirmed in the emulator (O12): with a torch in hand the lock is never highlighted, a click there builds command 6 (target −1) to the clicked wall point, and the leader just walks up to the wall. With the right key at the same pointer position the lock is selected and opens.
- **Put or throw:** only torches can be put on walls; every other item goes on the floor. **[static]** (`ui_mode_put_throw` `$B470`, `find_wall_item_at` `$13B62`, `party_put_down` `$13CA2`):
  - The click goes through `pick_floor_point` (`$CA64`, the point on the 1/8-cell lattice; on a wall face the point in front of it, `$B098` set) and must be on a visible cell. At `$100` or more from the leader (octagonal distance) it is a throw (command 5), wall face or not; the rest is for a put.
  - Module `+0x24` bit 5 clear: a wall-face click needs a wall-mountable item (`+0x24` bit 3), a floor click one that isn't. The torch (`+0x24` = `$69`) has bit 5, so it goes on either (`$B50A`–`$B51A`).
  - On a wall face, `find_wall_item_at` refuses the put if a wall-mounted object (`+0x15` bit 3) already stands at exactly that point (`$B51E`–`$B52C`).
  - Command 2 then carries the mount kind and two points (`$B540`–`$B594`): kind 2 when the point lies on a cell's north edge (y fraction 0: the south face of an east-west wall), else 1 (the west face of a north-south wall, the point at x fraction 0.875); the put-down point is the clicked point, and the member walks to it moved `$60` (`$C0` with module `+0x36` bit 1) out of the face: y + `$60` for kind 2, x − `$60` for kind 1.
  - `party_put_down` sets the item's wall bit `+0x15` bit 3 when ctrl `+0x2A` bit 1 or 2 is set (the kind) and points `+0x16` at the wall's map cell (`$13CF0`–`$13D3E`). A lit torch stays lit and, on the wall, never burns (party.md, Torches).
  - Only those two faces exist for it, the two the fixed view shows. Ours: the same, and the two faces a turning view adds (D-C32).
- **Walk and attack repeat while held.** Every map-click handler tests only the button level, `ui_block+$119` bit 1 (CIA-A PRA bit 6, `$DC0E`–`$DC1C`). None tests the previous-state copy `+$11A` that `ui_mouse_handler` writes at `$AB94`. What stops a repeat is a change of cursor mode right after `cmd_enqueue`.
  - **Walk** (`ui_mode_walk`, `$B014`) and **attack** (`ui_cmd_attack`, `$AF90`: mode 6 with an empty hand, a weapon, a torch or a bow) leave the mode as it is, so they queue one command per frame while the button is down: about 30 in a 0.6 s hold, 4 in an 80 ms click. Attack queues command 6, or walk (0) over a party member.
  - **Take** (`$B17A`), **use-on** (`$AE96`), **cast** (`$AF80`) and **book-page rotation** (`$AFFC`) queue one command and switch to mode 9 (`ui_mode_wait_release`, `$AD3A`), which returns to the saved mode once the button is up.
  - **Put/throw** (`$B5AA`) and **examine** (`$ACDA`) queue one command and drop the cursor to mode 0, whose handler (`$AD4A`) is an `rts`.

  Confirmed in the emulator (R2_party_2, R3_interaction_3): with `cmd_enqueue` patched to count calls, a 0.6 s hold queued walk 31, attack with a dagger 31, empty-handed attack 29, and exactly 1 for take, put, throw, use key on lock, cast FIREBALL and examine ration. The cursor mode afterwards was 0 for put/throw and examine, 3 for take, 6 for use and cast.

  **Holding attack on a monster** changes nothing in full melee: punches came every 14 ticks, held or clicked. The swing end sets `+0x1C` = 0 (`$10810`); the held command then writes `$0100`, which only starts script 1 in the tick the walk would have anyway. Commands are taken only between swings (script < 2; `cmd_process` `$134C2` drops the rest).
  - **It re-aims the order, not the blows.** Each command taken between swings writes the creature under the pointer (or −1 over floor) into ctrl `+4`. But a blocked step counts as arrival (`$103FC`), and the reach probe (`$10550`) hits the first creature in the facing slab. A blocked step into a creature with module `+0x27` bit 5, by a member with `+0x15` bit 4, also makes that creature the target (`$10CB4`–`$10CEC`).
  - So a member wedged against monster A keeps hitting A while the held pointer is on monster B or on floor next to A. Only a floor point away from A walks it off, and it stops there without swinging.

  Confirmed in the emulator (R4_interaction_1): held, the pointer moved from A to B switched ctrl `+4` to B at the next gap, yet A went 222 → 214 HP and B stayed at 250. Over floor (target −1) the next step bumped A and made it the target again (punches at t51, 67, 83, ...). After a single click on A, moving the pointer onto B without clicking left the target on A.

**Stacked signs.** Because the pickers scan from the highest index down and take the first object in range, of two objects at the same point only the later one in the level's list can ever be picked: the distance test depends on the position alone. Level 1 has the one such case among signs: 10014 (index 13 of the list, "BEYOND THIS POINT LIES GREAT EVIL TURN BACK") and 12068 (index 96, "THE SHADOWLANDS") at (25.875, 17.5), on the grave statue's west wall ([objects.md](objects.md), Data quirks). Both are drawn and neither is hidden or wired to a gate, so 10014 can never be read; a click anywhere near reads 12068 (as the user saw on DOS, which has the same data). Confirmed in the emulator (SIGN.py): an examine click 0.3 cells east of the signs targeted 12068 (`$B19A`) and showed "THE SHADOWLANDS"; 10014 came up only when its record was queued directly as the target of command 7. Ours: the same (`ll_input::pick` gives a tie to the later object; deviations.md D-O13 is the open question of making 10014 readable).

**The approach point.**
- **Floor objects:** the member walks to the object's position on the 1/8-cell lattice.
- **Wall objects:** a point `$60` in front of the wall face (`$C0` for altars and fountains): `(x, y + d)` for a north wall, `(x − d, y)` for a west wall.
- **Following:** the walk follows a moving target unless its module has `+0x24` byte bit 6 ("fixed": wall objects, furniture, triggers, and torches).
- **Cancelling:** a target that becomes hidden or carried cancels the action. **Any blocked step cancels a take, put, operate, use or examine.** There's no detour, and the walk ends where the member stands. Confirmed in the emulator for tables and columns (O11): the member stops at the furniture (x 13.75 before a table at 14.5) with its action (`+0x14`) and script cleared, and the item stays on the floor. Confirmed for a monster too (R1_interaction_1): a `monster4` at x 14.5 stopped the member at 13.75, the same point as a table.
  - **Bumping a creature also alerts it:** a solid creature blocker goes to `$10CB4`, where `monster_alert` (`$1527A`) makes it target the member.

**Arrival and the action.** On arrival the member plays an item script, and its event 1 performs the action:

| Script | When | Event 1 (game ticks after arrival) |
|---|---|---|
| 7 | wall, north | 7 |
| 8 | wall, west | 7 |
| 9 / `$A` | floor take / put, and the examine of food or a flask on the floor | 10 |

**Examine without a script** **[static]**: an examine (command 7, `+0x15` bit 5) whose target isn't food or a flask (module `+0x25` bit 5 clear: a sign, a fountain) starts script 0 (`party_arrive_action` `$104C2`–`$104DA`): no pose. `party_examine_tick` (`$10850`) turns the member to the wall (facing 0 for a north-wall object, else 2: `$10866`–`$1087C`) and, through the two-step toggle `+0x2A` bit 3 (`$10882`), reads the sign or drinks on its second tick. Ours plays it so (`World::order_read`, `order_examine`); until 2026-12-15 it played the wall scripts 7/8 (the user saw a pose that retail doesn't have).

**At event 1:**
- the take (`$13B96`), put (`$13CA2`) or consume (`$10904`) runs;
- or a use request is queued with the hand item **as it is now**.

Nothing re-checks the distance at that moment. Action priority: take > put > operate/use > attack > examine.

**The use queue** (`$2EBC`, 5 entries at `$3555E`; a full queue drops the request). `$2D70` drains it every main-loop iteration, before events and gates: for each request, the target's `+0x14` bit 6 is set and `+0x1C` = the item (or −1). The target module reacts on its next tick.

**Gate actions on objects** (`$2C02`; logic.md has the engine):

| Action | Effect on the target |
|---|---|
| toggle | unless it is animating: `+0x14` bit 6 and **`+0x1C = −1`** (so a gate can't open a lock) |
| hide | refused if it is carried or already hidden; wakes every trigger on the level (`$FB28`); type negated; relight. A teleporter's hide is deferred one tick. |
| show | un-negates the type; wakes every trigger; sfx `$15` for items and wall objects; relight. A show on a visible teleporter doesn't cancel a pending hide. |
| on / off | unless it is animating: `+0x14` bit 6 if currently off / on (`+0x1C` untouched) |
| pulse | start the animation without a request (so without the request's sound) |

Because every show or hide wakes every pit, plate, teleporter, stair and exit on the level, a teleporter or pit that appears under something acts on it at once.

## Taking, putting, throwing
These are in party.md (inventory) and movement.md (throw flight). The parts that matter for objects:
- **Taking with a full pack** puts the old hand item where the taken one was. A carried torch taken against a wall torch swaps into the sconce.
- **The throw** (`$135BA`) takes the hand item out of the inventory.
  - **Flight time:** `min(distance/64, max(6, R[strength] − (weight/4 − 4)))` ticks.
  - **Thrown items** are caught by teleporters (below) and fly over pits.
  - **Damage:** 1–4 on a hit.
- **There is no drop command:** dropping is putting down within one cell.

## Containers, giving, FORCE (inventory screen)
- **Containers** open only in the inventory screen, as the hand item of the shown member. The screen then shows their six slots (`+0x12 +0x18 +0x1C +0x20 +0x22 +0x24`).
- **The content boxes work as the screen's other slots**, for a chest and a book alike: an item can be taken out of any box, put into any box, and moved from one box to another within the same container (for a book: scrolls reordered between its pages). Confirmed in play by the user (2026-12-09).
- **What a container takes:**
  - a chest takes anything except a chest, and puts out a torch;
  - a book takes only scrolls;
  - a chest can't go into any container.
- **The content zones work only for a chest or a book.** The inventory redraw (`$E748`) sets bit 7 of the first content zone's x word (`$12D98`), and clears it again (`$E752`–`$E77E`) only if the shown member's hand item is a chest (type 2) or a book (`$0F`). The zone scanner `$12CB2` stops at the first negative x, so with any other hand item zones 24–29 are absent and the content area does nothing. Confirmed in the emulator (O14): with a sword in hand, clicks on all six zones changed nothing.
- **Giving** puts an item into another member's **hand** (swapping), if that member is alive, not away, on a visible cell and within |dx| ≤ `$C0`, |dy| ≤ `$100`. Both limits are inclusive (`$C1` or `$101` hides the box). The tests (`$E4F2`, per member, against the shown member `ui_selected_member`) in order: not in the dead mask (a dying member still qualifies); on the shown member's level (`+0x1B`); its cell's visible bit (`map_slots` bit 7, the view's flood from the leader's cell, party.md Visibility, not one from the shown member); then the range, measured from the shown member. Out of range, the hand and shield zones are moved off-screen (status 3 in `$E31E`). The zones are recomputed only when the inventory screen redraws (`$F362` → `$E4F2`), so a member who walks out of range while it is open keeps the box until something redraws it, such as a click on a portrait. Confirmed in the emulator (P16).
- **Shields:** a member's shield box accepts only a shield.
- **The mouth zone** consumes food or a flask from the cursor.
- **The FORCE button** (inventory, `$EBA6`; manual: "the scales" [inferred], [manual.md](manual.md)) acts on the hand item:
  - **A book:** for each scroll that isn't full, +1 charge and −1 FORCE, until FORCE runs out.
  - **A scroll:** +1 charge, −1 FORCE.
  - **Anything else** whose module lacks `+0x36` bit 0 (weapons, bows, torches, food, bones): `+0x1E −= 1` and FORCE += 1, 2, 3 or 4 by magic level (table `$ECB1`: 1 at level 1, 2 at 2–4, 3 at 5–9, 4 at 10+), capped at 70. Nothing below 1 or at FORCE 70. The tests are equalities (`$EC4A`: `+0x1E` = 1, FORCE = `$46`), and a scroll's is `+0x1E` = `+0x1F` (`$EC26`, likewise each book page at `$EBF0`), so a value already past the limit would run on.

  So **FORCE is drained from equipment and spent on recharging scrolls**. A spent scroll sits at 1, not 0, so a full recharge costs 49 FORCE (confirmed in play, DOS).
- **The FORCE button repeats while held** (`$EB5A`): it has no latch and is tested before the click-edge check, so holding it transfers once per frame (50 per second); a short click is about 3. Only the sleep button has a latch. Confirmed in the emulator (P15):
  - a worn sword with a magician (magic level 2): condition −1 and FORCE +2 per frame, stopping at FORCE 70 while still held (37/26 → 15/70 in about 0.45 s);
  - a spent scroll with a warrior: +1 charge and −1 FORCE per frame, stopping at the scroll's maximum of 50 (4/57 → 50/11 in about 0.95 s).
- **Closing the inventory with an item on the cursor** drops it on the floor at the feet of the member it was taken from (`$E8B6`). That member comes from the slot pointer `$E318`, not from the shown member. Confirmed in the emulator (P14): a dagger lifted from member 2's hand box while member 0 was shown landed at member 2's feet.

## Wall-mounted inputs and plates
Every input that is on signals its gates **every game tick** (`gates_signal`). The gate inputs are cleared at the start of each tick and evaluated after the object loop.

**Self-reset** (`$2B46`). When an input changes state and its entry in a gate has a non-zero delay word, the input gets a toggle event for itself after that delay. In the data: 7 levers (one in two gates) and 4 plates.

| Type | Behaviour |
|---|---|
| `tlever` (6) | Any request (operate, toggle, on/off, self-reset) pulls it: sfx `$0C`, two animation frames per pull. On at frame & 3 == 2. When the animation stops it re-arms (clears "fired" of) the gate that targets it, if that gate has no delay/revert trailer. 45 levers. |
| `tbrick` (8) | Like the lever (sfx `$09`), **but its re-arm clears the fired bit of the *next* gate in the list**, not its own: a retail bug. On level 9 the gate "plate 11299 → pulse brick 11271" (four secret walls) therefore works only once. Confirmed in the emulator (O5): gate 412 kept its fired state after the brick's animation, and a second press did nothing. It makes no visible difference there: the brick stays on after one pulse, so a pulse-if-off would refuse anyway, and the walls are already gone. No other brick is ever a gate target (all 13 levels): gate 412 is the only gate that pulses a brick, so the bug can't show anywhere else. The gate it re-arms by mistake is 426 (light switch 11560 → on door 11246, revert on release); a re-fire there only repeats an on that is already on. The other 17 bricks are only gate inputs; their re-arm finds no gate (`$2ABA` returns −1) and clears nothing. 18 bricks. No Shadoworlds gate targets a brick (all 187 gates on the 12 levels scanned, every target resolved; the 15 SW bricks are gate inputs only), and level 9's gate 412 is not the last gate of its list. So the re-arm never reaches the `$FF` terminator in retail data. |
| `tlock` (9) | Once on, on for ever, and an open lock ignores further requests: its tick tests the on bit first (`tlock+$C2`, `btst #4,$14`) and skips the request, so a second key is kept (read from the module; ours since 2026-12-21, before which an open lock swallowed every matching key). A request with an item: the item must be a key (4) with the same code `+0x20`. The key is **consumed** (`api_9e`; also taken out of a chest or book if it was in one). The lock opens (sfx `$01`). A wrong key leaves the request pending (`+0x14` bit 6 set, the key's offset in `+0x1C`) and the key is kept; a correct key used later still works (confirmed in the emulator, O8). `+0x1C = 0` (the UNLOCK spell, code-`$0F` locks only) opens without a key. **Code `$0E` also clears `$32F9C`: the ending** (party.md; the ending plays, confirmed in play, DOS). `$32F9C` is set to `$FF` on every level entry (`$17CA4`). Each main-loop iteration runs `bset #7` on it at `$17D8E`, a test-and-set: finding bit 7 clear, it jumps to the ending at `$163D2` and leaves `$80` behind (the value seen in O16). Gate toggles can't open locks. |
| `tslot` (21) | Once on, on for ever. A request with a coin: the coin's frame (0 gold, 1 silver, 2 copper) selects a counter (`+0x1A`, `+0x21`, `+0x20`). If that counter is 0 the coin is refused and kept, with the request left pending. Otherwise counter −1, the coin is consumed, sfx `$0A`. The slot is on when all three counters are 0. Confirmed in the emulator (O8, O9). A coin's own `+0x1E` is never read. |
| `tlswitch` (18) | A **light sensor**: on while the light bits of the cell in front of it are non-zero. No picker selects it; the party works it by bringing light (a lit torch, the LIGHT spell). 43 placed, 68 gate inputs. Level 5 uses two as an ambush trigger: sensors 10611/10612 → gate 608 (mode 1) pulse lever 10620 (gate 626 → lever 10621); the levers drive gates 524–594 (mode 1), which show `monster7` 10614–10619 while lit and hide them every pass when dark. The sensors come on 3 ticks before the monsters appear, and live monsters vanish 3 ticks after the light leaves. Relighting after one of them is killed shows the dead record back as type 0 and crashes the Amiga (Guru `#0000000B`; logic.md, Target lookup). Confirmed in the emulator (R2_logic_2). |
| `tfswitch` (19) | Weight plate (movement.md). Its weigh scan skips no wall-mounted object: on level 3, wall torch 11843 (weight 13, 0x60 from the centre) presses plate 10207 (4..3999) at level entry, which opens door 10205 before the party arrives. Confirmed in the emulator (`tools/retail_cases/L3_TORCH_PLATE.py`: after the settle the plate shows frame 1 and is on, the door has swung open, and both stay so). Every plate with a wall torch in reach, all of them a torch (weight 13) on the east wall of the plate's own cell, 0x60 from the centre: Shadowlands 03:10150 (15..3999, torch 11704) and 09:11299 (1320..3999, torch 11300), where a person's weight decides anyway; 03:10207 above; and 10:11478 (exactly 10, torch 11480), which can then never be pressed: its sign gives the weight of Thor's hammer in silver, and the level's hammer 11481 (10) or ten coins make 23 with the torch. Only taking the torch off its wall opens that route. DOS is the same: the same records, and its scan (`TFSWITCH.OVR` `$121`–`$1BA`) makes the same tests, with no wall test either [static]. The Atari ST data disk holds the Amiga files. Shadoworlds has none [static: the record and module-box census in the bake]. We don't count wall-mounted objects (deviations.md, D-O15). The sum includes **carried items**, counts party members and bones ×4, and skips airborne objects and objects **in transit**. Pressed: frame 1, sfx `$0C`. Rescans only for 4 ticks after a touch (`+0x28` countdown). An item taken off without anything touching the plate leaves it pressed (confirmed in the emulator, O15); in practice the taker almost always touches it (movement.md). A monster killed on a plate leaves it pressed: nothing scans at the death or the loot drop (confirmed in the emulator, R2_movement_2). A re-weigh is triggered only by an object-scan mark, a gate show/hide (`triggers_arm_all`), the INIT at every level entry (also re-entry; confirmed in the emulator, R3_movement_1), or a gate/use request. Items delivered by a pit or teleporter don't press a plate until it is woken (R3_movement_1). Carryable items and party members all have module box `$40`. After a self-reset it stays nominally on but stops signalling until a rescan finds the weight out of range. |
| `tsign` (14) | Text by object id. 24 signs are hidden hints shown by gates (sfx `$15`). |
| `tkey` (4) | No tick; code in `+0x20`. |

## Doors, pits, stairs
- **Doors** (`tdoor`, `tsdoor`, `tsdoor1`, `tnsdoor`) can't be operated, aren't solid and aren't triggers. Only gates move them (on 139 times and off 4 times in the data).
  - **Animation:** a request animates the door (sfx `$02` for `tdoor`, `$00` for the others) and flips "open" when the animation stops. All doors start closed.
  - **Edge bits:** the cell edge's blocked bit follows the frame (objects.md).
  - **Pushing:** at each stop, `$111AC` pushes any party member or solid creature out of the door line, to the side it came from.
  - **Re-arm:** doors re-arm the gate that targets them, as levers do.
  - **Speed:** `tdoor` ticks every 2nd game tick, the others every 3rd.
- **Pits** (`tpit`, movement.md). Module `+0x27` bit 3 excludes an object, and it is set on `monster3`, `monster4`, `monster5`, the Lyncher and tables: **those monsters never fall into pits**. Confirmed in the emulator (M10): a `monster4` walked across an open pit, while a `monster7` fell in.
- **Stairs and exits** are walked into (movement.md).
- **Destroyable walls** (`destroy`) are gate targets only (logic.md). DOS differs: its `TDESTROY.OVR` tick always picks the west edge, so north-edge secret walls stay shut. Seen in play on level 4; predicted for the other north-edge walls on levels 3, 4 and 9 (logic.md).

## Teleporters
**`ttele`** (20) ticks every game tick.
- **Its scan** (when touched) checks every visible object on this level that isn't carried, isn't wall-mounted, and whose module lacks `+0x27` bit 1. It catches every item, monster, table, party member and spell projectile, at any height.
- **On overlap:**
  - it stays awake;
  - if the object already has `+0x14` bit 2 → **teleport**;
  - else **phase 1:** `+0x14` bits 2 and 7. Bit 7 freezes the object: its tick is skipped, and a thrown item's slot is skipped.
- **Deferred hide.** A gate hide leaves the teleporter visible one more tick. Its next tick hides it and sends whatever is already in phase 1, without catching anything new.
- **Teleport** (`ttele+$210`):
  - The object is hidden for a **transit** of 22 ticks and moved to the destination on level `+0x12`. Sfx `$17`.
  - **To another level:** the transit is 0; projectiles are destroyed; a thrown item's flight is cancelled. The cancel happens only when the teleporter actually sends the item: a level switch while a thrown item is frozen (phase 1, or a same-level transit) leaves its slot alive, and it then flies whatever object occupies that record on the new level (party.md; confirmed in the emulator, E8). The frozen item is stored with its level (`level_store_objects`, `$1320`), with its height cleared. When the party comes back it is not stuck: the teleporter's init arms it at every level entry (see Who wakes a teleporter), so an item in phase 1 is sent within a few ticks, and an item in transit finishes its transit. Its slot stayed on the other level, so it ends at the destination on the floor instead of finishing its flight. Confirmed in the emulator (R1_interaction_4, R1_party_2). Only an item whose teleporter is hidden at that time stays frozen (see Hover quirk).
  - **Party members:** land at the quarter-cell spot of their number; their actions and script are reset, and the level check runs (party.md).
  - **Creatures** landing outside their territory get an 8×8 box there (`api_3a`).
  - Contents and carried items follow.
- **No transit test:** an object in transit that touches another visible teleporter while still flagged can be sent on at once (relevant to level 4's ring of teleporters).
- **Who wakes a teleporter:**
  - monsters stepping on it, unless their `+0x14` bit 4 is set;
  - party members, projectiles and thrown items, always;
  - every gate show/hide on the level;
  - level entry: its init (`ttele` `$64`–`$86`) re-arms it every time the level is entered, so its first tick scans.

  Items lying on it are not noticed until one of these happens. Confirmed in the emulator (R1_party_2): with the teleporter asleep, an item frozen on it in phase 1 stayed put for 100 ticks; after the party left the level and came back, the teleporter was armed (`+0x07` bit 7) and the item was at the destination within 5 ticks.
- **A monster** whose avoid bit is clear walks on, is frozen a tick, sent, waits out the transit, then carries on with its old state. A teleporter that *appears* under a monster catches it whatever its avoid bit.

**A thrown item over a teleporter** (static chain):
1. The flight step overlaps the teleporter, marking it. The item isn't stopped.
2. The teleporter's scan in the same tick puts the item in phase 1.
3. Next tick the slot is skipped and the item is sent to exactly the destination.
4. **On the same level** the slot isn't cancelled. The item reappears 21–22 ticks after it was sent (about 2 s) and **keeps flying** with its remaining velocity, height and flight time.

Any throw whose path crosses the teleporter's square is caught. Confirmed in the emulator (O1, O3): on level 6 a ration thrown east at teleporter 10737 overlapped it at t694, was at the destination (2.5,11.5) at t695 (`+0x14` = `$AC`), reappeared at height 6 at t717, flew on and landed at (3.25,11.5).

**Hover quirk.** The cursor highlight blinks the same `+0x14` bit 2. Observed in the emulator (O13), throwing across a teleporter with the take cursor on it:
- **Blink on when the item arrives:** it is sent on first contact, with no phase 1, so bit 7 is never set and its flight is not frozen. It finishes its flight hidden in transit and reappears already landed. Position and timing differ from a normal throw by at most a tick.
- **Blink off after phase 1:** bit 2 is cleared and bit 7 kept. While the teleporter is still visible, the next overlap flags it again and it is sent one tick later.
- **Stuck until the next show.** The blink is written every frame by the take picker in the frame interrupt (`$AAEE` → `$B0EC` → `$B1A0`, at `$B266`–`$B276`) as bit 0 of the flip counter `$3537D`, so its phase changes once per main-loop iteration (`$18560`). If the teleporter's deferred hide (`ttele+$164`) comes in the tick right after phase 1 and the phase after that flip is clear, the item keeps bit 7 with bit 2 clear, and the hidden teleporter never scans again. Confirmed in the emulator (R1_interaction_2, hide timed by a breakpoint): the sword stayed frozen in mid-air (height 6) for 200+ ticks while the blink kept toggling its bit 2. The next show wakes the teleporter, which catches it again and sends it; it then keeps flying on its live slot and lands where an ordinary throw lands.
  - It only happens when the item enters the picker range in the same tick it overlaps the teleporter (pointer just past the teleporter's centre in the throw direction). With the pointer on the centre, the item is in range a tick earlier and is always sent.
  - In play this needs a hide in exactly that tick, e.g. the level 8 firegod teleporter 10945; a torch stuck there hangs until the brick is pulled again.
- **Taking a stuck item.** The take picker accepts it and the take works. But `party_pickup` (`$13B96`), `party_put_down` (`$13CA2`) and `cmd_throw` (`$135BA`) neither clear `+0x14` bit 7 nor free its thrown slot (`thrown_item_cancel`, `$DB10`, is not called). Only a teleporter clears bit 7.
  - **Carried:** the item stays frozen (`+0x14` `$80` → `$81`), and its own tick is skipped (`$FAAC`). It keeps the height it had when frozen (3 for a torch) and still follows its carrier.
  - **Its height hides it from plates.** The plate scan skips any object with a non-zero height (`tfswitch+$146`) and doesn't test carried, so a stuck item weighs nothing on a plate while it keeps its frozen height, carried or lying. Pits skip it too (the same `+0x06` test; code read). Confirmed in the emulator (R4_interaction_2): a sword (weight 10) stuck at height 6 left a carrier's plate sum at 360, and put on a plate it weighed 0.
  - **A level change grounds it.** `level_store_objects` (`$1320`) first runs `thrown_items_ground` (`$D940`), which zeroes the height of every object with `+0x14` bit 7 and a live slot. A stuck item always has one, so it ends at height 0, carried or lying. It stays frozen (bit 7), but its slot drives whatever record has the same index on the new level and is freed there within 2 ticks (as in E8). Back on its level it lies where it was put, height 0, no slot, and the plate INIT re-weighs it at its normal weight; carried, it stays in the hand and weighs normally when put down. Confirmed in the emulator (R4_interaction_2, R4_interaction_3).
  - **A frozen lit torch never burns**, in the air or carried: burning is in its own tick (`ttorch+$112`), so its low-fuel `light_dirty` never runs either. It stays lit and still lights, because `light_sources` (`$B66E`–`$B690`) tests type, level, transit, module `+0x25` bit 2 and `+0x15` bit 6, not bit 7. So it is an endless light until a teleporter sends it; after that it burns again, 1 fuel per about 92 ticks. Confirmed in the emulator (R3_interaction_2, R3_interaction_4): 600 ticks in the air and 600 carried by the leader at fuel 99, while a control torch went 99 → 85; carried, it followed the leader at height 3.
  - **Re-thrown:** `thrown_item_start` (`$DACA`) claims a second slot and sets height `$12`. `thrown_items_tick` skips every slot of a bit-7 item (`$D984`), so the item hangs at height 18 where the thrower stood. Each further throw leaks one more of the 8 slots at `$358E6`. Slots are freed only by `thrown_item_cancel` or a landing; `thrown_slots_clear` (`$D928`) runs only at game start, not on a level change.
  - **All 8 slots leaked:** `cmd_throw` still sets the facing, takes the hand item out (`inv_shift_out`, `$13DE8`), clears `+0x14` bit 0 and plays sfx 4 (`$1367A`–`$13682`). `thrown_item_start` then finds no slot (`bpl` at `$DAE4`) and writes nothing: no slot, no height `$12`, no `+0x14` bit 5, no `+0x11`. The item lies at the thrower's feet with its carried height (0 for a dagger taken from the floor). `cmd_throw` is its only caller, so every throw by any member is a drop until a teleporter sends the stuck item. Confirmed in the emulator (R3_interaction_1): after seven re-throws of a stuck sword filled slots 1–7, two dagger throws each left the dagger at the leader's position (10.5,12.5), height 0, `+0x14` `$00`, with the slots unchanged.
  - **Put:** it lies at the put point at the height it had (18 after a re-throw).
  - **Sent again** (e.g. put on the hidden teleporter's square, then a show wakes it): it reappears after the transit and all its leaked slots move it together, two slots at 0.5 cell per tick until the older one ends. Then the newer slot's timer runs out, it lands, and every slot is free.

  Confirmed in the emulator (R2_interaction_1, R2_interaction_2): a taken sword kept `+0x14` `$A1` and its old slot; re-thrown east it hung at (14.25,13.5), height 18, with slots 0 and 1 live and no movement over 80 ticks; a third throw left three live slots. Put on the teleporter's square and shown, it was sent to (14.5,17.5), stepped 0.5 cell per tick on two slots, then 0.25 per tick on one, and landed at (18.25,17.5) with no slot live. With all 8 slots leaked (R3_interaction_1) the sword, sent from the teleporter square, reappeared at (14.5,17.5), moved 8 × 0.25 cell per tick to (22.75,17.5) in about 4 ticks, landed, and freed all 8; a dagger thrown afterwards flew normally (slot 0) and landed at (13.75,12.5).

## Altars and fountains
- **Altar** (41), used with command 4. (Manual cross-reference: the story's "altar of regeneration"; its "Laws of Enchantment" say drained objects can't be recharged, which these altars do: [manual.md](manual.md).) Its charges are `+0x12`, and **all four altars have 1** (levels 3, 5 ×2, 11). At 0 it goes dark (frame | 3) and stops working.

  | Item used | Effect | Cost |
  |---|---|---|
  | book | every non-empty page recharged | one charge per page, until the altar runs dry |
  | chest, coin, flask, key, shield (module `+0x36` bit 0) | nothing | none |
  | bones | the member is revived with HP 1; the bones' slot is emptied | one charge |
  | anything else | `+0x1E = +0x1F` (weapon condition, bow charges, torch fuel, scroll power) | one charge |

  Ours spends the charge only on what it changes (D-O14): an item at its maximum costs nothing, and a book's full pages are passed over.

  Confirmed in the emulator (O10): a worn sword at condition 10 went to its maximum 99, the altar's charge went 1 → 0 and its frame 2 → 3 (dark). A second worn sword stayed at 10; the altar left that request pending (`+0x14` bit 6) and did nothing.

  **Where a revived member appears.** The altar sets the member's position to the altar's. But on the bones' next tick their position is copied into the member, and the bones still sit at their carrier's position (only their sub-cell byte is nudged). So the member reappears **in the cell of whoever carried the bones**, just in front of the altar. Confirmed in the emulator (C12): carrier at (14.5,10.75), altar at (14.5,10.0); the member was set to (14.5,10.0) with HP 1, the bones were nudged to (14.5,10.25), and on the bones' next tick the member stood there, in the carrier's cell (14,10). The altar's charge went to 0 and its frame to 3.
- **Fountain** (38) animates unless dry (frame 3). Nothing ever makes one dry.
  - **Examining it:** water = 70.
  - **Using an empty flask on it:** a water flask.
  - **Anything else:** ignored.

  33 fountains, one of them hidden (10693, "4 GOLD FOR REFRESHMENT").
- **Items with no tick of their own:** chests, books, scrolls, coins, keys, flasks, food, shields and weapons. Their behaviour lives in the main program and in the modules that read them (lock, slot, fountain, altar).
- **Furniture** (`tcolumn`, `ttable`, `ttree`) has no code. It is solid and can't be selected. Tables can be teleported.

## Puzzles built on these mechanics
| Level | Puzzle | How it works |
|---|---|---|
| 10 | **Monster ambush** | A sealed 24-cell pocket (x 21–26, y 3–6; nothing leads in) holds three 999-HP `monster2` on hidden teleporters 11334 and 11336, none avoiding teleporters, with territory (22,3)+(4,1). The pocket also holds the **code-8 key 11350** (on 11336) and the **code-9 key 11351** (on 11334). The teleporters' destinations are plates 11320/11321, behind secret walls, needing 1200–3999 = the whole party. **Each plate opens only its own teleporter:** 11320 → 11334 (code-9 key), 11321 → 11336 (code-8 key), so both keys need both plates, together or in turn. The plate presses only with all four members on it (three do nothing). The teleporter appears 25 ticks after the press and stays 72–73 ticks. It sends what lies on it when it appears, plus any monster that wanders onto it in that window, so the number of monsters varies (2 and 1 in two runs). The monsters get new 8×8 territories (18,6) / (21,6), and they kill a weak party within seconds. Confirmed in the emulator (O4, O4b). **Both keys arrive if the party survives:** plate 11320 then 11321 in one run delivered key 11351 and then key 11350, each with the monsters standing on its teleporter at that moment. All three `monster2` came out over the two waves, one having wandered onto the open teleporter (R1_interaction_3; the monsters were hidden by a poke on arrival, so the party never fought). The keys open locks 11355 and 11356 at (41.5,7) and (42.5,7). A sign by the secret walls: "I THINK YOU'VE GOT COMPANY". |
| 6 | Trap teleports | Hidden teleporters 11770/11784/11797 lie on plates of the same position (weight 4–3999). Stepping on one shows the teleporter, which catches the member at once and sends it to the west room ("FORFEIT ALL YOUR POSSESSIONS", plate 11773, exactly 360 = one member with nothing). The silver bait coins on two of them travel along. The free-roaming `monster7` and the Valkyrie there avoid neither plates nor teleporters and are sent too, with no party involvement, so the west room collects roamers over time. Confirmed in the emulator (R3_magic_2, R3_magic_2b, party walled away): 11784 sent 10801, 10804 and 10802 to (5.625,34.375); 11770 sent 10805 and 10807 to (5.375,31.625); 11797 sent 12228, 10798, 10802 and 10799 to (8.25,30.625), over t4250–t37800. |
| 8 | "SEND AN APPROPRIATE GIFT TO THE FIREGOD" | Brick 10944 shows teleporter 10945 at (53.5,21.5) for 9 ticks (brick delay 8 plus the deferred hide). Its destination (33.5,17.375) is by light switch 11114, which hides pits 11111–11113. A **lit torch** thrown across the teleporter in that window is sent there, flies on to the wall at x 34 and lands. The switch reacts 2 ticks after the landing, not while the torch is in transit or airborne. The brick is 6 cells from the teleporter, so one member pulls while another throws; a member can reach the brick side by walking into one of the pits, whose destinations (x 61.5–61.75) lie east of them. Confirmed in the emulator (O3). |
| 8 | "3 COINS" / "YOU NEED 3 WISHES" | Plate 10905 needs exactly 1 and shows teleporter 10908 on itself. A single coin on it is caught and sent onto plate 10904 (2–3999), which opens doors 10861/10862. A coin in transit isn't counted, and the plate rescans only when the next show wakes it. So coin 1 → nothing, coin 2 → the plate counts 1, coin 3's show → it counts 2 → the doors open. Putting a coin makes the member walk onto plate 10905, so it presses only when the member steps off. The teleporter is visible about 5 ticks per coin (it reverts on release). Confirmed in the emulator (O6): the doors got their request 9 ticks after coin 3's show and were open 12 ticks before coin 3 landed. Afterwards the three coins can be taken back from plate 10904; the plate releases but the doors stay open (`tools/retail_cases/COINS_L8.py`). |
| 8 | "TRAVEL LIGHT" | Plate 11125 (≥ 361) shows teleporter 11135: a member carrying anything is sent away. |
| 8 | "STAND THE SACRIFICE HERE. NO WORLDLY POSSESSIONS ALLOWED" | Plate 10912 needs exactly 360: one member, empty-handed. It shows exits 10911 (51.5,10.5), which stays, and 10935 (55.5,10.5), only while the plate is held (gate 210 reverts on release). Confirmed in the emulator (O7): a member carrying one coin did nothing. |
| 9 | "TOSS A COIN" | A corridor (row 17) of four pit-and-plate pairs: pits 11249/11250/11251/11252 at x 49.5/47.5/45.5/43.5, plates 11255–11258 (exactly 1) at 48.5/46.5/44.5/42.5. A thrown coin flies over a pit (airborne) and lands on the next plate, which hides that pit; the member walks over, picks the coin up from the plate (the pit comes back behind it) and throws again. One coin carries a member through all four and is kept. Confirmed in the emulator (`tools/retail_cases/COINS_L9.py`). |
| 4 | Shops | Coin slots under signs ("LUCKY DIP - 3 GOLD", "1 SILVER FOR GOOD ADVICE", bread/chicken/steak). **Data quirk:** "BREAD - 2 COPPER" (sign 10331) sits by slot 10328, which needs **3** copper; chicken (3) and steak (4) match. Confirmed in the emulator (O9): two copper are taken and do nothing; the third shows two rations (10334, 10337). |
| 4 | Forced choice | Level 4's only code-5 key, 10289, opens one of three code-5 locks (10290–10292), each opening a different door. Level 2 has another code-5 key (11087) and lock (11086). |
| 4 | Teleporter ring | Teleporters 10438 → 10439 → 10440 → 10438, shown by three levers for 24 ticks, each landing on the next. Lever 10390 shows 10388, whose destination plate hides two pits. |
| 3 | "CAST SOME LIGHT ON THE PROBLEM" | A hidden sign (10176) for light-switch puzzles. Levers 10108/10113 show party teleporters 10109/10114. |
| 9 | The pit room trap | Ankh lock 11182 at (23.5,51) is wired to no gate: it consumes an ankh and does nothing. Forced exit 11200 at (27.5,51.5) always returns the party to (23.5,51.625), the room's start beside that lock; loose ankh 11199 lies just in front of it (26.625,51.75) and can't be taken: a floor take walks to the item's own spot, which only touches pit 11192 (25,51), pit 11194 (26,52) and the exit (27,51), but every way into it overlaps one of them, and no pit, teleporter or exit in the game lands near it. Lock and key are both bait [static: module boxes, pits and exits 0x80, members 0x40, strict overlap; not run in the emulator]. The way on: all 12 pits (11188–11198, 11201) drop to the same level at about (60.4,3.7), by light sensor 11202 (62.875,3.5), which opens the east doors 11178/11179 (8 ticks); a lit torch thrown down any pit lights it (the user, in play, 2026-12-23). Slot 12371 (1 silver) shows sign 12370, "PERFECT SYNCHRONICITY"; the west doors 11169/11170 belong to invisible lever 11175 at (13.5,51). |
| 2–11 | The ankh keys | Level 11's seven locks (12446–12452) all take key code 15, the ankh (`tkey` frame 15; our name ANKH KEY). Twelve ankhs exist: one in a chest on each of levels 2–10 (11545, 11547, 11548, 11551, 11552, 11555, 11556, 11559, 12405), a loose one on level 9 (11199), and two carried by Anubis types on level 11 (12468, 12470), dropped when they die. So the trail through the game gives ten before level 11, three more than its locks need with the two found there, and a party can miss up to five (the user, from a walkthrough: "at least 5", which fits). The usual losses: level 9's dead lock 11182 (one spent), its loose ankh by the exit (out of reach), so 11 can be had, four more than the locks need, and the two Anubis guards of level 11, who share their ground with its hard scorpions and may be meant to be run past. |

## Needs an emulator (and how to see it by playing)

| Question | In play |
|---|---|
| In R4_interaction_1 (t7) a leader wedged against monster A was re-ordered onto monster B; its blocked step punched A but ctrl `+4` stayed B, so the `$10CB4` retarget didn't run. Which block path was it (`party_step_check` `$103E0` refusing the step, or a creature block through `$10CB4`)? Does it matter that `+4` stays B, e.g. does the order end when B dies (swing-end test at `$1082A` reads `+4`'s HP) rather than A? | Hold attack on a second monster while wedged against a first, kill the second by other means and see whether the member stops hitting the first. |
| A target-less attack (floor click in attack mode) never swings (combat.md), but in R4_interaction_1 a command 6 with target −1 whose step bumped a creature was re-targeted onto it (`$10CD0`) and punched it. Does a single attack click on floor next to a monster always become an attack on it? | Click once in attack mode on the floor just beside an adjacent monster and watch for a swing. |
| A stuck item that went through a level change keeps `+0x14` bit 7 but has no slot (R4_interaction_2/3). Is its own tick skipped for good, so a stuck torch carried across a level stays an endless light? When a teleporter later sends it, does it just appear on the floor at the destination with no flight? | Carry a stuck lit torch to another level, watch its fuel, then put it on a shown teleporter. |
