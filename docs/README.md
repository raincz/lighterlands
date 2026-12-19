# Lighterlands documentation

Reverse-engineering notes for Shadowlands (Teque London / Domark, 1992) and its sequel Shadoworlds (1993), and design notes for the reimplementation.

- [design.md](design.md): **principles, architecture direction (game-agnostic engine, per-game importer), goals**
- [deviations.md](deviations.md): the roster of every departure from retail (decided, fixed under the bug rule, parked, kept quirks), each linked to its retail doc
- [engine.md](engine.md): **how to run the debug viewer**, simulation and renderer design, known gaps
- [assets.md](assets.md): **summary of every asset: format, status, what's left**
- [sources.md](sources.md): what original media exists, disk layouts, which dumps to keep, cross-platform identity
- [manual.md](manual.md): the retail manual against the code: agrees, contradicts, not covered; its names for monsters, party members, items and places; the story
- [compression.md](compression.md): Pack-Ice (`Ice!`) and ByteKiller (`.pak`), verified byte-exact
- [levels.md](levels.md): level table, map grid, tile archives (`.huf`), object lists, messages
- [objects.md](objects.md): object types, record layout, sprite modules, DOS port differences
- [monsters.md](monsters.md): monster record fields, the shared AI (states, sensing, line of sight, chase, attacks), combat formulas, animation script bytecode
- [balance.md](balance.md): every retail balance number (party, to-hit, damage, monsters per type and level, spells, survival) and what looks broken, as the base for our own values
- [combat.md](combat.md): party combat (attack, to-hit, damage, weapons, bow, armour), damage and the FORCE pool, metabolism, death, bones, resurrection, experience and levels
- [magic.md](magic.md): casting from scrolls and books, all 15 spells, the area effect, spell-effect objects, the altar
- [party.md](party.md): the game tick and timing, light (levels, torches, day and night), the party records and template characters, food and sleep, inventory, commands, level changes, saving, winning
- [ui.md](ui.md): the main screen's per-member panels: pieces, states, overlays, the body-part buttons and their zones, the pointer, the two layouts
- [interaction.md](interaction.md): cursor pickers, using items on objects, locks, slots, light sensors, plates, doors, teleporters, altars, fountains, and the puzzles built from them
- [movement.md](movement.md): movement and collision of monsters, party, projectiles and thrown items; walls, object scans, pits and teleporters
- [symbols/shadowlands-amiga-skr.sym](symbols/shadowlands-amiga-skr.sym): shared address → name map for the Amiga SKR main program (`tools/amiga_listing.py` builds a labelled listing from it)
- [symbols/shadoworlds-amiga.sym](symbols/shadoworlds-amiga.sym): the same for the Shadoworlds Amiga program
- [symbols/shadowlands-dos-main.sym](symbols/shadowlands-dos-main.sym), [symbols/shadoworlds-dos.sym](symbols/shadoworlds-dos.sym): partial DOS maps (load-image offsets), each entry naming its Amiga counterpart
- [logic.md](logic.md): puzzle gates (`express.pak`), event queue, actions, per-type parameters
- [importer.md](importer.md): asset pipeline and `ll-import` output format
- [sound.md](sound.md): music and effects in every version: the Amiga module, DOS `TUNE`/`FX`, Shadoworlds `M.BLK`
- [retail-checks.md](retail-checks.md): the numbered retail questions the code reading couldn't settle, each answered (mostly by emulator test cases) and folded into its doc
- [shadoworlds-mechanics.md](shadoworlds-mechanics.md): the sequel's game logic against Shadowlands: guns, head lamp, monsters, stasis pods, the hub teleporter, timing
- [shadoworlds-ui.md](shadoworlds-ui.md): the sequel's party UI against Shadowlands: the face panels and shared body figure, boxes, cursor modes, pointers, keys, requesters; the whole-party inventory screen and its art
- [shadoworlds.md](shadoworlds.md): the sequel: media, `.BLK` archives, which entry is which Shadowlands file, type table, open questions

## Format status

| File(s) | Status |
|---|---|
| Amiga disk layouts (program disk, DOS2 data disk) | done |
| Pack-Ice `.CRU/.CAL/.CRL`, ByteKiller `.pak` | done, byte-exact |
| `wallsc.huf`, `floorsc.huf` (tiles) | done; baked to RGBA, walls unsheared |
| `llist.obj` (level table), `mmapNNN` (maps) | done; verified by rendering |
| `sprites.pak` (object lists) | done: common fields, weight, state, outputs, all placed types' parameters incl. monsters; a few monster flags open |
| `express.pak` (puzzle logic) | done: all 372 gates resolve; baked as `logic/NN.json` |
| `text.dat` (messages) | done |
| `palettes.dat` | done: level table selects the palette; 3 engine light-remap tables baked as variants |
| title, `CHARGEN.PAK`, `INVENT3.PAK` (full screens) | decoded, not yet baked |
| `end.dat` (ending) | XOR-delta animation; baked (`cinema/end/`, `ll_formats::flicker`), with the SKR intro's IFF ANIM and Shadoworlds' intro pieces (importer.md, `cinema.json`) |
| `faces.dat`/`PFACES.CRU` | 4 party portraits, 48×60 ST-interleaved; baked (Amiga/ST `faces.dat`) as the panel's faces, in the level palettes |
| `PORTS.DAT`, `FACES.CRU` (DOS only) | Amiga main-program UI art and tables split out by the DOS port; not traced (the panel is baked from the Amiga program) |
| main-screen panel art (Amiga main) | done: figure, lit parts, skull, away emblem, badges, flame, small font, pointers ([ui.md](ui.md)); baked as `ui/panel.json` + `ui/panel/` |
| `names.dat` | memory slack, nothing to import |
| `*.obj` / `TYPES/*.OVR` | sprite frames done (all 61 types, facings); behaviour code open |
| Amiga title music and effects | in the main program: a ProTracker module (rendered by the built-in renderer) and 21 sampled effects; baked to FLAC (sound.md) |
| Shadoworlds Amiga sound | intro module and sampled effects, baked to FLAC into the Shadoworlds bake (sound.md) |
| Shadoworlds `M.BLK` | sampled effects baked to FLAC when no Amiga program is extracted; FM music, FM effects and drivers open (sound.md) |
| DOS `TUNE.*`, `FX.*`, `ADLIB.OVR`, `ROLAND.OVR` | headers, song and effect tables decoded; event data and drivers open (sound.md) |

Exploration scripts (Python, throwaway-grade) are in `tools/`. `tools/dis68k.py` and `tools/amiga_listing.py` need the `.venv` with `capstone`. The retail test harness (`tools/amiga_emu.py`, `tools/testmap.py`, `tools/retail_run.py`, cases in `tools/retail_cases/`; Shadoworlds `tools/sw_amiga_emu.py`) runs the Amiga games headless in FS-UAE; see retail-checks.md.

Retail behaviour docs (movement.md, monsters.md, …) treat the Amiga SKR version as canon. Claims cite instruction addresses; **[inferred]** and **[needs-emulator]** mark what isn't settled by reading the code.
