"""R1_movement_2: thrown items vs party members in the path, and who marks a pit under a landing
item (movement.md "Needs an emulator", O2/O17 follow-ups).

Blank level 1, no pokes: every member is placed by walk commands, the throws are real command 5s.
Member 1 (strength 20 warrior) throws rations east from x 5.5 in several lanes; member 2 stands in
the lane at a chosen offset from the thrower (or out of the way for the control):
  A: member 2 at +0x80 x (half a cell, directly in the path)     -> expect blocked on step 1
  B: member 2 at +0x80 x, +0x80 y (diagonal, beside the path)   -> expect free
  C: member 2 at +0x60 x (already overlapping at the start)    -> expect passes (exemption)
  D: control, nobody in the lane
  E: throw onto a pit at (8.5, 19.5): log the pit's +0x07 and +0x28 every tick with the item's
     height, slot timer and velocity, to see which tick marks the pit.
Logged per tick at normal speed: item position/height, slot (timer, vx, vy), member 2 ctrl+0x44.

Result (2026-12-05, slot 17, checks/R1-movement/c2): A: the first flight step was blocked by member 2
(velocity 0 at t726, ctrl+0x44 +1; HP not logged), timer capped, the ration fell at the thrower's
feet (5.5, 10.5). B, C (already overlapping: exemption) and D flew the full 16 ticks to x 9.5.
E: the pit's +0x07 bit 7 was set by the flight step at x 8.0 (h 6, timer 1), again at 8.25 (timer 0)
and at 8.5 on the landing tick; +0x28 went 3,3,3 then 2,1,0; the ration was at the pit's
destination in the landing tick itself."""
import importlib.util, os, struct, time
_s = importlib.util.spec_from_file_location('r1m', os.path.join(os.path.dirname(os.path.abspath(__file__)), '_r1_movement.py'))
r1m = importlib.util.module_from_spec(_s); _s.loader.exec_module(r1m)
OA = r1m.load('_objects-a')
from testmap import Level, retail_record, cell

FOOD = [0x7F31 + k for k in range(5)]
LANES = {'A_inline_0x80': (10.5, (0x80, 0)), 'B_diag_0x80': (12.5, (0x80, 0x80)),
         'C_overlap_0x60': (14.5, (0x60, 0)), 'D_control': (16.5, None)}
PIT_Y = 19.5


def level():
    lv = Level()
    lv.room(2, 8, 18, 22)
    lv.start = (4, 9)
    lv.add(retail_record('tpit'), 8.5, PIT_Y, x12=0, x16=cell(15.5), x18=cell(21.5), x26=0x7F30)
    food = retail_record('tfood')
    for k, id_ in enumerate(FOOD):
        lv.add(food, 3.25 + k * 0.25, 9.5, x26=id_)
    return lv


def flight(e, log, i, pit=None, n=40):
    rows, last = [], None
    t0 = e.ticks()
    while e.ticks() - t0 < n:
        t = e.ticks()
        a = r1m.oaddr(i)
        st = (e.r16(a + 2) / 256, e.r16(a + 4) / 256, e.r8(a + 6), tuple(s for s in r1m.thrown(e) if s[4] == i),
              e.r16(e.r32(r1m.oaddr(2) + 0x16) + 0x44))
        if pit is not None:
            p = r1m.oaddr(pit)
            st = st + (hex(e.r8(p + 7)), e.r8(p + 0x28), e.r16(p + 2) / 256)
        if st != last:
            log(f'  t{t}', st); rows.append((t,) + st); last = st
        time.sleep(0.004)
    return rows


def run(e, log):
    res = {}
    OA.walk_wait(e, 0, 16.5, 21.0); OA.walk_wait(e, 3, 17.0, 21.0)
    pit = e.find_obj(0x7F30)
    e.set_warp(False)
    for k, (name, (y, off)) in enumerate(LANES.items()):
        i = e.find_obj(FOOD[k])
        e.set_warp(True)
        OA.take(e, 1, i, log)
        if off is None:
            OA.walk_wait(e, 2, 16.0, 20.0)
        OA.walk_wait(e, 1, 5.5, y)
        if off is not None:
            OA.walk_wait(e, 2, 5.5 + off[0] / 256, y + off[1] / 256, tol=0.01)
        e.wait_ticks(6)
        e.set_warp(False)
        p1, p2 = OA.pos(e, 1), OA.pos(e, 2)
        d0 = e.r16(e.r32(r1m.oaddr(2) + 0x16) + 0x44)
        log(f'{name}: thrower {p1} member2 {p2} dmg {d0} t{e.ticks()}')
        OA.throw(e, 1, 12.5, y)
        rows = flight(e, log, i)
        res[name] = dict(thrower=p1, member2=p2, final=rows[-1][1:4], dmg_before=d0, dmg_after=rows[-1][5],
                         first=rows[:4])
        e.shot(f'{name}.png')
        log(name, res[name])
    # E: onto the pit
    i = e.find_obj(FOOD[4])
    e.set_warp(True)
    OA.take(e, 1, i, log)
    OA.walk_wait(e, 2, 16.0, 20.0)
    OA.walk_wait(e, 1, 4.5, PIT_Y)
    e.wait_ticks(6)
    e.set_warp(False)
    log(f'E pit: thrower {OA.pos(e, 1)} pit +07 {e.r8(r1m.oaddr(pit) + 7):#x} t{e.ticks()}')
    OA.throw(e, 1, 8.5, PIT_Y)
    rows = flight(e, log, i, pit=pit, n=30)
    res['E_pit'] = [r for r in rows]
    e.set_warp(True)
    return res
