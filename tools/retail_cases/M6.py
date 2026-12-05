"""M6: kill a frozen monster. monster7 (HP 1, defence 0, harmless, idle) stands next to the party.
Setup poke: +0x11 = 200, exactly what the freeze projectile's area callback ($1451E) does (adds its
power to +0x11). Then member 0 attacks it bare-handed (command 6, the UI's attack command) until its
HP is 0. Expect: it keeps standing (no tick: no death state, no death script) until +0x11 runs out,
then dies (state 4, script 3) and its record is freed."""
import os, sys, time, struct
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from testmap import Level, cell
from _monsters import monster, Watch, party, fmt, show, snap

IDS = {0x7F01: 'monster7'}
FREEZE = 200


def level():
    lv = Level()
    lv.room(8, 10, 30, 24)
    lv.start = (12, 17)
    lv.add(monster('monster7', 13.5, 17.25, 0x7F01, hp=1, state=3, c28=250, scan=250, face=6))
    return lv


def run(e, log):
    show(e, IDS)
    i = e.find_obj(0x7F01)
    a = e.obj_addr(i)
    w = Watch(e, log, list(IDS), keys=('x', 'y', 'face', 'state', 'tgt', 'script', 'spos', 'hp', 'type', 'cnt'))
    w.run(20)
    e.set_warp(False)
    e.w8(a + 0x11, FREEZE)
    t_freeze = e.ticks()
    log(f't{t_freeze} frozen: +0x11 = {FREEZE}')
    t_dead = None
    t_cmd = 0
    while e.ticks() - t_freeze < FREEZE + 150:
        d = snap(e, i)
        if d['hp'] and e.ticks() - t_cmd > 25:
            e.command(6, 0, d['x'], d['y'], target=i)
            t_cmd = e.ticks()
        if d['hp'] == 0 and t_dead is None:
            t_dead = e.ticks(); log(f't{t_dead} HP 0 (cnt {d["cnt"]})')
            e.shot('hp0.png')
        if t_dead and e.ticks() - t_dead == 40:
            e.shot('hp0-plus40.png')
        w.poll()
        time.sleep(0.01)
    e.set_warp(True)
    h = w.hist[0x7F01]
    first_dying = next((t for t, d in h if d and d['state'] == 4), None)
    freed = next((t for t, d in h if d is None), None)
    return dict(t_freeze=t_freeze, t_hp0=t_dead, t_state4=first_dying, t_freed=freed,
                expected_thaw=t_freeze + FREEZE, party0_hp=party(e)[0]['hp'], final=fmt(h[-1][1]))
