"""Helpers for the round-3 party.md checks (R3_party_*): re-exports the round-1/2 helpers
(_r1_party via _r2_party) and adds a fast poller for the command queue and the cursor mode, used
to count how many commands a held mouse button queues."""
import os, time, struct, importlib.util

_s = importlib.util.spec_from_file_location('r2', os.path.join(os.path.dirname(os.path.abspath(__file__)), '_r2_party.py'))
r2 = importlib.util.module_from_spec(_s); _s.loader.exec_module(r2)
r1 = r2.r1

UI = 0xDCFA
CMDQ = 0x33960


def qread(e):
    d = e.rd(CMDQ, 96)
    return [struct.unpack('>hH', d[16 * k:16 * k + 4]) for k in range(6)]


def watch(e, secs, leader=0, extra=None, poll=0.001):
    """Poll for `secs` host seconds. Counts command enqueues per command number (a queue slot going
    from free to a command), logs changes of cursor mode, leader script (+0x1C/+0x1D), +0x14/+0x15
    and `extra()` as (t_host, tick, ...) rows."""
    a = e.obj_addr(leader)
    prev_q = qread(e)
    counts, max_full = {}, 0
    rows, last = [], None
    t0, k0 = time.time(), e.ticks()
    while time.time() - t0 < secs:
        q = qread(e)
        for k in range(6):
            if q[k][0] >= 0 and (prev_q[k][0] < 0 or prev_q[k] != q[k]):
                counts[q[k][0]] = counts.get(q[k][0], 0) + 1
        max_full = max(max_full, sum(1 for c, _ in q if c >= 0))
        prev_q = q
        s = (e.r16(UI + 0x112), e.r8(a + 0x1C), e.r8(a + 0x1D), hex(e.r8(a + 0x14)), hex(e.r8(a + 0x15)),
             extra() if extra else None)
        if s != last:
            rows.append((round(time.time() - t0, 3), e.ticks() - k0) + s)
            last = s
        time.sleep(poll)
    return dict(enqueues=counts, max_queue=max_full, ticks=e.ticks() - k0, rows=rows)
