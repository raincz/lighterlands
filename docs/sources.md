# Source media inventory and disk formats

Status: early analysis. Everything here comes from inspecting the images in `reference/`, laid out per game: `reference/shadowlands/{amiga,atari,dos}/`, `reference/shadoworlds/{amiga,gog}/`.
Exploration scripts live in `tools/` and use Python 3; `tools/dis68k.py` needs `capstone`, installed in `.venv/`.

## Summary

| Set | Files | Verdict |
|---|---|---|
| Amiga SKR (disk 1 + 2) | complete 2-disk set | **Keep.** Build "A". Its disk 2 `sprites.pak` is byte-identical to DOS. |
| Amiga VF disk 1 + VF/AGA disk 1 + VF/AGA disk 2 | complete set | **Keep one disk 1.** Build "B", a different main program. The AGA disk 1 is VF plus about 229 bytes of AGA-compatibility patches. |
| Amiga VF `[m ATX]` | 1 disk | **Drop.** Single-disk repack of the VF release with a compressed main program. Embeds the VF disk 2 header (same checksum). |
| Amiga "Teque + Domark" A and B | 2 disks | **Drop.** Byte-identical to the VF disk 1 and the SKR disk 2. |
| Atari ST disk 1 × 6 (Cynix, Elite, Replicants, uncracked; some `[b]`) | program disks | **Keep one for code reference.** All have the same main program. |
| Atari ST disk 2: Cynix, Elite | data disks | **Keep Cynix.** Its 85 files are byte-identical to the Amiga SKR data disk. The Elite copy is damaged near the end of side 0 (5 type modules differ), a bad dump despite no `[b]` tag. |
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
| (SKR only) intro program, `jsr`'d then returns | 1000–1462 | 236700 | `$1000` |
| Title picture: 128-byte header (palette at +4) + 4 bitplanes × 8000 | 44–106 | 32128 | `$1000` → planes copied to `$78000/$79F40/$7BE80/$7DDC0` |
| Main program, raw (not hunk format), entry at `$1000` | 107–849 | 380000 | `$1000` |

- Blocks 1000–1462 (SKR only) hold an intro program by the game's makers, not a crack intro. Its code runs the same module player as the main program (sound.md), followed by an IFF `ANIM` (228,698 bytes, from 0x1F2A). It has no sample data and no `M.K.` module of its own. VF doesn't load it.
- Blocks 850 to the end hold only the copier's `(WX)COPY` filler. So do disk 2's blocks outside the file table.
- The main program was assembled with **Snasm68k 1.02** (the banner string is present). Plaintext filename tables are at roughly main+0x8E00.

### SKR vs VF main program

The two programs are not the same binary. SKR is 706 bytes longer and the code is relocated.
- Only VF has `Do You Wish To :` / `[Reboot][Load Saved Game]`.
- Only SKR has `main_action`, `Click to load saved game`.
→ These are two genuine game revisions; VF is the later one (it adds the death menu; see below).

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

`mmapNNN.pak` (Amiga, 14 maps) ↔ `GRA/MMAPNNN.CRU` (DOS, smaller; Pack-Ice, compression.md).

These are byte-identical between Amiga SKR and DOS: `llist.obj`, `sprites.pak`, `wallsc.huf`, `floorsc.huf`, `palettes.dat`, `end.dat`.

## Atari ST
Every disk 1 image contains the same main program at the same offsets, with the same strings, `DOS2` references and Snasm banner. Only the boot/crack sectors differ.
- The Elite image has a FAT12 BPB, but its root directory is empty, so it is not a file disk either.
- **Disk 2** holds the Amiga data disk's file table (the same 20-byte entries and block numbers; the `DOS2` tag at offset 0 is zeroed) and the same files, byte for byte.
- **Block → sector:** the ST loader fills side 0 of every track first. With 10 sectors a track, block `b` < 800 is image sector `(b / 10) × 20 + b % 10`; from block 800 it continues on side 1 from track 0: `((b − 800) / 10) × 20 + 10 + (b − 800) % 10` (`.st` images store each track's side 0 then side 1).
- The main program holds the same sampled effects as the Amiga (sound.md) but no ProTracker module; ST music, on the YM chip, would be in another format (not looked at).

## Cross-platform data identity (verified by decoding)
- **All 14 maps decode identically on DOS (Pack-Ice) and Amiga SKR (ByteKiller).** So DOS's notorious brokenness is *not* in the map files. It must be in the engine (MAIN.EXE) and/or the per-type `TYPES/*.OVR` modules, or in data embedded in them.
- **The DOS port carries at least two hand fixes over the Amiga SKR:**
  - `express.pak`: level 6 gate 24's lever self-reset delays are widened from 35 / 32 / 27 to 80 / 56 / 40 (3 bytes; see logic.md). DOS runs fewer event passes per second, so the timed window was stretched.
  - `MAIN.EXE` show action at `$32EC`: an added freed-record guard (`cmp word [si],-1; je` at `$3300`) that the Amiga SKR lacks.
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

## The makers' intro (SKR and Atari ST) [static]
- **Which versions:** SKR's stage-2 loader (blocks 22–43, `$6C000`) reads 236,700 bytes from block 1000 to `$1000` and `jsr`s it before the title (`$6C1F4`); every Atari ST disk 1 (Elite, Cynix, Replicants, uncracked) has an ST build of the same program at block 1000 and the byte-identical ANIM at block 1004. So it is the makers' own intro, from the ST release. VF, AGA and the "Teque + Domark" A disk hold `(W)XCOPY` filler there; DOS has none (`SHADOW.EXE` runs `CARDOVR.EXE`, `SHOWOVR.EXE`, which shows `TITLE.CRU`, and `MAIN.EXE`).
- **What it shows:** icy blue mountains at night, a red-hot rock bridge; a horned shadow demon with red eyes rises behind it, conjures an orb and throws fire that lights a torch; the four party members appear on the bridge, and the red SHADOWLANDS logo forms while the torch flickers.
- **Playback** (`$1000`–`$10DA`): frame 0 decoded and shown (black at first: the palette is set after it, without a fade), then each next frame once the vblank counter `$17FE` (a copper-raised level-1 interrupt) reaches 5: **10 frames a second**, frames 0–171 (counter `$1800` = `$AB`), about 17 s, once; frames 172–175 (DPaint's loop-back) are never shown. No input is read (unskippable), and it is silent: its ProTracker replayer is never started and it has no module; the title tune starts later in the main program.
- Decoded and baked: assets.md, Intro. The research notes: `assets/analysis/sw/drafts/cinematics.md`.

## Open questions
- How does each Amiga revision relate to the DOS port? (VF is the later Amiga revision, see above.)
- What does flag 0x02 on mmap entries mean? (Possibly that saved games overwrite these slots.)

## Which version can be completed
Only the Amiga version can reasonably be completed. The DOS port has bugs that make it practically unwinnable (the user, from play, with the causes found in the code):
- **Level 4, the trapped room:** the hidden brick at (32.5, 0) is the only way out, and its secret wall never opens on DOS. `TYPES/TDESTROY.OVR` lost the jump that picks the wall edge, so no north-edge secret wall opens (objects.md, logic.md). A member shut in there can't rejoin, and a save made then is fatal.
- **The game needs all four members:** several puzzles need four on a plate (level 9's secret walls, level 10's ambush; interaction.md), and right after the trapped room three members are sent into a cell with a rat, and the fourth has to free them.
- **Strong monsters can't be hurt in melee:** every party melee hit against defence ≥ 31 deals exactly 1 (combat.md, a DOS-only `jg` after `sbb dh,0`).

## Manual
- **What:** the Shadowlands game manual as plain text, 960 lines: the story "The Fall of Koranos", installation, then the rules (starting options, character creation, portraits and commands, inventory, formations, light, weapons, magic, tips, control summary). It names monsters, places, three of the four party characters and the Overlord.
- **Where:** `reference/shadowlands/manual.txt`, supplied by the user (BYO, like the disks: not committed; quote only names and short terms in docs).
- **Version:** the Amiga and Atari ST manual. Its install section covers both, and it describes the two-button mouse, the right button and F1–F5. Nothing in it tells SKR from VF (it shows neither the VF death menu nor anything SKR-only). It reads like a transcription: some `?` became `!`, and a few typos.
- **Trust:** a design-intent document, written before or beside the code. Its controls and screens mostly match the code; several mechanics don't (one-cast scrolls, altars that recharge, torch hold time, overload and health). **The code is canon.** Use it for names, story and what the authors meant. The point-by-point check is [manual.md](manual.md).

## Shadoworlds (sequel)
Same engine; its media, packaging and differences are in [shadoworlds.md](shadoworlds.md). Its Amiga disks use the same program-disk and `DOS2` data-disk layouts as Shadowlands.

DOS `G.BLK` entries against the Amiga data files:

| `G.BLK` entry | Amiga file | Match |
|---|---|---|
| 1, 2, 4, 6, 11, 13 | `palettes.dat`, `sprites.pak`, `faces.dat`, `text.dat`, `names.dat`, `llist.obj` | byte-identical |
| 3 | `express.pak` | first 4,096 bytes equal; the Amiga file is zero-padded to 8,192 |
| 30 + 31, joined | `end.dat` | equal |
| 0, 5 | Amiga main UI art | split-out copies made by the DOS port, as Shadowlands' `FACES.CRU` / `PORTS.DAT` |

`SW.EXE` (DOS program) layout:
- The MZ header is `$400` bytes, so the load image starts at file offset `$400`.
- The data segment (DS) starts at image offset `$18E50`, file offset `$19250`. So `DS:x` is at file offset `$19250 + x`.
- `DS:$3402` holds the current level's record, copied from `llist.obj`. Its palette word is at `DS:$3426`.
- `DS:$38A4` holds the current level index.
