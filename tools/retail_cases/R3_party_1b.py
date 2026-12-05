"""R3_party_1b (follow-up to R3_party_1): does a held attack button change the swing cadence?

R3_party_1 A/B: against a penned monster (aggression 0, the member outside its territory: every
blow is cut short, combat.md) a single click punched every 9 ticks (E), a held button every 6.
Reading: ui_cmd_attack ($AF90) queues command 6 on every frame the button is down; cmd_process
runs it whenever the leader's script is < 2, i.e. in the re-arrive walk between cut blows, and
cmd_attack_melee ($13736) writes word 0 to +0x10/+0x11. A cut blow leaves the tick period at 1
(the end handler's clr.w $10 at $1081C is skipped), so a click leaves the member ticking every 2nd
game tick, and the held button resets it to every tick.

Here, with fists, the member standing due west of each monster (direction E):
  CUT  penned monster1 (aggression 0, 1x1 territory): click (8 s watch), then hold 8 s
  FULL a monster in melee (whole-level territory, _combat.monster): click 8 s, hold 8 s
  EX   examine cursor held 2 s on a ration (one command, cursor mode 0 after: $ACD6-$ACE0)
Between trials the leader is stopped by a walk one cell west and walked back.
Swing starts = the leader's script turning $12 (punch); blows = monster HP drops.

    .venv/bin/python tools/retail_run.py tools/retail_cases/R3_party_1b.py --slot 10 --work DIR
"""
import os, time, importlib.util
from testmap import Level, retail_record, cell
HERE = os.path.dirname(os.path.abspath(__file__))
def _load(n, f):
    s = importlib.util.spec_from_file_location(n, os.path.join(HERE, f)); m = importlib.util.module_from_spec(s)
    s.loader.exec_module(m); return m
r3 = _load('r3', '_r3_party.py')
mg = _load('mg', '_magic.py')
cb = _load('cb', '_combat.py')

WARP = False
CUT, FULL, FOOD = 0x7E01, 0x7E02, 0x7F11
CUT_XY, FULL_XY = (12.5, 10.5), (12.5, 20.5)


def level():
    lv = Level()
    lv.room(6, 6, 24, 24)
    lv.start = (10, 15)
    lv.add(mg.penned(retail_record('monster1'), *CUT_XY, 250, CUT))
    lv.add(cb.monster(retail_record('monster1'), *FULL_XY, 250, FULL))
    lv.add(retail_record('tfood'), 9.5, 17.5, loose=True, visible=True, x26=FOOD)
    return lv


def go_beside(e, xy):
    """leader to 1 cell west of the monster (setup walk), wait until idle"""
    e.issue(lambda: e.walk(0, xy[0] - 1.0, xy[1]), 0)
    e.wait_ticks(5)
    e.wait_until(lambda: e.idle(0) and not (e.r8(e.obj_addr(0) + 0x14) & 2), timeout=60)
    e.wait_ticks(5)


def swings(w):
    out, prev = [], None
    for r in w['rows']:
        if r[3] == 0x12 and prev != 0x12:
            out.append(r[1])
        prev = r[3]
    return out


def trial(e, log, tag, mon, hold):
    hp = lambda: e.r16(e.obj_addr(mon) + 0x20)
    e.set_mode(6)
    e.mouse_to(*e.screen_of(*e.pos(mon)), tol=0)
    time.sleep(0.3)
    h0 = hp()
    if hold:
        e.button(1, down=True)
        w = r3.watch(e, 8.0, extra=hp)
        e.button(1, down=False)
    else:
        e.click()
        w = r3.watch(e, 8.0, extra=hp)
    sw = swings(w)
    res = dict(swing_ticks=sw, gaps=[b - a for a, b in zip(sw, sw[1:])], hp=(h0, hp()), enqueues=w['enqueues'],
               ticks=w['ticks'], period_after=e.r8(e.obj_addr(0) + 0x10), modes=sorted({r[2] for r in w['rows']}))
    log(tag, res)
    # stop: a walk one cell west
    e.wait_ticks(3)
    e.issue(lambda: e.walk(0, e.pos(0)[0] - 1.0, e.pos(0)[1]), 0)
    e.wait_ticks(20)
    return res


def run(e, log):
    res = {}
    e.wait_ticks(10)
    mg.tough(e, 250)
    cut, full, food = e.find_obj(CUT), e.find_obj(FULL), e.find_obj(FOOD)
    for name, mon, xy in (('CUT', cut, CUT_XY), ('FULL', full, FULL_XY)):
        for hold in (False, True):
            go_beside(e, xy)
            res[f'{name}_{"hold" if hold else "click"}'] = trial(e, log, f'{name}_{"hold" if hold else "click"}', mon, hold)
    # examine held on the ration
    e.issue(lambda: e.walk(0, 10.5, 17.5), 0)
    e.wait_ticks(30)
    e.set_mode(0xA)
    e.mouse_to(*e.screen_of(*e.pos(food)), tol=0)
    time.sleep(0.3)
    e.w8(e.ctrl(0) + 0x40, 10)
    food0 = e.r8(e.ctrl(0) + 0x40)
    e.button(1, down=True)
    w = r3.watch(e, 2.0)
    e.button(1, down=False)
    w2 = r3.watch(e, 2.0)
    res['EX_hold'] = dict(enqueues=w['enqueues'], modes=[r[2] for r in w['rows']], after=w2['enqueues'],
                          food=(food0, e.r8(e.ctrl(0) + 0x40)), food_obj_type=e.s16(e.obj_addr(food)),
                          mode_end=e.r16(r3.UI + 0x112))
    log('EX', res['EX_hold'])
    e.shot('r3p1b-end.png')
    return res
