# Monsters

Monster types: `monster1`–`monster7` (31–37) and `tmummy`, `trat`, `tfireman`, `tvalk`, `tanubis`, `tlyncher` (56–61). All share one engine AI (`$14CCE`, reached through `$6E(a6)` from each module's tick handler). The modules contribute sprites, animation scripts and class flags. Addresses refer to Amiga SKR main.

## Record fields (per instance)

| Field | Meaning | Source |
|---|---|---|
| +0x08 | facing 0–7 (turns are ±2) | AI, script cmds 83/88/89 |
| +0x12 / +0x13 | roaming range x / y (cells) | territory check `$15474` |
| +0x16 | object id of the **carried item**, dropped on death (−1 none). All 80 resolve to items at the monster's position (keys, food, weapons, coins…). | data cross-check |
| +0x1A | weight (as for every object) | floor switch |
| +0x1B | level (absolute 0-based in the file; relative at runtime) | — |
| +0x1C / +0x1D | current animation script / position | interpreter `$11278` |
| +0x1E / +0x1F | home cell x / y | `$15474` |
| +0x20 | **hit points** (999 = effectively invulnerable) | damage routines `$14440`.., `$DA0C` |
| +0x22 | defence (hi byte) | to-hit `$115BE` |
| +0x23 | melee damage class (index into `$151B8`) | `$1517A` |
| +0x24 | attack skill: to-hit and ranged attack power (projectile damage = attack + 3) | `$115BE`, `$155C2` |
| +0x25 | high nibble speed (step delay `(10−n)·4`), low nibble aggression (attack chance/timer; ≥8 enables a module-flag behaviour) | `$155AA`, `$14F58` |
| +0x28 / +0x2A | AI counters | — |
| +0x29 | AI state (initial value in the file): 0 wander/look, 1/2 turn, 3 walk, 5 chase, 6/7 ranged, 8 melee | jump table `$14D24` |
| +0x2B | targeted party member | — |
| +0x2C | sighting bias (byte) | `$14F48` |

Records with `+0x12 = 0x4040`, HP 30 and `+0x2C = 0x1000` are mostly hidden monsters that gates spawn with "show".

## Movement and appearance
- Positions are free, in 1/256 cell. A walk step is 16 units (1/16 cell) along one of 8 directions. Screen position is exactly (x+y)/16, (y−x)/32 (`$D740`), so there's no cell snapping.
- **Footprint:** half-extents x = module `+0x20`, y = module `+0x1E` (swapped when direction bit 1 is set). Examples: humanoids and rats 0x40 (¼ cell); `monster1`, `monster4` and the Lyncher 0x80 (a full cell, so in one-cell corridors they must be centred to move). Movement keeps the whole box clear of wall edges (`$9860` → `$9B98`).
- **Four facings only:** pixel banks come in direction pairs and the blitter (`$D7CA`..) has no mirroring, only screen-edge clipping variants. Diagonal headings show the neighbouring cardinal image set, as in the original.

## Combat
- **To-hit** (`$115BE`): `clamp(50 + 2·attack − (defence − 25), 1, 99)` vs. a d100 roll. Attack is halved when record `+0x07` bit 6 is set.
- **Melee damage** by class (`base`, `spread`):
  `(0,2) (1,3) (0,6) (1,5) (0,10) (0,20) (0,30) (0,40) (8,50) (8,60) (10,70) (10,80) (10,90) (10,100) (50,200) (100,300)`
- **Ranged:** module byte `+0x37` bits 0–2 select the available attacks (`$155C2`, `$15620`, `$1569C`). They spawn projectile objects such as `tfireb` (17) or `tpcloud` (46), with damage `attack + 3` in the projectile's `+0x1E` and the shooter in its `+0x20`.
- **Area damage** (spells and explosions, `$14440`/`$14490`/`$144F0`, via a pointer at `$3314A`): a 5×5 cell pattern; `d − (d/4)·falloff`. Module flags `+0x25` bits 1 and 7 halve, quarter or boost the damage per element (resistances). Party members (type 0) take damage into their character sheet (`+0x16` → `+0x44`) instead of `+0x20`.

## Animation scripts (module `+0x02`)
Module `+0x02` holds the offset of a table of up to 7 word offsets (script per animation: idle/walk, attack, hit, die, …), followed by a bytecode:

| Byte | Meaning |
|---|---|
| `00–7F` | show frame n (record `+0x0A`), next tick continues |
| `80 d` / `81 d` / `82 d` | x / y / z += d |
| `83 f` | facing = f |
| `84 d` | jump by d |
| `85 s` | switch to script s |
| `86 b` | raise event bit b in `$33D40` (bit 0 script finished, bit 1 the blow lands, bit 2 …) |
| `87 t` | wait (record `+0x10` = t) |
| `88` / `89` | turn left / right |
| `8A p d` | with probability p/256 continue, else jump by d |

## Notable instances
- **The Lyncher** (`tlyncher`, level 13): 999 HP, attack 90, defence 90, damage class 15 (100–300), roams the whole level. It carries the only **code-14 key**, and code 14 is the lock code with special engine handling (clears `$3E(a6)`), so probably the endgame lock.
  - Beatable as designed. According to the user's playthrough knowledge it fires fireballs in volleys (party-wipe risk). The intended approach is to freeze it with the immobilising spell, then melee it with late-game weapons (40–50 per hit with the right character), which gets through 999 HP in a few rounds.
  - 999 HP is a tough-boss value, not an invulnerability marker.
- Past the Lyncher, level 13 has six `monster4` (likely the "minotaur-like" creatures; 87–201 HP, attack 40–90, damage up to 100–300) guarding the way to the final door. This matches the user's recollection.
- 999 HP also appears on `monster2` (27 instances), `monster6` ×6, `tfireman` ×3, `monster7` ×2, `monster4` ×1.

## Open
- Meaning of `+0x2C` beyond the sighting bias, and of event bit 2.
- Monster-specific module flags (`+0x24`/`+0x25`/`+0x36`/`+0x37`) in full.
- The party side of combat: weapon and spell damage, the freeze spell's effect on the AI.

## Facings in the sprite data
- **8 image sets:** used only by the projectiles and spell effects (`tfireb`, `tmissile`, `twaterb`, `tnonmat`, `tunlock`) and `tplayer`.
- **4 image sets:** all monsters, crows included. Their 12 frames per set are a flap cycle, an attack and gliding poses; the banking can look like a diagonal turn.
- **Crow shadow:** crow frames include the bird's ground shadow, far below it. That matters once monsters get real heights.

## Port differences in the scripts (open)
The DOS modules' script blocks differ from the Amiga ones in a few bytes beyond the word table (which is little-endian on DOS), in both games:
- most monsters' first `8A 80 d` has d = 3 on DOS and 4 on the Amiga (monster4, monster7, tanubis, tfireman, tlyncher, tmummy, tvalk); the interpreter follows the Amiga's `$11278`, so whether the DOS port counts the jump from another position is open;
- padding bytes between the table and the code, and one trailing byte (monster5; tfireman's block is a byte shorter on DOS).
