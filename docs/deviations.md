# Deviations from retail

The roster of every place where our game does something other than retail Shadowlands (Amiga SKR, canon) or Shadoworlds (Amiga). The retail docs describe the originals exactly; this page only lists where we leave them, and links the retail section that describes each behaviour.

**The blanket rule** ([design.md](design.md), "Monsters and retail bugs: where we leave retail"): any retail bug that corrupts state, loses events or player input, or crashes is fixed; quirks that shape tactics stay as retail character.

**Status:**
- **decided:** a call by the user, recorded in design.md or, for single items, in this roster.
- **rule:** falls under the blanket rule, so it is fixed without a separate decision.
- **open:** to be decided as implementation goes; the reason is given.
- **parked:** balance or tuning, undecided (see [Parked for tuning](#parked-for-tuning)).
- **kept:** a retail quirk we deliberately reproduce (see [Kept retail quirks](#kept-retail-quirks)).

**IDs** are stable: `D-` + an area letter + a number. Numbers are never reused; a dropped entry is struck through, not renumbered. Area letters: C controls, P party, F combat (fight), S magic (spells), M monsters, O movement and objects, G puzzle logic (gates), L light, A sound (audio), T table overflows, V presentation (view), W Shadoworlds, X DOS-only bugs, K kept quirks, B parked balance. Retail-check IDs (C3, P11, …) refer to [retail-checks.md](retail-checks.md); case files are in `tools/retail_cases/`.

## Controls and commands

| ID | Retail | Ours | Why | Status |
|---|---|---|---|---|
| D-C1 | An attack order swings at the first creature in a thin slab in front of the member, not the one clicked; ordered onto the farther of two monsters, every blow lands on the nearer one (C3). [combat.md](combat.md) (Arrival) | The member gets to the clicked monster and hits that monster. | design decision | decided |
| D-C2 | On DOS, members often swing at air or sidestep instead of swinging; not reproduced on the Amiga, cause open (C2). [combat.md](combat.md) (Reach gap) | Never. | design decision | decided |
| D-C3 | No pathfinding: every party move is a straight line that stops at the first obstacle, and any blocked step cancels a take, put, operate, use or examine (O11). [movement.md](movement.md) (Walking), [interaction.md](interaction.md) (The approach point) | Party orders (walk, take, use, attack) find their way. | design decision | decided |
| D-C4 | Object 4 can't be attacked by a click: the bound `$44F10` treats it as a party member and builds a walk. Real play reaches it on level 2 (R4_party_1). [party.md](party.md) (Commands and the leader), [combat.md](combat.md) (The attack) | Any creature can be attacked. | lost input | rule |
| D-C5 | A command for a busy member (script ≥ 2) is dropped, not deferred; a full 6-entry command queue drops it too. [party.md](party.md) (Commands and the leader), [movement.md](movement.md) (Party members) | A command for a busy member waits until it is free; a newer order for the same member replaces it. Nothing is dropped. | lost input | rule |
| D-C6 | A walk order can't call a member off an attack target: the target's position overwrites the walk target until the target dies, vanishes or is carried. Shadoworlds the same for melee and gun volleys (W6, R2-3). [combat.md](combat.md) (The order sticks), [shadoworlds-mechanics.md](shadoworlds-mechanics.md) (Combat and guns) | A new walk order replaces the attack order. | lost input | rule |
| D-C7 | Level entry clears the command queue, so commands issued just before a level change are lost. [party.md](party.md) (Level persistence) | Pending commands survive the switch. | lost input | rule |
| D-C8 | Clicks while the leader dies, revives, climbs stairs or falls are dropped, not queued (P17). [party.md](party.md) (Level persistence, Housekeeping) | The click is queued and runs once the leader can act. | lost input | rule |
| D-C9 | A held button re-issues walk and attack every frame (about 30 commands in 0.6 s). Against a cut-short target this clears the leftover tick period, so held punches land every 5–6 ticks instead of 7–9 (R3_party_1c). [party.md](party.md) (Pacing), [interaction.md](interaction.md) (From click to action) | A held button issues its command once; holding repeats only where the hold has its own meaning (torch on/off, the FORCE button). | exploit from input handling | rule |
| D-C10 | Game over shows "YOU HAVE FAILED IN YOUR QUEST" and only offers to load a saved game; there is no new-game restart (C11). [combat.md](combat.md) (Game over), [party.md](party.md) (Loading) | Game over returns to the main menu. Offering the latest save can come later. | design decision | decided |

## Party

| ID | Retail | Ours | Why | Status |
|---|---|---|---|---|
| D-P1 | No real tick rate: Amiga Shadowlands runs at most 16.7 ticks/s and slows with load (about 12 in dungeons), DOS Shadowlands runs unpaced. [party.md](party.md) (Time) | One fixed rate, tuned by play-testing. | design decision | decided |
| D-P2 | Every view scroll stops the game for about 1.9 s with one game tick (E2). [party.md](party.md) (Main loop) | No stall; the world keeps ticking at the fixed rate. | follows from D-P1 and the free camera | decided |
| D-P3 | Formation editor: after a swap, closing the inventory writes the held marker over the member just placed. One member ends up in neither grid and no longer follows (P11). [party.md](party.md) (Formations) | The swap keeps both members in a grid. | state corruption | rule |
| D-P4 | A failed take of a hidden object leaves it marked carried (the carried bit is set before the hidden test). [party.md](party.md) (Inventory) | A failed take changes nothing. | state corruption | rule |
| D-P5 | Death zeroes armour but keeps the stored shield value (ctrl `+0x4D`) although the shield is dropped; when a revived member's boost expires, armour becomes the old shield's value **[inferred]**. [combat.md](combat.md) (Armour) | Armour is always the worn shield plus active boosts. | stale state | rule |
| D-P6 | Giving: the other members' hand and shield boxes are recomputed only when the inventory screen redraws, so a member who walks out of range keeps its box (P16). [interaction.md](interaction.md) (Containers, giving, FORCE) | Range is checked when the item is given. | stale state | rule |
| D-P7 | A leader who leaves the level is replaced by the lowest-numbered member still present, dead or alive. With a dead member's bones left behind, leadership ends on the dead member and the game stays on that level until a living portrait is clicked (P7). [party.md](party.md) (Commands and the leader, Levels) | Leadership passes only to living members; the game follows the living party. | stranded input | rule |
| D-P8 | Level entry runs undrawn, muted settle ticks until 50 frames have passed (30 on level 2, 262 on a light test level). Objects, monsters, plates and gates all act in them; the player sees only the result. [party.md](party.md) (Level persistence), [movement.md](movement.md) (Pits, teleporters, floor switches) | No undrawn ticks; the level starts on its first drawn tick. | events hidden from the player | rule |
| D-P9 | The ending plays, then the program hangs on the last picture (O16). [party.md](party.md) (Winning) | After the ending, back to the main menu. | stuck program | rule |

## Combat

| ID | Retail | Ours | Why | Status |
|---|---|---|---|---|
| D-F1 | `monster_alert` writes `$0100` into the party member's script, not the monster's (a register slip). A blow on a monster not in melee (frozen, or the member outside its box) is cut short: the blow counts, the follow-through doesn't play, the member re-arrives and swings again (C1, M8, R1_movement_7). [monsters.md](monsters.md) (Reactions to the party), [combat.md](combat.md) (The swing) | The alert changes only the monster; swings play in full. Implemented 2026-12-06: `monster_alert` changes only the monster (`tests/chase.rs`). | state corruption | rule |
| D-F2 | A cut swing leaves the member facing 7 (weapon) or 0 (fist) and its tick period at 1. [combat.md](combat.md) (The swing, Leftover state) | Fixed with D-F1. | stale state | rule |
| D-F3 | When an armour boost (potion or spell) expires, armour is reset to the shield value, discarding any other boost still running. Strength likewise resets to max. [combat.md](combat.md) (Armour), [magic.md](magic.md) (ARMOUR and STRENGTH) | Each boost removes only its own amount. | lost state | rule |
| D-F4 | HEAL landing during the death animation restores HP, but the death still runs: the whole inventory is dropped, then the bones revive the member next tick without an altar charge (S3). [magic.md](magic.md) (Target spells), [combat.md](combat.md) (Death and resurrection) | A HEAL that lands before the death completes cancels it: nothing spills, no free revival. One that lands after does nothing, as in retail. (The window is about 10 ticks, so this rarely matters.) | inconsistent state | decided |

## Magic

| ID | Retail | Ours | Why | Status |
|---|---|---|---|---|
| D-S1 | The area effect has no level test: a blast hits away members and teleported creatures standing on the same coordinates on other levels (R1_magic_3, R2_magic_1). Whether a teleported creature is hit depends on its module being loaded; otherwise the creature test reads low memory through a `$FFFFFFFF` module pointer (R3_magic_1b). [magic.md](magic.md) (The area effect) | Area effects hit only objects on the level where they happen. Implemented 2026-12-06 for missile bursts (`World::area_damage`, `tests/combat.rs`). | state corruption | rule |
| D-S2 | An away member brought to HP 0 that way can't die, be healed or be given anything; it dies on any switch to its level (R1_magic_3b, R2_magic_2). [magic.md](magic.md) (The area effect), [party.md](party.md) (Levels) | Can't arise once D-S1 is fixed. | state corruption | rule |
| D-S3 | MULTI WATERBALL doesn't free its second ball when the third can't be allocated, leaving a half-built record with stale fields **[inferred]** (MULTI FIREBALL frees it). [magic.md](magic.md) (MULTI balls) | Frees it, as MULTI FIREBALL does. | state corruption | rule |
| D-S4 | While a member's LIGHT is rising or fading, its light duration, armour and strength timers don't run, so boosts last longer by the rise and fade time (T1). [magic.md](magic.md) (Party effect timers) | Each timer runs on its own. | stale state | rule |
| D-S5 | At release the stored scroll is cast whatever the hand now holds; spent state and level aren't re-checked. Only an empty hand cancels (S4). [magic.md](magic.md) (Release) | The cast happens only if the scroll the order named is still in the caster's hand and not spent; otherwise nothing is cast or spent. | casts an item no longer in hand | rule |
| D-S6 | UNLOCK's side test reads the bolt's own y sub-cell byte where it probably meant the target's **[inferred]**. No UNLOCK scroll is placed. [magic.md](magic.md) (Effect objects) | Tests the target. | wrong field | rule |
| D-S7 | The UNDEAD bolt heals a non-undead creature by its full damage with no cap. [magic.md](magic.md) (Effect objects) | Healing is capped at max HP. | overflow | rule |

## Monsters

| ID | Retail | Ours | Why | Status |
|---|---|---|---|---|
| D-M1 | Rats (levels 2–5) can't be targeted or hurt, yet find a target and bite it forever, draining FORCE and then HP (C4, R1_monsters_1). [monsters.md](monsters.md) (Rats), [combat.md](combat.md) (Rats are immune) | Still unkillable, but afraid of light (they shun lit cells and run from light) and members can climb onto tables and chairs out of reach. | design decision | decided |
| D-M2 | The 999-HP scorpions (`monster6`) and snakes (`monster2`) on levels 8–11 bite for 100–300 and take hundreds of melee blows. [balance.md](balance.md) (What looks broken) | A well-aimed fireball or two kills one (HP and defence brought in line); light-shy like the rats, deadly in the dark. | design decision | decided |
| D-M3 | A monster's melee target is re-picked every bite as the lowest-index member in front; a free rat follows its target across the level (R2_balance_1, R2_balance_3). [balance.md](balance.md) (Undecidable from retail), [monsters.md](monsters.md) (State 7) | A monster keeps a viable target and pursues it, switching only when a closer target makes it worthwhile. Implemented 2026-12-06 for the melee reach search: the target first, then the lowest index in reach (`tests/chase.rs`); a chase still retargets the member that blocks its step, and an alert the member who bumps it. | design decision | decided |
| D-M4 | Reach probe: when the slab touches a wall edge, it skips member 0 and tests members 1–3 against a stale, huge reach, so a `$80` monster retargets a far member and swings at nothing (M9, E5). [monsters.md](monsters.md) (State 7, Quirk at walls) | A wall between monster and member means nobody is in reach. Implemented 2026-12-06 (`World::in_reach`, `tests/chase.rs`). | stale state | decided |
| D-M5 | A monster alerted out of its ranged attack keeps script 6; the chase plays it on past its end. For `monster7` that runs into code and crashes (Guru `#0000000B`), reachable by a timed hit-and-run (E4, R1_movement_6). [monsters.md](monsters.md) (Leftover script, Animation scripts), [movement.md](movement.md) (Scripts don't move monsters) | The leftover script is reset after an alert. Implemented 2026-12-06: an alert switches a leftover script to the walk (`tests/chase.rs`). | crash | decided |
| D-M6 | Scripts have no terminator: every script 2 runs on past its end event into script 3 and then code; a leftover idle script plays on cosmetically during the chase. [monsters.md](monsters.md) (Animation scripts) | Fixed with D-M5: a script never runs past its end. Implemented 2026-12-06: a script wraps to its start at the next script's offset (`anim.rs`, `tests/chase.rs`). | crash risk, stale state | decided |
| D-M7 | The level setup meant to initialise `+0x2E` (HP low byte at the last tick) tests the wrong pointer, so it never does. On its first tick a monster plays its hurt sound with probability 1/2. [monsters.md](monsters.md) (Record fields, Top level) | `+0x2E` starts at the HP's low byte. | uninitialised state | rule (Shadoworlds: see D-W3) |
| D-M8 | The pursuit speed-up isn't undone when pursuit is left through a party bump; it stays until the next normal exit. [monsters.md](monsters.md) (State 6) | Any exit from pursuit undoes it. Implemented 2026-12-06, also for an alert during the pursuit (`tests/chase.rs`). | stale state | rule |
| D-M9 | The object table is fixed: a monster's ranged attack finds no free record and fires nothing when it is full, and a volley's side balls are skipped unless two more are free (`$11120`, `$156FA`). [monsters.md](monsters.md) (State 8, Attacks) | No object limit: every attack fires in full. Implemented 2026-12-06 (`World::alloc_object`). | lost event | rule |

## Movement and objects

| ID | Retail | Ours | Why | Status |
|---|---|---|---|---|
| D-O1 | A teleporter-frozen thrown item keeps its flight slot; nothing frees it on a take, put or re-throw. One item can hold several slots (they all move it at once), and with all 8 leaked every throw becomes a drop at the thrower's feet (R2_interaction_2, R3_interaction_1). [interaction.md](interaction.md) (Taking a stuck item), [movement.md](movement.md) (Throw) | Take, put and throw end the item's flight; an item has at most one flight. | state corruption, lost input | rule |
| D-O2 | Across a level switch the leaked slot keeps the old record address and flies whatever object now holds that record, carried or not, and can hit things (E8). [party.md](party.md) (Level persistence) | A flight belongs to its item and level. | state corruption | rule |
| D-O3 | The cursor's hover highlight blinks objects through `+0x14` bit 2, the teleporter's phase-1 bit. Timed with a teleporter's deferred hide, it leaves a thrown item frozen in mid-air until the teleporter is shown again (O13, R1_interaction_2). [interaction.md](interaction.md) (Hover quirk) | The highlight is UI state, never written into objects. | state corruption | rule |
| D-O4 | A stuck (frozen) item never runs its own tick: a lit torch burns for ever as an endless light, and its frozen height hides it from plates and pits (R3_interaction_2, R4_interaction_2). [interaction.md](interaction.md) (Taking a stuck item) | Can't arise once D-O1 and D-O3 are fixed. | state corruption | rule |
| D-O5 | The thrown-item flight scan passes the slot as the mover, so its trigger tests read slot bytes: slot 7 reads a byte of member 0's portrait, and a creation-screen hair style makes slot-7 items stop short of pits and teleporters (E6, R1_movement_1, R1_movement_3). [movement.md](movement.md) (A quirk in the flight scan) | Thrown items fly over pits and switches and stop at stairs and exits from any slot, as slots 0–6 do in retail (D-K11). | wrong data read | rule |
| D-O6 | `object_alloc` reuses a freed record without clearing it: a spawned spell object keeps the dead object's weight (and possibly other fields) until the next level load. A MINE in a dead `monster1`'s record weighed 152 and pressed a plate (R4_movement_2). [movement.md](movement.md) (Pits, teleporters, floor switches), [magic.md](magic.md) (Effect objects) | New objects start from their module's values. Implemented 2026-12-06: a spawned object is built new, and only spent missiles' slots are reused (`World::alloc_object`, `tests/combat.rs`). | stale state | rule |
| D-O7 | An off-level object whose type has no instance on the current level gets module pointer `$FFFFFFFF`; code reading its module fields reads low memory. [movement.md](movement.md) (Pits, teleporters, floor switches), [objects.md](objects.md) (Object record) | Module data is always valid. | garbage read | rule |
| D-O8 | A plate re-weighs only for 4 ticks after a touch. A monster killed on it, or an item a pit takes from its far side, leaves it pressed with nothing on it; an item delivered by a pit or teleporter doesn't press it; lifting an item never releases it by itself (O15, R2_movement_2, R3_movement_1). [movement.md](movement.md) (Floor switch), [logic.md](logic.md) (Multi-input puzzles) | Open, decided as we go: plates that always weigh what is on them are the natural fix, but its effect on puzzles such as level 8's "3 COINS" (a coin in transit doesn't count yet) has to be checked first. | stale state | open |
| D-O9 | A put-down item doesn't wake a pit; it lies on the pit until a mover touches it or the level is entered again, then falls during the muted settle (R2_party_1, R3_party_2). [movement.md](movement.md) (Pit) | An item put down on a pit falls in at once. | stale state | rule |
| D-O10 | A chest copied to another level without clearing its contents "contains" unrelated records; opening the inventory with it in hand crashes (Guru `#0000000B`). Only through data edits. [objects.md](objects.md) (Object record) | Container contents are checked. | crash | rule |
| D-O11 | Level 1's two "<--" signs are stored outside the map, an unnoticed data bug; retail doesn't show them. [objects.md](objects.md) (Data quirks) | Wrapped back onto the east boundary wall, pointing towards the stairs. | data fix | decided |
| D-O12 | An object a pit or teleporter sends to another level stays in the left level's object table, off-level (`+0x1B` ≠ 0), until the party enters and leaves its new level; area effects cast on the level it left still strike it at its destination coordinates (R2_magic_1, R4_magic_1). [movement.md](movement.md) (Pits, teleporters, floor switches), [monsters.md](monsters.md) (Territory) | It belongs to its new level at once: kept with that level's objects (built if never visited), frozen with it until the party arrives; the left level keeps its record as gone, so gate indices don't change. Implemented 2026-12-06 (`World::send_object`, `tests/triggers.rs`). | stale state | rule |

## Puzzle logic and events

| ID | Retail | Ours | Why | Status |
|---|---|---|---|---|
| D-G1 | Events aimed at a freed record (a consumed key, coin or food, a dead monster) still find it by id. A show revives it as type 0: a used key comes back flagged carried, a dead `monster7` runs its death script into a crash. Reachable on level 5 through the light-sensor ambush (R2_logic_1, R2_logic_2). DOS already skips show on freed records. [logic.md](logic.md) (Target lookup), [monsters.md](monsters.md) (Death) | Events aimed at a freed record are skipped, for every action type. Implemented 2026-12-06: a freed or moved record stays in place as `gone`, and every action skips it (`world::apply_action`, `tests/combat.rs`). | crash, state corruption | decided |
| D-G2 | A level change or a save frees every event whose delay is exactly 0, so an event due on the next pass is lost: a plate pressed on the step before the exit never shows its target (P10, R1_logic_1). [logic.md](logic.md) (Timing and loss rules), [party.md](party.md) (Levels) | Pending events survive a level change and a save. Implemented 2026-12-06: levels keep their state and pending events (`tests/logic.rs`). | lost event | rule |
| D-G3 | The event queue has 48 entries; a new event is silently dropped when it is full. [logic.md](logic.md) (Timing and loss rules) | No event is dropped. Implemented 2026-12-06 (unbounded queue). | lost event | rule |
| D-G4 | A released revert-on-release gate re-queues its inverse action on every pass, flooding the queue (34 of 48 entries on level 10, E7) and re-applying the inverse each tick. [logic.md](logic.md) (Evaluation, Timing and loss rules) | A released revert-on-release gate applies its inverse once; the queue isn't flooded and later actions on the target stand. Implemented 2026-12-06: the inverse is applied once per release, including at level start, where retail's flood opens the doors of "off while pressed" plates (`tests/logic.rs`). | queue flood | decided |
| D-G5 | The use queue has 5 entries; a full queue drops the request. [interaction.md](interaction.md) (Arrival and the action), [logic.md](logic.md) (Timing and loss rules) | No request is dropped. | lost input | rule |
| D-G6 | A wall brick's re-arm clears the fired bit of the next gate in the list, not its own. Level 9's gate 412 therefore works once and gate 426 is re-armed by mistake; no visible effect in either game's data (O5). [interaction.md](interaction.md) (Wall-mounted inputs) | A brick re-arms its own gate, as a lever does. Implemented 2026-12-06 (`tests/logic.rs`, door re-arm). | state corruption | rule |
| D-G7 | Level 4's sign "BREAD - 2 COPPER" sits by slot 10328, which takes 3 copper (O9). [interaction.md](interaction.md) (Puzzles) | Part of the coin-economy topic (design.md): how slots take coins (keyed and recoloured per coin type, or a conversion rate with change), and what the party can afford. | data mismatch | parked |

## Light

| ID | Retail | Ours | Why | Status |
|---|---|---|---|---|
| D-L1 | Light is per cell (0 dark, 1 dim, 2 bright), spread by a fixed tree; the renderer shades cells by palette remaps. [party.md](party.md) (Light) | One light field owned by the sim; play and rendering read the same field. | design decision | decided |
| D-L2 | A cell is bright when the intensity reaches its tree threshold, with a one-cell dim rim. [party.md](party.md) (Spreading) | A cell is lit when the light reaching it passes a threshold set to roughly reproduce the retail radii; the glow beyond doesn't count. Implemented 2026-12-06 for play (`light.rs`): bright where 16·d ≤ I, dim one cell further; torches give retail's exact patches (21/16 at `$24`), LIGHT and bursts within a few cells. The renderer doesn't read it yet. | design decision | decided |
| D-L3 | Walls block the spread; a diagonal passes if either L-shaped path is open. [party.md](party.md) (Spreading) | Light is limited by line of sight from its source, so around a corner the lit area ends along the line past the corner. Implemented 2026-12-06 for play, with retail's cell line of sight (`light.rs`). | design decision | decided |
| D-L4 | Emitters are types with module class bit `0x0004`, lit records and their intensity. [party.md](party.md) (`light_sources`), [shadoworlds.md](shadoworlds.md) (Undecidable from retail) | Emitters come generically from the same data in both games, with the LIGHT spell, bursts, the head lamp and daylight modelled alongside. | design decision | decided |
| D-L5 | Light is recomputed only when `light_dirty` is set; a lit object that moves without setting it leaves its old light pattern behind until the next recompute or view scroll. [party.md](party.md) (When light is recomputed) | Light follows its source. Implemented 2026-12-06 for play: the cell light is recomputed every tick. | stale state | rule |

## Sound

| ID | Retail | Ours | Why | Status |
|---|---|---|---|---|
| D-A1 | All effects are muted in the settle ticks after every level entry, so monsters' first-tick hurt sounds, re-entry plate presses and door or show sounds are never heard (M7, R1_sound_3, R4_movement_1). Shadoworlds the same (R4-sound 1). [sound.md](sound.md), [monsters.md](monsters.md) (Top level) | No settle ticks (D-P8), so nothing is muted. | lost sound | rule |
| D-A2 | The repeat filter's last-id variable is never written, so it drops a door sound if any effect came in the previous 9 frames: doors opened through a delay-0 gate are always silent, and footsteps silence most doors (P19, R1_sound_2). [sound.md](sound.md) | The filter drops only true repeats. | lost sound | rule |
| D-A3 | A third effect while the first still plays on its channel pair is lost, and its period takes over the playing sample (R1-sound 1). [sound.md](sound.md) | Every effect plays: the mixer has voices enough. | lost sound | rule |
| D-A4 | — | No DOS FM/MT-32 sound (decided 2026-12-06: not worth decoding). Shadowlands from DOS media only is silent; Shadoworlds' DOS Sound Blaster samples stay (the Amiga's recordings). Media we don't have stays out: Atari ST music, the spoken ending and in-level music seen in longplays. [sound.md](sound.md) (Undecidable from retail) | design decision | decided |

## Data and table overflows

All past-the-end table reads are clamped to the table's last entry ([design.md](design.md), "Rules: clamp what retail overflows").

| ID | Retail | Ours | Why | Status |
|---|---|---|---|---|
| D-T1 | LIGHT intensity and duration tables end at magic level 17; from 18 they read other bytes (18: no light, 20: intensity `$0A` for 5664 ticks; S12). [magic.md](magic.md) (LIGHT) | Clamped to level 17. | clamp | decided |
| D-T2 | The ranged-attack threshold wraps for aggression ≥ 12, and cooldowns ≥ `$81` clear at once (signed). [monsters.md](monsters.md) (State 5) | Clamped. | clamp | decided |
| D-T3 | The arrow armour table `tmissile+$126` is indexed by defence / 10. Its 11 entries (0–10) end at 7; past them retail reads a 0 at index 11, then pixel data, so more defence would cut less. No retail defence reaches index 10 (party armour ≤ 50, monsters ≤ 99). [combat.md](combat.md) (The arrow) | Clamped to index 10 (decided 2026-12-06: defence must never help less as it rises). | clamp | decided |
| D-T4 | Shadoworlds: a gun body frame ≥ 4 reads past the damage table; projectile defence ≥ 120 reads past the armour table; removing the barrel mid-burst reads a `$FFFF` damage **[inferred]**. [shadoworlds-mechanics.md](shadoworlds-mechanics.md) (Combat and guns) | Clamped; no damage read for a missing barrel. | clamp | decided |
| D-T5 | Combat level 0 (not reachable through creation) would level up at once: its threshold word is `$FFFF`. [combat.md](combat.md) (Experience and levels) | Level 0 is clamped to level 1's threshold. | sentinel read as a value | rule |
| D-T6 | The throw-range table R runs for strength 1–99; R[0] reads a variable. [movement.md](movement.md) (Throw) | Clamped to R[1]. | clamp | rule |
| D-T7 | A poison cloud with decay ≥ 5 would heal; spells set only 1–3. [magic.md](magic.md) (Effect objects) | Damage per tick never below 0. | overflow | rule |

## Presentation

| ID | Retail | Ours | Why | Status |
|---|---|---|---|---|
| D-V1 | A fixed 2:1 isometric picture. [engine.md](engine.md) (Rendering) | A real 3D world with free rotation; the default view reproduces the original pixels (orthographic, pitch 30°, yaw −45°), checked pixel-exact. | design decision | decided |
| D-V2 | Lighting by palette remap tables; palette tricks glitched on transitions. [levels.md](levels.md), [design.md](design.md) (Principles) | RGB assets only; dynamic lighting (D-L1). | design decision | decided |
| D-V3 | Doors step through flat frames. [objects.md](objects.md) (Door frames) | Doors animate in 3D. | design decision | decided |
| D-V4 | The floor of the border cells outside the outer walls is drawn (Shadowlands a ring of floor, Shadoworlds a strip of station floor). [levels.md](levels.md), [engine.md](engine.md) | No floor outside the outer walls. | design decision | decided |
| D-V5 | Floor tiles show the original's edge pixels. [engine.md](engine.md) (Floor tile edges) | Retail edges by default; seamless and grout styles as options. | design decision (optional) | decided |
| D-V6 | Furniture (desks, tables, beds, cabinets) are flat cards with painted shadows. [engine.md](engine.md) (Furniture boxes) | Rebuilt in 3D; some cards (chairs, stools) drawn without their painted shadow. | design decision | decided |
| D-V7 | Shadows are painted into the sprites: the party, most monsters, some fixed objects. [design.md](design.md) (Direction: engine-drawn shadows and sky) | The bake strips drawn shadows; the engine draws them, first a contact shadow, later real ones from the lights. | design decision (direction) | decided |
| D-V8 | Shadoworlds' space is floor tiles with stars, held still. [shadoworlds.md](shadoworlds.md) (Ideas), [engine.md](engine.md) (Sky) | Sky cells get no floor; the starfield is a parallax background. | design decision | decided |
| D-V9 | Light has no colour or motion. [party.md](party.md) (Light) | Per-archetype look: torches warm and flickering, LIGHT white with a gentle wave, technical lights steady, coloured lights mixing, shaped explosions and beams. | design decision | decided |

## Shadoworlds

| ID | Retail | Ours | Why | Status |
|---|---|---|---|---|
| D-W1 | — | Implemented as released first; additions come on top of the finished game. [design.md](design.md) (Shadoworlds needs more than faithfulness) | design decision | decided |
| D-W2 | No spells: a tech stat nothing uses, and the tech level can never rise (only the unreachable spell code adds tech XP). [shadoworlds-mechanics.md](shadoworlds-mechanics.md) (Magic: present but unreachable, Combat and guns) | Tech abilities in place of spells and a way for the tech level to grow, to be designed. | design decision (direction) | decided |
| D-W3 | The Shadowlands setup bug that never initialises `+0x2E` (D-M7) is kept and feeds the new hurt reaction: 87 of 100 monster records target the nearest member on their first tick, so free roamers head for the party on level entry (W2). [shadoworlds-mechanics.md](shadoworlds-mechanics.md) (Monsters) | Shadoworlds keeps the behaviour as an explicit rule: monsters notice the party on level entry. In practice only those in range pursue; the rest give up at once (out of territory or sight). | uninitialised state | decided |
| D-W4 | The revert-on-release flood (D-G4) undoes a direct "on": a door opened by an event closes again; the elevator door closes and reopens through it (W1, R3-1). [shadoworlds-mechanics.md](shadoworlds-mechanics.md) (Interaction and puzzles, The hub teleporter) | The elevator door's close-then-reopen is given explicitly in the level logic, so it behaves as in retail without the flood (D-G4). | queue flood | decided |
| D-W5 | Each gun shot takes its charge before the projectile is allocated, so a full object table still costs a charge. [shadoworlds-mechanics.md](shadoworlds-mechanics.md) (Combat and guns) | No charge without a shot. | lost resource | rule |
| D-W6 | A non-burst `tflame` or `tfraz1` can hit the same blocker twice. [shadoworlds-mechanics.md](shadoworlds-mechanics.md) (Combat and guns) | A projectile hits each blocker at most once. | double hit | rule |
| D-W7 | A hatched pod alien spawns with scan counter 0, which its first look tick wraps to 255, so its first scan comes 1400–1900 ticks after hatching (R3-3). [shadoworlds-mechanics.md](shadoworlds-mechanics.md) (Stasis pods) | The alien's first scan comes at the normal look interval. | uninitialised state | rule |
| D-W8 | A pending gun-shot sound freezes during the 11 old-level ticks and the mute of a level change, and plays late on the new level (R3-sound 3). [sound.md](sound.md) | Sounds still pending at a level change are dropped. | late sound | rule |
| D-W9 | Shadoworlds' sliding doors (types 24 and 25, single and double) slide sideways into the wall over 8 frames, like Shadowlands' doors. [shadoworlds.md](shadoworlds.md) (types), [shadoworlds-mechanics.md](shadoworlds-mechanics.md) (Sliding doors) | They are force fields: opening fades them to transparent, closing fades them back in, decided at bake time (the profile gives these types a fade motion instead of the slide). Blocking follows the same states as retail. Implemented 2026-12-06: `fade` on the profile's slide motion, drawn as an ordered dither on the door's pixel grid. | presentation (user) | decided |

## DOS-only retail bugs (we follow the Amiga, so these are not reproduced)

The Amiga version is canon, and the first rule set is the Amiga's ([design.md](design.md), "Rules as data"), so none of these needs a separate call.

| ID | Retail (DOS) | Ours | Why | Status |
|---|---|---|---|---|
| D-X1 | Party melee against defence ≥ 31 always does 1: the band cut's `jg` tests the high byte's flags (C13). Makes the 999-HP monsters unkillable in melee. [combat.md](combat.md) (To-hit and damage) | Amiga band cut. | DOS code bug | decided |
| D-X2 | `TDESTROY.OVR` lost the jump that picks the wall edge, so every destroy queues the west edge of its cell. The 9 north-edge secret walls never open (level 4's escape passage included), and level 9's 11274 opens the wrong wall (O18, R2_logic_4, R2_logic_5). [logic.md](logic.md), [objects.md](objects.md) | Amiga destroy. | DOS code bug | decided |
| D-X3 | Bones held directly in a slot break the level switch: the away bit is set with a constant shift (bit 6 on a 286+), and the leader-by-away-mask lookup reads past its table into code. Results: a forced switch that strands living members, or a garbage leader and a "please insert game disk" prompt that ends the game (R4_combat_1, R4_combat_2). [combat.md](combat.md) (Bones on another level), [party.md](party.md) (Levels) | Amiga carry code. | DOS code bug | decided |
| D-X4 | The record templates give every member current HP 20 (three start above max) and combat level 1. [party.md](party.md) (The template party) | Amiga templates. | DOS data slip | decided |
| D-X5 | The main loop is unpaced: object ticks run as fast as the CPU allows while events run about 7 times a second of wall clock. Level 6 gate 24's self-reset delays were widened by hand to match. [party.md](party.md) (Timing in the DOS versions), [logic.md](logic.md) | Amiga data, our fixed rate (D-P1). | DOS port | decided |
| D-X6 | The `8A` script op stores `+0x1D` one byte short, so after every left turn the idle script's first frame plays one extra tick. [monsters.md](monsters.md) (Port differences in the scripts) | Amiga interpreter. | DOS port | decided |
| D-X7 | Plays one effect at a time: every request stops the current one. [sound.md](sound.md) | Amiga channel behaviour, mixed (D-A3). | DOS port | decided |
| D-X8 | `tnonmat` and `tunlock` lack their 4th facing's frames (the bank table points outside the file). [objects.md](objects.md) (Port differences) | Amiga frames. | DOS porting slip | decided |

## Kept retail quirks

Tactical behaviour we reproduce on purpose.

| ID | Retail (kept) | Why | Status |
|---|---|---|---|
| D-K1 | Big monsters (`monster1`, `monster4`, the Lyncher: 0x80 box) can't enter one-cell corridors and stop at the mouth (M2). [movement.md](movement.md) (Wall test) | design.md names it | kept; implemented 2026-12-06: monsters step with the exact wall test (`tests/monsters.rs`, M2). |
| D-K2 | A chasing monster gives up at the first obstacle (wall, furniture, another monster, territory edge, light rule) and re-acquires only by a later scan (M3). [monsters.md](monsters.md) (State 5) | design.md names it | kept; implemented 2026-12-06 (`tests/chase.rs`: M2 with a chase, M3). |
| D-K3 | No pathfinding for monsters: steering is greedy and cardinal, x first, then y. [monsters.md](monsters.md) (State 5) | monster AI keeps its retail character (design.md, Controls) | kept; implemented 2026-12-06 (`monster.rs`, chase). |
| D-K4 | A monster that loses sight walks straight on in its last direction for up to 127 steps (M5). [monsters.md](monsters.md) (State 6) | design.md names it | kept; implemented 2026-12-06 (`tests/chase.rs`, M5). |
| D-K5 | Light zones: a light-bound monster steps from lit into dark only through a 1-in-8 chance per chase or pursue attempt; wandering never crosses, so such monsters drift into lit patches and stay; from the last lit cell they still bite across the boundary (M1, R1_monsters_2, R2_monsters_2). [movement.md](movement.md) (Light-zone step), [monsters.md](monsters.md) | design.md names it | kept; implemented 2026-12-06 with the sim's cell light (`tests/chase.rs`: the bypass rate, level 2's rat `$2F22` held by its torch). |
| D-K6 | Territories: a monster never leaves its box, drops a target that leaves it, and doesn't fire from outside it (M4). A teleported creature gets a new 8×8 box. [monsters.md](monsters.md) (Territory) | design.md (Controls) | kept; implemented 2026-12-06 for chase, scans and steps (`tests/chase.rs`, M4); the ranged attacks come with combat. |
| D-K7 | Acquisition is by periodic scan, with no facing cone, light test or hearing; a wandering monster that walks into a member targets it. [monsters.md](monsters.md) (Sensing) | retail character | kept; implemented 2026-12-06 (`tests/chase.rs`: scans, the R2_balance_4 timings). |
| D-K8 | `monster3`, `monster4`, `monster5` and the Lyncher never fall into pits (M10). [interaction.md](interaction.md) (Doors, pits, stairs) | retail character | kept; implemented 2026-12-06: the bake's `pit_proof` (module `+0x27` bit 3; `tests/monsters.rs`). |
| D-K9 | A d16 "turn" is a one-tick pause; only a blocked walk turns, and idle turning comes from look scripts. [monsters.md](monsters.md) (Wandering) | retail character | kept; implemented 2026-12-06 (`tests/monsters.rs`). |
| D-K10 | A monster frozen and killed stays standing until the freeze ends, then dies (M6). [monsters.md](monsters.md) (Rate and freeze) | retail character | kept |
| D-K11 | Thrown items fly over pits and switches, stop at stairs and exits, fall in when they land on a pit, and are caught and sent on by teleporters (O1, O2). Level 9's "TOSS A COIN" relies on it. [movement.md](movement.md) (Thrown and dropped items) | puzzles depend on it | kept |
| D-K12 | Teleporters test neither height nor transit, so airborne objects are sent and an object can be sent on at once (level 4's ring); a teleporter that appears under something sends it. [movement.md](movement.md) (Teleporter), [interaction.md](interaction.md) (Teleporters) | puzzles depend on it | kept; implemented 2026-12-06 for teleporters and pits as triggers (`tests/triggers.rs`); no thrown objects yet. |
| D-K13 | A dying member still blocks monsters, and a monster blocked by it gives up its chase (R1_movement_8). [combat.md](combat.md) (Death and resurrection) | retail character | kept |
| D-K14 | A dead leader stays leader until the player clicks another portrait (C8). [party.md](party.md) (Choosing the leader) | design.md decides it | kept |
| D-K15 | Reading a sign needs light: in a dark cell the message box is solid black (P8). [party.md](party.md) (Light) | light drives play (design.md, Light) | kept |
| D-K16 | Wall torches never burn; taking one frees a monster it held in its light (T3, R4_monsters_3). [party.md](party.md) (Torches) | retail character | kept |
| D-K17 | Values retail already clamps: the XP threshold (level 9+), the arrow damage index (15), combat and magic levels (99), max HP (999). [design.md](design.md) (Rules: clamp what retail overflows) | design.md decides it | kept |

## Parked for tuning

From balance.md's "What looks broken" and nearby notes. The first rule set reproduces the retail values exactly; each change will be recorded in design.md with its reason ([design.md](design.md), "Rules as data").

| ID | Retail | Note | Status |
|---|---|---|---|
| D-B1 | Friendly fire: a FIREBALL blocked by the member beside the caster bursts on the caster's cell and hits the whole party (S2); arrows, thrown items and Shadoworlds guns hit members in the line (R1_movement_2, R4-2); the shooter isn't spared by its own blast **[inferred]**. [magic.md](magic.md) (Consequences worth knowing), [combat.md](combat.md) (Ranged attacks) | In the quickstart formation member 0 can't cast east, south, or on a diagonal other than north-west without it. | parked |
| D-B2 | XP comes from swinging, not winning: +20 per swing or shot, hit or miss, nothing for kills. Cut blows (D-F1) about double the rate with fists; a weapon gains little or nothing (13–21 ticks against 16; C1, T7, combat.md). [balance.md](balance.md) | Partly changes with D-F1. | parked |
| D-B3 | Melee doesn't scale with level: combat level raises only to-hit; damage is weapon + strength. [balance.md](balance.md) | — | parked |
| D-B4 | Magic scales without limit: damage spells grow linearly with magic level, ignore armour and can't miss. [balance.md](balance.md) | — | parked |
| D-B5 | Armour is weak: only shields (10–50); 50 cuts monster damage by 1/20, and attack-90 monsters stay at the 99 % cap. [balance.md](balance.md) | — | parked |
| D-B6 | Other 999-HP monsters on ordinary levels: `tfireman` ×3, `monster7` ×2, `monster4` ×1, and the Lyncher. [balance.md](balance.md), [monsters.md](monsters.md) (Notable instances) | Scorpions and snakes are decided (D-M2). | parked |
| D-B7 | Zero-damage hits: strength < 11 gives −10, so a roll of exactly 10 against defence < 31 does 0. [combat.md](combat.md) (To-hit and damage) | — | parked |
| D-B8 | Condition scaling truncates: one point of wear lowers a weapon's top damage (a sword at 98 of 99 does 1–19; a torch's 8 needs full fuel). [combat.md](combat.md), [balance.md](balance.md) | — | parked |
