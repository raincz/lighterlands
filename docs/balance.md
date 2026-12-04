# Balance: the retail numbers

Every number that decides how strong the party and the monsters are in retail Shadowlands (Amiga), in one place, as the starting point for our own values. The mechanics behind them, with addresses, are in [combat.md](combat.md), [magic.md](magic.md), [monsters.md](monsters.md) and [party.md](party.md). This page only collects the numbers.

**Workflow:** these tables become the game's rule data, which also generates the in-game rulebook (design.md). Review each table here, then record the new values and the reason in [design.md](design.md). The retail tables stay as they are, as the reference.

## What looks broken
- **DOS-only:** party melee against defence ≥ 31 always does 1 (combat.md). The Amiga is fine.
- **Melee doesn't scale with level.** Combat level only raises to-hit; damage is weapon + strength (max 20 + 40 with a sword). A level 1 and a level 50 fighter hit equally hard.
- **Magic scales without limit.** Damage spells grow linearly with magic level (`× (L/3 + 1)`), ignore armour, and can't miss. At level ~55 a fireball does 500.
- **Tables overflow** above their range (LIGHT from magic level 18 and others; design.md).
- **Armour is weak.** Only shields exist (10–50); armour 50 cuts monster damage by only 1/20, and the to-hit reduction hardly matters against attack-90 monsters, whose to-hit stays at the 99 cap.
- **Rats can't be hurt** by anything the party does.
- **XP comes from swinging, not winning:** +20 per swing, hit or miss; nothing for kills.
- **999-HP monsters** (a "boss" value) sit on ordinary levels: `monster2` ×27, `monster6` ×6, `tfireman` ×3, `monster7` ×2, `monster4` ×1, the Lyncher.

## The party

**Template party** (quickstart):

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

| Weapon | Damage | Weight (kg) |
|---|---|---|
| sword | 1–20 | 2.5 |
| axe | 5–20 | 2 |
| double axe | 5–30 | 2.5 |
| hammer | 1–15 | 2.5 |
| torch | 1–8 | 3.25 |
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

**Thrown items:** 1–4 (1 if the item weighs under 1 kg).

**Monster melee** by damage class (min–max):

| Class | 0 | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 10 | 11 | 12 | 13 | 14 | 15 |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| damage | 0–2 | 1–3 | 0–6 | 1–5 | 0–10 | 0–20 | 0–30 | 0–40 | 8–50 | 8–60 | 10–70 | 10–80 | 10–90 | 10–100 | 50–200 | 100–300 |

**Monster ranged:** a fireball of attack + 3 (area damage, no armour). The Anubis and the Lyncher fire volleys of three.

| Aggression | 0 | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 |
|---|---|---|---|---|---|---|---|---|---|---|
| ranged fire chance | 64 % | 67 % | 70 % | 73 % | 76 % | 79 % | 82 % | 86 % | 89 % | 92 % |
| melee pause (AI ticks) | 9 | 8 | 7 | 6 | 5 | 4 | 3 | 2 | 1 | 0 |

**Damage taken by a member:**
- **FORCE** soaks up to half + 1 of every hit, until it runs out (max 70).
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
- **Speed:** a monster thinks every 1–3 game ticks and steps 1/16 cell.

## Magic

**Damage spells:** `D = (power + 4)/2 · (magic level/3 + 1)`. With power 50:

| Magic level | 1 | 3 | 6 | 9 | 18 | 50 |
|---|---|---|---|---|---|---|
| D | 27 | 54 | 81 | 108 | 189 | 459 |

| Spell | Damage / effect | Level needed |
|---|---|---|
| FIREBALL | D + 30, area | 0 |
| MULTI FIREBALL | 3 × D, area, spread | 4 |
| WATERBALL / MULTI | D / 3 × D, area | 4 |
| LIGHTENING | D, area at the target, no flight | 4 |
| MINE | 3 × D, area, when anything steps on it | 4 |
| POISON CLOUD | (rng & 1) + 4 − decay per cloud tick for 6 × power / decay ticks, not undead | 4 |
| UNDEAD | D to undead, **heals** others (party by D/2) | 4 |
| FREEZE | stops creatures for min(255, power × k + 120) ticks (k = 1/2/3 by level) | 4 |
| HEAL | power × 0.5 / 1 / 2 / 3 by level band + 1–8 | 4 |
| ARMOUR, STRENGTH | +6–36 for 100–250 ticks by level band | 4 |
| LIGHT | intensity `$20` – `$60` by level; 2240–3840 ticks | 0 |

- **The area pattern:** a 13-cell diamond. Damage falls off to ¾, ½ and ¼ outward, and walls cut it.
- **The party is not spared:** area damage hits party members too.
- **Element modifiers** exist in code but nothing uses them.

## Survival

| Timer | Period (game ticks) | Asleep |
|---|---|---|
| food −1 | 600 | 60 |
| water −1 | 500 | 50 |
| regeneration: +3 strength, then +3 HP (needs food and water > 0) | 700 | 100 |
| starvation: −1 / −3 strength, then damage | 700 | 100 |

- **Food:** a ration gives 50 of 70.
- **Potions** (power 50):
  - water = 70;
  - FORCE +50;
  - strength +12 for 1300 ticks;
  - armour +12 for 1200 ticks;
  - heal +50.
- **Torches:** fuel 36 or 99, burning 1 per 92 ticks while carried. Their light falls off as fuel runs low.
- **Carrying capacity:** strength + 30 kg; over it, walking is half speed.
