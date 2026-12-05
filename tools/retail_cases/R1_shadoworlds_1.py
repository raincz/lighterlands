"""R1_shadoworlds_1: (a) what Shadoworlds shows when a sign plaque is examined (start level, index 11,
signs 11243 'PRESSURE PLATES / OPEN AIRLOCK' and 11244 'USE TOUCHPLATE / TO OPEN DOORS'): a real
examine command (cmd 7, as the examine cursor builds it), screenshots of the box; (b) what retail
draws at the east edge of level index 4 (file 05, 51 x 64: column 50 is the edge, row padding
x 51-63 holds floor slot 6): the party is moved there by a real transit and screenshotted."""
import time

SIGNS = [(11243, 12.5, 1.5), (11244, 22.5, 0.5)]


def run(e, log):
    res = {}
    L = e.leader()
    log('leader', L, 'party', [e.pos(m) for m in range(4)], 'level', e.level())
    e.shot('r1-start.png')
    for sid, cx, cy in SIGNS:
        i = e.find_obj(sid)
        log('sign', sid, 'idx', i, 'rec', e.obj(i).hex() if i is not None else None)
        if i is None:
            continue
        T = e.ticks()
        e.command(7, L, int(cx * 256), int(cy * 256), i, 1)
        ok = e.wait_until(lambda: abs(e.pos(L)[0] - cx) < 0.8 and abs(e.pos(L)[1] - cy) < 0.8, timeout=60)
        t_arr = e.ticks()
        time.sleep(2.5)
        e.shot(f'r1-sign-{sid}.png')
        t_shot = e.ticks()
        time.sleep(1.5)
        e.shot(f'r1-sign-{sid}-b.png')
        log(f'sign {sid}: arrived={ok} T0 {T} arrive {t_arr} shot {t_shot} after {e.ticks()} pos {e.pos(L)}')
        res[sid] = dict(arrived=ok, ticks_running_after=(e.ticks() - t_shot))
        e.key('Return'); time.sleep(1.5)
        e.shot(f'r1-sign-{sid}-closed.png')
    # (b) level index 4 east edge
    ok = e.goto(4, 48.5, 12.5, log=log)
    e.wait_ticks(10)
    e.shot('r1-l4-east.png')
    ok2 = e.goto(4, 48.5, 56.5, log=log) if False else None
    res['l4'] = dict(goto=ok, pos=[e.pos(m) for m in range(4)])
    return res
