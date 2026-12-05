"""R4-sound 3 (Shadoworlds Amiga): are sounds requested in the 11 unmuted sub_1570 ticks of a level
change heard?

Run with `tools/retail_cases/_r4_sound.py CASE WORK --slot N --wav`. Party on level 0 at (42.5, 20.5)
with monster4 10136 nearby (R2-sound 2). Its module's hurt-sound byte (+0x3A, `$FF` on monster4)
is set to `$0C` (sample 12), so monster_ai ($175DA) requests `$0C` with chance 1/2 on each of its
ticks where HP (+0x20) differs from +0x2E ($1760E..$1761E). The api_ee hook drops every `$13`
(CTL_SKIP 255) so the transit itself is silent. A polling thread (~1 ms) watches the hook ring;
from the first `$13` request (the tick before sub_1570 starts) until cur_level changes it toggles
the monster's HP 500/501, so its hurt sound is requested only in the sub_1570 ticks (level byte
still 0, mute 0). The thread also logs (time, tick, level, mute, wav frames) so requests can be
placed in the wav. Trials T0..T2 go 0 -> 11 and back by sw_amiga_emu.goto.
Control: one trial where the toggling runs in ordinary ticks on level 0 (no transit)."""
import time, threading, struct
import _r4_sound as r4

WARP = True
HOME = (42.5, 20.5)
MON = 10136


def toggler(e0, ma, out, stop, start_on_exit=True):
    e = type(e0)(e0.work); e.base = e0.base
    go = not start_on_exit
    v = 500
    idx0 = e.r16(r4.IDX)
    lv0 = e.r16(r4.CUR_LEVEL)
    last = None
    while not stop.is_set():
        try:
            if not go:
                n = e.r16(r4.IDX)
                while idx0 != n:
                    r = e.rd(r4.BUF + 16 * (idx0 % r4.N) + 6, 2)
                    idx0 = (idx0 + 1) & 0xFFFF
                    if struct.unpack('>H', r)[0] == 0x13:
                        go = True
                        out.append((round(time.time(), 4), 'GO'))
            lv = e.r16(r4.CUR_LEVEL)
            if go and lv == lv0:
                v = 1001 - v
                e.w16(ma + 0x20, v)
            elif go and start_on_exit and lv != lv0:
                out.append((round(time.time(), 4), 'LEVEL', lv))
                stop.set()
            s = (e.ticks(), lv, e.r8(r4.MUTE), e.r16(r4.PLAYS))
            if s != last:
                out.append((round(time.time(), 4), s, r4.wav_frames(e)))
                last = s
        except Exception as x:
            out.append(('exc', str(x)))
        time.sleep(0.001)


def run(e, log):
    L = e.leader()
    p = e.pos(L)
    start = (int(p[0]) + 0.5, int(p[1]) + 0.5)
    lv11 = e.level()
    r4.install(e, log)
    e.goto(0, *HOME, log=log)
    e.wait_ticks(20)
    m = e.find_obj(MON)
    ma = e.obj_addr(m)
    mod = e.r32(ma + 0x0C)
    log('monster', m, 'at', e.pos(m), 'module', hex(mod), 'sound bytes +38..3B', e.rd(mod + 0x38, 4).hex(),
        'hp', e.r16(ma + 0x20), '+2e', e.r8(ma + 0x2E))
    e.w8(ma + 0x22, 0); e.w16(ma + 0x20, 500)
    e.w8(mod + 0x3A, 0x0C)
    e.set_warp(False)
    time.sleep(1)
    res = []
    # control: toggling in ordinary ticks on level 0 for ~1.5 s
    r4.log_since(e)
    rows, stop = [], threading.Event()
    th = threading.Thread(target=toggler, args=(e, ma, rows, stop, False)); th.start()
    w0 = r4.wav_frames(e)
    time.sleep(1.5); stop.set(); th.join()
    e.wait_ticks(3); time.sleep(1.0)
    w1 = r4.wav_frames(e)
    reqs = [r for r in r4.log_since(e) if r != 'OVERFLOW']
    L_, R_, rate = r4.read_wav(r4.wav_path(e), w0, w1)
    b = r4.bursts(L_, R_, rate)
    log('[control] requests', [(r['tick'], r['ev'], hex(r['id']), r['plays'], r['mute'], r['level']) for r in reqs])
    log('[control] bursts', b)
    res.append(dict(tag='control', reqs=[(r['tick'], r['ev'], hex(r['id']), r['plays'], r['mute'], r['level'])
                                          for r in reqs], bursts=b, wav=(w0, w1)))
    for k in range(3):
        if e.level() != 0:
            e.goto(0, *HOME, log=log); e.wait_ticks(20)
        m = e.find_obj(MON); ma = e.obj_addr(m); mod = e.r32(ma + 0x0C)
        e.w8(ma + 0x22, 0); e.w8(mod + 0x3A, 0x0C)
        log(f'[T{k}] monster', m, 'module', hex(mod), e.rd(mod + 0x38, 4).hex())
        e.w16(ma + 0x20, 500)
        time.sleep(0.5)
        r4.log_since(e)
        r4.single_exit(e, 0, skip=255)
        rows, stop = [], threading.Event()
        th = threading.Thread(target=toggler, args=(e, ma, rows, stop, True)); th.start()
        w0 = r4.wav_frames(e); t0 = e.ticks(); tw = time.time()
        ok = e.goto(lv11, *start, log=log)
        stop.set(); th.join()
        e.wait_ticks(25); time.sleep(1.0)
        w1 = r4.wav_frames(e)
        r4.single_exit(e, None)
        reqs = [r for r in r4.log_since(e) if r != 'OVERFLOW']
        L_, R_, rate = r4.read_wav(r4.wav_path(e), w0, w1)
        b = r4.bursts(L_, R_, rate)
        log(f'[T{k}] ok={ok} t0 {t0} wav {w0}->{w1} mute iterations {e.r16(r4.MUTE_ITER)}')
        for r in reqs:
            log(f'[T{k}]   ', r)
        log(f'[T{k}] poll rows', [(round(x[0] - tw, 3),) + tuple(x[1:]) if isinstance(x[0], float) else x for x in rows])
        log(f'[T{k}] bursts (s from wav {w0})', b)
        res.append(dict(tag=f'T{k}', ok=ok, t0=t0, wav=(w0, w1), bursts=b,
                        reqs=[(r['tick'], r['ev'], hex(r['id']), r['plays'], r['mute'], r['level'], r['frame'])
                              for r in reqs],
                        rows=[(round(x[0] - tw, 3),) + tuple(x[1:]) if isinstance(x[0], float) else x for x in rows]))
        e.wait_ticks(10)
    e.set_warp(True)
    return res
