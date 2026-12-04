# Shadoworlds (1993)

Game logic compared with Shadowlands (guns, monsters, pods, the hub teleporter, timing): [shadoworlds-mechanics.md](shadoworlds-mechanics.md).

The sci-fi sequel by the same makers runs on the same engine. This file holds only what differs from Shadowlands; every format not named here is the one in the other docs, decoded by the same `ll-formats` code.

## Media
- **Amiga** (Krisalis, "M5"; uncracked original plus CDI cracks): the same disk layouts as Shadowlands' Amiga version. The data disk has 109 files, among them **named type modules** (`talien2.obj`, `tbarrel.obj`, `tbattery.obj`, `tgrenade.obj`, `tlaser.obj`, `tpipes.obj`, `tsoft.obj`, `tstock.obj`, `tstrip.obj`…) and `french`/`german`/`italian`/`spanish.dat` texts. The DOS `SW.EXE` has no type-name table, so these names name both versions' types (`module::SW_TYPE_NAMES`; `T.BLK` holds the same modules by id, 79 of 81 pixel-identical). It bakes like the DOS version (`baked/shadoworlds/sw-amiga-data-*`), with identical output except the source name, `tunlock`/`tnonmat` (frames differ), the party (in the program, as in Shadowlands) and the monster scripts' port differences (monsters.md). Its UI font is at main+0x27D4. Its sound is in sound.md.

GOG ships the DOS CD version inside DOSBox: `setup_shadoworlds_0.9.1_(47187).exe`.
- **Installer:** GOG's own layout inside Inno Setup. The game files are stored under MD5 names, split into zlib parts; the real name and the MD5s ride Inno script hooks. `ll-import` reads it in process (`gog.rs`); the game is `CD/SHADOW.img`.
- **CD image:** a raw Mode 1 image (2,352-byte sectors) holding ISO 9660 (`ll_formats::cdimage`).
  - Its root holds `SW.EXE` and four archives: `G.BLK`, `I.BLK`, `M.BLK` and `T.BLK`.
  - The `WORLDS*` directories hold identical copies, nested (a mastering quirk).
- **`.BLK` archive** (`ll_formats::blk`):
  - a table of little-endian u32 offsets, the first of which is the table's own length;
  - each entry runs to the next offset;
  - the last entry is empty;
  - entries may be Pack-Ice packed.
- **Source id:** `sw-dos-<sha8 of SW.EXE>`; the GOG copy is `sw-dos-5c7f8342`.

## `G.BLK`: the game data
Most entries are Shadowlands files under another name, in the same format:

| Entry | Shadowlands equivalent | Notes |
|---|---|---|
| 0 | ? | Pack-Ice, 22,754 bytes unpacked; structured, not an image at 320 px; open |
| 1 | `palettes.dat` | 512 bytes, 5 real palettes |
| 2 | `sprites.pak` (object lists) | 12 levels with 112, 122, 159, 91, 166, 71, 36, 43, 41, 14, 33 and 45 objects; chunk 12 (level 13) has a count of 0 and no stream |
| 3 | `express.pak` (puzzle logic) | 4,096 bytes; every gate target names an object of its level |
| 4 | `PFACES` | the four party portraits, 48×54 each, ST planar (5,184 bytes); palette open, as in Shadowlands |
| 5 | ? | 13,942 bytes; planar image data in blocks about 64 px wide (frames?); layout open |
| 6–10 | `text.dat` | one per language: 6 English, 7 French, then three more (German, Italian, Spanish presumably); 26 messages each |
| 11 | `names.dat` | 512 bytes |
| 12 | `INVENT3.PAK` | the in-game interface screen: ByteKiller-packed (a length word, then the stream), 32,000 bytes unpacked, a 320×200 ST screen without header. Four character panels with stat bars, a side panel with two diamond grids marked B1 and B2 |
| 13 | `llist.obj` (level table) | 14 records: 12 levels, then two all-zero ones |
| 14–27 | `mmap001`–`mmap014` | Pack-Ice |
| 28, 29 | `floorsc.huf`, `wallsc.huf` | |
| 30 | ? | 49,152 bytes, starts with the `fe db` header (see `I.BLK`) |
| 31 | ? | 18,692 bytes; structured; open |

**Maps: fixed row stride.** A map's rows are stored 64 cells apart whatever the level's width, so narrower levels pad their rows: levels 3 (53×50), 5 (51×64), 9 (18×64) and 11 (34×30). Every Shadowlands level is 64 wide, so this never showed there. `level::Map::parse` handles it (`MAP_STRIDE`).

**Level graph** (transports, from the bake):
- level 1 → 2, 12;
- level 4 is the hub: it leads to 3, 5, 7, 8 and 10;
- level 11 has no way out (the ending?);
- every populated level is reachable from level 1.

**Level order is not the index order.**
- **Level 12 is where the game starts** (seen in gameplay videos): a tutorial corridor with buttons and hints on the game's mechanics, ending in an "elevator", a teleporter to level 1 at (50, 22). It has the weakest monsters in the game (15 HP).
- Level 11 holds the game's only type 80 (999 HP), with five type 79 (999 HP), so it is the likely finale.
- Levels hold 14–166 objects, against 76–236 in Shadowlands.

## Other archives
- **`I.BLK`:** full screens and more.
  - 0: a 20-byte string `a1+N51+N51+AA1+N60-` (a setup or protection code?).
  - 2, 3, 6: 32,128 bytes unpacked, the title format (a 128-byte header with the palette at +4, then a 320×200 screen): the Teque London logo, the credits (designed by Dean Lester, coded by Barry Costas, graphics by Mark Anthony, music and sound by Matt Furniss, PC code by Bill Caunt), and the title screen.
  - 1, 4 (and `G.BLK` 30): start with `fe db`, then words that look like a count and a size (1: 20, 400; 4: 91, 1100; G30: 50, 1300). A container of its own, perhaps sprite or animation banks (the intro or ending?); open.
  - 5: 41,602 bytes, structured; open.
- **`M.BLK`:** not packed; music, FM and sampled effects, drivers (sound.md).
- **`T.BLK`:** the object type modules, one per type id, by index.
  - 82 of 83 parse with `ll_formats::module::parse`; the last entry is empty.
  - Slot 0 (the party) is a module here; in Shadowlands it sits in the main program.
- **`SW.EXE`:**
  - It holds the party texts (HACKER, SOLDIER, SCOUT, MERC and their bios).
  - It has **no type-name table** (Shadowlands' DOS `MAIN.EXE` has one); the bake names types from the Amiga program's table (`module::SW_TYPE_NAMES`).
  - **UI font** at 0x10BA8: glyphs '!'..'z', 8×8, 1 bit per pixel, laid out like Shadowlands' (DOS `MAIN.EXE` 0x11108), with its own squarer sci-fi typeface. Baked to `ui/font.png`.

## The game as released
From gameplay videos and reviews (the user's research; walkthroughs are scarce):
- The party (hacker, soldier, scout, mercenary) starts with no equipment, on level 12. A sword and a battery wait in a chest there.
- No spells: the magic stat is replaced by a tech stat, but no tech abilities seem to use it, as if they were planned and never made. The unplaced effect types (energy balls, electric arcs, a fire column, gas) may be their remains.
- Character progression exists in the code: combat XP and level-ups, with steeper thresholds. Only the tech (magic) level can't rise (shadoworlds-mechanics.md).
- Generally seen as a diluted Shadowlands. A faithful reimplementation will need design additions to be fun (design.md).

## Types
Shadoworlds keeps Shadowlands' first 62 type slots and adds 20 (62–81).

**Class flags** (module +0x24) mostly agree with Shadowlands. Where a slot's class and use match, the profile (`ll-import/src/games/shadoworlds.rs`) takes its archetype and record layout from Shadowlands. Those slots are the torch, door, stairs, lever, brick, lock, exit, sign, both switches, teleporter, coin slot, pit, the three sliding doors, destroyable wall and altar.

The rest is classified by class flag:
- `0x8000` without `0x4000` → monster; `0xc000` is furniture (`tcolumn`, `ttable`, `ttree`, type 77) and stays a prop;
- `0x0800` → wall-mounted prop;
- `0x0100` → item.

What this changes from Shadowlands:
- `trat` (57) has class 0 in Shadowlands; here it is a monster (`0x8000`), as are the new types 78–80.
- **Wide frames:** some monster frames are 32 pixels wide in an otherwise 16-wide module, marked by a negative height (objects.md, module format). Type 37 (the soldier) uses them for its standing pose facing north and other poses; read as missing, the soldier vanished whenever it stood still facing that way.
- **Not placed anywhere:** stairs (5) and the swinging door (3). Levels are linked by teleporters (46 placed, the elevators) and exits.
- **Light:** class bit `0x0004` marks the types that emit light in both games (objects.md). Here: the wall lamp (1), the light strip (62), the regenesis machine (41), the weapon recharge point (76) and the energy effects. The light strips are switched by the puzzle logic (24 of them are gate targets, action 3).

**Catalogue.** Identified from the sprites, the placement and the puzzle logic; names are descriptive, not the game's. "Slot" is the Shadowlands type in the same id.

| Type | Slot | What it is | Placed |
|---|---|---|---|
| 1 | torch | wall lamp, glowing blue bulb (lit and unlit frames); light source | 20 |
| 2 | chest | equipment crate (container) | 13 |
| 4 | key | keycards in several colours | 20 |
| 6, 8, 9, 14, 18, 21 | lever, brick, lock, sign, switch, slot | wall lever, secret panel, card reader, sign plaque, red button, credit slot | 36, 15, 20, 26, 22, 4 |
| 7 | column | grab-bag: chairs (frames 5, 6), filing cabinet (7, 8), glass specimen tubes (9–11, a toppled one 13), small items | 75 |
| 10 | table | desks (0; 1 with a computer), beds (2, 3), a wreck (4) | 28 |
| 11 | sword | short melee weapon | 4 |
| 13 | exit | exit marker (editor) | 4 |
| 15 | book | first-aid kit (container) | 2 |
| 19 | floor switch | floor plate | 21 |
| 20 | teleporter | stacked energy rings: the elevators | 46 |
| 22 | coin | credit chips | 3 |
| 23 | pit | hole in the floor | 11 |
| 24, 25, 26 | sliding doors, portcullis | sliding doors (single, double), lifting door with an emblem | 28, 28, 47 |
| 29 | bow | pistol | 3 |
| 30 | flask | vials in several colours | 14 |
| 31 | monster1 | hovering gun drone | 2 |
| 32 | monster2 | alien snake | 4 |
| 33 | monster3 | small flying creature | 3 |
| 34 | monster4 | flying saucer probe | 9 |
| 35 | monster5 | large combat mech | 16 |
| 36 | monster6 | striped larva | 17 |
| 37 | monster7 | mutant soldier with a gun (wide frames) | 13 |
| 38 | fountain | large black wall screen (class `0x4e00`) | 2 |
| 39 | destroy | destroyable-wall marker (editor) | 1 |
| 41 | altar | wall device with lights: the regenesis machine ("REGENESIS ROOM"), revives dead members from their bones | 3 |
| 52 | tree | jungle trees (levels 5, 8, 9) | 84 |
| 56 | mummy | heavy blue droid | 7 |
| 57 | rat | burrower: a patch of dirt that bursts into claws (1 facing) | 3 |
| 59 | valkyrie | red horned alien | 5 |
| 60 | anubis | black-and-white android | 15 |
| 62 | tstrip | light strip on the wall, both slants; light source, switched by gates | 72 |
| 65 | tstock | gun bodies (frame = projectile) | 11 |
| 66 | tbarrel | barrels: rod, red tube, clip (frame = modifier) | 12 |
| 75 | tnumbers | floor number in red digits; the facing is the level's number (record +0x08, also +0x12) | 15 |
| 76 | twcharge | grey wall machine with a lit face: the WEAPON RECHARGE POINT (one charge each) | 3 |
| 77 | tpipes | railing kit | 103 |
| 78 | teggs | alien in a stasis pod (last frame: the empty pod); stationary (speed 0), no animation scripts; it hatches when its cell is lit (shadoworlds-mechanics.md) | 26 |
| 79 | talien2 | blue armoured alien (level 11 only) | 5 |
| 80 | talien3 | red armoured alien: the final boss (level 11) | 1 |
| 81 | tbattery | batteries for the head lamp (rechargeable) | 11 |

**Never placed, spawned at runtime** (Shadowlands' spell effects, here weapons and gadgets): bullets (28, 68), grenades or orbs (17, 63), explosions (42, 45; bursts in 44, 74), a growing flame (67), a 184-px-tall fire column (71), a gas cloud (46), blue energy balls (69, 70), electric arcs (72, 73), sparkles (43, 47, 48). Which weapon spawns which is for the game logic. Also unplaced: the weapons of slots 49–51 and 53–55, the scroll (16), food (27), shield (40), the swinging door (3), stairs (5), bones (12), the fire monster and lyncher slots (58, 61), and 64 (a low floor hatch or vent, floor-switch class).

**Level 1's unreachable item stacks.** 11 items stand on the starfield at the map's low-y edge, in four stacks:
- **(6.625, 1.625):** two pistols, a knife, a rifle, ammunition (66) and a vial;
- **(15.5, 1.125):** a vial, a knife and the rods (81);
- **(45.75, 1.625):** a vial;
- **(61, 3.375):** ammunition.

They lie in a walled-off region of 2,613 cells (nearly all starfield) that doesn't connect to the station (1,227 cells) even with every door open. No transport in the game lands there, and nothing else is in it. Nothing references them: no container, carrier or gate. Their record field +0x16 is 0 or `ffff`, as for items inside a crate, whereas loose items in the station hold another object's id there. `SW.EXE` doesn't name their ids. The party starts with no equipment (gameplay videos), so this is not starting gear: a stash left outside the playable area, as with Shadowlands' level 1 signs.

**Railings** (type 77) are the one Shadoworlds object that needs its own 3D treatment. Their frames are kit pieces (straight runs, corners, T-pieces, crosses, ends) placed at x.75/y.75 positions so that neighbouring cells' pieces join. Drawn as upright cards, they came apart when the view rotated; drawn as their projected image, the pipe's pixel steps broke up. They are now rebuilt as pipes from their centre lines and cross-section (engine.md). The 10 frames' rail stands 11 px high, and the drawn shadow is the rail offset by (2, 9) px.

**Furniture** is rebuilt as boxes (engine.md): type 10's desks, the desk with a computer and the beds (frames 0–3; frame 4, a wreck, stays a card), and type 7's filing cabinet (frames 7 and 8, the same box turned). Type 7 is a grab-bag otherwise: chairs in two orientations (frames 5 and 6), glass specimen tubes (9–11) and small items, which stay cards; the chairs are baked without their drawn shadow.

## Ideas
- ~~**Space as a background**~~ (done: tile 22 is sky; engine.md, Sky). Whether the party can ever stand on those cells is still to check.

## Open
- **Sign panel style:** plaques still use Shadowlands' orange panel; what Shadoworlds shows (a terminal screen?) is to be checked against a capture.
- **Roles still to confirm** from their module code: 66 and 81 (ammunition? a flashlight?), 76, how the stasis pods (78) open, and which weapon spawns which effect.
- **Light in the engine:** only `torch` emits light so far; the light flag (class bit `0x0004`) could drive an "emits light" component (the wall lamps, light strips switched by gates, the recharge points).
- **Unknown entries:** `G.BLK` 0, 5, 30 and 31; `I.BLK` 1, 4 and 5 (the `fe db` container).
- **Verification:** compare levels against a walkthrough or longplay for missing objects.
- **Level 5:** an orange floor strip along the right (east) edge of the map.
