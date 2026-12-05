"""R3_party_1 (party.md open list, "Held button, other commands"): ui_mode_walk queues a walk on
every frame the button is down. Do the other view-click handlers repeat while the button is held?

Code read: after cmd_enqueue, ui_mode_take ($B17A), ui_mode_main's use-on ($AE96) and the cast path
(ui_cast_refused $AF80, ui_book_rotate $AFFC) switch the cursor to mode 9 (ui_mode_wait_release
$AD3A, back to the saved mode on release); put/throw ($B59E..$B5B0) and examine ($ACD6..$ACE0) set
mode 0. ui_cmd_attack ($AF90..$AFD8) changes no mode, so an attack click (mode 6, empty or weapon
hand) should queue command 6 on every frame like a walk.

Lab: a closed room; a penned monster1 (HP 200, aggression 0) 2 cells east of the leader; a dagger
2 cells south. Normal speed. Each trial parks the game pointer, presses (and holds) the left
button, and polls the command queue (enqueues per command), the cursor mode and the leader's
script for a few seconds.
  A attack, button held 4 s        B attack, one 80 ms click (control)
  C take, held 3 s on the dagger   D throw, held 3 s (dagger in hand)
  E examine, held 2 s on the dagger

    .venv/bin/python tools/retail_run.py tools/retail_cases/R3_party_1.py --slot 10 --work DIR
"""
import os, time, importlib.util
from testmap import Level, retail_record
HERE = os.path.dirname(os.path.abspath(__file__))
_s = importlib.util.spec_from_file_location('r3', os.path.join(HERE, '_r3_party.py'))
r3 = importlib.util.module_from_spec(_s); _s.loader.exec_module(r3)
_s = importlib.util.spec_from_file_location('mg', os.path.join(HERE, '_magic.py'))
mg = importlib.util.module_from_spec(_s); _s.loader.exec_module(mg)

WARP = False
MON, DAGGER = 0x7E01, 0x7F10


def level():
    lv = Level()
    lv.room(6, 6, 24, 24)
    lv.start = (12, 15)
    lv.add(mg.penned(retail_record('monster1'), 14.5, 15.5, 200, MON))
    lv.add(retail_record('tdagger'), 12.5, 17.5, loose=True, visible=True, x26=DAGGER)
    return lv


def trial(e, log, tag, mode, point, hold, watch_s, extra):
    e.set_mode(mode)
    e.mouse_to(*e.screen_of(*point), tol=0)
    time.sleep(0.2)
    m0 = e.r16(r3.UI + 0x112)
    if hold:
        e.button(1, down=True)
        w1 = r3.watch(e, hold, extra=extra)
        e.button(1, down=False)
    else:
        e.click()
        w1 = None
    w2 = r3.watch(e, watch_s, extra=extra)
    res = dict(mode_before=m0, held=w1, after_release=w2, mode_end=e.r16(r3.UI + 0x112))
    log(tag, res)
    e.shot(f'r3p1-{tag}.png')
    return res


def run(e, log):
    res = {}
    e.wait_ticks(10)
    mg.tough(e, 200)
    mon, dag = e.find_obj(MON), e.find_obj(DAGGER)
    mhp = lambda: (e.r16(e.obj_addr(mon) + 0x20), e.hand(0), e.pos(dag))
    res['leader'], res['mon'], res['dagger'] = e.pos(0), e.pos(mon), e.pos(dag)
    res['A_attack_hold'] = trial(e, log, 'A', 6, e.pos(mon), 4.0, 2.0, mhp)
    e.wait_ticks(20)
    res['B_attack_click'] = trial(e, log, 'B', 6, e.pos(mon), 0, 4.0, mhp)
    e.wait_ticks(20)
    res['C_take_hold'] = trial(e, log, 'C', 3, e.pos(dag), 3.0, 2.0, mhp)
    e.wait_ticks(20)
    lx, ly = e.pos(0)
    res['D_throw_hold'] = trial(e, log, 'D', 5, (lx - 4, ly), 3.0, 2.0, mhp)
    e.wait_ticks(30)
    res['E_examine_hold'] = trial(e, log, 'E', 0xA, e.pos(dag), 2.0, 2.0, mhp)
    return res
