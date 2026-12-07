# The main screen's player panels (retail, Amiga SKR)

The per-member panel of the main screen: what it is made of, what it shows and when, how clicks on it map to actions, and where the two layouts put it. The inventory screen is in [party.md](party.md) (Inventory) and [interaction.md](interaction.md); the cursor modes and commands the buttons start are in [party.md](party.md) (Commands and the leader). This page describes the original only; the bake's output is in [importer.md](importer.md).

Addresses refer to the Amiga SKR main program (loaded at `$1000`); names come from [symbols/shadowlands-amiga-skr.sym](symbols/shadowlands-amiga-skr.sym). Statements without a tag were read from the code. **Confirmed** marks what the emulator case `tools/retail_cases/PANEL.py` showed (captures in `assets/analysis/skr/checks/PANEL/`, compared pixel by pixel with the bake by `tools/retail_cases/PANEL_compare.py`). **[inferred]** means reasoned but not fully traced.

## Summary
- **Each member has one panel of 48×60 pixels:** a figure of a body in the member's colour, the name on top, two ring arrows on the left, ornaments and an HP bar at the bottom. Everything is inside the 48×60 box; nothing is drawn beside it.
- **The figure is the control.** Seven click zones on it are the panel buttons ([party.md](party.md), `$A800`): the head examines (or eats), the arms attack/use and take (or put/throw), the legs walk and walk in formation, the arrows rotate the inventory ring. The chosen part is drawn lit (gold) on the leader's figure while its cursor mode is on.
- **The picture tells the member's state:** the figure; its face when it is out of the leader's sight; a hooded away emblem when it is on another level; a skull when dead.
- **Overlays:** the hand item's icon on the left hand, a flame while the member gives light, damage taken and dealt as numbers on badges, the HP bar.
- **Two layouts** (Esc): four panels along the bottom, or one in each corner.
- **Everything is drawn in the level's palette;** colour 15 of the art becomes the member's colour (11–14).

## The panel's pieces
All images are ST word-interleaved (4 plane words per 16 pixels), 48 pixels wide.

| Piece | Address | Size | Where in the panel |
|---|---|---|---|
| figure | `$22090` | 48×60 | whole panel; outline in colour 15 |
| figure, fully lit | `$21AF0` | 48×60 | source of the lit parts |
| lit-part masks | `$25A4C`.. | 1 bit, 3 words a row | see Buttons |
| skull (dead) | `$254AC` | 48×60 | whole panel |
| away emblem | `$26C12` | 48×60 | whole panel |
| faces | `party_faces` `$35958` + `$5A0`·n | 48×60 | whole panel; quick start: `faces.dat` (confirmed: the warrior's face matched `faces.dat` entry 1) |
| light flame | `$25D22` | 16×6, opaque | (32, 5) |
| damage-taken badge | `$24CC4` | mask 48×11 (4 words a row) | (0, 2), colour 11 |
| damage-dealt badge | `$24D1C` | mask 32×14 (2 words a row) | (0, 19), colour 12 |
| small font | `$1F08` + 16·code | 6 rows of one word, advance byte (0 → 6) | names and numbers |
| pointer: sword, gauntlet | `$22A04`, `$22A84` | 16×16, attached sprites | the mouse pointer (below) |

The ring arrows, the ornaments and the bar's frame are part of the figure image; the figure has no separate frame.

**The small font** (`text_small` `$2520`): characters `' '..'^'`, 5 pixels used of each glyph, advance 6, drawn by OR in one colour (no background). `\` is drawn as £. Names are 8 characters, centred and space-padded (ctrl `+$7C`, [party.md](party.md)), so a name spans the panel's 48 pixels.

## What the panel shows
**The picture** (`$123DC`, `$12506`, `$12640`, `$1276C`, one routine per member), first match wins:
1. **dead** (`party_dead_mask` `$358DD`): the skull;
2. **the leader** (`$358DE`): the leader figure `$34B5C`, the figure with the selected parts lit;
3. **available**: the figure;
4. **unavailable and away** (`party_away_mask` `$3557C`): the away emblem;
5. **unavailable**: the member's face.

Each routine then turns colour 15 into the member's colour by flipping planes of the pixels that have all four planes set: member 0 plane 2 (→ 11), member 1 planes 0 and 1 (→ 12), member 2 plane 1 (→ 13), member 3 plane 0 (→ 14). This applies to every picture, faces and skull included.

**Unavailable** (`party_unavailable_mask` `$358DC`, rebuilt every redraw at `$11FF6–$1206E`) = the member's cell is not in the leader's visibility set (bit 7 of `map_slots`, [party.md](party.md) Light), or the member is away; the leader's own bit is cleared before the away mask is ORed in. So a member out of the leader's sight shows its face (confirmed), and an away member its emblem (confirmed). A leader who is away still shows its figure, because the leader test comes first, but gets the unavailable overlays **[inferred]**.

**The leader figure** (`panel_leader_compose` `$11E00`) is rebuilt only when `panel_highlight` (`$358E4`) differs from the value it was built for (`$358E5`): the figure is copied, then for each set bit the rows of the lit figure under that part's mask replace it (`$11F7C`). With no bit set the leader looks exactly like the others: retail marks the leader only through the lit part of the current cursor mode (confirmed: leader 0 with cursor mode 0 matched the plain figure).

**Overlays** (`panel_member_overlay` `$12106`), in this order:
1. **Name strip:** rows 0–5 cleared to colour 0, then the name in the small font at (0, 0), colour 11 + member (confirmed).
2. A **dead** member gets nothing more (no HP bar either).
3. An **unavailable** member gets only the damage-taken display (below), and its HP bar.
4. Otherwise:
   - **Light flame** at (32, 5) while ctrl `+$2A` bit 0 is set (the member gives light: a lit emitter carried or the LIGHT spell, [party.md](party.md)) (confirmed).
   - **Hand icon:** the slot-0 item's inventory icon (`object_icon` `$11C18`) at (0, 21), 16×16, colour 0 transparent (`$65CC`). It is drawn in the **level's palette**, not the inventory screen's (confirmed: the sword and the lit torch matched only when their icons were coloured with the level palette; deviations.md D-V10). The shield slot is not shown on the main screen (confirmed).
   - **Damage taken** (`portrait_dmg_display` `$12274`): the value is ctrl `+$44` if non-zero, else `+$48`; afterwards `+$48` = `+$44` and `+$44` = 0. So a hit shows in the redraw that applies it and the next one, then goes. If non-zero: the badge at (0, 2) in colour 11, then the number at (16, 5).
   - **Damage dealt** (`$121D8`): ctrl `+$46` (melee damage the member dealt, combat.md) if non-zero, else `+$4A`; then `+$4A` = `+$46`, `+$46` = 0. Badge at (0, 19) in colour 12, number at (3, 23).
   - **Numbers:** capped at 999, three digits from the pair table `$F98A`; each leading zero is dropped and moves the text 3 pixels right (half a character, so the number stays centred). Colour 8 (confirmed for 123 taken and 45 dealt; both gone a second after the values stopped being refreshed).
5. **HP bars** (`party_hp_bars` `$11994`, after all four panels): one row at y 56, from x 14, length `max(1, 32·min(HP, max)/max)` pixels (record `+$20`, ctrl `+$50`), in the member's colour; none at HP 0 and none for a dead member (confirmed at 10/20 and 1/17). The figure's own bar frame lies under it.

**Nothing shows sleep:** the panel code reads no sleep flag (record `+$07` bit 5).

**When it is drawn.** `panel_redraw` (`$11FE8`, from the main loop at `$17D64`, `$18234`, `$18276`, `$17DEC` and the scroll end `$12A98`) redraws all four panels into the back buffer on every main-loop pass while `$35956` is set (set at level entry `$4380` and at the end of a view scroll, cleared at the start of a scroll). So a panel follows the state within a pass (about 1/12 s), and a damage number stays up for about two passes.

## Buttons: the body parts
The hit test (`portrait_hit_test` `$AABA`) first finds the member's panel in the zone table `$12CDC` (x, y, 48, 60 per member), then the button in `$12CFE` (zones relative to the panel; first match wins, and together they cover the whole panel). A left click on **any** member's panel makes that member the leader (`$A68A`) if it isn't, clears `panel_highlight`, and, unless the new leader is dead or unavailable (then cursor mode 7), runs the button under the pointer for it (`$A7DA` → `panel_button_jt` `$A800`). So one click both selects a member and picks its action (confirmed: a click on member 2's head made it leader in the examine cursor). A right click opens that member's inventory ([party.md](party.md)).

| Button | Zone (x, y, w, h) | Part (as seen) | Lit bit, mask rows | Action (handler) |
|---|---|---|---|---|
| 0 | 2, 11, 7, 9 | upper arrow | bit 2, `$25CCE` rows 12–18 | rotate the ring forward: the hand goes to slot 15, slot 1 becomes the hand (`$A81E` → `$13DD6`); lit only while held |
| 1 | 2, 39, 7, 9 | lower arrow | bit 1, `$25CF8` rows 40–46 | rotate back: slot 15 becomes the hand (`$A848` → `$13DC4`); lit only while held |
| 2 | 22, 36, 26, 24 | right leg (screen right) | bit 6, `$25B24` rows 26–51 | walk cursor (mode 9, then 2 on release) (`$A872`) |
| 3 | 0, 14, 22, 22 | left arm (screen left) | bit 3, `$25C5C` rows 13–31 | attack/use/cast cursor (mode 6) (`$A88E`); held more than 30 calls with a torch in hand: light it or put it out ([party.md](party.md) Torches) |
| 4 | 22, 14, 26, 22 | right arm | bit 4, `$25AA0` rows 13–34 | take/operate cursor (mode 3) (`$A95C`); in mode 6 with a hand item: put/throw (mode 9, then 5), **both arms lit** (bits 3 and 4) |
| 5 | 0, 36, 22, 24 | left leg | bit 5, `$25BC0` rows 26–51 | walk in formation (mode 9, then 4; formation-leader bit) (`$A9B4`) |
| 6 | 0, 0, 48, 14 | head | bit 0, `$25A4C` rows 5–18 | examine cursor (mode `$A`) (`$A9DA`); in mode 6 with an edible hand item (module `+$25` bit 5): eat or drink it now, cursor mode 0, nothing lit |

Confirmed in the emulator: each button lit its part and set the cursor mode in the table (`btn0`..`btn6`, `btn4put`). Every press first wakes the leader and cancels its pending action ([party.md](party.md), `$AA28`).

**Holding.** The click code runs on every frame interrupt (`ui_mouse_handler` `$AAEE` → `portrait_click` `$A5FA`). In cursor modes 2 and 4 a button held since the last frame doesn't re-trigger (`$A640–$A656`); in the others the button's handler runs again every frame, which is how the attack button counts a torch hold. The ring buttons set mode `$C` (`$ACF8`): released, the mode returns to 0 and bits 1 and 2 clear; held, the mode drops to 0 every 30 calls (`$A81C`), so the ring rotates again about every 0.6 s.

**When the lit part goes off.** `panel_highlight` is cleared by a portrait click (before the new button sets its bit), opening the inventory (`$A730`), an examine click once its command is queued (`$ACE0`, mode 0), a put/throw click (`$B5AC` sets mode 0, `$B5B0`; the throw path returns there from `$B5F6`), the ring buttons' release, the leader's death (`$101C4`), the leader leaving the level (`$11D9C`) and level entry (`$17FB8`). The walk, take and attack cursors stay on after their clicks, so their part stays lit: once the command is queued, their handlers save the mode (`$AE96` attack, `$AFFC` walk, `$B17A` take, into `$AD38`) and set mode 9 (button held), whose release puts the saved mode back (`$AD42`) **[static]** (and confirmed in the emulator: interaction.md, the hold counts).

## The pointer
The pointer is a 16×16 image in two attached hardware sprites (`pointer_image_copy` `$DCDA` copies the image named by ui_block `+$10E`). There are two images: the **sword** (`$22A04`) and the **gauntlet** (`$22A84`). The cursor-mode click handlers set the sword each frame and switch to the gauntlet while a click there would act, e.g. the walk cursor over a visible floor point (`$B058`, `map_slots` bit 7); the examine, attack/use and take handlers do the same (`$AC56`, `$ADA2`, `$B0E4`). The sprite colours 16–31 are the level palette too (`palette_set` `$18498` writes both). The hotspot is the image's top left **[inferred]**.

## Layouts
`party_portrait_layout` (`$11BA4`, table `$11BF2`) writes each member's panel origin into ctrl `+$56`/`+$58` (and the screen offset `+$54`) and into the zone table `$12CDC`; Esc (`portrait_layout_toggle` `$11B8E`) switches between them ([party.md](party.md) Keyboard). The screen is 320×200.

| Layout | Member 0 | Member 1 | Member 2 | Member 3 |
|---|---|---|---|---|
| 0, bottom row (the start) | (0, 140) | (64, 140) | (192, 140) | (256, 140) |
| 1, corners | (0, 16) | (256, 16) | (0, 140) | (256, 140) |

The panels are opaque; between and around them the view shows. Confirmed in the emulator (`layout1`).

## Colours
The main screen uses the level's palette (`PALETTES.DAT`, chosen per level, [levels.md](levels.md)); Shadowlands' levels use palettes 0–3. The panel's colours:
- **member colours** 11–14: `$520` orange, `$231` green, `$124` blue in every palette; 14 is `$554` pale, except `$443` in palette 2. They draw the outline, the name and the HP bar.
- **badges:** taken in colour 11, dealt in colour 12, the same in every palette.
- **numbers:** colour 8, which varies (`$677`, `$664`, `$653`, `$776` in palettes 0–3).
- the art's other colours (4–6, 8, 10, 14) vary slightly between palettes; colour 7 is the black background.

## Shadoworlds
Its panel is a figure too (head = examine `$A`, left arm = attack/use 6, right arm = walk 2, legs = mode 4; cursor modes `$C32E` in the Shadoworlds program, [shadoworlds-mechanics.md](shadoworlds-mechanics.md)), but its art, layout and draw code are not traced. The bake has no Shadoworlds panel. What it would need: the figure and lit images, the part masks and zones, the badge and number positions and the layouts from the Shadoworlds program, and its faces (`PFACES`, 48×54, [shadoworlds.md](shadoworlds.md)).

## Open
- The pointer hotspot (the sprite position code at `$DC0E`.. is not traced).
- Shadoworlds' panel (above).
- DOS keeps this art in `PORTS.DAT` (not traced; the bake takes it from the Amiga program only).
