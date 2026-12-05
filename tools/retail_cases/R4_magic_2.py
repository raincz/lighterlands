"""R4_magic_2 (docs/magic.md "Needs an emulator": party-led chase onto teleporter 10698).

Code read (monsters.md, Chase): chase steering is greedy and cardinal (x first until |dx| <= $40,
then y), with no obstacle avoidance; the level-6 roamers have +0x14 = 0, so a teleporter doesn't
block them (movement.md: blocked iff +0x14 bit 4). 10698 (32.5,1.5) sits on the x = 32 line of
the three doorways (32,7), (32,12), (32,17). So a roamer chasing a member who stands north of the
teleporter on that line should walk onto it; one chasing a member off the line should not.

Level: retail level 6 as level 1 with the three swinging doors 10699-10701 replaced by coins
(R3_magic_2b, as if the party had opened them), and the room guard monster4 12253 and its shield
12254 replaced by coins (as if killed; it avoids teleporters anyway). Party start walled into
(34,58) as R3_magic_2; members 1-3 stay there, member 0 is moved (setup poke) into the scene.
Member 0's HP/FORCE are topped up every 50 ticks (setup poke) against the monster7 fireballs.

V1 (control): member 0 at (31.5,0.5), off the x = 32 line. Roamer 10806 moved to (32.5,10.5),
   facing north, state 3 (look) with its scan due. 400 ticks traced.
V2: member 0 walks (command 0) to (32.5,0.5), directly north of the teleporter. 400 ticks traced.
V3 (a chase the party leads): roamer 10807 moved to (32.5,24.5) facing north, look state; member 0
   moved to (32.5,19.5) and, once 10807 chases, walks north up the x = 32 corridor to (32.5,3.0),
   round the teleporter by (31.5,2.5) -> (31.5,0.5) -> (32.5,0.5). Traced until +0x1B changes or
   800 ticks.
    .venv/bin/python tools/retail_run.py tools/retail_cases/R4_magic_2.py --slot 21 --work DIR
"""
import os, sys, time, struct
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
import R3_magic_2b as b2
from _r3_magic import *  # noqa

COIN = retail_record('tcoin')
TELE = (32.5, 1.5)


def level():
    lv = b2.level()
    for i, r in enumerate(lv.objects):
        rid = struct.unpack('>H', r[0x26:0x28])[0]
        if rid in (12253, 12254):
            lv.objects[i] = rec(COIN, x02=struct.unpack('>H', r[2:4])[0], x04=struct.unpack('>H', r[4:6])[0],
                                x14=(0, 1), x16=0xFFFF, x26=rid, x1b=(0, 1))
    return lv


def mstate(e, rid):
    i = e.find_obj(rid)
    if i is None:
        return None
    a = addr(i)
    return dict(pos=pos(e, i), rel=e.r8(a + 0x1B), st=e.r8(a + 0x29), face=e.r8(a + 8), hp=hp(e, i),
                f14='%02x' % e.r8(a + 0x14), transit=e.r8(a + 9))


def place_member(e, x, y):
    a = addr(0)
    e.w16(a + 2, cell(x)); e.w16(a + 4, cell(y))


def place_monster(e, rid, x, y):
    i = e.find_obj(rid)
    a = addr(i)
    e.w16(a + 2, cell(x)); e.w16(a + 4, cell(y))
    e.w8(a + 8, 0)                  # facing north
    e.w8(a + 0x29, 3); e.w8(a + 0x28, 1); e.w8(a + 0x2A, 1)


def trace(e, rid, n, log, tag, stop_rel=True, every=None):
    hist, last = [], None
    t0 = e.ticks(); tt = t0
    while e.ticks() - t0 < n:
        if e.ticks() - tt >= 50:
            tt = e.ticks(); tough(e, members=[0])
        m = mstate(e, rid)
        s = (None if m is None else (m['pos'], m['rel'], m['st'], m['face'], m['transit']), pos(e, 0))
        if s != last:
            hist.append((e.ticks(),) + s); last = s
        if every:
            every(e)
        if stop_rel and m is not None and m['rel'] != 0:
            e.wait_ticks(5)
            hist.append((e.ticks(), 'after', mstate(e, rid)))
            break
        time.sleep(0.002)
    log(tag, len(hist), 'samples')
    for h in hist:
        log(' ', h)
    m = mstate(e, rid)
    near = min((max(abs(h[1][0][0] - TELE[0]), abs(h[1][0][1] - TELE[1])) for h in hist
                if len(h) > 2 and isinstance(h[1], tuple) and h[1] is not None and h[1][0] is not None),
               default=None)
    return dict(trace=hist, end=m, closest=near)


def run(e, log):
    res = {}
    tough(e)
    e.wait_ticks(5)
    if os.environ.get('R4M2_ONLY_V3'):
        return run_v3(e, log, res)
    # V1 control
    place_member(e, 31.5, 0.5)
    place_monster(e, 10806, 32.5, 10.5)
    e.wait_ticks(1)
    res['V1_start'] = mstate(e, 10806); log('V1 start', res['V1_start'])
    res['V1'] = trace(e, 10806, 400, log, 'V1')
    e.shot('V1.png')
    # V2 member 0 north of the teleporter
    ok = e.issue(lambda: e.walk(0, 32.5, 0.5), 0)
    res['V2_walk'] = ok
    res['V2'] = trace(e, 10806, 400, log, 'V2')
    res['V2_member0'] = pos(e, 0)
    e.shot('V2.png')
    return run_v3(e, log, res)


def run_v3(e, log, res):
    # V3 led chase with 10807
    place_member(e, 32.5, 19.5)
    place_monster(e, 10807, 32.5, 24.5)
    e.wait_ticks(1)
    res['V3_start'] = mstate(e, 10807); log('V3 start', res['V3_start'])
    t0 = e.ticks()
    while e.ticks() - t0 < 300 and (mstate(e, 10807) or {}).get('st') != 5:
        e.wait_ticks(1)
    res['V3_chase_tick'] = (e.ticks() - t0, mstate(e, 10807))
    log('V3 chase', res['V3_chase_tick'])
    route = [(32.5, 8.5), (32.5, 3.0), (31.5, 2.5), (31.5, 0.5), (32.5, 0.5)]
    st = dict(k=0, log=[])

    def lead(e):
        if st['k'] >= len(route):
            return
        tx, ty = route[st['k']]
        px, py = pos(e, 0)
        if abs(px - tx) < 0.2 and abs(py - ty) < 0.2:
            st['k'] += 1; st['log'].append((e.ticks(), 'reached', (tx, ty)))
            return
        if e.idle(0) and e.ticks() - st.get('last', -99) >= 4 and \
                any(e.s16(0x33960 + 16 * k) < 0 for k in range(6)):
            st['last'] = e.ticks()
            e.walk(0, tx, ty)
    res['V3'] = trace(e, 10807, 900, log, 'V3', every=lead)
    res['V3_route'] = st['log']; log('V3 route', st['log'])
    res['V3_member0'] = pos(e, 0)
    e.shot('V3.png')
    return res
