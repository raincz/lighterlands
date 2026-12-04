# Lighterlands documentation

Reverse-engineering notes for Shadowlands (Teque London / Domark, 1992) and its sequel Shadoworlds (1993), and design notes for the reimplementation.

- [design.md](design.md): **principles, architecture direction (game-agnostic engine, per-game importer), goals**
- [engine.md](engine.md): **how to run the debug viewer**, simulation and renderer design, known gaps
- [assets.md](assets.md): **summary of every asset: format, status, what's left**
- [sources.md](sources.md): what original media exists, disk layouts, which dumps to keep, cross-platform identity
- [compression.md](compression.md): Pack-Ice (`Ice!`) and ByteKiller (`.pak`), verified byte-exact
- [levels.md](levels.md): level table, map grid, tile archives (`.huf`), object lists, messages
- [objects.md](objects.md): object types, record layout, sprite modules, DOS port differences
- [monsters.md](monsters.md): monster record fields, the shared AI (states, sensing, line of sight, chase, attacks), combat formulas, animation script bytecode
- [balance.md](balance.md): every retail balance number (party, to-hit, damage, monsters per type and level, spells, survival) and what looks broken, as the base for our own values
- [combat.md](combat.md): party combat (attack, to-hit, damage, weapons, bow, armour), damage and the FORCE pool, metabolism, death, bones, resurrection, experience and levels
- [magic.md](magic.md): casting from scrolls and books, all 15 spells, the area effect, spell-effect objects, the altar
- [party.md](party.md): the game tick and timing, light (levels, torches, day and night), the party records and template characters, food and sleep, inventory, commands, level changes, saving, winning
- [interaction.md](interaction.md): cursor pickers, using items on objects, locks, slots, light sensors, plates, doors, teleporters, altars, fountains, and the puzzles built from them
- [movement.md](movement.md): movement and collision of monsters, party, projectiles and thrown items; walls, object scans, pits and teleporters
- [symbols/shadowlands-amiga-skr.sym](symbols/shadowlands-amiga-skr.sym): shared address → name map for the Amiga SKR main program (`tools/amiga_listing.py` builds a labelled listing from it)
- [logic.md](logic.md): puzzle gates (`express.pak`), event queue, actions, per-type parameters
- [importer.md](importer.md): asset pipeline and `ll-import` output format
- [sound.md](sound.md): music and effects in every version: the Amiga module, DOS `TUNE`/`FX`, Shadoworlds `M.BLK`
- [retail-checks.md](retail-checks.md): numbered in-game checks of what the analysis predicts but can't prove (answer by ID)
- [shadoworlds-mechanics.md](shadoworlds-mechanics.md): the sequel's game logic against Shadowlands: guns, head lamp, monsters, stasis pods, the hub teleporter, timing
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

Exploration scripts (Python, throwaway-grade) are in `tools/`. `tools/dis68k.py` and `tools/amiga_listing.py` need the `.venv` with `capstone`.

Retail behaviour docs (movement.md, monsters.md, …) treat the Amiga SKR version as canon. Claims cite instruction addresses; **[inferred]** and **[needs-emulator]** mark what isn't settled by reading the code.
