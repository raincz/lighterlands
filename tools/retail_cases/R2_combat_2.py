"""R2 combat 2: the cut weapon swing's repeat interval depends on the direction from the member to
its (cell-masked) walk target. Hypothesis from the listing: the swing script sets facing +0x08 = 7
(op $83 7); a cut swing never runs the end event that restores the facing, so the walk tick
($1036E-$10394) first turns 45 degrees per member tick from 7 toward
dir = ((atan256(target&$FFE0 - pos) + $40) & $E0) >> 5, then steps (blocked -> arrive -> swing).
gap = 11 (wind-up) + 2 * (turns + 1) at tick period 1: turns 0..4 -> 13, 15, 17, 19, 21.
One monster4 (0x80) at (0x1080, 0x1480) whose territory is a far-away cell (every blow is cut).
R2C2_FISTS=1 runs the same variants bare-handed (punch).
For each variant the idle member is placed (setup poke) at a chosen offset and ordered to attack."""
import os, sys, importlib
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from testmap import Level, retail_record
from _combat import monster, MONSTER4, pos
_h = importlib.import_module('_r2_combat')

WARP = False
FISTS = os.environ.get('R2C2_FISTS') == '1'   # bare hands: punch script $12 (blow 3 ticks in)
MX, MY = 0x1080, 0x1480
# name: (member x, y, predicted target dir, predicted gap)
VARIANTS = {
    'W':       (MX + 0xC0, MY,        6, 15),
    'W_n':     (MX + 0xC0, MY + 0x20, 6, 15),   # target 0x20 north of due west
    'W_s':     (MX + 0xC0, MY - 0x20, 5, 17),   # target 0x20 south of due west -> SW
    'E':       (MX - 0xC0, MY,        2, 19),
    'E_s':     (MX - 0xC0, MY - 0x20, 2, 19),   # target south of due east -> still E
    'E_n':     (MX - 0xC0, MY + 0x20, 1, 17),   # target north of due east -> NE
    'S':       (MX, MY - 0xC0,        4, 19),
    'S_w':     (MX + 0x20, MY - 0xC0, 4, 19),   # target west of due south -> S
    'S_e':     (MX - 0x20, MY - 0xC0, 3, 21),   # target east of due south -> SE
    'N':       (MX, MY + 0xC0,        0, 15),
    'N_w':     (MX + 0x20, MY + 0xC0, 7, 13),   # target west of due north -> NW
}


def level():
    lv = Level()
    lv.room(8, 10, 26, 24)
    lv.start = (12, 13)
    lv.add(monster(MONSTER4, 16.5, 20.5, 30000, 0x7F01, box=(40, 30, 1, 1)))
    lv.add(retail_record('tsword', nth=0), 10.5, 12.5, x26=0x7F10, x14=(0, 1), x15=(0, 1),
           x1e=(99, 1), x1f=(99, 1))
    return lv


def run(e, log):
    mi = e.find_obj(0x7F01)
    if not FISTS:
        e.give(0, e.find_obj(0x7F10), 0)
    a = e.obj_addr(0)
    e.w8(a + 0x24, 40)
    e.w16(a + 0x20, 300)
    log('monster', [hex(v) for v in pos(e, mi)])
    res = {}
    for name, (x, y, pdir, pgap) in VARIANTS.items():
        e.issue(lambda: e.walk(0, 0x0C80, 0x0D80), 0)     # leave the fight, go idle
        e.wait_ticks(10)
        e.wait_until(lambda: e.r16(a + 0x1C) == 0 and not (e.r8(a + 0x14) & 2), timeout=60)
        e.w16(a + 2, x); e.w16(a + 4, y)                    # setup poke: stand beside the monster
        e.wait_ticks(2)
        mx, my = pos(e, mi)
        e.command(6, 0, mx, my, mi)
        rows = _h.trace(e, 0, mi, 140)
        bl = _h.blows(rows)
        gaps = [b['gap'] for b in bl if 'gap' in b]
        walk = [[(w[2]) for w in b['walk']] for b in bl[:-1]]
        res[name] = {'pred_dir': pdir, 'pred_gap': pgap, 'gaps': gaps, 'walk_fac': walk[:3],
                     'member': [hex(v) for v in pos(e, 0)], 'monster': [hex(v) for v in pos(e, mi)],
                     'blows': len(bl)}
        log(name, res[name])
        for s in _h.fmt(rows, 60):
            log('  ', s)
    e.shot('r2c2_fists.png' if FISTS else 'r2c2.png')
    return res
