"""Helpers for the R3 magic round (docs/magic.md "Needs an emulator"). Builds on _r1_magic / _magic.

carried_key()  a retail tkey record (10540, carried by a level-6 monster7 in the data) as a
               monster-carried item: +0x14 bit 0 set, at the carrier's position, own id.
carrier()      a penned monster that carries item id `item` (+0x16), +0x18 = 0 (stale cache: the
               game rescans by id, $FCD4 / $113CC).
ostate()       compact record state: type, pos, rel level +0x1B, HP, state +0x29, script +0x1C, +0x14.
walk_all()     the four members walk to a point one after the other (real walk commands); returns
               the tick the level number changed (or None).
"""
import os, sys, time, struct
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from _r1_magic import *  # noqa
from testmap import retail_record, rec, cell

CUR_LEVEL = 0x358DA
KEY = retail_record(id=10540)


def carried_key(x, y, id_, holder):
    return rec(KEY, x02=cell(x), x04=cell(y), x14=(1, 1), x16=holder, x26=id_, x1b=(0, 1))


def carrier(tpl, x, y, hp_, id_, item, **f):
    return rec(penned(tpl, x, y, hp_, id_), x16=item, x18=0, **f)


def ostate(e, i):
    if i is None:
        return None
    a = addr(i)
    return dict(i=i, t=typ(e, i), pos=pos(e, i), rel=e.r8(a + 0x1B), hp=hp(e, i), st=e.r8(a + 0x29),
                scr='%04x' % e.r16(a + 0x1C), f14='%02x' % e.r8(a + 0x14), id='%04x' % e.r16(a + 0x26))


def by_id(e, ids):
    return {k: ostate(e, e.find_obj(v)) for k, v in ids.items()}


def level_no(e):
    return e.r16(CUR_LEVEL) + 1


def walk_all(e, x, y, log=print, limit=200):
    lv0 = e.r16(CUR_LEVEL)
    for m in range(4):
        if e.r16(CUR_LEVEL) != lv0:
            break
        e.issue(lambda m=m: e.walk(m, x, y), m)
    t0 = e.ticks()
    while e.ticks() - t0 < limit:
        if e.r16(CUR_LEVEL) != lv0:
            return e.ticks()
        time.sleep(0.003)
    return None
