"""R4_interaction_2 (interaction.md, Needs an emulator): does the frozen height of a stuck item
(+0x14 bit 7 after a hidden teleporter, height 6 for a sword) matter while it is carried, after it is
put down, and across a level change?

Code read first:
  - the weight-plate scan (tfswitch+$146: tst.b $6(a1); bne skip) skips any object with a non-zero
    height. It does not test +0x14 bit 0 (carried). So a stuck item weighs nothing on a plate, carried
    or lying; pits skip it too (+0x06 != 0, movement.md).
  - level_store_objects ($1320) first calls thrown_items_ground ($D940): every live thrown slot whose
    object has +0x14 bit 7 gets height 0. A stuck item always keeps its live slot, so its height is
    cleared at the first level change, carried or lying; then thrown_items_tick runs until nothing
    moves ($1326..$132C), skipping the frozen item.
Run (open level, teleporter 10737 at (14.5,13.5) -> (14.5,17.5), stuck procedure of R2_interaction_1):
  1. sword 1 stuck, taken by the leader; leader on plate P1: the real plate decides between the weight
     with and without the sword (plate_probe, _r4_interaction).
  2. sword 1 put on plate P2; leader off; same probe. P2 range left at the sword's weight alone.
  3. all four into pit PIT -> retail level 2; break at $1326 (after thrown_items_ground) to read
     sword 1's height; on level 2 the thrown slots and the record they point at are logged; back by
     stairs 10032 -> level 1 (61.625,0.5); sword 1 and P2 read (the plate INIT re-weighs at entry).
  4. sword 2 stuck the same way and taken; all four into the pit carrying it; same logging.
     (In the R4 run step 4 never got a stuck item in 15 attempts after the return; R4_interaction_3
     covers the carried case instead.)
"""
import os, time, struct, importlib.util
from testmap import Level, retail_record, cell, TYPE
HERE = os.path.dirname(os.path.abspath(__file__))
_s = importlib.util.spec_from_file_location('r4i', os.path.join(HERE, '_r4_interaction.py'))
h = importlib.util.module_from_spec(_s); _s.loader.exec_module(h)
m1 = h.load('r2i1', 'R2_interaction_1.py')
r1, ob = m1.r1, m1.ob

WARP = False
SW2 = 0x7F03
P1, P2 = 0x7F11, 0x7F12
P1_XY, P2_XY = (9.5, 20.5), (12.5, 21.5)
PIT = (22.5, 22.5)
GROUND_DONE = 0x1326


def level():
    lv = Level()
    lv.start = (11, 13)
    lv.add(retail_record(id=10737), r1.TX, r1.TY, x12=0, x16=int(r1.TX * 256), x18=int(17.5 * 256),
           x26=r1.TID)
    lv.add(retail_record(id=12048), 20.5, 19.5, x14=(0, 1), x26=r1.SID)
    lv.add(retail_record(id=12048), 21.5, 19.5, x14=(0, 1), x26=SW2)
    plate = retail_record(id=10933)
    lv.add(plate, *P1_XY, x26=P1, x16=3000, x18=3000, x22=0xFFFF, x24=0xFFFF, x07=(0x80, 1))
    lv.add(plate, *P2_XY, x26=P2, x16=3000, x18=3000, x22=0xFFFF, x24=0xFFFF, x07=(0x80, 1))
    lv.add(retail_record('tpit'), *PIT, x12=(1, 2), x16=0x0240, x18=0x0320, x26=0x7F02)
    return lv


def probe(e, log, tag, pid):
    p = e.find_obj(pid)
    s_h, parts = h.plate_sum(e, p, True, detail=True)
    s_all, parts_all = h.plate_sum(e, p, False, detail=True)
    r = dict(sum_height_test=s_h, sum_no_height_test=s_all, parts=parts_all,
             pressed_at_sum_with_height_test=h.plate_probe(e, p, s_h),
             pressed_at_sum_without=h.plate_probe(e, p, s_all))
    log(tag, r)
    return r


def idle_at(e, m, xy, warp=True):
    e.issue(lambda: e.walk(m, *xy), m)
    e.wait_until(lambda: e.pos(m) == xy, timeout=120)
    e.wait_ticks(4)


def leave_and_back(e, log, sid, tag):
    res = {}
    e.dbg(f'f {GROUND_DONE:x}')
    e.go()
    for m in range(4):
        e.command(0, m, cell(PIT[0]), cell(PIT[1]))
    s = e.wait_break(timeout=180)
    i = e.find_obj(sid)
    res['at_store_after_ground'] = dict(sword=h.ost(e, i), slots=h.slots(e), hit=s is not None)
    log(tag, 'at $1326 (after thrown_items_ground):', res['at_store_after_ground'])
    e.dbg(f'f {GROUND_DONE:x}'); e.go()
    e.wait_until(lambda: e.r16(0x358DA) == 1, timeout=60)
    e.wait_ticks(2)
    sl = h.slots(e)
    i = e.find_obj(sid)
    res['level2_first'] = dict(sword=h.ost(e, i), slots=sl)
    log(tag, 'on level 2:', res['level2_first'])
    rows, last = [], None
    t0 = e.ticks()
    while e.ticks() - t0 < 80:
        sl = h.slots(e)
        tg = [h.ost(e, (int(o, 16) - h.OBJ) // 0x30) for (_, _, _, _, o) in sl]
        cur = (h.slots(e), tg, h.ost(e, e.find_obj(sid)))
        if cur != last:
            rows.append((e.ticks() - t0,) + cur); last = cur
            log(f'  [{tag} L2] +{e.ticks() - t0}', cur)
        time.sleep(0.01)
    res['level2_rows'] = rows[:4] + rows[-2:]
    for m in range(4):
        e.command(0, m, cell(1.5), cell(0.5))
    e.wait_until(lambda: e.r16(0x358DA) == 0 and e.find_obj(r1.TID) is not None, timeout=180)
    e.wait_ticks(10)
    res['back'] = dict(sword=h.ost(e, e.find_obj(sid)), slots=h.slots(e), party=[e.pos(m) for m in range(4)],
                       p2_f14=hex(e.r8(h.oa(e.find_obj(P2)) + 0x14)))
    log(tag, 'back on level 1:', res['back'])
    return res


def run(e, log):
    e.set_warp(False)
    tele, sw = e.find_obj(r1.TID), e.find_obj(r1.SID)
    res = {}
    res['stuck1'] = m1.get_stuck(e, log, tele, sw)
    if res['stuck1'] is None:
        return res
    ob.set_mode(e, 0); e.mouse_to(300, 20); time.sleep(0.2); e.wait_ticks(10)
    res['sword1_stuck'] = h.ost(e, sw)
    log('stuck', res['sword1_stuck'], h.slots(e))
    e.issue(lambda: e.take(0, sw), 0)
    e.wait_until(lambda: e.hand(0) == sw, timeout=30)
    e.wait_ticks(5)
    res['sword1_carried'] = h.ost(e, sw)
    log('carried', res['sword1_carried'], 'weight', e.obj(sw)[0x1A])
    # 1. carried on P1
    e.set_warp(True)
    idle_at(e, 0, P1_XY)
    e.set_warp(False)
    res['P1_carried'] = probe(e, log, 'P1 carried', P1)
    res['sword1_on_P1'] = h.ost(e, sw)
    # 2. put on P2
    e.set_warp(True)
    e.issue(lambda: e.put(0, *P2_XY), 0)
    e.wait_until(lambda: e.hand(0) != sw, timeout=60)
    e.wait_ticks(10)
    idle_at(e, 0, (10.5, 17.5))
    e.set_warp(False)
    res['sword1_put'] = h.ost(e, sw)
    log('put', res['sword1_put'])
    res['P2_lying'] = probe(e, log, 'P2 lying', P2)
    w = e.obj(sw)[0x1A]
    a2 = h.oa(e.find_obj(P2))
    e.w16(a2 + 0x16, w); e.w16(a2 + 0x18, w)
    e.wait_ticks(8)
    res['P2_before_leave'] = dict(f14=hex(e.r8(a2 + 0x14)), range=w)
    # 3. leave with sword 1 lying
    e.set_warp(True)
    res['cycle1'] = leave_and_back(e, log, r1.SID, 'C1')
    p2 = e.find_obj(P2)
    res['cycle1_probe'] = probe(e, log, 'P2 after return', P2)
    e.shot('r4i2-cycle1.png')
    # 4. sword 2: stuck, carried across the level change
    idle_at(e, 0, (11.5, 13.5))
    e.set_warp(False)
    tele, sw2 = e.find_obj(r1.TID), e.find_obj(SW2)
    res['stuck2'] = m1.get_stuck(e, log, tele, sw2)
    if res['stuck2'] is None:
        return res
    ob.set_mode(e, 0); e.mouse_to(300, 20); time.sleep(0.2); e.wait_ticks(10)
    e.issue(lambda: e.take(0, sw2), 0)
    e.wait_until(lambda: e.hand(0) == sw2, timeout=30)
    e.wait_ticks(5)
    res['sword2_carried'] = h.ost(e, sw2)
    log('sword 2 carried', res['sword2_carried'], h.slots(e))
    e.set_warp(True)
    res['cycle2'] = leave_and_back(e, log, SW2, 'C2')
    i2 = e.find_obj(SW2)
    res['sword2_end'] = h.ost(e, i2)
    res['hand0_is_sword2'] = e.hand(0) == i2
    e.shot('r4i2-cycle2.png')
    return res
