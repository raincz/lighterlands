"""R4_movement_2: does a spawned object inherit the weight (+0x1A) of the freed record it reuses?
(movement.md "Needs an emulator", round 4, Q2: what writes +0x1A at runtime.)

Code: only two instructions in main write +0x1A: objects_setup_level $3752 (module +0x26, at every
level load) and the bones allocation $11118 (tbones +0x26). No type module writes it. object_alloc
($11120) takes the first $FFFF record from index 4 and writes only +0x26 = $FFFF; the spell
handlers fill position, type, module etc. but not +0x1A. A freed record ($154CA: type $FFFF) keeps
its +0x1A. So a spell object placed in a dead monster's record should weigh what the monster did,
until the next level load resets it to the module's +0x26 (0 for every spell module).
A floor switch (tfswitch+$122) sums +0x1A of every overlapping object that is not hidden, on
another level, airborne (+0x06 != 0) or in transit; a MINE sits at height 0.

Level 1 (test), room x 2..34, y 8..24, start (4, 9). Record order: monster1 (152) at index 4,
penned at (20.5, 20.5); plate P1 (100..200) at (12.5, 12.5); plate P2 (100..200) at (16.5, 12.5);
two MINE scrolls. Steps:
 1  kill the monster1 (HP poke); wait until its record is freed ($FFFF) and log its +0x1A.
 2  the leader (magic level poked to 4) casts MINE at P1's centre: the mine should take index 4.
 3  the leader casts MINE at P2's centre: the mine takes a fresh record past the old table end.
 4  log both mines' +0x1A/+0x06. Member 1 wakes P1 from 0xA0 north ((12.5, 11.875): inside the
    plate's trigger box, outside its weighing box and the mine's 0x80 reach), member 2 wakes P2
    the same way. Expect: P1 pressed by the mine's stale 152, P2 stays released (mine weight 0).
 R4M2_PHASE=trip: instead of step 4, the party leaves by an exit (4.5, 20.5) to level 2 and comes
    back by its stairs 10032; the load rewrites +0x1A = module +0x26 (mine: 0) and the plates'
    INIT re-weighs. Expect: both mines weigh 0, both plates released. (The wake run's members were
    later killed by the mine when the formation walked them over it; the trip skips the wake.)
"""
import importlib.util, os, sys, time
_s = importlib.util.spec_from_file_location('r4m', os.path.join(os.path.dirname(os.path.abspath(__file__)), '_r4_movement.py'))
r4m = importlib.util.module_from_spec(_s); _s.loader.exec_module(r4m)
OA, oaddr = r4m.OA, r4m.oaddr
import _magic as MG
from testmap import Level, retail_record, cell, TYPE
from _monsters import monster

MON, P1, P2, S1, S2 = 0x7F01, 0x7F10, 0x7F11, 0x7F20, 0x7F21


def level():
    lv = Level()
    lv.room(2, 8, 34, 24)
    lv.start = (4, 9)
    lv.add(monster('monster1', 20.5, 20.5, MON, hp=200, state=3, c28=250, scan=250, terr=(20, 20, 1, 1),
                   hidden=False, period=1))
    plate = retail_record(id=10933)
    for id_, x in ((P1, 12.5), (P2, 16.5)):
        lv.add(plate, x, 12.5, x26=id_, x16=100, x18=200, x22=0xFFFF, x24=0xFFFF, x07=(0x80, 1), x14=(0, 1))
    lv.add(MG.scroll(3, S1), 5.5, 10.5)
    lv.add(MG.scroll(3, S2), 5.5, 11.5)
    lv.add_exit(4.5, 20.5, 2, (2.25, 3.125), id_=0x7F50)
    return lv


def mines(e):
    out = []
    for i in range(4, e.nobj()):
        if e.s16(oaddr(i)) == TYPE['mine']:
            a = oaddr(i)
            out.append(dict(idx=i, pos=OA.pos(e, i), w=e.r8(a + 0x1A), h=e.s16(a + 6) >> 8, h6=e.r8(a + 6)))
    return out


def run(e, log):
    res = {}
    e.wait_ticks(40)
    ix = {k: e.find_obj(v) for k, v in dict(mon=MON, P1=P1, P2=P2, S1=S1, S2=S2).items()}
    log('indices', ix, 'count', e.nobj())
    res['fresh_records_1A'] = {i: e.r8(oaddr(i) + 0x1A) for i in range(e.nobj(), e.nobj() + 4)}
    log('records past the table end: +0x1A', res['fresh_records_1A'], 'types', [hex(e.r16(oaddr(i))) for i in range(e.nobj(), e.nobj() + 4)])
    m = oaddr(ix['mon'])
    e.w16(m + 0x20, 0)
    e.wait_until(lambda: e.r16(m) == 0xFFFF, timeout=60)
    res['freed'] = dict(type=hex(e.r16(m)), w=e.r8(m + 0x1A), tick=e.ticks())
    log('monster record freed', res['freed'])
    MG.set_magic(e, 0, 4)
    MG.give(e, 0, ix['S1'])
    e.issue(lambda: MG.cast(e, 0, 12.5, 12.5, ix['S1']), 0)
    e.wait_ticks(40)
    log('after cast 1', mines(e))
    MG.give(e, 0, ix['S2'])
    e.issue(lambda: MG.cast(e, 0, 16.5, 12.5, ix['S2']), 0)
    e.wait_ticks(40)
    res['mines'] = mines(e)
    log('after cast 2', res['mines'], 'count', e.nobj())
    res['plates_before'] = {k: r4m.plate(e, ix[k]) for k in ('P1', 'P2')}
    log('plates before wake', res['plates_before'])
    if os.environ.get('R4M2_PHASE') == 'trip':
        return trip(e, log, res)
    r4m.route(e, 1, [(10.5, 9.5), (12.5, 9.5)])
    r4m.route(e, 2, [(16.5, 9.5)])
    OA.walk(e, 1, 12.5, 11.875)
    OA.walk(e, 2, 16.5, 11.875)
    rows = r4m.r3m.poll(e, log, dict(p1=lambda: r4m.plate(e, ix['P1']), p2=lambda: r4m.plate(e, ix['P2']),
                                     m1=lambda: OA.pos(e, 1), m2=lambda: OA.pos(e, 2)), 40, 'wake')
    e.wait_ticks(20)
    res['plates_after'] = {k: r4m.plate(e, ix[k]) for k in ('P1', 'P2')}
    res['mines_after'] = mines(e)
    log('plates after wake', res['plates_after'], res['mines_after'], 'm1', OA.pos(e, 1), 'm2', OA.pos(e, 2))
    e.shot('after_wake.png')
    return res


def trip(e, log, res):
    # PHASE=trip (instead of the wake): round trip to level 2 (exit) and back (level 2 stairs 10032, destination poked): the load
    # rewrites +0x1A = module +0x26 (mine: 0) and re-weighs every plate.
    ok = OA.go_through_exit(e, log, ex_xy=(4.5, 20.5))
    e.wait_ticks(30)
    st = oaddr(e.find_obj(10032))
    e.w16(st + 0x16, cell(4.5)); e.w16(st + 0x18, cell(16.5))
    ok2 = OA.go_through_exit(e, log, ex_xy=(1.5, 0.5))
    e.wait_ticks(40)
    j = {k: e.find_obj(v) for k, v in dict(P1=P1, P2=P2).items()}
    res['reentry'] = dict(ok=(bool(ok), bool(ok2)), level=e.r16(r4m.CUR_LEVEL),
                          plates={k: r4m.plate(e, j[k]) for k in j}, mines=mines(e))
    log('after re-entry', res['reentry'])
    return res
