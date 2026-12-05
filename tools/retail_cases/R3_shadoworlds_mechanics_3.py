"""R3-3: how long after hatching does a pod alien first engage an idle party, and by what trigger?
Env R3M_SCEN=room: R2-4's setup (battery 11240 to the leader, party in file 05's pod room at (27.5, 25.5),
lamp on, beam poked onto pod 11101's cell (28, 23) until the alien spawns, then back on the leader's
cell). Env R3M_SCEN=door: party in the corridor at (27.5, 19.5); lever 10628 used through the use queue
(its gates open door 10598 and show the strips that light the pod room, so the pods hatch); party idle.
Env R3M_DELAY: extra idle ticks before the hatch, to vary the RNG stream. Party HP held >= 150.
Every type-58 alien is polled (warp on, tight loop): spawn tick, the first tick it is seen in state
5-8 with the previously polled state, +0x2A (a scan reloads it to 4 just before it looks, $177C2;
a walk bump leaves it high), +0x28, its target +0x2B, and the first party HP drop with the objects
within 1.5 cells."""
import os, time, struct
from _shadoworlds import give, make_leader
from _r3_shadoworlds_mechanics import hp, near
from R1_shadoworlds_mechanics_3 import lamp_on, aim, BAT, PODS

SCEN = os.environ.get('R3M_SCEN', 'room')
DELAY = int(os.environ.get('R3M_DELAY', '0'))
N = int(os.environ.get('R3M_NTICKS', '3500'))


def keep(e):
    for m in range(4):
        if 0 < hp(e, m) < 150:
            e.w16(e.obj_addr(m) + 0x20, 250)


def aliens(e):
    out = {}
    for i, r in e.all_objs():
        if struct.unpack('>h', r[:2])[0] == 58:
            out[i] = r
    return out


def run(e, log):
    L = e.leader()
    if SCEN == 'room':
        give(e, L, e.find_obj(BAT), 2)
        e.goto(4, 27.5, 25.5, log=log)
    else:
        e.goto(4, 27.5, 19.5, log=log)
    e.wait_ticks(20)
    if SCEN == 'room':
        make_leader(e, L, log); L = e.leader()
    for m in range(4):
        e.w16(e.obj_addr(m) + 0x20, 250)
    if DELAY:
        T = e.ticks()
        while e.ticks() - T < DELAY:
            keep(e); time.sleep(0.01)
    T0 = e.ticks()
    if SCEN == 'room':
        log('lamp', lamp_on(e, L, log))
        e.wait_ticks(4); aim(e, L, 28, 23)
    else:
        e.use(e.find_obj(10628))
    info = {}; first_hit = None; first_alien_hit = None; aimed_back = SCEN != 'room'
    last_st = {}
    while e.ticks() - T0 < N:
        t = e.ticks() - T0
        al = aliens(e)
        for i, r in al.items():
            st = r[0x29]
            if i not in info and r[2:6] == b'\0' * 4:
                continue
            if i not in info:
                info[i] = dict(spawn=t, pos=tuple(round(v, 2) for v in e.pos(i)), engaged=None)
                log(f't{t} alien {i} spawned at {info[i]["pos"]} rec {r.hex()}')
                if not aimed_back:
                    lx, ly = (int(v) for v in e.pos(L)); aim(e, L, lx, ly); aimed_back = True
            if st == 7 and info[i].get('melee') is None and info[i]['engaged'] is not None:
                info[i]['melee'] = t - info[i]['spawn']
                log(f't{t} alien {i} in melee, {info[i]["melee"]} after spawn, target {r[0x2B]}')
            if st >= 5 and info[i]['engaged'] is None:
                info[i]['engaged'] = dict(t=t, after_spawn=t - info[i]['spawn'], prev=last_st.get(i), state=st,
                                          a2a=r[0x2A], a28=r[0x28], tgt=r[0x2B],
                                          pos=tuple(round(v, 2) for v in e.pos(i)),
                                          tgt_pos=tuple(round(v, 2) for v in e.pos(r[0x2B])))
                log(f't{t} alien {i} engaged: {info[i]["engaged"]}')
            last_st[i] = st
        hs = [hp(e, m) for m in range(4)]
        if first_alien_hit is None and any(h < 250 for h in hs):
            for m in range(4):
                if hs[m] < 250:
                    x, y = e.pos(m)
                    nb = [n for n in near(e, x, y, 1.5) if n['t'] == 58 and n['st'] == 7]
                    if nb:
                        first_alien_hit = dict(t=t, m=m, alien=nb[0]['i'], after_spawn=t - info.get(nb[0]['i'], {}).get('spawn', 0))
                        log(f't{t} first hit by an alien {first_alien_hit}')
        if first_hit is None and any(h < 250 for h in hs):
            m = min(range(4), key=lambda k: hs[k])
            x, y = e.pos(m)
            first_hit = dict(t=t, m=m, hp=hs[m], near=[(n['t'], n['id'], n['i'], n['d'], n['st']) for n in near(e, x, y, 1.5)])
            log(f't{t} first party HP drop {first_hit}')
        for m in range(4):
            if 0 < hs[m] < 250:
                e.w16(e.obj_addr(m) + 0x20, 250)
        if first_alien_hit and info and all(v.get('melee') is not None for v in info.values()):
            break
    e.shot('r3-3-end.png')
    return dict(scen=SCEN, delay=DELAY, aliens=info, first_hit=first_hit, first_alien_hit=first_alien_hit, ticks=e.ticks() - T0,
                final={i: (r[0x29], r[0x2A], tuple(round(v, 2) for v in e.pos(i))) for i, r in aliens(e).items()})
