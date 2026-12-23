# gamedata: your copy of the original games

Lighterlands needs the original game data, which isn't included (bring your own). Put your
copies in this folder **as they are**: disk images, the DOS game's folder, GOG's installer.
Don't rename, unpack or convert anything; names don't matter. On startup the game
(`lighterlands`; `cargo play` from source) and the level viewer (`ll-editor`; `cargo sl`,
`cargo sw`) recognise each copy and bake what they need into `assets/baked/<game>/` beside
this folder, and bake again whenever the copies in use change. `ll-import bake [--force]`
(`cargo import bake` from source) does the same without starting anything.

Everything in this directory except this file is ignored by git. Never commit game data.

## What to put here

Each copy goes in this folder as a file or a folder, under any name; a set of disk images may
share a folder of its own (`shadowlands-amiga/disk1.adf`, `disk2.adf`), one level down:

| Copy | As |
|---|---|
| Amiga disks | the `.adf` images, program disk and data disk |
| Atari ST disks | the `.st` images (the data disk is the one used) |
| Shadowlands for DOS | the game's folder (with `MAIN.EXE`, `GRA/`, `TYPES/` …) |
| Shadoworlds for DOS | GOG's offline installer, `setup_shadoworlds_*.exe`, as downloaded (never run it); or its CD image; or a folder with the CD's files |

Any subset will do: one platform per game is enough. Where several are present, each piece is
taken from the preferred one, **Amiga, then Atari ST, then DOS**, and a piece one copy lacks
comes from another (the Amiga data disks don't hold the party's sprites, so they come from DOS
when it's there). `bake.json` lists which copy each piece came from.

| Copy | Brings |
|---|---|
| Amiga program disk | music and sound effects, the UI font |
| Amiga or Atari ST data disk | the game: levels, graphics, objects, puzzles, texts |
| DOS | the game too, plus the party's sprites and the UI font; no usable sound yet |

The Amiga data disk is the most complete source. An Amiga program disk alone doesn't make a
bake; it needs a data disk or DOS next to it.

`ll-import status` (`cargo import status`) tells what this folder holds and what each game
will be baked from.

## Known copies

Only copies Lighterlands knows are used: each is recognised by its contents, whatever it is
called.

| Copy | Verdict |
|---|---|
| Shadowlands Amiga SKR disks 1 and 2 (also sold as Teque disks A and B) | good (the data disk is the pristine set) |
| Shadowlands Amiga VF disk 1 (also with AGA patches) | good |
| Shadowlands Amiga VF disk 2 | **not used:** it holds a played game's state (doors toggled, items gone) |
| Shadowlands Amiga VF one-disk version | **not used:** a repacked layout Lighterlands doesn't read |
| Shadowlands Atari ST Cynix disk 2 | good (the same files as the Amiga SKR data disk) |
| Shadowlands Atari ST Elite disk 2 | **not used:** a bad dump, damaged near the end of the disk |
| Shadowlands Atari ST disk 1 (any) | known, not needed: the data disk holds the game |
| Shadowlands DOS | good |
| Shadoworlds Amiga M5 disks 1 and 2 (also disk 1 with AGA patches) | good |
| Shadoworlds Amiga CDI disk 1 (any) | **not used:** a cracked loader Lighterlands doesn't read; use an original disk 1 |
| Shadoworlds Amiga CDI disk 2 | used, with a warning: its data differs from the original's, and play hasn't been checked on it |
| Shadoworlds DOS: GOG's installer, its CD image or the CD's files | good |

## A copy that isn't known

A copy that is none of these is reported and left alone. To use it anyway, at your own risk,
with it in this folder:

```
ll-import accept "<the copy's path>"        (cargo import accept … from source)
```

Lighterlands reads it with its own readers to tell which game and disk it is, and records it
by its contents in `local-media.toml` here; every bake then warns that it is no known copy.
Delete its entry, or the file, to stop using it.
