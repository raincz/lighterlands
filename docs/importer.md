# Asset pipeline

Lighterlands never ships original game data. The user puts their own copy into `gamedata/`, and the engine reads only the importer's output.

```
gamedata/<game>/ ──(bake, automatic)──▶ assets/baked/<game>/…   (RGBA PNG, JSON, FLAC)
```
`<game>` is `shadowlands` or `shadoworlds`. Both games run in the same engine; everything that tells them apart stays in the importer (see design.md).

## The automated bake (`ll_import::pipeline`)
- **Input:** `gamedata/<game>/` under fixed names (`amiga/disk1.adf`, `amiga/disk2.adf`, `atari/disk2.st`, `dos/…`); `gamedata/README.md` is the user-facing description. Any subset will do.
- **Reading:** each medium is read in memory into decoded files (`media.rs`: ADF, ST data disk, DOS directory), checked against what its name says (program or data disk, which game) and against known dumps (`media::known_dump`: good, flawed, or unknown → a warning).
- **Composing:** the game profile (`games/`) takes each piece from the preferred medium that has it, Amiga, then Atari ST, then DOS: the data files from the first data medium; a type's module from the first that has it (the party's only on DOS); the UI font and the sound from the Amiga program, else DOS. `bake.json` → `sources` records each piece's medium.
- **Freshness:** `bake.json` → `fingerprint` hashes the bake format, the importer's and `ll-formats`' source code (`LL_IMPORTER_HASH`, made by `build.rs`), the tracker renderer and every input file. The viewer and the simulation tests call `ensure_baked` first and rebake on any mismatch; a touched but unchanged file doesn't count.
- **Where:** `gamedata/` and `assets/baked/` are looked up in the working directory when it has a `gamedata/` (a source checkout), else beside the running executable when that has one (a release folder started from anywhere), else the working directory (`pipeline::data_root`; the game, the viewer and `ll-import bake` alike).
- **Writing:** into `assets/baked/<game>.new/`, swapped in only when complete, so nothing stale survives and a failed bake keeps the old one.
- A full bake of both games takes about 2 s (release build). The importer is compiled optimised in debug builds too, so tests and debug viewers don't crawl.

```
cargo sl                                   # bakes or updates Shadowlands if needed, then opens it
cargo import bake [--game sl|sw] [--force] [--tracker builtin] [--gamedata DIR] [--out DIR]
cargo import unpack-gog setup_shadoworlds_*.exe gamedata/shadoworlds/dos
cargo import extract --out assets/extract <INPUT>...   # exploration: each medium's decoded files + manifest.json
```
(`cargo import` is an alias for `cargo run --release -p ll-import --`; see `.cargo/config.toml`.)

## Crates
- `crates/ll-formats`: pure decoding library working on byte slices, with no filesystem access. It is meant to compile for wasm too, so a web build can import the user's files in the browser.
  - `ice`: Pack-Ice
  - `bytekiller`
  - `amiga`: DOS2 data disk, program-disk loader map
  - `st`: palettes, interleaved planes
  - `cdimage`: ISO 9660 in a raw (2,352-byte) or cooked (2,048-byte) CD image
  - `blk`: Shadoworlds `.BLK` archives
- `crates/ll-import`: library (`pipeline`, `media`, `games`, `bake`, `audio`) and CLI.
  - `gog.rs`: GOG offline installers, read in process (Inno Setup through `innospect`, then GOG's hashed, split, zlib file parts with their MD5 checks). No `innoextract` needed.
  - `games/`: one profile per game. A profile composes the raw pieces from the media available and maps each retail type to an engine archetype, mount and record layout. `bake.rs` is shared.

## Exploration extract (`ll-import extract`)
- Writes one directory per **medium** (any `.adf`, `.st` data disk, DOS directory, GOG installer or CD image). A medium's id is derived from content, so two dumps of the same release land in the same id and duplicates are reported:
  - `amiga-prog-<sha8 of main program>`: `title.bin` (the title picture: the loader's 32,128-byte read, sources.md), `main.bin`
  - `amiga-data-<sha8 of file table + live contents>`: the 85 DOS2 files
  - `sw-amiga-prog-…`, `sw-amiga-data-…` (Shadoworlds Amiga): the same, told apart by the `talien2.obj` type module (`ll_formats::amiga::is_shadoworlds`).
  - `dos-<sha8 of MAIN.EXE>`: the whole install tree, upper-case paths
  - `sw-dos-<sha8 of SW.EXE>` (Shadoworlds): `SW.EXE` and every non-empty `.BLK` entry as `<archive>/NN.bin` (`G.BLK` entry 14 → `G/14.bin`). Accepted inputs are the GOG installer, its CD image (`.img`/`.iso`/`.bin`) or a directory holding `SW.EXE` and the archives.
- Files are written **decompressed** when the codec is known: `pack-ice`, `bytekiller`, otherwise `raw`.
- `manifest.json` records, per source: game, input path and SHA-256, and per file: codec, stored and unpacked size, SHA-256. Each extract merges into an existing manifest; a source extracted again replaces its entry.

Content ids of the dumps in `reference/`:

| id | what |
|---|---|
| `amiga-prog-4c42ea3d` | SKR program (revision A) |
| `amiga-prog-b1df4d90` | VF program (revision B) |
| `amiga-prog-0d3340e0` | VF + AGA patches |
| `amiga-data-47589f96` | SKR data disk |
| `amiga-data-92d93cce` | VF data disk |
| `dos-781cdbb1` | DOS |
| `sw-dos-5c7f8342` | Shadoworlds, DOS (Ziggurat Interactive's modern composite, sold on GOG) |
| `sw-amiga-prog-c560ce7c` | Shadoworlds Amiga program (M5 original) |
| `sw-amiga-data-39bf8b2b` | Shadoworlds Amiga data disk |

## Bake output (`assets/baked/<game>/`, format 43)

| Path | Content |
|---|---|
| `tiles/floor/NN.pP.lL.png` | floor diamonds, 32×16 RGBA; P = palette (only pairs some level uses), L = 0 source colours, 1–3 the game's light-remap copies: dark, dim, full (the profile's `light_luts`, each game its own since format 40; party.md, Light, Drawing). Together they reproduce retail's three cell looks exactly, with no palette |
| `tiles/wall/NN.pP.lL.png` | wall faces, **unsheared** to 16×32 (entries 62–63: 16×47), same P/L scheme |
| `levels/NN.json` | 14 levels: `palette`, width, height, `floor_ids`/`wall_ids` slot tables, `extra`, per-cell arrays `floor` (floor slot, or −1: outside the level or sky; engine.md), `north`, `west` (wall slot or −1), `sky` (the background image) on levels with sky cells, `ground` (the endless ground around the level) where the game has one, `daylight` (outdoors: the day phase sets the base light; the profile's rule: Shadowlands palette 1, Shadoworlds word `+0x24` ≠ 0 except level index 4) |
| `tiles/sky/NN.pP.png` | a sky floor tile (the profile's `sky_floor_tiles`) at full light, as a seamless rectangle: Shadoworlds' sky |
| `tiles/beyond.pP.png` | Shadowlands' beyond tile (levels.md) in each level palette, source colours, seamless: its `ground` |
| `tiles/ground/NN.pP.png` | a level's beyond floor tile (Shadoworlds) at full light, seamless: its `ground` |
| `sprites/<type>/F_NN.pP.png` | object sprite frames per type, facing F, frame NN, RGBA, per level palette. Every frame of set F is read at module pixel data + bank(F) + the frame's offset, past the banks too (objects.md, Type modules) |
| `sprites/<type>/F_NN.mM.pP.png` | the party's sprite (the profile's `member_looks`: Shadowlands' `tplayer`) once more per member look M, colour 15 remapped to the member's colour (11 + M) before the palette, as retail's per-member blitters do (objects.md, The party's sprite); sprites.json gives the type `member_looks` (4). Bake format 39 The same type's `turn_sets` in sprites.json (format 42): its fixed poses that come one set per quarter, north, east, south, west (Shadowlands: the swing from frame 12, 4 a quarter; the cast's end from 67, 1; the bow from 73, 3; the punch from 86, 4), which the renderer turns with the view. |
| `sprites/<type>/icon_NN.png` | inventory icons of carryable types (module `+0x04`; objects.md, Inventory icons): 16×16 RGBA, colour 0 transparent, in the inventory screen's palette (`PALETTES.DAT` entry 4, the profile's `inventory_palette`), NN counting from the module's first icon. Read from the Amiga or DOS modules alike |
| `sprites/<type>/F_NN.flat.pP.png` | wall-type frames straightened (column shift undoing the 2:1 slant) |
| `sprites/tstairs/F_NN.{ramp,entry,side}.pP.png` | tall stairs split into a 3D wedge: the ramp (original projection, masked), the doorway and the side triangle (straightened) |
| `sprites/{fountain,altar}/F_NN.floor.pP.png`, `sprites/altar/F_NN.float.pP.png` | the part of the frame lying on the floor (fountain basin, altar shadow) and the floating fire bowl |
| `sprites/<type>/F_NN.post.pP.png`, `profile.pP.png` | railings (mount `rail`): the posts, and the pipe's cross-section (1 texel wide); `sprites.json` frames carry `rail` {`height_px`, `shadow` offset, `tube_px`, `runs` (pipe centre lines), `posts` boxes with foot points and `at`, their place on the rail lines} |
| `sprites/<type>/F_NN.{top,slabz,slabx,sidez,sidex,sidezc,sidexc,above}.pP.png` | furniture boxes (mount `box`): the top face as a rectangle over the footprint (32 texels per cell, row 0 at the +z edge); per side, straightened (`rows` high), its slab, its legs, and its legs for the copy on the opposite plane; what stands on top; `sprites.json` frames carry `box` {`centre`, `half`, `height_px`, `inset` (x, z: legs under the top's overhang), `rows`, `above` (its base point)}. Frames the profile marks shadowless are baked without their drawn shadow |
| `ui/font.png` | the 8×8 UI font, glyphs '!'..'z' in a row, white on transparent (from the Amiga main program or DOS `MAIN.EXE`/`SW.EXE`) |
| `ui/panel.json` | the main screen's per-member panel ([ui.md](ui.md)), only when the source has its art (Shadowlands: the Amiga SKR program; absent for Shadoworlds and for DOS-only sources, and then the game keeps its stand-in panel). `size` [48, 60]; `members` (4); `palettes` (the level palettes the pieces are baked in); `images`: file-name templates per piece (`{m}` member 0–3, `{p}` palette): `body` (the figure), `lit` (the figure fully lit), `dead` (skull), `away` (away emblem), `face` (member m's face), `light` (16×6 flame), `badge_taken`, `badge_dealt`, `pointer_sword`, `pointer_hand`; `parts`: per lit part `name`, `file`, `x`, `y`, `w`, `h` (an overlay with alpha, drawn over the leader's figure); `buttons`: per panel button 0–6 `zone` [x, y, w, h] (first match wins), `part`, `highlight_bit`, `action`, `cursor_mode`, `lit_while_held`, and the alternative actions (`after_attack_with_hand_item`, `after_attack_with_edible_hand_item`); `name`, `hand_icon`, `light_icon`, `hp_bar`, `damage_taken`/`damage_dealt` (`badge` and `text` positions, `max`, `zero_skip`), `pointer` (`idle`, `target`, `hotspot`); `colours` per palette: `member` (4 RGB), `number`, `clear`; `font` (`file`, `first`, `count`, `cell`, `advance`); `layouts` (`bottom_row`, `corners`: four panel origins each) and `screen` [320, 200] |
| `ui/panel/NAME[.mM].pP.png` | the panel's pieces as RGBA: full-size pictures per member tint M and palette P (opaque), parts, flame, badges and pointers per palette (alpha) |
| `ui/font_small.png` | the panel's small font (names, numbers, messages, and every text of our UI): characters ' '..'^' in 8×6 cells, white on transparent, advance 6 (every glyph's advance byte is 0, which retail reads as 6) |
| `ui/message.json` | the box a sign's message shows in ([ui.md](ui.md), Messages), when the game's is traced (Shadowlands; not Shadoworlds): `colours` per level palette the levels use, each `face` (index 10), `ink` (7), `light` (6: top and left lines), `bottom` (5), `right` (4) and `dark` (7: the whole box when the sign's cell is dark) as RGB; `font` (`file`, `first`, `count`, `cell`, `advance`) when the source has the small font. The layout rules are the client's (`ll_render::ui`, retail's `$1CD0`) |
| `ui/inventory.json` | the retail inventory screen's art and layout ([ui.md](ui.md), Inventory screen), only when the source has it (Shadowlands: the Amiga SKR program; absent for Shadoworlds and DOS-only sources). Positions are pixels of the 320×200 retail screen, `[x, y]` or zones `[x, y, w, h]`. `screen`; `palette` (the `PALETTES.DAT` entry, 4) and `palette_rgb` (its 16 colours); `images`: per piece `file`, `w`, `h`: `background` (the full screen, opaque), `slot_frame`, `slot_frame_portrait`, `ring_forward`, `ring_back` and their `_lit` forms (16×6), `force`, `force_fill`, `force_drain` (the scales, 32×16: level, recharging the hand item, draining it into FORCE), `sleep`, `sleep_asleep`, `disk`, `mouth`, `mouth_eating`, `formation_marker_1`–`_4`; `slot_size`, `hand`, `pack` (slots 1–15), `container` (6 boxes); `portraits` (4 × `zone`, `hand`, `shield`, `ring` (2), `name`, `frame`); `buttons` (`name`: force, sleep, mouth, disk; `at`, `zone`, `images` by state); `text` (item name and weight, total weight, stats with `values_at`, bar labels, member name, save/load, presets: `at`, `colour`); `bars` (food, water, force: `at`, `h`, `colour`, `low_below`); `formation` (`grids`, `cell`, `cells`, `presets`, `preset_size`); `regions`: rectangles of `background` worth reusing (`crest`, `header`, the rope tiles `rope_v` 2×6 and `rope_h` 6×2, the panes, `formation_grids`, `portrait_strip`); `colours`: named RGB lists (`label`, `value`, `value_low`, `value_high`, `item_name`, `weight`, `bar_food`, `bar_water`, `bar_force`, `bar_low`, `member` (4), `clear`) |
| `ui/inventory/NAME.png` | its pieces as RGBA in the inventory palette: `background.png` opaque, the others colour 0 transparent |
| `ui/title.png` | the title picture (format 43), opaque RGBA at its native 320×200 in the palette of its own header, from the Amiga program disk, else DOS (Shadowlands `TITLE.CRU`, Shadoworlds `I.BLK` 6); absent when the source has neither. No aspect correction in the file: show it at an integer scale with square pixels, like the rest of the UI. The Amiga (PAL) showed it as 200 of its 256 lores lines, pixels within 7 % of square and black above and below, so no vertical stretch is called for (a 4:3 stretch by 1.2 would be the ST's or DOS's look). The game shows it behind its main menu (engine.md, lighterlands) |
| `audio/` | prerendered FLAC (docs/sound.md): `music/<id>.flac` (stereo 16-bit, 48 kHz), `sfx/<id>.flac` (mono, the source's own rate and depth), `audio.json` listing each clip's rate, frames, loop start and provenance. Shadowlands: the title music and the 33 sampled effects (21 samples, 12 pitch variants) from the Amiga program disk. Shadoworlds: the Amiga version's intro music and effects, otherwise DOS's 15 Sound Blaster effects (ids = `M.BLK` 5 entry numbers). A sample stored under several effect numbers is written once; `audio/` is rebuilt from scratch on every bake. Each file's STREAMINFO says min block = max block, as libFLAC writes a fixed-blocksize stream (flacenc counted the short last block; Symphonia then refused the files: sound.md, Playback). |
| `types.json` | per type name: `archetype` (the profile's label) and `behaviour`, the world behaviour components the engine runs (`ll_sim::behaviour`): `motion` (`toggle`, `slide` with its position `path` per direction and phase, `pair`, `fade`; `lift`; `swing`), `gate_input`, `pressed_frame`, `removes_wall`, `transport`, `cycle` {`len`, `period`, `when_lit`, `stop_phase`, `below_frame`}, `light` {`intensity`}, `never_drawn`, `show_keeps_undrawn`, `secret`, `monster`, `solid` (module class bit 15), `trigger` (stairs, exits, pits, plates, teleporters), `touch` (what a trigger does to what touches it: `drop` pits, `send` teleporters, `weigh` plates), `pit_proof` / `teleport_proof` (module `+0x27` bits 3 / 1, or wall-mounted: those scans pass it by), `defers_hide` (module `+0x27` bit 2: a gate hide waits one tick), `sentient` (module `+0x27` bit 5: retail's creature bit; a party bump alerts it), `pursuit_speedup` (monsters, module `+0x36` bit 4), `attacks` (monsters' ranged attacks, module `+0x37` bits 0–2: `single` fireball, `strike`, `volley` of three), `missile` (the type the monster attacks spawn, the profile's `fireball`: Shadowlands type `$11` `tfireb`; flies until blocked, then bursts), `arrow` (the type a party bow shoots, the profile's `arrow`: Shadowlands type 28 `tmissile`; flies until blocked and hurts what it hits), `spell_effect` (what a spell's object does, from the profile's `spell_effects`: Shadowlands `tfireb` fireball, `twaterb` waterball, `freeze`, `mine`, `tlightin` lightning, `tpcloud` poison_cloud, `tunlock` unlock, `tnonmat` undead_bolt; format 37), and for monsters of a game with spells `undead` (module `+0x36` bit 5), `freeze_proof` (`+0x37` bit 7) and `ward` (`+0x25` bits 1 / 7: `half`, `quarter`, both `full`; none in Shadowlands; format 37), `creature` (drawn facing relative to the view), `item` for carryable types (module class bit 8: `kind` from the profile's `item_kind`, `plain` when it names none; `melee` [min, max] for melee weapons, class bit 0 with module `+0x28`/`+0x2A`; `no_condition`, module `+0x36` bit 0), `uses` (what an item used on it does: `key` locks, `coins` slots, `water` fountains, `altar`), `approach` (how far in front of its wall a member stands: `$C0` for fountains and altars); per type `weight`, the module's `+0x26` (what level setup writes into its records and a new object of the type weighs); and per monster type with attacks, `fires`: the missile type's name, and per bow type (item kind `bow`) the arrow type's. Defaults per archetype in `games::behaviour`; a profile departs per type (Shadoworlds' force fields fade). Per carryable type, `icon`: `images` (how many `icon_NN.png`) and `cases`, tested in order, the first that holds giving the icon: `when` (absent: always) is `lit`, `spent` (charges 1), `unreadable` (the spell's minimum magic level above the holder's), `open_in_shown_hand` or `open_in_any_hand` (the inventory shown and the item in the hand of the member it shows, or of any member); `icon` is an index, `{"frame": {"mask": m, "wrap": w}}` (the record frame, `& m`, or less `w` from `w` on) or `{"spell": [...]}` (the icon per spell id, the profile's `spell_icons`, from the program's table). The importer reads the rule from the module's handler code (`ll_formats::module::icons`); an index past `images` means no icon (the engine draws the world sprite). Format 30 added `icon`. Format 28 added `item`, `uses`, `approach` and `weight` (Shadoworlds' item kinds follow Shadowlands' for the shared type slots 0–61, unchecked); format 29 the `arrow` component and the bows' `fires` (Shadoworlds' type 28 is taken as its arrow too, unchecked) Also `sound`: the `ll_sim::sound::Sound` event the type's own action plays (per archetype: doors, levers, bricks, locks, slots, plates, exits, teleporters, secret walls), and for monsters `sounds`: `blow`, `alert`, `hurt`, `death` effect ids from module `+0x38..3B` (`$FF` left out; format 41). |
| `sprites.json` | per type: `facing_map` (direction → image set), per image set and frame `x_off`, `y_off`, `w`, `h` (null = no image), `flat` {edge, h, top_px} for straightened frames, `lies_flat` for frames drawn on the floor (low stairs), `fixed` for poses past the module's direction banks (format 32: each image set reads frame `offset` + its facing's bank, as retail's draw `$D76E` does, so such a pose is right only in the set its script picks, e.g. tplayer's swing in set 7; the renderer doesn't turn it with the view), `scripts` (the whole offset table: 7 for monsters, 20 for the party) for monsters and the party |
| `objects/NN.json` | per-level object lists: `archetype` and `mount` (what the object is to the engine, from the game profile; see design.md), retail type name/id (provenance only), inactive, x/y (cells, fractional), frame, rotated, on, flags, id, contents, `contents` (a chest's or book's contents: indices into the same list; the simulation reads them from format 28), `outputs` (gate indices), `params` (type-specific; monsters' include `attack`, `defence`, `damage_class` (`+0x23`), `carries` (the carried item's index), `avoid_pits`, `avoid_teleporters`, `avoid_plates` from record `+0x14` bits 1 and 4 and `+0x07` bit 1, the AI fields `period`/`countdown` (`+0x10`/`+0x11`), `counter` (`+0x28`), `scan` (`+0x2A`), `sight` (`+0x2C`), `scan_nibble`/`aggression` (`+0x25`), `light_bound`/`wants_light`/`ranged` (`+0x07` bits 5/2/7)), `carried` (state `+0x14` bit 0: carried by a creature or inside a container), scrolls' `spell` (`+0x29`, in `params` with `charges`/`max`; format 30), `glow` for light emitters (module class bit 2: `intensity` from `+0x23`, or `+0x2D` for creatures; `mark` 1 dim / 2 bright for a one-cell light, record `+0x07` bit 3 with `+0x15` bit 1; 0 spreads), plus `raw` hex |
| `logic/NN.json` | puzzle gates: inputs (object index, id, reset delay), all/any, revert, target (object index, id), action, delays |
| `text.json` | 94 in-game messages by id, as lists of lines |
| `bake.json` | `format`, `game`, importer version, `fingerprint`, `sources` (piece → medium id), counts (`levels` is the number of `levels/NN.json`), `start_level` (the level a new game starts on, 1-based) |

Known gaps:
- The original picks the variant per cell from map flag bits 0–1 (dark, dim, full; party.md); all are baked.
- On Amiga the party sprites (`tplayer`) are in the main program and aren't extracted yet; they come from DOS (`TPLAYER.OVR`, Shadoworlds `T.BLK` 0), so a bake without DOS has no party sprites.

## Tests
- `ll-formats` cross-checks decoders against `reference/` (the exploration archive, not in git); those tests skip when the files are absent.
- `ll-sim`'s tests run the simulation over each game's bake, made or updated from `gamedata/` first through the same pipeline; they skip a game without data.

## Conventions

### No palettes past the importer (decided 2026-12-03)
All baked image assets are **RGBA8**. Palette indices exist only inside the importer, as an intermediate step. Index 0 → transparent wherever the original treats it as a mask; this is per asset class and decided as each format is understood.

Consequences, based on what `PALETTES.DAT` contains:
- It holds **5 real palettes** (entries 5–15 are zero). They are not brightness ramps.
  - Palettes 0–4 differ mainly in colours 1–3, 9 and 14–15. Colours 4–8 and 10–13 are shared.
  - So these look like **per-area recolours** of the same tile art. Character and sprite colours stay put.
- The baker therefore emits one RGBA variant of each affected tile set per palette that the game actually pairs with it. Each level names its palette in `llist.obj` +36 (levels.md).
- Palette-driven effects (fades, flashes, any colour cycling) are reimplemented as shader effects on RGBA, not as palette swaps.

## Decided: `gamedata/` is the input, `reference/` the archive (2026-12-04)
- **`gamedata/`** is authoritative: one chosen copy per platform, fixed names, a README. Preference Amiga > Atari ST > DOS.
- **`reference/`** keeps every dump and crack variant for exploration (`ll-import extract`), and for checking when one copy seems to lack something. Pixel-exact reproduction is not a goal.

## Decided: real lighting, not the original's light levels
The original has no separately shaded art: every tile is stored once and shown through three colour-index remap tables (the `l1`–`l3` variants). The reimplementation uses **real lighting** instead:
- light sources come from object data (torch fuel and light value, lit flags, light spells)
- occlusion comes from wall edges
- falloff is a bright core with a softer, dim outer tail, not a hard-edged ball

Because the art only looks right after remapping, the engine uses **variant `l3` (full light)** as the base colour and darkens it with its own light model. `l1`/`l2` remain in the bake for reference.
