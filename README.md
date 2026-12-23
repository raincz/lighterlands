# Lighterlands

A reimplementation of **Shadowlands** (Teque London / Domark, 1992), the isometric party
dungeon crawler for the Amiga, Atari ST and DOS, written from scratch in Rust with a modern
renderer. The goal is not an emulation but the game "rewritten and improved": the original
rules, levels and art, reverse-engineered in detail, but played without the hassle and with
the frustrations of the original game fixed.

Its sequel **Shadoworlds** (1993) runs on the same engine and is supported, even though it
is a mere shadow of the original game's capabilities, with clearly way more ambition than
was ultimately shipped. It ended up being a mostly linear walk through a space-themed
semi-dungeon with some of the key mechanics that may have been planned clearly absent
(tech vs. magick), and turning into a straightforward hack&slash mini shooter. But given
the similarity between the original engines, its support is a relatively cheap addon.

> **Status: fully playable, playtesting in progress.** Both games can be played from the
> intro to the ending: Shadowlands with its quick-start party, Shadoworlds with its Default
> Squad, with saving and loading, sound and music. Not there yet: character creation, and
> the rebalancing of the original's numbers. Expect bugs, and please report them, with the
> version shown in the lower left corner of the menus.

*DISCLAIMER*: Built with heavy use of AI (Claude, several models)

## Why make this?

The game counts among the legends of the CRPG genre with its own rulebook rather than
riding a licensed IP, and received very good reviews at the time of release. Yet its
technical parameters fall short even by 1992 standards, its UX remains one of the most frustrating
concepts from the era, and it is generally marred by bugs and illogical decisions that make
people try their hardest and then quit in despair without ever getting to the end. Even the
native DOS port done by the original creators is more of a trap, as its own bugs and deviations
from the Amiga/Atari versions make it practically impossible to complete.

This makes it a perfect candidate for a proper rewrite, not just a port. The goal of this
project is to make it playable end-to-end without expending all of your patience. Ultimately,
key things to fix are (but not limited to):
* Full 3D conversion, rather than isometric faux-3D
* Proper dynamic lighting and shadows as opposed to palette swaps
* Real maze pathfinding
* Cleaning up the clunky action UX and handling
* Reduction of inventory micromanagement
* ...

All of this aims to be done without fundamentally altering the game's spirit and difficulty,
while making it enjoyable to face the difficulty with dignity, and defeat the Overlord, or
as the original data calls him - Lyncher.

![Shadowlands: the party in a torchlit dungeon](docs/media/shadowlands_screen.png)

![Shadoworlds: the Default Squad on the station](docs/media/shadoworlds_screen.png)

## You need the original game

Lighterlands contains **no game data**. It needs your copy of Shadowlands (Amiga, Atari ST
or DOS; one is enough) and reads everything from it on first start: levels, graphics, the
UI art, texts and sound. Put your copy into the `gamedata/` folder as it is (disk images,
the DOS game's folder, GOG's installer as downloaded; no renaming or unpacking), as
[gamedata/README.md](gamedata/README.md) describes. The game recognises it and converts
("bakes") it into `assets/baked/` on first start, and again whenever the copies or the
converter change.

Shadoworlds works the same way, from its Amiga disks or its DOS release ([GOG](https://www.gog.com/en/game/shadoworlds): put the installer in `gamedata/` as it is).

## Getting it

### A release

Download the archive for your system from the
[releases page](../../releases): Windows (x86-64), Linux (x86-64) or macOS (one binary for
Apple silicon and Intel). Unpack it anywhere, copy your game files into its `gamedata/`
folder as they are (its README lists the copies it knows), and start `shadowlands` or `shadoworlds`
(or `lighterlands`, which opens Shadowlands; `lighterlands --game sw` for Shadoworlds).

- **macOS:** the binaries aren't signed. If macOS refuses to open them, remove the
  quarantine flag once: `xattr -dr com.apple.quarantine <the unpacked folder>`.
- **Linux:** needs Vulkan (Mesa or the vendor driver) and X11 or Wayland.
- **Windows:** needs a DirectX 12 or Vulkan capable graphics driver.

### From source

You need a stable Rust toolchain ([rustup](https://rustup.rs)).

```sh
git clone <this repository>
cd lighterlands
# put your game files into gamedata/ (see gamedata/README.md), then:
cargo play                      # Shadowlands
cargo play --game sw            # Shadoworlds
cargo play --wizard             # wizard mode: one invulnerable character, development tools
cargo sl                        # the level viewer (editor), Shadowlands
cargo sw                        # the level viewer, Shadoworlds
```

`cargo play --help` lists all options.

## Departures from the original

Lighterlands keeps the original's rules unless they are broken or needlessly frustrating.
Every departure is listed, with the reason and the original behaviour, in
[docs/deviations.md](docs/deviations.md). The most visible ones: one context-sensitive
cursor instead of picking a body part for every action (the body parts are still there),
pathfinding and keyboard walking, inventories shown over the running view instead of a
separate screen, the formation editor in a panel of its own at the bottom of the screen, a
view that zooms, turns and pans with the mouse at the screen's edges, and real lighting
that keeps the original's darkness.

Enhancements that change how the game plays can be switched off in the game menu (Options,
Enhancements), unless supporting both ways would be too complicated; purely visual
improvements are simply made.

## The project

Everything about the original was taken apart before it was rebuilt: file formats, the
level and object data, the monster AI, combat, magic, the puzzle logic and the user
interface, read from the Amiga program and checked in an emulator. That knowledge lives in
[docs/](docs/README.md); each claim cites the code it comes from.

| Crate | What it is |
|---|---|
| `ll-formats` | the original file formats: disks, archives, compression, levels, sprites, sound |
| `ll-import` | the importer: reads `gamedata/`, bakes `assets/baked/` (RGBA images, JSON, FLAC) |
| `ll-sim` | the game world and its rules, independent of the renderer |
| `ll-render` | the wgpu renderer: walls, floors, sprites, lighting, the interface overlays |
| `ll-input` | turning mouse and keys into the world's commands |
| `lighterlands` | the game |
| `ll-launch` | the per-game launchers `shadowlands` and `shadoworlds` (start the game on that game) |
| `ll-editor` | the level viewer, a development tool |

The engine is game-agnostic: everything specific to Shadowlands or Shadoworlds comes from
the importer's per-game profile and the rules data in `crates/ll-sim/rules/`.

Development notes: [docs/engine.md](docs/engine.md) (running the viewer, the simulation
and renderer, known gaps), [docs/design.md](docs/design.md) (principles and direction).
Tests run with `cargo test --workspace`; most of them need the game data and skip
themselves without it.

## Licence

GPL-3.0-or-later, see [LICENSE](LICENSE). This covers the Lighterlands source only.
Shadowlands and Shadoworlds and their data, art, music and names belong to their
respective owners; Lighterlands is an unofficial fan project, not affiliated with or
endorsed by them, and ships none of their material.
