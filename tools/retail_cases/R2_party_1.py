"""R2_party_1 (party.md open list, "Bones moved without carrying"): bones that reach another
level on their own (here: thrown into a pit) -- does the dead member's level follow, is it away,
and after a revival there does the next level entry move it back?

Code: tpit+$194..$1A6 calls api_9a (contents_follow $13D4A) on whatever it moved; for bones
(type 12) contents_follow writes the member's position and +0x1B, ctrl +0x5C = cur_level + rel,
then party_level_arrive $11D48 (away bit; a new leader if it was the leader; all four away ->
level switch). ttele does the same (ttele+$342..$35C), and so do a thrown flight ($DA6A), a
monster's carry ($FD38) and a transit end ($FD74).

Lab: room x 44..62, y 0..14 on level 1 (retail level 1's stairs corner kept for orientation);
a pit (retail tpit 10085) at (55.5, 6.5) sending to level 2 (index 1) at (2.25, 3.125), the spot
level 1's stairs 10029 send to.
1. Member 3's HP is poked to 0; it dies and leaves bones at (52.x, 6.x).
2. Member 1 takes the bones and throws them onto the pit (fallback: put them down on it from one
   cell west, then wake the pit by setting its +0x07 bit 7, as a touch or its level-entry INIT
   tpit+$4C does; a put-down does not touch it).
3. Member 3's record, ctrl +0x5C, the away and dead masks and the leader are logged.
4. Portrait 3 clicked (a dead member can be made leader): the game should go to level 2.
5. Member 3's HP poked to 1 (the bones' tick revives it, as an altar's HP 1 does).
6. Portrait 0 clicked: back to level 1. Does member 3 stay on level 2?

    .venv/bin/python tools/retail_run.py tools/retail_cases/R2_party_1.py --slot 10 --work DIR
"""
import os, time, importlib.util
from testmap import Level, retail_record, cell
_s = importlib.util.spec_from_file_location('r2', os.path.join(os.path.dirname(os.path.abspath(__file__)), '_r2_party.py'))
r2 = importlib.util.module_from_spec(_s); _s.loader.exec_module(r2)
r1 = r2.r1

PIT = (55.5, 6.5)
PIT_ID = 0x7F21


def level():
    lv = Level()
    lv.room(44, 0, 62, 14)
    lv.start = (52, 6)
    lv.add(retail_record(id=10029), 59.5, 0.5, x26=0x7F14)
    lv.add(retail_record(id=10085), *PIT, visible=True, x12=1, x16=0x240, x18=0x320, x26=PIT_ID)
    return lv


def st(e, label, log, res):
    b = r2.bones_of(e, 3)
    s = dict(**r1.party_state(e), m3=r1.member_state(e, 3),
             bones=dict(idx=b, pos=e.pos(b), lv1b=e.rd(e.obj_addr(b) + 0x1B, 1)[0],
                        s14=hex(e.r8(e.obj_addr(b) + 0x14))) if b is not None else None,
             m3_food_cd=e.r16(e.ctrl(3) + 0x8A))
    res[label] = s
    log(label, s)
    return s


def run(e, log):
    res = {}
    e.wait_ticks(10)
    pit = e.find_obj(PIT_ID)
    res['pit'] = dict(idx=pit, rec=e.obj(pit).hex())
    st(e, '0_start', log, res)
    e.w16(e.obj_addr(3) + 0x20, 0)
    e.wait_until(lambda: e.r8(r1.DEAD) & 8, timeout=60); e.wait_ticks(20)
    st(e, '1_m3_dead', log, res)
    b = r2.bones_of(e, 3)
    ok = e.issue(lambda: e.take(1, b), 1)
    e.wait_until(lambda: e.hand(1) == b, timeout=60)
    res['took'] = dict(ok=ok, hand=e.hand(1))
    e.wait_ticks(5)
    st(e, '2_m1_carries', log, res)
    # throw onto the pit from where member 1 stands
    res['m1_pos_before_throw'] = e.pos(1)
    ok = e.issue(lambda: e.throw(1, *PIT), 1)
    res['throw_taken'] = ok
    e.wait_until(lambda: e.rd(e.obj_addr(b) + 0x1B, 1)[0] != 0 or (e.hand(1) != b and e.r8(e.obj_addr(b) + 6) == 0),
                 timeout=30, poll=0.01)
    e.wait_ticks(10)
    s = st(e, '3_after_throw', log, res)
    if not s['bones'] or s['bones']['lv1b'] == 0:
        # fallback: put them down on the pit from one cell west
        if e.hand(1) != b:
            e.issue(lambda: e.take(1, b), 1)
            e.wait_until(lambda: e.hand(1) == b, timeout=60)
        wx, wy = PIT[0] - 1.0, PIT[1]
        cx, cy = cell(PIT[0]), cell(PIT[1])
        import struct
        e.issue(lambda: e.enqueue(2, struct.pack('>HHHHHH', 1, cell(wx), cell(wy), 0, cx, cy)), 1)
        e.wait_ticks(40)
        st(e, '3b_after_put', log, res)
        if e.rd(e.obj_addr(b) + 0x1B, 1)[0] == 0:
            # a put-down does not touch the pit; wake it as a touch (or its INIT at level entry,
            # tpit+$4C) does: +0x07 bit 7 -> 4 scan ticks (tpit+$58..$6E)
            pa = e.obj_addr(pit)
            e.w8(pa + 7, e.r8(pa + 7) | 0x80)
            e.wait_ticks(10)
            st(e, '3c_after_pit_wake', log, res)
    e.shot('r2p1-after.png')
    e.wait_ticks(30)
    st(e, '4_settled', log, res)
    r1.click_portrait(e, 3)
    e.wait_until(lambda: e.r16(r1.CUR_LEVEL) == 1, timeout=60); e.wait_ticks(20)
    st(e, '5_level2_via_portrait3', log, res)
    e.shot('r2p1-level2.png')
    e.w16(e.obj_addr(3) + 0x20, 1)
    e.wait_until(lambda: e.s16(e.obj_addr(3)) == 0, timeout=30); e.wait_ticks(30)
    st(e, '6_revived_on_level2', log, res)
    e.shot('r2p1-revived.png')
    r1.click_portrait(e, 0)
    e.wait_until(lambda: e.r16(r1.CUR_LEVEL) == 0, timeout=60); e.wait_ticks(30)
    st(e, '7_back_on_level1', log, res)
    e.wait_ticks(100)
    st(e, '8_100_ticks_later', log, res)
    r1.click_portrait(e, 3)
    e.wait_until(lambda: e.r16(r1.CUR_LEVEL) == 1, timeout=60); e.wait_ticks(20)
    st(e, '9_level2_again', log, res)
    return res
