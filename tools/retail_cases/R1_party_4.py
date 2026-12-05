"""R1_party_4 (party.md "Dead member away after a switch"): once a dead member left behind is
marked away by a level switch, does carrying its bones to another level bring it along, and does
an altar there revive it properly?

Code: party_carry_level ($11C7C, from party_level_arrive $11D48) gives carried bones' member the
carrier's +0x1B, sets its away bit and its ctrl +0x5C ($11C9C-$11CBE); every level entry re-runs
party_level_arrive for all four ($11C40, called at $17FD0), clearing the away bit of each member
whose ctrl +0x5C is the new level.

Lab level 1 around retail level 1's stairs corner: room x 44..62, y 0..14; stairs 10029 (to level
2) at (59.5,0.5); level 2's stairs 10032 come back to (61.6,0.5). Altar 10478 (north wall) at
(62.5,0.0), east of the arrival spot so the walk to it does not cross the stairs.
1. Members 1 and 3 go down; members 0 and 2 stay. Portrait 1 clicked: the game goes to level 2.
2. Member 3's HP is poked to 0 (death runs untouched, bones appear).
3. Portrait 0 clicked: back to level 1 (member 3 left behind: away?). Portrait 1: level 2 again.
4. Member 1 takes the bones and climbs the stairs up: the game follows (all away).
5. Member 1 uses the bones on the altar. Member 3's record, away bit, ctrl +0x5C and food
   countdown are logged, then a further level round trip checks it stays with the party.

    .venv/bin/python tools/retail_run.py tools/retail_cases/R1_party_4.py --slot 11 --work DIR
"""
import os, sys, time, struct, importlib.util
from testmap import Level, retail_record, cell
_s = importlib.util.spec_from_file_location('r1', os.path.join(os.path.dirname(os.path.abspath(__file__)), '_r1_party.py'))
r1 = importlib.util.module_from_spec(_s); _s.loader.exec_module(r1)

ALTAR_ID = 0x7F01
STAIRS = (59.5, 0.5)
UP_L2 = (1.5, 0.5)


def level():
    lv = Level()
    lv.room(44, 0, 62, 14)
    lv.start = (52, 6)
    lv.add(retail_record(id=10029), *STAIRS, x26=0x7F14)
    lv.add(retail_record(id=10478), 62.5, 0.0, x26=ALTAR_ID)   # east of the arrival: the path must not cross the stairs
    return lv


def st(e, label, log, res):
    s = dict(**r1.party_state(e), m3=r1.member_state(e, 3), m1=r1.member_state(e, 1),
             m3_food_cd=e.r16(e.ctrl(3) + 0x8A))
    res[label] = s
    log(label, s)
    return s


def bones_idx(e):
    for i in range(4, e.nobj()):
        if e.s16(e.obj_addr(i)) == 12:
            return i
    return None


def run(e, log):
    res = {}
    e.wait_ticks(10)
    for m in (1, 3):
        e.command(0, m, cell(STAIRS[0]), cell(STAIRS[1])); time.sleep(0.3)
    e.wait_until(lambda: e.r8(r1.AWAY) == 0x0A, timeout=90)
    e.wait_ticks(10)
    st(e, '1_split', log, res)
    r1.click_portrait(e, 1)
    e.wait_until(lambda: e.r16(r1.CUR_LEVEL) == 1, timeout=60); e.wait_ticks(20)
    st(e, '2_on_level2', log, res)
    e.w16(e.obj_addr(3) + 0x20, 0)
    e.wait_until(lambda: e.r8(r1.DEAD) & 8, timeout=60); e.wait_ticks(20)
    b = bones_idx(e)
    res['bones'] = dict(idx=b, pos=e.pos(b) if b else None)
    st(e, '3_m3_dead', log, res)
    r1.click_portrait(e, 0)
    e.wait_until(lambda: e.r16(r1.CUR_LEVEL) == 0, timeout=60); e.wait_ticks(20)
    st(e, '4_back_on_level1_bones_left_behind', log, res)
    e.wait_ticks(200)
    st(e, '4b_200_ticks_later', log, res)
    r1.click_portrait(e, 1)
    e.wait_until(lambda: e.r16(r1.CUR_LEVEL) == 1, timeout=60); e.wait_ticks(20)
    st(e, '5_level2_again', log, res)
    b = bones_idx(e)
    ok = e.issue(lambda: e.take(1, b), 1)
    e.wait_until(lambda: e.hand(1) is not None and e.s16(e.obj_addr(e.hand(1))) == 12, timeout=60)
    res['took_bones'] = dict(ok=ok, hand=e.hand(1))
    st(e, '6_m1_carries_bones', log, res)
    res['walk_up_taken'] = e.issue(lambda: e.walk(1, *UP_L2), 1)
    e.wait_until(lambda: e.r16(r1.CUR_LEVEL) == 0, timeout=90); e.wait_ticks(30)
    st(e, '7_carried_up_to_level1', log, res)
    e.shot('r1p4-carried-up.png')
    al = e.find_obj(ALTAR_ID)
    ok = e.issue(lambda: e.use_on(1, al), 1)
    res['use_on_altar'] = ok
    e.wait_until(lambda: e.s16(e.obj_addr(3)) == 0, timeout=60)
    e.wait_ticks(20)
    st(e, '8_revived', log, res)
    res['altar_charges'] = e.r16(e.obj_addr(al) + 0x12)
    e.shot('r1p4-revived.png')
    e.wait_ticks(150)
    st(e, '9_150_ticks_later', log, res)
    # round trip: everybody down and back up (the leader-level checks follow the party)
    for m in range(4):
        e.issue(lambda: e.walk(m, *STAIRS), m)
    e.wait_until(lambda: e.r16(r1.CUR_LEVEL) == 1, timeout=120); e.wait_ticks(40)
    st(e, '10_all_down_level2', log, res)
    e.shot('r1p4-level2-all.png')
    return res
