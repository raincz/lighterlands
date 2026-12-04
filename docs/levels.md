# Levels: level table, maps, tiles, objects

Everything here is verified by rendering: `tools/rendermap.py` draws a level in its original isometric projection. Addresses refer to the Amiga SKR main program (`amiga-prog-4c42ea3d`, loaded at `$1000`).

## Level table: `llist.obj` (560 bytes = 14 × 40, byte-identical DOS/Amiga)

```
+0   u16  width   (always 64)
+2   u16  height  (34, 51, 64 … ; map 12 is 18)
+4   u8   floor_ids[16]   local floor slot → index into floorsc.huf
+20  u8   wall_ids[16]    local wall slot  → index into wallsc.huf
+36  u16  palette index into palettes.dat (copied to $3381C; 0 dungeon, 1 outdoor, 2 Egyptian, 3 level 12)
+38  u16  copy of the palette index? (always equal here; read at $3F38 by object code)
```
The game copies the current record to `$337F8`.. (`$337FA` height, `$337FC` floors, `$3380C` walls).

## Map grid: `mmapNNN.pak` / `MMAPNNN.CRU`

Decompressed size = `2 × width × height`: two planes, row-major, 64 cells per row.

**Plane A** (byte per cell):

| bits | meaning |
|---|---|
| 0–3 | floor slot (→ `floor_ids`) |
| 4 (0x10) | wall on the **west** edge (cell top vertex → left vertex) |
| 5 (0x20) | wall on the **north** edge (cell top vertex → right vertex) |
| 6–7 | unused in file |

On load (`$3D58`), the game splits plane A into a flags array (`$34B4C`, bits 4–5 moved to 6–7, then copied to bits 2–3) and a slot array (`$34B50`).

**Plane B** (byte per cell, kept as `$34B54`): wall texture per edge.
- high nibble: wall slot of the north edge
- low nibble: wall slot of the west edge

Each wall exists exactly once, on the edge it belongs to. A wall between two cells is a single face, so a 3D renderer can build thin, two-sided slabs with no guesswork. The outer boundary is closed by walls on row `height-1` and column 63.

### Projection (original)
- Cell (x, y) → screen (`(x+y)·16`, `(y−x)·8`): 2:1 isometric, floor diamonds 32×16. Map x runs **up-right** and map y **down-right**, so corner (x, y) is the diamond's left vertex.
  - Established from the pre-sheared wall-object sprites, which slant `/` on edges along x and `\` on edges along y.
  - It matches the known layout of level 13 (the final room is at the upper right).
  - An earlier version of these notes had x down-right. That rotated every map 90° clockwise, and walls alone can't reveal it.
- Edges along x (wall flag 0x20) are drawn `/` with the mirrored face. Edges along y (flag 0x10) are drawn `\` with the stored face.

## Tile graphics: `floorsc.huf`, `wallsc.huf` (byte-identical DOS/Amiga)

Huffman archive (decoder at `$2F82`, reference `tools/unhuf.py`):
```
+0                u16 count (64)
+2                count × { u32 pos ; u32 size }   pos = byte_offset<<4 | bit (stream is MSB-first)
+2+8n             u16 root_rel ; u16 tree_bytes
+2+8n+4           tree: nodes are 2 words [child if bit=1, child if bit=0];
                  value ≥ 0 → node at tree_base+value; value < 0 → leaf, output = low byte
```
Output is **chunky 4 bpp**: two pixels per byte, high nibble first, colour 0 = transparent.
- Floors: 256 bytes → 32×16 diamond. The diamond holds 256 pixels, as many as a 16×16 square.
- Walls: 320 bytes → 16×40. This is a single face sheared 1 px down per 2 px right, which unshears losslessly to **16×32**. Entries 62–63 are 432 bytes (16×54, taller pieces). Only the `\` (north) orientation is stored; the `/` (west) face is the horizontal mirror.
- Only 16 floors and 16 walls are resident per level. Each resident tile is kept **only** in 3 recoloured copies, made with the 16-entry index-remap tables at `$3AF0`, `$3B00`, `$3B10` (routine `$3D3A`). The same tables are in DOS `MAIN.EXE`. The untouched source colours never reach the screen.
  - **The tile art is stored in an index space that only looks right after remapping.** The source colours (`l0`) look wrong: level 1's grass comes out brown and its paths blue.
  - **Table 3 = full light** (natural colours: green grass, brown path), **table 2 = dim**, **table 1 = dark**. Darker steps also shift hue.
  - These are the light levels of the original's "faux shadows". Verified visually in the client (`--variant`).
  - Earlier notes that called table 3 "mostly black" were based on a Python helper that read palettes at the wrong offset.
  - Walls are stored as face + mirrored face (the west orientation) per copy, slot size 0x780.
  - The baker emits all three (`.l1`–`.l3`) plus the source colours (`.l0`).

## Objects: `sprites.pak` (DOS/Amiga SKR identical, Amiga VF differs)

Despite the name, this file holds the **per-level object lists**. "Sprite" is the engine's word for a game object ("No more sprite room!").
```
+0     18 × { u16 offset ; u16 length }  (offsets relative to +0x48; 13 valid; later slots are
                                          runtime scratch saved with the file)
+0x48  chunks: u16 object_count, then a ByteKiller stream without the leading length header
       (in-memory decruncher at $43DC) → object_count × 48-byte records
```
Chunks 0–12 hold 115, 130, 186, 180, 181, 155, 103, 236, 182, 186, 76, 15 and 89 objects, for levels 1–13. Level 14 is the empty map. The record layout is in [objects.md](objects.md).

## Messages: `text.dat` (identical on all platforms)
Records: `u16 id` (10000+, not contiguous), text with `0x01` as the line separator, NUL, padded to even length. The list ends at id 0xFFFF; the rest of the 3072-byte buffer is slack. There are 94 messages: signs, scroll texts, shop boards ("STEAK - 4 COPPER"). Objects presumably reference them by id.

## Party portraits: `faces.dat` (Amiga) == `PFACES.CRU` (DOS)
Four 48×60 images, ST word-interleaved 4 planes, stacked vertically (1440 bytes each). They don't use palettes.dat palette 0; the right palette is TBD.

## The map's real extent
In both games the level proper is columns 1 to w−2 and rows 0 to h−2. Walls are stored as north and west edges per cell, so the east and south outer walls lie on the last column's and row's inner edges; the first column never holds a wall. No level has a wall or an object outside that area, save Shadowlands level 1's two signs (placed beyond the map). The cells around it hold filler floor (a ring of the level's floor in Shadowlands, station floor around Shadoworlds' starfield), which the original never shows:

- **The engine knows the extent** (Amiga SKR addresses). In memory the map is three byte planes, each 64 cells wide whatever the level's width, times its height (`$34B4C` walls and light, `$34B50` floor slot, `$34B54`). Before drawing, `$9D90` classes the 315 cells in view into a table at `$279FA`: 0 beyond the map, 1 the edge (column 0, the last column, the last row), `$FF` inside.
- **Drawing** (`$9FB4`): an inside cell draws its floor slot's resident tile; edge and beyond cells all draw one tile, the *beyond tile*. So the extent is the engine's, not the data's.
- **Movement** doesn't test the extent: the level's outer walls close it (movement.md). `$CD5A` belongs to the mouse pick: a click on a cell that isn't inside the map is not a valid walk or throw target.
- **Shadowlands' beyond tile** is one tile in the program, stored in Atari ST format (each 16-pixel half of a row is four plane words; 16 rows, 256 bytes) and converted to the Amiga's row-interleaved planes at startup (`$184E4`): Amiga SKR `$26B12` (VF `$26850`), DOS `MAIN.EXE` 0x10240. A two-colour speckle of colours 7 (black) and 15, the "dirt" around every level, recoloured by each level's palette. Drawn without the light remap.
- **Shadoworlds' beyond tile is chosen per level** (Amiga `$44AA`, `$4562`): the high byte of the level record's second `extra` word (+0x26) is a floor tile id. The loader fetches it from `floorsc.huf` as a 17th resident floor tile, lit like the others, and the floor loop draws it through a pointer (`$3FF6`). Stations 1–6 and 12: 22, the map's star tile; 7: 24, 8: 20, 9: 21 (their own floors); 10: 6 and 11: 8, each the other level's floor; 13, 14: 0. (In Shadowlands that word repeats the palette.)
  - Shadoworlds' program still holds a starfield beyond tile of the Shadowlands kind (Amiga `$28F68`: black with six single stars, colours 6, 13, 14) and converts it at startup, but nothing draws it: a leftover. `SW.EXE` doesn't hold it in this format.
