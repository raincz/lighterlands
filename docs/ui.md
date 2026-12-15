# The main screen's player panels, messages and the inventory screen (retail, Amiga SKR)

The per-member panel of the main screen: what it is made of, what it shows and when, how clicks on it map to actions, and where the two layouts put it. Then the message box a sign shows its text in (Messages), and the inventory screen's art and layout (Inventory screen; what its zones do is in [party.md](party.md) (Inventory) and [interaction.md](interaction.md)); the cursor modes and commands the buttons start are in [party.md](party.md) (Commands and the leader). This page describes the original only; the bake's output is in [importer.md](importer.md).

Addresses refer to the Amiga SKR main program (loaded at `$1000`); names come from [symbols/shadowlands-amiga-skr.sym](symbols/shadowlands-amiga-skr.sym). Statements without a tag were read from the code. **Confirmed** marks what the emulator case `tools/retail_cases/PANEL.py` showed (captures in `assets/analysis/skr/checks/PANEL/`, compared pixel by pixel with the bake by `tools/retail_cases/PANEL_compare.py`), or, for messages, `tools/retail_cases/SIGN.py` (captures in `assets/analysis/skr/checks/SIGN/`, compared by `tools/retail_cases/SIGN_compare.py`), or, for the inventory screen, `tools/retail_cases/INVSCREEN.py` (captures in `assets/analysis/skr/checks/INVSCREEN/`, compared by `tools/retail_cases/INVSCREEN_compare.py`). **[inferred]** means reasoned but not fully traced.

## Summary
- **Each member has one panel of 48×60 pixels:** a figure of a body in the member's colour, the name on top, two ring arrows on the left, ornaments and an HP bar at the bottom. Everything is inside the 48×60 box; nothing is drawn beside it.
- **The figure is the control.** Seven click zones on it are the panel buttons ([party.md](party.md), `$A800`): the head examines (or eats), the arms attack/use and take (or put/throw), the legs walk and walk in formation, the arrows rotate the inventory ring. The chosen part is drawn lit (gold) on the leader's figure while its cursor mode is on.
- **The picture tells the member's state:** the figure; its face when it is out of the leader's sight; a hooded away emblem when it is on another level; a skull when dead.
- **Overlays:** the hand item's icon on the left hand, a flame while the member gives light, damage taken and dealt as numbers on badges, the HP bar.
- **Two layouts** (Esc): four panels along the bottom, or one in each corner.
- **Everything is drawn in the level's palette;** colour 15 of the art becomes the member's colour (11–14). The members' figures in the view get the same colours (objects.md, The party's sprite).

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
| 5 | 0, 36, 22, 24 | left leg | bit 5, `$25BC0` rows 26–51 | walk in formation (mode 9, then 4; formation-leader bit, so the others assemble around the leader at once: party.md, Formations) (`$A9B4`) |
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

## Messages (signs)
A sign's text comes up in a box in the middle of the screen, in the small font, in the level's palette. The same routine shows the game-over text.

**How a sign is read.** The examine cursor (mode `$A`) picks the sign (`pick_examine_target` `$B396`; the scan order decides between stacked signs: [interaction.md](interaction.md), Stacked signs) and queues command 7; the member walks to it and `party_examine_tick` (`$10850`) acts on the target ([interaction.md](interaction.md), From click to action):
- the target's module must have `+$25` bit 4 (signs and fountains); a fountain (type `$26`) is drunk at instead;
- ctrl `+$2A` bit 3 is flipped on every call, and only the call that clears it goes on, so the message comes up on the second call **[static]**;
- `msg_dark` (`$1C1E`) is set when the light bits (0–1) of the sign's map slot are 0: the record's slot pointer `+$16`, one slot lower (`−1`) when the record's y fraction `+$05` is non-zero (`$108BC`–`$108CE`) **[static]**;
- `show_message_id` (`$1C20`) with the record's id `+$26`: `text_find` (`$1E32`) looks the id up in the text buffer `$44020` (a word id, then the text, NUL-terminated, word-aligned; `text.dat`, [levels.md](levels.md)); no entry, no box.

The other writer of `msg_dark` is the game over (`$17E36`, cleared: the box is always readable), which shows `game_over_text` (`$17EAC`: three lines, "YOU HAVE FAILED IN YOUR QUEST", a lone space, "CLICK MOUSE BUTTON", each ended by byte 1) through `show_message_text` (`$1C9A`), the same layout ([combat.md](combat.md), Game over).

**The layout** (`message_box_draw` `$1CD0`). The text is lines ended by byte 1, then 0. Every other byte counts 6 pixels (the font's advance; the per-glyph advance bytes are all 0, which means 6), whatever its glyph.
- W = the widest line + 3, and the box's height parameter H = 6 · lines + 2.
- The box's top left is (160 − W/2, 100 − H/2) (arithmetic shifts): centred on the 320×200 screen.
- **Face** (`fill_rect` `$16A0`, solid fill, `$180E` cleared): W pixels wide, H + 1 rows, colour **10**.
- **Text** (`text_small` `$2520` with the centring flag `$251E` set): colour **7**, rows y + 2 + 6·k (6-row glyphs, so the lines touch, their last row blank). The first line starts at x + (W − its width) / 2. Each further line starts at x + 2 + max(0, (W − its width) / 2 − 1) (the newline code `$25CE` measures the next line and skips that many pixels), so a full-width line other than the first is one pixel right of where the first would be. The glyphs set their pixels to colour 7 and leave the rest (OR-style, `$2700`).
- **Frame** (`screen_line` `$1E5C`, one-pixel lines), drawn in this order: top, (x − 1, y − 1)–(x + W, y − 1), colour **6**; bottom, one row under the face (y + H + 1), colour **5**; left, x − 1 from y − 1 to y + H, colour **6**; right, x + W over the same rows, colour **4**. So the top-right corner is 4 and the bottom-left 5.
- The whole box is W + 2 by H + 3 pixels. Examples: "BEYOND THIS / POINT LIES / GREAT EVIL / TURN BACK" (10014): W 69, H 26, at (125, 87); "THE / SHADOWLANDS" (12068): W 69, H 14, at (125, 93) (confirmed: the game's own `$1E28`–`$1E2E`).
- **In a dark cell** (`msg_dark`): face, text and frame are all colour 7, a solid black box with nothing to read (confirmed in the emulator, P8: [party.md](party.md), Light).

**Colours** (the level's palette; level 1, palette 1, as RGB from the ST words): face 10 `$542` (182,145,72), text 7 `$000` black, top and left 6 `$653` (218,182,109), bottom 5 `$320` (109,72,0), right 4 `$431` (145,109,36). The bake writes all five, and the dark box's colour, per level palette into `ui/message.json` ([importer.md](importer.md)).

**Up and away.** After drawing, `$1C2C` makes the whole screen (0, 0, 320, 200) the dialog's one button and calls `modal_wait` (`$13360`): it sets cursor mode 8 (`ui_mode_modal` `$133F6`) with the sword pointer and waits in a loop, so **the game stands still** while the box is up. A left click anywhere, or Return (the box has a single button), ends the wait; then `$32FE0` = 1 has the view redrawn without the box. Confirmed in the emulator: Return closed the box (SIGN.py).

**Confirmed** (SIGN.py on retail level 1 by day; SIGN_compare.py): a box composed from the bake (`ui/message.json`, `ui/font_small.png`) by these rules matched the screen buffer **100 %** by palette index for 10014 (71×29 pixels) and 12068 (71×17), and so did our own render of them (`ll-editor --level 1 --read ID --shot`, 2X, compared by RGB).

## Inventory screen
A full 320×200 screen with no 3D view, opened by a right click on a living member's portrait (`portrait_inventory_open` `$A6CE`); the game keeps running under it (`inventory_screen` `$E5AA`, [party.md](party.md), Inventory). It is drawn in `PALETTES.DAT` entry 4, faded in by `$E7A4` ([objects.md](objects.md), Inventory icons). Confirmed: the copper palette with the screen open is entry 4 in every capture.

**How it is drawn.**
- **The background** is one packed picture inside the main program. On entry `$F1DC` clears `$4B020` (32000 bytes), unpacks into it with the object lists' decruncher (`objlist_decrunch` `$43DC`, ByteKiller, reading backwards from a0 = `$24A44`, so the stream ends there: unpacked length 32000, checksum 0; [compression.md](compression.md)), converts it from ST word-interleaved to the screen's four planes (`$DF78`) and keeps that copy in `$4B020`. It is the Amiga's counterpart of DOS `INVENT3.PAK` ([assets.md](assets.md)). It holds everything that never changes: the rope frames, the crest with its ribbons and the corner scrolls (top), the two formation grids' squares, and the portrait strip's four figures in the member colours.
- **Every redraw** (`inv_redraw` `$F362`, when `$33148` bit 7 is clear) copies `$4B020` back to the screen (`$18338`) and draws on it, in this order: the preset labels and stats text (`$F702`), the other members' zone status (`inv_member_zones` `$E4F2`), the portrait strip (`$E322`), the ring arrows (`$F2D2`), the FORCE button (`$F25A`), the eye, disk and mouth (`$F27E`), the total weight (`$E0FC`), the shown member's frame (`$1E64` ×4), the slot frames (`$F60E`), the item icons (`$F3F0`..`$F504`), the formation markers (`$F5E6`) and the shown member's name (`$F526`).
- **Piece formats.** The 16-wide pieces are drawn by `$6578` → `icon_blit16` `$65CC`: ST word-interleaved rows of 8 bytes, colour 0 transparent. The 32-wide FORCE button is drawn by `$6906`: per row the four planes one after the other, 4 bytes each.

**The pieces** (addresses of the image data; 16×16 unless said).

| Piece | Address | Drawn |
|---|---|---|
| slot frame (four corner brackets) | `$24A44` | every box at x < `$108`: the hand, the 15 pack slots, a container's six boxes (`$F60E`) |
| portrait slot frame | `$26792` | the hand and shield boxes beside the portraits (x ≥ `$108`) |
| formation marker n (a pawn in member n−1's colour) | `$24A44 + n·$80`, n 1–4 | in a formation grid cell holding n (`$F5E6`) |
| ring arrows, 16×6 | forward `$263B2`, back `$263EA`; lit `+$70` | beside each portrait of status ≥ 3 (`$F2D2`); lit after a click (`$E242` = zone + 1) until the pointer leaves the arrow or 30 passes of `$F1F8` have gone by |
| FORCE button (scales), 32×16 | `$26492 + $100·k` | k = `$E243`: 0 level, 1 while FORCE goes into the hand item (recharging), 2 while the item goes into FORCE (draining) (`$EBA6`) |
| eye (sleep) | `$26812`; closed `+$80` | closed while the shown member is asleep (object `+$07` bit 5) |
| disk (save/load) | `$26912` | always |
| mouth | `$26A12`; second frame `+$80` | `$E314` = 0 or `$80`; eating or drinking toggles it 5 times (`$E316` = 5, `$ED18`, `$E670`) |

Not baked: the portrait strip's own status images (skull `$2553C`, away emblem `$25D52`, the face from `$359B8`, a 16×9 piece `$26332`; below), the item icons (the modules', [objects.md](objects.md)), the small font (`$1F08`, baked with the panel).

**Layout** (screen pixels; boxes 16×16 at their top left; zones x, y, w, h).
- **The hand** (slot 0) at (140, 48); **the pack** (slots 1–15, `inv_slot_positions` `$12D38`): (59, 30) (40, 30) (21, 30); (21, 47) (40, 47) (59, 47) (78, 47); (78, 64) (59, 64) (40, 64) (21, 64); (21, 81) (40, 81) (59, 81) (78, 81). The rows snake: the ring runs right to left, left to right, and so on.
- **A container's boxes** (`inv_content_zones` `$12D98`): (168, 31) (187, 31) (206, 31) (168, 48) (187, 48) (206, 48), right of the hand. Drawn and live only with a chest or book in the hand: the redraw sets bit 7 of the first x (`$E752`), which ends both the frame list and the zone table there (interaction.md).
- **The portrait strip** (`$E322`), member k at y = 49k: a zone (265, 49k, 54, 47) (`inv_portrait_zones` `$12E4C`; a left click shows that member, `$EAAE`); its hand box at (264, 13 + 49k) and shield box at (293, 7 + 49k) (`$12D78`, `$12D88`); the ring arrows at (253, 12 + 49k) and (253, 23 + 49k), 8×8 zones (`inv_ring_zones` `$12E5E`; the upper one rotates forward, the lower back, `$EAF2`); the name (ctrl `+$7C`) at (266, 38 + 49k) in colour 11 + k on a black 49×6 bar at (265, 37 + 49k). The shown member's portrait is framed by four lines in its colour, (246, 49k) to (319, 49k + 46) (`$F384`, table `$F352`).
- **What a portrait shows depends on the member's status** (`inv_member_zone_status` `$E31E`, set by `$E4F2` for every member, the shown one included): **4** the shown member, or alive, on the same level, on a visible cell and within |dx| ≤ `$C0`, |dy| ≤ `$100`: the figure from the background, the ring arrows, both boxes with frames and icons. **3** the same but out of that range: the arrows and the icons, no frames and no zones (moved off-screen by `$140`). **2** not on a visible cell: its face over the figure; **1** on another level: the away emblem; **0** dead: the skull. For 0–2 nothing else is drawn (zones moved by `$280`). Confirmed (`others`: member 1 two cells east, status 3; member 2's cell off the leader's sight, status 2; member 3 on another level, status 1; `dead`: status 0).
- **The buttons** (`inv_buttons` `$12E80`, `inv_mouth_zone_pos` `$12E8E`): FORCE (the scales) (137, 31, 32, 16), above the hand; sleep (the eye) (125, 165, 16, 16); mouth (148, 165, 16, 16), where food or a flask on the cursor is consumed; disk (186, 165, 16, 16), the save/load menu, with "SAVE/ LOAD GAME" at (206, 165) in colour 14 (`$F54E`).
- **The formation editor** ([party.md](party.md), Formations): grid 1 cells at x 9, 20, 31, 42 and grid 2 at x 66, 77, 88, 99, rows y 131, 142, 153, 164, 11×11 each (`$12DB2`, `$12DF4`); preset buttons F1–F5 18×6 at (13, 123) (31, 123) (49, 123) (67, 123) (85, 123) (`$12E36`), labelled by the text at (17, 123) (`formation_preset_marks` `$3533A`); the shown member's name at (24, 182) in its colour.
- **Text** (`text_small` `$2520`: 6-row lines; control codes 1 newline, 2 c colour c, 3 n skip n pixels right, 4 n move n rows down):
  - the hand item's name at (123, 69) in colour 10, then at (123, 77) "WEIGHT: 000.00 KG." (colour 8, the figure 6) and, unless the item's module has `+$36` bit 0, "MAGIK FORCE:" with its charge and maximum (`$F770`–`$F84C`);
  - "TOTAL / WEIGHT:000.00 KG." at (14, 101): colour 14, or 11 when the member is overloaded (`+$07` bit 6), the figure 6 (`$E0FC`);
  - the stats at (123, 101), colour 8: COMBAT LVL, MAGIK LVL, STRENGTH, HEALTH, ARMOUR; their values from (189, 101) (`$F850`–`$F8CA`, strings `$E002`, `$F94C`). A current value is colour 14 when it equals its maximum, 6 below it, 11 above it (`$F642`); maxima are 14;
  - FOOD, WATER, FORCE at (129, 134) in colour 8, with their **bars** at x 160, 4 rows high, one pixel per point (0–70): food y 134 colour 12, water y 140 colour 13 (both 11 below 30), FORCE y 146 colour 10 (`$F8E6`, fills by `$169A`).
- **Palette entry 4** (ST words): 0 `$000`, 1 `$244`, 2 `$466`, 3 `$688`, 4 `$862`, 5 `$640`, 6 `$CA6`, 7 `$000`, 8 `$CEE`, 9 `$642`, 10 `$A84`, 11 `$A40`, 12 `$462`, 13 `$248`, 14 `$AA8`, 15 `$420`.
- **The background's frames** are made of one rope: a 2-wide vertical tile repeating every 6 rows (x 9–10, 117–118, 237–238) and a 2-high horizontal tile repeating every 6 pixels (y 93–94, 116–117, 159–160, 187–188). The panes: pack and total weight (9, 12)–(118, 117); hand and item line (117, 12)–(238, 94), under the crest (48, 4, 141, 53); stats and bars (117, 93)–(238, 160); buttons (117, 159)–(238, 188).

**Confirmed** (INVSCREEN.py on the lab level: member 0 with a chest, then a sword, then a recharging scroll in hand; the FORCE button held while draining and while recharging; the mouth's second frame poked; asleep; the other members' statuses 3, 2 and 1; member 1 shown; member 3 dead. INVSCREEN_compare.py): a screen composed from the bake alone (`ui/inventory/`, placed by these rules with the captured state) matched the screen buffer in RGB at **100 %** of the baked pieces' own pixels (11,235 in the nine captures) and **100 %** of the screen outside what the bake leaves to the client (item icons, text, bars, formation markers, the shown member's frame lines, the name bars, and portraits of status 0–2): 366,656 pixels. Static: the lit ring arrows (not captured).

## Item names
The inventory's item line names the hand item (`$F838`: `item_name` `$18D8`, drawn at (123, 69) in colour 10) **[static]**. The names are tables in the main program, the same in the DOS `MAIN.EXE`:
- **A scroll** (type 16; record `+$07` bit 4, `scroll_name_check` `$1932`): its spell's name from `item_name_spells` `$1B4E` (FIREBALL … UNDEAD), only when the shown member's magic level (ctrl `+$3B`) reaches the spell's minimum (`spell_min_level` `$13E2C`); else on to the next rule. **Bones** (type 12) are looked up the same way by their member (`$FE`, record `+$29`) in that table's tail: BONES for all four.
- **By frame** for types whose module has `+$27` bit 7 (`item_name_find_frame` `$1998` in `item_name_by_frame` `$1A4E`: blocks of word length, type, then frame/name pairs): coins GOLD / SILVER / COPPER COIN; flasks EMPTY FLASK, WATER FLASK, ENERGY POTION, STRENGTH POTION, ARMOUR POTION, HEALTH POTION; food BREAD, DRUMSTICK, MEAT, APPLE, CARROT; keys (frames 0–3) KEY; swords LONG SWORD, CUTLASS, BROAD SWORD, BASTARD SWORD.
- **By type** (`item_name_find_type` `$19C2` in `item_name_by_type` `$19E2`): TORCH, CHEST, KEY, BONES, SPELL BOOK, SCROLL, BOW, SHIELD, AXE, DOUBLE AXE, HAMMER, STICK, DAGGER, STAFF.
- **Else** UNKNOWN (`$19DA`).

Shadoworlds (DOS `SW.EXE`, file offset `$244FA`; the same layout) **[static]**: by type FLARE (torch), CRATE, KEY, DNA POD (bones), MEDI KIT (book), SCROLL, SHIELD, AXE, DOUBLE AXE, HAMMER, STICK, DAGGER, STAFF, BATTERY (81); by frame the pistol (29) COLT, BERETTA, TAZER; barrels (66) AUTO BARREL, SHOT BARREL, CANNON; gun bodies (65) FLAMER, RIFLE, LASER, ECM (the gun names padded with " :", as labels for a number); cards (22) PLATINUM CARD, GOLD CARD, GREEN CARD; vials (30) (EMPTY), NUTRIENT, HEALTH, STRENGTH, STRENGTH, NUTRIENT; food and keys as Shadowlands'; swords LIGHT SABRE, CUTLASS, BROAD SWORD, BASTARD SWORD; the spell table and DNA POD for the members' remains. Retail names no monsters in either game.

## Shadoworlds
Its panel is a figure too (head = examine `$A`, left arm = attack/use 6, right arm = walk 2, legs = mode 4; cursor modes `$C32E` in the Shadoworlds program, [shadoworlds-mechanics.md](shadoworlds-mechanics.md)), but its art, layout and draw code are not traced. The bake has no Shadoworlds panel. What it would need: the figure and lit images, the part masks and zones, the badge and number positions and the layouts from the Shadoworlds program, and its faces (`PFACES`, 48×54, [shadoworlds.md](shadoworlds.md)).

## Open
- The pointer hotspot (the sprite position code at `$DC0E`.. is not traced).
- Shadoworlds' panel (above).
- DOS keeps this art in `PORTS.DAT` (not traced; the bake takes it from the Amiga program only).
- The inventory screen of Shadoworlds (its program fades in palette entry 4 too, `$1056A`) and DOS `INVENT3.PAK` against the Amiga background (not compared).
