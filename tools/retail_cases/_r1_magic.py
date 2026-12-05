"""Helpers for the R1 magic round (docs/magic.md open questions). Builds on _magic.py.

vis_grid()  map flags bit 7 (visible, set by visibility_flood $C3A4) for a cell rectangle.
light_grid() map flags bits 0-1 (light).
dungeon()   makes the replacement level use palette 0 (llist +36/+38), so light_reset gives every
            cell light 0 as in a dungeon (party.md, light_reset).
"""
import os, sys, time, struct
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from _magic import *  # noqa

MAP_FLAGS = 0x34B4C
UI = 0xDCFA
TICKS = 0x358CA
PALETTE = 0x3381C
LIGHT_DIRTY = 0x33070
T_FIREB, T_MINE, T_FREEZE, T_WATERB, T_LIGHTIN, T_PCLOUD = 17, 42, 43, 44, 45, 46


def dungeon(lv):
    struct.pack_into('>HH', lv.llist, 36, 0, 0)
    return lv


def flags(e):
    return e.rd(e.r32(MAP_FLAGS), 64 * 34)


def vis_plane(e):
    """map_slots (= map flags + plane size $34B58); bit 7 = visible (visibility_flood $C3FE,
    tested by the click at $AD80). Note: amiga_emu.map_cell() reads the flags plane instead."""
    off = e.r16(0x34B58)
    return e.rd(e.r32(MAP_FLAGS) + off, off)


def visible(e, x, y):
    return bool(vis_plane(e)[int(y) * 64 + int(x)] & 0x80)


def vis_grid(e, x0, y0, x1, y1):
    d = vis_plane(e)
    return [[(d[y * 64 + x] >> 7) & 1 for x in range(x0, x1 + 1)] for y in range(y0, y1 + 1)]


def light_grid(e, x0, y0, x1, y1):
    d = flags(e)
    return [[d[y * 64 + x] & 3 for x in range(x0, x1 + 1)] for y in range(y0, y1 + 1)]


def gstr(g, chars='.#'):
    return [''.join(chars[v] if v < len(chars) else '?' for v in row) for row in g]


def count(g, v=1):
    return sum(r.count(v) for r in g)


def extent(e, x0, y0, x1, y1):
    """visible cells: count and bounding box"""
    g = vis_grid(e, x0, y0, x1, y1)
    cells = [(x0 + i, y0 + j) for j, r in enumerate(g) for i, v in enumerate(r) if v]
    if not cells:
        return dict(n=0)
    xs, ys = [c[0] for c in cells], [c[1] for c in cells]
    return dict(n=len(cells), x=(min(xs), max(xs)), y=(min(ys), max(ys)))


def wait_type(e, t, n0=0, limit=80, poll=0.001):
    """poll until an object of type t (shown) exists beyond n0 of them; return ticks or None"""
    t0 = e.ticks()
    while e.ticks() - t0 < limit:
        if len([i for i in find_type(e, t) if typ(e, i) == t]) > n0:
            return e.ticks()
        time.sleep(poll)
    return None
