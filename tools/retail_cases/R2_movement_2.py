"""R2_movement_2: does anything other than a mover in contact release a floor switch?
(movement.md "Needs an emulator", round 2.)

Code: tfswitch's tick (+$60) re-weighs only while its +0x28 countdown runs, and the countdown is
reloaded (4) only when +0x07 bit 7 is set. The only writers of that bit are the object scan
($99D0, any mover whose box overlaps the plate's 0x80 trigger box), triggers_arm_all ($FB4E, called
from the gate show/hide actions at $2C5E/$2C9C) and the module's own INIT (tfswitch+$54, run by
objects_init_level $3766 at level load). The only other way in is a gate/use request (+0x14 bit 6
while the plate is on, tfswitch+$68), which re-weighs at once.

A: monster dies on a plate. A monster1 (weight 152, box 0x80) boxed to one cell stands on a plate
   (range 100..200) at (12.5, 12.5); the plate is pressed. Its HP is set to 0 (setup poke; arrows
   and spells only change HP, monsters.md) and its death script plays until the record is freed
   ($154CA). Expect: the plate stays pressed. Then member 0 walks to (12.5, 11.875), 0xA0 north of
   the centre: inside the trigger box (< 0xC0) but outside the weighing box (< 0x80), so it wakes
   the plate without weighing on it. Expect: released.
B: a pit carries an item off a plate. A ration (weight 2) lies at (20.75, 12.5) on a plate
   (range 1..3) at (20.5, 12.5); a hidden pit at (21.25, 12.5) (0x80 from the ration: in its 0xA0
   reach) is shown by a real gate when member 3 steps on an input plate at (26.5, 18.5). The show
   wakes every trigger (triggers_arm_all), so the pit and the ration plate both scan in that tick.
   Expect: the pit moves the ration away and the plate releases in the same window.
Logged per tick: plate +0x14 (bit 4 pressed), +0x07, +0x28; monster type/state/script; ration and
pit position/type.
"""
import importlib.util, os, sys, time
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
_s = importlib.util.spec_from_file_location('r2m', os.path.join(os.path.dirname(os.path.abspath(__file__)), '_r2_movement.py'))
r2m = importlib.util.module_from_spec(_s); _s.loader.exec_module(r2m)
OA = r2m.load('_objects-a')
from testmap import Level, retail_record, cell, TYPE
from _monsters import monster

PLATE_A, MON = 0x7F10, 0x7F01
PLATE_B, FOOD_B, PIT_B, INPUT = 0x7F11, 0x7F31, 0x7F21, 0x7F12


def level():
    lv = Level()
    lv.room(2, 8, 34, 24)
    lv.start = (4, 9)
    plate = retail_record(id=10933)
    lv.add(plate, 12.5, 12.5, x26=PLATE_A, x16=100, x18=200, x22=0xFFFF, x24=0xFFFF, x07=(0x80, 1))
    lv.add(monster('monster1', 12.5, 12.5, MON, hp=200, state=3, c28=250, scan=250, terr=(12, 12, 1, 1),
                   hidden=False, period=1))
    lv.add(plate, 20.5, 12.5, x26=PLATE_B, x16=1, x18=3, x22=0xFFFF, x24=0xFFFF, x07=(0x80, 1))
    lv.add(retail_record('tfood'), 20.75, 12.5, x26=FOOD_B)
    g = lv.gate([(INPUT, 0)], target=PIT_B, action=3)
    lv.add(plate, 26.5, 18.5, x26=INPUT, x16=1, x18=0xFFFF, x22=g, x24=0xFFFF, x07=(0x80, 1))
    lv.add(retail_record('tpit'), 21.25, 12.5, x00=(~TYPE['tpit']) & 0xFFFF, x12=0, x16=cell(30.5),
           x18=cell(21.5), x26=PIT_B)
    return lv


def plate_st(e, i):
    a = r2m.oaddr(i)
    return (hex(e.r8(a + 0x14)), hex(e.r8(a + 7)), e.r8(a + 0x28), hex(e.r8(a + 0x15)))


def watch(e, log, n, fn, label):
    rows, last = [], None
    t0 = e.ticks()
    while e.ticks() - t0 < n:
        st = fn()
        if st != last:
            log(f'  {label} t{e.ticks()}', st)
            rows.append((e.ticks(),) + tuple(st)); last = st
        time.sleep(0.004)
    return rows


def run(e, log):
    res = {}
    pa, pb, inp = e.find_obj(PLATE_A), e.find_obj(PLATE_B), e.find_obj(INPUT)
    m, f, pit = e.find_obj(MON), e.find_obj(FOOD_B), e.find_obj(PIT_B)
    log('indices plateA', pa, 'mon', m, 'plateB', pb, 'food', f, 'pit', pit, 'input', inp)
    e.wait_ticks(40)
    res['start'] = dict(plateA=plate_st(e, pa), plateB=plate_st(e, pb), mon=OA.pos(e, m))
    log('start', res['start'])
    # A: kill the monster on the plate
    e.set_warp(False)
    ma = r2m.oaddr(m)
    e.w16(ma + 0x20, 0)
    log(f't{e.ticks()} monster HP -> 0')
    rows = watch(e, log, 150, lambda: (plate_st(e, pa), e.s16(ma), e.r8(ma + 0x29), e.r8(ma + 0x1C), OA.pos(e, m)), 'A')
    e.set_warp(True)
    e.wait_ticks(300)
    res['A_after_death'] = dict(plate=plate_st(e, pa), mon_type=e.s16(ma), rows=rows)
    log('A after death +300', res['A_after_death']['plate'], 'type', e.s16(ma))
    e.shot('A_dead.png')
    OA.walk_wait(e, 0, 12.5, 10.5)
    e.wait_ticks(20)
    e.set_warp(False)
    OA.walk(e, 0, 12.5, 11.875)
    rows = watch(e, log, 40, lambda: (plate_st(e, pa), OA.pos(e, 0)), 'A-touch')
    e.set_warp(True)
    res['A_member_touch'] = dict(plate=plate_st(e, pa), member0=OA.pos(e, 0), rows=rows)
    log('A after member touch', res['A_member_touch']['plate'], OA.pos(e, 0))
    # B: gate shows a pit under the ration on plate B
    res['B_before'] = dict(plate=plate_st(e, pb), food=OA.pos(e, f), pit_type=e.s16(r2m.oaddr(pit)))
    log('B before', res['B_before'])
    OA.walk_wait(e, 3, 26.5, 20.5)
    e.wait_ticks(20)
    e.set_warp(False)
    OA.walk(e, 3, 26.5, 18.5)
    rows = watch(e, log, 60, lambda: (plate_st(e, pb), OA.pos(e, f), e.s16(r2m.oaddr(pit)), plate_st(e, inp)[0],
                                      hex(e.r8(r2m.oaddr(pit) + 7)), e.r8(r2m.oaddr(pit) + 0x28)), 'B')
    e.set_warp(True)
    e.wait_ticks(100)
    res['B_after'] = dict(plate=plate_st(e, pb), food=OA.pos(e, f), pit_type=e.s16(r2m.oaddr(pit)), rows=rows)
    log('B after', res['B_after']['plate'], res['B_after']['food'], res['B_after']['pit_type'])
    e.shot('B_after.png')
    return res
