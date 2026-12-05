"""R4_party_2 (party.md "Needs an emulator": held attack with a bow): does holding the attack
button change the volley cadence or the charges spent, compared with one click?

Code read: ui_cmd_attack ($AF90-$AFD8) sets no cursor mode, so a held button queues command 6 every
frame. cmd_process ($13492) drops a command (frees the entry, calls nothing) while the member's
script +0x1C is >= 2. cmd_attack_bow ($13760) sets script $11 and +0x10 = $200; party_bow_tick
($105AA) fires on ev1 and on ev0 re-aims (+0x10 = $200, $10764) without touching +0x1C, so the
script should stay $11 for the whole volley and every held command should be dropped.

Level: blank, start (12,17); a retail bow (99/99 charges) on the floor at (13.5,17.5); a still
monster4 (AI period $60, 999 HP, defence 0) 4 cells east of the bow. Member 0 takes the bow (cmd 1)
and steps back to (13.5,17.5). Then, with the real mouse on the monster in the attack cursor:
  CLICK  one click, 12 s watched
  HOLD   button held 12 s
between them a walk-cursor panel click (cancels the volley) and a short wait. Logged: the arrow
spawn ticks (tmissile records appearing), charge changes, the script/+0x10 rows and command
enqueues (by command number) during the watch.

    .venv/bin/python tools/retail_run.py tools/retail_cases/R4_party_2.py --slot 11 --work DIR
"""
import os, sys, time, struct, importlib.util
HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
from testmap import Level, retail_record, cell  # noqa
from _combat import monster, MONSTER4, take  # noqa


def _load(n, f):
    s = importlib.util.spec_from_file_location(n, os.path.join(HERE, f)); m = importlib.util.module_from_spec(s)
    s.loader.exec_module(m); return m


r3 = _load('r3', '_r3_party.py')
pa = _load('pa', '_party-a.py')
mg = _load('mg', '_magic.py')

WARP = False
BOW, MON = 0x7F01, 0x7F02
MON_XY = (17.5, 17.5)


def level():
    lv = Level()
    lv.room(8, 10, 30, 24)
    lv.start = (12, 17)
    lv.add(retail_record('tbow'), 13.5, 17.5, x26=BOW, x14=(0, 1), x15=(0, 1), x1e=(99, 1), x1f=(99, 1))
    lv.add(monster(MONSTER4, *MON_XY, 999, MON, period=0x60, box=(15, 15, 6, 6)))
    return lv


def arrows(e):
    n = e.nobj()
    t = e.rd(e.obj_addr(0), 0x30 * (n + 1))
    return {i for i in range(4, n + 1) if struct.unpack('>h', t[0x30 * i:0x30 * i + 2])[0] == 28}


def watch(e, secs, bow, mon):
    a = e.obj_addr(0)
    ba = e.obj_addr(bow)
    prev_q = r3.qread(e)
    counts, rows, shots, last, seen = {}, [], [], None, arrows(e)
    ch0 = e.r8(ba + 0x1E)
    t0, k0 = time.time(), e.ticks()
    while time.time() - t0 < secs:
        q = r3.qread(e)
        for k in range(6):
            if q[k][0] >= 0 and (prev_q[k][0] < 0 or prev_q[k] != q[k]):
                counts[q[k][0]] = counts.get(q[k][0], 0) + 1
        prev_q = q
        ar = arrows(e)
        new = ar - seen
        seen |= ar
        ch = e.r8(ba + 0x1E)
        if new or ch != ch0:
            shots.append((e.ticks() - k0, len(new), ch0, ch))
            ch0 = ch
        s = (e.r8(a + 0x1C), e.r8(a + 0x10), e.r8(a + 7) & 1, e.r16(r3.UI + 0x112))
        if s != last:
            rows.append((e.ticks() - k0,) + s)
            last = s
        time.sleep(0.001)
    return dict(ticks=e.ticks() - k0, enqueues=counts, shots=shots, rows=rows[:60], mon_hp=e.r16(e.obj_addr(mon) + 0x20))


def trial(e, log, tag, bow, mon, hold, secs=12.0):
    e.set_mode(6)
    e.mouse_to(*e.screen_of(*e.pos(mon)), tol=0)
    time.sleep(0.4)
    tgt = e.r32(0xB19A)
    if hold:
        e.button(1, down=True)
        w = watch(e, secs, bow, mon)
        e.button(1, down=False)
    else:
        e.click()
        w = watch(e, secs, bow, mon)
    sh = [s[0] for s in w['shots'] if s[1]]
    w['arrow_ticks'] = sh
    w['gaps'] = [b - a for a, b in zip(sh, sh[1:])]
    w['costs'] = [s[2] - s[3] for s in w['shots']]
    w['target'] = hex(tgt)
    log(tag, {k: v for k, v in w.items() if k != 'rows'})
    log(tag, 'rows', w['rows'][:30])
    e.click_at(*pa.panel_point(e, 0, 2))      # walk-cursor button: cancels the volley
    e.wait_ticks(30)
    return w


def run(e, log):
    res = {}
    e.set_warp(True)
    bow, mon = e.find_obj(BOW), e.find_obj(MON)
    res['took'] = take(e, 0, bow, log)
    e.issue(lambda: e.walk(0, 13.5, 17.5), 0)
    e.wait_ticks(40)
    e.set_warp(False)
    e.wait_ticks(5)
    log('member at', e.pos(0), 'mon', e.pos(mon))
    res['CLICK'] = trial(e, log, 'CLICK', bow, mon, False)
    res['HOLD'] = trial(e, log, 'HOLD', bow, mon, True)
    res['CLICK2'] = trial(e, log, 'CLICK2', bow, mon, False)
    e.shot('r4p2-end.png')
    return res
