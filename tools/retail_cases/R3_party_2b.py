"""R3_party_2b: the re-entry half of R3_party_2, timed. Dagger B is put on the unwoken pit, member 3
goes up the stairs alone, its portrait is clicked (level 2), then member 0's (back to level 1). From
the second click on, the dagger, the pit's +0x07/+0x28, cur_level and the tick counter are polled
every millisecond: does the dagger fall during the silent settling ticks of level_enter
($18000 level_settle_ticks) or after them?

    .venv/bin/python tools/retail_cases/R3_party_2b.py --slot 11 --work DIR
"""
import os, sys, time
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
import R3_party_2 as p
from testmap import cell
r1 = p.r1

level = p.level


def run(e, log):
    res = {}
    e.wait_ticks(10)
    res['put_B'] = p.put_on_pit(e, p.DB)
    e.wait_ticks(60)
    p.st(e, '1_B_60_ticks', log, res, p.DB)
    e.w16(e.obj_addr(3) + 2, cell(59.75)); e.w16(e.obj_addr(3) + 4, cell(2.75))
    time.sleep(0.5)
    e.command(0, 3, cell(59.5), cell(0.5))
    e.wait_until(lambda: e.r8(r1.AWAY) & 8, timeout=60)
    e.wait_ticks(10)
    r1.click_portrait(e, 3)
    e.wait_until(lambda: e.r16(r1.CUR_LEVEL) == 1, timeout=60)
    e.wait_ticks(10)
    p.st(e, '2_on_level2', log, res, p.DB)
    e.set_warp(False); time.sleep(1)
    t_sw = e.ticks()
    x, y = r1.portrait_xy(e, 0)
    e.mouse_to(x + 24, y + 30, tol=1)
    e.click()
    rows, last = [], None
    t0 = time.time()
    while time.time() - t0 < 12:
        lvl = e.r16(r1.CUR_LEVEL)
        i = e.find_obj(p.DB)
        d = (e.pos(i), e.rd(e.obj_addr(i) + 0x1B, 1)[0]) if i is not None else None
        pi = e.find_obj(p.PIT_ID)
        pt = (hex(e.r8(e.obj_addr(pi) + 7)), e.r8(e.obj_addr(pi) + 0x28)) if (pi is not None and lvl == 0) else None
        s = (lvl, d, pt, e.r8(0x358D9))
        if s != last:
            rows.append((round(time.time() - t0, 3), e.ticks() - t_sw) + s)
            last = s
        time.sleep(0.001)
    res['timeline_t_tick_level_dagger_pit_358d9'] = rows
    log('timeline', rows)
    e.set_warp(True)
    p.st(e, '3_end', log, res, p.DB)
    return res


if __name__ == '__main__':
    r1.main(sys.modules[__name__])
