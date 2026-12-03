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
- Cell (x, y) → screen (`(x−y)·16`, `(x+y)·8`): 2:1 isometric, floor diamonds 32×16.
- Draw in order of increasing x+y. Floor first, then the west wall (mirrored face at `sx, sy−32`), then the north wall (face at `sx+16, sy−32`).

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
  - Table 1 darkens uniformly. Table 3 leaves mostly black with only the brightest features. These are probably the light levels behind the "faux shadows"; which copy is drawn when is TBD (renderer code).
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
