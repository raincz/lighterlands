# Objects: records, types, sprite modules

Addresses refer to the Amiga SKR main program (`amiga-prog-4c42ea3d`, loaded at `$1000`). Verified by `tools/render_objs.py`, which draws a level's objects over its map in the original projection. Level 1's forest and level 3's dungeon both come out right: trees, torches on walls, doors in wall gaps, monsters in corridors.

## Object types

The type id is an index into a name table compiled into the engine: Amiga `$3F7A` (12-byte names, starting at type 1), DOS `MAIN.EXE` (8-byte names, starting at type 0 `tplayer`). `ll_formats::module::TYPE_NAMES` holds the full list.

```
 0 tplayer   1 ttorch    2 tchest    3 tdoor     4 tkey      5 tstairs   6 tlever    7 tcolumn
 8 tbrick    9 tlock    10 ttable   11 tsword   12 tbones   13 texit    14 tsign    15 tbook
16 tscroll  17 tfireb   18 tlswitch 19 tfswitch 20 ttele    21 tslot    22 tcoin    23 tpit
24 tsdoor   25 tsdoor1  26 tnsdoor  27 tfood    28 tmissile 29 tbow     30 tflask   31-37 monster1-7
38 fountain 39 destroy  40 shield   41 altar    42 mine     43 freeze   44 twaterb  45 tlightin
46 tpcloud  47 tunlock  48 tnonmat  49 taxe     50 tdaxe    51 thammer  52 ttree    53 tdagger
54 tstaff   55 tstick   56 tmummy   57 trat     58 tfireman 59 tvalk    60 tanubis  61 tlyncher
```
Module files: Amiga `<name>.obj` on the data disk; DOS `TYPES/<first 8 chars>.OVR` (`fountain` → `TFOUNT`). The Amiga data disk has no `tplayer`; its party sprites are presumably in the main program.

## Object record (48 bytes, big-endian)

| Offset | Meaning | Confidence |
|---|---|---|
| +0x00 | s16 type. A negative value stores `!type` (bitwise not): present but hidden. A gate's "show" flips it back (hidden food −28 → 27, teleporter −21 → 20). Some retail templates are stored hidden, e.g. the first tmummy record (`$FFC7`). A dead member is `$FFFF` (`!0`). A consumed or freed record is −1 (`$FFFF`): `object_consume` (`$2EF4`) and monster death (`$154CA`) set it and keep +0x26. Freed records are reused at once (a dead monster's record becomes the next fireball). Level and save packing drop `$FFFF` records (`$10FC`–`$1102`). | confirmed (loader `$3E92`; emulator runs) |
| +0x02 | u16 x, in 1/256 cell | confirmed (rendering) |
| +0x04 | u16 y, in 1/256 cell | confirmed |
| +0x08 | bit 1: rotated 90° (module footprint `+0x1E`/`+0x20` swapped) | confirmed |
| +0x0A | u16 frame index into the type's sprite frames | confirmed (tree states) |
| +0x0C | runtime: pointer to the type module. Set for every record, on every level, at each level load from the module pointer table (`objects_load` `$3EAE`). `sub_39a0` (`$39A0`) loads modules only for types that have a record on the current level (+0x1B = 0, `$39D6`) and sets every other table entry to `$FFFFFFFF` (`$3A04`). So an off-level record whose type isn't on the current level holds `$FFFFFFFF`, e.g. a monster7 record while on level 1. | confirmed in the emulator (R3_magic_1b) |
| +0x0E | stale runtime pointer saved with the file | likely |
| +0x10 | u8 tick period. The object loop (`$FA96`–`$FAE6`) ticks an object when its countdown +0x11 is 0 and reloads +0x11 from +0x10; otherwise it decrements +0x11. So the type's tick runs every +0x10 + 1 game ticks. Most records hold `$0100` (period 1, every 2nd tick). All 122 retail tsdoor, tsdoor1 and tnsdoor records have period 2 (every 3rd tick); all 21 tdoors have period 1. All of them start with +0x11 = 0. | confirmed (object loop; monsters.md, movement.md) |
| +0x11 | u8 tick countdown (also holds a monster's freeze, monsters.md). Hidden objects are skipped before the countdown (`$FA96` `bmi`), so a hidden door's phase freezes until it is shown. | confirmed |
| +0x14 | state: bit 6 change requested, bit 1 animating, bit 4 **on**, bit 0 **carried**, bit 3 not drawn, bits 7/2 teleporter contact (see Teleporter) | confirmed |
| | **Bit 0, carried:** set on items in a member's inventory or inside a container. A take command on an item with bit 0 is cancelled silently (`party_walk_target_carried` `$102E6`, inside `party_walk_tick` `$1028E`), and the draw list skips it. Retail items stored inside chests or books keep it in the level data (scroll 10245, sword 12048, dagger 12000). | confirmed in the emulator |
| | **Bit 6, request:** a refused item leaves it set. A wrong key or coin leaves the lock or slot with bit 6 set and the item's offset in +0x1C; the item stays in hand, and a correct item later still works. A spent altar also keeps bit 6 set and ignores the use. | confirmed in the emulator (O8, O10) |
| +0x15 | signals: bit 1 state changed, bit 0 reset pending; torches: bit 6 lit, bit 3 wall-mounted | confirmed |
| +0x16 | wall-mounted types: runtime map-cell pointer; transport types (teleporter, exit): destination x, with +0x18 destination y and +0x12 the destination level, 0-based (see logic.md); carried items: the carrier's table offset (index × 48) | confirmed |
| +0x1B | non-zero: object is on another level (relative), skipped by everything | confirmed |
| +0x1C | runtime: offset of the object being used on this one (key → lock, coin → slot) | confirmed (O8) |
| +0x22, +0x24, +0x1E, +0x12 | **input types: output gates** (byte offsets into the level's gate list, −1 none) | confirmed, see [logic.md](logic.md) |
| +0x12, 18, 1C, 20, 22, 24 | **chests (2) and books (15)**: contained objects, as byte offsets (index × 48) into the level's list, −1 = empty. Rebased by `$1402` when a level is spliced into the global table at `$44E20`. Retail chest 10060 holds `$0030` and `$0060`. A chest copied to another level without clearing these "contains" unrelated records, and opening the inventory with it in hand crashed the game (Guru `#0000000B`). | confirmed |
| +0x26 | u16 global object id (10000+). It is also the key of the object's message in `text.dat`: sign id 10014 → "BEYOND THIS POINT LIES GREAT EVIL"; how the message is shown: [ui.md](ui.md), Messages. A freed record keeps its id; `object_alloc` (`$11120`) sets it to `$FFFF` when it reuses the slot. | confirmed |
| everything else | type-specific parameters, read by the type's code | open |

### Door frames
Frames come in sets of 8: 0–3 the door, 4–7 the same door as an orange outline. The outline is shown when the door is in front of the party (the cutaway). Several levels were saved with outline frames set, so bit 2 is a view concern, not state.
- **Tick rate:** "per tick" below means the module's tick. Sliding doors and portcullises tick every 3rd game tick (+0x10 = 2), swinging doors every 2nd (+0x10 = 1). A hidden door doesn't tick.
- **Sliding doors (tsdoor, tsdoor1):** the module tick routines are at +0x100 (tsdoor) and +0x104 (tsdoor1).
  - **Frames:** a use request starts the animation. Each tick the frame steps (frame + 1) & 3, and the animation stops on an even frame. So opening runs 0 → 1 → 2 and closing 2 → 3 → 0.
  - **Images:** frame 2, open, has no image (the door is inside the wall). Frames 1 and 3, halfway, share one image.
  - **Sliding:** each tick also sets the low bytes of the position (sub-cell x, y) from a table, indexed by direction (record +0x08) and frame & 3. tsdoor (at `$F0`) moves along y: 0x80 → 0x40 → 0x00, or 0x80 → 0xC0 → 0xFF for direction 1. tsdoor1 (at `$F4`) moves along x the same way, with y fixed at 0xF0. The two wings of a tsdoor1 pair have opposite directions and part in the middle.
  - **Blocking:** the edge's blocked bit is set only while the frame is 0. The on bit flips when the animation stops.
  - **Orientation:** tsdoor uses frames 8–15 for its second orientation (the tick sets frame bit 3 when the direction is non-zero).
- **Save and load:** a door's saved frame and on bit rebuild the map edges at load, so an opened door is still open (map flags `$06` closed → `$0A` open). Confirmed in the emulator for a swinging door (P9).
- **Portcullis (tnsdoor):** tick at +0xB0.
  - **Frames:** a request runs it up (0 → 1 → 2 → 3, open) if closed, otherwise down to 0, one frame per tick.
  - **Blocking:** the edge is blocked only at frame 0.
  - **Orientation:** it uses its direction-1 pixel bank for its second orientation.
  - **On bit:** bit 4 of +0x14 flips each time the animation stops (frame & 3 = 0 or 3, `tnsdoor+$15A`), so it is set while the portcullis is up.
  - **Init (+$84):** stores the map-cell pointer in +0x16, flips +0x14 bit 4, then runs the tick's tail (`+$128`): it sets the edge from the frame, and at a rest frame (0 or 3) flips bit 4 again. The two flips cancel, so init leaves the saved on bit as it was. All 52 retail tnsdoor records are saved closed with +0x14 = `$00`, and a closed one reads `$00` at run time (seen in the Shadoworlds emulator run; the Shadoworlds module code is byte-identical apart from the `a6` offsets `$1BEE`/`$1BCA` and `$2336`/`$1E3A`).
- **Swinging door (tdoor):** tick at +0xB8.
  - **Hinge and frames:** it swings on the hinge at its cell's corner (x, y). Frame 0 stands in the cell's west edge, frame 2 in its north edge, and 1 and 3 are halfway.
  - **Stepping:** a request steps one frame per tick until an even frame, so a door closed in one edge opens into the other.
  - **Position:** follows a table at +0xB0: (x.0, y.5) for frames 0, 1 and 3, and (x.5, y.0) for frame 2.
  - **Blocking:** the engine toggles the map's edge bits as it goes. The west edge blocks only at frame 0, the north edge only at frame 2.
  - **Data:** all 21 tdoors start closed, frame 0 in a west edge or frame 2 in a north edge. Frame bit 1 is the swing position, not an orientation.
- **Lever (tlever) and wall brick (tbrick):** ticks at +0xC2.
  - **Frames:** a request steps one frame per tick (keeping frame bit 2, the wall orientation) until an even frame: 0 → 1 → 2, and back 2 → 3 → 0.
  - **State:** on is derived from the frame, on exactly at frame 2, so gates see the change when the lever or brick arrives.
- **Floor switch (tfswitch):** frame 1 while pressed, 0 when released.
  - It rescans only while `+0x28` > 0, a 4-tick countdown started when something wakes it (`+0x07` bit 7). Otherwise it keeps its state, so an item taken off without anything touching the plate leaves it pressed. Items and party members have box 0x40 and count within 0x80 of the plate centre. Confirmed in the emulator (O15, `tools/retail_cases/O15.py`).
- **Which types animate (a scan of every module's code for writes to the frame field +0x0A/+0x0B):**
  - **Placed objects, all handled:** torch (flames, unlit frames 12–14), fountain, altar, teleporter, lever, brick, floor switch, the three sliding/lifting doors and the swinging door.
  - **Monsters:** animate through their scripts.
  - **Not placed in any level (spawned by spells):** freeze, mine, tfireb, tlightin, tmissile, tnonmat, tpcloud, tunlock, twaterb.
  - **No frame writes in their module code:** locks, wall switches and slots. If their image changes, the engine does it elsewhere (not checked).
- **Not drawn: state +0x14 bit 3.** The draw-list builder skips objects with this bit (`$DE76`). It comes from three places:
  - **Module init:** only `destroy` and `texit` set it (a scan of every module for `bset #3`/`ori.b #8` on +0x14). Their images are level-editor markers: an orange triangle, and an orange diamond reading "EXIT". A forced exit is just its floor tile, e.g. the brown "lava" on level 4 at (24.5, 8.5 / 9.5).
  - **Saved in the level data.** For wall-mounted types (module class byte +0x24 bit 3: torches, signs, levers, locks, switches, slots, bricks, fountains, altars) the saved value is meaningless: the per-frame pass at `$FDF8` recomputes it (it skips type `$27`, destroy). For everything else it is real. Exactly 3 visible objects start invisible: the floor switches 10933 (level 1), 10410 (level 3) and 10354 (level 4), i.e. invisible pressure plates. Hidden objects (chests, teleporters, coins, monsters…) are also saved with it.
  - **The show action** (`$2C84`) clears it, except for exits (type 13), so revealed objects are drawn.
- **Never drawn: input types with record +0x07 bit 2.** The draw-list builder also skips an object whose module has +0x27 bit 0 (the input types: `tslot`, `tlever`, `tlock`, `tfswitch`, `tbrick`, `tlswitch`) when its record's +0x07 bit 2 is set (`$DE80`–`$DE92`; Shadoworlds `drawlist_build` `$FBF4`–`$FC06`: `btst #0,$27(a6); beq; btst #2,$7(a5); bne skip`). Nothing in the program or the modules writes the bit, so these are static invisible switches: they work (a use reaches them) but never show, also on a wall whose draw bit the per-frame pass recomputes. In Shadowlands 7 levers (02:11083, 03:10133, 04:10297, 05:10620, 05:10621, 06:12300, 09:11175), the brick 09:11271, 24 light sensors (`tlswitch`, levels 5, 6, 8, 9, 10, the level-5 ambush sensors 10611/10612 among them) and 18 plates (`$84`; 3 of them also carry the saved +0x14 bit 3 above); in Shadoworlds the levers 03:10509 and 12:11317 (a developer shortcut by the start room that shows a teleporter to file 03) and three plates. Confirmed in the emulator for 12:11317 (clearing the bit makes it appear in its corner; setting it hides it again). The bake marks them `undrawn` (format 48).
  - **Transit:** `ttele` sets it on objects in transit (for 0x16 = 22 ticks), not on itself.
  - **Class bytes +0x24/+0x25** are copied byte for byte on DOS, not swapped like the other header words.
- **Teleporter (ttele):**
  - **Animation:** its tick (+0x88) cycles the 4 frames every tick, `frame = (frame + 1) & 3`; a flag at +0x07 bit 0 skips a step.
  - **Light:** init sets +0x15 bits 6 and 1 and light value +0x23 = 0x14, like a lit torch.
  - **Hidden teleporters** are not ticked.
  - **Contact and transit**, confirmed in the emulator (S10, O1): on first contact the object gets `+0x14` bits 7 and 2 (`$84`). On the next tick it is moved to the destination and hidden in transit (`$8C`, `+0x09` counting 22 → 1). It then reappears and a thrown item or fireball flies on with its old velocity.
  - **A frozen item keeps bit 7** across a level switch: it is packed with its level, still frozen (E8). The teleporter's first tick sends it on when the party returns: its init (`ttele+$64`) runs at every level entry and arms it (`+0x07` bit 7). Only an item under a teleporter that is hidden then stays frozen. Confirmed in the emulator (R1_party_2; party.md).
- **Destroyable walls (destroy, kind 39): secret passages.**
  - **Never drawn.** The init routine sets state +0x14 bit 3, and the draw-list builder skips objects with bits 0 or 3 set (`move.b $14(a5),d1; andi.b #9,d1` at `$DE76`). The per-frame visibility pass at `$FDF8`, which manages that bit for other wall objects, skips type `$27`. The module's only image, an orange triangle outline in all 8 frames, is never shown; probably an editor marker.
  - **Position:** init snaps the sub-cell position. Frames 0–3 sit on an x-edge (y low byte 0); frames 4–7 sit at x + 0xE0, against the next y-edge.
  - **Trigger:** the tick reacts to a change request once (latch +0x15 bit 1) and hands the map cell to the engine (`$7E(a6)`), which removes the wall: the north wall of the cell for frames 0–3, the west wall of the next cell for frames 4–7. Every destroy object in the game sits on a real wall there.
  - Confirmed in the emulator on level 4 (O18): destroy 10407 got its request (`+0x14` = `$48`) and in the same tick cell (39, 6)'s flags went from `$88` to `$00`; the party walked out.
  - **DOS bug:** the tick in `TYPES/TDESTROY.OVR` always queues the west edge of its cell. The edge test at +$D4 lost its jump (`test byte [si+4],0xFF` then an unconditional `or bl,1`); the Amiga tick (+$E8) sets the west-edge bit only for frames 4–7. So the 9 frame 0–3 (north-edge) secret walls never open on DOS. Level 9's 11274 opens the west wall of (31, 28) instead. Frames 4–7 work. This is the cause of the level 4 passage bug (logic.md). Read from the code, not played on DOS.

### Other types (from their module code)
| Type | Notes |
|---|---|
| all objects | `+0x1A` **weight**, summed by floor switches (×4 for party members and bones). Table 120, bones 90, humanoid monsters 70, chest 40, shield 20, weapons 8–10, coins and keys 1. Only `objects_setup_level` (`$3752`) and the bones allocation (`$11118`) write it; nothing changes it at run time. Setup leaves it as saved for the input types (module `+0x27` bit 0: tslot, tlever, tlock, tfswitch, tbrick, tlswitch), where 46 retail records hold a value other than the module's `+0x26`. A freed record keeps its `+0x1A`, and `object_alloc` reuses the slot without clearing it. |
| carryable items | `+0x1E`/`+0x1F` current/max (bytes): food 50 for most rations (4–55 in all; nourishment, party.md), bows 10–99 (charges, 1–3 per shot), weapons 23–99 (condition, worn by swings), torches (fuel), scrolls (power; 1 = spent), default 50/50 (combat.md, magic.md) |
| book (15), scroll (16) | a scroll holds a spell (`+0x29`) and its power; a book holds up to 6 scrolls as pages (magic.md). Their module code only picks the inventory icon (see Inventory icons). A successful cast sets the scroll's `+0x1E` to 1. |
| chest (2) | the inventory's six content boxes work only while the shown member's hand holds a chest or book (O14). A lit torch moved into a chest goes out at once (`+0x15` `$48` → `$08`) and doesn't burn there (P3). |
| lock (9) | a key is accepted when its code matches; it is consumed (type −1) and the lock turns on (`+0x14` = `$10`) about 30–36 ticks after the use command (O8). |
| coin slot (21) | coin counters (in place of a weight): gold `+0x1A`, copper `+0x20`, silver `+0x21`. Each matching coin is consumed and lowers its counter; the slot turns on when all three are 0. The level 4 bread shop starts at 3 copper, so two coins do nothing visible and the third shows two rations (O8, O9). |
| fountain (38) | animated; frame 3 = dry. Using an empty flask (type 30, frame 0) on it fills it (frame 1). |
| torch (1) | lit torches animate frames `(f & ~3) | ((f+1) & 3)` every tick: 0–3 on an x-edge, 4–7 on a y-edge, 8–11 carried; 12–14 unlit (wall x, wall y, carried). `+0x1E` is the fuel. `+0x23` is the light value, following fuel: `$24` at ≥ 20, `$20` at 16–19, `$16` at 8–15, `$0E` at 3–7, 0 at 2; at 1 the lit bit `+0x15` bit 6 clears (confirmed in the emulator, T3). DARKNESS clears only the lit bit and keeps `+0x23` (S7); the panel button fades `+0x23` by 16 per tick, then clears the lit bit (party.md, P2). |
| altar (41) | `+0x12` uses left. Bones (12) → resurrect the party member they reference with 1 HP. Book/container → recharge contents. Item → `+0x1E = +0x1F` (also refuels torches). Spent at 0 uses: frame 2 → 3 (dark), and later uses are ignored. Confirmed in the emulator for a sword and for bones (O10, C12). |
| bones (12) | `+0x1E`/`+0x1F` = the member's FORCE at death + 1. `+0x22` (long) points back to the member: its table offset, written by `move.l a0,$22(a1)` at `$110F2` (so the word at `+0x24` reads `$0030` for member 1, C12). `+0x29` holds the member number. |
| tfireb, tpcloud, tlightin, tnonmat, twaterb, freeze, mine, tmissile, tunlock | never placed in level data; runtime projectiles and spell effects. `+0x16`/`+0x18` signed velocity per tick, `+0x1E` damage, `+0x20` a word: the shooter's table offset (not an address). A monster fireball carries attack + 3. Read in the emulator (M12). |
| monsters | see [monsters.md](monsters.md) |

Lever→door and similar wiring goes through the gate table, not object links; see [logic.md](logic.md). Type-specific parameters (destinations, weight ranges, key codes, coin counts, torch fuel) are listed there too.

## Module handler entry points
| Header word | Handler | Called from |
|---|---|---|
| `+0x02` | animation script table (monsters; not code, see monsters.md) | `$11278` |
| `+0x04` | **inventory icon**: positive = icon at `module + value`; negative = code at `module − value` that returns the icon in `a2` (e.g. a scroll's icon by spell and readability); see Inventory icons | `$11C18` |
| `+0x06` | **init**, at level setup | `$3766` |
| `+0x0C` | **tick** | `$FAC0` |

Handlers get the record in `a0` and the engine API/globals block `$32F5E` in `a6`. API entries used so far:
- `$AA` find own gate entry
- `$AE` signal gates (`$2B0E`)
- `$EE` play sound
- `$9E` probably remove/consume object
- `$116` object table base
- `$1BEE` map flags base
- `$156` map row table

`tools/dismod.py` disassembles a module with these entry points labelled.

## Inventory icons
Every carryable type (module class bit 8) has 16×16 inventory icons in its module, separate from its world frames. The inventory screen, the cursor item and the hand box of the main screen's portraits show them; the world never does.

**Lookup** (`object_icon_entry` `$11C14` → `object_icon` `$11C18`; a1 = the record): module word `+0x04`. Positive: the icon is at `module + value`. Negative: `jsr` to `module − value` with a6 = the api block `$32F5E`; the handler leaves the icon's address in `a2` (`$11C2C` copies it to a1). Callers: the inventory slots, worn shield and container boxes (`$F406`, `$F43E`, `$F486`, `$F4EE`), the cursor item (`$E666`, `$EE26`, `$EF90`), and the portrait's hand box on the main screen (`$121BC`).

**Format** (the blit `sub_6578` `$6578` → `$65CC`, called with d7 = 16 rows): 16 px wide, 16 rows, each row 4 plane words (plane 0 first), 128 bytes per icon: the sprites' own pixel layout at width 16. The blitter's first pass ORs the four planes into a mask (`$65D8`–`$6648`: A, B, C at +0, +2, +4, modulo 6, minterm `$FE`, then plane 3), so colour 0 is transparent. The pixel bytes are the same in the Amiga and DOS modules.

**Palette:** the inventory screen fades in `PALETTES.DAT` entry 4 (`$E7A4`: `move.l #$4AEA0, $14CC4`, the palettes loaded at `$4AE20`, + 4 × 32), whatever the level's palette; no level uses entry 4. Shadoworlds the same (`$1056A`: `$47070` = `$46FF0` + 4 × 32). The main screen's hand box (on the panel figure's left hand, [ui.md](ui.md)) draws on the game screen, in the level's palette (confirmed in the emulator, `tools/retail_cases/PANEL.py`). Confirmed in the emulator (`tools/retail_cases/ICONS.py`): the copper palette with the inventory open is entry 4.

**The handlers** (Shadowlands Amiga; `icon k` = the k-th icon from the first `lea` target):
| Type | Rule | Code |
|---|---|---|
| weapons (`taxe` … `tstick`), `tbow`, `tbones` | one icon (positive `+0x04`) | |
| `tsword`, `tcoin`, `tfood`, `tflask`, `shield` | icon `frame` (`+0x0A`) | `tsword+$64` |
| `tkey` | icon `frame & 7` (frames 8–15 repeat 0–7) | `tkey+$C4` |
| `ttorch` | lit (`+0x15` bit 6): icon 0; else `+0x1E` = 1: icon 1; else icon 2 | `ttorch+$F4` |
| `tchest`, `tbook` | icon 1 (open) if the inventory is shown (`$358D4` bit 0, `$2976(a6)`) and the item is the hand item of the member it shows (`$358D0`, `$2972(a6)`); else icon 0 | `tchest+$4C` |
| `tscroll` | icon 0 (blank parchment) if spent (`+0x1E` = 1) or its spell's minimum level (`spell_min_level` `$13E2C`, `api $C2`) is above the holder's magic level (ctrl `+0x3B`, the holder from `+0x16`); else icon `spell_icon_tab[spell]` (`$13E0C`, `api $C6`: 3 3 1 1 2 1 1 4 2 3 2 3 4 2 2) | `tscroll+$4C` |

Confirmed in the emulator (`ICONS.py`, compared by `ICONS_compare.py`): an open chest in hand, shield 3, flask 1, food 2, keys 0, 3 and 7, swords 0–3, a lit and an unlit torch, a spent LIGHT, an unreadable FREEZE (magic level 2) and a FIREBALL scroll all match the bake's icons pixel for pixel, by colour index.

**DOS** (`TYPES/*.OVR`, 8086): the same handlers, rules and icon bytes, except `TSWORD.OVR`: its handler (`+$6C` `lea bx,[0x74]`) points at the module's pixel data, not at its icons, so a sword's frame 0 and 1 show its world frames 0 and 1 in the inventory, and frames 2–3 the Amiga's icons 0–1. Read from the code, not played. Retail swords all have frame 0.

**Shadoworlds** (Amiga and DOS `T.BLK` alike): the same mechanism with small changes. The torch has no spent icon (lit 0, else 1); a chest or book shows open in any member's hand while the inventory is shown (`+$6A`–`+$80`: the four members' hand words at ctrl `+$08`, `+$BE`, `+$174`, `+$22A`); keys pick `frame`, less 9 from frame 9 on; `tbow` computes `frame × 128` but never adds it, so it always shows its first icon; bones, barrels, batteries and stocks go by frame. `tsword` shows icon 1 when its holder's record has `+0x15` bit 4 (and sets ctrl `+0x2B` bit 1), a state not decoded yet; the bake gives it icon 0.

**The bake** restates each handler as an ordered list of cases (`ll_formats::module::icons`, matching the handlers' instruction idioms on both CPUs; docs/importer.md, `types.json` `icon`). The engine evaluates them (`ll_sim::icon`): the holder of an item in a chest or book is the member carrying the container.

## Type modules (sprite frames, sometimes code)

The bulk of each module is sprite pixel data, identical on Amiga and DOS. The header words are big-endian on Amiga and little-endian on DOS. Modules with behaviour also carry native code (68k / x86), which is why some file sizes differ between platforms. Loader: `$45CC`.

```
+0x08  u16 file size           +0x0A  u16 start of pixel data
+0x0E + 2·dir  u16 pixel bank for record direction dir (+0x08 & 7), as the draw routine `$D76E`
              does. Monsters repeat each bank for a direction pair; doors such as tnsdoor use
              dir 1 for their second orientation's images. The bank is added to every
              frame (`$D762`-`$D796`): a frame whose offset lies past the banks is one pose,
              right only at the facing its script sets (tplayer's swing and item poses at 7,
              its death and cast poses at 0; monster deaths at 0 or 7; bursts at 0); at other
              facings it reads other pixels (combat.md, Party animation scripts).
+0x22  u16 width code: 4 → 32 px, otherwise 16 px
+0x24  u16 class flags: bit 15 = solid (movement.md; tplayer $8000, tstairs/texit $C008),
       bit 14 = a fixed target (an action order doesn't follow it, movement.md), bit 11 = wall-mounted,
       bit 8 = carryable item, bit 2 = emits light (set on exactly the glowing types in both
       games: torch, altar, teleporter, fire monster, fireball, lightning; Shadoworlds' wall
       lamp, light strip, recharge point, energy blasts), bit 0 = weapon (the torch counts:
       with a weapon, bow or empty hand the attack picker offers only creatures and altars, O12).
       Bits 1 and 7 select the element modifiers; no Shadowlands module sets them (tfireman
       +0x25 is $04, light only; S8)
+0x27  bit 5 = creature (attack picker, area effects)
+0x30  u16 not a frame count (often 1). The frame table runs from +0x44 up to the first handler
       entry point (+0x02/+0x04/+0x06/+0x0C) or the pixel data (tsdoor: 16 frames)
+0x36  bit 1: a wall object is approached from $C0 in front instead of $60; bit 4: pursuit
       speed-up (monsters.md)
+0x44  frame table, 8 bytes per frame: u16 offset (0xFFFF = no image), s16 x_off, s16 y_off, s16 height
       (a negative height −h marks a 32-pixel-wide frame of h rows in a 16-wide module; only
       Shadoworlds uses it, e.g. its gun-wielding soldier, type 37)
       Modules with facings start instead with 4 × u16 table offsets (relative to +0x44, first = 8).
       Equal offsets mean shared tables (e.g. tanubis 8,8,64,64). Each table runs to the next
       one, the last to the end of the frame table, so the tables can differ in length: the
       death poses lie only in the table of the pair the death script turns to (monsters.md,
       Facings). The draw (`$D776`–`$D796`) doesn't bound the index.
```
**Collision box:** 0x40 for carryable items and party members, 0x80 for the big monsters (monster1, monster4, the Lyncher), 0x80 × 0x60 for a table (read at run time in the emulator, M2, M3, O15).

Pixel rows are plane-major: 4 planes, each `width/16` big-endian words. Colour 0 is transparent. Draw anchor, as used by the renderer: top-left = (sx + x_off, sy − height + y_off), where (sx, sy) is the object's projected position.

902 frames on Amiga with the full frame tables (each monster direction table to its own end) (e.g. 8-direction projectiles, 8-orientation wall switch), each image set read at its own bank; a frame whose bank + offset runs past the module's end has none.

### The party's sprite: each member in its colours
The members share one sprite (`tplayer`), but each is drawn in its own colour, the one its panel shows (ui.md): colour 15 of the frame becomes 11 + member (member 0 orange, 1 green, 2 blue, 3 pale in the level palettes).
- **How:** `draw_object` (`$D7F4`–`$D8AE`) picks the blitter by the module's `+0x22` (3: 8 bytes a row, 16 pixels) and the record: for a 16-pixel module, a record of type 0 (a member) gets its member's set of the table `$D8B0` (5 sets of 3 routine pairs: centre, clipped left, clipped right; set 0 for any other record, sets 1–4 for the members at `$44E20` + `$30`·m). Each member's routines AND the four planes of the frame word (the pixels that are colour 15) and flip planes of those pixels before the mask-and-OR: member 0 plane 2 (`$7F06`, 15 → 11), 1 planes 0 and 1 (`$823E`, → 12), 2 plane 1 (`$857E`, → 13), 3 plane 0 (`$88B4`, → 14), the same flips as the panel routines (ui.md, What the panel shows). Set 0's pair (`$65A2` with the blitter, `$6480` with the CPU) draws the frame as it is; the members' are CPU routines (e.g. member 0's `$7E10`, `$7EB6`).
- **Only colour 15 changes:** a frame of `tplayer` has a handful of colour-15 pixels (14 of 365 opaque pixels in the standing frame facing south), the trim of the cloak.
- Confirmed in the emulator (FORM; `tools/retail_cases/FORM.py`, `FORM_compare.py`): the quick-start members in a row on the lab level, standing, frame 0, at facings 4, 2, 6 and 0. Each member's baked frame (`sprites/tplayer/F_00.mM.pP.png`, palette 1) matched the screen buffer at **100 %** of its opaque pixels (5856 of 5856 over the 16 figures; the 14 colour-15 pixels of each in its member's colour), where the plain frame matched 96 % (its colour-15 pixels wrong for every member).

- **Shadoworlds does the same** [static]: its `draw_object` member branch (`$F476`) picks the routine set `$F4D4` + 24·(record `+$26` + 1) (set 0 plain), and the member blitters flip the colour-15 pixels exactly as Shadowlands' (`$8EE2` plane 2, `$9218` planes 0 and 1, `$955A` plane 1, `$9890` plane 0): 15 becomes 11–14, the members' red, green, blue and pale violet-grey (shadoworlds-ui.md, Member colours). That `+$26` holds the member number is inferred (the Default Squad's members 0–3). Baked as Shadowlands' (`sprites/tplayer/F_NN.mM.pP.png`) since 2026-12-19; before, every member was drawn in the plain frame (colour 15 red).

### Port differences found in modules (DOS vs Amiga SKR)
- `tnsdoor`: every frame has y_off 5 on DOS, 6 on Amiga, so DOS draws it one pixel higher.
- `tnonmat`, `tunlock`: the DOS bank table is laid out differently, and the 4th facing's frames fall outside the file. Those frames are missing on DOS. It looks like a porting slip.
- `monster1` facing 2 frame 8: slightly redrawn pose on DOS.
- `tvalk` animation script: a random-branch (`8A 80 xx`) jump distance is 3 on DOS vs 4 on Amiga. Not a data bug: the DOS interpreter's 8A handler adds one more byte, so both land on the same op (monsters.md, Port differences in the scripts).

## `FACES.CRU` (DOS only) is not a sprite bank
It is a copy of an Amiga engine data block (`$33954`–`$39154`; the bytes match the Amiga main program). It contains UI ornaments, the portrait buffer area and engine tables. Extracting its individual pieces means following the UI code that uses them. TBD.

## Data quirks (checked against retail)
- **Level 1's out-of-map signs:** level 1 (64×34) has the only two out-of-map objects in the game, the "<--" signs 11714 and 11716 at (62.875, 34.5) and (62.875, 51.5). They are stored that way in the raw records, and a longplay of retail doesn't show them: an unnoticed data bug. Wrapped by 32 rows they hang on the east boundary wall at 2.5 and 19.5, pointing towards the stairs; the simulation does that (`World::build_level`). How the coordinates overflowed is unknown; wrapping by the map height (34) would give 0.5 and 17.5.
- **Level 1's stacked signs:** 10014 "BEYOND THIS POINT LIES GREAT EVIL TURN BACK" and 12068 "THE SHADOWLANDS" are identical records but for the id (`tsign` frame 4, on the west wall of the grave at (25.875, 17.5), both drawn, neither hidden nor referenced by a gate). The examine picker always takes 12068, so 10014 can never be read ([interaction.md](interaction.md), Stacked signs).
- **Off-centre pillars on level 13:** the pillars on the brick tiles around (15, 30) sit in the right quarter of their cell, not centred. Retail does the same.
