"""R4_interaction_3: R4_interaction_2's question for a stuck item CARRIED across a level change
(in R4_interaction_2 the second stuck attempt failed after the return, so this runs it first).

Same level as R4_interaction_2. Sword 1 is stuck by the R2_interaction_1 procedure and taken by the
leader (height 6, +0x14 $A1). All four go into the pit: at $1326 (after thrown_items_ground) the
sword's height and the thrown slots are read; on level 2 the sword (by id: still in the leader's
hand?), the slots and the record the slot points at are logged for 80 ticks; back on level 1 the
sword is put on plate P2 and the plate probed with and without the sword's weight."""
import os, time, importlib.util
HERE = os.path.dirname(os.path.abspath(__file__))
_s = importlib.util.spec_from_file_location('r4i2', os.path.join(HERE, 'R4_interaction_2.py'))
c = importlib.util.module_from_spec(_s); _s.loader.exec_module(c)
h, m1, r1, ob = c.h, c.m1, c.r1, c.ob

WARP = False
level = c.level


def run(e, log):
    e.set_warp(False)
    tele, sw = e.find_obj(r1.TID), e.find_obj(r1.SID)
    res = {'stuck': m1.get_stuck(e, log, tele, sw)}
    if res['stuck'] is None:
        return res
    ob.set_mode(e, 0); e.mouse_to(300, 20); time.sleep(0.2); e.wait_ticks(10)
    e.issue(lambda: e.take(0, sw), 0)
    e.wait_until(lambda: e.hand(0) == sw, timeout=30)
    e.wait_ticks(5)
    res['carried'] = h.ost(e, sw)
    log('carried', res['carried'], h.slots(e))
    e.set_warp(True)
    res['cycle'] = c.leave_and_back(e, log, r1.SID, 'C')
    i = e.find_obj(r1.SID)
    res['hand0_is_sword'] = e.hand(0) == i
    log('hand0', e.hand(0), 'sword index', i)
    # put it on P2 (walk there first)
    c.idle_at(e, 0, (c.P2_XY[0] - 1.0, c.P2_XY[1]))
    e.issue(lambda: e.put(0, *c.P2_XY), 0)
    e.wait_until(lambda: e.hand(0) != e.find_obj(r1.SID), timeout=60)
    e.wait_ticks(10)
    c.idle_at(e, 0, (10.5, 17.5))
    e.set_warp(False)
    res['put'] = h.ost(e, e.find_obj(r1.SID))
    log('put', res['put'])
    res['P2'] = c.probe(e, log, 'P2 after carried level change', c.P2)
    e.shot('r4i3.png')
    return res
