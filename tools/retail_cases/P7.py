"""P7: leave a dead member's bones behind and take the other three down the stairs: does the level
change? Setup poke: member 3 is killed by pending damage (ctrl +0x52 FORCE = 0, ctrl +0x44 = 200);
the death itself (script 3, bones, dead mask) runs untouched. Members 0-2 are then walked one by one
into the lab stairs (to level 2) with walk commands, as clicks would queue them."""
import importlib.util, os, time
_s = importlib.util.spec_from_file_location('pa', os.path.join(os.path.dirname(os.path.abspath(__file__)), '_party-a.py'))
pa = importlib.util.module_from_spec(_s); _s.loader.exec_module(pa)

STAIRS = (27.5, 13.5)


def level():
    return pa.lab_level(torch=False, chest=False, sign=False, door=False)


def state(e):
    return dict(t=e.ticks(), level=e.r16(pa.CUR_LEVEL) + 1, away=e.r8(pa.AWAY), dead=e.r8(pa.DEAD),
                leader=e.r16(pa.LEADER), unavail=e.r8(pa.UNAVAIL), mode=e.r16(pa.UI + 0x112),
                rel=[e.obj(m)[0x1b] for m in range(4)], types=[e.s16(e.obj_addr(m)) for m in range(4)])


def watch(e, log, secs, stop=None):
    last = None
    t0 = time.time()
    while time.time() - t0 < secs:
        s = state(e)
        k = {a: b for a, b in s.items() if a != 't'}
        if k != last:
            log(s); last = k
        if stop and stop(s):
            return s
        time.sleep(0.05)
    return state(e)


def run(e, log):
    res = {}
    c3 = e.ctrl(3)
    e.w8(c3 + 0x52, 0); e.w16(c3 + 0x44, 200)
    s = watch(e, log, 30, lambda s: s['dead'] & 8)
    e.wait_ticks(20)
    bones = [l for l in e.objs() if 'tbones' in l]
    log('bones', bones)
    res['after_death'] = state(e); res['bones'] = bones
    e.shot('p7-dead.png')
    for m in (0, 1, 2):
        e.command(0, m, pa.testmap.cell(STAIRS[0]), pa.testmap.cell(STAIRS[1]))
        watch(e, log, 40, lambda s, m=m: s['away'] & (1 << m) or s['level'] != 1)
        log(f'member {m} gone:', state(e))
        e.shot(f'p7-after-{m}.png')
    s = watch(e, log, 15)
    res['after_three'] = s
    e.shot('p7-end.png')
    # then click member 0's portrait (on level 2)
    x, y = pa.portrait_xy(e, 0)
    e.click_at(x + 24, y + 30)
    s = watch(e, log, 15)
    res['after_click_member0'] = s
    e.shot('p7-click0.png')
    return res
