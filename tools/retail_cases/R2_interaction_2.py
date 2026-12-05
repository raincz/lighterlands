"""R2_interaction_2: what releases an item frozen by a hidden teleporter after it has been carried and
re-thrown (follow-up to R2_interaction_1).

R2_interaction_1 showed: the stuck item can be taken (+0x14 $A0 -> $A1, bit 7 kept), each re-throw claims
a new thrown slot and the item hangs at height $12 where it was thrown, and nothing clears bit 7. Here:
get it stuck, take it, re-throw it once from (11.5, 13.5) (two live slots), take it back, put it down on
the hidden teleporter's square (14.5, 13.5), walk away west, then a real gate show event (action 3) on the
teleporter, which wakes every trigger. Watch the item and the slots for 150 ticks: is it sent, is bit 7
cleared, and do the leaked slots then move it?"""
import os, time, importlib.util
HERE = os.path.dirname(__file__)
_s = importlib.util.spec_from_file_location('r2i1', os.path.join(HERE, 'R2_interaction_1.py'))
m1 = importlib.util.module_from_spec(_s); _s.loader.exec_module(m1)
r1, ob, snap, watch = m1.r1, m1.ob, m1.snap, m1.watch

level = m1.level


def run(e, log):
    e.set_warp(False)
    tele, sw = e.find_obj(r1.TID), e.find_obj(r1.SID)
    TA = ob.oaddr(tele)
    res = {'stuck_attempt': m1.get_stuck(e, log, tele, sw)}
    if res['stuck_attempt'] is None:
        return res
    ob.set_mode(e, 0)
    e.mouse_to(300, 20)
    time.sleep(0.2)
    e.wait_ticks(10)
    res['stuck'] = snap(e, sw)
    log('stuck', res['stuck'])
    e.issue(lambda: e.take(0, sw), 0)
    watch(e, log, sw, 40, 'take')
    e.issue(lambda: e.walk(0, 11.5, 13.5), 0)
    e.wait_until(lambda: ob.opos(e, 0) == (11.5, 13.5), timeout=60)
    e.wait_ticks(3)
    e.issue(lambda: e.throw(0, 18.5, 13.5), 0)
    watch(e, log, sw, 40, 'rethrow')
    res['after_rethrow'] = snap(e, sw)
    e.issue(lambda: e.take(0, sw), 0)
    watch(e, log, sw, 40, 'take2')
    # put it on the hidden teleporter's square
    e.issue(lambda: e.put(0, 14.5, 13.5), 0)
    watch(e, log, sw, 40, 'put')
    res['after_put'] = snap(e, sw)
    e.issue(lambda: e.walk(0, 10.5, 13.5), 0)
    e.wait_until(lambda: ob.opos(e, 0) == (10.5, 13.5), timeout=60)
    e.wait_ticks(5)
    log('tele before show', e.s16(TA), hex(e.r8(TA + 7)), 'leader', ob.opos(e, 0))
    e.shot('before_show.png')
    r1.add_event(e, r1.TID, 3)
    res['show_rows'] = watch(e, log, sw, 150, 'show')
    res['final'] = snap(e, sw)
    res['tele_final'] = (e.s16(TA), hex(e.r8(TA + 7)))
    e.shot('final.png')
    return res
