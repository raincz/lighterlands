# Shadoworlds mechanics compared with Shadowlands (retail, Amiga)

How the sequel's game logic differs from Shadowlands. The Shadowlands docs ([movement.md](movement.md), [monsters.md](monsters.md), [combat.md](combat.md), [magic.md](magic.md), [party.md](party.md), [interaction.md](interaction.md), [logic.md](logic.md)) are the baseline. Media, archives and the type table are in [shadoworlds.md](shadoworlds.md). This page describes the original only.

Addresses are the Shadoworlds Amiga main program (`sw-amiga-prog-c560ce7c`, loaded at `$1000`) unless marked **SL**. Names come from [symbols/shadoworlds-amiga.sym](symbols/shadoworlds-amiga.sym). "File NN" is `objects/NN.json` of the bake (1-based); the game's level index is NN − 1.

**Confidence.** Statements without a tag were read from the code and checked by an independent reviewer. Some parts of the draft weren't re-traced by the reviewer; they are tagged **[unreviewed]**. **[inferred]** and **[needs-emulator]** as elsewhere.

## Summary
- **Same engine.** 337 of 564 Shadowlands routines are identical apart from addresses, including all gate and event code, every object scan and the wall test, LOS, territory, the AI's wander states and the party walk.
  - The engine API block is at `$3C862`, entry for entry like SL `$32F5E`, plus one new slot: `$2C` hatches a pod alien.
  - Control blocks are `$B6` bytes (SL `$A2`).
- **No magic.** All spell code survives but can't be reached: no scroll is placed, and the book is a first-aid kit. **Guns replace it:** a gun body plus a barrel, or the pistol, each shot costing a charge. Recharge machines and batteries for a head lamp are new.
- **No FORCE pool and no water.** Food only.
- **Experience still works,** with steeper thresholds. The tech (magic) level can never rise.
- **Monsters react to being hurt,** and, through a kept setup bug, almost all of them turn on the party on their first tick.
- **Stasis pods hatch when lit.**
- **Pacing is SL's** on the Amiga (≥ 3 frames per tick). The "20 SECONDS" plaques imply the designers ran at about 12 ticks/s.

## Program and pacing
- **Entry** (`$1A82A`): relocates the image block by `+$15364`, copies the saved-state block (templates, ctrl blocks, globals) to runtime `$3E69E..$401F0`, and clears the rest. Initial values of runtime `A` in that block are at image `A − $3E69E + $57B00`.
- **a6 globals** sit `$24` lower than in SL (map flags `$1BCA(a6)`, current level `$24D0(a6)`, collision reference `$FC4(a6)` = `$3D826`).
- **Other globals:** object table `$40FF0`, leader `$3ED38`, current level `$3ED32`, dead mask `$3ED35`, event queue `$3E786`, use queue `$3E966`, script events `$3D620`, light dirty `$3C974`, frame counter `$3C8A2`.
- **New game** starts on level index 11 (file 12, the tutorial corridor).
- **Main loop and game tick:** the same order as SL (party.md). The game tick ends with one new step: the visor sync (below). Scroll steps run game ticks without events or gates, as in SL.
- **Pacing:** the flip `$1B388` waits ≥ 3 frames (≤ 16.7 ticks/s on PAL), like SL. The frame interrupt `$E1F4` is the only frame counter in play; a second handler, `$1932E`, is never installed. The object loop clears `+0x15` bit 7 ("drawn unshaded") before each module tick, so flashes last one object tick.
- **The plaques:** text 10570–10572, "JUNGLE / ICE / DESERT TELEPORT – 20 SECONDS AFTER ACTIVATION", file 04. Their gates use delay 30 (240 ticks); the teleport happens about 243 ticks after the pull. **20 s ↔ 243 ticks ≈ 12 ticks/s**, i.e. about 4 frames per tick on the designers' machine **[inferred]**.
  - **DOS `SW.EXE`** paces at ≥ 3 VGA-retrace frames per tick (party.md, unreviewed), which would be faster than that.
- **Day and night** (`$CEEA`): the same four phases and base light as SL, but **30 / 1625 / 30 / 1625 ticks**. They apply only when the level record's word `+0x24` ≠ 0 and the level index ≠ 4, which is **levels 7, 8, 9 (files 08–10)**.

## Movement
- **Same:** collision, the object scans, the party walk, detours, formation, pits and transit.
- **Monster step size per module:** module `+0x3C` bit 0 selects a ±32 step table (twice SL's ±16). Set on `monster1`, `monster4`, `tfireman`.
- **Bigger catch areas:** teleporters scan and are boxed `$60` (SL `$40`); the thrown-item flight scan uses `$60`.
- **Transit end and gate hide** wake all triggers on the level (`$116CA`).
- **Projectiles:** party gun shots fly at `$80` per tick (SL arrow `$40`); monster shots at `$40`.

## Monsters
**Same:** the AI `$175DA` and its states 0–4, 6 and 7, the d16 tables, LOS, territory, the pursuit speed-up, and `monster_alert` (still writing to the member's script).

**Changes:**
- **Separate AI random generator** `$17EF8` (own state `$17F10`, `$12345678`) for decisions, the blocked-walk turn, the hurt and alert sounds and the scan's start member. The ranged roll, the chase gate and the attack choice use the global one (`$1B4CA`, state `$3E77E`).
- **Hurt reaction** (`$18278`). When a monster's HP low byte changed and it is in state < 5, it targets the **nearest** living member on the level (`|dx| + |dy|`) and goes to state 5, with the ranged cooldown cleared.
- **First-tick aggro.** The SL setup bug that never initialises `+0x2E` is kept (`$3F5E`), and now feeds the hurt reaction. 87 of the 100 monster records start with `+0x2E` ≠ their HP's low byte. On their first tick they target the nearest member:
  - if that member is outside the territory, the monster drops back to looking;
  - if it is inside but not visible, the monster pursues it for up to 128 ticks.

  **Free roamers** (whole-level territory) therefore head for the party on level entry. Only the 13 `monster7` records are pre-set.
- **Chase:**
  - ranged threshold `T = ((10 − (aggr + 1))·8 + $0A) & $FF`, so a fire chance of 68–96 %;
  - **ranged monsters advance on only ¼ of their chase ticks** (`rng & 3 ≠ 0` → no step, no melee test).
- **Four ranged attacks** (module `+0x37` bits 0–3; `k = ((rng & $15) + 1) mod 4`, then the next set bit):

  | Bit | Spawns | Damage |
  |---|---|---|
  | 0 | `tflame` | attack + 8 |
  | 1 | `tfraz` | attack + 6 |
  | 2 | `tmissile` (bullet) | attack + 6 |
  | 3 | `tlaser1` (area) | attack + 5 |

  The monster is drawn unshaded on the firing tick.
- **Shots on melee blows:** `monster1` and `monster4` (module `+0x37` bit 4, table `$17B10`) also fire a `tfraz` on every melee blow that finds its target in reach, hit or miss.
- **Death explosions:** modules with `+0x37` bit 7 (`monster1`, `monster4`, `monster5`, `tmummy`) spawn a harmless `tlightin` flash when their death script ends.
- **Animation bytecode:** 17 opcodes (`$80–$90`, table `$132A2`), SL 11. New:
  - `$8B` branch on a UI bit;
  - `$8C` unsigned branch;
  - `$8D` / `$8E` set event bit 1 / 0;
  - `$8F` set ctrl `+0x3A` bit 2;
  - `$90` both.
- **Module table:**

  | Module | Box | `+0x27` | `+0x37` | `+0x3C` | Ranged | Notes |
  |---|---|---|---|---|---|---|
  | monster1 (drone) | 60 | 20 | 98 | 1 | `tlaser1` | double speed, shoots on blows, explodes, lit frames |
  | monster2 (snake) | 40 | 20 | 00 | 0 | — | |
  | monster3 | 40 | 28 | 00 | 0 | — | lost its light |
  | monster4 (probe) | 60 | 20 | 90 | 1 | none | double speed, shoots on blows, explodes; no longer immune to pits |
  | monster5 (mech) | 80 | 28 | 88 | 0 | `tlaser1` | explodes |
  | monster6 (larva) | 40 | 20 | 00 | 0 | — | |
  | monster7 (soldier) | 40 | 20 | 08 | 0 | `tlaser1` | |
  | tmummy (droid) | 80 | 28 | 88 | 0 | `tlaser1` | explodes |
  | trat (burrower) | 60 | 28 | 00 | 0 | — | **solid creature in SW** |
  | tfireman (pod alien) | 40 | 20 | 01 | 1 | (`tflame`) | lost its light; pod aliens never fire (`+0x07` cleared at spawn) |
  | tvalk, tanubis (android) | 40 | 20 | 08 | 0 | `tlaser1` | |
  | tlyncher | 80 | 28 | 04 | 0 | bullets | unplaced; the only undead |
  | talien2, talien3 | 80 | 28 | 08 | 0 | `tlaser1` | talien3 = the final boss |

  `+0x07` bit 7 (may fire) is set on 12/15 tanubis, 4/5 tvalk, 1/2 monster1, 12/16 monster5, 7/7 tmummy, 13/13 monster7, 4/5 talien2, 1/1 talien3, and no monster4.
- **999-HP records:** monster5 ×1, tmummy ×3, monster7 ×6, trat ×2, talien2 ×5, talien3 ×1.
- **Free roamers** (HP 30, harmless): monster6 ×17, monster2 ×4, monster3 ×3, tvalk ×4, trat, tanubis, monster7 ×1.

## Combat and guns
- **Same:** to-hit, party to-hit, the strength bonus, condition scaling, the d100 table, the monster damage table and the armour band cut. Melee weapons are byte-identical to SL (only the sword is placed).
- **No FORCE:** damage comes straight off HP (`$134AA`).
- **Melee:** a miss is silent; a hit plays `$10` with an item, `$11` with fists.
- **Guns** (command 6, `$15C74`):
  - the **pistol** (`tbow`, 29) refuses at charge 0;
  - a **gun body** (`tstock`, 65) in the hand with a **barrel** (`tbarrel`, 66) in slot 1 fires with script `$0C`;
  - anything else doesn't attack.

  Aim is 8-way. A firing member can take new commands (the fire scripts set ctrl `+0x3A` bit 2, cleared every tick), so a volley can be interrupted.
- **Each shot** (`$12CDC`) takes one charge (byte `+0x1E`) of the hand item, **before** the allocation, so a full object table still costs a charge. It also gives combat XP +20. Burst mode (ctrl `+0x3A` bit 3) fires at half speed with a reload counter. The shot's sound is scheduled with a short delay (`$131D8`).
- **The gun table** (`$1307A`, damage `$1316A`):

  | Body frame | Projectile | Barrel frame 2 | Barrel frame 0 | Damage with barrel 0 / 1 / 2 |
  |---|---|---|---|---|
  | 0 | `tflame` | `tflame1` (area) | burst | 6 / 12 / 15 |
  | 1 | `tmiss1` | `tgrenade` (area) | burst | 6 / 6 / 12 |
  | 2 | `tlaser` | `tlaser1` (area) | burst | 8 / 8 / 15 |
  | 3 | `tfraz` | `tfraz` (starts a frame later) | `tfraz1`, burst | 6 / 5 / 10 |
  | pistol | `tmissile` | — | — | 4 |

  Barrel frame 1 only changes damage. Removing the barrel mid-burst would read a `$FFFF` damage **[inferred]**.
- **Direct hits** (`tflame`, `tfraz`, `tfraz1`, `tlaser`, `tmiss1`, `tmissile`): damage `+0x1E − T[defence/10]`, with T the SL arrow table `0 0 1 1 2 3 4 5 5 6 7 0`, and no roll, XP or alert.
  - `tflame` and `tfraz1` do at least 1; the others nothing when ≤ 0.
  - **The pistol does 2 at defence 40–49, 1 at 50–59, nothing from 60.**
  - Defence ≥ 120 reads past the table.
  - A non-burst `tflame` or `tfraz1` can hit the same blocker twice.
- **Area projectiles** (`tflame1`, `tgrenade`, `tlaser1`): sfx `$0D`, then the SL area effect with the mine callback (no element modifiers), party included.
- **Recharging:** `twcharge` (76, "WEAPON RECHARGE POINT") refills a battery, gun body or pistol to full. **Each of the 3 machines has one charge.**
- **Experience** (`$190CE`):
  - combat XP from swings, hits and shots;
  - thresholds 300, 800, 1200, 1600, 2000, 2400, 2800, 3200, 3600 (tech 400, 800 … 3600);
  - the same gains as SL.

  **The tech level never rises:** only the unreachable spell code adds tech XP.
- **Bones** weigh 1. The **altar** (41, "REGENESIS ROOM") only revives dead members from their bones. 3 altars, with 3, 3 and 1 uses; one is shown by a coin slot.
- **Weapons in the data:**

  | Item | Count | Notes |
  |---|---|---|
  | gun bodies | 11 | frames 0–3 |
  | barrels | 12 | frames 0–2 |
  | pistols | 3 | |
  | batteries | 11 | |
  | swords | 4 | |

  Some lie in file 01's unreachable starfield stash (2 pistols, a body, 2 barrels, a battery). Level 4's monsters carry bodies and barrels. The start level has a sword and a battery in chest 11236.

## Magic: present but unreachable
- All 15 spell handlers, the cast command, the cast scripts and the area-effect code survive.
- Casting needs module `+0x25` bit 6: only `tscroll` has it, and none is placed. `tbook` lost it; in SW it is a first-aid kit holding flasks.
- The SL spell modules are kept but unused, except `tlightin` (rewritten as a harmless flash, used for monster explosions).

## Party, light, consumables
- **Templates:** HACKER, SOLDIER, SCOUT, MERC, with exactly SL's numbers. Character creation exists (`$1D1F4`, changed) **[unreviewed]**.
- **Metabolism:** food only. The water countdown is gone, so water stays 70. Regeneration every 700 ticks (100 asleep) still needs food > 0 and raises strength, or HP once strength is full.
- **Consumables** (`$12350`) **[unreviewed]**:
  - flasks by frame: 1 food +20, 2 HP +20, 3 strength +12 for 1300 ticks, 4 strength +6, ≥ 5 food +40;
  - food adds its `+0x1E`;
  - no water, armour or FORCE potions;
  - fountains (black wall screens) do nothing when examined.
- **Head lamp** (new):
  - **Toggle:** holding the panel button over 30 interrupt calls (SL's torch hold) toggles ctrl `+0x2A` bit 7, only with a charged battery in the inventory.
  - **Battery use:** one charge every 128 ticks; when none is left the lamp goes off.
  - **Light:** it lights cells around a beam point (bright within `$200`, then spreads of intensity `$0A`/`$14`) that moves toward ctrl `+0xA6` **[inferred: the aim or walk target]**.
- **Torches** still burn and light, but are no longer weapons. 20 placed; each level-4 side-room chest holds one.
- **Visor overlay:** each member owns a type-63 `tvisor` record that follows its position, facing and frame every tick. It is drawn unshaded unless the member's cell is dark and neither a flash nor the head lamp is on **[inferred: the helmet glow]**.
- **Light strips** (`tstrip`, 62) are lit emitters (`$24`) shown and hidden by gates (24 targets). `tnumbers` (75) is a wall marker; `tpipes` (77) is solid furniture.

## Interaction and puzzles
- **Unchanged code:** gates and events (including the latch, the every-pass revert and the brick's next-gate re-arm bug), `tfswitch`, `tlswitch`, `tpit`, `tdoor`, `tnsdoor`, `destroy`, `tkey` (9 icons), coins, food, `ttree`.
- **Sounds changed:** brick, slot and lock `$0C`; teleporter `$13`.
- **The code-14 lock still plays the ending:** the boss `talien3` 11163 (999 HP, defence 90, file 11) carries the code-14 key 11169 for lock 11158.
- **Signs** blink: a show starts the blink, a hide only blanks the screen.
- **Sliding doors** slide in 8 frames, one per tick (SL 4 frames every 3rd tick).
- **Teleporters** animate in 3 frames.
- **Specimen tubes** (`tcolumn` frames 9–11) animate; other furniture is never ticked.
- **Stasis pods** (`teggs`, 78; solid, ignored by pits and teleporters).
  - **Hatching:** a pod hatches after its cell has been **lit for 10 consecutive pod ticks** (20 game ticks); darkness resets the count. After 13 pod ticks of hatching frames it plays sfx 3.
  - **The alien:** `$181BC` (api `$2C`) spawns a type-58 alien at (x − `$40`, y + `$40`): HP 40, attack 3, whole-level territory. It never shoots.
  - **Where:** 26 pods (file 05 ×4, 06 ×10, 11 ×12). Light (a lamp, the head-lamp beam, a strip) wakes them.

### The hub teleporter (file 04)
This is the user's "modular teleporter": four plates, three switch rooms.
- **The pad:** floor plates 10522–10525 at (61.5, 23.5 / 25.5 / 27.5 / 29.5). They are **not** inputs of the teleporter gates; each only lights a strip beside it.
- **Three side rooms**, each behind a lifting door with a card reader, holding a wall brick (the switch), a plaque and a chest:

  | Room | Reader (code) | Brick | Plaque | Key for the reader | Destination |
  |---|---|---|---|---|---|
  | x 61–62 | 10554 (2) | 10546 | JUNGLE | 11010, in chest 11011 on file 07 | level 7 (file 08) |
  | x 58–59 | 10553 (1) | 10547 | ICE | 10839, in chest 10511 on file 03 | level 6 (file 07) |
  | x 55–56 | 10556 (0) | 10548 | DESERT | 10838, on the floor of file 06 | level 9 (file 10) |

- **Wiring:**
  - a reader opens its door 16 ticks after the key is used (keys are consumed);
  - each brick (self-reset after 1 tick) feeds four gates that **show its own four hidden teleporters, one per plate, after 240 ticks**, with revert-on-release.
- **The destination is whichever brick was pulled.** Anyone on the plates when they appear is sent there.
  - **Sequence:** brick on at T → the gate is latched, show queued → the show runs at T+241 and releases the latch, and the released gate queues the hide → T+242: members on the plates enter phase 1, and the hide is deferred → T+243: the pad hides itself and sends everyone in phase 1.
  - **Every elevator** (delay 3) works the same way: shown at T+25, sent at T+27.
  - **Re-pulling** a brick during the 240-tick wait does nothing (the gate is latched).
  - **If two sets appear on a plate at the same tick,** the later-indexed teleporter sends the member: DESERT beats JUNGLE, and ICE never gets to scan.
- **Implied progression [inferred]:** key 1 (file 03) → ICE → file 07 holds key 2 → JUNGLE → file 08; key 0 (file 06) → DESERT → file 10.

## Needs an emulator (and how to see it by playing)

| Question | In play |
|---|---|
| **Tick rate from the plaques** | On file 04, pull a side room's switch and time until the pad's teleporters flash: ≈ 20 s means ≈ 12 ticks/s; ≈ 14.5 s means the 3-frame cap. |
| Elevator door after the pull | When an elevator brick is pulled, does the door close and stay closed until the jump, or close and reopen? (The door gate's revert queues an "open" at T+18.) |
| First-tick aggro | On entering a level, harmless free roamers head straight for the party. |
| Ranged monsters | Shooting monsters close in slowly (a step on ¼ of their chase ticks) and keep firing. |
| Pod hatching | Shine the head lamp on a pod for 2 s: it hatches a small alien that never shoots. |
| Guns | A frame-0 barrel fires bursts; the pistol barely scratches defence 50+ and does nothing from 60. |
| Interrupting a volley | While a character fires, give it a walk order: it obeys at once. |
| Head-lamp beam | Does the beam follow the mouse, the walk target, or the facing? |
| Recharge machines | Each works once. |
| Day and night | Only files 08–10 darken; file 05 (jungle, level 4) never does. |
