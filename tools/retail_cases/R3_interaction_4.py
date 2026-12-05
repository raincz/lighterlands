"""R3_interaction_4: does a carried item frozen by a hidden teleporter (+0x14 bit 7) follow its
carrier, and does a frozen lit torch's light follow? (follow-up to R3_interaction_2, where the taken
stuck torch kept its position and height 3 while the leader stood still.)

Run: R3_interaction_2's level and stuck procedure (lit 99 torch, hidden teleporter). The leader takes
the stuck torch, then walks west/south to (10.5, 17.5) and back east to (17.5, 17.5). Each tick the
torch's position/height/+0x14, the leader's position, the light of the leader's cell and of the cell
where it was taken are logged. Control: the same walk with an ordinary lit torch in the leader's hand
after the stuck one has been put down and released."""
import os, time, importlib.util
HERE = os.path.dirname(os.path.abspath(__file__))
_s = importlib.util.spec_from_file_location('r3i', os.path.join(HERE, '_r3_interaction.py'))
h = importlib.util.module_from_spec(_s); _s.loader.exec_module(h)
c2 = h.load('r3i2', 'R3_interaction_2.py')
m1, r1, ob = c2.m1, c2.r1, c2.ob

level = c2.level


def track(e, log, tor, n, tag, take_cell):
    rows, last = [], None
    t0 = e.ticks()
    while e.ticks() - t0 < n:
        lp = ob.opos(e, 0)
        a = c2.st(e, tor)
        key = (lp, a['pos'], a['h'], a['f14'], e.light_at(int(lp[0]), int(lp[1])),
               e.light_at(*take_cell))
        if key != last:
            last = key
            rows.append((e.ticks() - t0,) + key)
            log(f'  [{tag}] +{e.ticks() - t0} leader {lp} torch {a["pos"]} h{a["h"]} {a["f14"]} '
                f'light leader {key[4]} take-cell {key[5]}')
        time.sleep(0.01)
    return rows


def walk_route(e, log, tor, tag, take_cell):
    out = []
    for p in ((10.5, 17.5), (17.5, 17.5)):
        e.issue(lambda: e.walk(0, *p), 0)
        out += track(e, log, tor, 70, f'{tag}->{p}', take_cell)
    return out


def run(e, log):
    e.set_warp(False)
    tele, tor, ctl = e.find_obj(r1.TID), e.find_obj(c2.TORCH), e.find_obj(c2.CTRL)
    res = {'stuck_attempt': m1.get_stuck(e, log, tele, tor)}
    if res['stuck_attempt'] is None:
        return res
    ob.set_mode(e, 0)
    e.mouse_to(300, 20)
    time.sleep(0.2)
    e.wait_ticks(5)
    e.issue(lambda: e.take(0, tor), 0)
    e.wait_until(lambda: e.hand(0) == tor, timeout=20)
    e.wait_ticks(5)
    take_cell = tuple(int(v) for v in ob.opos(e, 0))
    res['taken'] = (c2.st(e, tor), ob.opos(e, 0), take_cell)
    log('taken', res['taken'])
    res['stuck_walk'] = walk_route(e, log, tor, 'stuck', take_cell)
    e.shot('stuck-walk.png')
    # release, then the control walk with an ordinary torch
    e.issue(lambda: e.put(0, 14.5, 13.5), 0)
    e.wait_ticks(30)
    e.issue(lambda: e.walk(0, 10.5, 13.5), 0)
    e.wait_until(lambda: ob.opos(e, 0) == (10.5, 13.5), timeout=60)
    r1.add_event(e, r1.TID, 3)
    e.wait_ticks(40)
    res['released'] = c2.st(e, tor)
    e.issue(lambda: e.take(0, ctl), 0)
    e.wait_until(lambda: e.hand(0) == ctl, timeout=30)
    e.wait_ticks(5)
    tc = tuple(int(v) for v in ob.opos(e, 0))
    res['ctrl_walk'] = walk_route(e, log, ctl, 'ctrl', tc)
    return res
