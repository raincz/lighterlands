"""Helpers for the round-2 monsters.md checks (R2_monsters_*).

place(e, idx, **fields)  rewrites a live monster's AI fields atomically enough for a trial: the
                         record's tick countdown +0x11 is set to 255 first (the object loop then only
                         decrements it), the fields are written, and +0x11 is set to 0 last, so the
                         next AI tick sees the complete new state.
"""
import struct, time
from testmap import cell
from _monsters import snap, fmt, STATES

OFF = dict(x=(0x02, 2), y=(0x04, 2), f07=(0x07, 1), face=(0x08, 1), per=(0x10, 1), script=(0x1C, 2),
           hp=(0x20, 2), c28=(0x28, 1), state=(0x29, 1), scan=(0x2A, 1), tgt=(0x2B, 1), hp2e=(0x2E, 1),
           cool=(0x2F, 1), type=(0x00, 2))


def place(e, idx, **f):
    a = e.obj_addr(idx)
    e.w8(a + 0x11, 255)
    for k, v in f.items():
        o, n = OFF[k]
        if k in ('x', 'y') and isinstance(v, float):
            v = cell(v)
        (e.w16 if n == 2 else e.w8)(a + o, v)
    e.w8(a + 0x11, 0)


def hide(e, idx):
    a = e.obj_addr(idx)
    t = e.s16(a)
    if t >= 0:
        e.w16(a, ~t)


def unhide(e, idx):
    a = e.obj_addr(idx)
    t = e.s16(a)
    if t < 0:
        e.w16(a, ~t)


def party_refresh(e, hp=None, force=70):
    """put party HP back (to `hp` per member, a list) and FORCE (ctrl +0x52), clear pending damage"""
    for m in range(4):
        if hp:
            e.w16(e.obj_addr(m) + 0x20, hp[m])
        e.w8(e.ctrl(m) + 0x52, force)
