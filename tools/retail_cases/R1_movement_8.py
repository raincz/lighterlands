"""R1_movement_8: does a dying party member block monsters during its death animation?

Open room. Member 0 stands at (28.5, 17.5); member 1 at (20.5, 17.5), on the straight line between
member 0 and a harmless monster7 at (12.5, 17.5) that is chasing member 0 (state 5, target 0);
members 2 and 3 walk out of the way. When the monster is about 1.5 cells from member 1, member 1
is killed (HP +0x20 = 0, setup poke: ctrl +0x44 is only the damage display and didn't kill), and once its death
script (3) has started its tick period +0x10 is raised to $40 so the animation lasts long enough
to watch (setup poke). Logged per tick: the monster's position, state and target, member 1's type,
script and HP. Expect (code: the object scan $9966 tests only type < 0, +0x1B and the module's
solid bit): the monster's steps are blocked by the dying member, and as member 1 isn't living
(HP 0) the blocked chase step makes it give up (state 3), not target member 1. After the death
event (type $FFFF) it walks through. Control first: the same approach to a living member 1.

Result (2026-12-05, slot 17, checks/R1-movement/c8): control: blocked at x 20.0 by living member 1,
targeted it, melee. Dying (HP 0 at t+207, script 3 from t+208): the monster walked on to x 20.0
($80 from member 1's centre), was blocked (t+241: state 3, target unchanged), re-scanned onto
members 2/3 and was blocked again on each try while member 1 stayed type 0; member 1 became type
-1 at t+729. (c8-guru: an earlier version forced state 5 over the monster's melee script 2 and the
machine crashed with Guru #0000000B: an artefact of the poke.)"""
import os, sys, struct, time
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from testmap import Level, retail_record
from _monsters import monster, show, snap, fmt

M = (12.5, 17.5)


def level():
    lv = Level()
    lv.room(6, 8, 34, 26)
    lv.start = (28, 17)
    lv.add(monster('monster7', *M, 0x7F01, hp=30000, state=3, target=0, c28=250, scan=250, face=2,
                   attack=0, dmg=0, period=1))
    return lv


def member1(e):
    r = e.obj(1)
    return (struct.unpack('>h', r[:2])[0], r[0x1C], r[0x1D], struct.unpack('>H', r[0x20:0x22])[0],
            struct.unpack('>H', r[2:4])[0] / 256, struct.unpack('>H', r[4:6])[0] / 256, r[0x10])


def approach(e, log, i, a, label, kill, n=700):
    e.w16(a + 2, int(M[0] * 256)); e.w16(a + 4, int(M[1] * 256))
    e.w8(a + 0x2B, 0); e.w8(a + 0x29, 5); e.w8(a + 0x2A, 250); e.w8(a + 0x28, 250)
    e.w16(a + 0x1C, 0x0100)          # script 1.0: a chase with the stale melee script 2 crashed the game (c8-guru)
    t0 = e.ticks()
    rows, last, killed, slowed = [], None, None, None
    while e.ticks() - t0 < n:
        d = snap(e, i)
        m1 = member1(e)
        if kill and killed is None and d['x'] >= int(19.0 * 256):
            e.w16(e.obj_addr(1) + 0x20, 0)
            killed = e.ticks() - t0
            log(f'{label} t+{killed} member 1 HP set to 0')
        if kill and slowed is None and m1[1] == 3:
            e.w8(e.obj_addr(1) + 0x10, 0x40)
            slowed = e.ticks() - t0
            log(f'{label} t+{slowed} death script running: period -> $40')
        st = (d['x'], d['y'], d['state'], d['tgt']) + m1
        if st != last:
            rows.append((e.ticks() - t0,) + st)
            log(f'{label} t+{e.ticks() - t0} monster ({d["x"] / 256:.3f},{d["y"] / 256:.3f}) state {d["state"]} tgt {d["tgt"]} | '
                f'member1 type {m1[0]} script {m1[1]}.{m1[2]} hp {m1[3]} at ({m1[4]},{m1[5]}) per {m1[6]}')
            last = st
        if not kill and d['state'] == 7:
            break
        if kill and m1[0] == -1 and d['x'] > int(21.5 * 256):
            break
        time.sleep(0.003)
    xs = [r[1] for r in rows]
    return dict(killed=killed, slowed=slowed, max_monster_x=max(xs) / 256,
                states=sorted({r[3] for r in rows}), targets=sorted({r[4] for r in rows}),
                member1_types=sorted({r[5] for r in rows}), last=rows[-1])


def run(e, log):
    show(e, {0x7F01: ''})
    i = e.find_obj(0x7F01)
    a = e.obj_addr(i)
    e.walk(2, 24.5, 10.5); e.walk(3, 25.5, 10.5)
    e.walk(1, 20.5, 17.5)
    e.wait_ticks(80)
    log('party', [(e.pos(m)) for m in range(4)])
    e.set_warp(False)
    res = {'control_living': approach(e, log, i, a, 'living', kill=False, n=500)}
    log(res)
    e.set_warp(True)
    e.w16(e.ctrl(1) + 0x44, 0); e.w16(e.obj_addr(1) + 0x20, e.r16(e.obj_addr(1) + 0x20) or 20)
    e.walk(1, 20.5, 17.5); e.wait_ticks(40)
    e.set_warp(False)
    res['dying'] = approach(e, log, i, a, 'dying', kill=True, n=1200)
    e.shot('r1m8-end.png')
    return res
