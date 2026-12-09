# Design principles and direction

## Principles
- **Bring your own data.** The original assets are required at runtime and never committed or shipped. Any adequate copy (DOS, Amiga, Atari ST) can be imported; retail copies are recognised by hash.
- **Faithful first, then better than the original ever was.**
  - The default view reproduces the original's pixels wherever that is possible, and the checks for it are pixel-exact.
  - Beyond that, the original's technical limits are not sacred: free rotation, a real 3D world, dynamic lighting instead of palette remaps, smooth door motion.
  - Pixel-perfect emulation is not a goal.
- **Deliberate deviations are named and documented** (deviations.md), and optional where taste may differ (floor edge styles):
  - no floor outside the outer walls;
  - doors animate in 3D;
  - the level 1 signs are wrapped back onto their wall;
  - furniture rebuilt in 3D (desks, tables, beds, cabinets) and some cards (chairs, stools) are drawn without their painted shadow, which the engine is to draw itself (see the shadow direction below).
- **No palettes past the importer.** Baked assets are RGB(A); palette tricks caused transition glitches in the original.
- **The game and the editor are separate programs** over one engine (see below). Development controls live in the editor; the game runs as it is meant to be played.
- **The tick rate is ours to choose.** Retail has no real one: Amiga Shadowlands slows with load (≤ 16.7 ticks/s), DOS Shadowlands runs unpaced, Shadoworlds DOS paces to the VGA retrace and Shadoworlds Amiga like Shadowlands (party.md, shadoworlds-mechanics.md). The game runs at one fixed rate, tuned by play-testing; the retail figures are only a starting point. Judge it with the picture interpolated between ticks: at the retail walk of 1/8 cell per tick, the user found 12.5 ticks/s slow while the steps showed, and fine once members were drawn smoothly between ticks (2026-12-06).

## Architecture: a game-agnostic engine fed by per-game importers
The aim is an engine that could also run Shadoworlds (the sci-fi sequel by the same makers) from its own retail assets.
- **The per-game importer is a translator.** All knowledge of a game lives there: formats, type ids, behaviour ported from its module code, and data fix-ups (the level 1 signs, the invisible plates…).
- **A canonical, versioned world format is the contract** (the bake format). It describes what things are, not which retail type they came from:
  - **render parts:** straightened wall decal, floor decal, plane piece (the stairs ramp), upright card, float part, with anchors, clipping and textures;
  - **motion descriptors:** slide along an edge, lift into the lintel, swing on a hinge;
  - **behaviour components:** blocks an edge while closed, removes an edge when triggered, transports to a target, pressed by a weight range, shows a message, emits light;
  - **the gate/event wiring.**
- **The engine (simulation and renderer) consumes only the contract**, with no retail type ids or kinds. Game rules that don't reduce to data (combat, spells, AI) plug in per game behind a common interface.
- **Two games side by side:**
  - **Layout:** one bake per game under `assets/baked/<game>/`, composed from `gamedata/<game>/`; `bake.json` names the game and the medium of each piece.
  - **Launch:** the client takes `--game` (`cargo sl` / `cargo sw`). The engine learns the game from the bake, so game rules can plug in per game without the data being told apart anywhere else.
  - **Profiles:** each game has a profile in `ll-import/src/games/`. It says which file holds what, and what each retail type is to the engine:
    - **archetype:** the engine's word for what the object is (`door_slide`, `lever`, `teleporter`, `monster`, `prop`…);
    - **mount:** how it attaches to the world (`wall`, `edge`, `floor`, `upright`, `wall_upright`, `rail`, `box`);
    - **record layout:** which `Params` its record carries.
  - A new game's new types are rows in its profile, not branches in the engine.
- **Status:**
  - **Translated in the bake already:** archetypes and mounts (no retail type ids in the engine), the stairs wedge, fountain and altar parts, straightened decals, the no-draw bit, destinations, messages and gates.
  - **World behaviours are components** (bake `types.json`, format 23): door motion with the door position tables, gate inputs, removable walls, transports, frame cycles with their rates, light emitters, never-drawn markers. The engine no longer branches on archetypes.
  - **Still in the engine:** how messages are presented (every game gets Shadowlands' plaque; Shadoworlds' black message box, shadoworlds.md, is a profile choice still to bake).
- **Order of work:**
  1. ~~A Shadoworlds feasibility spike~~ (done: same engine, see shadoworlds.md).
  2. ~~Archetypes instead of retail type ids~~ (done, bake format 10; the screenshots stayed pixel-identical). Next: move the remaining render decisions into the bake, checked against the pixel-exact tests.
  3. ~~Express world behaviours as components~~ (done 2026-12-06, `types.json`).
  4. Build game logic on top, already in that form, behind a per-game rules interface (Shadowlands' spells, Shadoworlds' equivalent).
- **Implementation order** (confirmed by the user 2026-12-06), after a consistency pass over the docs:
  1. structure: extract `ll-render`, split the `lighterlands` game binary from the editor (`ll-client`, now `ll-editor`), a shared input-to-command crate (`ll-input`); the headless screenshot tests stay pixel-identical (done 2026-12-06, engine.md Crates; `tools/render_check.sh`);
  2. finish the contract: the remaining render decisions into the bake, world behaviours as components (emitters included) (done 2026-12-06: `types.json` components, bake format 23; generic emitters from the class bit wait for the light model);
  3. rules as data: the skeleton, the per-game rules interface, the table clamps (skeleton done 2026-12-06: `ll-sim/src/rules/`, `ll-sim/rules/<game>.toml`; not wired into the world yet);
  4. retail fidelity in `ll-sim` (collision, monster AI, events and gates, moving objects), each emulator finding becoming a unit test that cites its deviations.md ID where we depart (events and gates done 2026-12-06, `tests/logic.rs`);
  5. **the world with one character** (revised by the user 2026-12-06): a single fixed character with special powers, spawned anywhere in wizard mode (below), drives the world: movement and collision, commands with our control departures, items, combat, magic, the one-field light model. Steps 4 and 5 interleave: the character is what the world gets played and fixed against (started 2026-12-06: `--wizard`, retail walking and collision for the character; then the character sheet with metabolism, FORCE, death and revival, and items: inventory, take, put, throw, containers, keys, coins, torches, altars and fountains; then the character's attacks: melee swings and punches on the clicked creature, the bow and its arrows, all in `ll-sim`, engine.md; then a first front end for them: the character panel in the top-left corner, the inventory panel (since 2026-12-09 the sheets) and one context cursor, D-C11);
  6. the game around it: intro and menus, saving, sound playback, tick-rate tuning;
  7. **the party last:** all four members, character generation (its design to be iterated by the user), formations and group commands.
  Deferred: Shadoworlds rules, the creature redesign, the coin economy, balance tuning, D-O8.

## Rules: clamp what retail overflows
Retail reads several tables past their end when a value goes beyond what play normally reaches (cheats, long games, data edits). The reimplementation clamps every such index to the table's last entry instead (decided 2026-12-05). Known cases:
- **LIGHT** intensity and duration by magic level: tables end at level 17; from 18 the light is garbage (magic.md).
- **Ranged-attack threshold** by monster aggression: values ≥ 12 wrap to rare rolls, and cooldowns ≥ `$81` clear at once (monsters.md).
- **Arrow armour table** (`tmissile`) by defence / 10: 11 entries (0–10, ending at 7); retail reads on into a 0 and then pixel data, so the clamp is to index 10 (combat.md). Unreachable with retail values (party armour ≤ 50, monsters ≤ 99).
- **Shadoworlds:** a gun body with frame ≥ 4 reads past the damage table; projectile defence ≥ 120 reads past the armour table; removing the barrel mid-burst reads a `$FFFF` damage (shadoworlds-mechanics.md).

Already clamped in retail, and kept: the XP threshold (level capped at 9), the arrow damage index (15), combat and magic levels (99), max HP (999).

## Controls: where we deliberately leave retail
Decided 2026-12-05, from the retail analysis (combat.md, movement.md) and the user's play experience.
- **An attack order attacks.** The member gets to the monster that was clicked and hits *that* monster. Retail swings at whatever is in a thin slab in front, which can be the wrong creature (retail-checks C3); swings at thin air and sidesteps were seen in DOS play but not reproduced on the Amiga (C2). None of that is reproduced.
- **Movement that doesn't get stuck.** Retail has no pathfinding: every move is a straight line that stops at the first obstacle. Party orders (walk, take, use, attack) should find their way. Monster AI keeps its retail character (greedy chase, territories, light zones) unless decided otherwise.
- **Game over:** ~~returns to the main menu (decided 2026-12-06).~~ Superseded 2026-12-09 (the user's call, with the party): retail's message after retail's wait, then a click starts a new game with the quick-start party (deviations.md D-C10). An offer to load the latest save can come later. Retail has only named saves and forces a load.
- **The party's movement** (user, 2026-12-09, the following 2026-12-10; deviations.md D-C19, D-P10): the party follows its leader, as retail's formation bit makes it: one formation, the four corners of a 3×3-cell grid, replacing retail's presets (to be redesigned), taken around wherever the leader stands or walks, every tick, by the members in its sight. The left leg (pressed: the others gather around the leader at once), its cursor's click, a plain click on the floor and WASD / arrows walk the leader and turn the following on; the right leg turns it off and walks the leader alone, as retail. So the others stay with the leader even when it can't get where it was sent. Everything else (attacks, takes, uses, casts) acts for the leader, as retail. With the leader dead (or dying, reviving), world clicks and the keys move nobody until another member's panel is clicked, as retail (party.md, Choosing the leader, C8).
- **Climbing onto furniture** (tables, chairs) is part of the nuisance-creature answer below.
- **Not mouse-only** (raised 2026-12-06 by the user): retail's controls are, with the rats and the messy puzzles, the game's most criticised part: everything is a sequence of clicks, and the destinations to click are often under the UI or past the edge of the view. To be improved iteratively in the game's front end:
  - **direct movement:** arrow keys / WASD walk the active member step by step, as an alternative to clicking a destination (the free camera then needs other keys, or follows the party);
  - **group commands** beyond moving together, such as attacking together;
  - **pathfinding** for every party order (above);
  - **the view:** a freer zoom and a wider view, so the place to go is on screen and not under the UI; the UI must not cover the places a player wants to click.
  - For the simulation this means: party movement as commands (a step, a path, a target), not raw cursor clicks, so keyboard, mouse and group orders drive the same code.
- **One cursor, retail's body-part selectors kept** (user, 2026-12-06; the plan for the final player interface, built from retail assets): retail makes the player pick a body part (hand, leg…) for every action, yet nearly every target can be acted on one way only. So, as the wizard's context cursor already does (deviations.md D-C11), a plain click does whatever the target allows. The retail selectors stay, to force an action; while aiming with none selected, the UI highlights the implied body part in a different colour, marking it as implicit. Manual selection remains for the few things a click can't infer: walking the whole party (the right leg rather than the left), throwing (both hands), and the like. The first sketch (engine.md, lighterlands) has the selectors on retail's panel art, forcing retail's cursor modes, and the context cursor when none is selected; the implicit highlight comes in the next round.
- **The inventory over the view** (user, 2026-12-09): each member's inventory is a sheet in place of its corner panel over the running view, not retail's separate screen; giving by dragging between sheets, in a symmetric reach (Front ends, Inventory sheets; deviations.md D-C12, D-C16–D-C18).
- **The game's view** (user notes, 2026-12-06; to do in the front end, not yet decided in detail):
  - **zoom between a minimum and a maximum**, not retail's fixed scale. The default: with retail's four portraits in the window's corners, the rectangle they leave free is exactly the size of the original full screen, which means zooming out by roughly 30 %;
  - **edge scrolling:** the pointer is captured, and touching a window edge scrolls the view gradually in that direction (diagonals included);
  - **bound to the active member:** scrolling looks around the active member but always keeps it reasonably within the frame; it is not a free camera (that stays in the editor).

## Monsters and retail bugs: where we leave retail
Decided 2026-12-06 by the user, from the "Undecidable from retail" entries in the retail docs.
- **Nuisance creatures stay unkillable, but stop being lethal.** Retail rats (levels 2–5) can't be targeted or hurt, find a target and bite it forever, draining FORCE and then HP (combat.md, monsters.md). Levels 8–11 add a much stronger counterpart: the 999-HP scorpions (`monster6`) and snakes (`monster2`), which can be targeted but are effectively unbeatable in melee (balance.md: about 94 HP per 4 minutes of sword fighting on the Amiga, 1 per hit on DOS; only spells hurt them properly) and kill a member quickly. This is the game's most criticised mechanic. Making them killable is rejected as a cop-out. Instead:
  - **Afraid of light:** they shun lit cells and run from light, so they harass members who stand idle in the dark, not a party that carries light.
  - **Climbing:** members can climb onto tables and chairs, out of their reach. This alone answers level 4's cell where three members are locked in with a rat, and it combines with the light rule.
  - The aim is what they were evidently meant to be: a nuisance, not the reason a party dies. Their choice of target matters little once their reach is limited.
- **Scorpions and snakes become killable, and stay deadly in the dark** (decided 2026-12-06). Retail's 999-HP `monster6`/`monster2` sentries (levels 8–11) bite for 100–300 (damage class 15), which kills any member in one or two bites, and take hundreds of melee blows (balance.md). The user checked on DOS: fireballs do kill one, eventually, while melee barely scratches it and a member with HP frozen at 200 still dies. So:
  - **Practically killable:** a well-aimed fireball (or two) destroys one; their HP and defence are brought in line with that.
  - **Light-shy like the rats:** they flee light and attack only members in the dark, where they stay very dangerous.
  - **Open:** other monsters also bite with class 15 (`monster7`, `monster4`, `tfireman`, `tvalk`, `tanubis`, the Lyncher; balance.md), some with 999 HP (D-B6). Whether this decision extends to them is not decided.
- **Monsters keep their target.** Retail always hits the lowest-numbered member in reach (balance.md), which looks like a shortcut. A monster picks a target and stays on it while it remains viable, and pursues it if it runs, unless a closer target makes switching worthwhile.
- **No probe exploits.** The melee reach probe must not be fooled by careful placement along walls (the stale-reach retargeting at wall ends, monsters.md). A wall between monster and member means nobody is in reach.
- **The blanket rule for retail bugs** (decided 2026-12-06): anything that corrupts state, loses events or player input, or crashes is fixed. Quirks that shape tactics (monsters giving up at obstacles, big monsters kept out of one-cell corridors, light zones, a lost monster walking straight on) stay, as retail character. Every departure, fixed bug and kept quirk is listed in [deviations.md](deviations.md).
- **No crashes, no stale state.** Retail paths that crash or run on stale data are fixed, not reproduced:
  - after an alert, a monster's leftover animation script is reset (retail `monster7` runs past its script's end into a Guru crash; monsters.md, movement.md);
  - events aimed at a freed record (a consumed key, coin or food, a dead monster) are skipped, for every action type (retail revives an item as type 0, or crashes; DOS already skips `show`; logic.md).
- **A dead leader stays leader** until the player clicks another portrait, as on the Amiga (party.md, retail-checks C8).
- **Light emitters:** decided in "Light: one model for play and picture" below.
- **No DOS FM or MIDI sound** (decided 2026-12-06): the AdLib and MT-32 renditions sound bad and aren't worth decoding. Shadowlands' sound comes from the Amiga media; baked from DOS media only, it is silent. Shadoworlds' DOS Sound Blaster effects stay (the same recordings as the Amiga's, sound.md); only its FM music is dropped. Our own sound assets may come later.
- **Media we don't have stays out:** Atari ST music. The spoken ending and in-level music seen in longplays are in no version we have (sound.md); the user is tracing where they came from.

## Progression and rebalancing (to be worked through)
Raised 2026-12-06 by the user, from playing the wizard; nothing decided yet beyond the aims.
- **The problem:** retail gives +20 combat XP per swing, hit or miss, and nothing for damage or kills (balance.md, What looks broken). So the best way to train is to beat a harmless creature slowly with a worn-out weapon: the wizard reached combat level 8 that way with a stick at condition 1, then cut down the level 4 trap skeletons (damage class 15). That kind of micromanagement, and the save-scumming it invites, is what the game should not reward.
- **The aim:** playing normally gives a normal experience. Progression comes from fighting what is there, not from down-optimising stats or gear to farm XP, and needs no save-scumming.
- **The method:** count what the game holds and tune the formulas so a party comes out at a planned strength at the end, and the player mostly chooses how to distribute it among characters who specialise more or less in combat. First count (Shadowlands, from the bake): 165 killable monsters with 10,989 HP in all (level 2: 510 … level 7: 1,656 … level 13: 984), plus 40 records at 999 HP and 30 rats and crows (balance.md has the per-type tables).
- **Not class-based:** as in retail, any character can become anything; the starting stats only give a boost toward a profession.
- These are rules-as-data changes (Rules as data, below), each recorded here with its reason, and tested against the counts.

## Coins and the economy (to be worked through)
Raised 2026-12-06 by the user; nothing decided yet.
- **Slots and coin types.** There are several coin types but one slot look. Either a slot converts between types (a rate, with change for a too-big coin), or each slot accepts one type only and is recoloured to show which. Retail slots keep separate counters per type (interaction.md); level 4's "BREAD - 2 COPPER" slot takes 3 (deviations.md D-G7).
- **Optional slots** (mostly ones that reveal a hint plaque) invite save-scumming, which is a silly practice to design around.
- **The budget:** can a party afford everything in one walk through the game, or must coins be saved? First count in balance.md (Coins and slots): 46 gold for 42 asked, 28 silver for 14, 17 copper for 12, but gold runs short in order (level 3, level 8) and copper at level 4's shops. No slot is on the route; lucky dips have fixed prizes (one releases two mummies, one pays six gold); coins used on level 8's and 9's plates come back (balance.md, Coins and slots).

## Rules as data, and an in-game rulebook
Decided 2026-12-05. Retail shows numbers (COMBAT LVL, ARMOUR, FORCE…) but never says what they do; its obscurity is one of its biggest flaws.
- **The rules are data:** formulas, tables and constants (balance.md) live in one place that the simulation reads. They are not scattered through code.
- **Built into the code** (decided 2026-12-06): the rule files (`crates/ll-sim/rules/<game>.toml`, retail tables included) are compiled in. There is no runtime override for players; we rebalance by editing them, and the editor may change values live in memory.
- **The game has a rulebook** generated from that same data: what each stat does, how to-hit and damage work, what a spell costs and does, how food and light work, with the current numbers. Because it is generated, it can't drift from what the game actually does.
- **Faithful first, then tuned.** The first rule set reproduces the retail values exactly (Amiga, with the overflow clamps above); changes come afterwards, each recorded here with its reason. The retail set stays available as the reference.
- The same data serves the editor, which can show and change it live.

## Front ends: the game and the editor
Decided 2026-12-05.
- **Two binaries, one engine.**
  - **The game** (a new `lighterlands` binary) runs the world as it is meant to be played: a fixed tick rate, menus and the intro, the player's controls, the full rules, light limits and what the party can see.
  - **The editor** (`ll-editor`) grows out of the debug viewer (formerly `ll-client`). It is for exploration and, later, editing: pause and single-step, a free camera, everything visible, inspection and direct changes to objects, gates and positions, its own visuals and overlays.
  - The editor is not concerned with lighting limits, startup animations or menus.
- **Why not a mode of one binary:**
  - the two need different main loops;
  - the editor brings dependencies the game shouldn't carry (a UI toolkit, file dialogs, perhaps the importer for live re-baking);
  - `if debug` branches through every system let exploration shortcuts leak into game behaviour.
- **What they share, so the split stays cheap:**
  - **`ll-sim`**, a pure library whose API serves both: step and pause, inspect state, mutate it. The game uses a narrow slice.
  - **`ll-render`**, extracted from the old `ll-client` (renderer, asset loading, shaders), with options (lighting, cutaway) and overlay passes the editor adds. Headless rendering stays available to both, for tests.
  - **Input-to-command mapping** (cursor modes, pickers), in a small shared crate, so the editor can "play from here" with the same controls by driving the same library, not a copy of the game.
- **Developer switches in the game** are plain launch flags (start level, skip the intro) or behind a cargo feature, never an exploration mode.
- **Wizard mode** (`--wizard`; proposed by the user 2026-12-06, details to evolve): the game, with one difference: the player controls a single fixed **wizard character** instead of the party. The world acts exactly as it will in the final game; only the character is special:
  - powers: invulnerable (its HP is tracked and may go below 0; it never dies), infinite FORCE, its own light (a full torch's, on top of any torch it carries, so testing isn't bound to torch fuel), and more as needed;
  - otherwise a real character (2026-12-06): the quickstart WARRIOR's sheet named WIZARD (the template best suited to fighting and carrying), eating, drinking and carrying like a member, starting with a sword in hand, a shield worn, a spare torch and a ration (the kit is rules data, `[wizard]` in the rule file);
  - magic for testing (2026-12-07; wizard powers, not retail): it starts at magic level 4, which casts every spell (retail's quickstart members have 1–2, so only FIREBALL and LIGHT), set by `--magic N` or the WIZARD panel's arrows; its kit adds three spell books holding all fifteen spells once at power 50 (six pages a book, as retail's); RECHARGE on the WIZARD panel (or key 5) restores every scroll it carries, loose or in a book, at once. In a game without magic (Shadoworlds) none of this shows;
  - spawned at startup at any level and position (`--level`, `--at X,Y`);
  - in play: teleport anywhere, edit its character sheet, and other things as they come up;
  - shown with retail's player panel, built from the bake's art and modular: one panel per member, one per corner (retail's corners layout; the bottom row is gone since 2026-12-09, below, Inventory sheets), so the party is four of the wizard's panel; the wizard's stands where retail puts member 0, top left. Each member's inventory is a sheet that takes its panel's place (below; engine.md, lighterlands); the stand-in character panel is gone (user, 2026-12-09), the sheet showing all it did;
  - it enables further launch options, which will evolve with the work.
  It is the main way to play the world while the engine is built, and to set up situations to test. The four-member party comes after it (Implementation order, step 7).
- **The party game** (user, 2026-12-09; built, engine.md, lighterlands): the game without `--wizard` is a new game with retail's quick-start party, the first way to play that isn't wizard mode. No character creation yet: the four templates' fixed stats (party.md, The template party) under given names, HELVER (MAGICIAN), NANOCK (WARRIOR), KORVASH (ORC, the user's own) and RATHOR (PRIEST) (D-P11), on retail's start cell with retail's empty kit. Mortal: metabolism, FORCE, death to bones, altar revival, the dead-leader and leader-level rules (D-P7, D-K14). The panels are retail's four corners with the names and retail's pictures (figure, lit parts, skull, away emblem, face), a sheet each; the WIZARD panel and its tools are wizard mode's only. Controls as above (Controls: the party's movement). When all four are dead: retail's "YOU HAVE FAILED IN YOUR QUEST" after retail's 39 ticks, then a click starts a new game (no saves yet, D-C10). Esc's quit question and P's game menu work as in wizard mode. Shadoworlds' template party isn't decoded, so it plays in wizard mode only. Wizard mode stays as it was, `--companions` included: with the wizard in the party (`World::wizard_party`) the members pass through each other (retail's rule, not D-P10) and the view follows whoever leads to any level (not D-P7's hand-over).
- **The game menu** (user, 2026-12-07): the game has a runtime menu, opened by pausing (the P key; Esc only closes things), usable anywhere, in any screen or state, as a modal layer above everything (the title and inventory screens to come inherit it). It starts with save / load / exit to main menu / options / quit, in retail's beige stone plaque of its title and pause menus (the user's call, 2026-12-07: retail's pause box has no options, but the look is the menu plaque's); the other plaques (the WIZARD panel, the stand-in panels) stay the native orange. Signs show in retail's own message box, in the level palette's colours, and all our UI text is in retail's small font, all caps (the user's call, 2026-12-07: every writing of the game is all caps; D-V15). It is the home for housekeeping options retail never had (window or fullscreen, window size, sound volumes, ...) and for **toggles of our improvements over retail**, on its **Enhancements** page (the user's name for it): where an improvement can sensibly be turned off, the toggle goes there, one settings entry each. Settings persist between runs; launch flags override them for a run.
- **Inventory sheets** (user, 2026-12-09; decided and built, engine.md, lighterlands): retail's inventory screen is a separate full screen without the 3D view, while the game keeps running (ticks, damage, light, gates). Ours: each member's inventory is a **sheet** that **replaces** that member's corner panel (user, 2026-12-09): anchored at the window's corner, reaching toward the centre, inside the main view, the game running as now. The panel and the sheet share one scale (UI scale, below).
  - **Layout: corners only.** The bottom-row layout, its toggle (retail's Esc, our Tab) and the menu's portrait-layout setting are gone (an old settings file's key is ignored; deviations.md D-C12). At the Auto scale each sheet stays inside its quarter of the window, so all four can be open at once without overlapping and the window's centre stays free (a test checks four open sheets from 1280×720 to 3840×2160); a larger chosen scale may make them overlap.
  - **Flip:** a right click on a member's panel flips that corner to the member's sheet, a right click on the sheet flips it back (a right click elsewhere does nothing for the inventory); `I` flips the leader's corner. While the sheet shows, the member's panel and its body-part buttons are gone (opening clears the cursor mode, as retail's inventory screen does); the sheet's name strip stands for the panel: a click makes the member the leader, an item dropped there is eaten or drunk, else goes into the hand. World clicks keep working around the sheets, never through them. Open, for the party (user, 2026-12-09): a sheet doesn't yet show whether its member is the leader; the idea is a blinking or fading outline of the leader's sheet art, with a way to switch the leader from the sheets; to be settled when building the party.
  - **Trading:** drag an item from one sheet to any slot of another member's sheet (retail gives only into the hand, swapping: D-C17). Allowed only between members who are alive, on the same level and adjacent: retail's giving range made symmetric, `$100` each way (retail `$C0` across, `$100` down: the asymmetry is cosmetic, the user's call; D-C16), plus retail's visible-cell test, from the member whose item is dragged; the range is rules data (`items.give_reach`). Sheets of members out of range are dimmed and refuse drops, updated live (retail rechecked only on a redraw).
  - **Contents** (retail's inventory screen re-homed): the 16-slot ring (slot 0 the hand, 15 pack slots) with its rotation, the shield slot, a stats strip (combat and magic level, the XP only in wizard mode, strength, armour, weight; food, water, FORCE and health as full-height bars with their numbers on them; user, 2026-12-09), the contents of a chest or book in the hand as a sub-panel, eat and drink (food or a flask dropped on the member's panel, the sheet's mouth or its name strip, retail's mouth zone), sleep and the FORCE button (retail's eye and scales; FORCE as interaction.md has it, repeating while held), the item description line. Formation boards come with the party; saving and loading are the game menu's.
  - **Look:** retail's inventory art where it fits (rope frames, slot frames, scales, eye, mouth, ring arrows; inventory icons in the inventory palette as before) on the player panel's translucent black with its soft, screen-resolution fade; not the orange stand-in boxes. The stand-in inventory and character panels are replaced by the sheets.
  - **Built for N seats.** A wizard dev flag, `--companions`, lets the other quick-start members join as idle members beside the wizard, so four sheets and trading can be tried; they just stand, and a left click on a member's panel makes it the leader, as retail.
  - Improvements to the screen itself come later; this is a step toward better handling without breaking much from retail.
- **UI scale** (user, 2026-12-07): the panels are sized in **retail pixels** per screen pixel (1X–8X), not tied to the camera zoom, and chosen by the player or by Auto from the window. The player panel should be **subtler than retail's**, whose panels always blocked the view (30 % of the screen's height): the higher resolution affords a larger, legible panel that still leaves most of the view free; even 1X stays legible. A first rule (about 17 % of the height) proved too small in play; the user's call (2026-12-07) is **4X at 1920×1080** (22 %), so Auto gives below 1280×720 2X, from 1280×720 3X, from 1920×1080 4X, from 2560×1440 5X, from 3840×2160 8X (about a fifth to a quarter of the height). Since the sheets replace the panels (user, 2026-12-09) the panel and the inventory sheet always share **one scale**: Auto is the largest whole scale at which a sheet fits its quarter of the window (with the margins), never above those steps: **1280×720 2X, 1920×1080 3X, 2560×1440 5X, 3840×2160 7X** (1280×800 2X); a chosen 1X–8X holds for both. Menus and plaques scale separately, also in retail pixels (the font drawn one bit per retail pixel, as retail draws it), in whole steps so the font stays crisp. With the 8×8 font: Auto 1X below 1280×720, 2X from 1280×720, **3X from 1920×1080** (a glyph 24×24, about the area the earlier half-width plaque pixels gave at 2X), 4X from 2560×1440, 6X from 3840×2160. Since the switch to the small font (5×5 glyphs advancing 6; 2026-12-07, proposed with it and to be confirmed by the user) every step is a third higher, so a character keeps its width and its letters grow taller: 2X below 1280×720, 3X from 1280×720, **4X from 1920×1080** (24 pixels a character, letters 20 tall), 5X from 2560×1440, 8X from 3840×2160; choices 1X–8X.
- **When:** the `ll-render` extraction and the split are the first step of the implementation phase, before the game binary has much to run.

## Shadoworlds needs more than faithfulness
As released, Shadoworlds has no spells (a tech stat with nothing using it) and only combat progression: the tech level can never rise (shadoworlds-mechanics.md). Reproducing it faithfully gives a thinner game than Shadowlands. "Better than the game ever was" will mean design additions here: tech abilities in place of spells (the game's own unused effect sprites are a starting point), and a way for the tech level to grow. These are deviations like the others: named, documented, and optional where taste differs. To be designed once the game mechanics exist.
- **Order** (decided 2026-12-06): Shadoworlds is implemented as released first; additions (spells, more design) come on top of the finished game.
- **Force fields:** its sliding doors (types 24 and 25) are force fields; opening fades them to transparent instead of sliding them into the wall. A bake-time choice in the profile (a fade motion descriptor), so the engine just plays the motion (deviations.md D-W9).

## Goals
- **Party and game logic:** character sheets, weapons, scroll-based spells (projectiles in any direction), the freeze effect, chasing and combat.
- **Lighting:** occlusion by walls.
- **Assets:**
  - full screens, portraits and the ending animation;
  - the original sign/scroll panel art;
  - sound (inventory in sound.md): the Amiga title module and digitised effects of both games (baked); no DOS FM/MT-32 (above).
- ~~**Data layout:** a documented `gamedata/` layout with hash-checked retail copies~~ (done: `gamedata/README.md`, automatic bake, importer.md).
- **Party sprites from the Amiga program** (`tplayer`), so an Amiga-only copy bakes completely.

## Light: one model for play and picture
Decided 2026-12-06 with the user. Retail light is per cell (0 dark, 1 dim, 2 bright), spread by a fixed tree to a disc of radius ≈ intensity/16 with a dim rim, blocked by walls (party.md, Light). That cell light drives play: light-bound monsters, stasis pods, reading signs, and now the light-shy rats, scorpions and snakes.
- **One light field.** The sim owns the lights (point lights, and shaped ones where needed); play and rendering read the same field, so a cell never looks lit while play treats it as dark.
- **"Lit" is redefined:** a cell is lit when the light reaching it passes a threshold. Thresholds are set to roughly reproduce the retail radii; the falloff beyond them is a residual glow that reaches further but doesn't count as lit.
- **Walls and corners:** light is limited by line of sight from its source, so around a corner the lit area ends along the line from the source past the corner. Proper or faux ray casting, whichever looks right.
- **Emitters** come generically from the retail data: the module's emitter flag (word bit `0x0004`), the record's lit bit and its intensity, so both games and their light-switching puzzles work without per-type code. Non-object lights (the LIGHT spell, a fireball burst, Shadoworlds' head lamp, daylight) are modelled alongside.
- **Look comes from per-archetype presentation data** in the game profile, with defaults:
  - **colour:** a torch warm, the LIGHT spell neutral white, other spells and sources their own hues; where differently coloured lights meet, they mix;
  - **edge and motion:** a torch's light wobbles at the edge as the fire flickers; the LIGHT spell has a gentle wave at its edge that evokes magic; Shadoworlds' technical lights stay mostly static;
  - **shape:** explosions and projectile paths (fireball, laser bolt) get their own shapes, and the head lamp a beam.

## Direction: engine-drawn shadows and sky
Both games paint lighting into the art. A real 3D world can do these itself, and better.
- **Shadows are drawn into the sprites:**
  - in both games, every frame of the party;
  - nearly every frame of most monsters;
  - some fixed objects: altar, columns, trees, tables, and in Shadoworlds the railings, wall switch and fountain slot.
  - The drawn shadow is always the palette's black (index 7 in both games), and the outline never uses black away from lit pixels. So the railing split's test (`iso::split_rail`: black pixels with nothing opaque beside them) finds the shadows generally.
  - It also catches things that are merely black, like the pit's hole, so each type needs checking before its shadow is stripped.
- **The aim:**
  - the bake strips drawn shadows from sprites, as it already does for railings;
  - the engine draws shadows itself, first a generated contact shadow in the right place, eventually real ones from the lights (wall occlusion is already a lighting goal);
  - the original's look stays available where it matters, as the railings' generated shadow shows: it reproduces the drawn one at the default view.
- **Sky:** Shadoworlds' space outside the station is floor tiles with stars. The game profile marks those slots as sky, drawn as a parallax background instead (done: engine.md, Sky; D-V8).

## Parked ideas
- **An in-game outro** (user, 2026-12-07; last of the improvements, the icing on the cake): retail cuts to the ending picture the moment the code-14 lock opens, though the lock also opens the final room's doors and Vashnar's bones (`tbones` 12158) lie inside, pickable ([manual.md](manual.md): Vashnar, the intro's narrator and quest giver, whose spirit drives the four to avenge him). Instead, script it in the game: after the doors open, the party walks into a formation in the room, makes a casting gesture, and Vashnar appears revived in place of his bones; then the ending.
- **Stairs built from real steps:** slice the level's wall texture into vertical stripes of 5 brick layers. Step n = brick n's front face + brick n+2's top face, giving 3 steps that reach the doorway. Most levels' walls have usable bricks; the cavern level (12) would be hard, and level 1 (forest) has no up-stairs.
- **Sharp-bilinear texel sampling**, if the slight softness of straightened walls bothers.
