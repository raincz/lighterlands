"""R1-5 (interactive setup): as R1-3's setup (battery to leader, party in file 05's pod room at
(27.5, 25.5), lamp switched on for real), then returns; the emulator is kept (--keep) for peeks."""
from _shadoworlds import give, make_leader
from R1_shadoworlds_mechanics_3 import lamp_on, BAT, PODS


def run(e, log):
    L = e.leader()
    give(e, L, e.find_obj(BAT), 2)
    e.goto(4, 27.5, 25.5, log=log)
    e.wait_ticks(20)
    make_leader(e, L, log)
    L = e.leader()
    e.wait_until(lambda: all(e.find_obj(p) is not None for p in PODS), timeout=120, poll=0.2)
    return dict(lamp=lamp_on(e, L, log), leader=L)
