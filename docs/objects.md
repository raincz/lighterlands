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

### Other types (from their module code)
| Type | Notes |
|---|---|
| all objects | `+0x1A` **weight**, summed by floor switches (×4 for party members and bones). Table 120, bones 90, humanoid monsters 70, chest 40, shield 20, weapons 8–10, coins and keys 1. |
| carryable items | `+0x1E`/`+0x1F` current/max: food 4–22 (nourishment), bows 10–99 (likely arrows), weapons 23–99 (condition?), default 50/50 |
| book (15), scroll (16) | use handler returns description text stored in the module (variant depends on the reader); books are containers like chests |
| fountain (38) | animated; frame 3 = dry. Using an empty flask (type 30, frame 0) on it fills it (frame 1). |
| altar (41) | `+0x12` uses left. Bones (12) → resurrect the party member they reference (`+0x22`) with 1 HP. Book/container → recharge contents. Item → `+0x1E = +0x1F` (also refuels torches). Spent at 0 uses. |
| tfireb, tpcloud, tlightin, tnonmat, twaterb, freeze, mine, tmissile, tunlock | never placed in level data; runtime projectiles and spell effects (`+0x1E` damage, `+0x20` shooter) |
| monsters | see [monsters.md](monsters.md) |

Lever→door and similar wiring goes through the gate table, not object links; see [logic.md](logic.md). Type-specific parameters (destinations, weight ranges, key codes, coin counts, torch fuel) are listed there too.

## Module handler entry points
| Header word | Handler | Called from |
|---|---|---|
| `+0x02` | monster AI | — |
| `+0x04` | if negative, **use** handler at `module − value` (positive: unknown, weapons) | `$11C18` |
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
+0x10/+0x14/+0x18/+0x1C  u16 pixel bank per facing (offsets ≥ bank stride are shared, unbanked)
+0x22  u16 width code: 4 → 32 px, otherwise 16 px
+0x24  u16 class flags (bit 15 = monster)
+0x30  u16 frame count (modules without facings)
+0x44  frame table, 8 bytes per frame: u16 offset (0xFFFF = no image), s16 x_off, s16 y_off, u16 height
       Modules with facings start instead with 4 × u16 table offsets (relative to +0x44, first = 8).
       Equal offsets mean shared tables (e.g. tanubis 8,8,64,64).
```
Pixel rows are plane-major: 4 planes, each `width/16` big-endian words. Colour 0 is transparent. Draw anchor, as used by the renderer: top-left = (sx + x_off, sy − height + y_off), where (sx, sy) is the object's projected position.

561 frames on Amiga (671 on DOS including `tplayer`).

### Port differences found in modules (DOS vs Amiga SKR)
- `tnsdoor`: every frame has y_off 5 on DOS, 6 on Amiga, so DOS draws it one pixel higher.
- `tnonmat`, `tunlock`: the DOS bank table is laid out differently, and the 4th facing's frames fall outside the file. Those frames are missing on DOS. It looks like a porting slip.
- `monster1` facing 2 frame 8: slightly redrawn pose on DOS.

## `FACES.CRU` (DOS only) is not a sprite bank
It is a copy of an Amiga engine data block (`$33954`–`$39154`; the bytes match the Amiga main program). It contains UI ornaments, the portrait buffer area and engine tables. Extracting its individual pieces means following the UI code that uses them. TBD.
