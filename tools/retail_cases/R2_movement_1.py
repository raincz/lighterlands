"""R2_movement_1: does an item thrown into a party member standing next to a pit stay on the pit?
(movement.md "Needs an emulator", round 2.)

Code (thrown_items_tick $D96A, tpit+$58): a blocked flight step zeroes the velocity and caps the
slot timer at 8 ($DA16-$DA22); from then on `tst.l $2(a0)` at $D9A6 skips the scan, so the pit is
no longer marked. The scan that found the member also stopped at it (members are objects 0-3,
scanned before the pit), so the hit tick marks nothing either. The pit rescans for the tick of its
last mark and the 3 after (+0x28 4 -> 3..0), and it skips the item while its height is non-zero.
The item reaches height 0 r ticks after the hit tick, r = the slot timer at the hit (capped 8).
Expect: r <= 2 -> the pit takes it; r >= 3 -> it stays lying on the pit.

Setup: blank level 1, three lanes, each with a pit at (8.5, y) (destination (15.5, 21.5)).
Member 1 (strength 20) throws a ration east from (7.0, y); member 2 stands at (9.625, y), 0x120
east of the pit centre (out of the pit's 0xA0 reach). The ration steps 0x40 a tick: x 9.0 is the
last free step (0x80 from the pit: in the pit's reach, and it marks the pit), the step to 9.25
hits member 2 (|d| = 0x60 < 0x80; no exemption as |9.625 - 9.0| = 0xA0). The throw target sets
the flight time: 2.5 cells -> 10 ticks (hit at timer 2), 2.75 -> 11 (timer 3), 6 -> 16 (timer 8).
Logged per tick at normal speed: ration x/y/height, slot (timer, vx, vy), pit +0x07/+0x28,
member 2 ctrl +0x44.
"""
import importlib.util, os, time
_s = importlib.util.spec_from_file_location('r2m', os.path.join(os.path.dirname(os.path.abspath(__file__)), '_r2_movement.py'))
r2m = importlib.util.module_from_spec(_s); _s.loader.exec_module(r2m)
OA = r2m.load('_objects-a')
from testmap import Level, retail_record, cell

FOOD = [0x7F31 + k for k in range(3)]
PITS = [0x7F21 + k for k in range(3)]
LANES = [('r2_target2.5', 10.5, 2.5), ('r3_target2.75', 13.5, 2.75), ('r8_target6', 16.5, 6.0)]
PIT_X, THROW_X, BLOCK_X = 8.5, 7.0, 9.625


def level():
    lv = Level()
    lv.room(2, 8, 18, 22)
    lv.start = (4, 9)
    for k, (_, y, _) in enumerate(LANES):
        lv.add(retail_record('tpit'), PIT_X, y, x12=0, x16=cell(15.5), x18=cell(21.5), x26=PITS[k])
    food = retail_record('tfood')
    for k in range(3):
        lv.add(food, 3.25 + k * 0.25, 9.5, x26=FOOD[k])
    return lv


def flight(e, log, i, pit, n=40):
    rows, last = [], None
    t0 = e.ticks()
    while e.ticks() - t0 < n:
        t = e.ticks()
        a, p = r2m.oaddr(i), r2m.oaddr(pit)
        st = (e.r16(a + 2) / 256, e.r16(a + 4) / 256, e.r8(a + 6), tuple(s[1:4] for s in r2m.thrown(e) if s[4] == i),
              hex(e.r8(p + 7)), e.r8(p + 0x28), e.r16(e.r32(r2m.oaddr(2) + 0x16) + 0x44))
        if st != last:
            log(f'  t{t} item x {st[0]} y {st[1]} h {st[2]} slot {st[3]} pit07 {st[4]} pit28 {st[5]} m2dmg {st[6]}')
            rows.append((t,) + st); last = st
        time.sleep(0.004)
    return rows


def run(e, log):
    res = {}
    OA.walk_wait(e, 0, 16.5, 9.0); OA.walk_wait(e, 3, 17.0, 9.0)
    OA.walk_wait(e, 2, 14.0, 20.0)
    for k, (name, y, dist) in enumerate(LANES):
        i = e.find_obj(FOOD[k]); pit = e.find_obj(PITS[k])
        e.set_warp(True)
        OA.take(e, 1, i, log)
        OA.walk_wait(e, 2, 14.0, y)
        OA.walk_wait(e, 2, BLOCK_X, y, tol=0.01)
        OA.walk_wait(e, 1, THROW_X, y, tol=0.01)
        e.wait_ticks(8)
        e.set_warp(False)
        log(f'{name}: thrower {OA.pos(e, 1)} member2 {OA.pos(e, 2)} pit {OA.pos(e, pit)} t{e.ticks()}')
        OA.throw(e, 1, THROW_X + dist, y)
        rows = flight(e, log, i, pit)
        e.set_warp(True)
        e.wait_ticks(100)
        fin = OA.pos(e, i)
        res[name] = dict(final_after_100=fin, on_pit=abs(fin[0] - PIT_X) < 0.7 and abs(fin[1] - y) < 0.7,
                         rows=[r for r in rows])
        e.shot(f'{name}.png')
        log(name, 'final', fin, 'still on pit' if res[name]['on_pit'] else 'taken by the pit')
        OA.walk_wait(e, 2, 14.0, y)
    # aftermath: member 2 walks back west to (9.125, y): 0xA0 from the pit centre, inside the pit's
    # trigger box (|d| < 0x80 + 0x40) but outside its reach for a member (|d| < 0x60 + 0x40), so its
    # last step wakes the pit without the member falling. Does the pit now take the lying ration?
    k = 2; name, y, _ = LANES[k]
    i = e.find_obj(FOOD[k]); pit = e.find_obj(PITS[k])
    if res[name]['on_pit']:
        OA.walk_wait(e, 2, BLOCK_X, y, tol=0.01)
        e.wait_ticks(20)
        before = OA.pos(e, i)
        e.set_warp(False)
        OA.walk(e, 2, 9.125, y)
        rows, last = [], None
        t0 = e.ticks()
        while e.ticks() - t0 < 30:
            st = (OA.pos(e, 2), OA.pos(e, i), hex(e.r8(r2m.oaddr(pit) + 7)), e.r8(r2m.oaddr(pit) + 0x28), e.r8(r2m.oaddr(2) + 0x1C))
            if st != last:
                log(f'  t{e.ticks()} member2 {st[0]} item {st[1]} pit07 {st[2]} pit28 {st[3]} m2scr {st[4]}')
                rows.append((e.ticks(),) + st); last = st
            time.sleep(0.004)
        e.set_warp(True)
        res['wake_by_member'] = dict(item_before=before, item_after=OA.pos(e, i), member2=OA.pos(e, 2), rows=rows)
        log('after member 2 stepped into the pit trigger box:', res['wake_by_member'])
    return res
