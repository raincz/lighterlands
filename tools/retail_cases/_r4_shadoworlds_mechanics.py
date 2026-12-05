"""Helpers for the R4 shadoworlds-mechanics cases. Run a case with
    .venv/bin/python tools/retail_cases/_r4_shadoworlds_mechanics.py CASE.py WORK SLOT [--keep]
(the R1 find_base workaround and the R3 robust boot).

seeded_goto(): like SWEmu.goto, but a UAE memwatch on cur_level ($3ED32) stops the emulation at the
write that switches to the new level; both RNG states (monster_rng_state $17F10, rng_state $3E77E)
are poked there, so every run starts the new level from the same RNG stream at the same instruction."""
import os, sys, struct, time
HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.path.insert(0, os.path.join(os.path.dirname(HERE)))
from _r1_shadoworlds_mechanics import _patch, hp, near, MONS, SHOTS  # noqa: F401
from _r3_shadoworlds_mechanics import robust_boot  # noqa: F401

MRNG = 0x17F10
RNG = 0x3E77E
CUR_LEVEL = 0x3ED32
OBJ_TABLE = 0x40FF0


def seeded_goto(e, level, x, y, seed_m, seed_r, log=print, on_break=None):
    L = e.leader()
    lx, ly = e.pos(L)
    cx, cy = int(lx) + 0.5, int(ly) + 0.5
    tele = None
    for i, r in e.all_objs():
        if struct.unpack('>h', r[:2])[0] == ~20:
            tele = i
            break
    a = e.obj_addr(tele)
    e.w16(a + 2, int(cx * 256)); e.w16(a + 4, int(cy * 256))
    e.w16(a + 0x12, level)
    e.w16(a + 0x16, int(x * 256)); e.w16(a + 0x18, int(y * 256))
    e.dbg('w 0 3ED32 2 W')
    e.go()
    e.w16(a, ~20 & 0xFFFF)
    e.event(e.r16(a + 0x26), 3)
    hit = None
    for k in range(6):
        out = e.wait_break(timeout=60)
        if out is None:
            raise RuntimeError('no memwatch hit on cur_level')
        v = e.r16(CUR_LEVEL)
        log(f'memwatch hit {k}: cur_level now {v}, ticks {e.ticks()}')
        if v == level:
            hit = e.ticks()
            break
        e.go()
    log(f'break at level {level}: monster_rng {e.r32(MRNG):08X} rng {e.r32(RNG):08X} -> {seed_m:08X} {seed_r:08X}')
    e.w32(MRNG, seed_m); e.w32(RNG, seed_r)
    if on_break:
        on_break(e)
    e.dbg('w 0')
    e.dbg('g')
    e.wait_until(lambda: all(e.r16(OBJ_TABLE + 0x30 * m) == 0 and abs(e.pos(m)[0] - x) < 3
                             and abs(e.pos(m)[1] - y) < 3 for m in range(4)), timeout=60)
    return hit


def track(e, ids, n_ticks, T0, log, on_poll=None, stop=None):
    """poll the given object ids; record (tick-T0, cell, state, target) at every change of cell or state"""
    idx = {i: e.find_obj(i) for i in ids}
    hist = {i: [] for i in ids}
    last = {}
    while e.ticks() - T0 < n_ticks:
        t = e.ticks() - T0
        for i, k in idx.items():
            if k is None:
                continue
            r = e.obj(k)
            x, y = struct.unpack('>HH', r[2:6])
            v = (x >> 8, y >> 8, r[0x29], r[0x2B])
            if last.get(i) != v:
                hist[i].append((t,) + v)
                last[i] = v
        if on_poll:
            on_poll(t)
        if stop and stop(t):
            break
        time.sleep(0.003)
    return hist



# ---------- emulated-time tick accounting (no debugger) ----------
FLIP = 0x1B388          # frame_flip: move.w frame_count,d0 (6 bytes) -> jmp stub
FLIP_ORIG = bytes.fromhex('30390003c8a2')
STUB = 0x16740          # spell_release (unreachable in SW, [C47]): the stub's code
ACC = 0x15DF2           # cmd_cast (unreachable, [C47]): 76 bytes of accumulators


def flip_stub():
    """At every flip entry: work = (frame_count - 1) * 313 + beam line (PAL lines since the tick's
    first vblank, as R3-7's breakpoint read), summed (ACC+0), counted (+4), max (+8); and a histogram
    of the tick's length max(3, frame_count) in frames (words at +12 + 2*f, f clamped to 31)."""
    c = bytes.fromhex('48e7c080')                                   # movem.l d0-d1/a0,-(sp)
    c += bytes.fromhex('41f9') + struct.pack('>I', ACC)              # lea ACC,a0
    c += bytes.fromhex('30390003c8a2')                              # move.w frame_count,d0
    c += bytes.fromhex('223900dff004')                              # move.l VPOSR,d1
    c += bytes.fromhex('e089')                                      # lsr.l #8,d1
    c += bytes.fromhex('0281000001ff')                              # andi.l #$1ff,d1
    c += bytes.fromhex('2f00')                                      # move.l d0,-(sp)
    c += bytes.fromhex('5340')                                      # subq.w #1,d0
    c += bytes.fromhex('c0fc0139')                                  # mulu.w #313,d0
    c += bytes.fromhex('d081')                                      # add.l d1,d0
    c += bytes.fromhex('d190')                                      # add.l d0,(a0)
    c += bytes.fromhex('52a80004')                                  # addq.l #1,4(a0)
    c += bytes.fromhex('b0a80008')                                  # cmp.l 8(a0),d0
    c += bytes.fromhex('6304')                                      # bls.s +4
    c += bytes.fromhex('21400008')                                  # move.l d0,8(a0)
    c += bytes.fromhex('201f')                                      # move.l (sp)+,d0
    c += bytes.fromhex('0c400003')                                  # cmpi.w #3,d0
    c += bytes.fromhex('6402')                                      # bcc.s +2
    c += bytes.fromhex('7003')                                      # moveq #3,d0
    c += bytes.fromhex('0c40001f')                                  # cmpi.w #31,d0
    c += bytes.fromhex('6302')                                      # bls.s +2
    c += bytes.fromhex('701f')                                      # moveq #31,d0
    c += bytes.fromhex('d040')                                      # add.w d0,d0
    c += bytes.fromhex('5270000c')                                  # addq.w #1,12(a0,d0.w)
    c += bytes.fromhex('4cdf0103')                                  # movem.l (sp)+,d0-d1/a0
    c += FLIP_ORIG                                                  # move.w frame_count,d0 (replaced)
    c += bytes.fromhex('4ef9') + struct.pack('>I', FLIP + 6)        # jmp $1B38E
    return c


def install_flip_hook(e, log=print):
    code = flip_stub()
    assert e.rd(FLIP, 6) == FLIP_ORIG, e.rd(FLIP, 6).hex()
    e.wr(ACC, b'\0' * 76)
    e.wr(STUB, code)
    e.wr(FLIP, bytes.fromhex('4ef9') + struct.pack('>I', STUB))
    log(f'flip hook: stub {STUB:#x} ({len(code)} bytes), accumulators {ACC:#x}')
    return code


def acc_read(e):
    d = e.rd(ACC, 76)
    s, n, mx = struct.unpack('>III', d[:12])
    hist = struct.unpack('>32H', d[12:76])
    return dict(sum=s, n=n, max=mx, hist=hist)


def acc_delta(a, b):
    """window statistics between two acc_read() snapshots"""
    n = b['n'] - a['n']
    hist = [(y - x) & 0xFFFF for x, y in zip(a['hist'], b['hist'])]
    frames = sum(f * h for f, h in enumerate(hist))
    nt = sum(hist)
    return dict(ticks=n, mean_work_lines=round((b['sum'] - a['sum']) / max(1, n), 1),
                frames_per_tick=round(frames / max(1, nt), 3), ticks_per_s=round(50 * nt / max(1, frames), 2),
                max_frames=max((f for f, h in enumerate(hist) if h), default=0),
                hist={f: h for f, h in enumerate(hist) if h})


def acc_reset(e):
    e.wr(ACC, b'\0' * 76)


if __name__ == '__main__':
    sw = _patch(); robust_boot(sw)
    sw.run_case(sys.argv[1], int(sys.argv[3]), sys.argv[2], keep='--keep' in sys.argv)
