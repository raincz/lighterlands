"""R1_party_2 (party.md "Frozen thrown item on return"): an item left frozen by a teleporter
(+0x14 bits 2 and 7, teleporter phase 1) on a level the party leaves: when the party comes back,
is it sent on, or does it stay frozen for good?

Code (ttele.obj INIT, module offset $64-$86): `bset #7,+0x07` arms the teleporter at every level
entry, so its first tick scans; an object already in phase 1 (bit 2 set) is teleported ($148 ->
$210). This case checks it.

Lab level 1: walled field, stairs (retail 10029, to level 2) at (27.5,13.5), a same-level
teleporter at (12.5,13.5) sending to (20.5,13.5), a dagger at (10.5,20.5).
1. Setup poke: the dagger is moved onto the teleporter with +0x14 |= $84 (phase 1, frozen), the
   state E8 left a thrown item in. The teleporter is asleep (its +0x07 bit 7 clear): control,
   100 ticks: nothing happens.
2. Members 1-3 climb the stairs; member 0 (leader) stays. Clicking member 1's portrait switches to
   level 2 (level 1 packed with the frozen dagger). Clicking member 0's portrait switches back.
3. The dagger is watched every poll for 150 ticks.

    .venv/bin/python tools/retail_run.py tools/retail_cases/R1_party_2.py --slot 10 --work DIR
"""
import os, sys, time, struct, importlib.util
from testmap import Level, retail_record, cell, TYPE
_s = importlib.util.spec_from_file_location('r1', os.path.join(os.path.dirname(os.path.abspath(__file__)), '_r1_party.py'))
r1 = importlib.util.module_from_spec(_s); _s.loader.exec_module(r1)

TELE = (12.5, 13.5)
DEST = (20.5, 13.5)
TELE_ID, DAGGER_ID = 0x7F01, 0x7F03


def level():
    lv = Level()
    lv.room(8, 10, 30, 26)
    lv.start = (12, 17)
    t = retail_record('ttele')
    lv.add(t, *TELE, x00=TYPE['ttele'], x12=(0, 2), x14=(0x08, 1), x16=cell(DEST[0]), x18=cell(DEST[1]),
           x26=TELE_ID)
    lv.add(retail_record(id=10029), 27.5, 13.5, x26=0x7F14)
    lv.add(retail_record('tdagger'), 10.5, 20.5, x14=(0, 1), x16=0xFFFF, x26=DAGGER_ID)
    return lv


def dag(e):
    i = e.find_obj(DAGGER_ID)
    if i is None:
        return None
    a = e.obj_addr(i)
    return dict(i=i, type=e.s16(a), pos=e.pos(i), h=e.r8(a + 6), s14=hex(e.r8(a + 0x14)), t09=e.r8(a + 9),
                lv=struct.unpack('b', e.rd(a + 0x1B, 1))[0])


def tele(e):
    i = e.find_obj(TELE_ID)
    return None if i is None else hex(e.r8(e.obj_addr(i) + 7))


def run(e, log):
    res = {}
    e.wait_ticks(5)
    res['start'] = dict(dagger=dag(e), tele07=tele(e)); log(res['start'])
    i = e.find_obj(DAGGER_ID); a = e.obj_addr(i)
    e.w16(a + 2, cell(TELE[0])); e.w16(a + 4, cell(TELE[1]))
    e.w8(a + 0x14, e.r8(a + 0x14) | 0x84)
    e.wait_ticks(100)
    res['control_100_ticks'] = dict(dagger=dag(e), tele07=tele(e)); log('control', res['control_100_ticks'])
    for m in (1, 2, 3):
        e.command(0, m, cell(27.5), cell(13.5)); time.sleep(0.3)
    ok = e.wait_until(lambda: e.r8(r1.AWAY) == 0x0E, timeout=90)
    res['split'] = dict(ok=bool(ok), **r1.party_state(e)); log('split', res['split'])
    e.wait_ticks(10)
    r1.click_portrait(e, 1)
    e.wait_until(lambda: e.r16(r1.CUR_LEVEL) == 1, timeout=60)
    e.wait_ticks(20)
    res['on_level2'] = dict(**r1.party_state(e), dagger=dag(e)); log('on level 2', res['on_level2'])
    e.shot('r1p2-level2.png')
    r1.click_portrait(e, 0)
    hist = []
    last = None
    t_sw = None
    t0 = time.time()
    while time.time() - t0 < 120:
        lvl = e.r16(r1.CUR_LEVEL)
        if lvl == 0 and t_sw is None:
            t_sw = e.ticks()
        if lvl == 0:
            s = (dag(e), tele(e))
            if s != last:
                hist.append((e.ticks(), s)); log('t', e.ticks(), s)
                last = s
            if t_sw is not None and e.ticks() - t_sw > 150:
                break
        time.sleep(0.003)
    res['back_on_level1_switch_tick'] = t_sw
    res['history'] = hist[:30]
    e.shot('r1p2-back.png')
    return res
