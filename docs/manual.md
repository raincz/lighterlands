# The manual against the code

The retail manual (registered in [sources.md](sources.md), Manual) checked point by point against our retail docs. The manual is a design-intent document: where it and the code disagree, **the code wins** (Amiga SKR canon), and the manual only tells us what the authors meant or hoped. Its names are the useful part: the code has module names (`tlyncher`, `monster4`), the manual has the world's names (the Overlord, Minotaurs).

Verdicts: **agrees**; **contradicts** (what the code does, with the doc section); **not covered** (our docs say nothing; a check is suggested where it matters); **partly** (agrees in effect, differs in detail).

## Story and goal (for the design)
- **Title of the story:** "The Fall of Koranos". Koranos, a city on the River Caval south of the Shadowlands, is overrun by the armies of the **Overlord of the Shadowlands, Cthul Tol Anuin** (Annubi, Valkyries, Minotaurs, the Undead, Hell Hounds, the Incendera or "burning men").
- **Prince Vashnar Herenil** of Koranos, the warrior prince, finds his lover Tianna killed, curses the Overlord on the banks of the Caval, and is slain by the Overlord (a skeleton in robes) and thrown into the river.
- **The call:** through the Caval, the "river of eternity", the spirit of Sapphire (a farmer's daughter, the first victim) summons adventurers in a tavern in Aquanor. Vashnar's spirit can't rest until the Overlord is dead; it chooses four warriors to bear it into the Shadowlands.
- **The quest (story version):** go past the dungeons and temples, the undead and the dogs of hell, the mazes and the pyramids, to the Overlord's dark temple; take the key the Overlord holds, lay Vashnar's bones on its **altar of regeneration** and bring him back to life.
- **The quest (rules version):** the four are the bodies of the player's "Spiritual Self"; the goal is to defeat **The Keeper, the Undead Guardian of Your Physical Self**, and be reintegrated ("Self Realisation"). Motto: "the Spirit may be Willing, but the Flesh is Extremely Weak".
- **What the game actually does:** the Lyncher on level 13 carries the code-14 key; using it on the code-14 lock plays the ending ([party.md](party.md), Winning). There is no altar on level 13, but the bones are there: a placed `tbones` (record 12158, at (44.875, 30.125)) lies in the final room, behind the two sliding doors (12143, 12144, at x 41) that the code-14 lock (12419) opens through its gates. They can be picked up like any bones. The ending starts as soon as the lock opens, so in play the party never walks in; the room, the open doors and Vashnar's bones go unseen. No altar or script uses them (the four altars are on levels 3, 5 and 11; [interaction.md](interaction.md), Altars). The "altar of regeneration" survives as the game's altars, which revive dead members from their bones.

## Names

### Monsters
| Manual | Our module (types.json key) | Evidence |
|---|---|---|
| the Overlord, Cthul Tol Anuin; "The Keeper, the Undead Guardian" | `tlyncher` (the Lyncher) | holds the key (code-14), the only one; undead bit; robed dark sprite; 999 HP; level 13 (monsters.md, Notable instances) |
| Minotaurs | `monster4` | horned bull-man sprite; level 13 guards (monsters.md already guessed "minotaur-like") |
| Hell Hounds, "the dogs of hell" | `monster1` | four-legged dog sprite (its death frames leave a skeleton); level 7 ×19 and level 13 ×7 [inferred from the sprite] |
| Annubi | `tanubis` | jackal-headed sprite; Egyptian levels 8–11 |
| Valkyrie | `tvalk` | sprite; levels 3, 5, 6 |
| Incendera, the "burning men" | `tfireman` | flame figure, emits light |
| the Undead, skeletons | `monster7`; also `tmummy` | `monster7`'s sprite is a skeleton with shield; both have the undead bit (magic.md, Summary) |
| rats, scorpions, snakes | `trat`, `monster6`, `monster2` | balance.md already names scorpions and snakes from the sprites |
| — | `monster5` (crows), `monster3` | not in the manual; `monster3` (a small flying light-emitting creature, no instances) is unnamed; our names table calls it FIREBIRD (monsters.md) |

The manual's "Undead" covers more than the code's undead bit: `monster1`'s death frames show bones but it isn't undead in the code.

### The party
The quick-start templates are named after their class: MAGICIAN, WARRIOR, ORC, PRIEST (member 0–3; [party.md](party.md), The template party). The manual names three of the four chosen adventurers, but never says which is which; this is reasoning from their descriptions and the faces (`faces.dat`: 0 young, 1 headband, 2 bald, 3 long hair and goatee): The classes carry no mechanics in the game (only the templates' starting numbers differ), so tying names to them says little; the manual gives no fourth name, so one has to be made up when names are given out.

| Manual | Quick-start member | Confidence |
|---|---|---|
| **Rathor**, "a powerful cleric" whose experience makes the others listen | PRIEST (3, the oldest-looking face) | good: the only class word the manual gives |
| **Helver**, the one who reports the dream, cautious, wants to warn the King | MAGICIAN (0) | weak: the visionary, the thinker |
| **Nanock of Duannar**, wry, sceptical, won over by the promise of reward; the spirit singles him out | WARRIOR (1) | weak; ORC is equally possible (the only one given a foreign home) |
| (not named) | ORC (2) or WARRIOR | — |

Usable as quick-start names or default names for new characters (8 characters fit: retail names are up to 8, centred).

The manual calls member 0 "the Red Warrior" (extreme left); its colour 11 is orange-red (ui.md, Colours). Its example pairs are "red and green" (members 0 and 1).

### Spells and items
| Manual | Ours |
|---|---|
| spell parchment | `tscroll` (scroll); the spell names in magic.md are the in-game ones. The manual names only **Light** (LIGHT). |
| spellbook (six pages) | `tbook` |
| MAGIKFORCE, MF | an object's `+0x1E` (condition, fuel, charges, nourishment, scroll power) |
| FORCE (bar) | ctrl `+0x52`, the FORCE pool |
| the scales (inventory) | the FORCE button `$EBA6` [inferred: the manual's "click on the scales" does what that button does] |
| the "held" slot below the scales | the hand box at (140, 48) |
| sword, axe, bow, shield, key, coin, flask, torch | `tsword`, `taxe`/`tdaxe`, `tbow`, `shield`, `tkey`, `tcoin`, `tflask`, `ttorch` |
| apple, bread | `tfood` |
| notices, signs | `tsign` |
| switches and buttons; floor switches | `tlever`, `tbrick`; `tfswitch` |
| coin slots, locks, fountains | `tslot`, `tlock`, `fountain` |
| altar of regeneration (story) | `altar` |
| Staff of Remiros, Grim Mask of Gythdor | lore only; no matching object (`tstaff` is a plain weak weapon) |

### Places
None of the manual's place names appears in the game's texts (`text.dat`); the only shared one is "THE SHADOWLANDS" (sign 12068 on level 1).
- **The Shadowlands:** the game world, north of the Gurangas mountains (largest peak Holias).
- **The route** "dungeons and temples … mazes and pyramids … the dark temple" fits the level palettes: dungeons 2–6 (palette 0), outdoors 1, 7, 13 (palette 1), the Egyptian levels 8–11 (palette 2, "the pyramids"), level 12 (palette 3, the Incendera), and the Overlord's place on level 13 [inferred].
- Outside the game: Koranos, the River Caval, the orchards of Randril, the mazes of Sunassi, Aquanor (capital of the Harbour Lands), Duannar, Magellin, the Llinor Pass.

## Starting and character creation
| Manual | Verdict |
|---|---|
| Three options: Generate Characters, Quick Start, Load Saved Game | agrees: the title menu, only on first entry (party.md, Levels, saving, the end) |
| Four portraits along the bottom; click one to edit it; the left one starts selected | agrees; the starting selection is not covered |
| Four icons cycle hair, eyes, nose, mouth | agrees: four face-part icons (party.md, Character creation); which icon is which part isn't named in our docs |
| Type a name, RETURN | agrees (8 characters) |
| Attributes STRENGTH, COMBAT, MAGIK, HEALTH; "you can alter these", then: only by the CHANCE CARD (?) | agrees: the sliders can't be edited; '?' re-rolls the four with a new total. The on-screen order of the bars against ctrl `+0x90..+0x96` is not covered |
| ENTER THE SHADOWLANDS (swords icon) | agrees (zone at (252, 98)) |
| Reminder to save new characters | agrees (the two prompts) |
| Dying without a save means re-creating the party | partly: there is no new-game restart at all; a game over loads `saved.dat` |

## The main screen and portraits
| Manual | Verdict |
|---|---|
| Mouse driven: a portrait part, then a point in the world | agrees; one click on a portrait both selects the member and picks the part (ui.md, Buttons) |
| Commands only within the RANGE OF VISION (distance and walls) | agrees: the 113-cell visibility set, cut by walls. Not said: it ignores light (party.md, Light) |
| POINTING HAND inside range, ARROWHEAD outside | agrees: the gauntlet and sword pointers (ui.md, The pointer) |
| Portraits colour coded, HP bar at the base | agrees (ui.md) |
| Action portrait (figure, held item shown) | agrees |
| Facial portrait when out of the selected member's sight | agrees |
| Reversed portrait (back turned) when on another level | agrees: the hooded away emblem |
| Skull when dead; clicking it shows where the body is | partly: a click makes the dead member leader (mode 7) and switches to its level (party.md, Commands and the leader); whether the view centres on the bones is not covered |
| Clicking a portrait moves the screen to that member | not covered as such (the level switch is; the recentring isn't described) |
| Right button on a portrait: inventory; again: back | agrees |
| Right button away from the portraits: centre on the current member | **not covered**: worth an emulator check |
| Game time runs in the inventory | agrees |
| ESC: portrait layout | agrees: bottom row or corners |
| F1–F5: formations | partly: they choose a preset only in the formation-walk cursor, and are ignored otherwise (party.md, Keyboard) |
| H: pause | agrees. Not in the manual: F (footsteps), Help (skip the load wait) |
| Flame icon top right while a member gives light | agrees: (32, 5) |
| Damage numbers on the portraits | not in the manual |

## Body parts and commands
| Manual | Verdict |
|---|---|
| ACTION hand = the screen-left arm: fight, use the held item | agrees: button 3 (ui.md, Buttons) |
| Arrows above and below the held item cycle the inventory | agrees: buttons 0 and 1 rotate the ring |
| TRANSIT hand = screen-right arm: collect, drop, throw, operate; never holds anything | agrees: button 4 |
| Shields on the transit arm, set only in the inventory | agrees; the shield isn't shown on the main screen |
| WALK leg = screen right; LEAD leg = screen left, the others in sight follow | agrees: buttons 2 and 5; followers out of sight aren't moved |
| HEAD: reading and eating | agrees: button 6 |
| Walking: dragging makes the member follow the pointer | agrees: a held button queues a walk every frame (party.md, Pacing) |
| Eat or drink in the world: head, then the item; the member walks over, collects and eats | agrees (examine on food or flask) |
| Eat a held item: click it, then the head | agrees (button 6 in mode 6) |
| Fill flasks by using them on a fountain | agrees |
| Read: head, then the sign; impossible in the dark | agrees (ui.md, Messages; P8) |
| Collect: picked item goes to the action hand; a full pack swaps with the held item | agrees: the old hand item is put down where the new one was |
| Drop near, throw far; weak members or heavy items fall short | agrees (throw flight time from strength and weight; interaction.md) |
| Operate switches and buttons; some react to weight, light or darkness | agrees: levers, bricks; plates; `tlswitch` light sensors |
| Keys: a key that doesn't fit stays in the hand | agrees (refused and kept; a fitting key is consumed) |
| Coins: several may be needed; a wrong coin stays | agrees |
| "Nonsense" use, e.g. a key on a fountain, can't even be highlighted | **contradicts**: the use-on picker offers altars, fountains, locks and slots to any non-weapon, non-spell item; the fountain then ignores the key (interaction.md, From click to action) [needs-emulator for the highlight] |
| Throwing needs the object, both hands and the destination | agrees: both arms lit in put/throw |

## Inventory screen
| Manual | Verdict |
|---|---|
| 16 backpack slots plus the held slot | **contradicts**: 16 slots in all, slot 0 is the hand, 15 in the backpack grid; plus the shield slot (party.md, Inventory) |
| COMBAT and MAGIK levels grow with experience; start at 1 or 2 | agrees (templates 1–2, creation 1–3) |
| STRENGTH and HEALTH: current and maximum | agrees |
| Health suffers from thirst, hunger, injury **or being overburdened** | **contradicts** for the burden: overload only halves the walking step. Hunger and thirst take strength first, HP only at strength 1 (party.md, Food; Inventory) |
| ARMOUR = current protection | agrees (shield plus boosts) |
| FOOD, WATER, FORCE bars | agrees. Not said: FORCE soaks up to half + 1 of every hit before HP (combat.md, Damage, HP and FORCE), its biggest effect in play |
| Other members' portraits on the right; click a name to switch | agrees (`$EAAE`) |
| Handing items only between members standing close | agrees: within about 0.75 × 1 cell, to the hand (interaction.md, Containers, giving) |
| Arrows there cycle the other members' items | not covered |
| Chess boards: two 4×4 grids, pawns per member, five presets, two squads | agrees (party.md, Formations); the editor's swap bug is not in the manual |
| Eye: sleep; recover faster, vulnerable; any new command wakes | agrees (×7–10 faster) |
| Mouth: eat or drink from the cursor | agrees |
| Disk: save or load, format a blank disk | agrees |

## Light
| Manual | Verdict |
|---|---|
| "PHOTOSCAPE" realtime lighting with shadows | partly: per-cell light, three levels, spread blocked by walls (party.md, Light). No cast shadows |
| Light changes traps and creatures | agrees: light sensors; light-bound monsters |
| Light from torches, explosions, magical items, spells, some creatures | agrees (fireball burst `$80`; `tfireman` emits) |
| Torches differ in power and burn down | agrees: fuel 36 or 99, about 4.4 or 12 minutes |
| A lit torch in the backpack still gives light and frees the hand | agrees: any carried lit torch lights its holder's cell, and burns |
| Put a torch on a wall: drop it there from close by | agrees: only torches go on walls |
| Light or put out: hold the click on the torch for **2 seconds** | **contradicts** on time: the hold fires after about 0.6 s (30 interrupt calls; party.md, Torches) |

## Weapons and fighting
| Manual | Verdict |
|---|---|
| GENERAL use: a point; the member walks there and hits whatever obstructs it | partly: a floor click gives an attack with no target; a creature that blocks the step becomes the target (combat.md, The order sticks). Whether a plain floor click always ends in blows is an open question (interaction.md, Needs an emulator) |
| SPECIFIC use: click the adversary's base; fight to the death "unless ordered away" | agrees: the order sticks against walk commands, but any panel button press cancels it |
| Bow at a point: one shot; at an adversary: a stream until empty or dead | agrees (combat.md, Ranged attacks) |
| Any mix of weapons and modes across members | agrees |
| Gang up: strong adversaries fight worse against several | partly: a monster fights one target at a time, so the others hit freely; no explicit penalty |
| Beware adversaries with spells | agrees: fireballs and volleys (monsters.md) |
| Not in the manual | the strength bonus, condition scaling, XP from swings and not kills, rats immune to the party |

## Magic
| Manual | Verdict |
|---|---|
| Spells are parchments with "effects and alignments" | partly: 15 spells; no alignments, and the elements make no difference (magic.md, Summary) |
| A cast drains the parchment's MF "to a certain degree", ultimately depleting it | **contradicts**: one cast spends the scroll at once (`+0x1E` = 1). The power only sets the strength, so a partly recharged scroll casts weaker (magic.md, Casting) |
| Books hold six parchments, cast in page order | agrees: each cast turns the page |
| Target spells such as Light are aimed at a member | agrees |
| Not in the manual | the magic-level requirement: 4 for all but FIREBALL and LIGHT, so a fresh party casts only those two (magic.md, Summary) |
| MF in objects: a sword with MF 67 beats one with 12; an apple with 34 feeds more than one with 4 | agrees: condition scales weapon damage; food adds its `+0x1E` |
| Members absorb MF into FORCE, better with skill | agrees: 1–4 FORCE per point by magic level (interaction.md, FORCE) |
| Advanced users transfer more efficiently | partly: only the absorbing side depends on level; charging is always 1 FORCE per point |
| "Laws of Enchantment": drained objects can never be recharged | **contradicts**: the four single-use altars restore condition, fuel, bow charges and scroll power (interaction.md, Altars) |
| Charging a book spreads MF equally over its pages | agrees: +1 to each page that isn't full, round robin |
| Healing spells together in a book for "your best Priest" | consistent; no class exists in the code beyond the levels |

## Survival and death
| Manual | Verdict |
|---|---|
| Food and water fall over time; at zero health deteriorates | partly: strength falls first, HP only at strength 1 (party.md, Food) |
| Sleep restores faster | agrees |
| New characters can't be resurrected except by loading | partly: an altar revives a dead member from its bones (combat.md, Death and resurrection); the manual never mentions it outside the story |
| Save onto a fresh disk only | agrees (the game formats it) |

## Worth an emulator or listing check
- Right click away from the portraits: does it centre the view on the leader?
- Clicking a dead member's skull: does the view go to the bones, carried or not?
- A key or coin over a fountain or altar in the use cursor: is it highlighted (the code says yes)?
- A floor click in attack mode with a monster in the way: does the member strike it (already an open question in interaction.md)?
- The character-creation screen: which slider is which stat on screen, which face icon is which part, and which member starts selected.
- The inventory's arrows beside the other members' portraits: what do they do?
- A partly recharged scroll: does it cast proportionally weaker (the formula says yes)?
