# Shadoworlds (1993)

Game logic compared with Shadowlands (guns, monsters, pods, the hub teleporter, timing): [shadoworlds-mechanics.md](shadoworlds-mechanics.md).
The party panels and the inventory screen: [shadoworlds-ui.md](shadoworlds-ui.md).

The sci-fi sequel by the same makers runs on the same engine. This file holds only what differs from Shadowlands; every format not named here is the one in the other docs, decoded by the same `ll-formats` code.

## Media
- **Amiga** (Krisalis, "M5"; uncracked original plus CDI cracks): the same disk layouts as Shadowlands' Amiga version. The data disk has 109 files, among them **named type modules** (`talien2.obj`, `tbarrel.obj`, `tbattery.obj`, `tgrenade.obj`, `tlaser.obj`, `tpipes.obj`, `tsoft.obj`, `tstock.obj`, `tstrip.obj`…) and `french`/`german`/`italian`/`spanish.dat` texts. The DOS `SW.EXE` has no type-name table, so these names name both versions' types (`module::SW_TYPE_NAMES`; `T.BLK` holds the same modules by id, 79 of 81 pixel-identical). It bakes like the DOS version (`baked/shadoworlds/sw-amiga-data-*`), with identical output except the source name, `tunlock`/`tnonmat` (frames differ), the party (in the program, as in Shadowlands) and the monster scripts' port differences (monsters.md). Its UI font is at main+0x27D5 (DOS `SW.EXE` 0x10BA9, the same bytes). Its sound is in sound.md.

The DOS version we have is a modern composite: assembled into a playable game by Ziggurat Interactive, sold through GOG and run inside DOSBox (`setup_shadoworlds_0.9.1_(47187).exe`). Whether a DOS version was ever released in its day is unknown; the Amiga version is the original.
- **Installer:** GOG's own layout inside Inno Setup. The game files are stored under MD5 names, split into zlib parts; the real name and the MD5s ride Inno script hooks. `ll-import` reads it in process through the `uni_assets_extractor` crate, never unpacked; the game is `CD/SHADOW.img`.
- **CD image:** a raw Mode 1 image (2,352-byte sectors) holding ISO 9660 (read by the `uni_assets_extractor` crate).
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
| 0 | DOS `FACES.CRU` (counterpart) | Pack-Ice, 22,754 bytes unpacked: the Choose Squad art, split out of the Amiga main program's relocated block in three byte-identical runs (runtime addresses, image = runtime − `$15364`). 0x0000–0x017F = `$52D76`–`$52EF5` (384 bytes just before the squad screen, not identified); 0x0180–0x4D6F = the 18 roster faces `$53B40` (18 × `$438`, 48×45); 0x4D70–0x58E1 = the squad screen `$52EF6` (its own Pack-Ice stream, 2,930 bytes → a 320×200 screen). Formats and palette in shadoworlds-mechanics.md (Portrait and squad-screen art). It holds no main-screen panel piece. Not catalogued |
| 1 | `palettes.dat` | 512 bytes, 5 real palettes |
| 2 | `sprites.pak` (object lists) | 12 levels with 112, 122, 159, 91, 166, 71, 36, 43, 41, 14, 33 and 45 objects; chunk 12 (level 13) has a count of 0 and no stream |
| 3 | `express.pak` (puzzle logic) | 4,096 bytes; every gate target names an object of its level |
| 4 | `faces.dat` (DOS `PFACES.CRU`) | byte-identical to the Amiga `faces.dat` (5,184 bytes): the Default Squad's four faces, 4 × 1,296 bytes, 48×54, ST interleaved (24 bytes a row; shadoworlds-mechanics.md). The main screen shows them remapped into its panel palette (shadoworlds-ui.md) |
| 5 | DOS `PORTS.DAT` (counterpart) | 13,942 bytes: the main-screen panel art, in byte-identical runs of the Amiga main program: 0x0000–0x050F = `$285F4`– (dead face); 0x0790–0x0825 = `$28B02`–; 0x0826–0x1E05 = `$29078`– (helmets, shoulders, the shared figure); 0x1E96–0x2098 = `$28344`–; 0x2099–0x2475 = `$28B8B`– (ring arrows and others); 0x2476–0x3575 = `$2A658`– (lit parts, leader patches, box frames, lamp lens, microphone); 0x3576–0x35F5 = `$2B958`– (dead leader's head); 0x35F6–0x3675 = `$282C4`–. 0x0510–0x078F and 0x1E06–0x1E95 are not in the Amiga program (not traced). Neither damage mask nor the panel palette is in it (`SW.EXE` holds the palette at 0x192D7). Pieces in shadoworlds-ui.md |
| 6–10 | `text.dat` | one per language: 6 English, 7 French, then three more (German, Italian, Spanish presumably); 26 messages each |
| 11 | `names.dat` | 512 bytes |
| 12 | `INVENT3.PAK` | the inventory screen's background: a length long (`$6BC`), then a ByteKiller stream (compression.md), 32,000 bytes unpacked, a 320×200 ST screen without header, shown in `palettes.dat` entry 4. Four member panels with empty stat bars, a side column with the formation grids B1 and B2. The Amiga program holds the same stream at `$27C0C`–`$282C3` (`G.BLK` 12 bytes 4–1723, byte-identical, ending at `$282C4`). Details in shadoworlds-ui.md |
| 13 | `llist.obj` (level table) | 14 records: 12 levels, then two all-zero ones |
| 14–27 | `mmap001`–`mmap014` | Pack-Ice |
| 28, 29 | `floorsc.huf`, `wallsc.huf` | |
| 30, 31 | `end.dat` (Amiga) | the ending animation, 50 frames with the credits, split at 48 KiB (30 is exactly 49,152 bytes, 31 is 18,692). Joined, they are byte-identical to the Amiga `end.dat` (67,844 bytes) |

**Maps: fixed row stride.** A map's rows are stored 64 cells apart whatever the level's width, so narrower levels pad their rows: levels 3 (53×50), 5 (51×64), 9 (18×64) and 11 (34×30). Every Shadowlands level is 64 wide, so this never showed there. `level::Map::parse` handles it (`MAP_STRIDE`).

**Level graph** (transports, from the bake):
- level 1 → 2, 12;
- level 4 is the hub: it leads to 3, 5, 7, 8 and 10;
- level 11 has no way out: the finale (its code-14 lock wins the game: shadoworlds-mechanics.md, Winning);
- every populated level is reachable from level 1.

**Level order is not the index order.**
- **Level 12 is where the game starts** (seen in gameplay videos): a tutorial corridor with buttons and hints on the game's mechanics, ending in an "elevator", a teleporter to level 1 at (50, 22). It has the weakest monsters in the game (15 HP).
- Level 11 holds the game's only type 80 (999 HP), with five type 79 (999 HP): the finale. The type 80 (`talien3` 11163) carries the code-14 key 11169 for the lock 11158 that ends the game.
- Levels hold 14–166 objects, against 76–236 in Shadowlands.

## Other archives
- **`I.BLK`:** full screens and animations.
  - 0: the intro script `a1+N51+N51+AA1+N60-`, run by `SW.EXE`'s interpreter at 0xEEF7. `a` plays the next entry forward then backward; `A` repeated loads that many consecutive entries contiguously and plays them as one animation; `N` d1 d2 shows the next picture entry with d1×50 and d2×50 tick waits; the digit after `A`/`a` is a d×50 wait after the animation; `+` is the next item, `-` the end. So: Krisalis logo forward and back, Teque picture, credits picture, story intro (entries 4+5), title (6).
  - 1: a 20-frame animation: the Krisalis Software logo, then "PRESENTS".
  - 2, 3, 6: 32,128 bytes unpacked, the title format (a 128-byte header with the palette at +4, then a 320×200 screen): the Teque London logo, the credits (designed by Dean Lester, coded by Barry Costas, graphics by Mark Anthony, music and sound by Matt Furniss, PC code by Bill Caunt), and the title screen.
  - 4 and 5 (49,152 + 41,602 bytes): one 91-frame animation split at 48 KiB, the story intro ("WEATHER REPORT / METEOR SHOWER OVER PLANET", "RESEARCH TEAM LOCATED ALIEN CAPSULE", "CONCLUSION: ADVANCED ALIEN LIFEFORM", "DANGER DANGER") with the credits.
  - **Timing** [static] (assets/analysis/sw/drafts/cinematics.md): every wait in the DOS script is in counts of the retrace-locked timer `[0xA6E8]` (35 Hz going by the cinematics: an animation frame holds its header word +0x34, 10 in every frame, ≈ 0.29 s; nominally 70 Hz, party.md's open question); `N d1 d2` sets the palette at once, holds d1×50, fades out (22 steps), waits d2×50. The first animation played (the logo) gets no frame delay (`[0xAFCC]` = `$FF`) and ping-pongs 3 times (`[0xAFCD]` starts at 2). DOS starts `M.BLK` 0 ("untitled tune") before the logo (0x9340); a key cuts each item.
  - **The Amiga boot plays the same intro hard-coded** in its stage 2 (`$202A`, table `$495E`): the logo three times forward and back with no frame delay, the Teque logo and the credits each faded in over 0.64 s (16 × 2 vblanks), held 150 vblanks (3 s) and faded out, the story forward at 11 vblanks a frame (≈ 20 s), then the title stage (block 22). Silent (its replayer is never started) and unskippable. Ours plays the Amiga's (importer.md, `cinema.json`; the logo's frames at 2 vblanks, about its decode time [inferred]).
  - **The `fe db` container** (`I.BLK` 1, 4+5, `G.BLK` 30+31) is the XOR-delta animation format of the Amiga `end.dat`, decoded by `tools/endanim.py`: a header with the frame count and size, frame offsets at +0x80, and per frame a 0x80-byte header holding the ST palette and a name (`FLICKERS.0`). The Amiga loads `end.dat` by name at `$1906E` (string at `$1909A`); on Amiga disk 1 the logo and intro containers sit at raw offsets 0x73600 and 0x8C980.
- **DOS split animations:** `SW.EXE` joins the halves. The BLK loader is 0x9087 (file table at DS:0xAB24, 8-byte records: 0 `AINT.ONE`, 1 `T.BLK`, 2 `G.BLK`, 3 `I.BLK`, 4 `M.BLK`). The ending (0xECD6) loads `G.BLK` 30 to a segment and 31 at +0xC00 paragraphs (48 KiB), so the halves sit contiguous; the player (0xED1A) takes the frame count from header word +6. The intro script's `AA` loads `I.BLK` 4 and 5 the same way (loop 0xEEBF-0xEED9). So all 50 ending frames and 91 intro frames play. A key press cuts an animation short: the player stops once the keyboard-IRQ counter `[0xA6E0]` (incremented per scancode at 0x8492) reaches 4. Read from the code (capstone x86-16).
- **Amiga intro:** disk 1's bootblock is a custom trackloader. It copies itself to `$7DC00`, loads tracks `$52`-`$53` (raw 0x70C00) to `$6C000` and jumps there. That stage-2 program relocates to `$202A` and plays a table of four disk blocks at `$495E`: the Krisalis logo (block `$39B`, forward and back), the Teque picture (`$3E7`), the credits picture (`$426`) and the 91-frame story intro (`$465`, 49,152 + 41,602 bytes joined). It then loads `$4000` bytes from block 22 to `$6C000`, which shows the title and then the language menu. So the Amiga shows the story intro before the language menu, in the same order as the DOS script. In real time: logo about 7-11 s after power-on, Teque 13-16 s, credits 18-22 s, story intro 24-46 s, title 50-54 s, language menu from 58 s. Confirmed in the emulator, no input (`R2-shadoworlds/c2`; real time in `R2-shadoworlds/c4/intro-000..149.png`). The Amiga intro can't be skipped, title included. Stage 2 (`$202A`-`$2254`) is a straight sequence of the animation player `$468A`, the fades `$459E`/`$45D0` and fixed 150-vblank waits (`$436C`), with no conditional exits. Its keyboard handler (level 2, `$30B8`) stores the key at `$347E` and a key table at `$42E8`, and its level-6 handler copies POTGO to `$347A`, but nothing reads them; neither the fire button nor the mouse counters are polled. With a left click, right click, Space, Return or Escape every second from 4 s, the timeline matches the no-input run through the title (change at 55 s); the injected input only selects a language-menu entry. Confirmed in the emulator (`R3-shadoworlds/c1.log`, frames `c1/intro-009..062`). Unlike DOS, where a key cuts an animation short.
- **Ending (Amiga):** `$1904A` loads `end.dat` and plays it once (`$18D4A`, repeat count 0), waiting for frame counter ≥ 14 between frames. It blanks the palette (`$18FEC`) and spins at `$19098` (`bra.s *`) for good. The screen stays black; clicks and keys do nothing, so only a reset leaves it. From `$1904A` to `$19098` takes about 17.5 s, including the load and fades. Confirmed in the emulator (`R2_shadoworlds_1`; `R2-shadoworlds/c1/end-04.png`, `after-input.png`).
- **Ending (DOS):** the main game loop 0xAB4 calls the ending 0xECD6 at 0xB9A when byte `[0x3500]` is 0 and the word countdown `[0xE]` reaches 0. After the 50 frames 0xECD6 returns (`ret` at 0xED19), and the loop returns CF=1, AL=0 (0xB9D). Its caller (`call 0xAB4` at 0x2B9) goes to 0x2C5: it calls 0xC63 and 0x317F, then shows the box "Mission Over! [DOS]" (DS:0xB0F0, through 0x7F6F) and waits for the click (0x7FE7-0x7FEF). It then jumps to the exit routine 0x341 with dx=4. That runs the shutdown calls (0x9508, 0x84F3, 0x9305, 0x9697, 0x844C, 0x46D), frees the memory block (int 21h AH=49h), prints string 4 of the table at DS:0xB05E, "Mission completed!" (DS:0xB013, AH=09h), and terminates with exit code 0 (AX=4C00h). So DOS quits to DOS after one click, where the Amiga hangs on a black screen. The loop's other exits: CF=0 (0xC05), after the box "You have failed in your quest! [Go Back to DOS]", exits through 0x341 with dx=0, "Game over!"; CF=1 with AL=FF (0xC19) jumps back to 0x20B and re-initialises. Read from the code (capstone x86-16), not run in DOSBox.
- **`M.BLK`:** not packed; music, FM and sampled effects, drivers (sound.md).
- **`T.BLK`:** the object type modules, one per type id, by index.
  - 82 of 83 parse with `ll_formats::module::parse`; the last entry is empty.
  - Slot 0 (the party) is a module here; in Shadowlands it sits in the main program.
- **`SW.EXE`:**
  - It holds the party texts: the Default Squad's names (HACKER, SOLDIER, SCOUT, MERC; template copies at 0x15C52 and 0x1CB50, no bios) and the 18-member Choose Squad roster: names 0x16884, stats 0x253C8, ages 0x25410, histories from 0x161D0 (shadoworlds-mechanics.md).
  - It has **no type-name table** (Shadowlands' DOS `MAIN.EXE` has one); the bake names types from the Amiga program's table (`module::SW_TYPE_NAMES`).
  - **UI font** at 0x10BA8: glyphs '!'..'z', 8×8, 1 bit per pixel, laid out like Shadowlands' (DOS `MAIN.EXE` 0x11108), with its own squarer sci-fi typeface, used by the menus and requesters. Baked to `ui/font.png`. The strip and the inventory screen write in another, narrow font (3×7 glyphs, advance 4: [shadoworlds-ui.md](shadoworlds-ui.md), The UI font), baked into their manifests.

## The game as released
From gameplay videos and reviews (the user's research; walkthroughs are scarce):
- The party, the Default Squad (hacker, soldier, scout, mercenary) or four picked operatives, starts with no equipment, on level 12. A sword and a battery wait in a chest there.
- No spells: the magic stat is replaced by a tech stat, but no tech abilities seem to use it, as if they were planned and never made. The unplaced effect types (energy balls, electric arcs, a fire column, gas) may be their remains.
- Character progression exists in the code: combat XP and level-ups, with steeper thresholds. Only the tech (magic) level can't rise (shadoworlds-mechanics.md).
- View scrolls stall the game as in Shadowlands: the scroll step counter `$14B76` (`move.w #6` at `$14BE2`) runs 1.82 s with 0–1 game ticks per scroll, while the frame counter `$3C8A2` keeps counting. Standing still at the level 12 start, the game runs 16.6 ticks/s. Confirmed in the emulator (R1_party_7).
- Generally seen as a diluted Shadowlands. A faithful reimplementation will need design additions to be fun (design.md).

## Types
Shadoworlds keeps Shadowlands' first 62 type slots and adds 20 (62–81).

**Modules.** The party module is in the program at `$1B7C4` (`module_ptrs[0]`); the other types' modules are loaded at run time. Its script table is at +`$45A` (`$1BC1E`), with offsets relative to the table: the same layout as Shadowlands' `tplayer_module` `$18906` (+`$392`).

**Class flags** (module +0x24) mostly agree with Shadowlands. Where a slot's class and use match, the profile (`ll-import/src/games/shadoworlds.rs`) takes its archetype and record layout from Shadowlands. Those slots are the torch, door, stairs, lever, brick, lock, exit, sign, both switches, teleporter, coin slot, pit, the three sliding doors, destroyable wall and altar.

The rest is classified by class flag:
- `0x8000` without `0x4000` → monster; `0xc000` is furniture (`tcolumn`, `ttable`, `ttree`, type 77) and stays a prop;
- `0x0800` → wall-mounted prop;
- `0x0100` → item.

What this changes from Shadowlands:
- `trat` (57) has class 0 in Shadowlands; here it is a monster (`0x8000`), as are the new types 78–80.
- **The party module's frame tables** (`T.BLK` 0): eight offsets at +0x44 (0x10, 0x2F8, 0x320 … 0x3E8), one frame table per facing. Facing 0's table holds all 93 frames (standing, four walking, then the shared poses); facings 1–7 hold only their 5 standing and walking frames, with their own x offsets; a frame past those is facing 0's. Shadowlands' `tplayer` has one plain table. Read as one plain table, the eight offsets came out as two empty frames: the standing figure vanished and every frame was two places late (bake format 44, `module::parse`).
  - **The draw** (`$F36C`–`$F3B0`): pixel data (+0x0A) + the facing's bank (+0x0E + 2·facing, eight `$500`-byte banks of 5 frames), unless the frame is negative; module +0x36 and +0x37 bit 6 (set here, `$4040`) pick the facing's own table, +0x44 + word(+0x44 + 2·facing) + 8·frame. So a shared pose (frames 5–92) is right only at facing 0: at another facing the frame number indexes past that facing's 5 entries into the next facings' tables, with that facing's bank. The scripts that show them set facing 0 (`83 0`: swing, death, revival, pit fall, the stand-ups) or the command clears it (below). The bake reads every shared pose in facing 0's bank in all eight image sets (bake format 50); read in each facing's bank, they were garbage away from facing 0.
  - **The gun poses:** the pistol (`tbow`, script `$11`) and the gun body (`tstock`, script `$0C`) are entered at an entry per 8-way aim d = ((atan256 + `$50`) & `$E0`) >> 5 (N, NE, E … NW), from `pistol_script_pos` `$1BCAE` and `stock_script_pos` `$1BCBE` (module +`$4EA`/+`$4FA`, 16 bytes each, just before script `$11`). The command (`$15D18`–`$15D50`, `$15D7E`–`$15DBA`) and `gun_reaim` (`$13022`, `$1304A`) clear the member's facing (`clr.b $8`), since neither script has an `83 0`. Each entry draws its aim's poses at facing 0, raises event 1 (`$90`) at the shot frame and event 0 (`$8E`) at its end, then turns to the aim (`83 d`) and stands (frame 0); entry 0 has no `83`, its aim is facing 0.

    | Aim | N | NE | E | SE | S | SW | W | NW |
    |---|---|---|---|---|---|---|---|---|
    | pistol entry (frames) | 0 (22–24) | 10 (38–40) | 22 (14, 20, 21) | 34 (42–44) | 46 (13, 18, 19) | 58 (35–37) | 70 (15–17) | 82 (41, 45, 46) |
    | gun body entry (frames) | 46 (22, 29) | 54 (38, 51, 52) | 64 (14, 26–28) | 74 (42, 55–57) | 84 (13, 25, 33, 34) | 94 (35, 48–50) | 104 (15, 30–32) | 114 (41, 47, 53, 54) |

    A pistol of frame ≠ 0 takes entries 8–15 (94 … 204: the same frames, the shot pose repeated with `$8D` events); the gun body takes entries 8–15 (0 … 40: the shot frame alone, 29, 52, 27, 56, 33, 49, 31, 53) at the command when its barrel (slot 1, type 66) has frame 0 (`$15DA4`), and at a re-aim in burst mode (ctrl `+0x3A` bit 3, `$12FD4`; that path sets frame and facing from `$13234`/`$13236`, which every `anim_script_run` writes, instead of clearing the facing, `$12FE0`). Its first frame (22, 38, 14 …) is the pistol's first. Without the facing cleared, and without the `$8D`–`$90` ops (event 0 never came, so the run went on through the other aims' entries, each turning the member), our pistol drew these poses at the member's own facing: garbage. Ours enters both scripts as retail does (rules `guns.pistol_entries` and `guns.body_entries`, facing cleared, a burst re-aim putting the frame and facing back) and runs the `$8C`–`$90` ops (`anim.rs`; the volley in `guns.rs`).
- **Sliding door frames** (types 24, 25): sets of 8, not Shadowlands' 4: 0–3 sliding open, 4 open (no image), 5–7 closing; bit 3 is the cutaway outline version (a full-height red dotted ghost of the door, not Shadowlands' collapsed line), bit 4 the second orientation set. Several levels place doors with bit 3 set (level 12's corridor: frames 8 and 24), saved while cut, as in Shadowlands (`Motion::outline_bit`, bake format 45; read with Shadowlands' bit 2 they drew as ghosts uncut and vanished cut).
- **Wide frames:** some monster frames are 32 pixels wide in an otherwise 16-wide module, marked by a negative height (objects.md, module format). Type 37 (the soldier) uses them for its standing pose facing north and other poses; read as missing, the soldier vanished whenever it stood still facing that way.
- **Not placed anywhere:** stairs (5) and the swinging door (3). Levels are linked by teleporters (46 placed, the elevators) and exits.
- **Light:** class bit `0x0004` marks the types that emit light in both games (objects.md). Here: the torch (1, a blue bulb that can be carried), the light strip (62), the regenesis machine (41), the weapon recharge point (76) and the energy effects. The light strips are switched by the puzzle logic (24 of them are gate targets, action 3).

**Message box.** Examining a sign opens a black box with a blue bevelled frame and green text (`$262`, 34,102,34), two centred lines. The frame's highlight is light blue (`$68E`) over darker blues (`$024`/`$026`). It replaces Shadowlands' beige or orange panel. The game pauses while the box is up, as in Shadowlands. The death message ("YOU HAVE FAILED IN YOUR QUEST / CLICK MOUSE BUTTON") uses the same box. Confirmed in the emulator (`R1_shadoworlds_1`, sign 11243 on level 12; `c1/r1-sign-11243.png`).
- **The text types itself out** [static]: the box's print (`$208E`–`$20B2`) sets `dat_2b68`, and `text_box_print` (`$2B72`) then, for each character, requests sfx `$0B` (`$2C14`), draws the cursor glyph `$7B` in colour `$30`, waits 2 vblanks (`$3152`–`$315C`), draws the glyph again in colour `$1C` (erasing it) and then the character (`$2C24`–`$2C32`): 25 characters a second on PAL, a block cursor running ahead of the text. The game waits for the click only after the last character.
- **The ink depends on the light** [static, inferred]: the text colour is 2 when the byte at `$3D127` is 2, else `$0C` (`$2080`–`$208C`). That byte is most likely the sign cell's light level, so the text is green only in bright light, which matches the players' complaint that a monitor can't be read in the dark (Shadowlands' dark box, `msg_dark`, the same idea).

**Cut walls.** Retail cuts only the walls on the viewer's side; the viewer sits toward +y/−x (`project_screen`: down = y−x), so these are the south walls at larger y and the west walls at smaller x. At the level 12 start a cut wall is a red dotted wireframe of the whole wall (top line, base line, vertical dotted lines), see-through. On level 5 the cut south wall of the room (row 17's north walls) is a red base line only, along its whole visible length, at every spot tested. The room's east wall (column 50) is never cut: it is the far side and is drawn whole, lit bright blue near the lamp and dim dotted blue further away (the darkness remap, not a cut marker). Our cutaway draws a 2-px orange base line instead (engine.md, Cutaway), and it also cuts column 50's west walls near the south-east corner, which retail draws whole. The map's row padding (x 51-63) is drawn by neither. Confirmed in the emulator (`R1_shadoworlds_2`, level 5 at (48.25, 12.25), `c2/r1-l4-east-0.png`; `R2_shadoworlds_2`, five spots on level 5 with ticks running, `R2-shadoworlds/c3/cut-0..4.png`).

**The cut rule** is `$E2FE`, run on every view setup (called from `$1AE40`, `$1B004`, `$1B046`). It only reaches walls near the leader (cell pointer `$1B26E`, at (x, y)):
- It fills a per-view-cell cut mask at `$3D128` (242 cells) with `$FF`, nothing cut. If the leader's cell is not among the first 200 view cells, nothing is cut at all.
- **Block** (`$E432`): a 6×6-cell block from the leader toward the viewer, rows y..y+5 and columns x..x−5 (view index +`$0A` is x−1, +`$0B` is y+1). Mask bit 5 is the cell's north edge, not cleared in the leader's own row; bit 4 is its east edge (the west wall of x+1), not cleared in the leader's own column. So the cut walls are the north walls of rows y+1..y+5 and the west walls of columns x..x−4.
- **Diamond** (`$E0EE`): a 23-row bitmap in view coordinates (bit 14−(x−viewx), row y−viewy). A cell is cut only where its bit is 0, so cutting is also limited to a diamond fixed on the screen, about 21 cells across at its widest.
- **North corridor** (`$E382`): while the cell has no north wall (runtime bit 7), for up to 6 rows it clears the east edges of columns x−1..x−6 in rows y−1, y−2 and so on; each row stops at the first set diamond bit.
- **East corridor** (`$E3DA`): while x+1 has no west wall (bit 6), for up to 6 columns it clears the north edges of rows y+1..y+6, the same way.
- **Sync** (`$E580`): the mask is copied into runtime map bits 5 (north) and 4 (west of x+1), only for edges that hold a wall and whose view-cell mask `$2C9A8` bit 7/6 is set. Changed cells are marked for redraw (`$E49A`/`$E4F2`).

This is why column 50's west walls were never cut with the leader at x=48: only west walls at x ≤ the leader's x are cut, plus the corridor extensions.

**Drawing a cut wall** is the same in the full pass (`$B28C` via `$B87E`/`$B896`) and the incremental pass (`$B334` via `$B83A`/`$B85A`). Map bit set: the full wall from the wall tile. Bit clear: a fixed one-bitplane 16×40 cut sprite (`$B496`/`$B4E0`, or `$B532`/`$B5F0` incrementally). The look comes from the level's palette word, not from light. At level load `$4252` sets `$3FFA` = (level palette at `$3D124` ≠ 0), and `$B8B0` picks the sprites:

| Level palette | Sprites | Cut wall looks like | Levels (file) |
|---|---|---|---|
| 0 | `$275F4`/`$27644` | dotted wireframe of the whole wall (top line, dotted verticals, base line) | 1-4, 6, 11, 12 |
| ≠ 0 | `$27694`/`$276E4` | base line only | 5, 8, 9 (palette 2), 10 (palette 3) |

The palette words are `llist.obj` +0x24 (level 12, index 11: palette 0; level 5, index 4: palette 2). Confirmed in the emulator (`R3_shadoworlds_1`, `R3_shadoworlds_2`): a Python reimplementation of the rule matched the runtime map bits exactly at level 12 (5,2) (18 edges, `R3-shadoworlds/c3/cut-l12-start.png`), level 12 (8,2) (9 north edges x=3..11 of row 6, the east corridor; `c3/cut-l12-0.png`), level 12 (2,2) (15 edges) and level 5 (48,12) (north edges x=43..49 of row 17; `c4/cut-l5-0.png`, `c4.log`). Every other cleared bit lies outside the view or in a cell whose `$2C9A8` sync bit is clear: stale bits that are never drawn.

DOS `SW.EXE` has the same rule and sprites. Cut routine 0x34CC (three callers: 0x7F2, 0x917, 0x948), mask at DS:0xC9BA, diamond at DS:0xB8F0 (the same 23 rows as `$E0EE`, as little-endian longs), block 0x3469, corridors 0x3527/0x3576, sync 0x3649 over 242 view cells (same bit 7/6 wall test, bit 5/4 copy). The leader is searched for among 200 view cells, as on Amiga. The four cut sprites are byte-identical at DS:0xB7B0/0xB800 (wireframe) and DS:0xB850/0xB8A0 (base line). 0x3E5B picks them like `$B8B0`, from `[0xA436]` = level record +0x24 (the palette word), set at level load (0x1049-0x1082). The blit 0x3433 ANDs plane 2 with the mask and ORs the inverse into planes 0, 1 and 3. Read from the code (capstone x86-16), not run in DOSBox.

**Shadowlands** has the same routine (SKR `$C6FC`, from `$1811A`/`$18212`/`$18254`; block `$C830`, corridors `$C780`/`$C7AC` and `$C7D8`/`$C804`, sync `$C97E`, mask `$33820`), with a larger view:
- The leader is searched for among 273 view cells (here 200); the sync covers 315 (here 242), using view-cell bits 7/6 at `$2803C`.
- The diamond `$C540` has 25 rows and a column bound of bit 29 (here 23 rows, bit 27). Rows 0-12 are the same as here; rows 13-24 differ.
- Its cut wall is one fixed sprite pair with no palette choice: a 16×8 two-pixel diagonal base line (`$21AB0` north, `$21A70` west), drawn by the full pass (`$A598`/`$A5B0`) and the incremental pass (`$A554`/`$A574`). The blit `$4E88` ORs planes 0, 1 and 3 and clears plane 2, so colour 11: orange (170,68,0) on screen. Never a wireframe. Doors keep their outline frames (objects.md).

Confirmed in the emulator (`R4_shadoworlds_1`, leader at (20,16), view origin (21,5)): all 102 predicted edges were cut (the 6×6 block, the north corridor's east edges x=14..19 rows 12..15, the east corridor's north edges x=21..23 rows 17..22), and no other cut bit lies on the 580 synced edges (`R4-shadoworlds/c1/cut-start.png`).

**Catalogue.** Identified from the sprites, the placement and the puzzle logic; names are descriptive. Where the game names an item (type list `$1C58`, per-frame lists from `$1CCE`; the same tables as `SW.EXE`), the name is in capitals. "Slot" is the Shadowlands type in the same id.

| Type | Slot | What it is | Placed |
|---|---|---|---|
| 1 | torch | FLARE: a glowing blue bulb (lit and unlit frames), wall-mounted or carried; light source | 20 |
| 2 | chest | CRATE (container for anything but a crate) | 13 |
| 4 | key | KEY: keycards, 9 icons by frame mod 9; each opens a card reader (type 9) and is consumed | 20 |
| 6, 8, 9, 14, 18, 21 | lever, brick, lock, sign, switch, slot | wall lever, secret panel, card reader, sign plaque, red button, credit slot | 36, 15, 20, 26, 22, 4 |
| 7 | column | grab-bag: chairs (frames 5, 6), filing cabinet (7, 8), glass specimen tubes (9–11, a toppled one 13), small items. The tubes bubble: the tick (`tcolumn+$D2`) steps a frame in 9–11 every tick, 11 back to 9 (and sets `+0x15` bit 7); other frames stand still. Placed tubes: 3 on file 02, 5 on file 06 [static] | 75 |
| 10 | table | desks (0; 1 with a computer), beds (2, 3), a wreck (4) | 28 |
| 11 | sword | LIGHT SABRE, CUTLASS, BROAD SWORD, BASTARD SWORD by frame | 4 |
| 13 | exit | exit marker (editor) | 4 |
| 15 | book | MEDI KIT: container for consumables only | 2 |
| 19 | floor switch | floor plate | 21 |
| 20 | teleporter | stacked energy rings: the elevators. Its tick (`ttele+$80`) loops 3 frames (`addq` the frame, `cmpi #3`, `clr`), where Shadowlands' (`ttele+$88`, `andi #3`) loops 4; the module has 3 pictures [static] | 46 |
| 22 | coin | PLATINUM / GOLD / GREEN CARD: credit cards, paid into the credit slot (21) as Shadowlands' coins | 3 |
| 23 | pit | hole in the floor | 11 |
| 24, 25, 26 | sliding doors, portcullis | sliding doors (single, double), lifting door with an emblem | 28, 28, 47 Types 24 and 25 are force fields in the game's fiction; we draw their opening as a fade (deviations.md D-W9). |
| 29 | bow | pistol: COLT / BERETTA / TAZER by frame; fires `tmissile`, charge shown | 3 |
| 30 | flask | vials: (EMPTY), NUTRIENT, HEALTH, STRENGTH, STRENGTH, NUTRIENT by frame (shadoworlds-mechanics.md, Consumables) | 14 |
| 31 | monster1 | hovering gun drone | 2 |
| 32 | monster2 | alien snake | 4 |
| 33 | monster3 | small flying creature | 3 |
| 34 | monster4 | flying saucer probe | 9 |
| 35 | monster5 | large combat mech | 16 |
| 36 | monster6 | striped larva | 17 |
| 37 | monster7 | mutant soldier with a gun (wide frames) | 13 |
| 38 | fountain | large black wall screen (class `0x4e00`): a nutrient dispenser. Its tick (`fountain+$C2`) loops the picture through frames 0, 1, 2 of its wall's set (phase 3 stops it) and takes a use request: a flask (type 30) at frame 0, the EMPTY one, becomes frame 1, NUTRIENT (`+$FC`–`+$108`), and every member's panel is flagged for a redraw; nothing else. Members stand `$C0` in front (module `+0x36` bit 1). The two (10646 on file 01, 11282 on file 02) tick with period 2, every 3rd game tick [static] | 2 |
| 39 | destroy | destroyable-wall marker (editor) | 1 |
| 41 | altar | wall device with lights: the regenesis machine ("REGENESIS ROOM"), revives dead members from their bones | 3 |
| 52 | tree | jungle trees (levels 5, 8, 9) | 84 |
| 56 | mummy | heavy blue droid | 7 |
| 57 | rat | burrower: a patch of dirt that bursts into claws (1 facing) | 3 |
| 59 | valkyrie | red horned alien | 5 |
| 60 | anubis | black-and-white android | 15 |
| 62 | tstrip | light strip on the wall, both slants; light source, switched by gates. It flickers: the tick (`tstrip+$B8`) steps the frame's low two bits every tick, and frames 0 = 2 and 1 = 3, so two pictures alternate [static] | 72 |
| 65 | tstock | gun bodies FLAMER / RIFLE / LASER / ECM by frame (frame = projectile); charge shown | 11 |
| 66 | tbarrel | gun barrels AUTO BARREL / SHOT BARREL / CANNON: rod, red tube, clip; no charge. Useless on its own. With a gun body (65) in the hand, the barrel in slot 1 selects fire mode and damage by its frame (0 burst, 1 changes damage, 2 area projectile; shadoworlds-mechanics.md, gun table) | 12 |
| 75 | tnumbers | floor number in red digits; the facing is the level's number (record +0x08, also +0x12) | 15 |
| 76 | twcharge | grey wall machine with a lit face: the WEAPON RECHARGE POINT; one charge per machine, refills a battery, gun body or pistol to full (shadoworlds-mechanics.md) | 3 |
| 77 | tpipes | railing kit | 103 |
| 78 | teggs | alien in a stasis pod (last frame: the empty pod); stationary (speed 0), no animation scripts; the pod hatches when its cell is lit (bright or dim) for 10 consecutive pod ticks, and the alien spawns 46 game ticks after first light; confirmed in the emulator (R1_shadoworlds_mechanics_3; shadoworlds-mechanics.md) | 26 |
| 79 | talien2 | blue armoured alien (level 11 only) | 5 |
| 80 | talien3 | red armoured alien: the final boss (level 11) | 1 |
| 81 | tbattery | BATTERY: the head lamp's power, one charge per 128 ticks; recharged only at a recharge point; shown as the inventory screen's fourth bar. Not ammunition: guns use their own charge (shadoworlds-mechanics.md) | 11 |

**Never placed, spawned at runtime** (Shadowlands' spell effects, here weapons and gadgets): bullets (28, 68), grenades or orbs (17, 63), explosions (42, 45; bursts in 44, 74), a growing flame (67), a 184-px-tall fire column (71), a gas cloud (46), blue energy balls (69, 70), electric arcs (72, 73), sparkles (43, 47, 48). Which weapon spawns which is the gun table at `$1307A`/`$1316A` (gun body frame × barrel frame; the pistol fires `tmissile`); monsters' ranged attacks are module +0x37 bits 0-3 (`tflame`/`tfraz`/`tmissile`/`tlaser1`) (shadoworlds-mechanics.md). Also unplaced: the weapons of slots 49–51 and 53–55, the scroll (16), food (27), shield (40), the swinging door (3), stairs (5), bones (12; the DNA POD, made when a member dies), the fire monster and lyncher slots (58, 61), and 64 (a low floor hatch or vent, floor-switch class).

**Level 1's unreachable item stacks.** 11 items stand on the starfield at the map's low-y edge, in four stacks:
- **(6.625, 1.625):** two pistols, a knife, a rifle, a gun barrel (66) and a vial;
- **(15.5, 1.125):** a vial, a knife and the batteries (81);
- **(45.75, 1.625):** a vial;
- **(61, 3.375):** a gun barrel.

They lie in a walled-off region of 2,613 cells (nearly all starfield) that doesn't connect to the station (1,227 cells) even with every door open. No transport in the game lands there, and nothing else is in it. Nothing references them: no container, carrier or gate. Their record field +0x16 is 0 or `ffff`, as for items inside a crate, whereas loose items in the station hold another object's id there. `SW.EXE` doesn't name their ids. The party starts with no equipment (gameplay videos), so this is not starting gear: a stash left outside the playable area, as with Shadowlands' level 1 signs.

**Railings** (type 77) are the one Shadoworlds object that needs its own 3D treatment. Their frames are kit pieces (straight runs, corners, T-pieces, crosses, ends) placed at x.75/y.75 positions so that neighbouring cells' pieces join. Drawn as upright cards, they came apart when the view rotated; drawn as their projected image, the pipe's pixel steps broke up. They are now rebuilt as pipes from their centre lines and cross-section (engine.md). The 10 frames' rail stands 11 px high, and the drawn shadow is the rail offset by (2, 9) px.

**Furniture** is rebuilt as boxes (engine.md): type 10's desks, the desk with a computer and the beds (frames 0–3; frame 4, a wreck, stays a card), and type 7's filing cabinet (frames 7 and 8, the same box turned). Type 7 is a grab-bag otherwise: chairs in two orientations (frames 5 and 6), glass specimen tubes (9–11) and small items, which stay cards; the chairs are baked without their drawn shadow.

## Ideas
- ~~**Space as a background**~~ (done: tile 22 is sky; engine.md, Sky). The party can never reach a sky cell: on every station level (1-6 and 12) the starfield lies in wall-sealed areas no teleporter or pit lands in, with every door open and level 3's destroyable wall removed. Movement tests only walls and solid objects, never the floor tile (levels.md).

## Open
- **DOS outdoor light:** at level setup `SW.EXE` 0x2063-0x20DE ORs every map cell's light bits with a value from the table at DS:0xB296 indexed by `[0x3894]` (it looks like time-of-day daylight), when the level palette word `[0x3426]` is non-zero and the level index `[0x38A4]` is not 4; otherwise it only clears the light bits (AND 0xFCFC). Read from the code, not run in DOSBox. The Amiga has the same rule, including the exception for index 4 (shadoworlds-mechanics.md, Day and night; W9).

### Undecidable from retail
The design calls on these are recorded in design.md ("Monsters and retail bugs: where we leave retail"); this list keeps the retail facts.

- **Light in the engine:** only `torch` emits light so far. The retail facts are known (class bit `0x0004`: torch 1, light strip 62, regenesis machine 41, recharge point 76, energy effects; strips switched by gates), so retail has nothing left to decide. Design call: whether the engine derives light emitters generically from the class bit (both games) or from per-archetype data in the profile.
- **Why file 5 is kept dark:** the jungle level (index 4, palette 2) is excluded from outdoor light by an explicit test in both versions (shadoworlds-mechanics.md, W9). Whether that is intent or a leftover can't be read from retail.
- **Verification against footage:** comparing levels against a walkthrough or longplay for missing objects needs footage we don't have. Retail shows no release lacks objects relative to another: DOS `G.BLK` 1, 2, 4, 6, 11 and 13 are byte-identical to the Amiga `palettes.dat`, `sprites.pak`, `faces.dat`, `text.dat`, `names.dat` and `llist.obj`; `express.pak` matches `G.BLK` 3 in its first 4,096 bytes and is zero-padded on Amiga. Design call: whether to source a longplay later; nothing in the engine depends on it.
