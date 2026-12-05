"""C8: the controlled character (leader) dies: does control pass to another member?
C11: the last member dies: game-over message, then?
Setup pokes: leader (member 0) HP -> 0; everything after (death script, party_member_died
$10024, bones, UI) runs untouched. Then a real left click on the floor, to see who (if anyone)
gets the walk command. Then members 1-3 HP -> 0 for the game over, and a click on the message."""
import os, sys, time, struct
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from testmap import Level
from _combat import Tracer, LEADER_NUM, LEADER_REC, DEAD_MASK

UI = 0xDCFA


def level():
    lv = Level()
    lv.room(8, 10, 26, 24)
    lv.start = (12, 17)
    return lv


def run(e, log):
    e.set_warp(False)
    f = [('leader', LEADER_NUM, 2, False), ('leader_rec', LEADER_REC, 4, False), ('dead', DEAD_MASK, 1, False),
         ('mode', UI + 0x112, 2, False), ('unavail', 0x358DC, 1, False)]
    for m in range(4):
        a = e.obj_addr(m)
        f += [(f'm{m}.type', a, 2, False), (f'm{m}.scr', a + 0x1C, 2, False), (f'm{m}.x', a + 2, 2, False),
              (f'm{m}.y', a + 4, 2, False)]
    tr = Tracer(e, log, f)
    tr.poll()
    e.shot('c8_before.png')
    log(f't{e.ticks()} poke member 0 HP = 0 (leader {e.r16(LEADER_NUM)})')
    e.w16(e.obj_addr(0) + 0x20, 0)
    tr.run(25); e.shot('c8_dying.png')
    tr.run(80); e.shot('c8_dead.png')
    res = {'leader_after_death': e.r16(LEADER_NUM), 'dead_mask': e.r8(DEAD_MASK), 'mode': e.r16(UI + 0x112)}
    # a real click on the floor (upper part of the view)
    log(f't{e.ticks()} left click on the floor at (200, 40)')
    e.click_at(200, 40)
    tr.run(60); e.shot('c8_after_click.png')
    res['after_floor_click'] = {'leader': e.r16(LEADER_NUM), 'mode': e.r16(UI + 0x112),
                                'positions': [struct.unpack('>HH', e.obj(m)[2:6]) for m in range(4)]}
    # hover, then left-click on portraits: the dead leader's (0), then member 1's
    for name, (gx, gy) in (('hover_p0', (25, 167)), ('hover_p1', (92, 167))):
        e.mouse_to(gx, gy, tol=1); tr.run(15)
        res[name] = {'leader': e.r16(LEADER_NUM), 'mode': e.r16(UI + 0x112)}
    for name, (gx, gy) in (('click_p0', (25, 167)), ('click_p1', (92, 167))):
        log(f't{e.ticks()} {name}')
        e.click_at(gx, gy); tr.run(20); e.shot(f'c8_{name}.png')
        res[name] = {'leader': e.r16(LEADER_NUM), 'mode': e.r16(UI + 0x112)}
    log(f't{e.ticks()} floor click again')
    e.click_at(200, 40); tr.run(60); e.shot('c8_after_click2.png')
    res['after_floor_click2'] = {'leader': e.r16(LEADER_NUM), 'mode': e.r16(UI + 0x112),
                                 'positions': [struct.unpack('>HH', e.obj(m)[2:6]) for m in range(4)]}
    # the walk cursor (panel button) may be needed: try a right click too
    log(f't{e.ticks()} poke members 1-3 HP = 0')
    for m in (1, 2, 3):
        e.w16(e.obj_addr(m) + 0x20, 0)
    t0 = e.ticks()
    tr.run(200, until=lambda cur: cur.get('mode') == 8)
    time.sleep(1)    # the game stops ticking under the modal message
    res['gameover_mode_tick'] = e.ticks() - t0
    e.shot('c11_gameover.png')
    log(f't{e.ticks()} click on the game-over message')
    e.click(); time.sleep(3)
    e.shot('c11_after_click1.png')
    time.sleep(8); e.shot('c11_after_click2.png')
    res['after_gameover'] = {'mode': e.r16(UI + 0x112), 'dead': e.r8(DEAD_MASK), 'ticks': e.ticks(),
                             'level': e.r16(0x358DA)}
    return res
