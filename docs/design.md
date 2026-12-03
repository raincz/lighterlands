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
  - the level 1 signs are wrapped back onto their wall.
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
- **Status:**
  - **Translated in the bake already:** the stairs wedge, fountain and altar parts, straightened decals, the no-draw bit, destinations, messages and gates.
  - **Still game-aware in the engine:**
    - in the renderer: `placement()` (which wall an object hangs on), door kinds and motion, torch lights, sign plaques;
    - in the simulation: the door tables, destroyable walls, animation rates, and the kind checks in picking and `debug_use`.
- **Order of work:**
  1. A Shadoworlds feasibility spike: import its data and catalogue what decodes, what differs, and whether its module code is the same engine.
  2. Move the remaining render decisions into the bake, checked against the pixel-exact tests.
  3. Express world behaviours as components.
  4. Build game logic on top, already in that form.

## Goals
- **Party and game logic:** character sheets, weapons, scroll-based spells (projectiles in any direction), the freeze effect, chasing and combat.
- **Lighting:** occlusion by walls.
- **Assets:**
  - full screens, portraits and the ending animation;
  - `tplayer` from the Amiga main program;
  - the original sign/scroll panel art;
  - sound last.
- **Data layout:** a documented `gamedata/` layout with hash-checked retail copies (importer.md).

## Parked ideas
- **Stairs built from real steps:** slice the level's wall texture into vertical stripes of 5 brick layers. Step n = brick n's front face + brick n+2's top face, giving 3 steps that reach the doorway. Most levels' walls have usable bricks; the cavern level (12) would be hard, and level 1 (forest) has no up-stairs.
- **Sharp-bilinear texel sampling**, if the slight softness of straightened walls bothers.
