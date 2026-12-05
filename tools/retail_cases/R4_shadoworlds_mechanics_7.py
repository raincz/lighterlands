"""R4-7: file 03 baseline work with every monster hidden: what drops it? R4-5 (base1) measured, in one
run, 952 PAL lines per tick (4.0 frames) right after the hide with leader 3, then 839-868 (3.0 frames)
after leader changes, 868 again with leader 3. So the leader alone does not set it.
Here: setup as R4-5 (goto file 03 (5.5, 35.5), 150 ticks of fight with HP held, then every monster
frozen and hidden, projectiles hidden; flip hook, no debugger). Then R4W_WIN (12) consecutive windows
of 40 ticks with no input; then a portrait click to another member and back; then 4 more windows.
At every window end the globals block $3E69E-$401F0, the four member records and ctrl blocks are
read; between windows whose work differs by more than 40 lines the changed bytes are logged.
Also per window: object-table occupancy (live / hidden), light_dirty $3C974, party HP."""
import os, time, struct
from _r4_shadoworlds_mechanics import install_flip_hook, acc_read, acc_delta, acc_reset, hp, SHOTS
from _r2_shadoworlds_mechanics import monsters
from _shadoworlds import make_leader

NW = int(os.environ.get('R4W_WIN', '12'))
WL = 40
G0, G1 = 0x3E69E, 0x401F0


def run(e, log):
    install_flip_hook(e, log)
    e.goto(2, 5.5, 35.5, log=log, settle=False)

    def keep():
        for m in range(4):
            if 0 < hp(e, m) < 900:
                e.w16(e.obj_addr(m) + 0x20, 999)
    T = e.ticks()
    while e.ticks() - T < 150:
        keep(); time.sleep(0.01)
    ms = monsters(e); mons = [m['i'] for m in ms]
    types = {i: e.s16(e.obj_addr(i)) for i in mons}

    def hold():
        keep()
        for i in mons:
            e.w8(e.obj_addr(i) + 0x11, 255)
            if e.s16(e.obj_addr(i)) >= 0:
                e.w16(e.obj_addr(i), ~types[i] & 0xFFFF)
        for i, rr in e.all_objs():
            t = struct.unpack('>h', rr[:2])[0]
            if t in SHOTS:
                e.w16(e.obj_addr(i), ~t & 0xFFFF)
    hold()
    T_hide = e.ticks()

    def dump():
        d = {'g': e.rd(G0, G1 - G0)}
        for m in range(4):
            d[f'r{m}'] = e.obj(m); d[f'c{m}'] = e.rd(e.ctrl(m), 0x80)
        return d

    def occ():
        live = hid = 0
        for i, r in e.all_objs():
            t = struct.unpack('>h', r[:2])[0]
            if t == -1:
                continue
            if t < 0:
                hid += 1
            else:
                live += 1
        return live, hid

    def window(tag):
        acc_reset(e); a = acc_read(e); T = e.ticks()
        while e.ticks() - T < WL:
            hold(); time.sleep(0.01)
        d = acc_delta(a, acc_read(e))
        w = dict(tag=tag, t=e.ticks() - T_hide, lines=d['mean_work_lines'], fpt=d['frames_per_tick'],
                 hist=d['hist'], occ=occ(), light_dirty=e.r16(0x3C974), leader=e.leader(),
                 hp=[hp(e, m) for m in range(4)])
        log(w)
        return w, dump()

    rows = []
    prev = None
    def diff(a, b, tag):
        out = []
        for k in a:
            x, y = a[k], b[k]
            base = G0 if k == 'g' else 0
            ch = [(hex(base + i) if k == 'g' else f'{k}+{i:#x}', x[i], y[i]) for i in range(len(x)) if x[i] != y[i]]
            out += ch
        log(f'  diff {tag}: {len(out)} bytes', out[:80])
        return out[:200]
    diffs = []
    for k in range(NW):
        w, dmp = window(f'w{k}')
        if prev and abs(prev[0]['lines'] - w['lines']) > 40:
            diffs.append((prev[0]['tag'], w['tag'], diff(prev[1], dmp, f"{prev[0]['tag']}->{w['tag']}")))
        rows.append(w); prev = (w, dmp)
    L0 = e.leader()
    other = (L0 + 1) % 4
    pre = dump()
    make_leader(e, other, log); make_leader(e, L0, log)
    for k in range(4):
        w, dmp = window(f'c{k}')
        if abs(prev[0]['lines'] - w['lines']) > 40:
            diffs.append((prev[0]['tag'], w['tag'], diff(prev[1], dmp, f"{prev[0]['tag']}->{w['tag']}")))
        rows.append(w); prev = (w, dmp)
    return dict(rows=rows, diffs=diffs)
