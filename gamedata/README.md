# gamedata: your copy of the original games

Lighterlands needs the original game data, which isn't included (bring your own). Put it here,
under the names below. On startup the game (`lighterlands`; `cargo play` from source) and the
level viewer (`ll-editor`; `cargo sl`, `cargo sw`) bake it into `assets/baked/<game>/` beside
this folder, and bake again whenever these files or the importer change.
`ll-import bake [--force]` (`cargo import bake` from source) does the same without starting
anything.

Any subset will do: one platform per game is enough. Where several are present, each piece is
taken from the preferred one, **Amiga, then Atari ST, then DOS**, and a piece one copy lacks
comes from another (the Amiga data disks don't hold the party's sprites, so they come from DOS
when it's there). `bake.json` lists which copy each piece came from.

Everything in this directory except this file is ignored by git. Never commit game data.

## Layout

```
gamedata/
  shadowlands/
    amiga/disk1.adf     program disk  (plain 901,120-byte ADF)
    amiga/disk2.adf     data disk
    atari/disk1.st      program disk  (raw .st; not read yet)
    atari/disk2.st      data disk
    dos/                the DOS game's files: MAIN.EXE, GRA/, TYPES/, TUNE.CAL …
  shadoworlds/
    amiga/disk1.adf     program disk
    amiga/disk2.adf     data disk
    dos/                SW.EXE, G.BLK, I.BLK, M.BLK, T.BLK
```

What each copy brings:

| Copy | Brings |
|---|---|
| Amiga program disk | music and sound effects, the UI font |
| Amiga or Atari ST data disk | the game: levels, graphics, objects, puzzles, texts |
| DOS | the game too, plus the party's sprites and the UI font; no usable sound yet |

The Amiga data disk is the most complete source. An Amiga program disk alone doesn't make a
bake; it needs a data disk or DOS next to it.

## Getting the files

- **Disk images:** dumps are often named like `Shadowlands (1992)(Domark)(Disk 1 of 2).adf`;
  rename them to `disk1`/`disk2`. Cracked releases work; their data is the same.
- **Shadoworlds, DOS:** GOG sells it as a DOS CD. Unpack its files with
  `ll-import unpack-gog setup_shadoworlds_*.exe gamedata/shadoworlds/dos`
  (`cargo import unpack-gog …` from source)
  (a CD image, `.img`/`.iso`, works too).

## Known dumps

The bake checks each copy against known dumps and warns about the rest:

| Copy | Verdict |
|---|---|
| Shadowlands Amiga SKR disks 1 and 2 | good (the data disk is the pristine set) |
| Shadowlands Amiga VF disk 1 (also with AGA patches) | good |
| Shadowlands Amiga VF disk 2 | **avoid:** it holds a played game's state (doors toggled, items gone) |
| Shadowlands Atari ST Cynix disk 2 | good (the same files as the Amiga SKR data disk) |
| Shadowlands Atari ST Elite disk 2 | **bad dump:** damaged near the end of the disk |
| Shadowlands DOS | good |
| Shadoworlds Amiga M5 disks 1 and 2 (uncracked) | good |
| Shadoworlds DOS CD (GOG) | good |
