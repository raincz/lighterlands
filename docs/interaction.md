# Interacting with the world (retail, Amiga SKR)

What the party can do to world objects and how those objects respond: the cursor pickers, walking up to an object, taking, putting, throwing, containers, using items on objects, the wall-mounted inputs, floor plates, doors, pits, teleporters, altars and fountains, plus the puzzles built from them. The gate engine itself is in [logic.md](logic.md), commands and inventory in [party.md](party.md). This page describes the original only.

Addresses refer to the Amiga SKR main program; `tlock+$C2` means offset `$C2` in `tlock.obj`. Names come from [symbols/shadowlands-amiga-skr.sym](symbols/shadowlands-amiga-skr.sym).

**Confidence.** Statements without a tag were read from the code and checked by an independent reviewer. **[inferred]** means reasoned but not fully traced. **[needs-emulator]** means runtime only (list at the end).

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
  - **The level 10 ambush:** monsters and two keys sealed in a pocket drop onto the party.
  - **Level 8 throwing puzzles:** a lit torch for the "firegod", single coins sent onto a plate.
  - **Single-use altars**, and a coin slot that charges 3 for "2 COPPER" bread.

## From click to action

**Cursor modes and pickers.** The click handlers (`$AB9C` by cursor mode) accept only left clicks on a visible point inside the level, and build commands for the leader. Each picker scans objects from the highest index down and takes the first match within `max + min/4 ≤ $80` of the click:

| Mode | Picker | Candidates | Command |
|---|---|---|---|
| 3 take/operate | `$B1A0` | carryable items (module `+0x24` bit 8); levers and bricks (`+0x36` bit 2) unless animating | 1 take, or 3 operate |
| 6 attack/use/cast | `$B284` | creatures (and, with a spell item, party members); **altar, fountain, lock, slot** (`+0x24` bit 9) | 4 use on, or attack/cast |
| `$A` examine | `$B396` | signs and fountains (`+0x25` bit 4); food and flasks (`+0x25` bit 5) | 7 |
| 5 put/throw | — | — | 2 put (within one cell) or 5 throw |

- **Common rules:** the pickers skip hidden, carried, other-level objects and the leader.
  - A wall-mounted object needs a click on its wall face; any other object needs a floor click.
  - **Hover highlight:** they also blink the object under the cursor through `+0x14` bit 2, the same bit the teleporter uses for its first phase (see Teleporters).
- **Mode 6 builds command 4** when:
  - the target is an **altar** (any hand item, even none, which the altar ignores);
  - or the hand item is neither a weapon nor a spell item, and the target is a lock, slot or fountain.

  **A torch counts as a weapon** (module `+0x25` bit 0), so it can only be used on an altar.
- **Put or throw:** only torches can be put on walls; every other item goes on the floor.

**The approach point.**
- **Floor objects:** the member walks to the object's position on the 1/8-cell lattice.
- **Wall objects:** a point `$60` in front of the wall face (`$C0` for altars and fountains): `(x, y + d)` for a north wall, `(x − d, y)` for a west wall.
- **Following:** the walk follows a moving target unless its module has `+0x24` byte bit 6 ("fixed": wall objects, furniture, triggers, and torches).
- **Cancelling:** a target that becomes hidden or carried cancels the action. **Any blocked step cancels a take, put, operate, use or examine.** There's no detour, and the walk ends where the member stands.

**Arrival and the action.** On arrival the member plays an item script, and its event 1 performs the action:

| Script | When | Event 1 (game ticks after arrival) |
|---|---|---|
| 7 | wall, north | 7 |
| 8 | wall, west | 7 |
| 9 / `$A` | floor take / put | 10 |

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
- **What a container takes:**
  - a chest takes anything except a chest, and puts out a torch;
  - a book takes only scrolls;
  - a chest can't go into any container.
- **No container check on the slots** **[inferred]**. The content zones read the hand item's fields whatever it is, so with a non-container in hand they would read a sword's fields as object offsets **[needs-emulator]**.
- **Giving** puts an item into another member's **hand** (swapping), if that member is alive, not away, on a visible cell and within |dx| ≤ `$C0`, |dy| ≤ `$100`.
- **Shields:** a member's shield box accepts only a shield.
- **The mouth zone** consumes food or a flask from the cursor.
- **The FORCE button** (inventory, `$EBA6`) acts on the hand item:
  - **A book:** for each scroll that isn't full, +1 charge and −1 FORCE, until FORCE runs out.
  - **A scroll:** +1 charge, −1 FORCE.
  - **Anything else** whose module lacks `+0x36` bit 0 (weapons, bows, torches, food, bones): `+0x1E −= 1` and FORCE += 1, 2, 3 or 4 by magic level (table `$ECB1`: 1 at level 1, 2 at 2–4, 3 at 5–9, 4 at 10+), capped at 70. Nothing below 1 or at FORCE 70.

  So **FORCE is drained from equipment and spent on recharging scrolls**. A spent scroll sits at 1, not 0, so a full recharge costs 49 FORCE (confirmed in play, DOS).
- **The FORCE button repeats while held** (`$EB5A`): it has no latch and is tested before the click-edge check, so holding it transfers one point per frame-interrupt dispatch (up to 50 per second). Only the sleep button has a latch.
- **Closing the inventory with an item on the cursor** drops it on the floor at the feet of the member it was taken from (`$E8B6`).

## Wall-mounted inputs and plates
Every input that is on signals its gates **every game tick** (`gates_signal`). The gate inputs are cleared at the start of each tick and evaluated after the object loop.

**Self-reset** (`$2B46`). When an input changes state and its entry in a gate has a non-zero delay word, the input gets a toggle event for itself after that delay. In the data: 7 levers (one in two gates) and 4 plates.

| Type | Behaviour |
|---|---|
| `tlever` (6) | Any request (operate, toggle, on/off, self-reset) pulls it: sfx `$0C`, two animation frames per pull. On at frame & 3 == 2. When the animation stops it re-arms (clears "fired" of) the gate that targets it, if that gate has no delay/revert trailer. 45 levers. |
| `tbrick` (8) | Like the lever (sfx `$09`), **but its re-arm clears the fired bit of the *next* gate in the list**, not its own: a retail bug. On level 9 the gate "plate 11299 → pulse brick 11271" (four secret walls) therefore works only once. 18 bricks. |
| `tlock` (9) | Once on, on for ever. A request with an item: the item must be a key (4) with the same code `+0x20`. The key is **consumed** (`api_9e`; also taken out of a chest or book if it was in one). The lock opens (sfx `$01`). A wrong key leaves the request pending; nothing happens. `+0x1C = 0` (the UNLOCK spell, code-`$0F` locks only) opens without a key. **Code `$0E` also clears `$32F9C`: the ending** (party.md). Gate toggles can't open locks. |
| `tslot` (21) | Once on, on for ever. A request with a coin: the coin's frame (0 gold, 1 silver, 2 copper) selects a counter (`+0x1A`, `+0x21`, `+0x20`). If that counter is 0 the coin is refused and kept. Otherwise counter −1, the coin is consumed, sfx `$0A`. The slot is on when all three counters are 0. A coin's own `+0x1E` is never read. |
| `tlswitch` (18) | A **light sensor**: on while the light bits of the cell in front of it are non-zero. No picker selects it; the party works it by bringing light (a lit torch, the LIGHT spell). 43 placed, 68 gate inputs. |
| `tfswitch` (19) | Weight plate (movement.md). The sum includes **carried items**, counts party members and bones ×4, and skips airborne objects and objects **in transit**. Pressed: frame 1, sfx `$0C`. Rescans only for 4 ticks after a touch. After a self-reset it stays nominally on but stops signalling until a rescan finds the weight out of range. |
| `tsign` (14) | Text by object id. 24 signs are hidden hints shown by gates (sfx `$15`). |
| `tkey` (4) | No tick; code in `+0x20`. |

## Doors, pits, stairs
- **Doors** (`tdoor`, `tsdoor`, `tsdoor1`, `tnsdoor`) can't be operated, aren't solid and aren't triggers. Only gates move them (on 139 times and off 4 times in the data).
  - **Animation:** a request animates the door (sfx `$02` for `tdoor`, `$00` for the others) and flips "open" when the animation stops. All doors start closed.
  - **Edge bits:** the cell edge's blocked bit follows the frame (objects.md).
  - **Pushing:** at each stop, `$111AC` pushes any party member or solid creature out of the door line, to the side it came from.
  - **Re-arm:** doors re-arm the gate that targets them, as levers do.
  - **Speed:** `tdoor` ticks every 2nd game tick, the others every 3rd.
- **Pits** (`tpit`, movement.md). Module `+0x27` bit 3 excludes an object, and it is set on `monster3`, `monster4`, `monster5`, the Lyncher and tables: **those monsters never fall into pits**.
- **Stairs and exits** are walked into (movement.md).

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
  - **To another level:** the transit is 0; projectiles are destroyed; a thrown item's flight is cancelled.
  - **Party members:** land at the quarter-cell spot of their number; their actions and script are reset, and the level check runs (party.md).
  - **Creatures** landing outside their territory get an 8×8 box there (`api_3a`).
  - Contents and carried items follow.
- **No transit test:** an object in transit that touches another visible teleporter while still flagged can be sent on at once (relevant to level 4's ring of teleporters).
- **Who wakes a teleporter:**
  - monsters stepping on it, unless their `+0x14` bit 4 is set;
  - party members, projectiles and thrown items, always;
  - every gate show/hide on the level.

  Items lying on it are not noticed until one of these happens.
- **A monster** whose avoid bit is clear walks on, is frozen a tick, sent, waits out the transit, then carries on with its old state. A teleporter that *appears* under a monster catches it whatever its avoid bit.

**A thrown item over a teleporter** (static chain):
1. The flight step overlaps the teleporter, marking it. The item isn't stopped.
2. The teleporter's scan in the same tick puts the item in phase 1.
3. Next tick the slot is skipped and the item is sent to exactly the destination.
4. **On the same level** the slot isn't cancelled. About 20 ticks later the item reappears and **keeps flying** with its remaining velocity and time.

Any throw whose path crosses the teleporter's square is caught.

**Hover quirk.** The cursor highlight blinks the same `+0x14` bit 2. A hovered object touched on a teleporter skips the freeze and is sent at once. Moving the cursor off an object in phase 1 clears its bit 2 while bit 7 stays set; if the teleporter is then hidden, the object stays frozen for good **[needs-emulator]**.

## Altars and fountains
- **Altar** (41), used with command 4. Its charges are `+0x12`, and **all four altars have 1** (levels 3, 5 ×2, 11). At 0 it goes dark (frame | 3) and stops working.

  | Item used | Effect | Cost |
  |---|---|---|
  | book | every non-empty page recharged | one charge per page, until the altar runs dry |
  | chest, coin, flask, key, shield (module `+0x36` bit 0) | nothing | none |
  | bones | the member is revived with HP 1; the bones' slot is emptied | one charge |
  | anything else | `+0x1E = +0x1F` (weapon condition, bow charges, torch fuel, scroll power) | one charge |

  **Where a revived member appears.** The altar sets the member's position to the altar's. But on the bones' next tick their position is copied into the member, and the bones still sit at their carrier's position (only their sub-cell byte is nudged). So the member reappears **in the cell of whoever carried the bones**, just in front of the altar.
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
| 10 | **Monster ambush** | A sealed 24-cell pocket (x 21–26, y 3–6; nothing leads in) holds three 999-HP `monster2` on hidden teleporters 11334 and 11336, none avoiding teleporters, with territory (22,3)+(4,1). The pocket also holds the **code-8 key 11350** (on 11336) and the **code-9 key 11351** (on 11334). The teleporters' destinations are plates 11320/11321, behind secret walls, needing 1200–3999 = the whole party. When the party stands on a plate, the teleporters appear 24 ticks later for 72 ticks, and monsters and keys land on the party. The monsters get new 8×8 territories (18,6) / (21,6). The keys open locks 11355 and 11356 at (41.5,7) and (42.5,7). A sign by the secret walls: "I THINK YOU'VE GOT COMPANY". |
| 6 | Trap teleports | Hidden teleporters 11770/11784/11797 lie on plates of the same position (weight 4–3999). Stepping on one shows the teleporter, which catches the member at once and sends it to the west room ("FORFEIT ALL YOUR POSSESSIONS", plate 11773, exactly 360 = one member with nothing). The silver bait coins on two of them travel along. The free-roaming `monster7` there avoid neither plates nor teleporters, so they can be sent too **[inferred]**. |
| 8 | "SEND AN APPROPRIATE GIFT TO THE FIREGOD" | Brick 10944 shows teleporter 10945 for 8 ticks. Its destination is the lit cell of light switch 11114, which hides pits 11111–11113. A **lit torch** thrown across the teleporter in that window is sent there and keeps flying; it only has to light the switch's cell **[needs-emulator]**. The brick is 6 cells from the teleporter, so one member pulls while another throws. |
| 8 | "3 COINS" / "YOU NEED 3 WISHES" | Plate 10905 needs exactly 1 and shows teleporter 10908 on itself. A single coin on it is caught and sent onto plate 10904 (2–3999), which opens doors 10861/10862. A coin in transit isn't counted, and the plate rescans only when the next show wakes it. So coin 1 → nothing, coin 2 → the plate counts 1, coin 3's show → it counts 2 → the doors open. |
| 8 | "TRAVEL LIGHT" | Plate 11125 (≥ 361) shows teleporter 11135: a member carrying anything is sent away. |
| 8 | "STAND THE SACRIFICE HERE. NO WORLDLY POSSESSIONS ALLOWED" | Plate 10912 needs exactly 360: one member, empty-handed. |
| 9 | "TOSS A COIN" | Plate 11255 needs exactly 1, behind open pit 11249. A thrown coin flies over the pit (airborne) and lands on the plate, which hides the pit. A member stepping onto the plate brings the pit back. |
| 4 | Shops | Coin slots under signs ("LUCKY DIP - 3 GOLD", "1 SILVER FOR GOOD ADVICE", bread/chicken/steak). **Data quirk:** "BREAD - 2 COPPER" (sign 10331) sits by slot 10328, which needs **3** copper; chicken (3) and steak (4) match. |
| 4 | Forced choice | The only code-5 key, 10289, opens one of three code-5 locks (10290–10292), each opening a different door. |
| 4 | Teleporter ring | Teleporters 10438 → 10439 → 10440 → 10438, shown by three levers for 24 ticks, each landing on the next. Lever 10390 shows 10388, whose destination plate hides two pits. |
| 3 | "CAST SOME LIGHT ON THE PROBLEM" | A hidden sign (10176) for light-switch puzzles. Levers 10108/10113 show party teleporters 10109/10114. |

## Needs an emulator (and how to see it by playing)

| Question | In play |
|---|---|
| Thrown item through a teleporter | Throw any item across a visible teleporter (e.g. level 6, the pair at (18.5,11.5)/(1.5,11.5)): it vanishes, reappears about a second later at the other end and keeps flying. |
| Firegod gift (level 8) | Pull brick 10944 and throw a lit torch across the teleporter that appears at (53.5,21.5): the three pits at (57.5, 20.5–22.5) close. |
| Level 10 ambush | Stand all four on the plate at (22.5,10.5) or (25.5,10.5): seconds later three monsters and two keys (codes 8 and 9) land on you. Three members don't trigger it. |
| Brick bug (level 9) | Four on the plate at (32.5,22.5) opens the secret walls by brick (32.875,24.5). Step off and on again: they don't open a second time. |
| 3 COINS (level 8) | After the first coin the doors stay shut; after the third coin's teleporter flashes they open before the coin is seen to arrive. |
| Member weight 90 | "STAND THE SACRIFICE HERE": one character with an empty inventory triggers it; carrying a coin doesn't. |
| FORCE button | In the inventory, a worn sword in hand + the top-left button: its condition drops by one and FORCE rises; with a spent scroll, the reverse. |
| Give range | The other members' hand boxes vanish when they are more than ¾ cell away in x or 1 cell in y. |
| Keys and coins | A wrong key does nothing and is kept; the right one disappears. A silver coin in a gold-only slot is refused. |
| Bread costs 3 | Two copper in the "BREAD - 2 COPPER" slot gives nothing; a third gives bread. |
| Single-use altar | Restore a worn item at an altar: its fire goes out, and a second item does nothing. |
| Blocked approach | Click to take an item behind a monster or table: the character stops and doesn't take it. |
| No pits for big monsters | Lure a `monster4` over an open pit: it walks across. |
| Torch on a lock | With a torch in hand, a lock isn't a use target. |
| Hover quirk | Throw an item onto a visible teleporter while keeping the take cursor on it: does the pause disappear, or the item stick? |
| Container zones with a non-container | Hold a sword and click where a chest's contents would be: does anything happen? |
| Final lock (level 13) | Using the code-14 key starts the ending. |
