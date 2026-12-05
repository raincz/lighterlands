"""R4_combat_1 (combat.md "Needs an emulator", both DOS carried-bones questions): in DOS MAIN.EXE
under DOSBox, a dead member's bones carried directly in a living member's slot, and the members
leaving the level one by one through an exit. Does the away mask [4800] get bit 6 ($40) instead of
the dead member's bit (the `mov cx,0x26; shl al,cl` at image $9191)? Does the level switch? And
when the leader-by-mask lookup reads past its table (image $90F2), what leader number/pointer is
written and what does the game do afterwards?

Set-up (tools/retail_cases/_r4_combat.py): retail level 1 with an exit at (15.5, 17.5) to level 2;
quick start; member DEAD's HP poked to 0; once its bones exist they are poked into CARRIER's first
empty slot (bones +0x14 bit 0, +0x16 = carrier offset); the leader set to LEADER ([4818]/[481A]);
then each member of ORDER gets a poked walk order to the exit, one at a time, waiting until it has
arrived (its ctrl +5C changes) or 20 s. Everything is logged on change; afterwards the game is
watched for WATCH s (and a screenshot taken) to see what a garbage leader does.

    .venv/bin/python tools/retail_cases/R4_combat_1.py --slot 12 --work DIR --dead 3 --leader 0 \
        --carrier 1 --order 1,0,2
    --dead -1: no death (control run: every member walks out, the level should switch).
"""
import os, sys, time, json, argparse, struct, importlib.util
HERE = os.path.dirname(os.path.abspath(__file__))
_s = importlib.util.spec_from_file_location('r4c', os.path.join(HERE, '_r4_combat.py'))
h = importlib.util.module_from_spec(_s); _s.loader.exec_module(h)


def watch(g, log, secs, stop=None, ev=None):
    t0, last = time.time(), None
    ev = [] if ev is None else ev
    while time.time() - t0 < secs:
        try:
            s = g.state()
        except Exception as e:
            ev.append(('err', repr(e))); log('read error', e); return ev
        k = json.dumps({**s, 'm': [{kk: v for kk, v in mm.items() if kk not in ('xy', 's')} for mm in s['m']]})
        if k != last:
            ev.append((round(time.time() - t0, 2), s)); log(round(time.time() - t0, 2), s); last = k
        if stop and stop(s):
            break
        time.sleep(0.02)
    return ev


def run(d, a, log):
    res = {}
    g = h.boot(d)
    d.shot('ingame.png')
    res['ds_linear'] = hex(g.ds)
    res['start'] = g.state(); log('start', res['start'])
    ex = g.find_type(13)
    res['exits'] = [(i, g.rd(g.rec(i), 0x30).hex()) for i in ex]; log('exits', res['exits'])
    if a.dead >= 0:
        g.w16(g.rec(a.dead) + 0x20, 0)
        watch(g, log, 4)
        bones = g.find_type(12)
        res['bones'] = bones; log('bones', bones)
        b = bones[-1]
        rb = g.rd(g.rec(b), 0x30); log('bones rec', rb.hex())
        c = g.ctrl(a.carrier)
        slots = [g.r16(c + 8 + 2 * k) for k in range(17)]
        log('carrier slots', [hex(s) for s in slots])
        k = next(k for k in range(16) if slots[k] & 0x8000)
        g.w16(c + 8 + 2 * k, b * 0x30)
        g.w8(g.rec(b) + 0x14, g.r8(g.rec(b) + 0x14) | 1)
        g.w16(g.rec(b) + 0x16, a.carrier * 0x30)
        res['slot'] = k
        log('bones in slot', k, 'of', a.carrier)
    if a.leader != g.r16(0x4818):
        g.w16(0x4818, a.leader); g.w16(0x481A, h.REC0 + 0x30 * a.leader)
    res['before'] = g.state(); log('before', res['before'])
    d.shot('before.png')
    res['steps'] = []
    for m in a.order:
        lv0 = g.state()['m'][m]['lv']
        g.walk(m, *h.EXIT)
        ev = watch(g, log, 20, stop=lambda s: s['m'][m]['lv'] != lv0 or s['level'] != res['start']['level'])
        res['steps'].append(dict(member=m, after=ev[-1]))
        d.shot(f'after_{m}.png')
        if ev[-1][1]['level'] != res['start']['level'] if isinstance(ev[-1][1], dict) else False:
            log('level switched'); break
        time.sleep(1.5)
    res['tail'] = watch(g, log, a.watch)
    d.shot('end.png')
    res['final'] = g.state(); log('final', res['final'])
    return res


if __name__ == '__main__':
    ap = argparse.ArgumentParser()
    ap.add_argument('--slot', type=int, required=True)
    ap.add_argument('--work', required=True)
    ap.add_argument('--dead', type=int, default=3)
    ap.add_argument('--leader', type=int, default=0)
    ap.add_argument('--carrier', type=int, default=1)
    ap.add_argument('--order', default='1,0,2')
    ap.add_argument('--watch', type=float, default=20)
    a = ap.parse_args()
    a.order = [int(x) for x in a.order.split(',')]
    os.makedirs(a.work, exist_ok=True)
    logf = open(os.path.join(a.work, 'log.txt'), 'w')
    def log(*x):
        s = ' '.join(str(v) for v in x); print(s, flush=True); logf.write(s + '\n'); logf.flush()
    d = h.rl.Dos.launch(a.work, a.slot, files=h.files())
    res = None
    try:
        res = run(d, a, log)
    except Exception:
        import traceback; log(traceback.format_exc()); res = {'error': traceback.format_exc().splitlines()[-1]}
    finally:
        d.stop()
    log('RESULT ' + json.dumps(res, default=str))
