"""R3_movement_1: plates and objects that arrive or leave without a scan; level re-entry re-weighs.
(movement.md "Needs an emulator", round 3: all three plate questions.)

Code: tfswitch INIT (+$54: bset #7,+7; clr.w +$10) is run by objects_init_level ($3766) from
objects_setup_level ($3734), called by sub_38f6 ($3974) from level_enter ($17F9A) on every level
load, for each record with +0x1B = 0 and +0x14 bit 0 clear. So every plate re-weighs on entry.
A pit ($tpit+$158) or teleporter (ttele+$21C) sets the position directly; nothing marks a trigger.

Level 1 (test), room x 2..34, y 8..24:
 A  plate 100..200 at (12.5,12.5) under a penned monster1 (152): pressed at load. Killed by HP poke
    -> stays pressed with nothing on it (R2_movement_2 A).                         [Q1 re-entry]
 C  control: plate 1..3 at (16.5,12.5) with a ration on it: pressed, must stay pressed.
 Q3 plate 1..3 at (20.5,12.5); pit at (21.25,12.5) (dest (30.5,22.5)). After load a ration is
    placed (setup poke = a put, which wakes nothing) at (20.75,12.5): on the plate's weighing box
    (0x40 from its centre) and in the pit's reach (0x80 < 0xA0). Member 3 wakes the plate from the
    west at (19.875,12.5) (0xA0: trigger box, not weighing box) -> pressed by the ration. Member 3
    goes away, then walks in from the east to (21.875,12.5): 0xA0 from the pit (marks it, can't
    fall) and 0x160 from the plate (no mark). Expect: the pit takes the ration, plate stays pressed.
 D  pit at (22.5,18.5) with destination (30.5,20.5) = centre of plate D (1..3). A ration is poked
    onto the pit after load; member 2 wakes the pit from (23.125,18.5). Expect: ration lands on D,
    D stays released; member 1 then wakes D from (30.5,19.875) -> pressed.            [Q2 pit]
 E  visible teleporter at (22.5,22.5), destination (27.5,14.5) = centre of plate E (1..3), with a
    ration on it in the level data. At load both INITs arm; the plate weighs (ticks 1-4) before the
    ration arrives from its 22-tick transit. Expect: E stays released with the ration on it. [Q2 tele]
Then the party leaves through an exit (4.5,20.5) to retail level 2 and comes back by level 2's
stairs 10032 (destination poked to (4.5,16.5)). Expect on re-entry: A released, C pressed, Q3
released, D pressed, E pressed.
"""
import importlib.util, os, sys
_s = importlib.util.spec_from_file_location('r3m', os.path.join(os.path.dirname(os.path.abspath(__file__)), '_r3_movement.py'))
r3m = importlib.util.module_from_spec(_s); _s.loader.exec_module(r3m)
OA = r3m.OA
from testmap import Level, retail_record, cell
from _monsters import monster

PA, PC, PQ, PD, PE = 0x7F10, 0x7F11, 0x7F12, 0x7F13, 0x7F14
MON = 0x7F01
FC, FQ, FD, FE = 0x7F31, 0x7F32, 0x7F33, 0x7F34
PITQ, PITD, TELE = 0x7F21, 0x7F22, 0x7F23
EXIT = 0x7F50
L2_STAIRS = 10032
PLATES = dict(A=PA, C=PC, Q3=PQ, D=PD, E=PE)


def level():
    lv = Level()
    lv.room(2, 8, 34, 24)
    lv.start = (4, 9)
    plate = retail_record(id=10933)

    def P(x, y, id_, lo, hi):
        lv.add(plate, x, y, x26=id_, x16=lo, x18=hi, x22=0xFFFF, x24=0xFFFF, x07=(0x80, 1), x14=(0, 1))
    P(12.5, 12.5, PA, 100, 200)
    lv.add(monster('monster1', 12.5, 12.5, MON, hp=200, state=3, c28=250, scan=250, terr=(12, 12, 1, 1),
                   hidden=False, period=1))
    food = retail_record('tfood')
    P(16.5, 12.5, PC, 1, 3)
    lv.add(food, 16.5, 12.5, x26=FC, loose=True, visible=True)
    P(20.5, 12.5, PQ, 1, 3)
    lv.add(retail_record('tpit'), 21.25, 12.5, x12=0, x16=cell(30.5), x18=cell(22.5), x26=PITQ, visible=True)
    lv.add(food, 5.25, 22.5, x26=FQ, loose=True, visible=True)
    P(30.5, 20.5, PD, 1, 3)
    lv.add(retail_record('tpit'), 22.5, 18.5, x12=0, x16=cell(30.5), x18=cell(20.5), x26=PITD, visible=True)
    lv.add(food, 5.75, 22.5, x26=FD, loose=True, visible=True)
    P(27.5, 14.5, PE, 1, 3)
    lv.add(retail_record('ttele', level=5, id=10496), 22.5, 22.5, x12=0, x14=(0, 1), x16=cell(27.5),
           x18=cell(14.5), x26=TELE, visible=True)
    lv.add(food, 22.5, 22.5, x26=FE, loose=True, visible=True)
    lv.add_exit(4.5, 20.5, 2, (2.25, 3.125), id_=EXIT)
    return lv


def plates(e):
    out = {}
    for k, id_ in PLATES.items():
        i = e.find_obj(id_)
        out[k] = r3m.plate(e, i) if i is not None else None
    return out


def put_at(e, idx, x, y):
    a = r3m.oaddr(idx)
    e.w16(a + 2, cell(x)); e.w16(a + 4, cell(y))


def run(e, log):
    res = {}
    e.wait_ticks(40)
    ix = {k: e.find_obj(v) for k, v in dict(A=PA, C=PC, Q3=PQ, D=PD, E=PE, mon=MON, fc=FC, fq=FQ, fd=FD, fe=FE,
                                             pitq=PITQ, pitd=PITD, tele=TELE, exit=EXIT).items()}
    log('indices', ix)
    res['load'] = dict(plates=plates(e), fe=OA.pos(e, ix['fe']), fe14=hex(e.r8(r3m.oaddr(ix['fe']) + 0x14)))
    log('after load', res['load'])
    # A: kill the monster on plate A
    e.w16(r3m.oaddr(ix['mon']) + 0x20, 0)
    e.wait_ticks(200)
    res['A_dead'] = dict(plate=r3m.plate(e, ix['A']), mon_type=e.s16(r3m.oaddr(ix['mon'])))
    log('A after kill', res['A_dead'])
    # Q3: ration onto the plate edge / pit reach; wake plate from the west
    put_at(e, ix['fq'], 20.75, 12.5)
    e.wait_ticks(10)
    res['Q3_placed'] = dict(plate=r3m.plate(e, ix['Q3']), food=OA.pos(e, ix['fq']))
    log('Q3 placed', res['Q3_placed'])
    r3m.route(e, 3, [(18.0, 9.5), (18.0, 12.5), (19.875, 12.5)])
    e.wait_ticks(10)
    res['Q3_plate_woken'] = dict(plate=r3m.plate(e, ix['Q3']), m3=OA.pos(e, 3), food=OA.pos(e, ix['fq']))
    log('Q3 plate woken', res['Q3_plate_woken'])
    r3m.route(e, 3, [(18.0, 12.5), (18.0, 9.5), (24.0, 9.5), (24.0, 12.5)])
    e.wait_ticks(10)
    log('Q3 before pit wake', r3m.plate(e, ix['Q3']), OA.pos(e, ix['fq']))
    e.set_warp(False)
    OA.walk(e, 3, 21.875, 12.5)
    rows = r3m.poll(e, log, dict(plate=lambda: r3m.plate(e, ix['Q3']), food=lambda: OA.pos(e, ix['fq']),
                                 pit07=lambda: hex(e.r8(r3m.oaddr(ix['pitq']) + 7)),
                                 pit28=lambda: e.r8(r3m.oaddr(ix['pitq']) + 0x28), m3=lambda: OA.pos(e, 3),
                                 m3scr=lambda: e.r8(r3m.oaddr(3) + 0x1C)), 40, 'Q3')
    e.set_warp(True)
    e.wait_ticks(100)
    res['Q3_after'] = dict(plate=r3m.plate(e, ix['Q3']), food=OA.pos(e, ix['fq']), m3=OA.pos(e, 3), rows=rows)
    log('Q3 after', res['Q3_after']['plate'], res['Q3_after']['food'], res['Q3_after']['m3'])
    e.shot('q3_after.png')
    r3m.route(e, 3, [(24.0, 12.5), (24.0, 9.5), (6.0, 9.5)])
    # D: ration onto pit D, wake the pit from the east
    put_at(e, ix['fd'], 22.5, 18.5)
    e.wait_ticks(10)
    log('D placed', r3m.plate(e, ix['D']), OA.pos(e, ix['fd']))
    r3m.route(e, 2, [(26.0, 9.5), (26.0, 18.5)])
    e.set_warp(False)
    OA.walk(e, 2, 23.125, 18.5)
    rows = r3m.poll(e, log, dict(plate=lambda: r3m.plate(e, ix['D']), food=lambda: OA.pos(e, ix['fd']),
                                 h=lambda: e.r8(r3m.oaddr(ix['fd']) + 6),
                                 pit28=lambda: e.r8(r3m.oaddr(ix['pitd']) + 0x28), m2=lambda: OA.pos(e, 2)), 40, 'D')
    e.set_warp(True)
    e.wait_ticks(150)
    res['D_after_pit'] = dict(plate=r3m.plate(e, ix['D']), food=OA.pos(e, ix['fd']), rows=rows)
    log('D after pit +150', res['D_after_pit']['plate'], res['D_after_pit']['food'])
    r3m.route(e, 2, [(26.0, 18.5), (26.0, 9.5), (6.5, 9.5)])
    # E: teleporter lane, settled since load
    res['E_before'] = dict(plate=r3m.plate(e, ix['E']), food=OA.pos(e, ix['fe']),
                           f14=hex(e.r8(r3m.oaddr(ix['fe']) + 0x14)), transit=e.r8(r3m.oaddr(ix['fe']) + 9))
    log('E (ration teleported onto plate at load)', res['E_before'])
    # D: wake the plate with member 1 from 0xA0 north
    r3m.route(e, 1, [(30.5, 9.5)])
    e.set_warp(False)
    OA.walk(e, 1, 30.5, 19.875)
    rows = r3m.poll(e, log, dict(plate=lambda: r3m.plate(e, ix['D']), m1=lambda: OA.pos(e, 1)), 120, 'Dwake')
    e.set_warp(True)
    res['D_woken'] = dict(plate=r3m.plate(e, ix['D']), m1=OA.pos(e, 1), rows=rows)
    log('D woken', res['D_woken']['plate'])
    r3m.route(e, 1, [(30.5, 9.5), (7.0, 9.5)])
    e.wait_ticks(20)
    res['before_leave'] = plates(e)
    log('before leaving', res['before_leave'])
    e.shot('before_leave.png')
    # leave to level 2
    ok = OA.go_through_exit(e, log, ex_xy=(4.5, 20.5))
    res['left'] = dict(ok=bool(ok), level=e.r16(r3m.CUR_LEVEL))
    if not ok:
        e.shot('no_exit.png')
        return res
    e.wait_ticks(30)
    st = e.find_obj(L2_STAIRS)
    log('level 2 stairs index', st, OA.pos(e, st) if st is not None else None, 'party', [OA.pos(e, m) for m in range(4)])
    sa = r3m.oaddr(st)
    log('stairs +0x12', e.r16(sa + 0x12), 'dest', e.r16(sa + 0x16) / 256, e.r16(sa + 0x18) / 256)
    e.w16(sa + 0x16, cell(4.5)); e.w16(sa + 0x18, cell(16.5))
    e.shot('level2.png')
    ok = OA.go_through_exit(e, log, ex_xy=(1.5, 0.5))
    res['back'] = dict(ok=bool(ok), level=e.r16(r3m.CUR_LEVEL), tick=e.ticks())
    if not ok:
        e.shot('no_back.png')
        return res
    res['after_reentry_10'] = plates(e)
    log('after re-entry (+10 ticks)', res['after_reentry_10'])
    e.wait_ticks(60)
    res['after_reentry_70'] = plates(e)
    res['foods'] = {k: OA.pos(e, e.find_obj(v)) for k, v in dict(fc=FC, fd=FD, fe=FE).items()}
    log('after re-entry (+70 ticks)', res['after_reentry_70'], res['foods'], 'party', [OA.pos(e, m) for m in range(4)])
    e.shot('reentry.png')
    return res
