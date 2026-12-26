# Asset inventory (summary)

The status of every piece of original data, in one place. Details are in the linked docs. "Baked" means `ll-import bake` produces engine-ready output from it today.

## Verdict on the source copies
- **DOS install and Amiga SKR data are content-identical**: maps, objects, logic, tiles, sprites (except 3 small sprite divergences on DOS), text. Either is a complete import source. DOS additionally ships `TPLAYER.OVR`, `PORTS.DAT` and `FACES.CRU` as files; on Amiga those are inside the main program.
- **Amiga VF data disk**: most likely a played/saved state (see sources.md); not a reference.
- **Atari ST**: the Cynix data disk 2 is byte-identical to the Amiga SKR data disk (sources.md), so it is a complete data source (the importer reads `atari/disk2.st`); the program disks are kept for code reference.

## World
| Asset | Files | Format | Status |
|---|---|---|---|
| Level table | `llist.obj` | 14 × 40 B | **baked** (`levels/NN.json`) |
| Map grids | `mmapNNN.pak` / `MMAPNNN.CRU` | 2 planes × 64 × H | **baked** |
| Floor tiles | `floorsc.huf` | Huffman, chunky 4bpp, 32×16 diamonds | **baked** RGBA, per palette and light variant |
| Wall tiles | `wallsc.huf` | Huffman, 16×40 sheared faces | **baked** unsheared to 16×32 |
| Palettes | `palettes.dat` | 5 × 16 ST colours, chosen per level | applied at bake (no palettes past import); object frames only in the palettes that differ visibly among those they meet, carried items in one (D-V24, D-V25) |
| Light levels | engine tables `$3AF0`.. | 3 index-remap LUTs: `l3` full light (the natural colours), `l2` dim, `l1` dark | baked; the engine uses `l3` as base colour plus real lighting |

## Objects
| Asset | Files | Status |
|---|---|---|
| Object placements | `sprites.pak` | **baked** with decoded fields for every placed type ([objects.md](objects.md), [monsters.md](monsters.md)) |
| Puzzle logic | `express.pak` | **baked** (`logic/NN.json`, [logic.md](logic.md)) |
| Object sprites | `*.obj` / `TYPES/*.OVR` (61 types) | **baked**: 561 frames, facings, anchors |
| Party sprites | DOS `TPLAYER.OVR`; Amiga: embedded module at main `~$18906` (pixels at `$18F20`, identical) | **baked from DOS** (112 frames, 4 facings); Amiga extraction TODO |
| Monster animation scripts | module `+0x02` | **baked** (`sprites.json` → `scripts`; [monsters.md](monsters.md)) |
| Messages | `text.dat` | **baked** (`text.json`, 94 messages) |

## Screens and UI
| Asset | Files | Format | Status |
|---|---|---|---|
| Title | Amiga disk 1 blocks 44–106 / `TITLE.CRU` | 128 B header (ST palette @+4) + 320×200 ST-interleaved | **baked** (`ui/title.png`) from the Amiga program disk, else DOS `TITLE.CRU` (identical once unpacked); Shadoworlds' title too (its Amiga program disk's read of the same size, else DOS `I.BLK` 6) |
| Character generation screen | `CHARGEN.PAK` (DOS) | 320×200 ST-interleaved | decoded; bake TODO |
| Inventory screen | Amiga main: a ByteKiller stream ending at `$24A44` (unpacked by `$F1DC` into `$4B020`); DOS `INVENT3.PAK` | 320×200 ST-interleaved | **baked** from the Amiga program with its pieces (`ui/inventory.json`, `ui/inventory/`; [ui.md](ui.md), Inventory screen; pixel-exact against the emulator); DOS `INVENT3.PAK` decoded, not read |
| Party portraits | `faces.dat` / `PFACES.CRU` | 4 × 48×60 ST-interleaved | **baked** from `faces.dat` (Amiga/ST data) as the panel's faces `ui/panel/face.mM.pP.png`: in each level palette, with the member's colour, as the main screen shows them ([ui.md](ui.md)); the quick-start party's in-game faces are these. DOS `PFACES.CRU` not read |
| UI art (icons, panels, ornaments, masks) | Amiga main (`$24A44`–`$27000`, `$33954`–`$39154`); DOS `PORTS.DAT`, `FACES.CRU` | mixed widths, drawn by many routines (`$6578` 16 px, `$6906` 32 px, others) | the main screen's panel is **baked** (`ui/panel.json`, `ui/panel/`, `ui/font_small.png`; [ui.md](ui.md), pixel-exact against the emulator): figure `$22090`, lit figure `$21AF0`, part masks `$25A4C`, skull `$254AC`, away emblem `$26C12`, flame `$25D22`, badges `$24CC4`/`$24D1C`, small font `$1F08`, pointers `$22A04`/`$22A84`. The inventory screen's pieces are **baked** too (slot frames `$24A44`/`$26792`, formation markers, ring arrows `$263B2`.., the FORCE scales `$26492`, eye `$26812`, disk `$26912`, mouth `$26A12`; [ui.md](ui.md), Inventory screen). The rest (the inventory portrait strip's skull/away/face, the creation screen's pieces, dialogs) is located, not catalogued; DOS `PORTS.DAT` not traced. |
| Font | Amiga main: SKR `$3018` (file 0x2018), VF 0x1FF8; DOS `MAIN.EXE` 0x11108: identical bytes | 8×8, 1 bpp, glyphs '!'..'z' (0x21–0x7A, 8 bytes each); letters are one case (0x41–0x5A and 0x61–0x7A share the glyphs), lowercase-looking; drawn one bit per lores pixel, 8×8 cells advancing 8 (the title menu and pause plaques: Amiga `assets/analysis/skr/checks/P12_P13/boot-menu.png`, DOS `assets/analysis/skr/checks/R2-logic/dos1/a4.png`) | **baked** (`ui/font.png`) |
| Ending | `end.dat` | XOR-delta animation, 66 frames, header 0x80 B/frame (ST palette @+4, name, x/y/w/h @+0x36, key-frame flag: byte +0x3E bit 0 clear = cleared screen first), column-major RLE (`n>0` repeat, `n<0` literal) XORed into 4 planes | **baked** (`ll_formats::flicker`, `cinema/end/`; importer.md, `cinema.json`); `tools/endanim.py` the first decoder |
| Intro (SKR, Atari ST) | SKR disk 1 blocks 1000–1462 (the makers' intro program, ANIM at +0x1F2A); every ST disk 1 block 1000 (an ST build), the same ANIM at block 1004 | IFF ANIM: frame 0 a ByteRun1 ILBM (320×200, 4 planes, one CMAP), then 175 ANIM5 deltas, double-buffered; DPaint's 12 fps and the ANHD times are ignored by the player | **baked** from the SKR disk (`ll_formats::iff_anim`, `cinema/intro/`, frames 0–171, those shown); the ST copy not read; VF, AGA and DOS have none |
| `names.dat` | — | 512 B buffer saved from memory (slack) | nothing to import |

The ending's XOR-delta format (`fe db` header, frame count and size words, frame offsets at +0x80, a 0x80-byte header per frame named `FLICKERS.0`) is shared with Shadoworlds. There it holds the ending (Amiga `end.dat` = DOS `G.BLK` 30+31, 50 frames; 14 key frames), the Krisalis logo (`I.BLK` 1, 20 frames) and the story intro (`I.BLK` 4+5, 91 frames: key frames at each scene change, 0, 14, 31, 54, 60, 61; without them the scenes melded). All are baked ([shadoworlds.md](shadoworlds.md), Other archives). The DOS player holds each frame the header word +0x34 (10 in every frame of these) in timer counts; the Amiga players ignore it and are given a hold per call (Shadowlands' ending 50 vblanks, Shadoworlds' 14, its story 11).

## Sound
DOS `TUNE.CAL/.CRL`, `FX.CAL/.CRL` (Pack-Ice), `ADLIB.OVR`, `ROLAND.OVR`; the Amiga equivalents are inside the program and data disks. **Baked:** the Amiga title module and sampled effects of both games, prerendered to FLAC (`audio/`; [sound.md](sound.md), [importer.md](importer.md)).

## Remaining importer work for assets
1. Bake the remaining full screen (chargen; the title, inventory screens, portraits, intros and endings are done).
2. Extract `tplayer` from the Amiga main program, so the Amiga copy alone is a complete source.
3. ~~Export the monster animation scripts.~~ Done (`sprites.json` → `scripts`).
4. UI art and font: the main-screen panel and the inventory screen's art are done (ui.md).
5. ~~`gamedata/` layout plus hash-checked source detection.~~ Done (`gamedata/README.md`, importer.md).
