# Sound and music

Status: inventory done, formats partly decoded. Baked (`audio/`, importer.md): the Amiga title module and sampled effects, and Shadoworlds' sampled effects. Played in game since 2026-12-13 (Playback, below). Music and sound by Matt Furniss in both games.

## Summary

| Version | Music | Effects | Needs to play |
|---|---|---|---|
| Shadowlands Amiga | one ProTracker module, "roofworlds", embedded in the main program | 21 sampled effects (8-bit, 38 KB) in the main program, 12 more as pitch variants | a MOD replayer (4 channels, a handful of effects); the samples play as they are |
| Shadowlands DOS, AdLib | `TUNE.CAL`: "roofworlds" re-arranged | `FX.CAL`: 30 named effects | Furniss's sequencer format (open) + an OPL2 emulator |
| Shadowlands DOS, Roland | `TUNE.CRL`: own arrangement | `FX.CRL`: 30 named effects | the same sequencer format + an MT-32 emulator (Munt) and the user's MT-32 ROMs |
| Shadoworlds Amiga | ProTracker module "shadowworlds" (6 samples, 44.8 s, loops at 12.8 s) in the main program | the same effect player: 17 enabled samples (12 distinct recordings, the Sound Blaster set's sounds with polarity inverted, below) + 11 variants | as Shadowlands Amiga |
| Shadoworlds DOS | `M.BLK` 0: "An untitled tune" | `M.BLK` 5: 15 digitised Sound Blaster samples (plus an empty first entry); `M.BLK` 1: FM effects ("Laser Squad sound effects") | samples: nothing; FM: the driver's format (open) + an OPL2 emulator |

All the music in both Shadowlands versions is one piece: the title tune. It fades out when the game starts. There is no in-game music.

## Amiga: the main program's sound
Addresses are Amiga VF (`b1df4d90`, and the AGA-patched `0d3340e0`, which has the same layout; `$1000` = file offset 0); SKR is shifted (its module is at `$3AD74`).
- **The module** is a standard 4-channel ProTracker file (`M.K.`), 80,502 bytes, byte-identical in all three Amiga programs:
  - stored at `$3AAB2`; the entry code (`$17870`) copies (from `$32E86`, SKR `$33148`; displacement `$1FBD8`) to `$52A5E` first, so it runs from `$5A68A`;
  - title "roofworlds", 26 order positions, 23 patterns, 10 samples: chimepot, kick, jarbell, durgebass, electroflute, kickbass, tinsanre, muffy, tinete, highpipe;
  - effects used: C (volume), 4 (vibrato), 2 (porta down), A (volume slide), F (speed), D, B, E0 (the LED filter).
- **Start:** the title routine (`$52BF4` at run time) calls the init (`$4F62`) with `a0` = the module. The game start fades the volume (`$5726`) to 0 and stops it (`$5060`).
- **Player** (`$4F42`, six-entry jump table called from the interrupt): a cut-down ProTracker replayer.
  - Channel structs at `$5C7A/$5C96/$5CB2/$5CCE` (28 bytes each); sample pointers at `$5BFE`; master volume at `$5726` caps every channel volume.
  - `$5BE6` set gives the music all four channels; clear leaves channel 4 to effects.
- **The module player's effect path** (`$572A`, `$58E0`): plays one *pattern* of the loaded module as a sound effect (pattern number = effect id in `$5BEA`, speed 6) on channel 4 while music plays, on channels 2–4 otherwise. Nothing writes `$5BEA`, so it is unused. It is the same design as DOS's `FX.*` (one effect per pattern), so pattern effects were probably the first plan.
- **Sampled effects** (`$28198`, a separate player; found by its code, `ll_formats::amiga::effects`):
  - called with two words on the stack: the effect number and a pitch slot; 20 call sites;
  - effects 0–20: a pointer table at `$28282` (22 longs; each sample runs to the next pointer) over signed 8-bit samples at `$282F2`..`$3199A`, 642–4,152 bytes each, 38,568 in all, each starting with two zero bytes; identical in all three builds;
  - effects 21–32: (sample, pitch slot) pairs at `$28234`;
  - pitch slots: Paula periods at `$28224`: 700, 436, 1100, 1300, 1500, 1700, 1900, 132 (5,067 Hz … ; slot 0 is the usual one, slots 0, 2 and 6 are used by direct calls, 0–2 and 6 by the variants, 7 by nothing);
  - it plays the sample on two channels at once, so effects come out centred. The pair alternates with the parity of a play counter: odd plays on 2+3, even on 0+1 (SKR addresses under "Effects in play"). It also compares the effect with `$28130` and a frame counter to drop quick repeats, but nothing we found writes `$28130`.
- **Shadoworlds' Amiga program** has the same player and table layout, at other addresses (player `$2CCE8`, samples from `$2CE4E`):
  - an extra mask (`move.l #$9FFEF,d2; btst d0,d2`) switches off effects 4, 17, 18 and 20: they are byte-identical to Shadowlands' samples of those numbers, left over;
  - effects 0 = 2 and 5 = 6 = 7 = 8 = 14 hold identical copies of one sample;
  - its variant table (`$2CD90`) differs from Shadowlands'; variant `$18` resolves to the masked sample 17, so it would be silent; nothing requests it (no main-program site, no module);
  - the module: "shadowworlds", 7 patterns, 6 samples named `ST-01:castlesp`, `guitarbass`, `rayguns`, `starbrasssusp`, `talking.spl`, `tsprinkle`.
- **Atari ST:** the ST main program has the same effect samples; no module (sources.md).
- **Per frame** (the routine needs re-locating: `$C408`, cited here before, is inside the visibility code; the frame interrupt is `$C612`, party.md): while no music plays, it parks all four channels on a 2-word silent buffer (`$28132`).
- **No speech:** none of the samples is longer than 0.82 s, the ending (`end.dat`) is a silent animation, and SKR's intro block (sources.md) has an animation and the module player but no samples. None of the builds we have (Amiga VF/AGA/SKR, Atari ST, DOS) has speech.
- **No music in the levels:** the module only plays on the title screen. The game start fades it to 0 (`$5726`) and stops it (`$5060`), and nothing restarts it.

## DOS Shadowlands: `TUNE` and `FX`
- **Files:** `.CAL` is for `ADLIB.OVR` (AdLib OPL2), `.CRL` for `ROLAND.OVR` (MT-32). All four are Pack-Ice packed on disk; `MAIN.EXE` names all six files.
- **Drivers:** `ADLIB.OVR` is an MZ executable (17,252 bytes); `ROLAND.OVR` is a raw code overlay (5,232 bytes).
- **Header** (unpacked; same for tunes and effects):

| Offset | Size | Meaning |
|---|---|---|
| 0x00 | u16 | device tag: `20 AD` in `.CAL`, `B6 9A` in `.CRL` |
| 0x02 | u8 | 1 |
| 0x03 | 21 | title, zero padded (`roofworlds`; empty in `FX.*`) |
| 0x18 | 128 | order list. `TUNE.CAL`'s matches the Amiga module's exactly; `TUNE.CRL` swaps a few patterns. `FX.*` lists patterns 0, 1, 2… |
| 0x98 | 64 × u16 | per-track settings (`01 40` = volume 64?); open |
| 0x118 | 4 | small counts: `TUNE.CAL` 6,10,2; `FX.CAL` 5,29,31; open |
| 0x158 | 16 each | **song table**: name (10 bytes), first and last position, then 4 bytes (`00 01 00 00`, `00 02` on BONUS); `Not Used` entries pad it. `.CRL` always has 128 entries, `.CAL` stops after the first `Not Used`. |

  After the song table comes a u16 offset table and the event data, whose layout is open.
- **Effect names**, in table order (`FX.CAL`). The two files' tables match entry for entry, but `FX.CAL` plays SHUT (entry 3) from pattern 0x1D while `FX.CRL` gives DOORCLOSE pattern 3 and shifts the rest by one. So the game most likely asks for an effect by table index, and the table maps it to patterns:

  GATE, UNLOCK, CREAK, SHUT, WHITE NOIS, THROW, HOWL, HITMON, GROWL, BIRD ATAK, WALL, COIN SLOT, DRINK, SWITCH, CLING, BIRD DEAD, CLANG, SWIPE, HIT, EAT, BELL, EXPLO 1, TELEPORT, CLICK, HISS, EXPLO 2, BONUS, CRUNCH, FALLING, BEEP.

  `FX.CRL`, same entries under fuller names (HIT is CRACK there, FALLING is WHOOO): RAISEGATE, UNLOCK, DOOROPEN, DOORCLOSE, WHITENOISE, THROW, HOWL, MONSTERHIT, GROWL, BIRDATAK, WALLSND, SLOTSND, DRINK, SWITCH, CLANG, DYINGBIRD, CLING, SWIPE, CRACK, EAT, BELL, EXPLOSION, TELEPORT, CLICK, HISS, EXPLOSION2, BONUS, CRUNCH, WHOOO, BEEP.
- **Tune names:** `TUNE.CAL` has TITLE, `TUNE.CRL` MATSAWANK (the composer's working title).

## Shadoworlds: `M.BLK`
None of the entries is packed.

| Entry | Size | Content |
|---|---|---|
| 0 | 2,026 | music, title `An  untitled tune` (32-byte padded header, then data); format open |
| 1 | 1,370 | FM effects, title `Laser Squad sound effects` (left over from another game's sound kit); format open |
| 2 | 10,472 | x86 FM driver with a music instrument bank: trumpy, bass, organ, organ, timpani |
| 3 | 8,040 | the same driver (first 0x30 bytes identical) with an effects bank: pickup, laser1, laser2, doorop, laser3, telepot, pdie, exp1, switch, ehit, steps, drop |
| 4 | 2,494 | Creative's `CT-VOICE` Sound Blaster driver (1989–90) |
| 5 | 37,506 | **digitised effects:** u32 offset table (first = table length, 17 entries, last = end), then 16 Creative VOC type-1 blocks: 8-bit unsigned PCM, time constant `0x5F` = 6,211 Hz. Clip 0 is 2 bytes (empty); the other 15 hold 374–4,726 bytes of samples |

- **Devices:** the game picks AdLib or Roland by itself, with no setup screen (tried in DOSBox). `SW.EXE` offers `/m0` (no music), `/m2`–`/m7` (Roland or Sound Blaster IRQ) and `/r330`–`/r336` (Roland port).
  - **AdLib:** entries 2 and 3 are the drivers; both program the OPL at port 0x388.
  - **Roland:** no entry talks to the MIDI port; `SW.EXE` holds the 0x330 port constants, so its MIDI driver is probably built in. It sounds General-MIDI-like on DOSBox's emulated MT-32.
  - Entries 0 and 1 are therefore probably device-independent note data played by either driver (AdLib with the banks in 2/3, Roland as MIDI notes).
  - The FM/MIDI effects play as notes, often seemingly at random (perhaps footsteps or the cursor; the effects bank has `steps`).
  - `SW.EXE` also still names Shadowlands' `ROLAND.OVR`, `TUNE.CRL`, `ADLIB.OVR` and `TUNE.CAL`, which the CD doesn't have.
- The 12 names in entry 3's bank are probably the FM versions of the sampled effects.
- **Sound Blaster clips = Amiga samples.** Each of the 15 clips matches an Amiga sample that is exactly 12 bytes longer, and the Amiga data is the SB data with its polarity inverted (mean-removed correlation 0.93–0.998; e.g. Amiga 0, 3,650 bytes ↔ SB 1, 3,638, r = −0.994). So the SB set is the Amiga's 12 enabled recordings plus samples 4, 18 and 20, which the Amiga mask switches off. Sample 17 (also masked) has no SB counterpart.

  | SB clip | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 10 | 11 | 12 | 13 | 14 | 15 |
  |---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
  | Amiga sample | 0 (= 2) | 1 | 3 | 4 | 5 (= 6 = 7 = 8 = 14) | 9 | 10 | 11 | 12 | 13 | 15 | 16 | 18 | 19 | 20 |

## DOS effects in play (Shadowlands `MAIN.EXE`, `TYPES/*.OVR`)
The game asks for an effect by index into the 30-entry `FX` table, through the sound driver's `int 60h`. Each site first calls `$84DA` (AX=4: stop the effect whose handle is in `[0x4458]`), then sets CX = index and calls `$84E6` (AX=3: play effect CX, handle stored back in `[0x4458]`). The modules do the same inline with `mov di,[bp-2]` … `mov [bp-2],di`; `MAIN.EXE` calls every module with `lea bp,[0x445a]` (`$132A`, `$5A06`, `$9083`), so `[bp-2]` is the same `[0x4458]`. Offsets are `MAIN.EXE` image offsets (file − 512).

| Event | FX index | Where |
|---|---|---|
| wall removed | 10 WALL | `$315C` |
| gate show | 20 BELL | `$331C` |
| thrown item lands | 18 HIT | `$4F7C` |
| party melee hit / miss | 18 HIT / 17 SWIPE | `$64B9` / `$64C4` |
| drinking (fountain / type-30 flask) | 12 DRINK | `$6559`, `$65A2` |
| eating | 19 EAT | `$6632` |
| stepping into an exit | 22 TELEPORT | `$67F2` |
| throwing | 5 THROW | `$F9B7` |
| footstep (leader, flag `[0xC382]` bit 3) | 23 CLICK | `$5DA5` |
| level-up | 26 BONUS | `$506A`, `$50EE` |
| monster sounds | the module's sound byte as the index, skipped if `$FF` | `$4432`, `$467D`, `$48A2`, `$49F2` |
| sliding doors, portcullis | 0 GATE | `TSDOOR`, `TSDOOR1`, `TNSDOOR` |
| `tdoor` swings | 2 CREAK | `TDOOR` |
| lock opens / coin accepted | 1 UNLOCK / 11 COIN SLOT | `TLOCK` / `TSLOT` |
| lever, floor plate | 13 SWITCH | `TLEVER`, `TFSWITCH` |
| brick pushed | 10 WALL | `TBRICK` |
| teleport | 22 TELEPORT | `TTELE` |
| pit (both sites) | 28 FALLING | `TPIT` |
| fireball, lightning / waterball | 21 EXPLO 1 / 25 EXPLO 2 | `TFIREB`, `TLIGHTIN` / `TWATERB` |

The events match the Amiga list one to one, and the FX names fit them.

- **Driver interface** (`int 60h`, function in AX): 0 stop all (`$84D4`), 2 load a file buffer at DX (`$845B`, `$84B3`), 3 play CX (handle → DI), 4 stop handle DI, 5 with CX=1 (probably fade) and 6 status, polled in a loop (`$8479..$8499`, the title-tune fade), 9 at start-up (`$269`).
- **Drivers stop on AX=4.** `ADLIB.OVR`'s `int 60h` table (image 0x8E) sends AX=3 to 0x16B, which takes a free player slot (6 slots of 0x15 bytes at 0x114B) and its OPL voices; AX=4 goes to 0x2BA → 0x29A, which clears the slot's active byte, returns each voice to the free list (0x11F3) and silences it (0x3B9). `ROLAND.OVR` has the same design (table 0x95: AX=3 0x178, AX=4 0x2CD → 0x2AC). The drivers could mix up to 6 effects.
- **Port differences:** DOS plays one effect at a time: every request, from `MAIN.EXE` and the modules alike, first stops the current one, so effects never overlap. No caller has a repeat filter or timer test. A plate that opens a door through a delay-0 gate: `TFSWITCH` plays 13 SWITCH (+0xF0..+0xFB), then `TSDOOR` stops it and plays 0 GATE (+0x111..+0x11C), so the door is audible. Confirmed from the code of `MAIN.EXE`, the `TYPES` overlays and both drivers; not checked by listening in DOSBox.

## Shadoworlds Amiga effects in play
Player `api_ee` `$2CCE8`; variants `$2CD90` for `$15..$20`: (3,2) (13,0) (19,0) (17,1) (15,2) (3,0) (3,6) (13,2) (15,2) (3,6) (19,2) (15,1).

| Event | id (slot) | Where |
|---|---|---|
| typed text box, per character (while the `$2B68` flag set at `$2094` is on) | `$0B` | `$2C14` |
| wall removed (`sub_318a`, Shadowlands' `wall_remove_process`, which plays `$09` there) | `$0C` | `$319C` |
| gate show | `$15` → sample 3 (2) | `$3440` |
| thrown item lands | `$11` (6), masked: silent | `$F672` |
| party melee hit with an item in hand / bare-handed hit (misses are silent: Shadowlands' miss call is a `nop` at `$12244`) | `$10` / `$11` (masked: silent) | `$12220` / `$12232` |
| consuming | `$12` (0 or 2), masked: silent | `$12360`, `$1240A` |
| party steps into an exit | `$13` → sample 19 | `$125CC` |
| teleporter moves a member (once per member) | `$13` → sample 19 | `ttele+$282` (return `$53D46`) |
| monster hurt / blow / death | the module byte | `$1761E`, `$17AAA`, `$17EE8` |
| `tlaser1` shot | `$09` | `$18038` |
| level-up | `$1C` → sample 13 (2) | `$19102`, `$1919C` |
| gun shots | by projectile type − 67, table `$12F5A` | below |

- **Masked ids in play:** bare-handed melee hits (`$11` → sample 17, `$12232`), thrown-item landings (`$11`, `$F672`) and consuming (`$12` → sample 18, `$12360`/`$1240A`) request masked samples, so they are silent on SW Amiga. Nothing requests 4 or 20: SW has no throw sound (Shadowlands' `$04` call has no SW counterpart) and no footstep. The monster sound bytes `+0x38..3B` are only `08`, `0E`, `10`, `07`, `06`, `05` or `$FF`. The mask test (`$2CD04`) comes before the repeat-filter clear (`$2CD10`) and the play count (`$2CD44`, `$2CCE4`), so masked requests leave no trace. Confirmed in the emulator (R2-sound 2b, `tools/retail_cases/R2_sound_2b.py`): a bare-handed hit and a thrown sword's landing each requested `$11` and the play count stayed 4.
- **Gun shots:** the sound is picked by the spawned projectile type − `$43` (67), table `$12F5A` (`$12DAC..$12DB4`; any other type uses entry 8). Projectile type 67 (`tflame`) plays `$0A` at the start of the next tick. The others play `$09` (slot 2 for 68, 72 and other types; slot 0 for 69–71, 73, 74) 4 ticks after the shot: the shot sets the countdown `$1322C` to 3 inside `game_tick_objects` (called by `main_loop` `$1A996` at `$1A9FE`), and `gun_sound_tick` (`$131AE`) counts it down and plays when it passes 0. `gun_sound_tick` is called at `$1AC32`: a pc-relative `jsr`, the first instruction of `sub_1AC32`, which `main_loop` calls at `$1A9F6`. The listing's xref shows only `$1042C`, the top of a second loop (`sub_10386`, entered when `$3ED30` is set, game tick at `$1059C`); in normal play neither of those was hit in the debugger, while `$1A9FE` and `$131AE` (return address `$1AC36`) were.
  - **Timing:** the tick counter is incremented inside `game_tick_objects` (`time_of_day_tick` `$CEEA`, called at `$115DA`), after `gun_sound_tick` in the same pass. So the delayed `$09` plays on the 4th main-loop pass after the shot, while the tick counter still reads shot + 3. "Shot + 4" below counts passes; both describe the same timing.
  - A new shot first flushes a pending sound and, if that sound was `$0A`, schedules no new one (`$131D8..$13202`). One gunner's shots are at least 4 ticks apart (burst fire 4, then 6 ticks; the pistol about 19), so the pending sound has always played and every shot gets one sound. Confirmed in the emulator (R2-sound 2, `tools/retail_cases/R2_sound_2.py`): burst shots every 6 ticks and pistol shots, each sound at shot + 4, the countdown never flushed.
  - The pending slot is global, so the flush only acts with several gunners: a second shot within 3 ticks of a `$09` shot plays the earlier sound at once and schedules its own; a shot in the same tick as a type-67 shot plays the `$0A` and gets no sound itself. Shots in one tick are made in object order (party members 0..3):
    - `tflame` shooter on the lower index: the later shot flushes the `$0A`, which therefore plays in the same tick rather than on the next pass, and the later shot gets no sound of its own.
    - `tflame` shooter on the higher index: the other gun's `$09` is flushed in the very tick it was scheduled, so it plays together with its shot, and the `$0A` plays on the next pass.
    - A `tflame` gunner fires every 2 ticks, so while one is active every other gunner's `$09` is flushed early, at most 2 ticks after its shot.
    - Confirmed in the emulator (R3-sound 1, `tools/retail_cases/R3_sound_1.py` with `tools/retail_cases/_r3_sound.py`): two gunners over 34 volleys (more than 600 shots) matched a model of the code request for request (tick, id, slot and call site). Burst plus pistol: 19 flushed plays from `$131F0` in 300 ticks. `tflame` on member 0 with burst on member 1: same-tick shots at ticks 1, 9 and 15 each flushed the `$0A` in that tick, with no `$09` for those burst shots. Burst on member 0 with `tflame` on member 1: every burst `$09` was flushed.
  - **Level-ups during bursts:** each shot event gives the shooter +20 combat XP (`$12186`, before `gun_fire_shot`; a burst's skipped events too), so a long burst levels the shooter up, and the level-up requests `$1C` (jsr at `$1910A` / `$191A4`) among the gun sounds. This was the extra request at burst tick 34 in R2-sound 2 (R3-sound 1 volley A, same setup: return address `$19110`, id `$1C`, same tick).
  - **A pending shot sound freezes outside the main loop**, and plays late but is not lost. Two runs of game ticks skip `gun_sound_tick`:
    - `sub_1570`: 11 ticks of `use_queue_run` + `game_tick_objects` (`$157C`), not muted. Called at a level change (`$1AA58`; `cur_level` is set only afterwards, at `$1AA5C`, so these ticks run under the old level), when the leader is switched to a member on another level (`$1AD8E`), and on save (`$185DE`).
    - `sub_1B0A0`: runs on every `main_loop` entry (via `sub_1ACB2`, `$1AD26`), including right after `sub_1570`. It sets the `api_ee` mute `$2CCE6` and runs game ticks (`$1B0D0`) until the frame counter `$E14A` reaches 25 (below).
    - Confirmed in the emulator (R3-sound 3, `tools/retail_cases/R3_sound_3.py`): a burst shot just before a transit froze at countdown 1 for 11 old-level ticks and 42 muted ticks, and played 57 ticks after the shot instead of 4, on the new level. Poked countdowns behaved the same on transits 0 → 11 and 11 → 0.
- **Teleporter: one `$13` per member.** A teleporter requests `$13` once for each member it moves, from the teleporter module (`ttele+$282`, return address `$53D46`), all in one tick and one frame. Requests 1 and 3 go to AUD2/3, requests 2 and 4 to AUD0/1; the 3rd and 4th write the same LC/LEN/PER (sample 19, period 700) into a pair already set, so they add nothing. Sample 19 therefore plays on both pairs: two copies per stereo side, started 0.7–1.3 ms apart (each channel starts when its own 2-word silent block ends). Same pitch and length (0.775 s), but louder: RMS 1.25–1.5 times one request (about +2 to +3.5 dB), with a slight comb colouring. Two requests in one frame sound the same as four; only a single request is quieter. Confirmed in the emulator (R4-sound 1, `tools/retail_cases/R4_sound_1.py` with `tools/retail_cases/_r4_sound.py`): four requests per transit, same tick and frame; with only the first let through, plays rose by 1 and the burst was quieter (RMS 0.027–0.032 against 0.039–0.044); a two-copy fit of the four-request wav left 1–4 % residual.
- **The 11 `sub_1570` ticks at a level change are audible.** Old-level objects keep ticking, the mute is off, and their requests play normally. These ticks run undrawn at about 1 frame each, so they all pass within about 0.25 s of the exit sound. Then the tick counter stops for about 2.9 s while the new level loads, and the mute below follows. Confirmed in the emulator (R4-sound 3, `tools/retail_cases/R4_sound_3.py`): a monster's hurt sound `$0C` requested in those ticks (level byte still 0, mute 0) played in three of three trials, 0.48–0.62 s after the goto.
- **Muted after a level change**, the counterpart of Shadowlands' settling mute. `sub_1B0A0` sets the mute `$2CCE6` and clears `$E14A` and its own tick counter `$1B09E` (`$1B0A0..$1B0AC`). It then runs game ticks (`sub_1b0d0`: `game_tick_objects`, `sub_318a`, `sub_1b220`, `sub_1ae10`, `sub_1ae2c`, `use_queue_run`, `sub_fd2c`) back to back, with no frame sync, until the frame interrupt (`$E2CA`, `addq` to `$E14A`) has counted 25 frames (`cmpi #$19` at `$1B0C2`): 0.5 s PAL.
  - So the number of muted ticks is set by the CPU load of the destination level: about 41–44 arriving on level 11, 15–18 arriving on level 0 (`$1B09E`). Confirmed in the emulator (R4-sound 1, 2 and 3; matches R3-sound 3's 42, 15 and 42).
  - `$14E18` plays no part. It belongs to the view-scroll animation `sub_14c54` (set at `$14CC6`, cleared at `$14D26`; called from `sub_14b78` while the scroll step count `$14B76` > 0, set to 6 at `$14BE2`); while it is set, the frame interrupt clears `$E14A` and steps the scroll (`$E22A..$E242`). `main_loop`'s entry clears `$14B76` (`$1ACF0`) just before `sub_1B0A0` (`$1AD26`), and `sub_1b0d0` never calls `sub_14b78`, so `$14E18` is always clear during the mute.
  - As in Shadowlands, monsters present on arrival take their first tick in the mute, and their first-tick hurt sound (½, `monster_ai` `$175DA`, `$1760E..$1761E`) is lost. So are the `$00` requests the level's sliding doors (`tsdoor+$1D2`, `tnsdoor+$CE`) make in the first mute ticks on every arrival. Confirmed in the emulator (R4-sound 1, `tools/retail_cases/R4_sound_1.py`): on the first arrival on level 0 a monster hurt `$06` came in the first mute tick and did not play; on level 11 the doors requested `$00` at mute ticks +3 and +12 on every arrival, with no play.
- **Module sounds** (brick, slot and lock `$0C`, teleporter `$13`, pod sfx 3, area projectiles `$0D`): shadoworlds-mechanics.md.

## Bake
Everything is prerendered to FLAC at bake time; the engine plays clips and streams only.
- **Tracker music** goes through a swappable renderer (`bake --tracker`). `builtin` is `ll_formats::protracker::render`: ProTracker 2 effect semantics, PAL Paula clock, linear interpolation, no Amiga output filter, 60 % stereo separation (Amiga hard panning is 100 %), 48 kHz. One pass through the song is rendered; `loop_start` marks where the song jumps back to. "roofworlds": 3:00, looping back at 0:46.
- **Samples** are stored losslessly at their own rate and depth (Shadoworlds: 8-bit, 6,211 Hz; Shadowlands Amiga: 8-bit, at pitch slot 0, 5,067 Hz). Resampling is the player's job.
- **Pitch:** an effect that replays another's sample at another pitch (Amiga effects 21–32) is an entry in `audio.json` pointing at the same file with its own `rate`. `pitch_rates` lists the source's pitch slots in Hz, for call sites that pick one.
- **Choice of rendition:** digitised only. The DOS FM/MT-32 versions are not used (decided 2026-12-06: they sound bad and aren't worth decoding). Shadowlands baked from DOS media only is silent; Shadoworlds from DOS keeps its Sound Blaster effects (the Amiga's recordings) without music. Our own sound assets may come later.
- **Rendering the DOS FM music** (not planned; kept for reference) would need an OPL emulator (Nuked OPL3, LGPL, or ymfm, BSD) plus something to produce the register writes: either the original driver run in a small 16-bit x86 interpreter inside the bake, or our own player for the decoded format. A DOSBox raw-OPL capture (`.dro`) serves as the reference, not as bake input.

## Playback
Decided with the user 2026-12-13; code in engine.md (`ll_sim::sound`, `ll-audio`, the game's Sound).
- **Library:** kira (cpal output, Symphonia FLAC decoding). Kira resamples with its own interpolation, so the 5 kHz Amiga samples sound smoother than Paula's stepped output; a Paula-like bake (sample-and-hold upsampling, maybe the LED filter) is the alternative if that sounds wrong.
- **Requests:** at every retail call site of "Every event and its effect" below (Shadoworlds' own ids from "Shadoworlds Amiga effects in play" and shadoworlds-mechanics.md), the sim records the id and pitch slot retail asks for. Masked Shadoworlds ids (17, 18) stay silent, as in retail, because the bake has no such effect. Gun shots aren't requested: the guns aren't modelled.
- **A clean mix:** every request plays in full. Not modelled: the two channel pairs (the lost third effect and its pitch takeover, D-A3), the door repeat filter (D-A2), the frame-counted repeat test. The same effect twice in one tick plays once.
- **The settling mute** stays in spirit (D-A1): the level-entry tick and the next are muted, and monsters present at the entry never play their first-tick hurt sound.
- **Placement** (D-A5): panned by screen position, softer away from the view's centre.
- **Footsteps** at 0.35 volume, about −9 dB (D-A6, user 2026-12-13): at retail's level they stood out.
- **Music:** the title tune plays (looped) in the main menu, as retail's on its title screen, and fades out over 1.5 s when a game starts, as retail fades it at game start; `--music ID` plays a track in a game.
- **FLAC files:** flacenc wrote STREAMINFO's minimum block size from the short last block (e.g. 2810 against 4096), which made Symphonia take every file for variable-blocksize, refuse each frame header and fail at the end. The bake now writes min = max, as libFLAC does (importer.md).

## Effects in play (Amiga SKR, reviewed)
The SKR player is `sfx_request` `$2845A` (api `$EE`). `$28198`, cited above, is the VF build's address; in SKR that range is data.
- **Calling:** the caller pushes the effect id, then a pitch slot.
- **Variants:** ids above `$14` are translated through the table `$284F6` into (sample, slot):

  | ids | → sample, slot |
  |---|---|
  | `$15`, `$19`, `$1D` | 13, 2 |
  | `$16`, `$1B`, `$1E` | 3, 6 |
  | `$17`, `$1F` | 19, 2 |
  | `$18` | 17, 1 |
  | `$1A` | 3, 0 |
  | `$1C` | 20, 2 |
  | `$20` | 15, 1 |

  So fireball and waterball impacts sound the same, as do teleport/exit and pit fall.
- **Periods** `$284E6`: 700, 436, 1100, 1300, 1500, 1700, 1900, 132. **Samples:** 22 pointers at `$28544`.
- **Channels:** effects alternate between channel pairs. `sfx_request` increments `sfx_play_count` (`$28456`) and tests bit 0 of its low byte (`$28457`): odd counts play on channels 2+3 (`$28526`), even counts on 0+1. Every effect is still centred (one left and one right channel).
  - The test is `btst #0,d16(pc)` at `$284B0`. The 68000 takes the displacement word's address as the base, which gives `$28457`. (Listings before the fix in `tools/amiga_listing.py` showed `$28455`: capstone resolves `btst #n,d16(pc)` against the opcode word + 2.) **Confirmed in the emulator** (retail-checks P18): two effects in a row wrote AUD2/3, then AUD0/1.
- **No positional sound:** volume is fixed at 64, and nothing depends on where the event happens. **Confirmed in play** (retail-checks M11, longplays): there's no distance falloff.
  - Monsters off-screen or behind walls seem not to be heard. That fits the triggers rather than any audibility test:
    - hurt, blow and death sounds need contact with the party;
    - the alert sound needs a party member inside the monster's territory.
  - A monster's first-tick hurt sound (½) is muted for monsters present when a level is entered: their first tick falls in the settling ticks (below).
  - The alert is played before the line-of-sight test, so a monster behind a wall whose territory the party has entered could still be heard **[inferred]**.
- **The frame interrupt re-points all channels at a silent buffer every frame** while no music plays, so samples play once.
  - **Two overlapping effects both play in full**, each at its own pitch, because they land on different pairs. **Confirmed in the emulator** (retail-checks P18, `tools/retail_cases/P18_P19.py`): a plate sound (`$0C`, period 700, AUD2/3) and a show sound (`$15`, period 1100, AUD0/1) 5 frames later; the plate sound ran to its end at its own pitch and the combined burst lasted 0.57 s (0.10 + 0.47 s).
  - **A third effect** requested while the first still plays on its pair is lost, and its period takes over the playing sample at once (the remainder plays at the new pitch). `sfx_request` writes LC, LEN and PER without touching DMACON (`$2848C..$284CC` / `$28526..$2853A`); Paula uses a new PER at once but loads LC/LEN only when the current block ends. The frame interrupt puts `sfx_silence` and LEN=2 back on all four channels every frame (`$C6A0..$C6C4`), before the playing block ends, so the third effect is never loaded (it plays only if the busy sample ends within the same frame). **Confirmed in the emulator** (R1-sound 1, `tools/retail_cases/R1_sound_1.py`): plate `$0C` then two shows `$15` in one tick; all three reached Paula, but no burst was louder than a single show, the burst length was unchanged (0.574 s), and the plate's tail stretched to ≈0.29 s (period 700 → 1100).
- **Muted** during the settling ticks after a level entry (`sfx_mute` `$28458`, set and cleared by `level_settle_ticks` `$182AE`; `sfx_request` returns at once while it is set). The mute lasts 50 frames, not a fixed number of ticks: settle ticks run undrawn and as fast as the CPU allows, so the tick count depends on the level (30 on retail level 2, 262–263 on a 10-object test level; R4_movement_1, `tools/retail_cases/R4_movement_1.py`). Monsters on the level at entry take their first AI tick there, so their first-tick hurt sound (½, monsters.md) is never heard. Only monsters shown later by a gate grunt on appearing, about half of them. **Confirmed in the emulator** (retail-checks M7, `tools/retail_cases/M7.py`): 6 monsters present at level start played no sound; hidden monsters shown after settling grunted 38 times in 72 first ticks, all within 12 ticks of appearing.
  - This holds for every level entry, not just the start: stairs and exits reach `level_enter` too (`$17C9A` → `$17F8C` → `$18000`). **Confirmed in the emulator** (R1_monsters_3, `tools/retail_cases/R1_monsters_3.py`; R1-sound 3, `tools/retail_cases/R1_sound_3.py`): after the party walked into an exit to level 2, effects stayed muted for 30 ticks (on that level); three monster7 hurt sounds (`$06`) requested in settle ticks 0–2 were dropped, and nothing played.
- **Repeat filter:** it only ever catches effect 0. A sliding-door or portcullis sound is dropped if any effect was requested in the previous 9 frames (`sfx_frames_since` `$283F0` < 10; `sfx_last_id` `$283F2` is never written, so it stays 0). **Confirmed in the emulator** (retail-checks P19, `tools/retail_cases/P18_P19.py`): a door request 6 or 9 frames after a plate sound was dropped, one 55 frames after was played. So a door opened by a plate or lever through a delay-0 gate is always silent.
  - **Footsteps silence doors.** A footstep (`$11`) comes every 3 ticks while the leader walks, and the party (objects 0–3) ticks before every other object (object loop from `$FA72`). So a door due in a footstep's tick or the next one is always dropped; one due 2 ticks after is dropped below 10 frames. **Confirmed in the emulator** (R1-sound 2, `tools/retail_cases/R1_sound_2.py`): on a light test level (3.0 frames/tick) all 8 door sounds during a walk were dropped, about 7–9 frames after a footstep (the case reported 6–8; its frame counts read `$283F0` at the last poll before the drop and are probably 1 frame low).
  - **On a retail level about a third of door sounds survive while the leader walks.** Doors tick every 3rd tick on their own countdown (`+0x10` = 2 for every retail `tsdoor`, `tsdoor1` and `tnsdoor`, `+0x11` = 0 at load; the countdown at `$FAB4..$FAC0` runs only while the door is visible). The footstep cycle restarts from script position 0 with each walk started from another script (inside `party_walk_tick` `$1028E`, at `$102A0`: `clr $1D` when `+0x1C` becomes 1); the first step comes 5 ticks after the walk command, then every 3. So for one continuous walk a door falls a fixed 0, 1 or 2 ticks after a step: 0 and 1 are always dropped, 2 is usually heard. The door's 3-tick cycle is fixed (its ticks fell on one residue mod 3 in all 135 trials), so the phase is set only by the walk-start tick mod 3, which is uniform. A door in the first step's own tick is dropped like any other footstep collision (the footstep is requested first and `$11` is never filtered). Confirmed in the emulator (R2-sound 1 corrected; R3-sound 2, `tools/retail_cases/R3_sound_2.py`, level 1, 90 walks with a random 0–1.5 s wait): 0 of 29 heard at 0 ticks after a step (10 of them in the first step's tick), 0 of 26 at 1 tick, 27 of 35 at 2 ticks (dropped exactly when only 9 frames had passed, heard at 10–11); 27 of 90 overall. Walk-start phases were 35/26/29 (chi² 1.4, p ≈ 0.5); R2-sound 1's 14/20/11 split was chance. R2-sound 1's three trials counted as heard before the first step were first-step collisions, so its true count is 13 of 45.
  - **A door due before the first step is heard** when the walk starts from standstill: it is the first request in at least 39 frames. Only a door in the first step's own tick (walk + 5) is dropped. Confirmed in the emulator (R4-sound 4, `tools/retail_cases/R4_sound_4.py`, level 1): 39 of 39 doors at walk + 1..+4 heard; all 6 at walk + 5 dropped (in 4 of them both requests fell in one poll and were logged as one request and one play: the footstep's, since `$11` is never filtered).

**Every event and its effect:**

| Event | id (slot) | Where |
|---|---|---|
| wall removed by `destroy` | `$09` | `$2A3C` |
| gate **show** on a wall or carryable object | `$15` | `$2CBE` |
| thrown item lands | `$11` (6) | `$DA56` |
| footstep (leader, walk-script event 3, key F toggles) | `$11` (6) | `$FEFA` |
| party melee hit / miss | `$11` / `$10` | `$107EC` / `$107FE` |
| drinking at a fountain or from a flask | `$0B` | `$108B2`, `$1091C` |
| eating | `$12` (2) | `$10A00` |
| stepping into an exit | `$17` | `$10BC2` |
| throwing | `$04` | `$13682` |
| monster hurt (½) / alert (¼) / blow / death | module `+0x3A` / `+0x39` / `+0x38` / `+0x3B` | `$14D06`, `$14EC4`, `$15172`, `$15514` |
| level-up | `$1C` | `$164A0`, `$1653A` |
| `tdoor` swings | `$02` | `tdoor+$C6` |
| sliding doors, portcullis | `$00` | `tsdoor+$11A`, `tsdoor1+$11E`, `tnsdoor+$BE` |
| lever pulled / brick pushed | `$0C` / `$09` | `tlever+$D0`, `tbrick+$EA` |
| floor plate pressed | `$0C` | `tfswitch+$E6` |
| lock opens / coin accepted | `$01` / `$0A` | `tlock+$10E`, `tslot+$11E` |
| teleport (except projectiles sent to another level, destroyed silently) | `$17` | `ttele+$26C` |
| pit: a member falls / an object is moved | `$1F` | `tpit+$11A` / `+$144` |
| fireball impact, lightning strike / waterball impact | `$16` / `$1B` | `tfireb+$138`, `tlightin+$DA` / `twaterb+$F8` |

- **Monster sound bytes** (`+0x38..3B`): monsters.md.
- **Silent events:** bow shot, arrow hit, casting, freeze, mine, poison cloud, UNDEAD and UNLOCK bolts, party hurt and death, gate hide, stairs, sleep, taking, putting down, altar, level change.
- **No click sound:** the left-click sound code at `$ABE6` is dead.

## Open
- Shadoworlds Amiga: does a real exit (the main-program site `$125CC`/`$125D4`, run per member in the step routine) also give one `$13` per member in a single tick when the party stands in one cell, with the same double-pair sound as a teleporter? Only teleporters (`ttele+$282`) were measured.
- Shadowlands Amiga: if a new walk is issued while the leader is still walking, or within about 3 ticks of the previous walk's last footstep, does the footstep cycle restart, and can that last footstep drop a door due before the new walk's first step? R4-sound 4 started every walk from standstill.
- Shadowlands Amiga: does a teleport or exit with the whole party request `$17` once per member in one tick, the counterpart of SW's four `$13` (so the sound is louder through both pairs)?

### Undecidable from retail
The design calls on these are recorded in design.md ("Monsters and retail bugs: where we leave retail"); this list keeps the retail facts.

- **DOS `.CAL`/`.CRL` event data and instrument definitions; how the `.OVR` drivers turn them into OPL / MIDI.** A format-decoding task, not retail behaviour an emulator case can settle; it needs a reverse-engineering pass over `ADLIB.OVR` and `ROLAND.OVR`. Known interface: `int 60h`, AX = 0 stop all, 2 load (DX = buffer), 3 play CX (handle → DI), 4 stop DI, 5 (CX=1, fade?), 6 status, 9 at start-up. Design call: whether DOS FM/MT-32 renditions are worth supporting at all (the Amiga module is the default); if they are, run the original driver in an x86 interpreter plus an OPL emulator at bake time instead of decoding the format by hand.
- **Shadoworlds DOS sound: `M.BLK` entries 0–3 (music/effect format, driver interface: 8-entry jump table, function in BX), when `SW.EXE` uses samples vs FM/MIDI, and which `SW.EXE` event plays which effect.** Needs a `SW.EXE` reverse-engineering pass and DOSBox runs per sound configuration; the Amiga sampled effects are canon, and the 15 SB clips are the same recordings as the Amiga samples. The SB set has sample 18 (consume, masked and silent on SW Amiga) but not 17 (bare-handed hit, thrown-item landing); whether `SW.EXE` requests 4, 18 or 20 is part of this pass. Design call: whether the SW DOS FM/MIDI effects and "untitled tune" are wanted at all; if so, emulate the `M.BLK` 2/3 drivers rather than decode the format.
- **Atari ST music (YM chip) for Shadowlands.** Not needed (Amiga canon), and not answerable with what's installed (no Hatari). Disk 1 has no `M.K.` module and no "roofworlds" string; its references to the YM port `$FF8800` are floppy drive select (register 14, at 0x16B5E and 0x17340) and a routine that silences the YM (0x3F902: mixer register 7 |= `$3F`, volumes 8–10 cleared). Design call: none; only if an ST-faithful mode is ever wanted, boot `disk1.st` in Hatari and capture the title.
- **Spoken ending seen in longplays.** No build we have (Amiga VF/AGA/SKR, Atari ST, DOS) has speech: no sample is longer than 0.82 s, `end.dat` is a silent animation, and SKR's intro block has no samples. The longplay shows another release (perhaps CD32/CDTV) or a fan edit, which our emulator and listings can't examine. Design call: none (the Amiga SKR canon ending is silent); only if a richer ending is ever wanted.
- **In-level music seen in longplays.** Not in any build we have: the module is stopped at game start (`$5726`, `$5060`) and nothing restarts it; nothing writes the effect id `$5BEA`. Likely another release or edited video; our media can't tell which. Design call: whether to offer optional in-level music as a taste setting, off by default for canon.
