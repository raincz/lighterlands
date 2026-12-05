"""R4-8: what does the portrait click change that drops file 03's hidden-monster baseline from ~952
to ~868 PAL lines per tick (R4-7)? Setup as R4-7. Windows of 40 ticks (flip hook); RAM $30000-$40FF0
dumped at each window end. Steps: two windows (steady, noise = bytes that change between them);
click the current leader's own portrait (no leader change), two windows; click another member's
portrait and back, two windows. For each step, bytes changed across the step that are not noise
are logged (address, before, after), grouped into runs."""
import os, time, struct
from _r4_shadoworlds_mechanics import install_flip_hook, acc_read, acc_delta, acc_reset, hp, SHOTS
from _r2_shadoworlds_mechanics import monsters
from _shadoworlds import make_leader, PORTRAITS

A0, A1 = 0x30000, 0x40FF0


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
    mons = [m['i'] for m in monsters(e)]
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

    def window(tag):
        acc_reset(e); a = acc_read(e); T = e.ticks()
        while e.ticks() - T < 40:
            hold(); time.sleep(0.01)
        d = acc_delta(a, acc_read(e))
        log(tag, 'lines', d['mean_work_lines'], 'fpt', d['frames_per_tick'], 'leader', e.leader())
        return d['mean_work_lines'], e.rd(A0, A1 - A0)

    def runs(a, b, noise):
        ch = [i for i in range(len(a)) if a[i] != b[i] and i not in noise]
        out = []
        for i in ch:
            if out and i - out[-1][1] <= 2:
                out[-1][1] = i
            else:
                out.append([i, i])
        return [(hex(A0 + s), a[s:t + 1].hex(), b[s:t + 1].hex()) for s, t in out]

    res = {}
    l0, d0 = window('w0'); l1, d1 = window('w1')
    noise = {i for i in range(len(d0)) if d0[i] != d1[i]}
    log('noise bytes', len(noise))
    L = e.leader()
    e.click_win(*PORTRAITS[L]); e.wait_ticks(5)
    l2, d2 = window('self0'); l3, d3 = window('self1')
    noise |= {i for i in range(len(d2)) if d2[i] != d3[i]}
    r = runs(d1, d2, noise)
    log('self-click step', l1, '->', l2, len(r), 'runs:', r[:120])
    res['self'] = dict(before=l1, after=[l2, l3], runs=r[:300])
    make_leader(e, (L + 1) % 4, log); make_leader(e, L, log)
    l4, d4 = window('swap0'); l5, d5 = window('swap1')
    noise |= {i for i in range(len(d4)) if d4[i] != d5[i]}
    r = runs(d3, d4, noise)
    log('swap step', l3, '->', l4, len(r), 'runs:', r[:120])
    res['swap'] = dict(before=l3, after=[l4, l5], runs=r[:300])
    res['steady'] = [l0, l1]
    return res
