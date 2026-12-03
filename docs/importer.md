# Asset pipeline

Lighterlands never ships original game data. The user points the importer at their own copy, and the engine reads only the importer's output.

```
original media ──(stage 1: extract)──▶ assets/<source>/…  + manifest.json
                ──(stage 2: bake)─────▶ assets/baked/<source>/… (RGBA PNG, JSON)
```

## Crates
- `crates/ll-formats`: pure decoding library working on byte slices, with no filesystem access. It is meant to compile for wasm too, so a web build can import the user's files in the browser.
  - `ice`: Pack-Ice
  - `bytekiller`
  - `amiga`: DOS2 data disk, program-disk loader map
  - `st`: palettes, interleaved planes
- `crates/ll-import`: CLI.

```
cargo run --release -p ll-import -- extract --out assets reference/amiga/*.adf reference/dos
cargo run --release -p ll-import -- bake assets/dos-781cdbb1 --out assets/baked/dos-781cdbb1
```

## Stage 1 output (`assets/`, format 1)
- One directory per **source**. A source id is derived from content, so two dumps of the same release land in the same id and duplicates are reported:
  - `amiga-prog-<sha8 of main program>`: `title.bin`, `main.bin`
  - `amiga-data-<sha8 of file table + live contents>`: the 85 DOS2 files
  - `dos-<sha8 of MAIN.EXE>`: the whole install tree, upper-case paths
- Files are written **decompressed** when the codec is known: `pack-ice`, `bytekiller`, otherwise `raw`.
- `manifest.json` records, per source: input path and SHA-256, and per file: codec, stored and unpacked size, SHA-256.

Current sources from `reference/`:

| id | what |
|---|---|
| `amiga-prog-4c42ea3d` | SKR program (revision A) |
| `amiga-prog-b1df4d90` | VF program (revision B) |
| `amiga-prog-0d3340e0` | VF + AGA patches |
| `amiga-data-47589f96` | SKR data disk |
| `amiga-data-92d93cce` | VF data disk |
| `dos-781cdbb1` | DOS |

## Stage 2 output (`assets/baked/<source>/`, format 1)
Bake works on any source that has the data files: the DOS install, or an Amiga data disk. The Amiga program disk is not needed.

| Path | Content |
|---|---|
| `tiles/floor/NN.pP.lL.png` | floor diamonds, 32×16 RGBA; P = palette (only pairs some level uses), L = 0 source colours, 1–3 the engine's light-remap variants |
| `tiles/wall/NN.pP.lL.png` | wall faces, **unsheared** to 16×32 (entries 62–63: 16×47), same P/L scheme |
| `levels/NN.json` | 14 levels: `palette`, width, height, `floor_ids`/`wall_ids` slot tables, `extra`, and per-cell arrays `floor`, `north`, `west` (wall slot or −1) |
| `sprites/<type>/F_NN.pP.png` | object sprite frames per type, facing F, frame NN, RGBA, per level palette |
| `sprites/<type>/F_NN.flat.pP.png` | wall-type frames straightened (column shift undoing the 2:1 slant) |
| `sprites/tstairs/F_NN.{ramp,entry,side}.pP.png` | tall stairs split into a 3D wedge: the ramp (original projection, masked), the doorway and the side triangle (straightened) |
| `sprites/{fountain,altar}/F_NN.floor.pP.png`, `sprites/altar/F_NN.float.pP.png` | the part of the frame lying on the floor (fountain basin, altar shadow) and the floating fire bowl |
| `ui/font.png` | the 8×8 UI font, glyphs '!'..'z' in a row, white on transparent (from DOS `MAIN.EXE` or the Amiga main program, also found in a sibling `amiga-prog-*` directory) |
| `sprites.json` | per type: `facing_map` (direction → image set), per image set and frame `x_off`, `y_off`, `w`, `h` (null = no image), `flat` {edge, h, top_px} for straightened frames, `scripts` for monsters |
| `objects/NN.json` | 13 object lists: type name/id, inactive, x/y (cells, fractional), frame, rotated, on, flags, id, contents, `outputs` (gate indices), `params` (type-specific), plus `raw` hex |
| `logic/NN.json` | puzzle gates: inputs (object index, id, reset delay), all/any, revert, target (object index, id), action, delays |
| `text.json` | 94 in-game messages by id, as lists of lines |
| `bake.json` | summary and provenance |

Known gaps:
- Which light variant the original draws when is not known yet, so all are baked.
- On Amiga the party sprites (`tplayer`) are in the main program and aren't baked yet; on DOS they come from `TPLAYER.OVR`.

## Tests
`cargo test` cross-checks decoders against `reference/`, which is not in git. Tests skip when the files are absent.

## Conventions

### No palettes past the importer (decided 2026-12-03)
All baked image assets are **RGBA8**. Palette indices exist only inside the importer, as an intermediate step. Index 0 → transparent wherever the original treats it as a mask; this is per asset class and decided as each format is understood.

Consequences, based on what `PALETTES.DAT` contains:
- It holds **5 real palettes** (entries 5–15 are zero). They are not brightness ramps.
  - Palettes 0–4 differ mainly in colours 1–3, 9 and 14–15. Colours 4–8 and 10–13 are shared.
  - So these look like **per-area recolours** of the same tile art. Character and sprite colours stay put.
- The baker therefore emits one RGBA variant of each affected tile set per palette that the game actually pairs with it. Which map uses which palette is TBD and probably in the map header.
- Palette-driven effects (fades, flashes, any colour cycling) are reimplemented as shader effects on RGBA, not as palette swaps.

## Planned: retail data layout
`reference/` is an exploration workspace, not the user-facing input. Once format exploration is done:
- **`gamedata/`** gets a README describing which retail copy goes where: DOS install, Amiga ADFs, Atari images if adequate.
- **The importer** accepts any adequate copy and checks file and disk hashes against a list of known good and bad dumps.
- **`reference/`** stays as a checkable reference, e.g. for comparing against the originals in DOSBox or an Amiga emulator. Pixel-exact reproduction is not a goal.

## Decided: real lighting, not the original's light levels
The original has no separately shaded art: every tile is stored once and shown through three colour-index remap tables (the `l1`–`l3` variants). The reimplementation uses **real lighting** instead:
- light sources come from object data (torch fuel and light value, lit flags, light spells)
- occlusion comes from wall edges
- falloff is a bright core with a softer, dim outer tail, not a hard-edged ball

Because the art only looks right after remapping, the engine uses **variant `l3` (full light)** as the base colour and darkens it with its own light model. `l1`/`l2` remain in the bake for reference.
