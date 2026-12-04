# Magic (retail, Amiga SKR)

How spells are cast, what every spell and spell-effect object does, and the shared area-effect code. Combat, damage application and experience are in [combat.md](combat.md); collision in [movement.md](movement.md). This page describes the original only.

Addresses refer to the Amiga SKR main program; `tfireb+$E8` means offset `$E8` in `tfireb.obj`. Names come from [symbols/shadowlands-amiga-skr.sym](symbols/shadowlands-amiga-skr.sym). Ticks are game ticks unless stated. "ctrl" is a member's control block (combat.md). p = scroll power (`+0x1E`), L = the caster's magic level (ctrl `+0x3B`).

**Confidence.** Statements without a tag were read from the code and checked by an independent reviewer. **[inferred]** means reasoned but not fully traced. **[needs-emulator]** means runtime only (list at the end).

## Summary
- **Spells are scrolls; there is no mana.**
  - A scroll (`tscroll`, 16) holds its spell in record `+0x29` (0–14) and its power in `+0x1E` (max `+0x1F`; every placed scroll is 50/50).
  - Casting sets `+0x1E = 1`, meaning "spent". The altar restores it.
- **A spell book** (`tbook`, 15) holds up to 6 scrolls as pages. Casting from it casts the current page, then turns the page. A click on an unusable page only turns the page.
- **Only the leader casts.** The spell item must be in the leader's hand, and the leader clicks in the view.
  - The requirement is magic level ≥ 0 for FIREBALL and LIGHT, ≥ 4 for every other spell (`$13E2C`).
  - No failure roll, no range check, no line of sight.
- **Damage formula:** `D = (p + 4)/2 · (L/3 + 1)`. FIREBALL adds 30; MINE triples it.
- **Area spells** hit a 13-cell, wall-occluded diamond with falloff, **party members included**, and without checking which level a target is on.
- **"Undead"** are the modules with `+0x36` bit 5 (`monster7`, `tmummy`, `tlyncher`):
  - the UNDEAD bolt hurts them, and heals every other creature and (by half) party members;
  - they are immune to POISON CLOUD.
- **Elements make no difference** in Shadowlands. The fire/water modifiers exist in code, but no module has the resistance bits.
- **Every cast gives magic XP** = p + 20.

## Casting

**The click** (`$AD80-$AE2A`, `$AEB6`).
- `$B00E` is set when the leader's hand item has module `+0x25` bit 6. Only `tbook` and `tscroll` have it.
- **Clicking an altar** with it uses the item on the altar instead (command 4).
- **Otherwise:**
```
if book:
    s = book.+12 (current page)
    empty, spent, or $13E2C[spell] > L: turn the page; no cast
    source = scroll s
else (scroll): spent or too high a level: nothing; source = the scroll
queue command 8: (member, clicked floor point, source scroll, object under the cursor)
turn the page: +12 <- +18 <- +1C <- +20 <- +22 <- +24 <- old +12
```
- **The object under the cursor** (`$B284`) is chosen by scanning from the highest object index down; the first match wins. It must be on this level and within `max + min/4 ≤ $80` of the clicked point.
- **Candidates:** party members, creatures, and any item whose module `+0x24` has bit 1 (unless it is carried).

**Command 8** (`cmd_cast` `$137C2`; dropped if the member is busy):
- stores the target point, the scroll and the target object in ctrl;
- velocity = `vec_toward(target − member, $40)`. Clicking the caster's own spot gives (0, `$40`), so the spell flies south.
- starts the cast script `$13E1C[spell]` with tick period 2, so the script advances every 3rd game tick, starting this tick;
- sets the casting bits.

**Release** (`$13F8C`, on script event 1):
1. If the caster's **hand slot is empty** now, nothing is cast: no effect, no cost, no XP. Otherwise the stored scroll is cast whatever the hand holds. Spent state and level aren't re-checked.
2. A book in the hand is turned one page, whether or not the spell then works.
3. The spell handler `$13FE8[spell]` runs.

Successful handlers mark the scroll spent (`+0x1E = 1`) and give magic XP p + 20. Handlers that give up (no free object slot; a target spell without a party member as target) cost nothing.

When the object table is full, the allocator shows "No free sprites! [Oh No!]".

**Cast scripts** (`tplayer`). The release comes `3·(step − 1)` game ticks after the click **[inferred]**. The animation is the only cooldown.

| Script | Spells | Release (step / game ticks) | End step | Facing after |
|---|---|---|---|---|
| `$0C` | LIGHT, ARMOUR, HEAL, STRENGTH, DARKNESS | 9 / 24 | 10 | 5 |
| `$0D` | FIREBALL, FREEZE, WATERBALL, both MULTIs, UNLOCK, UNDEAD | 7 / 18 | 11 | cast direction |
| `$0E` | MINE, LIGHTENING | 5 / 12 | 6 | 5 |
| `$0F` | POISON CLOUD | 7 / 18 | 9 | 5 |

## The spells

| # | Spell | Handler | Creates | Power `+0x1E` (p = 50, L 0–2 / 3–5 / 6–8 / 9–11) | Where |
|---|---|---|---|---|---|
| 0 | FIREBALL | `$14046` | `tfireb` | D + 30 = 57 / 84 / 111 / 138 | from the caster |
| 1 | LIGHT | `$14108` | — | see below | target member |
| 2 | ARMOUR | `$141AE` | — | see below | target member |
| 3 | MINE | `$14284` | `mine` | 3D = 81 / 162 / 243 / 324 | clicked point, snapped to 1/8 cell, any distance |
| 4 | FREEZE | `$14312` | `freeze` | min(255, p·k + 120), k = 1 / 2 / 3 for L < 4 / < 8 / ≥ 8 → 170 / 220 / 255 | from the caster |
| 5 | HEAL | `$141E6` | — | see below | target member |
| 6 | STRENGTH | `$1424C` | — | see below | target member |
| 7 | WATERBALL | `$146A4` | `twaterb` | D = 27 / 54 / 81 / 108 | from the caster |
| 8 | DARKNESS | `$1474A` | — | — | target member |
| 9 | LIGHTENING | `$147A8` | `tlightin` | D | at the clicked point, no flight |
| 10 | POISON CLOUD | `$14840` | `tpcloud` | life 6p = 300; decay `+0x25` = 3 / 2 / 1 for L < 4 / < 8 / ≥ 8 | flies to the clicked point |
| 11 | MULTI FIREBALL | `$1492E` | 3 × `tfireb` | D (no +30) | from the caster |
| 12 | MULTI WATERBALL | `$149E4` | 3 × `twaterb` | D | from the caster |
| 13 | UNLOCK | `$14A98` | `tunlock` | not set | from the caster |
| 14 | UNDEAD | `$14B1A` | `tnonmat` | D | from the caster |

**Launching** (`projectile_launch` `$140B2` and its copies):
- position = the caster;
- height 6 (FREEZE, MINE and LIGHTENING 0; POISON CLOUD 8);
- the trigger flags `+0x14`/`+0x07` cleared;
- the shooter in `+0x20` (no spell module reads it);
- speed about `$40` per object tick along an axis, `$48` diagonally.

**MULTI balls.** The first ball is as normal. The two extra ones are copies of it (so they keep its facing), with velocities rotated by about ±8° and scaled to 0.88× (`$14900`, `7/8·v ± 1/8·perp(v)`).
- **MULTI FIREBALL:** if the third ball can't be allocated, the second is freed too, and one ball flies.
- **MULTI WATERBALL** doesn't free it. That leaves a half-built type-`$2C` record with stale fields in the table **[inferred: only near the object limit]**.

**Target spells** (LIGHT, ARMOUR, HEAL, STRENGTH, DARKNESS) need a party member (type 0) as the object under the cursor, the caster included. Otherwise nothing happens and nothing is spent.
- They don't test HP. A dying member, still type 0 during its death animation, can be targeted. A dead one is type `$FFFF` and can't. Whether HEAL on a dying member saves it: **[needs-emulator]**.
- **HEAL:** HP += p/2, p, 2p or 3p for L < 3 / < 6 / < 9 / ≥ 9, plus 1–8, capped at max HP.
- **ARMOUR and STRENGTH** (`$14622`). The amount and duration depend on L:

  | L | Amount | Duration (ticks) | p = 50 |
  |---|---|---|---|
  | < 3 | p/10 + 1..8 | 2p | 6–13, 100 |
  | 3–5 | p/8 + 9..16 | 3p | 15–22, 150 |
  | 6–8 | p/6 + 17..24 | 4p | 25–32, 200 |
  | ≥ 9 | p/4 + 17..24 | 5p | 29–36, 250 |

  - ARMOUR adds the amount to record `+0x22`, STRENGTH to ctrl `+0x3C`, each capped at 99, and adds the duration to their timers.
  - Repeated casts stack.
  - At expiry the base value returns (armour = worn shield, strength = max), discarding any other change.
- **LIGHT:** intensity `$1418A[L]` and duration `(p + $1419C[L] + 20)·32` ticks.

  | L | 0 | 1–2 | 3 | 4–5 | 6–9 | 10–13 | 14–17 |
  |---|---|---|---|---|---|---|---|
  | intensity | `$20` | `$30` | `$30` | `$40` | `$60` | `$60` | `$60` |
  | duration (p = 50) | 2240 | 2560 | 2880 | 2880 | 3200 | 3520 | 3840 |

  - The light rises by 8 per tick to the intensity, lasts the duration, then fades by 2 per tick. A cast during a running light adds the duration and can raise the intensity.
  - **From magic level 18 the tables run into other bytes.** Intensity and duration then come from unrelated data, often a weak light for a very long time, or none. A cheated magic level breaks LIGHT this way.
  - **The intended behaviour:** intensity depends only on the caster's level and stays constant for the whole duration, then fades out at 2 per tick. The scroll's power sets only the duration. Recasting during a running or fading light adds the duration and raises the intensity only if the new one is higher; it never lowers it.
- **DARKNESS:** ends the target's spell light and puts out every lit torch in its 16 inventory slots. Torches inside containers stay lit.

**Party effect timers** (`$13EA6`, every tick for each member):
- The sheet-highlight timers count down.
- **While the member's light is rising or fading,** the routine returns early. The light duration, the armour timer and the strength timer then don't run, so boosts last longer by the fade time.

## The area effect

**`area_effect`** (`$143C2`, api `$B2`): centre cell, power d, and a callback set by the caller in `$3314A`.
```
area_occlude(centre)                          ; 13 entries (x, y, falloff f)
for every object (index 0..N):
    skip hidden; skip non-party objects that aren't creatures (module +0x27 bit 5); skip HP == 0
    if its cell is one of the remaining entries: callback(object, f)
```
**There is no level test, no transit test and no height test.** Objects of other levels are in the same table, so a creature or member elsewhere standing on the same cells would be hit. Whether that ever happens in play: **[needs-emulator]**.

**The pattern** (offsets `$14608`, f from `$145E2`):
```
               (0,-2) f3
     (-1,-1) f2 (0,-1) f1 (1,-1) f2
(-2,0) f3 (-1,0) f1 (0,0) f0 (1,0) f1 (2,0) f3
     (-1,1) f2  (0,1) f1  (1,1) f2
               (0,2) f3
```
**Occlusion** (`$14542`), for each of N, E, S, W:
- A wall between the centre and the distance-1 cell drops both that cell and the distance-2 cell behind it.
- A wall between the distance-1 and distance-2 cells drops only the latter.
- A diagonal cell is dropped unless one of the two L-shaped paths to it is open.

Walls are map-flag edge bits, closed doors included.

**Callbacks.** Each computes `e = d − (d/4)·f`:

| Callback | api | Used by | Modifier by the target's module `+0x25` |
|---|---|---|---|
| `$14440` | `$6A` | fireball, lightning | bits 1+7: none; bit 1: e/2; bit 7: e/4 |
| `$14490` | `$56` | waterball | bits 1+7: 2e; bit 1: e + e/4; bit 7: e + e/2 |
| `$144F0` | `$5E` | mine | none |
| `$1451E` | `$5A` | freeze | party skipped; `+0x37` bit 7 skipped; `+0x11 = min(255, +0x11 + d)`; **no falloff** |
| `$144EC` | `$66` | nothing | stops the scan |

- **Who takes the damage:** party members take `e` into pending damage (combat.md: FORCE, no armour); creatures lose it from HP, clamped at 0.
- **The modifiers do nothing here:** no Shadowlands module has bit 1 or bit 7 of `+0x25`, so fire and water both apply ×1.
- **Example** (p = 50, L = 0): a fireball's 57 does 57 / 43 / 29 / 15 at f = 0 / 1 / 2 / 3.
- **No to-hit, no armour and no alert** for any spell (monsters.md).

## Effect objects

| Module | Box | Moves | On impact | Light |
|---|---|---|---|---|
| `tfireb` | 40 | every tick, `api $FE` (stops on walls and solid objects) | sfx `$16`; area (`$14440`) centred on its **current, pre-step cell**; burst frames 2–11 every 2 ticks, removed at 12 | in flight marks its cell bright; burst `$80 $40 $30 $20 $10`, then out |
| `twaterb` | 40 | as the fireball | sfx `$1B`; area (`$14490`); burst like the fireball | none |
| `freeze` | 40 | every 2nd tick (tick period 1); frames 0–3 | steps half a velocity, then area freeze (`$1451E`); frames 4–6, removed at 7; no sound | none |
| `tnonmat` (UNDEAD) | 30 | every tick, `api $FE` | **wall: removed, no effect.** Object: party member HP += d/2 (capped at max); undead creature HP −= d; other creature **HP += d, no cap**; non-creature nothing | in flight marks its cell dim; burst 8 |
| `tunlock` | 30 | every tick, walls only (`$9B98`, box `$20`) | hits the first lever (6) or lock (9) whose box overlaps: a lever gets a toggle request; a lock opens only if its code is `$0F` (then `+0x1C = 0` and a toggle request, so the lock opens without a key). Burst frames 1–6. | none |
| `tpcloud` | 40 | flies `+0x12` object ticks (every 3rd game tick), walls only | then sits: see below | none |
| `tlightin` | 40 | doesn't move | on its 3rd object tick (every 2nd game tick): sfx `$16`, area (`$14440`) at the clicked cell, whatever lies between caster and target; removed at frame 13 | `$10`, then `$28 $28 $28 $20 $18 $10 $08 $08`, then dim, then out |
| `mine` | 40 | doesn't move | arms over 15 ticks (frames 0→3), then checks **every** tick for a party member or creature overlapping (`$9B2A`, box `$40`): burst, area (`$144F0`) at its cell; frames 4–14 | none |

- **Teleporters.** Fireballs, waterballs, freeze balls and UNDEAD bolts move through the normal object scan, so they can be teleported (movement.md). The poison cloud and the UNLOCK bolt test walls only and never touch triggers.
- **Poison cloud** (`tpcloud+$64`), once in place:
  - **Each object tick:** `+0x1E −= decay`, and every object within ±`$C0` on both axes is hurt by `(rng & 1) + 4 − decay`.
    - It checks the level, but not walls or HP.
    - It skips non-creatures and undead, but not the party.
  - **When the life runs out,** the cloud dissipates over 4–5 ticks.
  - **For p = 50:** 101 / 151 / 301 damaging ticks of 1–2 / 2–3 / 3–4.
  - **A cloud with decay ≥ 5 would heal.** Spells only set 1–3.
- **UNLOCK's side test** reads the bolt's own y sub-cell byte where it probably meant the target's. In practice it requires the bolt's cell x ≤ the target's **[inferred]**.
  - Code-`$0F` locks: 8 in the data; code-`$0F` keys: 12.
  - No UNLOCK scroll exists in the levels.
- **One-cell light ignores `+0x23`.** With record `+0x07` bit 3 set, the light code `$B7B8` only marks the cell, dim with `+0x15` bit 1, bright otherwise. The "5" written by the launchers is never read.
- **`+0x15` bit 7** (set on spell projectiles, monster fireballs and a casting member) draws the object unshaded **[inferred]**.

## Casting items and the altar
- **Module `+0x04` is the inventory icon, not a use handler.**
  - If `+0x04` is negative, code at `module − value` returns the 16×16 icon (`$11C18`).
  - The scroll's code shows a blank icon when the scroll is spent, or when its holder's magic level is too low; otherwise the spell's icon (`$13E0C`).
  - The book shows open when it is in the sheet member's hand and `$358D4` bit 0 is set.
- **Scroll names** (`$1902`): a scroll is named by its spell only if the selected member has the level for it, else "SCROLL".
- **The altar and books.** Using a book on an altar recharges **every** non-empty page in one go (`+0x1E = +0x1F`), one altar charge per page, until the altar runs dry. A single item, a scroll included, is recharged for one charge.
  - A book's own `+0x1E` (50) is never read; the scrolls are the charges.
- **The FORCE button** in the inventory screen spends a member's FORCE to recharge scrolls, one charge per point, and fills FORCE by draining equipment (interaction.md).

**Scrolls in the data** (36, all power 50):

| Spell | Count | Where (level) |
|---|---|---|
| FIREBALL | 8 | 01 (book), 03 (book, chest, loose), 05 (chest), 06 (×2 in a book), 08 |
| LIGHT | 4 | 01 (×2 in a book), 02, 03 (hidden) |
| ARMOUR | 2 | 09, 11 |
| MINE | 2 | 04, 09 |
| FREEZE | 4 | 03 ×2, 04, 11 |
| HEAL | 4 | 03, 04, 06, 09 |
| WATERBALL | 1 | 04 |
| DARKNESS | 4 | 09, 10 ×3 |
| LIGHTENING | 3 | 06, 09, 11 |
| POISON CLOUD | 1 | 03 (hidden) |
| MULTI FIREBALL | 2 | 06, 11 |
| MULTI WATERBALL | 1 | 06 |
| STRENGTH, UNLOCK, UNDEAD | 0 | — |

**Books and their pages:**

| Level | Book | Pages |
|---|---|---|
| 01 | #12045 | LIGHT, LIGHT, FIREBALL |
| 03 | #10126 | FIREBALL |
| 03 | #10196 | FREEZE, HEAL |
| 04 | #10347 | MINE, FREEZE, HEAL |
| 04 | #10399 | empty |
| 06 | #12320 | FIREBALL, FIREBALL, LIGHTENING, MULTI FIREBALL, MULTI WATERBALL, HEAL |
| 09 | #12238 | ARMOUR, MINE, DARKNESS |
| 09 | #12388 | HEAL |
| 10 | #11466 | DARKNESS ×3 |
| 11 | #12488 | LIGHTENING, MULTI FIREBALL |
| 11 | #12489 | ARMOUR, FREEZE |

## Consequences worth knowing **[inferred]**
- **Friendly fire from the front rank.** A projectile starts on the caster. A member standing right in front isn't covered by the old-position exemption, so the ball stops at once and explodes on the caster's own cell, hitting the whole party.
- **The shooter isn't spared by its own blast.** The area effect ignores the shooter field, so a monster firing at a target right next to it is caught in the explosion. **Seen in play** (DOS, level 11): an Anubis that closed in on the party apparently killed itself with its own fireballs.
- **Explosions are centred on the projectile's cell,** not the target's. A fireball stopped by a monster in the next cell gives that monster ¾ (orthogonal) or ½ (diagonal) of the damage.
- **Freezing** stops a monster for about `power` game ticks (monsters.md).

## `destroy` (not a spell)
No spell refers to type `$27`. `destroy` is woken by a gate.
- **Its tick** queues the cell address and edge (api `$7E` → list `$2A92`).
- **`$2A22` then:** sfx 9, clears the edge's map-flag bits (north: 3, 7, 5; west: 2, 6, 4), and redraws. See objects.md.

## Sounds
| Event | Effect |
|---|---|
| Fireball impact, lightning strike | `$16` |
| Waterball impact | `$1B` |
| Lock opened (by its own tick) / lever | `$01` / `$0C` |
| Magic level-up | `$1C` |
| Wall removed | `$09` |
| Casting, freeze, mine, poison cloud, UNDEAD, UNLOCK bolt | none |

## Needs an emulator (and how to see it by playing)

| Question | In play |
|---|---|
| Cast timing (24 / 18 / 12 / 18 ticks) | Time click → fireball (≈ 18), → HEAL taking effect (≈ 24). MINE and LIGHTENING come fastest. |
| **Tick rate from LIGHT** | Cast LIGHT at magic level 0 and time it until it starts to fade: 2240 game ticks (2560 at levels 1–2). Seconds ÷ 2240 = seconds per tick. |
| **Tick rate from FREEZE** | Freeze a monster with a caster below magic level 4: it stays still for about 170 game ticks. |
| Starting magic levels | MAGIK LVL on each sheet. Below 4, a FREEZE scroll shows a blank icon and does nothing. |
| Friendly fire | Make a back-row member the leader and cast FIREBALL forward past a front-row member: does it explode at once? |
| HEAL on a dying member | Cast HEAL on a member during its death animation: does it come back? |
| Empty hand at release | Start a FIREBALL and drop the scroll at once: is anything cast? |
| Mine set off by the party | Lay a MINE next to you, wait, walk over it: it explodes and hurts the party. |
| Poison cloud on the party and on undead | Cast it next to the party: the party takes damage; mummies, monster7s and the Lyncher don't. |
| DARKNESS on torches | Cast DARKNESS on a member holding a lit torch: it goes out; other members' torches stay lit. |
| Waterball vs fire monsters | Hit a fire monster with WATERBALL and FIREBALL from the same caster: the waterball does exactly 30 less. |
| Lightning through walls | Click a floor spot behind a wall corner: does lightning strike there? |
| Fireball into a teleporter | Fire a FIREBALL into an active teleporter: does it come out at the destination? |
| Caster facing | After HEAL or LIGHT the caster faces down-left (5); after FIREBALL, the cast direction. |
| Hits on other levels | Hard to set up: a member left on another level standing on the cells of a fireball blast here. |
