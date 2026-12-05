"""M8: walk into a wandering monster without an attack order. monster7 stands idle (state 3, scan
off: +0x2A = 250, so it can't notice the party by itself) at (16.5,17.25); member 0 is sent walking
(command 0) to (19.5,17.25), straight through it. Expect: the bump calls monster_alert ($1527A): the
monster targets member 0 and goes to state 5; and $0100 is written to the *member's* +0x1C
(script 1 = walk, position 0). Logged per tick at normal speed: monster state/target and member 0's
script, position and frame."""
import os, sys, time, struct
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from testmap import Level
from _monsters import monster, Watch, party, fmt, show, walk, snap

IDS = {0x7F01: 'monster7'}
IDS_B = {0x7F02: 'monster7 B (attack order)'}


def level():
    lv = Level()
    lv.room(8, 10, 30, 24)
    lv.start = (12, 17)
    lv.add(monster('monster7', 16.5, 17.25, 0x7F01, hp=200, state=3, c28=250, scan=250, face=4))
    # phase 2: member 2 attacks an idle monster (attack order): does the alert's write cut the swing?
    lv.add(monster('monster7', 16.5, 21.75, 0x7F02, hp=250, state=3, c28=250, scan=250, face=4, defence=0xFF))
    return lv


def member(e, n=0):
    r = e.obj(n)
    x, y = struct.unpack('>HH', r[2:6])
    return (round(x / 256, 3), round(y / 256, 3), r[8], r[0x1C], r[0x1D], struct.unpack('>H', r[0x0A:0x0C])[0],
            r[0x14], r[0x15], r[0x10], r[0x11])


def run(e, log):
    show(e, IDS)
    w = Watch(e, log, list(IDS))
    w.run(20)
    e.set_warp(False)
    walk(e, 0, 19.5, 17.25)
    t0 = e.ticks()
    last = None
    rows = []
    shot_n = 0
    while e.ticks() - t0 < 120:
        m = member(e)
        if m != last:
            t = e.ticks()
            log(f't{t} member0 pos ({m[0]},{m[1]}) face{m[2]} script {m[3]}.{m[4]} frame {m[5]} '
                f'+14={m[6]:02x} +15={m[7]:02x} per={m[8]} cnt={m[9]}')
            rows.append((t,) + m)
            last = m
        w.poll()
        d = snap(e, e.find_obj(0x7F01))
        if d['state'] == 5 and shot_n < 3:
            e.shot(f'after-bump-{shot_n}.png'); shot_n += 1
        time.sleep(0.005)
    # phase 2
    show(e, IDS_B)
    wb = Watch(e, log, list(IDS_B))
    ib = e.find_obj(0x7F02)
    d = snap(e, ib)
    e.command(6, 2, d['x'], d['y'], target=ib)
    t1 = e.ticks()
    last, rows2 = None, []
    while e.ticks() - t1 < 160:
        m = member(e, 2)
        if m != last:
            t = e.ticks()
            log(f't{t} member2 pos ({m[0]},{m[1]}) face{m[2]} script {m[3]}.{m[4]} frame {m[5]} '
                f'+14={m[6]:02x} +15={m[7]:02x} per={m[8]} cnt={m[9]}')
            rows2.append((t,) + m)
            last = m
        wb.poll()
        time.sleep(0.005)
    e.set_warp(True)
    h = w.hist[0x7F01]
    t_alert = next((t for t, d in h if d and d['state'] in (5, 6, 7)), None)
    return dict(t_walk=t0, t_alert=t_alert, monster_final=fmt(h[-1][1]),
                member0_scripts=sorted({(r[4], r[5]) for r in rows})[:30], member0_final=rows[-1],
                member2_script_seq=[(r[0], r[4], r[5]) for r in rows2][:80],
                monsterB=[(t, d['state'], d['tgt'], d['hp']) for t, d in wb.hist[0x7F02] if d][:20])
