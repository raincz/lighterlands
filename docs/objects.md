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
| +0x00 | s16 type. A negative value stores `!type`: present but inactive/hidden. | confirmed (loader `$3E92`) |
| +0x02 | u16 x, in 1/256 cell | confirmed (rendering) |
| +0x04 | u16 y, in 1/256 cell | confirmed |
| +0x08 | bit 1: rotated 90° (module footprint `+0x1E`/`+0x20` swapped) | confirmed |
| +0x0A | u16 frame index into the type's sprite frames | confirmed (tree states) |
| +0x0C | runtime: pointer to the type module (filled at load) | confirmed |
| +0x0E | stale runtime pointer saved with the file | likely |
| +0x10 | u16 flags (0x0100 common); copied to +0x11 each tick | open |
| +0x14 | state: bit 6 change requested, bit 1 animating, bit 4 **on**, bit 0 busy/carried? | confirmed for switches/doors |
| +0x15 | signals: bit 1 state changed, bit 0 reset pending; torches: bit 6 lit, bit 3 wall-mounted | confirmed |
| +0x16 | wall-mounted types: runtime map-cell pointer; transport types: destination x (see logic.md) | confirmed |
| +0x1B | non-zero: object is on another level (relative), skipped by everything | confirmed |
| +0x1C | runtime: offset of the object being used on this one (key → lock, coin → slot) | confirmed |
| +0x22, +0x24, +0x1E, +0x12 | **input types: output gates** (byte offsets into the level's gate list, −1 none) | confirmed, see [logic.md](logic.md) |
| +0x12, 18, 1C, 20, 22, 24 | **chests (2) and books (15)**: contained objects, as byte offsets (index × 48) into the level's list, −1 = empty. Rebased by `$1402` when a level is spliced into the global table at `$44E20`. | confirmed |
| +0x26 | u16 global object id (10000+). It is also the key of the object's message in `text.dat`: sign id 10014 → "BEYOND THIS POINT LIES GREAT EVIL". | confirmed |
| everything else | type-specific parameters, read by the type's code | open |

### Door frames
Frames come in sets of 8: 0–3 the door, 4–7 the same door as an orange outline. The outline is shown when the door is in front of the party (the cutaway). Several levels were saved with outline frames set, so bit 2 is a view concern, not state.
- **Sliding doors (tsdoor, tsdoor1):** the module tick routines are at +0x100 (tsdoor) and +0x104 (tsdoor1).
  - **Frames:** a use request starts the animation. Each tick the frame steps (frame + 1) & 3, and the animation stops on an even frame. So opening runs 0 → 1 → 2 and closing 2 → 3 → 0.
  - **Images:** frame 2, open, has no image (the door is inside the wall). Frames 1 and 3, halfway, share one image.
  - **Sliding:** each tick also sets the low bytes of the position (sub-cell x, y) from a table, indexed by direction (record +0x08) and frame & 3. tsdoor (at `$F0`) moves along y: 0x80 → 0x40 → 0x00, or 0x80 → 0xC0 → 0xFF for direction 1. tsdoor1 (at `$F4`) moves along x the same way, with y fixed at 0xF0. The two wings of a tsdoor1 pair have opposite directions and part in the middle.
  - **Blocking:** the edge's blocked bit is set only while the frame is 0. The on bit flips when the animation stops.
  - **Orientation:** tsdoor uses frames 8–15 for its second orientation (the tick sets frame bit 3 when the direction is non-zero).
- **Portcullis (tnsdoor):** tick at +0xB0.
  - **Frames:** a request runs it up (0 → 1 → 2 → 3, open) if closed, otherwise down to 0, one frame per tick.
  - **Blocking:** the edge is blocked only at frame 0.
  - **Orientation:** it uses its direction-1 pixel bank for its second orientation.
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
- **Which types animate (a scan of every module's code for writes to the frame field +0x0A/+0x0B):**
  - **Placed objects, all handled:** torch (flames, unlit frames 12–14), fountain, altar, teleporter, lever, brick, floor switch, the three sliding/lifting doors and the swinging door.
  - **Monsters:** animate through their scripts.
  - **Not placed in any level (spawned by spells):** freeze, mine, tfireb, tlightin, tmissile, tnonmat, tpcloud, tunlock, twaterb.
  - **No frame writes in their module code:** locks, wall switches and slots. If their image changes, the engine does it elsewhere (not checked).
- **Not drawn: state +0x14 bit 3.** The draw-list builder skips objects with this bit (`$DE76`). It comes from three places:
  - **Module init:** only `destroy` and `texit` set it (a scan of every module for `bset #3`/`ori.b #8` on +0x14). Their images are level-editor markers: an orange triangle, and an orange diamond reading "EXIT". A forced exit is just its floor tile, e.g. the brown "lava" on level 4 at (24.5, 8.5 / 9.5).
  - **Saved in the level data.** For wall-mounted types (module class byte +0x24 bit 3: torches, signs, levers, locks, switches, slots, bricks, fountains, altars) the saved value is meaningless: the per-frame pass at `$FDF8` recomputes it (it skips type `$27`, destroy). For everything else it is real. Exactly 3 visible objects start invisible: the floor switches 10933 (level 1), 10410 (level 3) and 10354 (level 4), i.e. invisible pressure plates. Hidden objects (chests, teleporters, coins, monsters…) are also saved with it.
  - **The show action** (`$2C84`) clears it, except for exits (type 13), so revealed objects are drawn.
  - **Transit:** `ttele` sets it on objects in transit (for 0x16 ticks), not on itself.
  - **Class bytes +0x24/+0x25** are copied byte for byte on DOS, not swapped like the other header words.
- **Teleporter (ttele):**
  - **Animation:** its tick (+0x88) cycles the 4 frames every tick, `frame = (frame + 1) & 3`; a flag at +0x07 bit 0 skips a step.
  - **Light:** init sets +0x15 bits 6 and 1 and light value +0x23 = 0x14, like a lit torch.
  - **Hidden teleporters** are not ticked.
- **Destroyable walls (destroy, kind 39): secret passages.**
  - **Never drawn.** The init routine sets state +0x14 bit 3, and the draw-list builder skips objects with bits 0 or 3 set (`move.b $14(a5),d1; andi.b #9,d1` at `$DE76`). The per-frame visibility pass at `$FDF8`, which manages that bit for other wall objects, skips type `$27`. The module's only image, an orange triangle outline in all 8 frames, is never shown; probably an editor marker.
  - **Position:** init snaps the sub-cell position. Frames 0–3 sit on an x-edge (y low byte 0); frames 4–7 sit at x + 0xE0, against the next y-edge.
  - **Trigger:** the tick reacts to a change request once (latch +0x15 bit 1) and hands the map cell to the engine (`$7E(a6)`), which removes the wall: the north wall of the cell for frames 0–3, the west wall of the next cell for frames 4–7. Every destroy object in the game sits on a real wall there.

### Other types (from their module code)
| Type | Notes |
|---|---|
| all objects | `+0x1A` **weight**, summed by floor switches (×4 for party members and bones). Table 120, bones 90, humanoid monsters 70, chest 40, shield 20, weapons 8–10, coins and keys 1. |
| carryable items | `+0x1E`/`+0x1F` current/max: food 50 for most rations (4–55 in all; nourishment, party.md), bows 10–99 (charges, 1–3 per shot), weapons 23–99 (condition, worn by swings), torches (fuel), scrolls (power; 1 = spent), default 50/50 (combat.md, magic.md) |
| book (15), scroll (16) | a scroll holds a spell (`+0x29`) and its power; a book holds up to 6 scrolls as pages (magic.md). Their module code only picks the inventory icon. |
| fountain (38) | animated; frame 3 = dry. Using an empty flask (type 30, frame 0) on it fills it (frame 1). |
| torch (1) | lit torches animate frames `(f & ~3) | ((f+1) & 3)` every tick: 0–3 on an x-edge, 4–7 on a y-edge, 8–11 carried; 12–14 unlit (wall x, wall y, carried) |
| altar (41) | `+0x12` uses left. Bones (12) → resurrect the party member they reference (`+0x22`) with 1 HP. Book/container → recharge contents. Item → `+0x1E = +0x1F` (also refuels torches). Spent at 0 uses. |
| tfireb, tpcloud, tlightin, tnonmat, twaterb, freeze, mine, tmissile, tunlock | never placed in level data; runtime projectiles and spell effects (`+0x1E` damage, `+0x20` shooter) |
| monsters | see [monsters.md](monsters.md) |

Lever→door and similar wiring goes through the gate table, not object links; see [logic.md](logic.md). Type-specific parameters (destinations, weight ranges, key codes, coin counts, torch fuel) are listed there too.

## Module handler entry points
| Header word | Handler | Called from |
|---|---|---|
| `+0x02` | animation script table (monsters; not code, see monsters.md) | `$11278` |
| `+0x04` | **inventory icon**: positive = icon at `module + value`; negative = code at `module − value` that returns the icon (e.g. a scroll's icon by spell and readability) | `$11C18` |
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

## Type modules (sprite frames, sometimes code)

The bulk of each module is sprite pixel data, identical on Amiga and DOS. The header words are big-endian on Amiga and little-endian on DOS. Modules with behaviour also carry native code (68k / x86), which is why some file sizes differ between platforms. Loader: `$45CC`.

```
+0x08  u16 file size           +0x0A  u16 start of pixel data
+0x0E + 2·dir  u16 pixel bank for record direction dir (+0x08 & 7), as the draw routine `$D76E`
              does. Monsters repeat each bank for a direction pair; doors such as tnsdoor use
              dir 1 for their second orientation's images. Offsets beyond the smallest
              non-zero bank are shared by all directions (monster death/attack frames).
+0x22  u16 width code: 4 → 32 px, otherwise 16 px
+0x24  u16 class flags: bit 15 = monster (with bit 14: furniture instead), bit 11 = wall-mounted,
       bit 8 = carryable item, bit 2 = emits light (set on exactly the glowing types in both
       games: torch, altar, teleporter, fire monster, fireball, lightning; Shadoworlds' wall
       lamp, light strip, recharge point, energy blasts)
+0x30  u16 not a frame count (often 1). The frame table runs from +0x44 up to the first handler
       entry point (+0x02/+0x04/+0x06/+0x0C) or the pixel data (tsdoor: 16 frames)
+0x44  frame table, 8 bytes per frame: u16 offset (0xFFFF = no image), s16 x_off, s16 y_off, s16 height
       (a negative height −h marks a 32-pixel-wide frame of h rows in a 16-wide module; only
       Shadoworlds uses it, e.g. its gun-wielding soldier, type 37)
       Modules with facings start instead with 4 × u16 table offsets (relative to +0x44, first = 8).
       Equal offsets mean shared tables (e.g. tanubis 8,8,64,64).
```
Pixel rows are plane-major: 4 planes, each `width/16` big-endian words. Colour 0 is transparent. Draw anchor, as used by the renderer: top-left = (sx + x_off, sy − height + y_off), where (sx, sy) is the object's projected position.

1023 frames on Amiga with the full frame tables (e.g. 8-direction projectiles, 8-orientation wall switch).

### Port differences found in modules (DOS vs Amiga SKR)
- `tnsdoor`: every frame has y_off 5 on DOS, 6 on Amiga, so DOS draws it one pixel higher.
- `tnonmat`, `tunlock`: the DOS bank table is laid out differently, and the 4th facing's frames fall outside the file. Those frames are missing on DOS. It looks like a porting slip.
- `monster1` facing 2 frame 8: slightly redrawn pose on DOS.
- `tvalk` animation script: a random-branch (`8A 80 xx`) jump distance is 3 on DOS vs 4 on Amiga. With 3 the jump lands mid-instruction on a data byte, so it looks like a DOS bug (to confirm against the DOS interpreter).

## `FACES.CRU` (DOS only) is not a sprite bank
It is a copy of an Amiga engine data block (`$33954`–`$39154`; the bytes match the Amiga main program). It contains UI ornaments, the portrait buffer area and engine tables. Extracting its individual pieces means following the UI code that uses them. TBD.

## Data quirks (checked against retail)
- **Level 1's out-of-map signs:** level 1 (64×34) has the only two out-of-map objects in the game, the "<--" signs 11714 and 11716 at (62.875, 34.5) and (62.875, 51.5). They are stored that way in the raw records, and a longplay of retail doesn't show them: an unnoticed data bug. Wrapped by 32 rows they hang on the east boundary wall at 2.5 and 19.5, pointing towards the stairs; the simulation does that (`World::build_level`). How the coordinates overflowed is unknown; wrapping by the map height (34) would give 0.5 and 17.5.
- **Off-centre pillars on level 13:** the pillars on the brick tiles around (15, 30) sit in the right quarter of their cell, not centred. Retail does the same.
