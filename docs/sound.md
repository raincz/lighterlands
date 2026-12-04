# Sound and music

Status: inventory done, formats partly decoded. Baked (`audio/`, importer.md): the Amiga title module and sampled effects, and Shadoworlds' sampled effects. Music and sound by Matt Furniss in both games.

## Summary

| Version | Music | Effects | Needs to play |
|---|---|---|---|
| Shadowlands Amiga | one ProTracker module, "roofworlds", embedded in the main program | 21 sampled effects (8-bit, 38 KB) in the main program, 12 more as pitch variants | a MOD replayer (4 channels, a handful of effects); the samples play as they are |
| Shadowlands DOS, AdLib | `TUNE.CAL`: "roofworlds" re-arranged | `FX.CAL`: 30 named effects | Furniss's sequencer format (open) + an OPL2 emulator |
| Shadowlands DOS, Roland | `TUNE.CRL`: own arrangement | `FX.CRL`: 30 named effects | the same sequencer format + an MT-32 emulator (Munt) and the user's MT-32 ROMs |
| Shadoworlds Amiga | ProTracker module "shadowworlds" (6 samples, 44.8 s, loops at 12.8 s) in the main program | the same effect player: 17 enabled samples (12 distinct recordings, apparently the Sound Blaster set's sounds: sizes match within a few bytes) + 11 variants | as Shadowlands Amiga |
| Shadoworlds DOS | `M.BLK` 0: "An untitled tune" | `M.BLK` 5: 16 digitised Sound Blaster samples; `M.BLK` 1: FM effects ("Laser Squad sound effects") | samples: nothing; FM: the driver's format (open) + an OPL2 emulator |

All the music in both Shadowlands versions is one piece: the title tune. It fades out when the game starts. There is no in-game music.

## Amiga: the main program's sound
Addresses are Amiga VF (`b1df4d90`, and the AGA-patched `0d3340e0`, which has the same layout; `$1000` = file offset 0); SKR is shifted (its module is at `$3AD74`).
- **The module** is a standard 4-channel ProTracker file (`M.K.`), 80,502 bytes, byte-identical in all three Amiga programs:
  - stored at `$3AAB2`; the entry code (`$17870`) copies (from `$33148`, displacement `$1FBD8`) to `$52A5E` first, so it runs from `$5A68A`;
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
  - it plays the sample on two channels at once (0+1, or 2+3 when bit 0 of `$28193` is set), so effects come out centred. It also compares the effect with `$28130` and a frame counter to drop quick repeats, but nothing we found writes `$28130`.
- **Shadoworlds' Amiga program** has the same player and table layout, at other addresses (player `$2CCE8`, samples from `$2CE4E`):
  - an extra mask (`move.l #$9FFEF,d2; btst d0,d2`) switches off effects 4, 17, 18 and 20: they are byte-identical to Shadowlands' samples of those numbers, left over;
  - effects 0 = 2 and 5 = 6 = 7 = 8 = 14 hold identical copies of one sample;
  - the module: "shadowworlds", 7 patterns, 6 samples named `ST-01:castlesp`, `guitarbass`, `rayguns`, `starbrasssusp`, `talking.spl`, `tsprinkle`.
- **Atari ST:** the ST main program has the same effect samples; no module (sources.md).
- **Per frame** (the routine needs re-locating: `$C408`, cited here before, is inside the visibility code; the frame interrupt is `$C612`, party.md): while no music plays, it parks all four channels on a 2-word silent buffer (`$28132`).
- **No speech:** none of the samples is longer than 0.82 s, the ending (`end.dat`) is a silent animation, and SKR's intro block (sources.md) has an animation and the module player but no samples. Longplays reportedly have an ending with spoken text, so another release may have it; which one is open.
- **Music in the levels:** the module only plays on the title screen in these builds; longplays reportedly have it in some levels (possibly edited in).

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
| 5 | 37,506 | **digitised effects:** u32 offset table (first = table length, 17 entries, last = end), then 16 Creative VOC type-1 blocks: 8-bit unsigned PCM, time constant `0x5F` = 6,211 Hz, 382–4,734 bytes each |

- **Devices:** the game picks AdLib or Roland by itself, with no setup screen (tried in DOSBox). `SW.EXE` offers `/m0` (no music), `/m2`–`/m7` (Roland or Sound Blaster IRQ) and `/r330`–`/r336` (Roland port).
  - **AdLib:** entries 2 and 3 are the drivers; both program the OPL at port 0x388.
  - **Roland:** no entry talks to the MIDI port; `SW.EXE` holds the 0x330 port constants, so its MIDI driver is probably built in. It sounds General-MIDI-like on DOSBox's emulated MT-32.
  - Entries 0 and 1 are therefore probably device-independent note data played by either driver (AdLib with the banks in 2/3, Roland as MIDI notes).
  - The FM/MIDI effects play as notes, often seemingly at random (perhaps footsteps or the cursor; the effects bank has `steps`).
  - `SW.EXE` also still names Shadowlands' `ROLAND.OVR`, `TUNE.CRL`, `ADLIB.OVR` and `TUNE.CAL`, which the CD doesn't have.
- The 12 names in entry 3's bank are probably the FM versions of the sampled effects; which sample is which is open.

## Bake
Everything is prerendered to FLAC at bake time; the engine plays clips and streams only.
- **Tracker music** goes through a swappable renderer (`bake --tracker`). `builtin` is `ll_formats::protracker::render`: ProTracker 2 effect semantics, PAL Paula clock, linear interpolation, no Amiga output filter, 60 % stereo separation (Amiga hard panning is 100 %), 48 kHz. One pass through the song is rendered; `loop_start` marks where the song jumps back to. "roofworlds": 3:00, looping back at 0:46.
- **Samples** are stored losslessly at their own rate and depth (Shadoworlds: 8-bit, 6,211 Hz; Shadowlands Amiga: 8-bit, at pitch slot 0, 5,067 Hz). Resampling is the player's job.
- **Pitch:** an effect that replays another's sample at another pitch (Amiga effects 21–32) is an entry in `audio.json` pointing at the same file with its own `rate`. `pitch_rates` lists the source's pitch slots in Hz, for call sites that pick one.
- **Choice of rendition:** where both exist, the Amiga module and digitised samples are the default and the DOS FM/MT-32 versions are an option, once decoded.
- **Rendering the DOS FM music** needs an OPL emulator (Nuked OPL3, LGPL, or ymfm, BSD) plus something to produce the register writes: either the original driver run in a small 16-bit x86 interpreter inside the bake, or our own player for the decoded format. A DOSBox raw-OPL capture (`.dro`) serves as the reference, not as bake input.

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
- **Channels:** every effect plays on **Paula channels 2 and 3** together. The channel choice tests the low byte of an `rts` opcode, which is constant, so the channel-0/1 path is unreachable.
- **No positional sound:** volume is fixed at 64, and nothing depends on where the event happens. **Confirmed in play** (retail-checks M11, longplays): there's no distance falloff.
  - Monsters off-screen or behind walls seem not to be heard. That fits the triggers rather than any audibility test:
    - hurt, blow and death sounds need contact with the party;
    - the alert sound needs a party member inside the monster's territory.
  - The alert is played before the line-of-sight test, so a monster behind a wall whose territory the party has entered could still be heard **[inferred]**.
- **The frame interrupt re-points all channels at a silent buffer every frame** while no music plays, so samples play once.
  - **[inferred]** An effect requested while another is still playing is mostly lost, and its period changes the playing effect's pitch at once (Paula latches pointer and length only at the end of a block).
- **Muted** during the settling ticks after a level entry (`$28458`).
- **Repeat filter:** it only ever catches effect 0. A sliding-door or portcullis sound is dropped if any effect was requested in the previous 9 frames (`$283F2` is never written).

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
- The `.CAL`/`.CRL` event data and instrument definitions; how the `.OVR` drivers turn them into OPL / MIDI.
- ~~Which game event plays which effect id~~ on the Amiga: done above. Still open for DOS (`MAIN.EXE`, `TYPES/*.OVR`) and `SW.EXE`.
- Shadoworlds entries 0–3: the music/effect format and the driver interface.
- Shadoworlds: when it uses samples and when FM/MIDI effects; the format of entries 0 and 1; the driver interface (an 8-entry jump table, function number in BX).
- Atari ST music (YM chip) for Shadowlands: format not looked at.
- Shadoworlds Amiga: which effect is which game event, and how its 12 recordings map to the 15 Sound Blaster clips.
