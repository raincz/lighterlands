"""R3-sound 3 (Shadoworlds Amiga): does a pending gun sound freeze while the game ticks outside the
main loop, and play late?

gun_sound_tick ($131AE) is called at the top of each main-loop pass (main_loop $1A996 -> $1A9F6
sub_1AC32 -> jsr $131AE(pc) at $1AC32; the listing's xref only shows the other caller, $1042C)
and of the $10386 loop. game_tick_objects ($115CE, which also bumps the tick counter) is also run
by sub_1570 (11 ticks: use_queue_run + game_tick_objects, at a level change $1AA58, a leader on
another level $1AD8E, save $185DE) and by the sub_1B0A0 loop ($1B0D0; api_ee muted by $2CCE6),
which main_loop's entry runs through sub_1ACB2 ($1AD26). Neither calls $131AE.

Run with tools/retail_cases/_r3_sound.py. Party moved to level index 0 (42.5, 20.5) as in
R2-sound 2. Then, per trial: a pending gun sound is set by poke (countdown $1322C = N, id $1322E =
$09, slot $13230 = 2: what gun_shot_sound leaves after a shot, with a longer countdown) and the
party is sent through a real transit (sw_amiga_emu.goto) to another level and back. Polled every
~2 ms at normal speed: tick, countdown, api_ee mute $2CCE6, play count $2CCE4, level.
  a) N = 30, transit level 0 -> 11 (the start level)
  b) N = 30, transit 11 -> 0
  c) a real shot: the leader fires the burst gun at monster4 10136 on level 0; the transit is
     started as soon as a shot's countdown (3) appears."""
import time, threading
from _shadoworlds import give

CD, PID, PSLOT, MUTE, PLAYS = 0x1322C, 0x1322E, 0x13230, 0x2CCE6, 0x2CCE4
WARP = True


def poller(e0, out, stop):
    e = type(e0)(e0.work)          # own /proc/mem handle: the main thread seeks the other one
    e.base = e0.base
    last = None
    while not stop.is_set():
        try:
            v = (e.ticks(), e.s16(CD), e.r8(MUTE), e.r16(PLAYS), e.level())
        except Exception:
            time.sleep(0.01); continue
        if v != last:
            out.append((round(time.time(), 3),) + v)
            last = v
        time.sleep(0.002)


def summarise(rows):
    """segments of (tick range, countdown, mute, level) and every play-count change"""
    seg, plays = [], []
    for r in rows:
        _, t, cd, mu, pl, lv = r
        key = (cd, mu, lv)
        if seg and seg[-1][2:] == key:
            seg[-1][1] = t
        else:
            seg.append([t, t, *key])
        if len(plays) == 0 or plays[-1][1] != pl:
            plays.append((t, pl, cd))
    return [tuple(s) for s in seg], plays


def trial(e, log, tag, n, level, x, y, shot=None):
    rows, stop = [], threading.Event()
    th = threading.Thread(target=poller, args=(e, rows, stop)); th.start()
    time.sleep(0.3)
    if shot:
        shot()
    else:
        e.w16(PID, 0x09); e.w16(PSLOT, 2); e.w16(CD, n)
    t0 = e.ticks()
    ok = e.goto(level, x, y, log=log)
    e.wait_ticks(60)
    stop.set(); th.join()
    seg, plays = summarise(rows)
    log(f'[{tag}] transit ok={ok} start tick {t0}')
    log(f'[{tag}] segments (tick_from, tick_to, countdown, mute, level):', seg)
    log(f'[{tag}] play count changes (tick, count, countdown):', plays)
    return dict(ok=ok, t0=t0, segments=seg, plays=plays)


def run(e, log):
    res = {}
    L0 = e.leader()
    lv0 = e.level()
    p0 = e.pos(L0)
    start = (int(p0[0]) + 0.5, int(p0[1]) + 0.5)
    log('start level', lv0, 'leader', L0, 'at', p0)
    e.goto(0, 42.5, 20.5, log=log)
    e.wait_ticks(30)
    e.set_warp(False)
    time.sleep(1)
    res['a'] = trial(e, log, 'a 0->11 N=30', 30, lv0, *start)
    e.wait_ticks(20)
    res['b'] = trial(e, log, 'b 11->0 N=30', 30, 0, 42.5, 20.5)
    e.wait_ticks(20)
    # c) a real shot just before the transit
    L = e.leader()
    m = e.find_obj(10136)
    ma = e.obj_addr(m)
    e.w8(ma + 0x22, 0); e.w16(ma + 0x20, 999)
    give(e, L, e.find_obj(10943), 0); give(e, L, e.find_obj(10202), 1)
    e.wait_ticks(5)

    def shoot():
        e.command(6, L, e.r16(ma + 2), e.r16(ma + 4), m)
        e.wait_until(lambda: e.s16(CD) == 3, timeout=20, poll=0.001)
        a = e.obj_addr(L)
        e.w16(a + 0x1C, 0); e.w16(a + 0x10, 0); e.w16(a + 0x0A, 0)   # stop firing
    res['c'] = trial(e, log, 'c real shot 0->11', None, lv0, *start, shot=shoot)
    e.set_warp(True)
    return res
