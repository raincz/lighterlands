"""Helpers for the round-1 sound cases (R1_sound_*): FS-UAE mix capture to WORK/audio.wav and a
fine-grained poll of the effect counters.

sfx_request ($2845A) clears sfx_frames_since ($283F0, ++ per frame in the frame irq) on every
request that passes the mute test, and bumps sfx_play_count ($28456) only for requests that reach
Paula (the repeat filter at $28486 drops effect 0 within 10 frames before the count). So:
  request seen = frames_since went down; played = count went up."""
import os, sys, time, struct, importlib.util

SFX_FRAMES_SINCE = 0x283F0
SFX_PLAY_COUNT = 0x28456
SFX_MUTE = 0x28458
FOOTSTEPS = 0x17F0E
SAMPLE_PTRS = 0x28544

_s = importlib.util.spec_from_file_location('pb', os.path.join(os.path.dirname(__file__), '_party-b.py'))
pb = importlib.util.module_from_spec(_s); _s.loader.exec_module(pb)


def wav_env():
    """call from level(): retail_run builds the level before launching, and passes os.environ on.
    The work dir comes from --work on the command line."""
    if '--work' in sys.argv:
        work = os.path.abspath(sys.argv[sys.argv.index('--work') + 1])
        return pb.alsoft_env(work)
    return None


def wav_size(e):
    p = os.path.join(e.work, 'audio.wav')
    return os.path.getsize(p) if os.path.exists(p) else None


def watch(e, secs, log, tag, until=None, extra=None):
    """poll for secs (or until until() is true); returns events
    {t, tick, frames_since_prev, played, wav, extra}"""
    evs = []
    last_f = e.r16(SFX_FRAMES_SINCE); last_c = e.r16(SFX_PLAY_COUNT)
    t0 = time.time()
    while time.time() - t0 < secs:
        f = e.r16(SFX_FRAMES_SINCE); c = e.r16(SFX_PLAY_COUNT)
        if f < last_f or c != last_c:
            ev = dict(t=round(time.time() - t0, 3), tick=e.ticks(), frames_since_prev=last_f,
                      played=(c - last_c) & 0xFFFF, wav=wav_size(e))
            if extra:
                ev['extra'] = extra()
            evs.append(ev)
            if log:
                log(f'  {tag} sfx request: {ev}')
        last_f, last_c = f, c
        if until and until():
            break
        time.sleep(0.002)
    return evs


def sample(e, n):
    """effect sample n as signed bytes (sample n = ptr n .. ptr n+1)"""
    a, b = struct.unpack('>II', e.rd(SAMPLE_PTRS + 4 * n, 8))
    return e.rd(a, b - a)


# ---------- recording analysis (pure Python: no numpy in the venv) ----------
def load_wav_mono(path, start_s=0.0, dur_s=None):
    """FS-UAE/OpenAL wave writer: WAVE_FORMAT_EXTENSIBLE, 48 kHz, 2 x float32. Returns (rate, mono list)."""
    import array
    d = open(path, 'rb').read()
    i = d.find(b'data') + 8
    a = array.array('f'); a.frombytes(d[i:i + (len(d) - i) // 8 * 8])
    s0 = int(start_s * 48000)
    s1 = len(a) // 2 if dur_s is None else min(len(a) // 2, s0 + int(dur_s * 48000))
    return 48000, [(a[2 * k] + a[2 * k + 1]) * 0.5 for k in range(s0, s1)]


def bursts(m, rate=48000, win=240, thr=0.003, gap=0.05):
    """(start, end) sample indices of stretches whose RMS over win samples exceeds thr, merging gaps < gap s"""
    out = []
    acc = 0.0; q = []
    cur = None; quiet = 0
    for k, v in enumerate(m):
        q.append(v * v); acc += v * v
        if len(q) > win:
            acc -= q.pop(0)
        loud = max(acc, 0.0) / len(q) > thr * thr
        if loud:
            if cur is None:
                cur = k - win
            quiet = 0
        elif cur is not None:
            quiet += 1
            if quiet > gap * rate:
                out.append((max(cur, 0), k - quiet)); cur = None
    if cur is not None:
        out.append((cur, len(m)))
    return out


def paula_render(events, n, rate=48000, clock=3546895):
    """events: [(t_s, sample bytes(signed), period)]: one voice each, sum (no filter, nearest)."""
    out = [0.0] * n
    for t, smp, per in events:
        f = clock / per
        k0 = int(t * rate)
        L = len(smp)
        for k in range(k0, n):
            j = int((k - k0) * f / rate)
            if j >= L:
                break
            v = smp[j]
            out[k] += (v - 256 if v > 127 else v) / 128.0
    return out
