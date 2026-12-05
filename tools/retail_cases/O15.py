"""O15: a ration lies on a weight plate (range 2..2, the level 1 shortcut plate 10933's record) and is
taken off by a member that does not step on the plate. Three plates in a column, each with its
ration at a different distance east of the plate centre, so the taker stands off the plate
(dx = +0.30, +0.45, +0.60 cell), and two more plates with the ration 0.49 cell west / east: the
approach point is the item position floored to 1/8 cell, so from the west the taker stops exactly
0x80 from the plate centre (no box overlap) while the ration (0x7D off) still counts. Each plate drives a revert-on-release gate that shows a hidden
ration on the far side (shown while the plate is on, hidden when it is released).
The takes are real command 1s from the east; the leader walks alone."""
import os, struct, importlib.util
_s = importlib.util.spec_from_file_location('ob', os.path.join(os.path.dirname(__file__), '_objects-b.py'))
ob = importlib.util.module_from_spec(_s); _s.loader.exec_module(ob)
from testmap import Level, retail_record

PLATES = [(12.5, 11.5, 0.30), (12.5, 14.5, 0.45), (12.5, 17.5, 0.60), (16.5, 11.5, -0.49), (16.5, 14.5, 0.49)]
N = len(PLATES)


def level():
    lv = Level()
    lv.room(8, 9, 22, 20)
    lv.start = (19, 14)
    plate = retail_record(id=10933)
    food = retail_record(id=10012)
    for k, (x, y, dx) in enumerate(PLATES):
        g = lv.gate([(0x7F10 + k, 0)], target=0x7F20 + k, action=3, mode=1)
        lv.add(plate, x, y, x26=0x7F10 + k, x22=g, x24=0xFFFF, x07=(0x80, 1))
        lv.add(food, x + dx, y, x26=0x7F30 + k)
        lv.add(food, 9.5 if x < 14 else 20.5, y, x00=(~27) & 0xFFFF, x26=0x7F20 + k)       # hidden indicator
    return lv


def run(e, log):
    P = [e.find_obj(0x7F10 + k) for k in range(N)]
    F = [e.find_obj(0x7F30 + k) for k in range(N)]
    I = [e.find_obj(0x7F20 + k) for k in range(N)]
    fm = e.r32(ob.oaddr(F[0]) + 0x0C); pm = e.r32(ob.oaddr(0) + 0x0C)
    log('food box', e.r16(fm + 0x1E), e.r16(fm + 0x20), 'player box', e.r16(pm + 0x1E), e.r16(pm + 0x20))
    st = lambda k: dict(plate14=hex(e.r8(ob.oaddr(P[k]) + 0x14)), plate28=e.r8(ob.oaddr(P[k]) + 0x28),
                        food=(ob.otype(e, F[k]), ob.opos(e, F[k]), e.r8(ob.oaddr(F[k]) + 0x14) & 1),
                        indicator=ob.otype(e, I[k]))
    e.wait_ticks(10)
    for k in range(N):
        log('initial', k, st(k))
    e.shot('before.png')
    res = []
    for k in range(N):
        # walk to the east of the ration first (same row), then take it
        x, y, dx = PLATES[k]
        side = 1.5 if dx > 0 else -1.5
        e.command(0, 0, int((x + dx + side) * 256), int(y * 256))
        e.wait_ticks(80)
        ob.act(e, 1, 0, F[k])
        min_x = 99; max_x = 0
        t0 = e.ticks()
        while e.ticks() - t0 < 40:
            min_x = min(min_x, ob.opos(e, 0)[0]); max_x = max(max_x, ob.opos(e, 0)[0])
            ov = st(k)
            if ov.get('plate28') and not ov['food'][2]:
                pass
            e.wait_ticks(1)
        a = st(k)
        e.wait_ticks(60)
        b = st(k)
        r = dict(plate=k, dx=dx, leader=ob.opos(e, 0), leader_min_x=min_x, leader_max_x=max_x, after_take=a, after_60_more_ticks=b)
        log(r); res.append(r)
        e.shot(f'after-take{k}.png')
    return res
