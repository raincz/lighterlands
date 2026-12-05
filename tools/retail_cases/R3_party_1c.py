"""R3_party_1c: R3_party_1b again with a filler record (a ration in a far corner) as object 4, so
both monsters sit at index >= 5. In R3_party_1b the penned monster was object 4, and
ui_cmd_attack ($AFBA: cmpi.l #$44F10 = object 5; bcs -> command 0) turned every attack click on it
into a walk. Also logs ui_target_object ($B19A) right after the examine press.

    .venv/bin/python tools/retail_run.py tools/retail_cases/R3_party_1c.py --slot 10 --work DIR
"""
import os, sys, time, importlib.util
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from testmap import Level, retail_record
import R3_party_1b as b

WARP = False


def level():
    lv = Level()
    lv.room(6, 6, 24, 24)
    lv.start = (10, 15)
    lv.add(retail_record('tfood'), 23.5, 23.5, loose=True, visible=True, x26=0x7F20)   # object 4
    lv.add(b.mg.penned(retail_record('monster1'), *b.CUT_XY, 250, b.CUT))
    lv.add(b.cb.monster(retail_record('monster1'), *b.FULL_XY, 250, b.FULL))
    lv.add(retail_record('tfood'), 9.5, 17.5, loose=True, visible=True, x26=b.FOOD)
    return lv


def run(e, log):
    res = {}
    e.wait_ticks(10)
    b.mg.tough(e, 250)
    cut, food = e.find_obj(b.CUT), e.find_obj(b.FOOD)
    res['idx'] = dict(cut=cut, full=e.find_obj(b.FULL), food=food)
    for hold in (False, True, False, True):
        b.go_beside(e, b.CUT_XY)
        e.w16(e.obj_addr(cut) + 0x20, 250)
        res.setdefault('CUT_hold' if hold else 'CUT_click', []).append(
            b.trial(e, log, 'CUT_hold' if hold else 'CUT_click', cut, hold))
    e.issue(lambda: e.walk(0, 10.5, 17.5), 0)
    e.wait_ticks(30)
    e.set_mode(0xA)
    ok = e.mouse_to(*e.screen_of(*e.pos(food)), tol=0)
    time.sleep(0.3)
    e.w8(e.ctrl(0) + 0x40, 10)
    food0 = e.r8(e.ctrl(0) + 0x40)
    e.button(1, down=True)
    time.sleep(0.1)
    tgt = hex(e.r32(0xB19A))
    w = b.r3.watch(e, 2.0)
    e.button(1, down=False)
    w2 = b.r3.watch(e, 3.0)
    res['EX_hold'] = dict(mouse_ok=ok, mouse=e.mouse(), target=tgt, food_rec=hex(e.obj_addr(food)),
                          enqueues=w['enqueues'], modes=[r[2] for r in w['rows']], after=w2['enqueues'],
                          food=(food0, e.r8(e.ctrl(0) + 0x40)), food_obj_type=e.s16(e.obj_addr(food)),
                          mode_end=e.r16(b.r3.UI + 0x112))
    log('EX', res['EX_hold'])
    return res
