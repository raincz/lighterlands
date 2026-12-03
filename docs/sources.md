# Source media inventory and disk formats

Status: early analysis. Everything here comes from inspecting the images in `reference/`.
Exploration scripts live in `tools/` and use Python 3; `tools/dis68k.py` needs `capstone`, installed in `.venv/`.

## Summary

| Set | Files | Verdict |
|---|---|---|
| Amiga SKR (disk 1 + 2) | complete 2-disk set | **Keep.** Build "A". Its disk 2 `sprites.pak` is byte-identical to DOS. |
| Amiga VF disk 1 + VF/AGA disk 1 + VF/AGA disk 2 | complete set | **Keep one disk 1.** Build "B", a different main program. The AGA disk 1 is VF plus about 229 bytes of AGA-compatibility patches. |
| Amiga VF `[m ATX]` | 1 disk | **Drop.** Single-disk repack of the VF release with a compressed main program. Embeds the VF disk 2 header (same checksum). |
| Atari ST × 3 | disk 1 only, all marked `[b]` (bad dump) | **Keep one for code reference.** All three have the same main program. No ST data disk exists in our set. |
| DOS | loose files | **Keep.** Only set with plain files. |

TOSEC tags: `[cr X]` cracked by group X, `[f]` fixed, `[m]` modified, `[b]` bad dump.

## Amiga

### Disk 1 (boot + program), standard AmigaDOS MFM sectors but no filesystem

The root block at 880 is empty. The disk is read by a custom loader using raw block numbers.

- Block 0–1: bootblock. It contains the string `DOS1` at +0x0E. The original Domark boot code reads blocks 22–43 to `$6C000` and jumps there.
  - SKR additionally loads its crack intro (a hunk executable) from blocks 11–21 via trackdisk.device first.
- Blocks 22–43: second-stage loader at `$6C000`. Its read routine at `$6C8A6` takes `d0`=destination, `d1`=length in bytes, `d2`=start block, `d3`=`'DOS'<<8` (disk id).
- Loads issued by the loader:

| What | Blocks | Bytes | Destination |
|---|---|---|---|
| (SKR only) unknown, `jsr`'d then returns | 1000–1462 | 236700 | `$1000` |
| Title picture: 128-byte header (palette at +4) + 4 bitplanes × 8000 | 44–106 | 32128 | `$1000` → planes copied to `$78000/$79F40/$7BE80/$7DDC0` |
| Main program, raw (not hunk format), entry at `$1000` | 107–849 | 380000 | `$1000` |

- The main program was assembled with **Snasm68k 1.02** (the banner string is present). Plaintext filename tables are at roughly main+0x8E00.

### SKR vs VF main program

The two programs are not the same binary. SKR is 706 bytes longer and the code is relocated.
- Only VF has `Do You Wish To :` / `[Reboot][Load Saved Game]`.
- Only SKR has `main_action`, `Click to load saved game`.
→ These are two genuine game revisions. We don't yet know which is earlier.

### Disk 2 (data): the game's own "DOS2" file table

```
+0x00  'DOS2'
+0x04  u32  checksum (differs per dump)
+0x08  u16  0x034B ?   u16 0x5500 ?
+0x0C  u16  end of directory (0x06B4)
+0x0E  'MK'
+0x10  entries[], 20 bytes each, until end:
         char name[12]   space padded
         u8   flags      0x02 on mmapNNN.pak (fixed 6-block slots: writable/saved maps?)
         u24  start block (512-byte blocks)
         u32  size in bytes
```
85 entries. Unused space is filled with `0xE5`, the MS-DOS/Atari format filler, so the disk was probably mastered on a PC or ST.

SKR disk 2 vs VF disk 2:
- These files differ: `mmap007.pak`, `sprites.pak` (SKR == DOS, VF differs in about 38 KB), `express.pak` (5 bytes), `tfireman.obj` (56 bytes).
- `text.dat` and `names.dat` also differ, but only in trailing slack. That slack is uninitialised memory written along with the file and isn't meaningful.

### File correspondence with DOS
`*.obj` (Amiga) ↔ `TYPES/*.OVR` (DOS). These are per-object-type behaviour modules.
- Sizes are close but the contents differ, so they are probably native code with embedded data.
- Some are byte-for-byte the same size, e.g. `tstairs` 4068, `tcolumn` 2940, `ttree` 2764, the weapons 332. Those are worth checking for shared data.

`mmapNNN.pak` (Amiga, 14 maps) ↔ `GRA/MMAPNNN.CRU` (DOS, smaller; a different compressor?).

These are byte-identical between Amiga SKR and DOS: `llist.obj`, `sprites.pak`, `wallsc.huf`, `floorsc.huf`, `palettes.dat`, `end.dat`.

## Atari ST
All three images are disk 1. Each contains the same main program at the same offsets, with the same strings, `DOS2` references and Snasm banner. Only the boot/crack sectors differ.
- The Elite image has a FAT12 BPB, but its root directory is empty, so it is not a file disk either.
- No ST data disk is present. Given the `0xE5` filler on the Amiga disk 2, the data disk may well have been shared.

## Cross-platform data identity (verified by decoding)
- **All 14 maps decode identically on DOS (Pack-Ice) and Amiga SKR (ByteKiller).** So DOS's notorious brokenness is *not* in the map files. It must be in the engine (MAIN.EXE) and/or the per-type `TYPES/*.OVR` modules, or in data embedded in them.
- **The VF data disk most likely contains a played/saved game state, not a content revision.** Compared to SKR (and DOS, which matches SKR):
  - Doors toggled open/closed on most levels.
  - Collectibles missing: 2 coins on L2, 6 food items on L9, shields on L7 and L11.
  - A shield on L3 moved slightly, as if dropped.
  - Map 7 loses a short wall run at column 43, like a destroyed breakable wall.
  - The engine does write level state back (map slots are flagged writable; `sprites.pak` carries runtime scratch).
  - A few relocations don't look like play: chest, teleporter and floor switch on L1; lock, sign and torch on L7. They could be genuine edits.
  - Conclusion: SKR/DOS data is the pristine reference. The VF *program* is still a genuine later revision (it adds the death menu).
- Graphics: `sprites.pak`, `wallsc.huf`, `floorsc.huf`, `palettes.dat` and `end.dat` are byte-identical DOS ↔ Amiga SKR. `TITLE.CRU` == Amiga title, `PFACES.CRU` == Amiga `faces.dat`.
- The art was authored on the Atari ST:
  - Images are ST word-interleaved 4-plane, 320×200.
  - Palettes are ST 3-bit-per-channel words. The Amiga loader doubles each palette word for its 4-bit DACs.

## Open questions
- Which Amiga revision is later (SKR or VF)? How does each relate to the DOS port?
- What does flag 0x02 on mmap entries mean? (Possibly that saved games overwrite these slots.)
- What is SKR disk 1 blocks 1000–1462? (VF has data there but doesn't load it from the boot loader.)
- Compression formats: `.pak`, `.huf` (Huffman?), `.cru`.

## Shadoworlds (sequel, first look)
GOG ships the DOS CD version inside DOSBox: `setup_shadoworlds_0.9.1_(47187).exe`.
- **Unpacking:**
  - `innoextract` unpacks the installer; the game is `CD/SHADOW.img`.
  - That image is a raw Mode 1 CD (2,352-byte sectors; keep bytes 16..2064 of each for a plain ISO 9660).
  - Its root holds `SW.EXE` and four archives, `G.BLK`, `I.BLK`, `M.BLK` and `T.BLK`. The `WORLDS*` directories hold identical copies, nested (a mastering quirk).
- **`.BLK` archive:** a table of little-endian u32 offsets, the first of which is the table's own length; entries run to the next offset.
- **Same engine:**
  - **`T.BLK`** holds the object type modules: 82 of 83 entries parse with `ll_formats::module::parse` unchanged.
    - Its first 62 slots follow Shadowlands' type table: 55 have identical module class flags. 20 new types follow. Slot 0 (the player, 576 frames) is a module here; in Shadowlands it sits in the main program.
    - The sprites are recognisably the same set, reskinned for sci-fi: doors, stairs, a console for the table, the "EXIT" and orange-triangle editor markers, teleporters, sliding doors, robots and mutants.
  - **`G.BLK`** and **`I.BLK`** entries are Pack-Ice: all 28 unpack with `ll_formats::ice::decode`.
    - The unpacked sizes match Shadowlands' formats: 8,192 bytes (a 64×64 map, 2 planes), 4,096 / 6,656 / 2,304 (maps of 32, 52 and 18 rows), 16,384 and 20,480 (the sizes of `FLOORSC.HUF` and `WALLSC.HUF`), and 32,128 (a 128-byte header plus a 320×200 screen, the title format).
  - **`M.BLK`** is not packed (probably music and sound).
  - **`SW.EXE`** (DOS) holds the party texts (HACKER, SOLDIER, SCOUT, MERC and their bios).
