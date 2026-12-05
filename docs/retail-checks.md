# Retail checks: what to try in the game

Things the static analysis predicts but can't prove, phrased as something to do in the game and what to look for. Answer them by ID (e.g. "M3: yes, but…"). Each confirmed or refuted answer is folded into the doc named in the last column, and the item is then struck off here.

- **Version:** Amiga is canon; DOS is fine for everything except timing. The game logic is the same code, but DOS Shadowlands runs unpaced (party.md, "Timing in the DOS versions").
- **"Expect"** is what the code predicts. A different result is just as valuable.
- **Levels** are 1-based as in the docs; coordinates are map cells (x, y).
- **The DOS version is a poor witness:**
  - Its main loop is unpaced (only events and gates follow the clock), so hunger, monsters and everything else run at CPU speed. The T items and anything timing-sensitive need the Amiga version or a longplay.
  - DOS also seems to lack the Amiga's whole-party control (party.md, Commands: panel button 5 walks in formation, F1–F5 pick the formation).
  - Longplays (Amiga) answer many of these items; note the source with each answer.
- **Automated runs:** `tools/testmap.py` builds a test case as a replacement level 1 object list, which works for DOS and Amiga since `SPRITES.PAK` is identical. `tools/retail_harness.py CASE` runs it headless on the Amiga:
  1. boots FS-UAE under Xvfb with the Kickstart from `reference/rom/` and a patched copy of disk 2;
  2. clicks through to a quickstart game;
  3. reads the test objects' state straight from chip RAM, and saves screenshots.
- Items marked **(emulator)** need a debugger and can't be seen by playing; they are listed at the end.

## Timing (any one of these gives the tick rate)
| ID | Try | Expect | Doc |
|---|---|---|---|
| T1 | Cast LIGHT with a magic-level-0 character; time it until it starts to fade. | 2240 game ticks (2560 at magic level 1–2). Seconds ÷ ticks = seconds per tick. | magic |
| T2 | Freeze a monster with a caster below magic level 4; time how long it stays still. | ≈ 170 game ticks | magic |
| T3 | Carry a fresh wall torch (fuel 36), lit; time it until it goes out. | 3220 game ticks, dimming in steps near the end. A torch left on a wall never burns. | party |
| T4 | Time one food point dropping (or the whole bar). | 600 ticks per point, 42,000 for the bar | party |
| T5 | Level 1: time day, the short dusk, night and dawn. | 16250 / 60 / 16250 / 60 ticks; dungeons never change | party |
| T6 | Time click → a FIREBALL appearing, and click → HEAL taking effect. | ≈ 18 and ≈ 24 ticks; MINE and LIGHTENING ≈ 12 | magic |
| T7 | Sword swing vs bare-handed punch: which repeats faster? | 16 vs 14 ticks per blow | combat |
| T8 | Time the party crossing a known number of cells, and a monster walking. | party 0x20 per step; monster 16 units per AI tick | movement |
| T9 | **Shadoworlds** level 4 (the hub): pull a side room's switch and time until the pad's teleporters flash. | 20 s ⇒ ≈ 12 ticks/s; ≈ 14.5 s ⇒ the 3-frame cap | shadoworlds-mechanics |

## Monsters
| ID | Try | Expect | Doc |
|---|---|---|---|
| ~~M1~~ | ~~Lure a light-sensitive monster into darkness~~ | **Confirmed (DOS):** an Anubis held by torchlight stayed in the light and in its territory, then charged when the party came within reach. Folded into movement.md. | movement |
| M2 | Retreat into a one-cell-wide corridor from `monster1` or `monster4` (the Lyncher's level has none). | They can never follow, even in plain sight. | movement |
|  | *Partial (DOS):* level 7 `monster4` 12256 didn't follow through door 10808 (47, 1.5), but that door is both a one-cell opening and its territory's west edge (x 47–62), so either rule explains it. To separate: lure `monster4` 12255 (near (8.4, 17.3)) or 12257 (near (40.4, 50.1)), whose territory is the whole level, to a one-cell opening. |  |
| M3 | Let a chasing monster bump into a column, table or another monster. | It gives up, stands looking around, and notices you again only later. | monsters |
| ~~M4~~ | ~~Lead a monster away from its area~~ | **Confirmed (DOS, level 11):** an Anubis near the level 1 shortcut's landing fired at the party from inside its box but never came out of it (Anubis 12250's territory is x 43–53, y 8–32). Another Anubis approached and died in its own close-range explosions. | monsters |
| M5 | Break line of sight around a corner. | It walks straight on in its last direction, even past your corner. | monsters |
| M6 | Freeze a monster, then kill it while frozen. | It stays standing until the freeze ends, then dies. | monsters |
| M7 | Enter an area with mummies, Anubises or other monsters with sounds. | Each may grunt once without being hit. | monsters |
| M8 | Walk into a wandering monster (no attack order). | It turns on you; your character's animation may glitch (the code writes to the member, not the monster). | monsters, combat |
| M9 | Stand beside (not in front of) a big monster facing a wall. | It may swing at nothing. | monsters |
| ~~M10~~ | ~~Lure `monster4` over an open pit~~ | **Confirmed (Amiga, automated, `tools/retail_harness.py M10`):** `monster4` crossed its pit and reached the party; `monster7` fell, landed at the pit's destination with 0 HP, died and was freed. | interaction |
| ~~M11~~ | ~~Do monsters' sounds get quieter with distance?~~ | **Answered (longplays):** no falloff; off-screen monsters seemingly not heard, consistent with the triggers. Folded into sound.md. | sound |
| ~~M12~~ | ~~Fight the Lyncher at range.~~ | **Confirmed (longplays):** volleys of three, aimed at the party. Folded into monsters.md. | monsters |

## Combat
| ID | Try | Expect | Doc |
|---|---|---|---|
| C1 | Attack a monster that hasn't noticed you. | The first swing is cut short; the character turns and re-approaches. | combat |
| ~~C2~~ | ~~Attack in a corridor or diagonally~~ | **Confirmed (user's play experience):** members often swing at thin air or sidestep instead of hitting a monster they touch. Not to be reproduced (design.md). | combat |
| ~~C3~~ | ~~Order an attack on the farther of two close monsters~~ | **Accepted (user):** not tried, but expected, and friendly fire this way is plausible. Not to be reproduced (design.md). | combat |
| ~~C4~~ | ~~Try to kill a rat~~ | **Confirmed (user):** rats and the other small creatures can't be targeted or destroyed. Notable on level 4, where three members are locked in a room with a rat. | combat |
| C5 | Take small hits while the FORCE bar is full. | 1–2 damage hits leave HP alone and shrink FORCE. | combat |
| C6 | Get hit with the inventory open. | Does HP drop by more than the number shown? | combat |
| ~~C7~~ | ~~Equal fall damage~~ | **Not testable:** members land at different ticks (the formation keeps them apart), so the RNG has moved on between landings. | combat |
| C8 | Let the controlled character die. | **Seen (DOS): control passes to another member as soon as the body drops.** The static reading (`party_member_died` doesn't change the leader) disagrees, so some path was missed **[open; check on the Amiga]**. | party |
| C9 | Attack with a lit torch. | Up to 8 damage; the fuel drops faster. | combat |
| C10 | Shoot with the bow. | Its number drops by 1–3 per shot and it stops at 1. | combat |
| ~~C11~~ | ~~Lose the last member~~ | **Confirmed (user):** the game-over message, then a saved game must be loaded. Our own handling is in design.md. | combat |
| C12 | Resurrect a member at an altar. | It appears in the cell of whoever carried the bones, just in front of the altar. | combat |
| ~~C13~~ | ~~DOS melee damage against strong enemies~~ | **Explained:** a DOS-only bug in the armour cut (`jg` after `sbb dh,0`) makes every party melee hit against defence ≥ 31 deal exactly 1. Folded into combat.md. | combat |

## Magic
| ID | Try | Expect | Doc |
|---|---|---|---|
| S1 | Look at each new character's MAGIK LVL; give a FREEZE scroll to one below 4. | The scroll shows a blank icon and does nothing. | magic |
| S2 | Make a back-row member the leader and cast FIREBALL forward past a front-row member. | It explodes at once on the party. | magic |
| S3 | Cast HEAL on a member during its death animation. | Does it come back? | magic |
| S4 | Start a FIREBALL and drop the scroll at once. | Nothing is cast, nothing is spent. | magic |
| S5 | Lay a MINE next to you, wait, walk over it. | It explodes and hurts the party. | magic |
| S6 | Cast POISON CLOUD next to the party, and on mummies, `monster7` or the Lyncher. | The party takes damage; those monsters don't. | magic |
| S7 | Cast DARKNESS on a member holding a lit torch. | Its torch goes out; other members' torches stay lit. | magic |
| S8 | Hit a fire monster with WATERBALL and FIREBALL from the same caster. | Waterball does exactly 30 less (no element bonus). | magic |
| S9 | Click a floor spot behind a wall corner with LIGHTENING. | Does it strike there? | magic |
| S10 | Fire a FIREBALL into an active teleporter. | It comes out at the destination. | magic |
| S11 | Watch the caster after HEAL/LIGHT vs FIREBALL. | Faces down-left (5) vs the cast direction. | magic |
| S12 | **LIGHT seen in DOS:** the light dims gradually as its time runs out, and a recast during the dim phase keeps it dim for a long time. Retest with the caster at magic level ≤ 17 (6–17 gives the strongest light). | Per the code: constant intensity for the whole duration, then a short fade at the very end; a recast during the fade brings it back to full. Magic level 18+ reads past the tables (weak or odd light), which would explain the observation if the caster's level was cheated high. | magic |

## Party, light, inventory
| ID | Try | Expect | Doc |
|---|---|---|---|
| P1 | In a dark dungeon, hold a lit torch. | About a 5×5 diamond lit, with a dimmer rim. | party |
| P2 | Hold the attack/use panel button ~½ s with a torch in hand. | The torch lights or goes out with a short fade. | party |
| P3 | Put a lit torch in a chest and carry the chest. | Does the light follow smoothly, or lag? | party |
| P4 | Put a hurt character to sleep (inventory button). | Heals ~7× faster, gets hungry ~10× faster; any action button wakes it. | party |
| P5 | Character creation: watch the four bars. | Do they always sum to the same total? Does moving one move another? | party |
| P6 | Send one character down stairs alone; click its portrait. | The view stays with the others; the click switches the level, and the others freeze. | party |
| P7 | Leave a dead member's bones and take the other three down stairs. | Does the level change? | party |
| P8 | Examine a sign in a dark corridor without a torch. | The message box is black and unreadable. | party |
| P9 | Open a door, save, reload. | Still open? (Secret walls are reopened silently at load.) | party |
| P10 | Step on a plate that instantly shows something, and leave the level on the same step. | On return, the effect never happened. | logic |
| P11 | Inventory formation editor: lift a marker, drop it on another member's cell, close. | One member is in neither grid and stops following. | party |
| P12 | Keys: H, F, Esc, F1–F5, Help (after loading). | Pause; footsteps; portrait layout; formation presets; skip the load wait. | party |
| P13 | Screenshot each formation preset (F1–F5). | Single file, 2×2, line abreast, two pairs, wide square. | party |
| P14 | Lift an item in the inventory and right-click to close. | It lands at the feet of the character it came from. | interaction |
| P15 | Hold the FORCE button with a worn sword in hand. | FORCE fills continuously while held, the sword's condition drops; with a spent scroll, the reverse. | interaction |
| P16 | Other members' hand boxes in the inventory. | They vanish when the member is more than ¾ cell away in x or 1 cell in y. | interaction |
| P17 | Click a destination while the controlled character is falling into a pit. | The click is ignored. | party |
| P18 | Two sounds at once (a thrown item landing as a lever is pulled). | Only the first is heard, possibly at the wrong pitch. | sound |
| P19 | Open a sliding door or portcullis right after another sound. | The door is silent. | sound |

## Objects and puzzles
| ID | Try | Expect | Doc |
|---|---|---|---|
| O1 | Throw any item across a visible teleporter (level 6, the pair at (18.5,11.5)/(1.5,11.5)). | It vanishes, reappears ~1 s later at the other end and keeps flying. | interaction |
| O2 | Throw items over a pit, onto stairs. | Over a pit: flies across. Stairs: stops dead. | movement |
| O3 | Level 8, "firegod": pull brick 10944, throw a lit torch across the teleporter that appears at (53.5,21.5). | The three pits at (57.5, 20.5–22.5) close. | interaction |
| O4 | Level 10: all four on the plate at (22.5,10.5) or (25.5,10.5). | Seconds later three monsters and two keys (codes 8, 9) land on you. Three members don't trigger it. | interaction |
| O5 | Level 9: four on the plate at (32.5,22.5); then step off and on again. | The secret walls open the first time only (brick bug). | interaction |
| O6 | Level 8, "3 COINS": put coins one at a time on the plate. | Doors open after the third coin's teleporter flashes, before that coin visibly arrives. | interaction |
| O7 | Level 8, "STAND THE SACRIFICE HERE". | One character with an empty inventory triggers it; carrying a coin doesn't. | interaction |
| O8 | A wrong key on a lock; a silver coin in a gold-only slot. | Nothing happens, and the item is kept. The right key disappears. | interaction |
| O9 | Level 4 shop: "BREAD - 2 COPPER". | Two coppers give nothing; a third gives bread. | interaction |
| O10 | Restore a worn item at an altar, then try a second. | The first works and the altar goes dark; the second does nothing. | interaction |
| O11 | Click to take an item behind a monster or table. | The character stops at the obstacle and doesn't take it. | interaction |
| O12 | With a torch in hand, try to use it on a lock. | A lock isn't a target with a torch in hand. | interaction |
| O13 | Throw an item onto a visible teleporter while keeping the take cursor on it. | Does the pause disappear, or does the item stick? | interaction |
| O14 | Hold a sword and click where a chest's contents would show in the inventory. | Does anything happen? | interaction |
| O15 | Put an item on a weight plate, then take it off from the next cell without stepping on the plate. | Does what the plate triggered stay on? | movement |
| O18 | Level 4: the hidden brick at (32.5, 0) that opens the trapped room's wall (39.5, 6). Try other DOS versions, and the Amiga. | Works on the Amiga per the code. **Broken in DOS** (every copy we know: the user's old build is byte-identical to `gamedata/`), with identical data. Still to try on the Amiga. | logic |
| ~~O16~~ | ~~Level 13: the code-14 lock~~ | **Confirmed (DOS):** the ending plays. Folded into party.md. | party |
| ~~O17~~ | ~~Level 1 shortcut plate~~ | **Confirmed (DOS):** one ration thrown onto (11.5, 21.5) shows the teleporter and the chest. Folded into logic.md. | logic |

## Shadoworlds
| ID | Try | Expect | Doc |
|---|---|---|---|
| W1 | Pull an elevator brick and watch the door. | Does it close and stay closed until the jump, or close and reopen? | shadoworlds-mechanics |
| W2 | Enter a level with harmless roaming creatures. | They head straight for the party. | shadoworlds-mechanics |
| W3 | Watch shooting monsters approach. | They close in slowly and keep firing. | shadoworlds-mechanics |
| W4 | Shine the head lamp on a stasis pod for ~2 s. | It hatches a small alien that never shoots. | shadoworlds-mechanics |
| W5 | Fire a gun body with a frame-0 barrel; fire the pistol at a defence-60 monster. | Bursts; the pistol does nothing. | shadoworlds-mechanics |
| W6 | Give a walk order while a character fires. | It obeys at once. | shadoworlds-mechanics |
| W7 | Head lamp on: what does the beam follow? | The mouse, the walk target, or the facing? | shadoworlds-mechanics |
| W8 | Use a weapon recharge point twice. | It works once. | shadoworlds-mechanics |
| W9 | Stay on level 5 (jungle) and level 8 for several minutes each. | Only levels 8–10 (files) darken. | shadoworlds-mechanics |

## Emulator only (no visible effect in play)
| ID | Question | Breakpoint / watch | Doc |
|---|---|---|---|
| E1 | RNG seeding at power-on, new game, load (or: do two fresh boots play identically?) | `$35376` | monsters |
| E2 | Real ticks per second on a stock A500 | count `$FA52` calls per 50 frames | party |
| E3 | Does anything change monster `+0x14` bits 1/4 and `+0x07` bits 1/2/5 at runtime? | `$99E8`, `$99FA`, `$9A0C` | movement |
| E4 | `monster7` script 6 running past its end | `$11278`, type 37, `+0x1C = 6` | movement |
| E5 | Reach probe against a wall with a stale reach | `$11560` with Z=1; d4, a1 at `$115A6` | monsters |
| E6 | Thrown item from slot 7, or on its last tick, over a pit | `$3595C` at `$99E8`; `$99D6` | movement |
| E7 | Revert-on-release flooding the event queue on level 10 | count non-free entries at `$3537E` | logic |
| E8 | Thrown item frozen by a teleporter across a level change | `$358E6` slots after the switch | party |
