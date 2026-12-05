"""R1_movement_4: why O15's taker standing exactly 0x80 from a weight plate's centre seemed not to
wake it. O15's plates 3 (ration 0.49 cell west of the centre, taken from the west: the taker
stops at 0x80) and 4 (0.49 east, taken from the east: the taker stops at 0x60) are rebuilt, and
every tick of the approach and take is logged: plate +0x07 (bit 7 = touched), +0x28 (rescan
countdown), +0x14, the leader's position and script, and the ration's position and +0x14 bit 0
(carried). Same records and gates as O15 (retail plate 10933, ration 10012, revert gate).

Result (2026-12-05, slot 17, checks/R1-movement/c4): plate 0 (taker from the west): +0x07 bit 7 set
at t485 (taker 0xA0 from the centre) and t486 (0x80), +0x28 = 3 -> 0 by t489; the ration was lifted
at t497 (take script 9 position 16), after the rescan window: the plate stayed pressed. Plate 1
(from the east): the taker reached 0x60 from the centre at t722 and the plate released at once
(+0x14 $18 -> $08, indicator hidden t724), 11 ticks before the ration was lifted (t733): the
taker's own weight (x4) put the sum out of range."""
import os, importlib.util, time
_s = importlib.util.spec_from_file_location('r1m', os.path.join(os.path.dirname(os.path.abspath(__file__)), '_r1_movement.py'))
r1m = importlib.util.module_from_spec(_s); _s.loader.exec_module(r1m)
ob = r1m.load('_objects-b')
from testmap import Level, retail_record

PLATES = [(16.5, 11.5, -0.49), (16.5, 14.5, 0.49)]
N = len(PLATES)


def level():
    lv = Level()
    lv.room(8, 9, 22, 20)
    lv.start = (19, 17)
    plate = retail_record(id=10933)
    food = retail_record(id=10012)
    for k, (x, y, dx) in enumerate(PLATES):
        g = lv.gate([(0x7F10 + k, 0)], target=0x7F20 + k, action=3, mode=1)
        lv.add(plate, x, y, x26=0x7F10 + k, x22=g, x24=0xFFFF, x07=(0x80, 1))
        lv.add(food, x + dx, y, x26=0x7F30 + k)
        lv.add(food, 20.5, y, x00=(~27) & 0xFFFF, x26=0x7F20 + k)       # hidden indicator
    return lv


def run(e, log):
    P = [e.find_obj(0x7F10 + k) for k in range(N)]
    F = [e.find_obj(0x7F30 + k) for k in range(N)]
    I = [e.find_obj(0x7F20 + k) for k in range(N)]
    e.wait_ticks(10)
    res = []
    for k in range(N):
        x, y, dx = PLATES[k]
        side = 1.5 if dx > 0 else -1.5
        e.command(0, 0, int((x + dx + side) * 256), int(y * 256))
        e.wait_ticks(120)
        e.set_warp(False)
        pa, fa, ma = ob.oaddr(P[k]), ob.oaddr(F[k]), ob.oaddr(0)
        ob.act(e, 1, 0, F[k])
        rows, last = [], None
        t0 = e.ticks()
        while e.ticks() - t0 < 50:
            st = (hex(e.r8(pa + 7)), e.r8(pa + 0x28), hex(e.r8(pa + 0x14)), ob.opos(e, 0), e.r8(ma + 0x1C),
                  e.r8(ma + 0x1D), ob.opos(e, F[k]), e.r8(fa + 0x14) & 1, ob.otype(e, I[k]))
            if st != last:
                log(f'plate{k} t{e.ticks()} p07 {st[0]} p28 {st[1]} p14 {st[2]} leader {st[3]} scr {st[4]}.{st[5]} '
                    f'food {st[6]} carried {st[7]} indicator {st[8]}')
                rows.append((e.ticks(),) + st); last = st
            time.sleep(0.004)
        e.set_warp(True)
        res.append(dict(plate=k, dx=dx, rows=rows))
        e.shot(f'r1m4-plate{k}.png')
    return res
