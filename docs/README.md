# Lighterlands documentation

Reverse-engineering notes for Shadowlands (Teque London / Domark, 1992) and its sequel Shadoworlds (1993), and design notes for the reimplementation.

- [design.md](design.md): **principles, architecture direction (game-agnostic engine, per-game importer), goals**
- [engine.md](engine.md): **how to run the debug viewer**, simulation and renderer design, known gaps
- [assets.md](assets.md): **summary of every asset: format, status, what's left**
- [sources.md](sources.md): what original media exists, disk layouts, which dumps to keep, cross-platform identity
- [compression.md](compression.md): Pack-Ice (`Ice!`) and ByteKiller (`.pak`), verified byte-exact
- [levels.md](levels.md): level table, map grid, tile archives (`.huf`), object lists, messages
- [objects.md](objects.md): object types, record layout, sprite modules, DOS port differences
- [monsters.md](monsters.md): monster record fields, shared AI, combat formulas, animation script bytecode
- [logic.md](logic.md): puzzle gates (`express.pak`), event queue, actions, per-type parameters
- [importer.md](importer.md): asset pipeline and `ll-import` output format
- [sound.md](sound.md): music and effects in every version: the Amiga module, DOS `TUNE`/`FX`, Shadoworlds `M.BLK`
- [shadoworlds.md](shadoworlds.md): the sequel: media, `.BLK` archives, which entry is which Shadowlands file, type table, open questions

## Format status

| File(s) | Status |
|---|---|
| Amiga disk layouts (program disk, DOS2 data disk) | done |
| Pack-Ice `.CRU/.CAL/.CRL`, ByteKiller `.pak` | done, byte-exact |
| `wallsc.huf`, `floorsc.huf` (tiles) | done; baked to RGBA, walls unsheared |
| `llist.obj` (level table), `mmapNNN` (maps) | done; verified by rendering |
| `sprites.pak` (object lists) | done: common fields, weight, state, outputs, all placed types' parameters incl. monsters; a few monster flags open |
| `express.pak` (puzzle logic) | done: all 370 gates resolve; baked as `logic/NN.json` |
| `text.dat` (messages) | done |
| `palettes.dat` | done: level table selects the palette; 3 engine light-remap tables baked as variants |
| title, `CHARGEN.PAK`, `INVENT3.PAK` (full screens) | decoded, not yet baked |
| `end.dat` (ending) | XOR-delta animation decoded (`tools/endanim.py`), not yet baked |
| `faces.dat`/`PFACES.CRU` | 4 party portraits, 48×60 ST-interleaved; palette open |
| `FACES.CRU` (DOS only) | copy of an Amiga engine data block (UI art, tables); cataloguing open |
| `PORTS.DAT` (DOS only), `FACES.CRU` (DOS only) | Amiga main-program UI art split out by the DOS port; located, not catalogued |
| `names.dat` | memory slack, nothing to import |
| `*.obj` / `TYPES/*.OVR` | sprite frames done (all 61 types, facings); behaviour code open |
| Amiga title music and effects | in the main program: a ProTracker module (rendered by the built-in renderer) and 21 sampled effects; baked to FLAC (sound.md) |
| Shadoworlds Amiga sound | intro module and sampled effects, baked to FLAC into the Shadoworlds bake (sound.md) |
| Shadoworlds `M.BLK` | sampled effects baked to FLAC when no Amiga program is extracted; FM music, FM effects and drivers open (sound.md) |
| DOS `TUNE.*`, `FX.*`, `ADLIB.OVR`, `ROLAND.OVR` | headers, song and effect tables decoded; event data and drivers open (sound.md) |

Exploration scripts (Python, throwaway-grade) are in `tools/`. `tools/dis68k.py` needs the `.venv` with `capstone`.
