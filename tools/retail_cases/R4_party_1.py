"""R4_party_1 (party.md "Needs an emulator": attack on object 4): can a creature become object 4 in
real play, and is it then unattackable by clicking?

Code read: ui_cmd_attack ($AF90) turns a click on a record below $44F10 (objects 0..4) into a walk
(command 0). object_alloc ($11120) never creates a creature (its callers are arrows, bones, spell
objects and monster missiles), so a creature can only reach index 4 by the packing order: carried
items, then objects on other levels, then the current level's records in table order (freed and
carried-away records drop out).

Level: blank level 1, start (6,8). Record order: DAG (dagger, loose, visible) at (7.5,8.5), then MON
(monster4, AI period $60, 1x1 territory, attack 0, 300 HP) at (9.5,10.5), then retail stairs 10029 at (10.5,5.5) -> level 2
landing (2.75,3.75).
  A  control: leader 0 attack-clicks MON (object 5) with the real mouse: command 6, punches.
  B  member 0 takes DAG (cmd 1), walks alone onto the stairs (away on level 2); its portrait click
     switches to level 2; it puts the dagger down there (cmd 2); member 1's portrait click switches
     back to level 1. Party carries nothing; DAG is a level-2 record.
  C  which record is object 4 now? leader 1 attack-clicks MON: commands queued, HP, punches.

    .venv/bin/python tools/retail_run.py tools/retail_cases/R4_party_1.py --slot 10 --work DIR
"""
import os, sys, time, struct, importlib.util
HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
from testmap import Level, retail_record, cell, rec  # noqa


def _load(n, f):
    s = importlib.util.spec_from_file_location(n, os.path.join(HERE, f)); m = importlib.util.module_from_spec(s)
    s.loader.exec_module(m); return m


r3 = _load('r3', '_r3_party.py')
pa = _load('pa', '_party-a.py')
cb = _load('cb', '_combat.py')
mg = _load('mg', '_magic.py')
r1 = r3.r1

DAG, MON, STAIRS = 0x7F01, 0x7E01, 0x7F14
MON_XY = (9.5, 10.5)


def level():
    lv = Level()
    lv.start = (6, 8)
    lv.add(retail_record('tdagger'), 7.5, 8.5, loose=True, visible=True, x26=DAG)
    lv.add(cb.monster(cb.MONSTER4, *MON_XY, 300, MON, period=0x60, box=(9, 10, 1, 1)))   # still, harmless
    lv.add(retail_record(id=10029), 10.5, 5.5, x26=STAIRS)
    return lv


def table(e, n=6):
    out = []
    for i in range(4, min(e.nobj() + 1, 4 + n)):
        a = e.obj_addr(i)
        out.append((i, e.s16(a), hex(e.r16(a + 0x26)), e.r8(a + 0x1B)))
    return out


def click_attack(e, log, tag, mon, leader, secs=0.7):
    hp = lambda: e.r16(e.obj_addr(mon) + 0x20)
    e.set_mode(6)
    e.mouse_to(*e.screen_of(*e.pos(mon)), tol=0)
    time.sleep(0.4)
    h0 = hp()
    tgt = e.r32(0xB19A)
    e.button(1, down=True)
    w0 = r3.watch(e, 0.05, leader=leader, extra=hp)
    e.button(1, down=False)
    w = r3.watch(e, secs, leader=leader, extra=hp)
    e.click_at(*pa.panel_point(e, leader, 2))       # walk cursor button: cancels the attack
    e.wait_ticks(5)
    enq = dict(w0['enqueues'])
    for k, v in w['enqueues'].items():
        enq[k] = enq.get(k, 0) + v
    w['rows'] = w0['rows'] + w['rows']
    res = dict(target_under_cursor=hex(tgt), mon_index=mon, mon_addr=hex(e.obj_addr(mon)), enqueues=enq,
               s15=sorted({r[6] for r in w['rows']}),
               hp=(h0, hp()), scripts=sorted({r[3] for r in w['rows']}), leader_pos=e.pos(leader),
               ticks=w['ticks'])
    log(tag, res)
    e.shot(f'{tag}.png')
    return res


def run(e, log):
    res = {}
    e.wait_ticks(10)
    mg.tough(e, 250)
    dag, mon = e.find_obj(DAG), e.find_obj(MON)
    res['start_table'] = table(e); log('start', res['start_table'])
    # A control
    res['A'] = click_attack(e, log, 'A_control', mon, 0)
    e.issue(lambda: e.walk(0, 6.5, 8.5), 0)
    e.wait_ticks(40)
    log('after A', [r1.member_state(e, m) for m in range(4)], 'dead', e.dead_mask())
    # B
    dag = e.find_obj(DAG)
    e.issue(lambda: e.take(0, dag), 0)
    e.wait_until(lambda: e.hand(0) == dag, timeout=60)
    res['B_took'] = e.hand(0) == dag
    e.issue(lambda: e.walk(0, 10.5, 5.5), 0)
    res['B_away'] = e.wait_until(lambda: e.r8(0x3557C) & 1, timeout=60)
    e.wait_ticks(10)
    r1.click_portrait(e, 0)
    res['B_on_l2'] = e.wait_until(lambda: e.r16(0x358DA) == 1, timeout=90)
    e.wait_ticks(30)
    dag = e.find_obj(DAG)
    x, y = e.pos(0)
    e.issue(lambda: e.put(0, x + 0.25, y), 0, m14=0x42)
    e.wait_until(lambda: e.hand(0) is None, timeout=60)
    e.wait_ticks(20)
    res['B_dropped'] = dict(hand=e.hand(0), dag=e.find_obj(DAG), carried=e.r8(e.obj_addr(e.find_obj(DAG)) + 0x14) & 1)
    log('B', res['B_dropped'], table(e))
    r1.click_portrait(e, 1)
    res['B_back_l1'] = e.wait_until(lambda: e.r16(0x358DA) == 0, timeout=90)
    e.wait_ticks(30)
    mon = e.find_obj(MON)
    res['C_table'] = table(e); log('C table', res['C_table'], 'leader', e.r16(0x358DE), 'away', hex(e.r8(0x3557C)))
    res['C_mon_index'] = mon
    res['C_slots'] = [e.hand(m) for m in range(4)]
    res['C'] = click_attack(e, log, 'C_obj4', mon, e.r16(0x358DE))
    return res
