"""R1-sound 2: do footsteps silence sliding doors in normal walking?

Footsteps ON (the default). Two plates at (10.5,20.5) and (11.5,20.5) on the leader's path; each
fires four gates (x22, x24, x1e, x12) with delays 1..8 (8d+1 event passes), each opening its own
sliding door (retail tsdoor 11074) in a row at y 8.5, far from the path. The leader walks east
along y 20.5 to x 58, then back and forth along y 22.5 (re-issued whenever idle) until all eight
door sounds are due. Every request is logged (_r1_sound.watch) with the set of doors whose record
changed since the previous request; a door request is effect 0, the only one the repeat filter
drops, so 'played 0' marks a dropped door sound. Footstep cadence comes from the same log.
Run at normal speed (warp off) while observing."""
import os, sys, time, struct
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from testmap import Level, retail_record, cell
import _r1_sound as rs

P1, P2 = 0x7C01, 0x7C02
DOORS = [0x7C10 + k for k in range(8)]
FRAMES = 0x32F9E              # word, ++ per frame interrupt ($C6EC)


def level():
    lv = Level()
    lv.room(4, 4, 60, 30)
    lv.start = (7, 20)
    plate = retail_record(id=10293)
    door = retail_record(id=11074)
    outs = []
    for k, did in enumerate(DOORS):
        src = P1 if k < 4 else P2
        outs.append(lv.gate([(src, 0)], did, 4, delay=k + 1))
        lv.add(door, 12.0 + 4 * k, 8.5, x26=did)
    for j, (pid, x) in enumerate(((P1, 10.5), (P2, 11.5))):
        o = outs[4 * j:4 * j + 4]
        lv.add(plate, x, 20.5, x26=pid, x22=o[0], x24=o[1], x1e=o[2], x12=o[3])
    return lv


def run(e, log):
    L = e.r16(rs.pb.LEADER)
    log('leader', L, 'footsteps', hex(e.r8(rs.FOOTSTEPS)))
    rs.pb.panel_button(e, L, 2); time.sleep(0.3)
    didx = [e.find_obj(d) for d in DOORS]
    before = [e.obj(i) for i in didx]

    e.set_warp(False); time.sleep(0.5)
    # short hops (a walk point must be near the leader): east along y 20.5 over both plates to
    # x 40, then back and forth between x 8 and 40 along y 22.5
    t0 = e.ticks()
    evs = []
    pos_log = []
    row, dirn = 20.5, 1
    tgt = None; last = None; still = 0
    while e.ticks() - t0 < 300:
        evs += rs.watch(e, 0.2, None, '', extra=lambda: (e.pos(L), e.ticks(), e.r16(FRAMES)))
        x, y = e.pos(L)
        pos_log.append((e.ticks(), (x, y)))
        still = still + 1 if (x, y) == last else 0
        last = (x, y)
        if tgt is None or abs(x - tgt[0]) + abs(y - tgt[1]) < 0.5 or still >= 3:
            if x > 39: dirn, row = -1, 22.5
            elif x < 9 and row == 22.5: dirn = 1
            tgt = (min(40.5, max(8.5, x + 2.5 * dirn)), row)
            e.walk(L, *tgt); still = 0
    e.set_warp(True)
    for ev in evs:
        log(ev)
    after = [e.obj(i) for i in didx]
    for k in range(8):
        log('door', k, before[k].hex(), after[k].hex())
    return dict(n_requests=len(evs), gaps=[(ev['tick'], ev['frames_since_prev'], ev['played']) for ev in evs],
                dropped=[ev['tick'] for ev in evs if ev['played'] == 0], positions=pos_log[::8])
