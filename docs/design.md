# Design principles and direction

## Principles
- **Bring your own data.** The original assets are required at runtime and never committed or shipped. Any adequate copy (DOS, Amiga, Atari ST) can be imported; retail copies are recognised by hash.
- **Faithful first, then better than the original ever was.**
  - The default view reproduces the original's pixels wherever that is possible, and the checks for it are pixel-exact.
  - Beyond that, the original's technical limits are not sacred: free rotation, a real 3D world, dynamic lighting instead of palette remaps, smooth door motion.
  - Pixel-perfect emulation is not a goal.
- **Deliberate deviations are named and documented** (engine.md), and optional where taste may differ (floor edge styles):
  - no floor outside the outer walls;
  - doors animate in 3D;
  - the level 1 signs are wrapped back onto their wall;
  - furniture rebuilt in 3D (desks, tables, beds, cabinets) and some cards (chairs, stools) are drawn without their painted shadow, which the engine is to draw itself (see the shadow direction below).
- **No palettes past the importer.** Baked assets are RGB(A); palette tricks caused transition glitches in the original.
- **The game and the editor are separate programs** over one engine (see below). Development controls live in the editor; the game runs as it is meant to be played.
- **The tick rate is ours to choose.** Retail has no real one: Amiga Shadowlands slows with load (≤ 16.7 ticks/s), DOS Shadowlands runs unpaced, Shadoworlds paces more steadily (party.md, shadoworlds-mechanics.md). The game runs at one fixed rate, tuned by play-testing; the retail figures are only a starting point.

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
    - **mount:** how it attaches to the world (`wall`, `edge`, `floor`, `upright`, `wall_upright`);
    - **record layout:** which `Params` its record carries.
  - A new game's new types are rows in its profile, not branches in the engine.
- **Status:**
  - **Translated in the bake already:** archetypes and mounts (no retail type ids in the engine), the stairs wedge, fountain and altar parts, straightened decals, the no-draw bit, destinations, messages and gates.
  - **Still behaviour by archetype in the engine** (to become components):
    - in the renderer: door motion, torch lights, sign plaques;
    - in the simulation: the door tables, destroyable walls, animation rates.
- **Order of work:**
  1. ~~A Shadoworlds feasibility spike~~ (done: same engine, see shadoworlds.md).
  2. ~~Archetypes instead of retail type ids~~ (done, bake format 10; the screenshots stayed pixel-identical). Next: move the remaining render decisions into the bake, checked against the pixel-exact tests.
  3. Express world behaviours as components.
  4. Build game logic on top, already in that form, behind a per-game rules interface (Shadowlands' spells, Shadoworlds' equivalent).

## Rules: clamp what retail overflows
Retail reads several tables past their end when a value goes beyond what play normally reaches (cheats, long games, data edits). The reimplementation clamps every such index to the table's last entry instead (decided 2026-12-05). Known cases:
- **LIGHT** intensity and duration by magic level: tables end at level 17; from 18 the light is garbage (magic.md).
- **Ranged-attack threshold** by monster aggression: values ≥ 12 wrap to rare rolls, and cooldowns ≥ `$81` clear at once (monsters.md).
- **Arrow armour table** (`tmissile`) by defence / 10: entries beyond index 11 are pixel data (combat.md).
- **Shadoworlds:** a gun body with frame ≥ 4 reads past the damage table; projectile defence ≥ 120 reads past the armour table; removing the barrel mid-burst reads a `$FFFF` damage (shadoworlds-mechanics.md).

Already clamped in retail, and kept: the XP threshold (level capped at 9), the arrow damage index (15), combat and magic levels (99), max HP (999).

## Controls: where we deliberately leave retail
Decided 2026-12-05, from the retail analysis (combat.md, movement.md) and the user's play experience.
- **An attack order attacks.** The member gets to the monster that was clicked and hits *that* monster. Retail swings at whatever is in a thin slab in front, often at thin air, sidesteps instead of swinging, and can hit the wrong creature (retail-checks C2, C3). None of that is reproduced.
- **Movement that doesn't get stuck.** Retail has no pathfinding: every move is a straight line that stops at the first obstacle. Party orders (walk, take, use, attack) should find their way. Monster AI keeps its retail character (greedy chase, territories, light zones) unless decided otherwise.
- **Game over** is ours to design: back to the main menu, or offer to load the most recent save. Retail only has named saves and forces a load.
- **Ideas, not decided:**
  - make rats and the other small creatures killable, which retail never allows (C4);
  - let members climb onto tables or chairs, which would answer level 4's room where three members are locked in with a rat.

## Rules as data, and an in-game rulebook
Decided 2026-12-05. Retail shows numbers (COMBAT LVL, ARMOUR, FORCE…) but never says what they do; its obscurity is one of its biggest flaws.
- **The rules are data:** formulas, tables and constants (balance.md) live in one place that the simulation reads. They are not scattered through code.
- **The game has a rulebook** generated from that same data: what each stat does, how to-hit and damage work, what a spell costs and does, how food and light work, with the current numbers. Because it is generated, it can't drift from what the game actually does.
- **Faithful first, then tuned.** The first rule set reproduces the retail values exactly (Amiga, with the overflow clamps above); changes come afterwards, each recorded here with its reason. The retail set stays available as the reference.
- The same data serves the editor, which can show and change it live.

## Front ends: the game and the editor
Decided 2026-12-05.
- **Two binaries, one engine.**
  - **The game** (a new `lighterlands` binary) runs the world as it is meant to be played: a fixed tick rate, menus and the intro, the player's controls, the full rules, light limits and what the party can see.
  - **The editor** grows out of today's debug viewer (`ll-client`). It is for exploration and, later, editing: pause and single-step, a free camera, everything visible, inspection and direct changes to objects, gates and positions, its own visuals and overlays.
  - The editor is not concerned with lighting limits, startup animations or menus.
- **Why not a mode of one binary:**
  - the two need different main loops;
  - the editor brings dependencies the game shouldn't carry (a UI toolkit, file dialogs, perhaps the importer for live re-baking);
  - `if debug` branches through every system let exploration shortcuts leak into game behaviour.
- **What they share, so the split stays cheap:**
  - **`ll-sim`**, a pure library whose API serves both: step and pause, inspect state, mutate it. The game uses a narrow slice.
  - **`ll-render`**, extracted from `ll-client` (renderer, asset loading, shaders), with options (lighting, cutaway) and overlay passes the editor adds. Headless rendering stays available to both, for tests.
  - **Input-to-command mapping** (cursor modes, pickers), in a small shared crate, so the editor can "play from here" with the same controls by driving the same library, not a copy of the game.
- **Developer switches in the game** are plain launch flags (start level, skip the intro) or behind a cargo feature, never an exploration mode.
- **When:** the `ll-render` extraction and the split are the first step of the implementation phase, before the game binary has much to run.

## Shadoworlds needs more than faithfulness
As released, Shadoworlds has no spells (a tech stat with nothing using it) and only combat progression: the tech level can never rise (shadoworlds-mechanics.md). Reproducing it faithfully gives a thinner game than Shadowlands. "Better than the game ever was" will mean design additions here: tech abilities in place of spells (the game's own unused effect sprites are a starting point), and a way for the tech level to grow. These are deviations like the others: named, documented, and optional where taste differs. To be designed once the game mechanics exist.

## Goals
- **Party and game logic:** character sheets, weapons, scroll-based spells (projectiles in any direction), the freeze effect, chasing and combat.
- **Lighting:** occlusion by walls.
- **Assets:**
  - full screens, portraits and the ending animation;
  - the original sign/scroll panel art;
  - sound (inventory in sound.md): the Amiga title module and Shadoworlds' digitised effects first; DOS FM/MT-32 needs the sequencer format decoded.
- ~~**Data layout:** a documented `gamedata/` layout with hash-checked retail copies~~ (done: `gamedata/README.md`, automatic bake, importer.md).
- **Party sprites from the Amiga program** (`tplayer`), so an Amiga-only copy bakes completely.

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
- **Sky:** Shadoworlds' space outside the station is floor tiles with stars. Such floor slots could be marked as sky by the game profile and drawn as a parallax background instead (shadoworlds.md, Ideas).

## Parked ideas
- **Stairs built from real steps:** slice the level's wall texture into vertical stripes of 5 brick layers. Step n = brick n's front face + brick n+2's top face, giving 3 steps that reach the doorway. Most levels' walls have usable bricks; the cavern level (12) would be hard, and level 1 (forest) has no up-stairs.
- **Sharp-bilinear texel sampling**, if the slight softness of straightened walls bothers.
