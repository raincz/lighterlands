"""M9: the melee reach probe of a big (0x80) monster facing a wall. monster4 stands centred at
(20.5,17.5); a single wall segment runs along the north edge of its cell. Member 0 stands exactly
NE of it at (21.5,16.5), so dir4_toward gives north: it faces the wall. Members 1-3 wait at the
start cell (24,13), far away. The monster is spawned already in melee (state 7) on member 0
(record set up hidden, then shown). Control: the same geometry at (30.5,17.5) without the wall.
Expect (static analysis): with the wall the probe skips member 0 and finds members 1-3 'in reach'
through a stale reach value: it swings (script 2) at nothing, no blow sound, no damage."""
import os, sys, time, struct
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from testmap import Level
from _monsters import monster, Watch, party, fmt, show, walk, snap, SFX_COUNT

IDS = {0x7F01: 'monster4 facing wall', 0x7F02: 'monster4 control'}


def level():
    lv = Level()
    lv.room(8, 8, 40, 26)
    lv.wall_n(20, 17)
    lv.start = (24, 13)
    for id_, x in ((0x7F01, 20.5), (0x7F02, 30.5)):
        lv.add(monster('monster4', x, 17.5, id_, hp=200, state=7, target=0, c28=0, face=0, dmg=0, attack=0))
    return lv


def phase(e, log, id_, mx, label):
    walk(e, 0, mx + 1, 16.5)
    e.wait_until(lambda: (party(e)[0]['x'], party(e)[0]['y']) == (mx + 1, 16.5), timeout=60)
    e.wait_ticks(10)
    log(label, 'party', party(e))
    hp0 = [p['hp'] for p in party(e)]
    s0 = e.r16(SFX_COUNT)
    show(e, [id_])
    w = Watch(e, log, [id_], keys=('face', 'state', 'tgt', 'script', 'spos', 'x', 'y', 'c28'))
    e.set_warp(False)
    shots = 0
    t0 = e.ticks()
    while e.ticks() - t0 < 150:
        w.poll()
        d = snap(e, e.find_obj(id_))
        if d['script'] == 2 and shots < 4:
            e.shot(f'{label}-swing{shots}.png'); shots += 1
        time.sleep(0.005)
    e.set_warp(True)
    h = w.hist[id_]
    i = e.find_obj(id_)
    e.w16(e.obj_addr(i), ~e.s16(e.obj_addr(i)) & 0xFFFF)        # hide it again
    return dict(swing_ticks=[t for t, d in h if d and d['script'] == 2 and d['spos'] == 0][:10],
                states=[(t, d['state'], d['tgt'], d['face'], d['script']) for t, d in h if d][:25],
                sfx_played=e.r16(SFX_COUNT) - s0, party_hp_before=hp0, party_hp_after=[p['hp'] for p in party(e)])


def run(e, log):
    return {'wall': phase(e, log, 0x7F01, 20.5, 'wall'), 'control': phase(e, log, 0x7F02, 30.5, 'control')}
