"""P6: send one character down the stairs alone, then click its portrait. Lab level stairs (retail
10029, to level 2) at (27.5,13.5). Member 3 alone gets a walk command into the stairs; afterwards
the current level, away mask, leader and each member's +0x1B / food countdown are logged; then the
portrait of member 3 is clicked."""
import importlib.util, os, time
_s = importlib.util.spec_from_file_location('pa', os.path.join(os.path.dirname(os.path.abspath(__file__)), '_party-a.py'))
pa = importlib.util.module_from_spec(_s); _s.loader.exec_module(pa)
cell = pa.testmap.cell


def level():
    return pa.lab_level(torch=False, chest=False, sign=False, door=False)


def state(e):
    return dict(t=e.ticks(), level=e.r16(pa.CUR_LEVEL) + 1, away=e.r8(pa.AWAY), leader=e.r16(pa.LEADER),
                rel=[e.obj(m)[0x1B] for m in range(4)], pos=[pa.obj_xy(e, m) for m in range(4)],
                food_cd=[e.r16(e.ctrl(m) + 0x8A) for m in range(4)])


def run(e, log):
    res = {}
    e.command(0, 3, cell(27.5), cell(13.5))
    e.wait_until(lambda: e.r8(pa.AWAY) & 8, timeout=60)
    e.wait_ticks(30)
    res['after_climb'] = state(e); log('after climb', res['after_climb'])
    e.shot('p6-split.png')
    e.wait_ticks(200)
    res['after_climb_200'] = state(e); log('200 ticks later', res['after_climb_200'])
    x, y = pa.portrait_xy(e, 3); e.click_at(x + 24, y + 30)
    e.wait_until(lambda: e.r16(pa.CUR_LEVEL) == 1, timeout=60)
    e.wait_ticks(30)
    res['after_click'] = state(e); log('after click', res['after_click'])
    e.wait_ticks(200)
    res['after_click_200'] = state(e); log('200 ticks later', res['after_click_200'])
    e.shot('p6-switched.png')
    return res
