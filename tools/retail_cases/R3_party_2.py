"""R3_party_2 (party.md open list, "Items on an unwoken pit"; movement.md "whether a re-entry runs
them again"): an item put down on a pit lies there until the pit is woken (+0x07 bit 7). Does a
save, a load, or leaving and re-entering the level drop it through?

Code read: the level loader runs objects_setup_level ($3734 -> objects_init_level $3766, the
module INIT of every record with +0x1B = 0 and not carried) on every level load, so tpit's INIT
(tpit+$4C, sets +0x07 bit 7) runs at each re-entry and after a load. game_save ($159E8) packs
(level_store_objects), writes, then unpacks (level_unpack_objects $36A4, objects_rebase_level
$12FA) without calling the INITs.

Lab (as R2_party_1): room x 44..62, y 0..14; stairs 10029 (to level 2) at (59.5, 0.5); retail pit
10085 at (55.5, 6.5) sending to level 2 (index 1) at (2.25, 3.125); daggers A and B near the start.
1. Member 0 is handed dagger A (setup poke) and puts it on the pit from one cell west (command 2,
   as R2_party_1). 60 ticks watched (control: stays).
2. Save from the inventory onto a blank disk; 80 ticks watched in the inventory (ticks run there).
3. Load (Help pressed): where is dagger A?
4. Dagger B is put on the pit the same way; 60 ticks watched. Member 3 walks into the stairs alone
   (P6); its portrait is clicked (switch to level 2), then member 0's (back to level 1). Where is
   dagger B right after the re-entry?

    .venv/bin/python tools/retail_cases/R3_party_2.py --slot 11 --work DIR
"""
import os, sys, time, struct, importlib.util
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
from testmap import Level, retail_record, cell
HERE = os.path.dirname(os.path.abspath(__file__))
_s = importlib.util.spec_from_file_location('r3', os.path.join(HERE, '_r3_party.py'))
r3 = importlib.util.module_from_spec(_s); _s.loader.exec_module(r3)
r1 = r3.r1
import R1_party_5 as p5  # noqa: E402  (save/load UI sequence)

SAVE_DISK = True
PIT = (55.5, 6.5)
PIT_ID, DA, DB = 0x7F21, 0x7F30, 0x7F31


def level():
    lv = Level()
    lv.room(44, 0, 62, 14)
    lv.start = (52, 6)
    lv.add(retail_record(id=10029), 59.5, 0.5, x26=0x7F14)
    lv.add(retail_record(id=10085), *PIT, visible=True, x12=1, x16=0x240, x18=0x320, x26=PIT_ID)
    d = retail_record('tdagger')
    lv.add(d, 50.5, 9.5, loose=True, visible=True, x26=DA)
    lv.add(d, 50.5, 10.5, loose=True, visible=True, x26=DB)
    return lv


def item(e, id_):
    i = e.find_obj(id_)
    if i is None:
        return None
    a = e.obj_addr(i)
    return dict(idx=i, type=e.s16(a), pos=e.pos(i), h=e.r8(a + 6), lv1b=struct.unpack('b', e.rd(a + 0x1B, 1))[0],
                s14=hex(e.r8(a + 0x14)), transit=e.r8(a + 9))


def pit(e):
    i = e.find_obj(PIT_ID)
    a = e.obj_addr(i)
    return dict(idx=i, b07=hex(e.r8(a + 7)), b28=e.r8(a + 0x28))


def st(e, label, log, res, *ids):
    s = dict(t=e.ticks(), level=e.r16(r1.CUR_LEVEL), pit=pit(e) if e.r16(r1.CUR_LEVEL) == 0 else None,
             **{hex(i): item(e, i) for i in ids})
    res[label] = s
    log(label, s)
    return s


def put_on_pit(e, id_):
    i = e.find_obj(id_)
    e.give(0, i)
    wx, wy = PIT[0] - 1.0, PIT[1]
    ok = e.issue(lambda: e.enqueue(2, struct.pack('>HHHHHH', 0, cell(wx), cell(wy), 0, cell(PIT[0]), cell(PIT[1]))), 0)
    e.wait_until(lambda: e.hand(0) != i, timeout=60)
    return ok


def run(e, log):
    res = {}
    e.wait_ticks(10)
    st(e, '0_start', log, res, DA, DB)
    res['put_A'] = put_on_pit(e, DA)
    e.wait_ticks(2)
    st(e, '1_A_put', log, res, DA)
    e.wait_ticks(60)
    st(e, '1b_A_60_ticks', log, res, DA)
    # save
    p5.open_inventory(e)
    e.click_at(*p5.DISK_BUTTON); time.sleep(1.5)
    e.key('F6'); time.sleep(1)
    e.click_at(*p5.SAVE_BTN); time.sleep(4)
    e.click_at(*p5.DLG_LEFT); time.sleep(4)
    e.click_at(*p5.RETRY); time.sleep(10)
    e.shot('r3p2-saved.png')
    res['save_adf_nonzero'] = sum(1 for b in open(os.path.join(e.work, 'save.adf'), 'rb').read() if b)
    e.key('Return'); time.sleep(1.5)
    st(e, '2_after_save', log, res, DA)
    e.wait_ticks(80)
    st(e, '2b_after_save_80', log, res, DA)
    # load
    e.set_warp(False); time.sleep(1)
    res['load'] = p5.do_load(e, log, 'load', True)
    for _ in range(3):
        time.sleep(1.5); e.key('Return')
    e.set_warp(True)
    e.wait_ticks(1)
    st(e, '3_after_load', log, res, DA)
    e.wait_ticks(30)
    st(e, '3b_after_load_30', log, res, DA)
    e.shot('r3p2-loaded.png')
    # re-entry
    res['put_B'] = put_on_pit(e, DB)
    e.wait_ticks(60)
    st(e, '4_B_60_ticks', log, res, DA, DB)
    e.w16(e.obj_addr(3) + 2, cell(59.75)); e.w16(e.obj_addr(3) + 4, cell(2.75))
    time.sleep(0.5)
    e.command(0, 3, cell(59.5), cell(0.5))
    e.wait_until(lambda: e.r8(r1.AWAY) & 8, timeout=60)
    e.wait_ticks(10)
    st(e, '5_m3_away', log, res, DB)
    r1.click_portrait(e, 3)
    e.wait_until(lambda: e.r16(r1.CUR_LEVEL) == 1, timeout=60)
    e.wait_ticks(10)
    st(e, '6_on_level2', log, res, DB)
    r1.click_portrait(e, 0)
    e.wait_until(lambda: e.r16(r1.CUR_LEVEL) == 0, timeout=60)
    st(e, '7_back_on_level1', log, res, DB)
    e.wait_ticks(20)
    st(e, '7b_back_20', log, res, DB)
    e.shot('r3p2-reentered.png')
    return res


if __name__ == '__main__':
    r1.main(sys.modules[__name__])
