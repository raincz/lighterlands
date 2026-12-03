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
- **Debug mode holds every development control.** The game mode will later pick its own subset.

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
  - **Layout:** bakes live under `assets/baked/<game>/<source>/`, and `bake.json` names the game.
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

## Shadoworlds needs more than faithfulness
As released, Shadoworlds has no spells (a tech stat with nothing using it) and no character progression (shadoworlds.md). Reproducing it faithfully gives a thinner game than Shadowlands. "Better than the game ever was" will mean design additions here: tech abilities in place of spells (the game's own unused effect sprites are a starting point), some form of progression. These are deviations like the others: named, documented, and optional where taste differs. To be designed once the game mechanics exist.

## Goals
- **Party and game logic:** character sheets, weapons, scroll-based spells (projectiles in any direction), the freeze effect, chasing and combat.
- **Lighting:** occlusion by walls.
- **Assets:**
  - full screens, portraits and the ending animation;
  - `tplayer` from the Amiga main program;
  - the original sign/scroll panel art;
  - sound, its own topic, last (nothing decoded yet):
    - DOS Shadowlands: `ADLIB.OVR` and `ROLAND.OVR` drivers (AdLib FM, Roland MT-32), `TUNE.CAL`/`TUNE.CRL` and `FX.CAL`/`FX.CRL`, probably music and effects for each device. Playing them needs an OPL2 emulator (several open-source ones) or Munt for the MT-32 (GPL).
    - Shadoworlds: `M.BLK`, six unpacked entries, probably the same split.
    - Amiga: Paula plays plain samples, so the effects are likely raw sample data playable without any chip emulation, and the music a tracker-like format. Likely the cheapest start.
- **Data layout:** a documented `gamedata/` layout with hash-checked retail copies (importer.md).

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
