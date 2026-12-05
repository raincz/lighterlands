"""R1_magic_1: aiming range in the dark (docs/magic.md "Aiming range in the dark").

Level: a walled field x 4..40, y 4..30, palette index 0 (llist +36/+38 = 0: a dungeon for
light_reset, every cell light 0). Party starts at (20,17). Member 0 (leader) gets magic level 4
(setup poke) and a LIGHTENING scroll, a LIGHT scroll and a lit wall torch (retail 11644) taken off
the north wall of cell (20,12) by a real take command.
Phases: (a) dark, nothing lit: light bits + visibility bits; real UI clicks (cursor mode 6, as
panel button 3 selects) with LIGHTENING on dark visible cells at distance 3, 5, 6 and on a cell
just outside the visible set. (b) LIGHT cast on the leader (level 4: intensity $40): grids again.
(c) LIGHT expired by poke (ctrl +0x6C = 1), lit torch in hand: grids again."""
import os, sys, time
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from _r1_magic import *  # noqa

TORCH = 0x7E10


def level():
    lv = Level()
    lv.room(4, 4, 40, 30)
    lv.start = (20, 17)
    dungeon(lv)
    lv.add(scroll(9, 0x7F01), 6.5, 6.5)
    lv.add(scroll(1, 0x7F02), 6.5, 7.5)
    lv.add(retail_record(id=11644), 20.5, 12.0, x26=TORCH)
    return lv


BOX = (6, 5, 38, 29)


def snapshot(e, log, name):
    lg = light_grid(e, *BOX)
    vg = vis_grid(e, *BOX)
    r = dict(leader=pos(e, 0), lit_cells=count(lg, 1) + count(lg, 2), bright=count(lg, 2),
             visible=extent(e, *BOX), palette=e.r16(PALETTE))
    log(name, r)
    log('\n'.join(gstr(vg)))
    log('\n'.join(gstr(lg, '.:#')))
    r['vis_grid'] = gstr(vg)
    return r


def ui_lightning(e, log, sc, x, y):
    e.w8(addr(sc) + 0x1E, 50)
    e.set_mode(6)
    e.w16(0xCA7A, 0); e.w16(0xCA7C, 0)
    n0 = len(find_type(e, T_LIGHTIN))
    ok = e.click_map(x, y)
    e.wait_ticks(2)
    pick = floor_click(e)
    seen = wait_type(e, T_LIGHTIN, n0, limit=40)
    r = dict(target=(x, y), pointer_ok=ok, pick=pick, visible=visible(e, *pick),
             light=e.map_cell(int(pick[0]), int(pick[1])) & 3, cast=seen is not None,
             spent=e.r8(addr(sc) + 0x1E) == 1)
    log('click', r)
    e.wait_ticks(40)
    return r


def run(e, log):
    e.wait_ticks(5)
    tough(e)
    set_magic(e, 0, 4)
    res = {}
    res['a_dark'] = snapshot(e, log, 'a dark')
    e.shot('a_dark.png')
    sc = e.find_obj(0x7F01)
    give(e, 0, sc)
    lx, ly = pos(e, 0)
    cx, cy = int(lx), int(ly)
    vis = vis_grid(e, *BOX)
    # cells on the east row: last visible and first invisible
    row = [x for x in range(BOX[0], BOX[2] + 1) if vis[cy - BOX[1]][x - BOX[0]]]
    far = max(row)
    clicks = []
    for d in (3, 5):
        clicks.append(ui_lightning(e, log, sc, cx + d + 0.5, cy + 0.5))
    clicks.append(ui_lightning(e, log, sc, far + 0.5, cy + 0.5))
    clicks.append(ui_lightning(e, log, sc, far + 1.5, cy + 0.5))
    res['a_clicks'] = clicks
    res['a_row_visible_x'] = (min(row), max(row))
    # (b) LIGHT on the leader
    ls = e.find_obj(0x7F02)
    give(e, 0, ls)
    e.issue(lambda: e.cast(0, ls, lx, ly, target=0), 0)
    e.wait_ticks(40)
    res['b_light'] = snapshot(e, log, 'b LIGHT L4')
    res['b_light']['light_ctrl_6c'] = e.r16(e.ctrl(0) + 0x6C)
    e.shot('b_light.png')
    # (c) torch only
    e.w16(e.ctrl(0) + 0x6C, 1)
    e.wait_ticks(60)
    t = e.find_obj(TORCH)
    e.command(1, 0, cell(20.5), cell(12.25), t, 2)
    e.wait_until(lambda: e.hand(0) == t, timeout=60)
    e.w8(addr(t) + 0x15, e.r8(addr(t) + 0x15) | 0x40)     # setup: relight (the take put it out)
    e.w16(LIGHT_DIRTY, 1)
    t1 = time.time()
    while pos(e, 0) != (lx, ly) and time.time() - t1 < 60:
        if not (e.r8(addr(0) + 0x14) & 2):
            e.walk(0, lx, ly)
        time.sleep(0.3)
    e.wait_ticks(10)
    e.w16(LIGHT_DIRTY, 1)
    e.wait_ticks(3)
    res['c_torch'] = snapshot(e, log, 'c torch')
    res['c_torch']['torch'] = dict(lit=bool(e.r8(addr(t) + 0x15) & 0x40), light=e.r8(addr(t) + 0x23))
    e.shot('c_torch.png')
    same = res['a_dark']['vis_grid'] == res['b_light']['vis_grid'] == res['c_torch']['vis_grid'] \
        and res['a_dark']['leader'] == res['c_torch']['leader']
    res['visibility_same_in_all'] = same
    log('same visibility in all three:', same)
    return res
