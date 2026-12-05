"""R1-7: the W4b run that died, replayed: the charged battery 11240 is given to the leader on level
11, the party moved to file 05's corridor at (27.5, 19.5) (goto), the battery's holder made leader,
the lamp switched on for real (button held on the panel head), then the beam target ctrl +0xA6 is
poked onto pod 11101's cell (28, 23) south of the closed door 10598 (as W4b's pointer probe did).
No HP is held. Every party HP change is logged with the objects within 3 cells; the pod, any
type-58 alien and the door every 50 ticks; 2500 ticks or the wipe."""
import struct
from _shadoworlds import give, make_leader
from _r1_shadoworlds_mechanics import hp, near, hp_watch, MONS
from R1_shadoworlds_mechanics_3 import lamp_on, aim, BAT


def run(e, log):
    L = e.leader()
    give(e, L, e.find_obj(BAT), 2)
    e.goto(4, 27.5, 19.5, log=log)
    e.wait_ticks(20)
    make_leader(e, L, log)
    L = e.leader()
    e.wait_until(lambda: e.find_obj(11101) is not None, timeout=120, poll=0.2)
    log('lamp', lamp_on(e, L, log), 'HP', [hp(e, m) for m in range(4)])
    aim(e, L, 28, 23)
    pod, door = e.find_obj(11101), e.find_obj(10598)
    st = []

    def tick(t):
        if t // 50 > len(st):
            al = [(k, tuple(round(v, 2) for v in e.pos(k)), struct.unpack('>H', rr[0x20:0x22])[0], rr[0x29])
                  for k, rr in e.all_objs() if struct.unpack('>h', rr[:2])[0] == 58]
            st.append((t, e.obj(pod)[0x0B], e.obj(pod)[0x2A], e.obj(door)[0x0A:0x0C].hex(), al,
                       [hp(e, m) for m in range(4)]))
            log('  ', st[-1])
            if len(st) % 6 == 1:
                e.shot(f'c7-{len(st)}.png')

    ev = hp_watch(e, log, 2500, keep=None, rad=3.0, on_tick=tick, maxlog=200)
    e.shot('c7-end.png')
    return dict(events=len(ev), final_hp=[hp(e, m) for m in range(4)], status=st[-5:])
