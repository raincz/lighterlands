"""C1: attack a monster that hasn't noticed the party. monster_alert ($1527A) writes $0100 into the
MEMBER's script (+0x1C) unless the monster is already in melee (state 7): does that cut the first
swing short?
Phase A: idle monster4 A (state 3, scan counter 255, attack 0, damage class 0, whole-level
territory). Member 0 takes a sword (real take command) and attacks it (real cmd 6).
Phase B: monster4 B whose territory is a far-away cell, so it can never take the member as a
target (alert -> state 5 -> target invalid -> state 3, never 7): every blow should be cut.
Traced every game tick at normal speed (member script +0x1C, monster state +0x29, HP, XP)."""
import os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from testmap import Level, retail_record
from _combat import monster, MONSTER4, Tracer, member_fields, obj_fields, take, hand, pos


def level():
    lv = Level()
    lv.room(8, 10, 26, 24)
    lv.start = (12, 17)
    lv.add(monster(MONSTER4, 16.5, 14.5, 250, 0x7F01))
    lv.add(monster(MONSTER4, 16.5, 20.5, 250, 0x7F02, box=(40, 30, 1, 1)))
    lv.add(retail_record('tsword', nth=0), 13.5, 17.5, x26=0x7F03, x14=(0, 1), x15=(0, 1),
           x1e=(99, 1), x1f=(99, 1))
    return lv


def blows(rows, mon):
    """summarise each swing: start tick, blow tick (XP +20), whether it reached its end (scr 0)"""
    out = []
    for t, ch in rows:
        s = ch.get('m0.scr')
        if s is not None:
            out.append((t, f'{s:#06x}', ch.get(f'{mon}.st'), ch.get(f'{mon}.hp')))
    return out


def phase(e, log, mi, name, n):
    tr = Tracer(e, log, member_fields(e, 0, [('xp', 0x36, 2)]) +
                obj_fields(e, mi, name, [('st', 0x29, 1), ('hp', 0x20, 2), ('scr', 0x1C, 2),
                                          ('x', 2, 2), ('y', 4, 2)]))
    tr.poll()
    mx, my = pos(e, mi)
    log(f't{e.ticks()} attack command on {name}')
    e.command(6, 0, mx, my, mi)
    tr.run(n)
    return tr


def run(e, log):
    ai = e.find_obj(0x7F01); bi = e.find_obj(0x7F02); si = e.find_obj(0x7F03)
    log(f'A {ai} B {bi} sword {si}, leader {e.r16(0x358DE)}')
    ok = take(e, 0, si, log)
    e.set_warp(False)
    e.wait_ticks(10)
    log('--- phase A')
    phase(e, log, ai, 'A', 200)
    e.shot('c1_phaseA.png')
    e.w16(e.obj_addr(ai) + 0x20, 0)          # end phase A: kill A (setup poke)
    e.command(0, 0, 0xC80, 0x1180)           # walk back
    e.wait_ticks(60)
    log('--- phase B')
    phase(e, log, bi, 'B', 220)
    e.shot('c1_phaseB.png')
    return {'took_sword': ok}
