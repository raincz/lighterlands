#!/bin/bash
# Pixel regression check for the renderer: headless shots of both games through the editor
# and the game binary, compared byte for byte against recorded goldens. Goldens derive from
# retail data, so they live in assets/render-check/ (never committed); record them before a
# change that should keep the picture, check after.
#
#   tools/render_check.sh record     # build, then (re)write the goldens
#   tools/render_check.sh check      # build, render, compare; exit 1 on any difference
set -u
cd "$(dirname "$0")/.."
mode=${1:-check}
gold=assets/render-check/golden
out=assets/render-check/$([ "$mode" = record ] && echo golden || echo current)
# the menus show the engine's version (crates/lighterlands/build.rs): DEV here, so the
# goldens hold on a tagged checkout too
LIGHTERLANDS_VERSION=DEV cargo build --release -q -p ll-editor -p lighterlands || exit 2
rm -rf "$out"; mkdir -p "$out"
fail=0
ed() { name=$1; shift; target/release/ll-editor "$@" --shot "$out/$name.png" >/dev/null 2>&1 || { echo "render failed: $name"; fail=1; }; }
game() { name=$1; shift; target/release/lighterlands "$@" --shot "$out/$name.png" >/dev/null 2>&1 || { echo "render failed: $name"; fail=1; }; }
ed sl1 --game sl --level 1
ed sl3lit --game sl --level 3 --focus 38,44 --lit
ed sl4yaw --game sl --level 4 --yaw 20 --zoom 2 --ticks 50
ed sl6hid --game sl --level 6 --show-hidden --nocut --variant 1 --floor-edges 2
ed sl9 --game sl --level 9 --ticks 200 --ssaa 1
ed sl2door --game sl --level 2 --door-open 0.5 --zoom 1.5
ed sl3lever --game sl --level 3 --focus 22.9,48.5 --hover 640,370 --use 640,370 --ticks 30
ed sl3sign --game sl --level 3 --focus 22.9,47.5 --use 640,370 --lit
ed sw5 --game sw --level 5
ed sw12lit --game sw --level 12 --lit --ticks 30
ed sw1 --game sw --level 1 --yaw 60 --zoom 0.7
ed sw7 --game sw --level 7 --floor-edges 1 --variant 0
game game-sl --game sl --ticks 20
game game-sw --game sw --ticks 20
game game-party --game sl --size 1280x720 --ticks 5
game game-party-hd --game sl --size 1920x1080 --ticks 5
# level 1 outdoors through the day clock (game-party is day, as a new game starts): dusk half
# way through, night (and with the leader's torch lit); the final room (level 13) by day and night,
# the night also with the darkness setting at pitch black (the default is retail's faint residual)
game game-dusk --game sl --time dusk --size 1280x720 --ticks 30
game game-night --game sl --time night --size 1280x720 --ticks 5
game game-night-torch --game sl --time night --torch --size 1280x720 --ticks 5
game game-final-day --game sl --wizard --level 13 --at 43.5,30.5 --size 1280x720 --ticks 5
game game-final-night --game sl --wizard --level 13 --at 43.5,30.5 --time night --size 1280x720 --ticks 5
game game-final-night-pitch --game sl --wizard --level 13 --at 43.5,30.5 --time night --set darkness=pitch --size 1280x720 --ticks 5
game game-party-walk --game sl --walk 12.5,13.5 --size 1280x720 --ticks 16
# walking through walls (design.md; D-C30, D-V17): the wizard walking down a corridor of level 7's
# hedge maze, the cut taken down ahead along its way; standing there, the pointer on a hedge
# it stands beyond, and the outline of where a walk would go through it
game game-walk-ahead --game sl --wizard --level 7 --at 17.5,16.5 --walk 17.5,30.5 --size 1280x720 --ticks 4
game game-walk-through --game sl --wizard --level 7 --at 17.5,16.5 --hint 700,560 --size 1280x720 --ticks 4
# aiming (design.md; D-C31): level 9's sensor corridor, an arrow straight west (the aim locked
# onto the row) over the pits to the corridor's end
game game-aim --game sl --wizard --level 9 --at 8.5,27.5 --aim 3.5,27.6 --size 1280x720 --ticks 4
# a torch hung on a wall (interaction.md, Put or throw; D-C32) at night on level 9: on a west face
# (retail's), and on an east face seen with the view turned a quarter (the faces retail never shows)
game game-mount-west --game sl --wizard --level 9 --at 9.5,31.5 --mount 11.875,31.5 --time night --size 1280x720 --ticks 8
game game-mount-east --game sl --wizard --level 9 --at 9.5,31.5 --mount 6.0,31.5 --time night --yaw 135 --size 1280x720 --ticks 8
# the intro and the ending (cinema.json; design.md, Intro and ending): a moment of each
game game-cinema-sl-intro --game sl --cinema intro:10 --size 1280x720
game game-cinema-sl-ending --game sl --cinema ending:40 --size 1280x720
game game-cinema-sl-scroll --game sl --cinema ending:13.5 --size 1280x720
# the in-game outro (D-C35): level 13 won at night; the four casting round the bones, then Vashnar
game game-outro-cast --game sl --wizard --level 13 --at 39.5,31.5 --time night --outro 8.5 --size 1280x720
game game-outro-vashnar --game sl --wizard --level 13 --at 39.5,31.5 --time night --outro 11.5 --size 1280x720
# Shadoworlds' outro: the squad planting the charges at the four pods, then watching the empty pods
game game-outro-pods --game sw --wizard --level 11 --at 19.5,5.5 --outro 7 --size 1280x720
game game-outro-blown --game sw --wizard --level 11 --at 19.5,5.5 --outro 14 --size 1280x720
game game-cinema-sw-intro --game sw --cinema intro:6 --size 1280x720
game game-cinema-sw-ending --game sw --cinema ending:7 --size 1280x720
game game-party-assemble --game sl --press 5 --size 1280x720 --ticks 40
game game-party-skull --game sl --kill 2 --size 1280x720 --ticks 20
game game-over --game sl --kill 0 --kill 1 --kill 2 --kill 3 --size 1280x720 --ticks 80
game game-wizard --game sl --wizard --level 3 --at 22.5,49.5 --tool 2 --ticks 5
game game-inventory --game sl --wizard --level 3 --at 22.5,49.5 --inventory --ticks 5
game game-panel --game sl --wizard --level 3 --at 22.5,49.5 --ticks 5
game game-panel-put --game sl --wizard --level 3 --at 22.5,49.5 --press 3 --press 4 --ticks 5
game game-panel-corners --game sl --wizard --level 3 --at 22.5,49.5 --press 2 --inventory --size 1280x720 --ticks 5
game game-sheet-hd --game sl --wizard --level 3 --at 22.5,49.5 --inventory --size 1920x1080 --ticks 5
game game-sheets-four --game sl --wizard --level 3 --at 22.5,49.5 --companions --open 0 --open 1 --open 2 --open 3 --size 1280x720 --ticks 5
game game-sheets-four-hd --game sl --wizard --level 3 --at 22.5,49.5 --companions --open 0 --open 1 --open 2 --open 3 --size 1920x1080 --ticks 5
game game-sheets-bottom --game sl --wizard --level 3 --at 22.5,49.5 --companions --open 2 --open 3 --size 1280x720 --ticks 5
game game-sheet-dimmed --game sl --wizard --level 3 --at 22.5,49.5 --companions --place 3:22.5,53.5 --hold 0:0 --open 0 --open 1 --open 3 --size 1280x720 --ticks 5
game game-sheet-chest --game sl --wizard --level 3 --at 22.5,49.5 --chest --inventory --size 1280x720 --ticks 5
game game-sw-sheet --game sw --wizard --level 1 --set chest_storage=off --inventory --size 1280x720 --ticks 5
game game-sheet-retail --game sl --wizard --level 3 --at 22.5,49.5 --inventory --set chest_storage=off --size 1280x720 --ticks 5
game game-sheet-chest-retail --game sl --wizard --level 3 --at 22.5,49.5 --chest --inventory --set chest_storage=off --size 1280x720 --ticks 5
game game-sheet-storage --game sl --wizard --level 3 --at 22.5,49.5 --chests 4 --inventory --size 1280x720 --ticks 5
game game-sw-wizard --game sw --wizard --level 1 --ticks 5
# Shadoworlds' strip and classic inventory screen (design.md, Shadoworlds: the classic party
# screens): the Default Squad's screen; the wizard with companions, its attack/use arm lit,
# its hand item picked (a white silhouette), member 2 dead; the screen with a crate in the
# hand (its boxes over the face) and its battery on the cursor (its name and charge in the
# weight's place); the strip at 1920x1080
game game-sw-inventory --game sw --set chest_storage=off --inventory --size 1280x720 --ticks 5
game game-sw-strip --game sw --wizard --level 1 --companions --press 3 --hold 0:0 --kill 2 --size 1280x720 --ticks 20
# the sleep pose (script $13): Shadowlands' collapsed members, Shadoworlds' sitting ones
game game-sleep --game sl --wizard --level 1 --at 12.5,17.5 --companions --place 1:14.5,17.5 --place 2:12.5,19.5 --place 3:14.5,19.5 --sleep 1 --sleep 3 --size 1280x720 --ticks 3
game game-sw-sleep --game sw --wizard --level 12 --at 5.5,2.5 --companions --place 1:7.5,2.5 --place 2:5.5,3.5 --place 3:7.5,3.5 --sleep 1 --sleep 3 --size 1280x720 --ticks 3
game game-sw-inventory-held --game sw --wizard --level 1 --companions --chest --hold 0:5 --set chest_storage=off --inventory --size 1280x720 --ticks 5
# the inventory screen with MERC out of reach: its panel whole, its grid included, in grey (D-W16)
game game-sw-inventory-far --game sw --wizard --level 12 --at 5.5,2.5 --companions --place 1:7.5,2.5 --place 2:5.5,3.5 --place 3:20.5,2.5 --set chest_storage=off --inventory --size 1280x720 --ticks 3
# with CHEST STORAGE (the default) the members' sheets in their corners instead (sw_sheet.rs)
game game-sw-sheets --game sw --wizard --level 1 --companions --chest --open 0 --open 2 --open 3 --size 1280x720 --ticks 5
game game-sw-sheets-storage --game sw --wizard --level 1 --companions --chests 5 --open 0 --open 2 --size 1280x720 --ticks 5
game game-sw-sheets-lit --game sw --wizard --level 1 --chests 3 --open 0 --hold 0:2 --hint 92,64 --hurt 0:12 --size 1280x720 --ticks 5
game game-sw-sheets-link --game sw --wizard --level 1 --chests 3 --open 0 --hint 36,166 --size 1280x720 --ticks 5
game game-sw-sheets-medi --game sw --wizard --level 1 --chests 3 --open 0 --sheet-tab spells --size 1280x720 --ticks 5
game game-formation-sl --game sl --formation open --size 1280x720 --ticks 20
game game-formation-sw --game sw --formation open --size 1280x720 --ticks 20
game game-sw-hd --game sw --size 1920x1080 --ticks 5
game game-menu --game sl --wizard --level 3 --at 22.5,49.5 --menu main --ticks 5
game game-menu-quit --game sl --wizard --level 3 --at 22.5,49.5 --menu quit --size 1280x720 --ticks 5
game game-options-hd --game sl --wizard --level 3 --at 22.5,49.5 --menu interface --size 1920x1080 --ticks 5
game game-options-1x --game sl --wizard --level 3 --at 22.5,49.5 --menu enhancements --set player_panel_scale=1 --size 1280x720 --ticks 5
game game-sw-menu --game sw --wizard --level 1 --menu sound --ticks 5
game game-cast-fireball --game sl --wizard --level 3 --at 22.5,49.5 --cast FIREBALL:22.5,54.5 --ticks 30
game game-cast-book --game sl --wizard --level 3 --at 22.5,49.5 --cast FIREBALL:22.5,54.5 --inventory --ticks 30
game game-cast-burst --game sl --wizard --level 3 --at 22.5,49.5 --cast FIREBALL:22.5,54.5 --ticks 40
game game-shoot --game sl --wizard --level 3 --at 22.5,49.5 --shoot 19.5,49.5 --ticks 8
# damage shown where it happens (design.md; D-V21): an arrow hits a spawned crow (green over
# it, on the wizard's panel by the hand), member 1 hurt (red over it, on its panel); the same
# on the compact and the retail sheets (dealt over the hand box, taken by the HEALTH bar); in
# Shadoworlds a pistol shot over the view and the strip, and on the inventory screen
dmg="--wizard --level 1 --at 12.5,17.5 --companions --spawn monster5:15.5,17.5 --shoot 15.5,17.5 --size 1280x720 --ticks 17"
game game-damage --game sl $dmg --hurt 1:7
game game-damage-sheets --game sl $dmg --hurt 0:7 --hurt 1:12 --open 0 --open 1
game game-damage-sheets-retail --game sl $dmg --hurt 0:7 --hurt 1:12 --open 0 --open 1 --set chest_storage=off
swdmg="--wizard --level 1 --at 31.5,31.5 --companions --spawn monster6:31.5,34.5 --shoot 31.5,34.5 --hurt 1:7 --size 1280x720 --ticks 16"
game game-sw-damage --game sw $swdmg
game game-sw-damage-inventory --game sw $swdmg --set chest_storage=off --inventory
# the main menu over the title picture (both games), and the saves' pages over fixed saves:
# only a save's first line is read for a list, so the fixtures are first lines alone (names,
# levels, dates, shown in UTC in a shot; one of another save format, greyed; one file that
# isn't a save), written afresh each run with the save and bake formats of the tree
saves=assets/render-check/saves
rm -rf "$saves"; mkdir -p "$saves"
save_fmt=$(sed -n 's/^pub const SAVE_FORMAT: u32 = \([0-9]*\);.*/\1/p' crates/ll-sim/src/save.rs)
bake_fmt=$(sed -n 's/^ *"format": *\([0-9]*\).*/\1/p' assets/baked/shadowlands/bake.json | head -1)
sv() { # file, save format, name, level, saved at
    printf '{"format":%s,"game":"shadowlands","bake_format":%s,"name":"%s","level":%s,"tick":0,"party":["HELVER","NANOCK","KORVASH","RATHOR"],"wizard":false,"saved_at":%s}\n' \
        "$2" "$bake_fmt" "$3" "$4" "$5" > "$saves/$1.sav"
}
sv AUTOSAVE "$save_fmt" AUTOSAVE 3 1797429959
sv BEFORE_20THE_20GATE "$save_fmt" "BEFORE THE GATE" 2 1797400000
sv TRAPS_21 "$save_fmt" "TRAPS!" 4 1797300000
sv OLD_20ONE 0 "OLD ONE" 1 1790000000
printf 'not a save' > "$saves/NOTES.sav"
game game-title --game sl --title --size 1280x720
game game-title-hd --game sl --title --size 1920x1080
game game-sw-title --game sw --title --size 1280x720
game game-title-load --game sl --title --menu load --saves "$saves" --size 1280x720
game game-save --game sl --menu save --save-name "MY GAME" --saves "$saves" --size 1280x720 --ticks 5
game game-over-menu --game sl --kill 0 --kill 1 --kill 2 --kill 3 --menu gameover --saves "$saves" --size 1280x720 --ticks 80
[ "$mode" = record ] && { echo "recorded $(ls "$gold" | wc -l) goldens in $gold"; exit $fail; }
for f in "$gold"/*.png; do
    n=$(basename "$f")
    cmp -s "$f" "$out/$n" || { echo "DIFFERS: $n ($out/$n)"; fail=1; }
done
[ $fail = 0 ] && echo "all $(ls "$gold" | wc -l) shots identical"
exit $fail
