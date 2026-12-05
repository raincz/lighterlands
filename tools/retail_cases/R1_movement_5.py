"""R1_movement_5: how often does a light-sensitive monster get out of the light (M1 follow-up)?

M1's level (dungeon palette, a floor torch lighting a small disc, an Anubis with +0x07 = $24 in the
light chasing a party that stands 10 cells away in the dark). A UAE breakpoint at $153EA (the
light-zone step found the destination in the wrong zone: it is about to read the RNG low byte
$35379) logs, at every attempt: the tick, the RNG state $35376, the monster's position and
monster_chasing_flag $15314. Consecutive RNG states are linked by counting LFSR steps between
them, which shows whether attempts see fresh bits. Six copies of the set-up are stacked in one
level (one Anubis per torch-lit disc, all chasing member 0), and each Anubis is followed until its
first escape (low 3 bits 0 while chasing).

Result (2026-12-05, slot 17, assets/analysis/skr/checks/R1-movement/c5b): escapes after 3, 5, 9,
9, 16 and 20 chasing attempts (99-749 ticks); 6 passes in 62 chasing attempts. Between two
attempts of the same Anubis the RNG had always stepped at least 3 times (3-94), so each attempt
sees three fresh carry bits. A single-Anubis rerun of M1 (c5) escaped on the 22nd chasing attempt,
exactly as M1: the RNG isn't seeded, so the same set-up replays identically."""
import os, sys, re, struct, time
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from testmap import Level, retail_record
from _monsters import monster, show, snap, light_at

N_ATTEMPTS = 1500
REG = re.compile(r'([DA][0-7]) ([0-9A-F]{8})')
RNG = 0x35376
CHASE_FLAG = 0x15314


ROWS = (4.5, 9.5, 14.5, 19.5, 24.5, 29.5)


def level():
    """six M1 set-ups stacked: a torch-lit disc per row, an Anubis in each, all chasing member 0"""
    lv = Level()
    lv.llist[36:40] = b'\0\0\0\0'
    lv.room(8, 2, 34, 31)
    lv.start = (28, 17)
    for k, y in enumerate(ROWS):
        lv.add(retail_record('ttorch'), 16.5, y, x26=0x7F10 + k)
        lv.add(monster('tanubis', 17.5, y, 0x7F01 + k, hp=200, f07=0x24, state=5, target=0, c28=1, scan=1))
    return lv


def lfsr(x):
    y = (x << 1) & 0xFFFFFFFF
    if not (x >> 31) & 1:
        y ^= 0x1D872B41
    return y


def dist(a, b, lim=20000):
    x = a
    for k in range(0, lim):
        if x == b:
            return k
        x = lfsr(x)
    return None


def run(e, log):
    ids = [0x7F01 + k for k in range(len(ROWS))]
    show(e, {i: '' for i in ids})
    addr = {e.obj_addr(e.find_obj(i)): k for k, i in enumerate(ids)}
    e.wait_ticks(5)
    rows, escaped, count = [], {}, {k: 0 for k in range(len(ROWS))}
    last_rng = None
    e.dbg('f 153ea')
    t_start = e.ticks()
    while len(escaped) < len(ROWS) and len(rows) < N_ATTEMPTS:
        e.go()
        s_ = e.wait_break(timeout=90)
        if s_ is None:
            log('no break'); break
        r = dict(REG.findall(s_))
        a = int(r['A0'], 16)
        k = addr.get(a)
        rng = e.r32(RNG)
        chase = e.r8(CHASE_FLAG)
        if k is None or k in escaped:
            last_rng = rng
            continue
        x, y = e.r16(a + 2), e.r16(a + 4)
        passed = (rng & 7) == 0 and chase != 0
        st = dist(last_rng, rng) if last_rng is not None else None
        last_rng = rng
        if chase:
            count[k] += 1
        rows.append((e.ticks(), k, rng, chase, x, y, passed, st))
        log(f't{e.ticks()} anubis{k} rng {rng:08x} low3 {rng & 7} chase {chase} pos ({x / 256:.3f},{y / 256:.3f}) '
            f'state {e.r8(a + 0x29)} steps_since_prev_attempt {st}{"  PASS" if passed else ""}')
        if passed:
            escaped[k] = (count[k], e.ticks() - t_start)
            log(f'anubis{k} ESCAPED after {count[k]} chasing attempts')
    e.dbg('fd'); e.go()
    hist = {}
    for row in rows:
        if row[7] is not None:
            hist[row[7]] = hist.get(row[7], 0) + 1
    chasing = [row for row in rows if row[3]]
    low3 = {}
    for row in chasing:
        low3[row[2] & 7] = low3.get(row[2] & 7, 0) + 1
    res = dict(attempts=len(rows), attempts_chasing=len(chasing),
               passes=sum(1 for row in chasing if row[2] & 7 == 0),
               escapes={k: v for k, v in sorted(escaped.items())}, low3_hist=sorted(low3.items()),
               steps_hist=sorted(hist.items())[:40], ticks=e.ticks() - t_start)
    log(res)
    return res
