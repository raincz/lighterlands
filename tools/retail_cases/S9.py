"""S9: LIGHTENING on a floor spot behind walls. Targets (monsters kept on their cells, HP 500):
  C (8.5, 21.5)  in the open (control)
  A (16.5, 13.5) inside a closed 2x2 box (cells 16-17 x 13-14)
  B (17.5, 19.5) behind a wall corner (west wall x=16 for y 18-22, north wall y=18 for x 16-19)
Part 1: real UI clicks (cursor mode 6 poked = what panel button 3 selects) on each target's floor
spot; the pointer position comes from the measured view mapping and is checked against the game's
own pick ($CA7A/$CA7C). Part 2: the same casts injected as command 8 (bypassing the click's
visibility test). Setup pokes: magic level 4 (LIGHTENING needs 4), party HP raised, scroll
recharged between casts. Also read: each cell's visibility bit (map_slots bit 7, visibility_flood)."""
import os, sys, struct, time
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from _magic import *

T = [('C', 0x7E01, 8.5, 21.5), ('A', 0x7E02, 16.5, 13.5), ('B', 0x7E03, 17.5, 19.5),
     ('D', 0x7E04, 21.5, 16.5)]


def level():
    lv = Level()
    lv.room(4, 6, 30, 28)
    lv.start = (12, 17)
    lv.room(16, 13, 17, 14)
    for y in range(18, 23):
        lv.wall_w(16, y)
    for x in range(16, 20):
        lv.wall_n(x, 18)
    tpl = retail_record('monster1')
    for name, id_, x, y in T:
        lv.add(penned(tpl, x, y, 500, id_))
    lv.add(scroll(9, 0x7F01), 6.5, 8.5)
    return lv


def visible(e, x, y):
    mf = e.r32(0x34B4C)
    off = e.s16(0x34B58)
    return bool(e.r8(mf + int(y) * 64 + int(x) + off) & 0x80)


def to_ptr(mx, my):
    return int(round(16 * (mx + my - 20))), int(round(8 * (my - mx + 7)))


def outcome(e, mon, h0, t0, w0):
    seen = []
    while e.ticks() - t0 < 60 and time.time() - w0 < 20:
        l = find_type(e, 45)
        if l and not seen:
            seen = [(e.ticks() - t0, pos(e, l[0]))]
        e.wait_until(lambda: True, timeout=0.01, poll=0.003)
    return dict(lightning=seen, dmg=h0 - hp(e, mon))


def run(e, log):
    e.wait_ticks(5)
    tough(e)
    set_magic(e, 0, 4)
    sc = e.find_obj(0x7F01)
    give(e, 0, sc)
    mons = {n: e.find_obj(i) for n, i, *_ in T}
    res = {'leader': pos(e, 0)}
    res['visible'] = {n: visible(e, x, y) for n, _, x, y in T}
    grid = []
    for y in range(10, 25):
        grid.append(''.join('#' if visible(e, x, y) else '.' for x in range(4, 31)))
    log('visibility x 4..30, y 10..24:\n' + '\n'.join(grid))
    res['vis_grid'] = grid
    e.shot('setup.png')
    for n, _, x, y in T:
        e.w8(addr(sc) + 0x1E, 50)
        mon = mons[n]
        h0 = hp(e, mon)
        e.w16(0xDCFA + 0x112, 6)
        px, py = to_ptr(x, y)
        e.mouse_to(px, py, tol=0)
        e.w16(0xCA7A, 0); e.w16(0xCA7C, 0)
        t0, w0 = e.ticks(), time.time()
        e.click()
        e.wait_ticks(2)
        pick = floor_click(e)
        r = outcome(e, mon, h0, t0, w0)
        r.update(pointer=(px, py), game_pick=pick, scroll_spent=e.r8(addr(sc) + 0x1E) == 1)
        res['ui_' + n] = r
        log('ui', n, r)
        e.shot(f'ui_{n}.png')
        e.wait_ticks(20)
    # part 3: probe the view with a spent scroll (the click still runs pick_floor_point but queues
    # nothing), then click for real where the pick lands on a cell the leader can't see
    e.w8(addr(sc) + 0x1E, 1)
    probes = []
    for py in range(8, 150, 10):
        for px in range(8, 320, 20):
            e.w16(0xDCFA + 0x112, 6)
            if not e.mouse_to(px, py, tol=1):
                continue
            e.w16(0xCA7A, 0); e.w16(0xCA7C, 0)
            e.click(); e.wait_ticks(1)
            mx, my = floor_click(e)
            if (mx, my) != (0, 0):
                probes.append((e.mouse(), (mx, my), visible(e, mx, my)))
    res['probes'] = probes
    log('probes', probes)
    hidden = [p for p in probes if not p[2]]
    tried = []
    for ptr, (mx, my), _ in hidden[:: max(1, len(hidden) // 6)][:6]:
        e.w8(addr(sc) + 0x1E, 50)
        e.w16(0xDCFA + 0x112, 6)
        e.mouse_to(*ptr, tol=0)
        e.w16(0xCA7A, 0); e.w16(0xCA7C, 0)
        t0, w0 = e.ticks(), time.time()
        n0 = len(find_type(e, 45))
        e.click(); e.wait_ticks(2)
        pick = floor_click(e)
        e.wait_ticks(30)
        tried.append(dict(pointer=ptr, pick=pick, visible=visible(e, *pick),
                          spent=e.r8(addr(sc) + 0x1E) == 1, mag_xp=e.r16(e.ctrl(0) + 0x38)))
        log('hidden click', tried[-1])
    res['hidden_clicks'] = tried
    for n, _, x, y in T[1:]:
        e.w8(addr(sc) + 0x1E, 50)
        mon = mons[n]
        h0 = hp(e, mon)
        t0, w0 = e.ticks(), time.time()
        cast(e, 0, x, y, sc)
        r = outcome(e, mon, h0, t0, w0)
        r['monster_pos'] = pos(e, mon)
        res['cmd_' + n] = r
        log('cmd', n, r)
        e.wait_ticks(20)
    return res
