"""R4_combat_2 (combat.md "Needs an emulator", DOS garbage leader): what DOS MAIN.EXE does once the
carried-bones arrival has written a garbage leader number/pointer ([4818]/[481A], image $90FB).

Same set-up as R4_combat_1 (tools/retail_cases/_r4_combat.py): DEAD killed by an HP poke, its bones
poked into CARRIER's slot 0, LEADER set, members of ORDER walked into the exit one at a time. After
the last of ORDER has arrived nothing else is poked. The DS segment (64 KiB) is snapshotted just
after the arrival that writes the garbage leader and then every ~50 ms for SECS s; the first change
of the current level [4814] and the DS words that changed are logged, with DS:0000-002F (the
"record" the pointer 0 names) and the leader table [4480]. Screenshots before/after; then the
dialog's "cancel" (game px ~(183, 113)) and later "retry" are clicked and the result logged.

    .venv/bin/python tools/retail_cases/R4_combat_2.py --slot 12 --work DIR --dead 3 --leader 0 \
        --carrier 1 --order 1,0
"""
import os, sys, time, json, argparse, struct, importlib.util
HERE = os.path.dirname(os.path.abspath(__file__))
_s = importlib.util.spec_from_file_location('r4c', os.path.join(HERE, '_r4_combat.py'))
h = importlib.util.module_from_spec(_s); _s.loader.exec_module(h)


def short(s):
    return dict(level=s['level'], away=s['away'], sw=s['sw'], leader=s['leader'], ptr=s['ptr'],
                lv=[m['lv'] for m in s['m']], t=[m['t'] for m in s['m']], xy=[m['xy'] for m in s['m']])


def diff(a, b, skip=()):
    out = []
    for o in range(0, 0x10000, 2):
        if a[o:o + 2] != b[o:o + 2] and not any(x <= o < y for x, y in skip):
            out.append((hex(o), a[o:o + 2][::-1].hex(), b[o:o + 2][::-1].hex()))
    return out


def run(d, a, log):
    res = {}
    g = h.boot(d)
    g.w16(g.rec(a.dead) + 0x20, 0)
    time.sleep(3)
    b = h.G.find_type(g, 12)[-1]
    c = g.ctrl(a.carrier)
    g.w16(c + 8, b * 0x30)
    g.w8(g.rec(b) + 0x14, g.r8(g.rec(b) + 0x14) | 1)
    g.w16(g.rec(b) + 0x16, a.carrier * 0x30)
    if a.leader != g.r16(0x4818):
        g.w16(0x4818, a.leader); g.w16(0x481A, h.REC0 + 0x30 * a.leader)
    res['before'] = short(g.state()); log('before', res['before'])
    res['leader_table_4480'] = g.rd(0x4480, 0x100).hex()
    res['ds0'] = g.rd(0, 0x30).hex()
    snap0 = None
    for m in a.order:
        lv0 = g.state()['m'][m]['lv']
        snap0 = g.rd(0, 0x10000)
        g.walk(m, *h.EXIT)
        t0 = time.time()
        while time.time() - t0 < 20 and g.state()['m'][m]['lv'] == lv0:
            snap0 = g.rd(0, 0x10000)
            time.sleep(0.01)
        s = g.state(); log('arrived', m, short(s))
        res.setdefault('arrivals', []).append((m, short(s)))
        time.sleep(0.5)
    d.shot('arrived.png')
    lvl0 = res['before']['level']
    t0, first, snaps = time.time(), None, []
    while time.time() - t0 < a.secs:
        snap = g.rd(0, 0x10000)
        lv = struct.unpack('<H', snap[0x4814:0x4816])[0]
        if lv != lvl0 and first is None:
            first = round(time.time() - t0, 2)
            res['level_change'] = dict(t=first, level=hex(lv), ds0=snap[:0x30].hex(),
                                       diff=diff(snap0, snap, skip=[(0x8000, 0x10000)])[:400])
            log('level change at', first, hex(lv))
            d.shot('level_change.png')
        time.sleep(0.05)
    res['after'] = short(g.state()); log('after', res['after'])
    res['diff_after'] = diff(snap0, g.rd(0, 0x10000), skip=[(0x8000, 0x10000)])[:600]
    d.shot('dialog.png')
    for name, pos in (('cancel', (183, 113)), ('retry', (116, 113))):
        d.click_game(*pos); time.sleep(4)
        try:
            s = short(g.state())
        except Exception as e:
            s = repr(e)
        res[name] = s; log(name, s); d.shot(f'after_{name}.png')
    return res


if __name__ == '__main__':
    ap = argparse.ArgumentParser()
    ap.add_argument('--slot', type=int, required=True)
    ap.add_argument('--work', required=True)
    ap.add_argument('--dead', type=int, default=3)
    ap.add_argument('--leader', type=int, default=0)
    ap.add_argument('--carrier', type=int, default=1)
    ap.add_argument('--order', default='1,0')
    ap.add_argument('--secs', type=float, default=8)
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
