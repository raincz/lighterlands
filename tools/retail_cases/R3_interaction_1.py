"""R3_interaction_1: what does a throw do once all 8 thrown slots ($358E6) are leaked?
(interaction.md, Needs an emulator: "Leaked thrown slots".)

Code read first: cmd_throw ($135BA) computes facing and flight time, removes the hand item
(inv_shift_out $13DE8, slot 15 := -1), clears the item's +0x14 bit 0 (carried), plays sfx 4 and
calls thrown_item_start ($DACA). With no free slot (bpl $DAE4) that returns without writing the
slot, height $12, +0x14 bit 5 or +0x11. cmd_throw is the only caller; thrown_slots_clear ($D928)
runs only at game start; thrown_item_cancel ($DB10) frees a slot only for teleporter sends.

Run: a sword is made stuck as in R2_interaction_1 (get_stuck: phase-1 breakpoint + hide event + take
cursor blink). It is then taken and re-thrown east until all 8 slots hold it (each re-throw leaks one,
R2_interaction_1). Then the leader takes an ordinary dagger from the floor and throws it east, twice;
the dagger's record (position, height, +0x14, holder), the hand and the slots are logged for 60 ticks
after each throw. Finally the stuck sword is put on the hidden teleporter's square and the teleporter
shown (R2_interaction_2): does that free all 8, and does a throw then work again?"""
import os, time, importlib.util
HERE = os.path.dirname(os.path.abspath(__file__))
_s = importlib.util.spec_from_file_location('r3i', os.path.join(HERE, '_r3_interaction.py'))
h = importlib.util.module_from_spec(_s); _s.loader.exec_module(h)
m1 = h.load('r2i1', 'R2_interaction_1.py')
r1, ob, snap, watch, slots = m1.r1, m1.ob, m1.snap, m1.watch, m1.slots
from testmap import retail_record

DID = 0x7F03


def level():
    lv = r1.level()
    lv.add(retail_record('tdagger'), 10.5, 12.5, x14=(0, 1), x16=0xFFFF, x26=DID)
    return lv


def run(e, log):
    e.set_warp(False)
    tele, sw, dg = e.find_obj(r1.TID), e.find_obj(r1.SID), e.find_obj(DID)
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
    n = 0
    while len(slots(e)) < 8 and n < 10:
        n += 1
        e.issue(lambda: e.take(0, sw), 0)
        e.wait_until(lambda: e.hand(0) == sw, timeout=20)
        e.wait_ticks(4)
        e.issue(lambda: e.throw(0, 18.5, 13.5), 0)
        e.wait_ticks(20)
        s = snap(e, sw)
        log(f'rethrow {n}', s)
    res['rethrows'] = n
    res['full'] = snap(e, sw)
    e.shot('full.png')
    # an ordinary dagger
    for k in (1, 2):
        e.issue(lambda: e.take(0, dg), 0)
        e.wait_until(lambda: e.hand(0) == dg, timeout=20)
        e.wait_ticks(4)
        res[f'dagger_before_{k}'] = snap(e, dg)
        log('dagger in hand', res[f'dagger_before_{k}'], 'leader', ob.opos(e, 0))
        ok = e.issue(lambda: e.throw(0, 18.5, ob.opos(e, 0)[1]), 0)
        res[f'dagger_throw_issued_{k}'] = ok
        res[f'dagger_rows_{k}'] = watch(e, log, dg, 60, f'dagger{k}')
        res[f'dagger_after_{k}'] = snap(e, dg)
        res[f'leader_after_{k}'] = ob.opos(e, 0)
        e.shot(f'dagger{k}.png')
    # release: put the sword on the teleporter square and show it
    e.issue(lambda: e.take(0, sw), 0)
    e.wait_until(lambda: e.hand(0) == sw, timeout=20)
    e.wait_ticks(4)
    e.issue(lambda: e.put(0, 14.5, 13.5), 0)
    e.wait_ticks(30)
    e.issue(lambda: e.walk(0, 10.5, 13.5), 0)
    e.wait_until(lambda: ob.opos(e, 0) == (10.5, 13.5), timeout=60)
    e.wait_ticks(5)
    res['before_show'] = snap(e, sw)
    r1.add_event(e, r1.TID, 3)
    res['show_rows'] = watch(e, log, sw, 150, 'show')
    res['after_show'] = snap(e, sw)
    res['tele'] = (e.s16(TA), hex(e.r8(TA + 7)))
    # dagger throw again
    e.issue(lambda: e.take(0, dg), 0)
    if e.wait_until(lambda: e.hand(0) == dg, timeout=20):
        e.wait_ticks(4)
        e.issue(lambda: e.throw(0, 18.5, ob.opos(e, 0)[1]), 0)
        res['dagger_rows_3'] = watch(e, log, dg, 60, 'dagger3')
        res['dagger_after_3'] = snap(e, dg)
    e.shot('final.png')
    return res
