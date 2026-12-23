# Balance: the retail numbers

Every number that decides how strong the party and the monsters are in retail Shadowlands (Amiga), in one place, as the starting point for our own values. The mechanics behind them, with addresses, are in [combat.md](combat.md), [magic.md](magic.md), [monsters.md](monsters.md) and [party.md](party.md). This page only collects the numbers.

**Time:** all durations are in game ticks. A stock A500 runs about 12 ticks/s in dungeons and 11.5 outdoors (10.5 while walking); the 16.7 cap is reached only on near-empty screens. Each view scroll stops the game for about 1.9 s. Measured in the emulator (retail-checks E2, `tools/retail_cases/E2.py`). Seconds below use these rates.

Claims marked "confirmed in the emulator" were measured on the Amiga SKR in FS-UAE; the case files are in `tools/retail_cases/`.

**Workflow:** these tables become the game's rule data, which also generates the in-game rulebook (design.md). Review each table here, then record the new values and the reason in [design.md](design.md). The retail tables stay as they are, as the reference.

## What looks broken
- **DOS-only:** party melee against defence ≥ 31 always does 1 (combat.md). The Amiga is fine.
- **Melee doesn't scale with level.** Combat level only raises to-hit; damage is weapon + strength (max 20 + 40 with a sword). A level 1 and a level 50 fighter hit equally hard.
- **Magic scales without limit.** Damage spells grow linearly with magic level (`× (L/3 + 1)`), ignore armour, and can't miss. At level ~55 a fireball does 500.
- **Tables overflow** above their range (LIGHT from magic level 18 and others; design.md). Confirmed in the emulator (S12): LIGHT at level 18 gives no light, at level 20 intensity `$0A` for 5664 ticks, a very weak light for about 8 minutes.
- **Friendly fire kills the party.** A FIREBALL whose path is blocked by a member next to the caster bursts on the spot, and the whole party takes the full blast: 57 each at levels 0–2, 28 HP after FORCE, which wipes a fresh party. In the quickstart formation member 0 can't cast east, south, or on a diagonal other than north-west without this (magic.md). Confirmed in the emulator (S2, `tools/retail_cases/S2.py`).
- **Punching a monster that can't fight back about doubles the XP rate.** If the monster isn't in melee (for example the member stands outside its territory), every blow is cut short and the member strikes again: fists every 5–13 ticks (5–6 with the button held) instead of 14, a weapon every 13–21 instead of 16, depending on the direction (combat.md, cut blows). Each blow still gives +20 XP and its damage (C1, T7).
- **Armour is weak.** Only shields exist (10–50); armour 50 cuts monster damage by only 1/20, and the to-hit reduction hardly matters against attack-90 monsters, whose to-hit stays at the 99 cap.
- **Rats can't be hurt** by anything the party does. Confirmed in the emulator (C4): the attack picker never offers a rat, a forced attack command walks onto it without swinging, and the bow doesn't fire at it.
- **But rats do bite.** They use the ordinary monster melee: attack 0 and damage class 0 (0–2), which hits about 79 % against a member with no shield. A rat bites once per 30 ticks (AI period 1, 17 records) or 45 (period 2, 5 records). That is about 0.75 per bite, about 18 points a minute at period 1. Hits of 1–2 are fully soaked, so a rat first drains its target's FORCE (70 FORCE lasts about 2700 ticks, ≈ 3.7 min), then its HP at about the same rate; regeneration (+3 per 700 ticks) can't keep up. A quickstart member (16–20 HP) then dies in about a minute, so an unshielded member left next to a rat dies in about 5 min, and the rat moves on to the next member in reach (R1_monsters_1). Confirmed in the emulator (R1_balance_2, R1_balance_3, R1_monsters_1).
  - **The only defences** are armour and walking away. A shield lowers the rat's to-hit 1:1 (75 − armour: about 25 % real with a 50 shield, so about a third of the drain). The band cut, from armour 31 up, is ⌊d/20⌋ or more and never changes a 1–2 bite. From the code (`to_hit` `$115BE`). Confirmed in the emulator (R2_balance_2): over 160 bites each, 0.75 HP per bite unshielded and 0.22 with armour 50 (expected 0.24). The bite rhythm stays at one per 30 ticks. A 50 shield cuts the drain to under a third, about 5 points a minute, so 70 FORCE lasts about 13 min.
  - **Target choice:** a scan (`$14E8E`–`$14F12`) takes the first visible member counting from a random one (`rng & 3`, `$14ECE`), with no preference for the nearest. A bump while walking (`$14E38` → `$15586`) or a blocked chase step (`$14FEC`) takes the member in the way. At every bite the rat turns to its target, then the lowest-index member in front of it becomes the target (`melee_reach_party` `$1150C` loops members 0–3). So with two members in front, the lower index always takes the bites.
  - **When the bitten member walks off,** the rat switches only if another member is then in front of it. It does so at once, without breaking its 30-tick rhythm. Otherwise it follows the member wherever it goes in sight, since a free roamer's box is the whole level, and ignores members it passes unless one blocks a chase step. Confirmed in the emulator (R2_balance_1: followed member 1 six cells away and back round the party for 1800 ticks, biting only it; R2_balance_3: switched to member 3 with the next bite 30 ticks after the last).
  - **Finding the party:** the scan counter starts at 1, so the rat scans at its first look, usually within about 40 ticks. Later scans come every 40 look ticks (`$155AA`), about 500–700 ticks apart. Sight is 15 cells (`+0x2C` = `$10`) and needs a clear line. Within 15 cells the rat finds the party at once and arrives at about 32 ticks per cell (first bite 45–108 ticks from 2 cells, 302–422 from 10, 462–692 from 15). From 16 cells on it must first wander into range: 288–688 ticks at 16 cells, 136–3966 or more than 4000 at 20, mostly 1600–4000 or more at 35–50. Of 47 detections, 46 came by scan and 1 by a bump. Confirmed in the emulator (R2_balance_4, 6 trials per distance).
- **XP comes from swinging, not winning:** +20 per swing, hit or miss; nothing for kills.
- **999-HP monsters** (a "boss" value) sit on ordinary levels: `monster2` ×27, `monster6` ×6, `tfireman` ×3, `monster7` ×2, `monster4` ×1, the Lyncher.
  - **What they are.** The 999-HP `monster6` records are scorpions (the curled tail is plain in the sprite) and the `monster2` ones look like snakes; both live on levels 8–11. All 999-HP records of both types share defence 90, combat 90, damage class 15 and aggression 9. Their weak siblings (HP 30, defence 0, attack 0) are free-roaming filler.
  - **Hard to hurt in melee, not immune.** With defence 90 the party's to-hit is `2·combat level − 15` plus at most +25 for a weapon in perfect condition, and the band cut takes ⌊d/6⌋. In the emulator a warrior with a full sword, rising from combat level 2 to 6, landed 12 hits in 3000 ticks (≈ 4 min), 2–14 each, 94 HP in all, while the scorpion killed him at once unless his HP was held by poke (`tools/retail_cases/SCORPION.py`). On DOS every such hit deals 1 (combat.md), so there they are unkillable in practice. Monster HP is never shown, so a player sees no effect either way.
  - **Spells hurt them fully** (no to-hit, no armour cut): FIREBALL 84 and MINE 162 at magic level 4 (`tools/retail_cases/SCORPION_FB.py`), so about 12 fireballs or 7 mines per scorpion. Seen on DOS by the user: enough fireballs kill one.
  - **They bite for 100–300:** damage class 15 (the next highest, class 14, is 50–200). The bake has 52 class-15 records: these 33 plus `monster7` ×8, `monster4` ×5, `tfireman` ×3, `tvalk`, `tanubis` and the Lyncher, of any HP. FORCE takes at most half + 1 of a bite, so one bite kills a fresh member. On DOS the user saw a single hit of 100 and a member die with its HP frozen at 200.

## Coins and slots
Static count from the object lists (all levels; coins loose, in containers, or hidden until a gate shows them). A slot's price is its three counters: gold `+0x1A` (a byte; `+0x1B` is the record's level byte), copper `+0x20`, silver `+0x21` (interaction.md, `tslot`). Every price matches its sign except level 4's bread (sign 2 copper, slot 3).

| | Gold | Silver | Copper |
|---|---|---|---|
| Coins placed | 46 | 28 | 17 |
| All slot prices | 42 | 14 | 12 |

| Level | Coins placed (gold / silver / copper) | Slots (price) |
|---|---|---|
| 1 | 1 / 1 / 0 | — |
| 2 | 1 / 7 / 3 | 4 hint slots, 1 silver each |
| 3 | 12 / 2 / 2 | 3 lucky dips, 3 gold each; 6 at 1 gold; 4 at 1 silver |
| 4 | 4 / 1 / 3 | bread 3, chicken 3, steak 4 copper; 1 at 1 gold; 1 at 1 silver |
| 5 | 4 / 1 / 0 | "4 GOLD FOR REFRESHMENT"; 1 at 1 gold |
| 6 | 7 / 6 / 4 | 1 at 2 gold + 2 silver + 2 copper ("2-4-3-1"); 3 at 1 gold; 1 at 1 silver |
| 8 | 6 / 0 / 0 | 4 lucky dips, 3 gold each |
| 9 | 0 / 0 / 0 | 2 at 1 silver |
| 10 | 11 / 10 / 5 | 4 at 1 gold ("AS MANY GOLD AS PAGES IN THE BOOK OF DARKNESS") |

- **In order, gold runs short:** through level 3 the slots ask 15 gold and 14 exist (3 of them hidden); level 8's lucky dips (12 gold) come before level 10's 11 gold. Copper is short at level 4's shops (10 asked, 8 placed so far). Silver is plentiful.
- **No slot is on the route.** A static check of each level's map (walls, secret walls, in-level teleporters and pits; every non-slot door counted as open) connects all arrivals to all exits with the slot-opened doors and teleporters shut. That's optimistic, but no slot guards anything the route needs:
  - level 3's five 1-gold portcullises ("MAKE THE RIGHT CHOICE ... WHICH IS THE LEFT") lead to side rooms with four Valkyries, a hidden brick and the level's 3 hidden gold, so the right door pays back 3;
  - level 5's 1-gold sliding doors open a room with two altars;
  - level 10's chain of four 1-gold slots (each shows the next slot and a torch, the last a teleporter) leads nowhere new.
- **What slots buy** (gate targets): hint plaques (L2 ×4, L3 ×4, L4, L6 ×5, L9 ×2, silver or 1 gold, the "2-4-3-1" combination for 2 gold + 2 silver + 2 copper); food (L4, copper); a shield and a delayed chest with a bow, a silver coin and a book (L4); a chest of five flasks and a fountain (L5, 4 gold); a scroll (L3, 1 gold).
- **Lucky dips are fixed, not random:** level 3 (3 gold each) gives two flasks, a bow, or a book and food; level 8 (3 gold each) gives food, flasks, **two mummies**, or a chest of **six gold**.
- **Plate coins come back.** Level 8 "3 COINS": the three coins can be taken from plate 10904 afterwards and the doors stay open (they latch), so the puzzle costs nothing (`tools/retail_cases/COINS_L8.py`). Level 9 "TOSS A COIN" is a chain of four pit-and-plate pairs; one coin carries a member through all four, picked up from each plate in turn, and is kept (`tools/retail_cases/COINS_L9.py`).

## The party

**Template party** (quickstart; the manual's names for them: [manual.md](manual.md), The party):

| Member | Combat level | Magic level | Strength | HP | Food / water / FORCE |
|---|---|---|---|---|---|
| MAGICIAN | 1 | 2 | 14 | 16 | 70 / 70 / 70 |
| WARRIOR | 2 | 1 | 20 | 20 | 70 / 70 / 70 |
| ORC | 2 | 2 | 17 | 17 | 70 / 70 / 70 |
| PRIEST | 1 | 2 | 12 | 18 | 70 / 70 / 70 |

**Character creation:** four sliders summing to 125–175 map onto combat level 1–3, magic level 1–3, strength 5–20 and HP 10–30.

**Experience:**
- **Combat XP:** +20 per swing or bow shot; +2 × damage per melee hit.
- **Magic XP:** scroll power + 20 per cast.

| Level → next | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9+ |
|---|---|---|---|---|---|---|---|---|---|
| combat XP | 300 | 800 | 800 | 800 | 1000 | 1200 | 1600 | 1800 | 2000 |
| magic XP | 400 | 800 | 800 | 800 | 1000 | 1200 | 1600 | 1800 | 2000 |

**Per level-up:**
- **Combat:** max strength +4..8, max HP +5..12.
- **Magic:** max HP +3..10.
- **Caps:** levels 99, max HP 999. Current values aren't raised.

## Hitting

**Cadence:** a sword swing every 16 ticks (≈ 1.3 s), its blow 11 ticks after the start; a punch every 14 ticks (≈ 1.15 s), its blow after 3. Confirmed in the emulator (T7, C1).

**To-hit:** `clamp(50 + 2·attack − (defence − 25) + condition bonus, 1, 99)` against a d100 table, where 99 always hits and 1 always misses.
- **Party:** attack = combat level.
- **Monsters:** their attack, halved when outside their wanted light.
- **Real hit rates:**

  | Chance | 1 | 10 | 25 | 50 | 75 | 90 | 99 |
  |---|---|---|---|---|---|---|---|
  | hits | 2.3 % | 10.9 % | 25.4 % | 54.3 % | 79.3 % | 91.4 % | 99.2 % |

| Weapon condition | < 11 | 11–25 | 26–75 | 76–90 | 91–98 | ≥ 99 |
|---|---|---|---|---|---|---|
| to-hit bonus | −10 | 0 | +10 | +15 | +20 | +25 |

## Damage

**Party melee:** `rand(weapon min..max, scaled by condition) + strength bonus`, then the armour cut.
- **Condition scaling** truncates: `hi = max · ⌊condition · 256 / max condition⌋ >> 8`. A weapon loses its top point of damage after its first point of wear (a sword at 98 of 99 does 1–19).
- **The torch's condition is its fuel.** It does 8 only at full fuel, 7 after one point has burned, 4 at half. A burning torch gets weaker as it burns: in 110 torch hits the maximum was 7 and the late hits were all ≤ 4. Confirmed in the emulator (C9, `tools/retail_cases/C9.py`).

| Weapon | Damage | Weight (kg) |
|---|---|---|
| sword | 1–20 | 2.5 |
| axe | 5–20 | 2 |
| double axe | 5–30 | 2.5 |
| hammer | 1–15 | 2.5 |
| torch | 1–8 (8 only at full fuel) | 3.25 |
| dagger | 1–6 | 2.5 |
| fists | 1–6 | — |
| staff, stick | 1–3 | 2.5 / 1.5 |

| Strength | < 11 | 11–30 | 31–50 | 51–75 | 76–90 | ≥ 91 |
|---|---|---|---|---|---|---|
| damage bonus | −10 | 0 | +10 | +20 | +30 | +40 |

| Defender armour / defence | < 31 | 31–50 | 51–75 | 76–98 | ≥ 99 |
|---|---|---|---|---|---|
| damage cut | none | −1/20 | −1/10 | −1/6 | −1/5 |

**Shields** (the only armour): 10, 20, 30, 40, 50 by frame.

**Bow:** an arrow's damage comes from `[4 8 12 16 16 20 20 20 24 24 24 24 28 28 28 28]`, indexed by (combat + magic level)/2 plus a 0–2 cost roll. Each shot costs 1–3 charges. On impact, `[0 0 1 1 2 3 4 5 5 6 7]` by target defence / 10 is subtracted. No roll, no XP.
- Confirmed in the emulator (C10, `tools/retail_cases/C10.py`): with combat 1 and magic 2, costs 1/2/3 gave 8/12/16 exactly.
- The last shot's cost is clamped to leave 1 charge, and the bow never fires at 1. A 15-charge bow gave 7 arrows.
- The first arrow comes about 7 ticks after the command, then one every 25 (≈ 2 s).

**Thrown items:** 1–4 (1 if the item weighs under 1 kg).

**Monster melee** by damage class (min–max):

| Class | 0 | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 10 | 11 | 12 | 13 | 14 | 15 |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| damage | 0–2 | 1–3 | 0–6 | 1–5 | 0–10 | 0–20 | 0–30 | 0–40 | 8–50 | 8–60 | 10–70 | 10–80 | 10–90 | 10–100 | 50–200 | 100–300 |

- **Rats** (`trat`, all 22 records): attack 0, class 0, aggression 0, HP 30. A bite every 15 AI ticks (monsters.md), so every 30 ticks at AI period 1 and 45 at period 2. In 80 bites at period 1, 0.78 per bite against FORCE and 0.71 against HP (0.75 over 160 bites in R2_balance_2) (R1_balance_2, R1_balance_3).

**Monster ranged:** a fireball of attack + 3 (area damage, no armour). The Anubis and the Lyncher fire volleys of three.
- **Volleys:** the Lyncher fired three balls in one tick about every 55 ticks (≈ 4.5 s) while ≥ 4 cells away (M12).
- **Only inside the territory:** a ranged monster neither chases nor fires while the party is outside its box, even in plain sight (M4).

| Aggression | 0 | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 |
|---|---|---|---|---|---|---|---|---|---|---|
| ranged fire chance | 64 % | 67 % | 70 % | 73 % | 76 % | 79 % | 82 % | 86 % | 89 % | 92 % |
| melee pause (AI ticks) | 9 | 8 | 7 | 6 | 5 | 4 | 3 | 2 | 1 | 0 |

**Damage taken by a member:**
- **FORCE** soaks up to half + 1 of every hit, until it runs out (max 70). Hits of 1–2 are soaked completely; 3 → 1, 10 → 4, 20 → 9 reach HP. Confirmed in the emulator (C5, `tools/retail_cases/C5_C6.py`).
- **Refills:** the FORCE potion, revival, and the inventory FORCE button.

## Monsters in the data
| Type | Count | Levels | HP | Defence | Attack | Damage class | Aggression | Ranged-capable | Free roamers |
|---|---|---|---|---|---|---|---|---|---|
| monster1 | 26 | 7–13 | 30–141 | 0–70 | 0–90 | 0–12 | 0–9 | 0 | 17 |
| monster2 | 30 | 8–11 | 30 (+27×999) | 0–90 | 0–90 | 0–15 | 0–9 | 0 | 3 |
| monster4 | 18 | 4–13 | 50–201 (+1×999) | 0–90 | 30–90 | 3–15 | 9 | 6 | 0 |
| monster5 | 8 | 1 | 1–30 | 0 | 0 | 0 | 0 | 0 | 2 |
| monster6 | 13 | 8–11 | 30–72 (+6×999) | 0–90 | 0–90 | 0–15 | 0–9 | 0 | 5 |
| monster7 | 53 | 2–6 | 15–137 (+2×999) | 0–90 | 0–90 | 0–15 | 0–9 | 22 | 24 |
| tmummy | 21 | 8–10 | 30–160 | 0–50 | 0–90 | 0–13 | 0–9 | 0 | 7 |
| trat | 22 | 2–5 | 30 | 0 | 0 | 0 | 0 | 0 | 17 |
| tfireman | 8 | 4–12 | 75–245 (+3×999) | 0–60 | 0–90 | 0–15 | 6–9 | 4 | 0 |
| tvalk | 11 | 3–6 | 10–110 | 0–40 | 0–90 | 0–15 | 0–9 | 5 | 1 |
| tanubis | 24 | 8–11 | 40–135 | 0–90 | 30–90 | 2–15 | 4–9 | 22 | 0 |
| tlyncher | 1 | 13 | — (+1×999) | 90 | 90 | 15 | 9 | 1 | 0 |

| Level | Monsters |
|---|---|
| 1 | monster5 ×8 |
| 2 | monster7 ×9, trat ×6 |
| 3 | monster7 ×9, tvalk ×6, trat ×6 |
| 4 | trat ×8, monster7 ×3, monster4 ×2, tfireman ×1 |
| 5 | monster7 ×11, tvalk ×3, tfireman ×3, trat ×2 |
| 6 | monster7 ×21, tvalk ×2, monster4 ×2 |
| 7 | monster1 ×19, monster4 ×3 |
| 8 | monster6 ×8, monster2 ×6, tmummy ×6, tanubis ×3, monster4 ×2 |
| 9 | monster2 ×10, tmummy ×7, tanubis ×5, monster6 ×1 |
| 10 | monster2 ×10, tmummy ×8, tanubis ×7 |
| 11 | tanubis ×9, monster2 ×4, monster6 ×4 |
| 12 | tfireman ×4, monster4 ×3 |
| 13 | monster1 ×7, monster4 ×6, tlyncher ×1 |

- **Sight:** 63 cells (140 records), 15 (89), 1 (`monster5`, 6).
- **Speed:** a monster thinks every 1–3 game ticks and steps 1/16 cell: 16, 32 or 48 ticks per cell for tick periods 0, 1, 2. The party walks 8 ticks per cell (≈ 0.66 s), diagonals included, so even the fastest monster walks at half party speed. Confirmed in the emulator (T8, `tools/retail_cases/T1_T8.py`).
- **Pursuit speed-up:** a monster with aggression ≥ 8 whose module has `+0x36` bit 4 and whose tick period `+0x10` isn't 0 gets `+0x10 −= 1` on entering pursuit (state 6); for the tanubis (1 → 0) that is one step per tick. The rule is generic (test records of monster1 and monster7 with aggression `$99` and `+0x10 = 1` got it, M5), but in the retail data only the 9 tanubis records qualify (monsters.md).

## Magic

**Damage spells:** `D = (power + 4)/2 · (magic level/3 + 1)`. With power 50:

| Magic level | 1 | 3 | 6 | 9 | 18 | 50 |
|---|---|---|---|---|---|---|
| D | 27 | 54 | 81 | 108 | 189 | 459 |

| Spell | Damage / effect | Level needed |
|---|---|---|
| FIREBALL | D + 30, area (57 at L 0–2, 84 at L 4: confirmed, S2, S8) | 0 |
| MULTI FIREBALL | 3 × D, area, spread | 4 |
| WATERBALL / MULTI | D / 3 × D, area | 4 |
| LIGHTENING | D, area at the target, no flight | 4 |
| MINE | 3 × D, area, when anything steps on it (162 at L 4, 42 at the outer ring: confirmed, S5) | 4 |
| POISON CLOUD | (rng & 1) + 4 − decay per cloud tick for 6 × power / decay ticks, not undead. At L 4 one cloud killed members with 200 HP and 70 FORCE standing in it (confirmed, S6) | 4 |
| UNDEAD | D to undead, **heals** others (party by D/2) | 4 |
| FREEZE | stops creatures for min(255, power × k + 120) ticks (k = 1/2/3 for L < 4 / < 8 / ≥ 8), plus their normal step gap. With power 50 that is 220 at L 4–7 (≈ 18 s); the 170 band can't be cast, since FREEZE needs L 4 (confirmed, T2) | 4 |
| HEAL | power × 0.5 / 1 / 2 / 3 by level band + 1–8 | 4 |
| ARMOUR, STRENGTH | +6–36 for 100–250 ticks by level band | 4 |
| LIGHT | intensity `$20` – `$60` by level; 2240–3840 ticks. 2240 at L 0 (≈ 3.1 min), 2560 at L 1–2, `$60` for 3200 at L 6; constant, then fades 2 per tick (confirmed, T1, S12) | 0 |

- **Cast time:** the spell is released 24 ticks after the command for HEAL and LIGHT (≈ 2 s), 18 for FIREBALL and FREEZE (≈ 1.5 s), 12 for MINE and LIGHTENING (≈ 1 s). Confirmed in the emulator (T6).
- **The area pattern:** a 13-cell diamond. Damage falls off to ¾, ½ and ¼ outward (`d − (d/4)·f`), and walls cut it.
- **The party is not spared:** area damage hits party members too. A mine at L 4 does 162 to the member who steps on it and 42 to members two cells away (S5).
- **Element modifiers** exist in code but nothing uses them. Confirmed in the emulator (S8): a tfireman takes 84 from FIREBALL and 54 from WATERBALL at L 4, exactly FIREBALL's +30 apart.

**Cheap casts win, twice over.** Both the damage and the XP have a flat part that doesn't depend on the charge:
- FIREBALL's +30 dwarfs the charge's share at low charges: at L 5 a 1-point fireball does 34, a 10-point one 44, a full one 84.
- Every cast gives magic XP of charge + 20: 21 XP for a 1-point cast against 70 for a full scroll that took 49 FORCE, so per FORCE spent cheap casts level about 15 times faster. The level then multiplies D (`L/3 + 1`), so the strategy feeds itself: at L 16 a 1-point fireball does 42 and a 10-point one 72.

| Level, charge | 1 | 10 | 25 | 50 |
|---|---|---|---|---|
| L 5: FIREBALL / WATERBALL | 34 / 4 | 44 / 14 | 58 / 28 | 84 / 54 |
| L 5: FREEZE ticks (our 16.7/s; retail ≈ 11.8/s) | 122 (7.3 s; 10.3 s) | 140 (8.4 s; 11.9 s) | 170 (10.2 s; 14.4 s) | 220 (13.2 s; 18.6 s) |
| L 8: FIREBALL / FREEZE ticks | 36 / 123 | 51 / 150 | 72 / 195 | 111 / 255 |

Retail's interface made many small casts awkward (the inventory screen hides the view); ours doesn't, so this is how magic plays here. The formulas are retail's, confirmed in the emulator (S2, S8); our tick rate shortens every duration in real time by about 30 % against a stock A500.

## The first full playthrough (the user, 2026-12-23)
Shadowlands was finished end to end in our game: every puzzle works as intended, and the balance is no worse than retail's. Conditions: food and water rates loosened a lot, every member at magic level 5 from the start, the encumbrance Enhancements on (each member carried 2–3 chests for keys and coins). A proper run comes next.
- **Encumbrance was the main pain:** carrying chests for keys and coins. With the Enhancements it is fine.
- **FORCE isn't scarce.** Practically everything drainable was left behind (about a hundred torches, many rations and hellhound steaks, unused weapons and bows); scrolls could have been kept charged without it. Magic level 2 on everyone (drain ×2) looks sufficient, 5 (×3) a luxury. Potions were carried all game and never needed.
- **Melee: barehanded is genuinely better.** Weapons add less damage than expected and strength does most of it; fists swing faster. Fights split into easy and impossible with little between, so the best axe (hits of about 45 against 25) changes little. Combat levels at the end: 10, 8, 8, 8, all from routine fights.
- **Magic:** cheap casts (above) carried the game; the designated wizard ended at magic level 16 from them. Books are of little use when a scroll can be charged while walking and cast at once.
- **FREEZE felt short and unreliable:** short because low charges sit near its 120-tick base and our ticks run faster; unreliable because the ball can fly through a creature coming at it (magic.md, Consequences worth knowing; D-S9, open).

## Survival

| Timer | Period (game ticks) | Asleep |
|---|---|---|
| food −1 | 600 (≈ 50 s) | 60 |
| water −1 | 500 (≈ 41 s) | 50 |
| regeneration: +3 strength, then +3 HP (needs food and water > 0) | 700 (≈ 1 min) | 100 |
| starvation: −1 / −3 strength, then damage | 700 | 100 |

- Confirmed in the emulator (T4, P4): food and water awake and asleep, and regeneration asleep (+3 HP every 100 ticks). A full food bar lasts 42,000 ticks (≈ 57 min in dungeons, 60 outdoors), water 35,000 (≈ 48–50 min). An idle quickstart party starved to death at about tick 57,450.

- **Food:** a ration gives 50 of 70.
- **Potions** (power 50):
  - water = 70;
  - FORCE +50;
  - strength +12 for 1300 ticks;
  - armour +12 for 1200 ticks;
  - heal +50.
- **Torches:** fuel 36 or 99, burning 1 per 92 ticks while carried. Their light falls off as fuel runs low.
  - A 36 torch taken from a wall goes out 3220 ± 8 ticks later (≈ 4.4 min); a 99 torch lasts about 9016 (≈ 12 min). Confirmed in the emulator (T3).
  - At fuel ≥ 20 it lights 21 cells brightly (5 × 5 minus the corners) and 16 dimly; at fuel 8–15, 5 and 8 (P1).
  - Fighting with it costs fuel on top of burning: 1 in 4 blows (`rng & 3 == 0`, `$107A2`), the same wear roll as any hand weapon. The roll runs once per blow, before the reach check, so a blow that misses still wears the torch. Wear never takes fuel below 1. Confirmed in the emulator (R1_balance_1): 35 wear in 147 blows, and 61 fuel lost in 2400 ticks = 26 burnt + 35 worn. The older "1 per 7" (C9) counted fuel-change events, which undercount.
- **Carrying capacity:** strength + 30 kg; over it, walking is half speed.

## Needs an emulator
No open questions.

### Undecidable from retail
The design calls on these are recorded in design.md ("Monsters and retail bugs: where we leave retail"); this list keeps the retail facts.

- **Lowest-index bias:** at every bite cycle a monster's melee target becomes the lowest-index member touching its front slab (`melee_reach_party` `$1150C` loops members 0–3), while the scan picks from a random start. So with two members in front, the lower-numbered one always takes the blows. Retail behaviour is measured, but the code can't say whether the bias was intended. Design call: keep the index bias, or rotate or randomise among the members in reach.
- **Rat target persistence:** a free-roaming rat (box = whole level, sight 15 cells) whose target walks away follows it across the level, ignoring members it passes unless one blocks a chase step (R2_balance_1, R2_balance_3). Retail behaviour is measured; whether it is wanted is not something retail can decide. Design call: keep the target, or switch to the nearest member.
