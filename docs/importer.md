# Asset pipeline

Lighterlands never ships original game data. The user points the importer at their own copy, and the engine reads only the importer's output.

```
original media ──(stage 1: extract)──▶ assets/<source>/…  + manifest.json
                ──(stage 2: bake)─────▶ assets/baked/<game>/<source>/… (RGBA PNG, JSON)
```
`<game>` is `shadowlands` or `shadoworlds`. Both games run in the same engine; everything that tells them apart stays in the importer (see design.md).

## Crates
- `crates/ll-formats`: pure decoding library working on byte slices, with no filesystem access. It is meant to compile for wasm too, so a web build can import the user's files in the browser.
  - `ice`: Pack-Ice
  - `bytekiller`
  - `amiga`: DOS2 data disk, program-disk loader map
  - `st`: palettes, interleaved planes
  - `cdimage`: ISO 9660 in a raw (2,352-byte) or cooked (2,048-byte) CD image
  - `blk`: Shadoworlds `.BLK` archives
- `crates/ll-import`: CLI.
  - `gog.rs`: GOG offline installers, read in process (Inno Setup through `innospect`, then GOG's hashed, split, zlib file parts with their MD5 checks). No `innoextract` needed.
  - `games/`: one profile per game. A profile gathers the raw pieces from a stage-1 source and maps each retail type to an engine archetype, mount and record layout. `bake.rs` is shared.

```
cargo import extract --out assets reference/shadowlands/amiga/*.adf reference/shadowlands/dos reference/shadoworlds/gog/setup_shadoworlds_*.exe
cargo import bake assets/dos-781cdbb1          # → assets/baked/shadowlands/dos-781cdbb1
cargo import bake assets/sw-dos-5c7f8342       # → assets/baked/shadoworlds/sw-dos-5c7f8342
```
(`cargo import` is an alias for `cargo run --release -p ll-import --`; see `.cargo/config.toml`.) `bake --out DIR` overrides the default output, `<source>/../baked/<game>/<source>`. `bake --tracker NAME` picks the renderer for tracker music (only `builtin` so far).

## Stage 1 output (`assets/`, format 1)
- One directory per **source**. A source id is derived from content, so two dumps of the same release land in the same id and duplicates are reported:
  - `amiga-prog-<sha8 of main program>`: `title.bin`, `main.bin`
  - `amiga-data-<sha8 of file table + live contents>`: the 85 DOS2 files
  - `sw-amiga-prog-…`, `sw-amiga-data-…` (Shadoworlds Amiga): the same, told apart by the `talien2.obj` type module (`ll_formats::amiga::is_shadoworlds`). The data disk (109 files) bakes like the DOS version, into `baked/shadoworlds/`.
  - `dos-<sha8 of MAIN.EXE>`: the whole install tree, upper-case paths
  - `sw-dos-<sha8 of SW.EXE>` (Shadoworlds): `SW.EXE` and every non-empty `.BLK` entry as `<archive>/NN.bin` (`G.BLK` entry 14 → `G/14.bin`). Accepted inputs are the GOG installer, its CD image (`.img`/`.iso`/`.bin`) or a directory holding `SW.EXE` and the archives.
- Files are written **decompressed** when the codec is known: `pack-ice`, `bytekiller`, otherwise `raw`.
- `manifest.json` records, per source: game, input path and SHA-256, and per file: codec, stored and unpacked size, SHA-256. Each extract merges into an existing manifest; a source extracted again replaces its entry.

Current sources from `reference/`:

| id | what |
|---|---|
| `amiga-prog-4c42ea3d` | SKR program (revision A) |
| `amiga-prog-b1df4d90` | VF program (revision B) |
| `amiga-prog-0d3340e0` | VF + AGA patches |
| `amiga-data-47589f96` | SKR data disk |
| `amiga-data-92d93cce` | VF data disk |
| `dos-781cdbb1` | DOS |
| `sw-dos-5c7f8342` | Shadoworlds, DOS CD (GOG) |
| `sw-amiga-prog-c560ce7c` | Shadoworlds Amiga program (M5 original) |
| `sw-amiga-data-39bf8b2b` | Shadoworlds Amiga data disk |

## Stage 2 output (`assets/baked/<game>/<source>/`, format 19)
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
| `sprites/<type>/F_NN.post.pP.png`, `profile.pP.png` | railings (mount `rail`): the posts, and the pipe's cross-section (1 texel wide); `sprites.json` frames carry `rail` {`height_px`, `shadow` offset, `tube_px`, `runs` (pipe centre lines), `posts` boxes with foot points and `at`, their place on the rail lines} |
| `sprites/<type>/F_NN.{top,slabz,slabx,sidez,sidex,sidezc,sidexc,above}.pP.png` | furniture boxes (mount `box`): the top face as a rectangle over the footprint (32 texels per cell, row 0 at the +z edge); per side, straightened (`rows` high), its slab, its legs, and its legs for the copy on the opposite plane; what stands on top; `sprites.json` frames carry `box` {`centre`, `half`, `height_px`, `inset` (x, z: legs under the top's overhang), `rows`, `above` (its base point)}. Frames the profile marks shadowless are baked without their drawn shadow |
| `ui/font.png` | the 8×8 UI font, glyphs '!'..'z' in a row, white on transparent (from DOS `MAIN.EXE` or the Amiga main program, also found in a sibling `amiga-prog-*` directory) |
| `audio/` | prerendered FLAC (docs/sound.md): `music/<id>.flac` (stereo 16-bit, 48 kHz), `sfx/<id>.flac` (mono, the source's own rate and depth), `audio.json` listing each clip's rate, frames, loop start and provenance. Shadowlands: the title music and the 33 sampled effects (21 samples, 12 pitch variants) from the Amiga main program, also found in a sibling `amiga-prog-*`, so DOS bakes get them too. Shadoworlds: the Amiga version's intro music and effects when `sw-amiga-prog-*` sits next to the source, otherwise the 15 Sound Blaster effects (ids = `M.BLK` 5 entry numbers). A sample stored under several effect numbers is written once; `audio/` is rebuilt from scratch on every bake. |
| `sprites.json` | per type: `facing_map` (direction → image set), per image set and frame `x_off`, `y_off`, `w`, `h` (null = no image), `flat` {edge, h, top_px} for straightened frames, `scripts` for monsters |
| `objects/NN.json` | per-level object lists: `archetype` and `mount` (what the object is to the engine, from the game profile; see design.md), retail type name/id (provenance only), inactive, x/y (cells, fractional), frame, rotated, on, flags, id, contents, `outputs` (gate indices), `params` (type-specific), plus `raw` hex |
| `logic/NN.json` | puzzle gates: inputs (object index, id, reset delay), all/any, revert, target (object index, id), action, delays |
| `text.json` | 94 in-game messages by id, as lists of lines |
| `bake.json` | `format`, `game`, importer version, source, counts (`levels` is the number of `levels/NN.json`) |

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
