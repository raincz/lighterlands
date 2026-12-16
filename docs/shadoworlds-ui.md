# The main screen's party panels and the inventory screen (retail, Amiga Shadoworlds)

The sequel's party UI: the strip at the bottom of the main screen (four face panels and one shared body figure), its clicks, cursor modes, pointers, keys and requesters; then the inventory screen, which shows the whole party at once. The Shadowlands counterpart is [ui.md](ui.md); game logic is in [shadoworlds-mechanics.md](shadoworlds-mechanics.md), media and archives in [shadoworlds.md](shadoworlds.md). This page describes the original only.

Addresses are the Shadoworlds Amiga main program (`sw-amiga-prog-c560ce7c`, loaded at `$1000`) unless marked **SL** (the Shadowlands SKR program). Names come from [symbols/shadoworlds-amiga.sym](symbols/shadoworlds-amiga.sym). Coordinates are 320×200 screen pixels; a zone is (x, y, w, h).

**Confidence.** Statements without a tag were read from the code and checked by an independent reviewer. **[unreviewed]** marks details the reviewer didn't re-trace. **[inferred]** and **[needs-emulator]** as elsewhere. "Confirmed in the emulator (CASE)" names the case that showed it: UI1 and UI2 compared the panel strip (rows 146–199 of both draw buffers, by palette index) with a model composed from the program's art by the rules below: 100 % of rows 7–53 in all 16 UI1 states, and in UI2 98.6–100 %, the only differences being the item icons and the damage digits, which the model doesn't draw. INV1–INV3 drove the inventory screen; NUT1 tested flasks.

## Summary
- **One strip of five 64×54 slots at y 146:** faces of members 0–3 at x 0, 64, 192, 256, and **one shared body figure at x 128**, where Shadowlands' bottom-row layout has its gap. There is only one layout.
- **A face panel** holds the member's face under a space helmet, two **item boxes** (the hand, slot 0, and slot 1, the gun's barrel slot), two ring arrows and a short HP bar. The member's colour shows in the name, the box frames, a shoulder piece and the HP bar.
- **The shared figure is the control panel** and always acts for the leader: head = examine (held: head lamp), screen-left arm = attack/use (held: torch), screen-right arm = take/operate, screen-right leg = walk, screen-left leg = walk in formation. The chosen part is drawn as a flat white silhouette. Confirmed in the emulator (UI1).
- **The leader** is shown twice: the figure takes the leader's colour, and the leader's helmet microphone swings down to the mouth. Clicking a face only makes that member the leader; the cursor mode carries over.
- **Boxes replace Shadowlands' put/throw button:** click a box to pick its item (then click the map to put or throw it), another box of the same member to swap the two, or a box of another member in range to pass the item over. Confirmed in the emulator (UI2).
- **States:** dead = a skull and nothing below; away = a closed-visor helmet and no boxes; out of the leader's sight = the face stays, the box frames go; head lamp on = a brighter face and a lens on the helmet. Sleep isn't shown.
- **The strip has its own palette** (`$E1B8`), switched in by the copper, not the level's.
- **The inventory screen shows all four members**, each with face, four stat bars, levels, weight and all 16 slots, plus the two formation grids (drawn as diamonds, B1 and B2), the presets F1–F5 and a save/load disk. Items move between any slots of members in range. There is no FORCE button, no shield box and no per-item weight.
- **A retail bug** lets a flask or food dropped over a member's face, while that member holds a non-container, corrupt the hand item and lift a party member's record onto the cursor (Containers and the content-box bug).

## The strip and its palette
- **Panel origins** (`party_portrait_layout` `$13C66`, table `$13CB4`): (0, 146), (64, 146), (192, 146), (256, 146). They go to ctrl `+$56`/`+$58`, the byte offset `+$54` = row·40 + x/8 (5840, 5848, 5864, 5872), and the zone table `panel_zone_table` `$15022`: four 64×54 zones, then the figure (128, 146, 64, 54). Confirmed in the emulator (UI1).
- **Esc** (`portrait_layout_toggle` `$13C50`, from the key test at `$1AC90`) adds 1 to `$13CC4` and wraps it at 1, so it stays 0; it re-applies the one table and sets `$3C8E4` = 1 (a screen refresh). SL switches between the bottom row and the corners ([ui.md](ui.md), Layouts). Confirmed in the emulator (UI1): the zone table and the strip were unchanged by Esc.
- **Copper split:** the copper list (`$1A4F0`–`$1A688`) waits for line `$D0` (`copper_panel_split` `$1A608`), reloads the bitplane pointers (static values `$71C80`.., 144 rows into the `$70600` buffer; rewritten at runtime for double buffering **[inferred]**) and loads COLOR00–15 from `copper_panel_colours` `$1A644`. Which screen row the split lands on against the panel origin y 146 isn't settled (DIWSTRT is `$4581`) **[needs-emulator]**: look for a band of wrong colours just above the faces.
- **Panel palette** `panel_palette` `$E1B8` (ST words): `000 234 231 345 542 421 764 000 777 564 653 511 342 123 556 321`. `palette_set_panel` (`$17542`) scales each component by the fade level `$175D4` (`mulu`, +8, `lsr` 4) and then doubles it into the Amiga's 4 bits, so the strip fades with the screen, and on screen ST `$234` shows as `$468`. Only while `$FD59` is set does `$17542` load the level palette (`$175D0`) instead. Confirmed in the emulator (the R2 mechanics capture `c7`): index 8 `$EEE`, 11 `$A22`, 4 `$A84`, 13 `$246`, 3 `$68A`. An unreferenced copier at `$E1D8` does the plain doubling.
  - It is `palettes.dat` entry 4 (the inventory palette) except colours 4, 5, 10, 14 and 15.
  - **Member colours** 11–14: `$511` red, `$342` green, `$123` blue, `$556` pale violet-grey.
  - DOS `SW.EXE` holds the same 16 words little-endian at file offset `0x192D7`.

## The art
All pieces are in the main program. Formats:
- **ST:** word-interleaved, 4 plane words per 16 pixels, drawn with colour 0 transparent (`blit16_xy` `$720C` → `icon_blit16` `$7260`, mask = OR of the planes), unless "opaque";
- **32p:** 32-pixel rows of 4 planes × 4 bytes each (`blit32_xy` `$75B2`);
- **mask:** 1 bit per pixel, written in one colour: `blit_mask48_c11` `$14866` sets planes 0, 1, 3 and clears 2 (colour 11); `blit_mask32_c12` `$148D8` sets 2, 3 and clears 0, 1 (colour 12).

| Piece | Amiga | Size, format | Drawn at (panel-relative unless said) | DOS `G.BLK` 5 |
|---|---|---|---|---|
| face, normal | `faces.dat` remapped through `$143D2` into `$50970` + `$510`·m | 48×54 ST, opaque | (16, 0) | (`G.BLK` 4) |
| face, head lamp on | `faces.dat` copy `$3EDB0` + `$510`·m, remapped through `$143C2` at draw time | 48×54 ST, opaque | (16, 0) | — |
| dead face (skull) | `$285F4` | 48×54 ST, opaque | (16, 0) | `0x0000` |
| helmet | `$29728` | 64×54 ST | (0, 0) | `0x0ED6` |
| helmet, away | `$29068` | 64×54 ST | (0, 0) | `0x0816` |
| shoulder, members 1–3 | `$29DE8` + `$90`·(m−1) | 32×9 32p | (21, 45) | `0x1596` |
| microphone boom, frames 0–2 | `$2B590` + 0 / `$98` / `$130` | 16×19 ST | (32 + dx, 15), dx 6/2/3/2 by swing step 0–3 | `0x33AE` |
| head-lamp lens | `$2B510` | 16×16 ST | (46, 17) | `0x332E` |
| box frames of member m (hand, slot 1) | `$2B110` + `$100`·m, + `$80` | 2 × 16×16 ST | (0, 38), (16, 38) | `0x2F2E` |
| ring arrow back / forward | `$28B88` / `$28BC0`; lit + `$70` | 16×7 ST | (0, 31) / (8, 31) | `0x2096` |
| damage-taken reticle | `$28544` | 48×15 mask, 4 words a row (3 used) | (0, 6), colour 11 | not found |
| damage-dealt block | `$285BC` | 32×14 mask, 2 words a row | (0, 39), colour 12 | not found |
| shared figure | `$29F98` | 64×54 ST, opaque | screen (128, 146) | `0x1746` |
| figure lit parts | head `$2A658` (16 rows), screen-right arm `$2A6D8` (30), screen-left arm `$2A7C8` (30), screen-right leg `$2A8B8` (28), screen-left leg `$2A998` (28) | 16 wide ST | screen (157, 146), (172, 152), (145, 152), (166, 172), (151, 172) | `0x2476`.. |
| figure leader patches | `$2AA78` + `$148`·(leader − 1) | six 16-wide ST pieces of 3, 5, 5, 8, 10, 10 rows | screen (162, 157), (151, 163), (174, 163), (162, 171), (154, 187), (173, 187) (table `$140F6`) | `0x2896` |
| figure, leader dead | `$2B958` | 16×16 ST (a skull in the helmet) | screen (158, 146) | `0x3576` |
| pointers | arrow `$27A88`, reticle closed `$27A08`, open `$27B08`, pressed `$27B88` | 16 rows × 8 bytes, as SL's | sprite | `SW.EXE` `0x24F64` |

**What they look like.** The helmet is a white space helmet seen from the side: a visor rim across the face, an orange ear disc at about (46..58, 15..32), the HP bar's frame at (38..63, 48..51) and a shoulder in member 0's red (colour 11) at the bottom left; the shoulder pieces repaint it for members 1–3. The away helmet is turned, its visor shut, with a grey ear piece. The boom is short and up at the ear in frame 0, half down in frame 1 and at the mouth in frame 2. The lens is a pale oval over the ear disc. The lit parts are flat pale silhouettes (colour 8 with a 3/14 outline) that hide the part's detail. The base figure carries member 0's red on chest, shoulder pads, belt, knees and boots; the patches repaint those green, blue or pale.

**Faces.** `faces.dat` (4 × `$510`, 48×54 ST; byte-identical to DOS `G.BLK` 4) is loaded into `party_faces` `$3EDB0` by a new game (`$412C`–`$4138`, only when `$1012` < 0). That buffer is inside the saved-state block, so saves carry the faces. At every game start `faces_build_normal` (`$14A40`, from `$1A968`) builds the displayed faces in `$50970` by remapping each pixel through `face_remap_normal` `$143D2` = `00 07 07 0D 0F 07 04 07 03 02 05 0F 07 07 01 07`. The lamp face is remapped at draw time (`panel_face_lamp` `$14310`) through `face_remap_lamp` `$143C2` = `00 0D 07 01 05 0F 0A 07 0E 0C 04 05 02 07 03 07`. A face pixel p therefore shows as panel-palette colour remap[p]; the raw `faces.dat` colours are never shown on the main screen **[inferred]**. DOS `SW.EXE` holds the two remap tables at `0xB061`/`0xB071`.

**DOS `G.BLK` 5** (13,942 bytes) holds the same art, in runs byte-identical to the Amiga program:

| `G.BLK` 5 | Amiga |
|---|---|
| `0x0000`–`0x0510` | `$285F4`–`$28B04` (dead face) |
| `0x0510`–`0x0790` | not in the Amiga program (640 bytes) |
| `0x0790`–`0x0826` | `$28B02`–`$28B98` |
| `0x0826`–`0x1E06` | `$29078`–`$2A658` (helmets, shoulders, figure; the away helmet's `0x0816` also matches) |
| `0x1E06`–`0x1E96` | not in the Amiga program (144 bytes) |
| `0x1E96`–`0x2099` | `$28344`–`$28547` |
| `0x2099`–`0x2476` | `$28B8B`–`$28F68` (ring arrows and others) |
| `0x2476`–`0x3576` | `$2A658`–`$2B758` (lit parts, patches, bars, box frames, lens, boom) |
| `0x3576`–`0x35F6` | `$2B958`–`$2B9D8` |
| `0x35F6`–`0x3676` | `$282C4`–`$28344` |

Neither damage mask is in `G.BLK` 0, `G.BLK` 5 or `SW.EXE`, and the panel palette isn't in `G.BLK` 5. `G.BLK` 0 holds no panel piece. `G.BLK` 5 is stored Pack-Ice packed. Every piece the bake takes from it (all but the damage masks and the pointers) is byte-identical to the Amiga program's; the pointers in `SW.EXE` (`0x24F64`) are in another format, not decoded.

**Checked against the emulator:** a strip composed only from the baked pieces by the rules on this page matched the UI1 dumps (rows 7–53, the buffer drawn last) at 100 % in the start, leader-change, head-lamp, dead-member and every figure-part and ring-arrow state, and UI2's away state but for the item icons; the damage masks sit where UI2 showed them.

**The UI font** (`text_box_print` `$2B72`, its glyphs drawn by `$2D0E`) writes every text of the strip and the inventory screen: names, damage numbers, labels, levels, weights, item names. It isn't the 8×8 font of the menus and requesters ([shadoworlds.md](shadoworlds.md), Media) but a narrow one: glyph c at `$23A8` + 16·c (codes ' '..'z', 91 glyphs from `$25A8`), 7 rows of one word each, the glyph left-aligned in the word and never wider than 3 pixels; byte 14 is the advance, 0 meaning 4 (only the full stop's is set, 2). The text is written in one colour into all four planes (a routine per colour, `$2D20`). DOS `SW.EXE` holds the same 1,456 bytes at 0x112DE. Confirmed against the emulator: INV2's "COMBAT LVL:" and "TOTAL WEIGHT:007.50 KG." are these glyphs at advance 4.

## What a face panel shows
**When.** `panel_redraw` (`$13EEE`) runs on every main-loop pass (from `$1AA76`), but not during a view scroll (`view_scroll_check` `$14B78` returns 0 there, and `panel_redraw_enable` `$3EDAE` is cleared and set around the scroll at `$14CC0`/`$14D4A`). In order:
1. `$13496` applies each member's pending damage (`party_apply_damage` `$134AA`, ctrl `+$44`).
2. The **unavailable mask** `party_unavailable_mask` `$3ED34`: a member's bit is set when its cell (ctrl `+$32` + `$3E438`) lacks `map_slots` bit 7; the leader's own bit is cleared and the away mask `$3E984` ORed in (`$13EFC`–`$13FA2`, = SL `$11FF6`). Members whose bit changed get ctrl `+$2B` bit 1 (dirty).
3. `$13FA6` arms the figure's redraw count (below).
4. `panel_member_draw` (`$1411C`) for each member: **a panel is redrawn only when dirty**, i.e. ctrl `+$2B` bit 1 (which then becomes bit 2, so the panel is drawn on two passes, once per buffer) or a non-zero `+$46`/`+$4A`. SL redraws every panel every pass.
5. HP bars (`party_hp_bars` `$139F2`) for all members.
6. The shared figure, last (`$13FC4`–`$13FCC`).

**One panel** (`$1411C`, then `panel_member_overlay` `$14536`):
1. Clear the 64×54 slot to colour 0.
2. Unless away (record `+$1B` ≠ 0), the face (`panel_face_draw` `$143E2`): the skull `$285F4` for a dead member (`dead_mask` `$3ED35`); the lamp face while ctrl `+$2A` bit 7 (head lamp) is set, or once more after it went off (`+$2B` bit 3, cleared here; the panel is drawn once more remapped, then normal); else the normal face from `$50970`.
3. The microphone boom (`panel_mic_swing` `$14AEE`; not when away), frame by ctrl `+$AB`.
4. The helmet `$29728`, or `$29068` when away.
5. Unless away: the shoulder piece (members 1–3), and the lens while ctrl `+$2A` bit 7 is set.
6. **Name:** ctrl `+$7C` in the UI font (below, The UI font) at (6, 0), colour 11 + m (`text_box_print` `$2B72`), always.
7. **Dead:** nothing more: no boxes, arrows, damage or HP bar (`$145AC` → `$1470C`). Confirmed in the emulator (UI1).
8. **Away:** only the damage-taken display (`$14718` → `$147B2`). Confirmed in the emulator (UI2, away state poked): no face, the away helmet, no boxes, HP bar kept.
9. Otherwise:
   - ctrl `+$2A` bit 0 is tested and the branch does nothing (`$145BA`–`$145C6`, an empty `movem` push and pop): the remains of SL's light flame;
   - **box frames** only for the leader or a member whose cell is in the leader's sight. Confirmed in the emulator (UI2): member 3, walked 7.5 cells off, lost its frames but kept its item icons;
   - **items:** slot 0 (ctrl `+$08`) at (0, 38) and slot 1 (`+$0A`) at (16, 38), each the module's inventory icon (`object_icon` `$13CC6`, = SL `$11C18`). The picked box, while the cursor is in mode 5 (or mode 9 with saved mode 5) for this leader, is drawn instead by `icon_blit16_silhouette` `$9C60` as a flat white silhouette (`panel_picked_slot` `$14728` = ctrl `+$AE`). Confirmed in the emulator (UI2);
   - **ring arrows** at (0, 31) and (8, 31); lit (+ `$70`) only on the leader's panel, the back arrow while highlight bit 2 is set, the forward one while bit 1 is set;
   - damage taken, then damage dealt.

**Damage numbers** are capped at 999, three digits from the pair table `$11502` into `panel_number_buf` `$1472A`, in the UI font. Each leading zero is dropped and moves the text **2** pixels right (SL 3). Each value stays for two redraws, as in SL ([ui.md](ui.md), What the panel shows).
- **Taken** (`portrait_dmg_display` `$147B2`, SL `$12274`): ctrl `+$44` if non-zero, else `+$48`; then `+$48` = `+$44`, `+$44` = 0, and the panel is re-marked dirty. The reticle mask at (0, 6) in colour 11 (a hollow ring at about x 18–38, y 6–20), the number at (23, 10), also colour 11, inside the ring. In the inventory loop (`$3ED30` set) the number goes to ctrl `+$78`/`+$7A` instead and `+$48` is cleared at once. Confirmed in the emulator (UI2): "123" in the reticle over the helmet.
- **Dealt** (`panel_dmg_dealt` `$1472E`, SL `$121D8`): ctrl `+$46` if non-zero, else `+$4A`; then `+$4A` = `+$46`, `+$46` = 0. The block at (0, 39) in colour 12, the number at (10, 42) in colour 8 (white). Confirmed in the emulator (UI2): "45" in white on green over the boxes. **Only melee writes `+$46`** (`$13882`/`$1391C` in `party_to_hit` `$137B4`, whose only caller is the melee tick at `$121F8`), so gun hits show no number.

**HP bar** (`party_hp_bars` `$139F2`, SL `$11994`): on every pass, for each member that isn't dead and has HP > 0, L = `max(1, 22·min(HP, max)/max)` (record `+$20`, ctrl `+$50`); two rows, y 49–50, x 40 to 39 + L, in colour 11 + m (`$13A78`: planes 0, 1, 3 / 2, 3 / 0, 2, 3 / 1, 2, 3); the rest of the 22 pixels is cleared. The frame is part of the helmet. SL: one row, 32 pixels from x 14. Confirmed in the emulator (UI1, UI2).

**The microphone swing marks the leader** (`$14AEE`):
- While ctrl `+$2B` bit 6 is set, each panel redraw advances `+$AB` (mod 4) and re-marks the panel dirty; when `+$AB` becomes even, bit 6 is cleared. Steps 0–3 show frames 0, 1, 2, 1 (`mic_frame_offsets` `$14B4A`) at x 32 + 6, 2, 3, 2 (`mic_frame_x` `$14B52`).
- A new leader gets `+$AB` = 0 and bit 6 (face click `$BB72`–`$BB7C`; the leader leaving the level, `$13E98`; `leader_swing_start` `$4E14` at every game start and level entry, and after every inventory close, `$1AACA`). So the boom swings 0 → 1 → 2 and stays at the mouth.
- The old leader (`leader_swing_back` `$CEC2`, called when its `+$AB` ≠ 0) swings 2 → 3 → 0, back up.
- Confirmed in the emulator (UI1, UI2): on the next sample the new leader's `+$AB` was 2 and the old one's 0. The middle frame lasts one redraw and wasn't caught **[needs-emulator]**: right after a face click, the new leader's boom should be seen swinging down and the old one's up.

**Nothing shows sleep** on the main screen: the panel code reads no record `+$07` bit 5 (as SL).

## The shared figure
`panel_figure_draw` (`$13FD2`) draws while `figure_redraw_count` `$1411A` > 0 (decremented per draw):
1. the base figure `$29F98`, opaque, at (128, 146), in member 0's red;
2. if the leader is dead, the skull head `$2B958` at (158, 146);
3. if the leader ≠ 0, the six leader-colour patches from `$2AA78` + `$148`·(leader − 1);
4. for each set bit of `panel_highlight` `$3ED3C`, its lit part (`figure_lit_parts` `$140BA`: bit, x, y, rows, image): bit 0 head, 3 screen-left arm, 4 screen-right arm, 5 screen-left leg, 6 screen-right leg, at the positions in the art table.

Confirmed in the emulator (UI1): blue patches for leader 2, each lit part, the skull head for a dead leader.

`figure_redraw_check` (`$13ED6`) sets the count to 2 whenever `$3ED3C` ≠ `panel_highlight_shown` `$3ED3D`. `$3ED3D` is set to `$FF` at level entry (`$1ACD8`) and never written again, so the figure is redrawn on every pass (SL keeps a "shown" copy, SL `$358E5`). Confirmed in the emulator (UI1, UI2): `$3ED3D` read `$FF` in every sample. The figure shows nothing of away, unavailable or asleep members.

## Clicks
The frame-interrupt handler `ui_mouse_handler` (`$C278`, SL `$AAEE`) ignores clicks during the leader scripts in the mask at `$10828` (3, 5, `$B`, `$10`; as SL) and while the recentre flag `$3C908` is set. On the main screen (`main_screen_ui` `$3ED31` set), in cursor modes other than 7, 9, `$B` and `$C`, it runs the panel click (`portrait_click` `$BA18`) first; if that hit nothing and the pointer isn't over a panel (`ui_over_panel` `$C276`), it runs the cursor mode's handler (`cursor_mode_table` `$C32E`). In the inventory (`$3ED30`) it runs `inv_input` `$107A0`.

**Hit test** (`portrait_hit_test` `$C1E2`; `ui_hit_rect` `$14FCA` returns the first (x, y, w, h) zone holding the point, −1 ends the list): the panel zones `$15022` give panel p (0–3 a face, 4 the figure), kept in `panel_hit_panel` `$BA08`.

**The figure** (p = 4) has no zones while the leader's HP is 0 (`$C21E`). Otherwise `figure_button_zones` `$1504C`, relative to (128, 146), first match wins:

| Button | Zone (x, y, w, h) | Part | Handler | Highlight | Cursor mode |
|---|---|---|---|---|---|
| 0 | (400, 11, 7, 9) | off the strip, never hit (SL's upper ring arrow) | `$BE98` | | |
| 1 | (400, 39, 7, 9) | off the strip, never hit (SL's lower arrow) | `$BED8` | | |
| 2 | (38, 21, 18, 27) | screen-right leg | `panel_btn_walk` `$BF18` | `$40` | 9 → 2 |
| 3 | (17, 6, 16, 29) | screen-left arm | `panel_btn_attack` `$BF34` | `$08` | 6 |
| 4 | (44, 6, 16, 29) | screen-right arm | `panel_btn_take` `$C00C` | `$10` | 3 |
| 5 | (18, 21, 18, 27) | screen-left leg | `panel_btn_formation` `$C05E` | `$20` | 9 → 4 |
| 6 | (30, 0, 16, 14) | head | `panel_btn_head` `$C084` → `$C0CC` | `$01` | `$A` |

Zone 2 is tested before zone 4, so where they overlap (x 44–55, y 21–34) the leg wins. Confirmed in the emulator (UI1): each part set the mode and highlight in the table.

**A face panel** (p = 0–3): sub-zones `panel_box_zones` `$152BE`, relative to the panel; the button is the index + 7:

| Button | Zone | What | Handler |
|---|---|---|---|
| 7 | (0, 40, 16, 16) | hand box | `panel_box_hand` `$BD60` |
| 8 | (16, 40, 16, 16) | slot-1 box | `panel_box_slot1` `$BD66` |
| 9 | (0, 31, 8, 8) | back ring arrow | `$BED8` (= button 1) |
| 10 | (8, 31, 8, 8) | forward ring arrow | `$BE98` (= button 0) |

On a non-leader's panel, buttons 9 and 10 are a plain face click (`$C260`), as is a click anywhere else on a face (button = the member number). The handlers are in `panel_button_jt` `$BD34`.

**A left press** (`$BA18`):
1. **Repeat guard** (`$BA7C`–`$BAC2`): if the button was already down on the last frame and the mode is 2, 4 or 6, nothing happens; in mode 6 the guard is skipped when the hand holds a torch (type 1), so the torch hold can count (an empty hand is guarded). SL guards modes 2 and 4 only.
2. **Mode leave:** `api_52` (`$C174`, from `$BAF0`) runs the old mode's leave routine (`ui_mode_leave_jt` `$C182`: modes 3, 6, `$A` clear the marked object `$CA16`; mode 5 re-marks the old leader's panel dirty), on every panel click, the figure's included.
3. **Leader change**, when p ≠ 4 and p isn't the leader (`$BAE6`–`$BB7C`): the old leader's formation bit (`+$14` bit 5) is cleared and its microphone swings back; **mode 4 becomes mode 2 with highlight `$40`** (formation walk becomes plain walk) and mode 5 becomes 0; `$3C908` is set, then `party_leader_num` `$3ED36` and `leader_ptr`; unless in mode 6 the new leader's action is cancelled (`leader_cancel_action` `$C13C`, SL `$AA28`); the new leader is marked dirty and swings. The test at `$BB64` that would set the new leader's formation bit in mode 4 can't be true, since mode 4 was already turned into 2.
4. If the (new) leader is asleep (`+$07` bit 5) or at HP 0, the mode is left: mode 0, highlight 0 (`$BB82`–`$BBAA`). **A dead member can be made leader by clicking its face;** the figure then shows the skull head and has no zones. Confirmed in the emulator (UI1): leader 3 dead, mode 0.
5. Buttons ≥ 7 and figure buttons go to `panel_button_dispatch` (`$BD0E`, SL `$A7DA`): wake the leader if asleep (`leader_wake` `$100DC`: toggles sleep, sets a wake script), then run the handler. A plain face click saves the mode in `ui_saved_mode` `$C520`, sets mode 9 (restored on release, `$C522`) and clears highlight bits 1 and 2, **so the cursor mode and its lit part survive a face click.** Confirmed in the emulator (UI1): walk mode 2 with highlight `$40` kept across a click on member 1's face.

**The buttons:**
- **Walk** (`$BF18`): cancel the action, highlight `$40`, mode 9 → 2.
- **Attack/use** (`$BF34`): cancel the action, highlight 8, mode 6, mark `$CA16`. Held more than 30 calls with a torch (type 1, not frame 1) in hand, it lights or puts out the torch (`$BF5E`–`$BFFA`, SL's code; [party.md](party.md), Torches).
- **Take/operate** (`$C00C`): cancel the action, highlight `$10`, mode 3. SL's branch to put/throw (mode 6 with a hand item) survives at `$C012` behind a `bra` at `$C010`: dead code.
- **Formation walk** (`$C05E`): highlight `$20`, mode 9 → 4, the leader's formation bit, then `$12A7C` (SL `formation_single_leader` **[inferred]**).
- **Head** (`$C084`): SL's eat-now path survives at `$C09A` behind a `bra` at `$C098`. It always goes to `sw_lamp_hold_button` (`$C0CC`): mode `$A` (examine), highlight 1; held more than 30 calls (`$BA16`), it toggles the head lamp, only with a charged battery (`battery_find_charged` `$16594`; [shadoworlds-mechanics.md](shadoworlds-mechanics.md), head lamp).
- **Ring arrows** (`panel_btn_rotate_fwd` `$BE98`, `panel_btn_rotate_back` `$BED8`): unless already in mode `$C`, the leader is marked dirty, `ring_repeat_count` `$BE96` = 30, the action cancelled, highlight 2 (forward) or 4 (back), mode `$C`; then forward (`inv_rotate_fwd` `$16424`: slot 1 → hand, slot k+1 → k, hand → slot 15) or back (`inv_rotate_back` `$16412`: slot 15 → hand, the others up one). All 16 slots rotate, slot 1 included. Mode `$C` (`ui_mode_rotate_repeat` `$C4CA`): released, mode 0 and highlight bits 1 and 2 cleared; held, the count runs down and at 0 the mode drops to 0, so the rotation repeats every 30 frames (as SL). Under warp one host click rotated two steps, a hold longer than 30 emulated frames **[inferred]**; one short click should rotate exactly one step **[needs-emulator]**.

**The boxes** (`$BD60` hand, `$BD66` slot 1; after the leader change, so for the leader's ctrl):

| Situation | Effect |
|---|---|
| in mode 5 with this member | swap the picked box (ctrl `+$AE` + 8) with the clicked one, if the picked one isn't empty; clicking the same box just cancels. Mode 0 (via 9) |
| the mode before the click (`ui_prev_mode` `$BA06`) was 5 on another member (`ui_prev_leader` `$BA02`) whose picked box isn't empty | **pass**: if both are on the same level (`+$1B`), both have HP > 0, the clicked member's cell is visible and \|dx\|, \|dy\| ≤ `$C0`, the two boxes' contents swap; mode 0. If the giver is on another level or at HP 0 the click is a new pick; if the receiver fails a test the click just cancels |
| clicked box empty | nothing (beyond the leader change) |
| otherwise | **pick**: highlight 0, saved mode 5, mode 9 → 5, ctrl `+$AE` = 0 (hand) or 2 (slot 1), panel dirty, action cancelled |

Confirmed in the emulator (UI2): a pick (mode 5, `+$AE` 0), a swap within member 1, and a pass of member 1's battery into member 2's empty hand. A dead member's boxes can still be picked and swapped, since the HP test is only on the pass path. Confirmed in the emulator (UI1). Mode 5 then puts or throws the picked item on a map click (`$CCF2`, reading the item at ctrl `+$AE` + 8), by distance as SL `ui_mode_put_throw` **[inferred]**; **[needs-emulator]**: pick a box item and click a near floor point (put) and a far one (throw).

**A right press** (`$BC20`–`$BCA8`) on a face (not the figure) of a member with HP > 0, not dead and not away, opens the inventory without a leader change: leave the mode, clear the leader's formation bit (as SL `$A71C`), reset all swings (`mic_swing_reset` `$14B5A`), mode `$B`, highlight 0, the arrow pointer with hotspot 0 and `$FD58`, the shown member `$101AE` = p, `inventory_open` `$3ED30` set and `$3ED31` cleared. Confirmed in the emulator (UI1, INV1).

## Cursor modes and the pointer
**`cursor_mode_table` `$C32E`** (the mode is `cursor_mode` `$FA3C`):

| Mode | Handler | Meaning |
|---|---|---|
| 0 | `$C532` | nothing (`rts`) |
| 1 | `$C854` | nothing |
| 2, 4 | `$C856` | walk (**[unreviewed]**: decoded as data in the listing) |
| 3 | `$C8FA` | take/operate (**[unreviewed]**, as mode 2) |
| 5 | `$CCF2` | put/throw the picked box's item |
| 6 | `cursor_attack_use` `$C534` | attack/use, with head-lamp aim |
| 7 | `ui_mode_7` `$C510` | a left press → mode 0; nothing sets mode 7 |
| 8 | `ui_mode_modal` `$1594A` | modal requester |
| 9 | `ui_mode_wait_release` `$C522` | wait for the release, then the saved mode `$C520` |
| `$A` | `cursor_examine` `$C3A8` | examine, with head-lamp aim |
| `$B` | `$C368` | inventory |
| `$C` | `$C4CA` | ring repeat |
| `$D` | `squad_click` `$528BE` | the squad-selection screen ([shadoworlds-mechanics.md](shadoworlds-mechanics.md)); set at runtime `$520E4` |

**The pointer** (`ui_block` `$F92A` + `$10E` image, + `$114` hotspot): the **arrow** `$27A88`, hotspot (0, 0), by default. In the examine and attack/use modes: the **closed reticle** `$27A08` off the map or over a cell out of sight, the **open reticle** `$27B08` over a visible cell, the **pressed reticle** `$27B88` while the left button is down there, all three with hotspot (8, 8) (`$114` = `$00080008`; `$C3AC`–`$C412`, `$C542`–`$C62E`) **[unreviewed]** (the addresses were checked, the hotspot code wasn't). SL has a sword and a gauntlet. The walk and take cursors' pointers aren't traced.

**The pointer's colours** are the sprite colours 16–31. The fade step `$174A8` writes each colour of the screen's palette (`$175D0`: the level's, or entry 4 on the inventory screen) into the copper list twice, as COLOR00–15 (`$1A54C`) and COLOR16–31 (`$1A58C`), as SL `$18498` does; the panel split (`$17542` → `$1A644`) reloads only COLOR00–15. So the pointer keeps the level's colours over the strip too.

## Keys
Main loop `main_loop_top` `$1AC32`; key table `$552E` + raw code (`$FF` while down).

| Raw | Key | Effect |
|---|---|---|
| `$23` | F | toggles `footsteps_flag` `$1AC31` (default `$FF`, on). `$11A68` reads it: when set, on the leader's step event (`$3D620` bit 3) it requests sfx `$11` slot 6, the footstep. On the Amiga `$11` is masked, so nothing is heard ([sound.md](sound.md), Shadoworlds Amiga effects in play). Confirmed in the emulator (UI1): `$FF` → 0 |
| `$25` | H | pause (`$1AC5C`): the "PAUSED" requester without waiting (`requester_show` `$1592C`), then a busy loop until H again, with no game tick and no mouse; afterwards `$3C8E4` = 2 (refresh). Confirmed in the emulator (UI1): no tick in 2 s; "PAUSED" in red in a grey pipe frame over the view |
| `$45` | Esc | the one layout and a refresh (above). Confirmed in the emulator (UI1) |
| `$50`–`$54` | F1–F5 | formation preset (`formation_keys` `$FDEC`, = SL `$E048`), ignored in mode 2 |
| `$44` | Return | closes a requester with fewer than 2 buttons (`$15952`–`$1596C`) |
| `$5F` | Help | read at `$18C72` (the load wait, as SL) |

## Requesters and game over
- **Requesters** (`requester` `$1578E`): a text with `\r` line breaks and `[Button]` labels; sets mode 8 and waits. `requester_show` (`$1592C`) shows one without waiting. A click on button k's zone (`requester_zones` `$159B4`, hit by `$1594A`) toggles bit 1 of `requester_buttons` `$159AE` + k; the requester closes when that byte's bit 0 is set (`$3E42A`). The SL SKR program has the same kind ([party.md](party.md), Inventory: the disk menu). Main-loop texts: "Ready To Play / [OK]" (`str_ready_to_play` `$1ADEC`, after a load or the default squad), "Please Wait....." (`$1AE00`, level change), "PAUSED" (`$1ACA8`).
- **The message box** (`message_box_modal` `$1F86`) draws the box (`$1FC8`), makes the whole screen (0, 0, 320, 200) one closing button and waits through `modal_wait` (`$158AA`, mode 8; the main-screen and inventory flags are saved and restored), then sets `$3C8E4` = 1. It works as SL `$1C2C`/`modal_wait` ([ui.md](ui.md), Messages); its look is in [shadoworlds.md](shadoworlds.md) (Message box).
- **Game over** (`game_over_check`, main loop `$1AB10`):
  1. When the dead mask is `$0F`, `game_over_countdown` `$1ABA2` = 40 runs down once per pass.
  2. `$1EFE` is cleared and the box shows "YOU HAVE FAILED IN YOUR QUEST." / " " / "CLICK MOUSE BUTTON" (`game_over_text` `$1ABD2`); a click closes it.
  3. `reboot_or_load_dialog` (`$1AB54`): "Do You Wish To : / [Reboot][Load Saved Game]" (`$1AC06`). **Reboot** asks "Are You Sure You Wish To Reboot ? / [Yes][No]" (`$1ABA6`); Yes → `move.w #$2700,sr`, `jmp $FC0000` (a Kickstart reset); No → back to the first requester. **Load Saved Game** → `$1012` = 0, `jmp $1A864` (the load path **[inferred]**).

  SL SKR goes from the click straight to loading; the later SL revision (VF) has the same Reboot/Load menu ([sources.md](sources.md)). **[needs-emulator]**: with all four dead, click, and check the two requesters and that Yes reboots the machine.

## Shadowlands panel → Shadoworlds
| Shadowlands ([ui.md](ui.md)) | Shadoworlds |
|---|---|
| one 48×60 figure panel per member | one 64×54 face panel per member + one shared 64×54 figure at x 128 |
| colour 15 of the art → member colour by plane flips | no recolour pass: per-member pieces (box frames, shoulder, figure patches); name and HP bar in 11 + m |
| picture: skull / leader figure / figure / away emblem / face when unavailable | always the face (normal or lamp remap); skull when dead; away helmet and no face when away; out of sight drops only the box frames |
| leader marked only by the lit part of the cursor mode | figure in the leader's colour + the microphone boom; the lit part is on the shared figure |
| light flame at (32, 5) for ctrl `+$2A` bit 0 | dead branch; the head lamp (ctrl `+$2A` bit 7) shows a lens at (46, 17) and the lamp face |
| hand icon at (0, 21) | hand and slot-1 boxes at (0, 38) and (16, 38), framed; the picked one as a silhouette |
| damage taken: badge (0, 2) colour 11, number (16, 5) colour 8 | reticle (0, 6) colour 11, number (23, 10) colour 11 |
| damage dealt: badge (0, 19) colour 12, number (3, 23) colour 8 | block (0, 39) colour 12, number (10, 42) colour 8; melee only in both |
| a leading zero shifts the number 3 px | 2 px |
| HP bar: 1 row at y 56, from x 14, 32 px | 2 rows at y 49–50, from x 40, 22 px |
| nothing shows sleep | the same |
| all four panels redrawn every pass | only dirty panels (two passes each); the figure and HP bars every pass |
| a click on any panel = make leader + run that panel's button | a face click only makes the leader (mode kept; formation walk → walk); the figure acts for the leader; boxes and arrows on the faces |
| 7 figure buttons, 2 of them ring arrows | 5 live figure zones; ring arrows on each face, live only on the leader's |
| head: examine, or eat in mode 6 | examine, held: head lamp; the eat path is dead |
| right arm: take, or put/throw in mode 6 | take only; put/throw through the boxes (mode 5) |
| a held button doesn't re-trigger in modes 2, 4 | modes 2, 4 and 6 (6 unless a torch is in hand) |
| right click: inventory | the same (faces only) |
| two layouts (Esc) | one (Esc = refresh) |
| level palette | own panel palette `$E1B8` through a copper split; it fades with the screen |
| pointer: sword, gauntlet | arrow, three reticles (hotspot 8, 8) |
| F footsteps, H pause, F1–F5, Return, Help | the same keys; the footstep is masked (silent); H shows a PAUSED requester |
| one-button message box; game over → load (SKR) | the same box; game over → Reboot / Load Saved Game (as SL VF) |

## Inventory screen
One 320×200 screen for the whole party: four stacked member panels of 50 rows (member k at y 50k, x 0–237) and a side column with the formation grids, the presets and the disk. The game keeps running under it. Confirmed in the emulator (INV1, INV2).

### Background and palette
- **The background** is one ByteKiller stream ([compression.md](compression.md)) inside the main program, `inv_bg_stream` `$27C0C`–`$282C3`, byte-identical to DOS `G.BLK` 12 (`INVENT3.PAK`, 1,724 bytes) from its byte 4 on; the DOS entry's first long is its own length, `$000006BC`. The stream ends at `$282C4` and is read backwards: `inv_unpack_bg` (`$10E8C`) calls the decruncher `$4ECE` with a0 = `$282C4` and a1 = the screen buffer `$471F0` (`$10E92`–`$10E9E`) **[unreviewed]**. It unpacks to 32,000 bytes (checksum residue 0): a 320×200 ST screen, 4 planes word-interleaved, no header, the same on both platforms. As SL (`$F1DC`).
- **It holds** four panel frames (light-blue rope), each with four segmented vertical bars in their dim (empty) colours at x 74, 82, 90, 98, rows 6–27 of the panel; in the side column the B1/B2 diamonds (a green dotted lattice, labelled "B1"/"B2"), a small empty box where the presets go and a bottom box for the disk. No slot frames, text or faces.
- **Palette:** `palettes.dat` entry 4 (= DOS `G.BLK` 1 entry 4), ST words `000 234 231 345 431 310 764 000 777 564 542 511 342 123 567 210`. It is faded in by `$17406` with `$175D0` = `$47070` (`$1056A`) on the first redraw only (latch `$101C5`). On screen each component shows doubled (`$234` → `$468`). Confirmed in the emulator (INV1: screen colours; INV2: `$47070` held these 16 words).

### Opening, the loop, closing
- **Open:** a right press on a face (The clicks, above). The main loop then calls `inventory_screen` (`$10386`, from `$1AAB8`), as SL `$A6CE` → `$E5AA`.
- **The loop** (`$10386`–`$10606`) runs on each pass `game_tick_objects`, `$1B220`, `$13496`, the light recompute, `use_queue_run` and `wall_remove_process`, then waits 3 vblanks (`$105D8`–`$105E4`). It redraws everything when the flag `$3CA4C` bit 7 is clear (`$1053E`). Input is `inv_input` (`$107A0`, cursor mode `$B`), with one handler per hold mode `$100CE` (0 nothing held, 1 an item, 2 a formation marker; table `$107DE`). The held thing is `inv_held` `$10A9E`.
- **Close:** a right-button press anywhere (`$107BC`–`$107D6`: ui_block `+$119` bit 0 set and `+$11A` bit 0 clear → `$101C4`); Load from the disk menu; or the shown member in script `$03` or `$10` (dying, falling) or with `+$14` bit 2 (`$105A0`–`$105FE`). Confirmed in the emulator (INV1): right click.
- **On exit** (`$1060A`):
  - **the shown member becomes the leader** (`$3ED36`/`leader_ptr` from `$101AE`), and the main loop starts its microphone swing (`$4E14`, `$1AACA`). Confirmed in the emulator (INV2): leader 3 → 2 after the last pick came from member 2;
  - the hold mode's close handler runs (`inv_close_handlers` `$10654`): **an item on the cursor drops at the feet of the member whose slot it came from** (`inv_close_drop_item` `$106CA`: member from the source-slot pointer `$101C0`; position, `+$1B` = 0, `+$09` = 0, carried bit `+$14` bit 0 cleared, then `api_9a`). Confirmed in the emulator (INV2). A held formation marker goes back to its cell (`$10784`). As SL (`$E8B6`).

### Layout and zones
The zone tables are lists of (x, y) words ended by a negative x, hit-tested by `ui_hit_zone` (`$14FF8`, = SL `$12CB2`) with a d5 × d6 box; it returns the index or −1. Confirmed by the captures (INV1, INV2).

| Table | Box | Entries | What |
|---|---|---|---|
| `inv_slot_zones` `$15086` | 16×16 | 0–63: member z >> 4, slot z & 15 | slot 0 (5, 30), slot 1 (21, 30); slots 2–9 at x 109, 125 … 221, y 5; slots 10–15 at x 141 … 221, y 21; + 50k rows |
| `$15186` (= `$15086` + 256) | 16×16 | 64–87: member (z − 64)/6, box (z − 64) mod 6 | content boxes (7, 13) (23, 13) (39, 13) (55, 13) (39, 29) (55, 29) + 50k: the container's record offsets `+$12 +$18 +$1C +$20 +$22 +$24` (`container_slot_offsets` `$10BB2`) |
| `inv_face_zones` `$15282` | 54×47 | 4 | face (0, 50k): a left click shows that member |
| `inv_eye_zones` `$15296` | 20×16 | 5 | eye (238, 5 + 50k) for members 0–3; entry 4 (294, 178) is the disk |
| `inv_injector_zones` `$152AC` | 16×16 | 4 | injector (238, 24 + 50k) |
| `inv_grid1_zones` `$151E8` | 5×11 (`$10850`), 11×11 (`$10DF2`) | 16 | B1 cells: index 4r + c at (277 + 4c + 4r, 32 − 8c + 8r) |
| `inv_grid2_zones` `$1522A` | as B1 | 16 | B2 cells: the same + 67 rows |
| `inv_preset_zones` `$1526C` | 12×9 | 5 | F1 (272, 145), F2 (296, 145), F3 (284, 153), F4 (272, 161), F5 (296, 161) |

**Fixed text** (UI font): "LOAD" / "SAVE" (two lines, `str_load_save` `$10FE6`) at (270, 179), colour 2 (`$10FCA`); the preset labels "F1".."F5" at each zone + (3, 1), colour 2, the current one colour 8 (`formation_preset_marks` `$3E742`, 5 bytes each, recoloured by `formation_select` `$FE2A`). Confirmed in the emulator (INV1).

### A member's panel
**Draw order** (`inv_draw_all` `$10F7E`): `$1B164`; `inv_draw_levels` `$11338` (preset labels, the dead item-detail block `$11254`, the level text `$11386`, the bars `$1144A`); `inv_member_status` `$102FE`; the faces, damage and names (`$101CA`); eye, disk and injector (`inv_draw_eyes` `$10EC6`); weight or held item (`inv_draw_weight` `$FEA0`); slot frames (`inv_draw_slot_frames` `$1115E`); slot icons (`inv_draw_slot_icons` `$110D8`); container contents (`inv_draw_contents` `$1105C`); formation pawns (`inv_draw_markers` `$11132`); "LOAD SAVE".

**Status per member** (`$102FE` → `$101C6`, on every redraw, relative to the shown member `$3ED28`), as SL's ([ui.md](ui.md), Inventory screen) but measured from the shown member:

| Status | Meaning |
|---|---|
| 4 | the shown member itself, or alive, on its level, on a visible cell (`map_slots` bit 7) and within \|dx\| ≤ `$C0`, \|dy\| ≤ `$100` |
| 3 | as 4 but out of range |
| 2 | its cell not visible |
| 1 | on another level |
| 0 | dead |

The visible set is re-flooded from the **shown member's** cell whenever that changes (`$DD34` with its cell and d2 = `$50`, at `$103F4` and `$10920`); SL uses the leader's view. Confirmed in the emulator (INV2: statuses 4 and 3).

| Piece | Where (+ 50k rows) | Shown when | Source |
|---|---|---|---|
| name (ctrl `+$7C`) | (5, 4), colour 11 + k | always | `$10234`–`$10278`; confirmed (INV1) |
| face | (32, 0): rows 4–50 of the member's `faces.dat` face (48×47) in its own colours, not the main screen's remap; colour 0 transparent | status 2–4 and no container in hand (ctrl `+$2B` bit 5 clear) | `$102CA`; from `$3EDB0`, through `$14966`/`$149AE`/`$149F6`/`$14A3E` for status 4 and `$14454` for 2–3 **[unreviewed]**. Place and rows confirmed in the emulator (INV2: every non-zero pixel of all four faces at (32, 50k − 4) for rows 0–53, the panel showing rows 4–50) |
| skull | the face's place, (32, 0) **[inferred]** | status 0 | `$285F4` + `$60` (from its row 4), 47 rows (`$102B2`); confirmed (INV3) |
| nothing | | status 1 | `$102C8` (`rts`) |
| damage | on the face | ctrl `+$44`/`+$48` ≠ 0: the number over the reticle `$28544` | `$147B2`, shared with the main screen |
| four bars | x 74, 82, 90, 98; 8×22 | always | `inv_draw_bars` `$11470` |
| COMBAT LVL / TECH LVL | labels (73, 31); values (119, 31) colour 11 | always; a label turns colour 8 while its countdown runs (ctrl `+$9E`, set to 600 ticks at a combat level-up `$1911E`; `+$9C` for tech, never set) | `$11386`–`$1142E`, text `$FDCC`; values record `+$24`, ctrl `+$3B`; confirmed (INV1) |
| "TOTAL WEIGHT:000.00 KG." | (137, 39) | on the current level (record `+$1B` = 0) and not the source of the held item | `$FF72`–`$FFF2`, `str_total_weight` `$FDB0`; confirmed (INV1) |
| held item's name | (137, 39), colour 14, in place of the weight | in the panel of the member the item was lifted from (`inv_held_source_member` `$FDEA`) | `$FEB0`–`$FEFA`, the name lookup `$1B56`; confirmed (INV1: GREEN CARD, STRENGTH, (EMPTY), CRATE) |
| charge "cc/mm" | (169, 39), colour 11 if full, else 2 | after the name, when the held item's module has `+$37` bit 5 (pistol 29, gun body 65, battery 81) | `$FF04`–`$FF6A`; confirmed (INV2: "COLT :50/50"; INV3: "BATTERY:50/50") |
| hand and slot-1 frames | (5, 30), (21, 30) | status 4 | member-coloured pair `$2B110` + `$100`·k, + `$80` |
| slot frames 2–15 | as the zones | status 4 | `$282C4` |
| content-box frames | the six boxes | status 4 and ctrl `+$2B` bit 5 | `$282C4` |
| slot icons | as the zones | on the current level, any status | `$110D8` |
| content icons | the six boxes | on the current level and a crate or medi kit in hand | `$1105C` |
| eye | (238, 5) | alive and not away; closed (+ `$80`) while asleep (`+$07` bit 5) | `$28C68` |
| injector | (238, 24) | alive and not away; second frame (+ `$80`) for 10 passes after a use | `$28E68`; countdowns `$101B8`, frames `$101B0` (`$1045E`–`$10486`) |
| disk | (294, 178), once | always | `$28D68` |

So a **status-3 member shows icons without frames**: its items can be lifted but nothing can be dropped on it. Confirmed in the emulator (INV2): MERC out of range showed the crate and its contents' icons, no frames and no face.

**The four bars** (`$11470`; `inv_bar` `$114C4`): q = ((v·16/max)·22 + 8)/16, capped at 21; the bar draws q + 1 rows of its lit art from the bottom (1–22 rows, in sixteenths of the maximum), nothing at v = 0. Confirmed in the emulator (INV2: HP 10/20 lit half the HP bar; food 10 and strength 5/20 low bars; no battery, an unlit battery bar).

| x | Bar | Value / max | Lit art (8×22, left 8 columns of a 16-wide ST piece) |
|---|---|---|---|
| 74 | HP | record `+$20` / ctrl `+$50` | `$2B060` light blue |
| 82 | strength | ctrl `+$3C` / ctrl `+$4C` | `$2AE50` red |
| 90 | food | ctrl `+$41` / 70 | `$2AF00` green |
| 98 | battery | sum of `+$1E` / sum of `+$1F` over the type-81 batteries in slots 0–15 (`battery_totals` `$1651A`; not inside containers); a battery on the cursor counts for the shown member | `$2AFB0` orange |

**Pieces** (16-wide ST, 8 bytes a row, colour 0 transparent, drawn by `$720C`; palette entry 4):

| Address | Piece |
|---|---|
| `inv_slot_frame` `$282C4` | slot frame (dark-blue corner box) |
| `$282C4` + n·`$80`, n 1–4 | formation pawns in the member colours: red, green, blue, white |
| `$2B110` + `$100`·k, + `$80` | member k's hand and slot-1 frames: red, green, blue, light blue (the main screen's box frames) |
| `inv_bar_art` `$2AE50`, `$2AF00`, `$2AFB0`, `$2B060` | lit bars: strength, food, battery, HP (22 rows each; 6 pixels wide, in every other row: colours 11, 9, 6 and 14) |
| `inv_icon_eye` `$28C68`, + `$80` | eye open, closed |
| `$28D68` | floppy disk |
| `$28E68`, + `$80` | an arm with an injector, two frames |

Checked against the emulator: the background, the slot and box frames at the zones, the faces, eyes, injectors, the disk and preset F1's pawns, composed from the baked pieces, matched INV2's screen pixel for pixel wherever it showed no text, item icon or lit bar.

### Slots
- **16 per member** (ctrl `+$08`..`+$26`, as SL): slot 0 the hand, slot 1 its partner box in the same coloured frame (the barrel slot: a gun body in the hand fires with the barrel in slot 1, [shadoworlds-mechanics.md](shadoworlds-mechanics.md), Guns), slots 2–15 a backpack in two rows (8 + 6). Confirmed in the emulator (INV1).
- **No shield slot.** SL's slot 16 has no zone and no frame here. A fragment that would send a held shield (type `$28`, flag `$100D6`) to slot 16 (`$10D68`–`$10D7E`) is never branched to, and `$10D80` is only cleared (`$10BBE`). Encumbrance still sums 17 words (`$10022`), as SL.
- **No ring arrows** on this screen; the ring is rotated from the main screen's face panels.

### Moving items
- **Lift** (`inv_pick` `$10AA2`, nothing held, left press on zones 0–63): the member must not be dead or away; its status isn't tested, so **a teammate's items can be lifted even out of range or out of sight** (confirmed in the emulator, INV2: the crate from MERC at status 3). Lifting makes that member the shown member (`inv_show_member` `$108EC`: `$101AE`, `$3ED28`, re-flood), so the held item's name moves to its panel. The slot becomes −1, the pointer becomes the item's icon (`object_icon` → ui_block `+$10E`, hotspot (8, 8)) and the hold mode 1. Flags remember a crate (`$100D4`), scroll (`$100D5`) or shield (`$100D6`).
- **Lift from a content box** (zones 64–87, `$10B46`): only when the member's hand holds a container (ctrl `+$2B` bit 5, set by `inv_container_flags` `$10690` on each redraw for hand type 2 or 15).
- **Drop** (`inv_drop` `$10BBE`, an item held, zones 0–63): the target member needs **status 4**, i.e. in range of the shown member, who after a lift is the item's previous owner. An empty slot takes the item (hold mode 0); a full one **swaps**, the old item going onto the cursor with the source pointer `$101C0` kept (`$10C48`–`$10C94`). The item's `+$16` gets the new owner's record offset, and for a crate or medi kit its contents' too, recursively (`inv_set_owner_contents` `$10D82`/`$10D90`). **Giving to an out-of-range member is refused**; the item stays on the cursor. Confirmed in the emulator (INV3).
- **Drop into a content box** (zones 64–87, `$10CF6`): never a crate; the target member needs status 4 and a hand item. A **crate** in the hand takes anything (a torch going in loses its lit bit, `+$15` bit 6, `$10D4C`–`$10D52`); any other hand takes only items whose module has `+$25` bit 5 (edible: flasks 30, food 27). That is the **medi kit's rule**, the same test as SL's book-takes-only-scrolls. **The hand item's type isn't checked** (below). Contents move between boxes like slots.

### Containers and the content-box bug
The crate (type 2) and the medi kit (type 15) are the containers. With one in a member's hand, six content boxes replace that member's face. Confirmed in the emulator (INV1, INV2).

SL disables its content zones unless the hand holds a chest or book (bit 7 of the first x, SL `$E748`/`$E752`). Shadoworlds never disables zones 64–87: lifting checks ctrl `+$2B` bit 5, but dropping (`$10D22`–`$10D58`) only checks that the hand holds something, and lets an edible item through for any hand type. Then:
1. hand record + the box's offset (`$12`, `$18`, `$1C`, `$20`, `$22`, `$24`) is taken as a content slot;
2. if the word there is ≥ 0, it is taken as an object-table offset and that "object" is swapped onto the cursor, while the dropped item's offset is written into the hand item's record;
3. the lifted thing's `+$16` (for a member record, its ctrl pointer) is overwritten with the owner offset (`$10C7C`).

Confirmed in the emulator (INV3): the HACKER held a COLT (pistol record `+$12` = `$0000`); a NUTRIENT flask from the SCOUT, dropped on the HACKER's first content box (7, 13), over his face, set the pistol's `+$12` to `$0150` (the flask) and put object-table offset 0, **the HACKER's own member record**, on the cursor; the SCOUT's panel named it "UNKNOWN". Put into the SOLDIER's slot 5, it stored offset 0 there. The HACKER's ctrl link was broken: all his slots read 0 and his panel showed a skull, COMBAT LVL 99, TECH LVL 00 and a garbled weight. **As a player:** drag a flask or food onto the face of a member who holds a weapon. Any non-container hand item whose word at the box's offset is ≥ 0 behaves the same way **[inferred]**.

### Consuming (the injector)
- **Only with an item held** (`inv_mode1` `$10994`): a left press on member k's injector. Member k needs status 4 and the item's module `+$25` bit 5. It starts k's 10-pass injector animation and calls `party_consume` (`$12350`) for k (`$109C8`–`$10A2A`).
- **Results** (`party_consume`):
  - **Food** (type 27): food += its `+$1E`, capped at 70; sfx `$12` slot 2; the item is freed. Returns 0: the cursor clears, hold mode 0.
  - **Flask** (type 30) frame f ≥ 1: sfx `$12` slot 0; the frame steps down to 0, "(EMPTY)", for f ≤ 5, and the empty flask stays on the cursor (returns −1). f 2 HEALTH: HP + 20, capped at ctrl `+$50`; f 3 STRENGTH: strength + 12; f 4 STRENGTH: + 6 (cap 99; both add 1300 to the potion timer ctrl `+$76`); a frame ≥ 6 would apply frame 5's effect and stay at f − 5.
  - **NUTRIENT (f 1 and 5) fills food to 70**, a retail bug: the food branch (`$1239C`: `move.b $41(a1),d0; add.b d1,d0; cmpi.w #$46,d0`) never clears d0's high byte, which on this path still holds the held object's pointer (`$109C8` `move.l $10A9E,d0`), so the word is far above 70 and is capped to 70. That holds for any object offset below `$7010`, i.e. all normal play; an offset of `$7010`–`$F00F` would make the word negative and add the raw + 20 / + 40 with no cap. Food's own path (`$1241A` `moveq #0,d0`) is correct. Confirmed in the emulator (NUT1): food 10 → 70 with frame 1 and with frame 5; HEALTH took HP 5 to the maximum 18.
  - **Empty flask** (f 0): returns 1; nothing happens and the animation is cancelled.
- Confirmed in the emulator (INV1): a STRENGTH flask from the medi kit, used on the SCOUT, turned into "(EMPTY)" on the cursor.
- **There is no water, FORCE or armour potion, and no charge button:** the medi kit isn't edible (module `+$25` = 0) and is only a container (file 02's kit 10310 holds six flasks); batteries recharge only at the WEAPON RECHARGE POINT ([shadoworlds-mechanics.md](shadoworlds-mechanics.md)). SL's FORCE scales are gone; no code reads a zone for them.

### Sleep and weight
- **The eye** (`inv_eye_disk` `$10936`, nothing held): a left press on member k's eye toggles sleep once per press (latch `$100DA`, cleared on release at `$10EA8`) for a living member not away. The toggle `$100E6` is SL's (`$E250`): asleep = script `$13`, period `$22`, countdowns ctrl `+$8A`/`+$8C`/`+$8E` = 60/50/100, and ctrl `+$2A` bit 0 cleared; awake = `+$1D` = 6, `+$10` = `$0202`. Bit 0 is SL's light bit; the head lamp (bit 7) is left on **[needs-emulator]**: switch the lamp on, put the member to sleep, and see whether the light stays and the battery bar keeps falling. Confirmed in the emulator (INV2): the SOLDIER's eye set its asleep bit.
- **Encumbrance** (`party_encumbrance` `$1000E`, = SL `$E178`): sums `+$1A` over the 17 slot words, plus crate and medi-kit contents recursively, DNA pods (type 12) ×4, into ctrl `+$A0` (quarter kilograms); overloaded (`+$07` bit 6) above (strength + 30)·4. When the overload ends, x and y are rounded down to a multiple of `$20` (`andi.w #$FFE0`, `$10072`–`$10078`).
- **The display** (`$FF78`–`$FFF2`): "TOTAL WEIGHT:" in colour 2, or 11 while overloaded; the figure always in colour 11: `+$A0`/4 as hundreds digit plus two digits from `two_digit_table` `$11502`, and the quarter from `quarter_digits` `$114FA` ("00 25 50 75"). Confirmed in the emulator (INV1): 002.50 for a medi kit with six flasks, 015.00 for the crate with a sword and a battery.
- **No per-item weight.** `inv_item_detail_dead` (`$11254`) would print "WEIGHT: 00.00 KG." and "POWER: cc/mm" (`$FD8A`–`$FDAF`) at (123, 77), SL's item-detail place, but only when `cursor_mode` is 1, and nothing writes 1 there (the writes are 0, 2, 8, 9, `$A`, `$B`, `$D`; `$C520` saves 0, 2, 4, 5).

### Formation grids B1 and B2
- **B1** is the active grid 1 (`formation_grids` `$3E75E`, 16 bytes) and **B2** grid 2 (`$3E76E`); the 5-preset bank is `formation_presets` `$3E6A2` (32 bytes each), the current preset `formation_preset` `$3E75C`. A cell holds member + 1. These are SL's structures (SL `$35356`, `$3529A`, `$35354`; [party.md](party.md), Formations), drawn as diamonds.
- **Drawing:** each non-zero cell draws pawn n (`$282C4` + n·`$80`) at its zone − (4, 3). Confirmed in the emulator (INV1): preset F1 shows the four pawns in a vertical line in B1.
- **Editing** (nothing held, a press on a cell, `$10840`; marker held, `inv_mode2` `$10DC6`): lift a marker, then drop it on an empty cell or swap it with an occupied one; closing the screen while holding puts it back (`$10784`). **SL's swap bug is kept:** after a swap the source pointer `$101C0` points at the cell just written (`$10E26`), so closing then writes the held marker over it ([party.md](party.md), Formations) **[needs-emulator]**: swap two markers, then close the screen while holding the third.
- **Presets** (zones `$1526C`, or F1–F5): `formation_select` (`$FE2A`) saves the active grids into the old preset, loads the new one and recolours the labels. Confirmed in the emulator (INV2): F2 → preset 1, grids changed.
- **Initial presets** (rows r = 0–3 of each grid; a digit is member + 1):

  | Preset | B1 | B2 |
  |---|---|---|
  | F1 | `...1/..2./.3../4...` | empty |
  | F2 | `..../.21./.43./....` | empty |
  | F3 | `1.../.2../..3./...4` | empty |
  | F4 | `..1./...2/..../....` | `..3./...4/..../....` |
  | F5 | `2..1/..../..../4..3` | empty |

  These are SL's five presets (single file, 2×2 block, line abreast, two pairs, wide square) re-laid in the grid: SL's columns become anti-diagonals and the pairs are mirrored, so in the diamond view F1 reads as a vertical file. How the formation code maps a cell to the ground isn't traced **[needs-emulator]**: choose F1, use the formation leg, and see whether the party lines up in single file behind the leader.

### The disk (save and load)
- **A press on the disk** (294, 178) clears `$100D1` (`$1098C`); the next pass leaves the screen loop (`$1048A`–`$10496`), fades out and shows "Save or Load ? [Save][Load][Cancel]" (`str_save_or_load` `$10FF0`). Confirmed in the emulator (INV2). Button k's flag is `$159AE` + k (`$104C6`–`$10528`).
- **Save:** "Please Insert Disk For Game Save. [Ok][Cancel]" (`str_insert_save_disk` `$10660`); Ok → `save_game` (`$18576`) and `$1152`, then the inventory screen re-enters (`$10514`–`$1053C`).
- **Load:** "Warning! Current Game Will Be Lost If You Click On Load! [Cancel][Load]" (`str_load_warning` `$11014`); Load clears `$190A8` bit 7 and closes the screen. The main loop (`$1AABE`–`$1AAC6`) then shows the game-over menu "Do You Wish To : [Reboot][Load Saved Game]" (`$1AB54`) first.
- **Cancel** re-enters the inventory (`$1050A`).

### Item icons and names
- **Icons:** as SL ([objects.md](objects.md), Inventory icons): module word `+$04` positive = an icon at module + value, negative = code at module − value that picks it (`object_icon` `$13CC6`). 16×16 ST, 8 bytes a row, 128 bytes each, palette entry 4, colour 0 transparent. Most carryable modules index a table by frame (`move.w $A(a1),d0; lsl #7; lea table(pc),a2`); the key takes its frame mod 9 first (`tkey` + `$C4`). Tables, at module + offset in the data disk's type modules:

  | Type | Table | Icons |
  |---|---|---|
  | torch 1 | + `$7CA` | a blue bulb, lit / unlit |
  | crate 2 | + `$F4` | closed / open |
  | key 4 | + `$158` | 9 keycards in different colours |
  | sword 11 | + `$C6` | a short blade, a light sabre |
  | DNA pod 12 | + `$14E` | 4 capsules in the member colours |
  | medi kit 15 | + `$EC` | white with a red cross / open (black) |
  | card 22 | + `$116` | platinum, gold, green |
  | food 27 | + `$20E` | bread, drumstick, meat, apple, carrot (SL's) |
  | pistol 29 | + `$A4` | one icon |
  | flask 30 | + `$1D6` | 6: empty, blue, green, red, brown, white |
  | shield 40 | + `$20E` | a round shield |
  | gun body 65 | + `$176` | 4 bodies |
  | barrel 66 | + `$12E` | rod, red tube, big clip |
  | battery 81 | + `$AE` | two: a plain cell and an orange-ended one |

  The scroll's icon code (`tscroll` + `$4C`) is SL's spell-dependent code and isn't decoded.
- **Names:** the Amiga program holds the same tables as DOS `SW.EXE` ([ui.md](ui.md), Item names): `item_type_names` `$1C58` ("UNKNOWN", then (type, name) pairs from `$1C60`) and `item_frame_names` `$1CCE`.

### Shadowlands inventory → Shadoworlds
| | Shadowlands ([ui.md](ui.md), [party.md](party.md), [interaction.md](interaction.md)) | Shadoworlds |
|---|---|---|
| layout | one member's hand and 15-slot pack, a portrait strip with hand and shield boxes for each member | four full member panels, each with all 16 slots, bars and levels |
| shield | slot 16, a box beside each portrait | none (dead code only) |
| giving | into another member's **hand** only | into **any slot** of a member in range |
| lifting from others | only through the hand box | any slot, even out of range; lifting switches the shown member |
| range and visibility | the shown member's range, the **leader's** visible set | the shown member's range and **its own** re-flooded visible set |
| containers | content zones disabled unless chest or book | zones always live; the drop path unchecked (the bug) |
| book | spell book: takes scrolls | medi kit: takes edible items |
| stats | text: COMBAT, MAGIK, STRENGTH, HEALTH, ARMOUR; FOOD, WATER, FORCE bars | COMBAT LVL and TECH LVL as text; HP, strength, food, battery as vertical bars |
| item line | name, weight, MAGIK FORCE charge of the hand item | the held item's name and charge, in the source member's panel; no weight |
| buttons | FORCE scales, eye, mouth, disk | eye and injector per member, one disk |
| background | ropes, crest, scrolls, the portrait strip's figures | frames, empty bars, the B1/B2 diamonds; no figures |
| formation editor | two square grids at the bottom | the same grids as diamonds; presets F1–F5 as a die-five pattern |
| unchanged | | palette entry 4 (each game's own `palettes.dat`), the sleep code, a close drops the held item, the marker swap bug, encumbrance, the save/load requesters' flow |

## Open
- Modes 5 (`$CCF2`), 2/4 (`$C856`) and 3 (`$C8FA`) are decoded as data in the listing; their exact rules aren't read (see the put/throw check above).
- The walk and take cursors' pointers; the reticles' hotspot code.
- The copper split's raster line against the panel origin y 146.
- The middle microphone frame and the single-step ring rotation (above, without warp).
- `G.BLK` 5's DOS-only bytes (`0x0510`–`0x0790`, `0x1E06`–`0x1E96`) and where DOS keeps the two damage masks.
- Who would set cursor mode 7 (nothing found).
- The inventory's face blitters by status, and whether a status-2 member's face is dimmed.
- A medi kit inside a crate, and a torch put into a crate (lit bit cleared): read from the code only.
- Which other hand items yield a member record or garbage through the content-box bug (it depends on the hand record's word at the box's offset).
- Whether the head lamp keeps burning (and draining the battery) on a sleeping or dead member: sleep and the death reset clear only ctrl `+$2A` bit 0.
