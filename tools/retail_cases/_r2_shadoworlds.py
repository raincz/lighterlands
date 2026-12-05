"""Round-2 Shadoworlds helper.

- Same workaround as _r1_shadoworlds: SWEmu.launch does not record the Shadoworlds main_bin, so
  find_base (and SWEmu.boot) would look for the Shadowlands image.
- `intro WORK SLOT [SECONDS]`: power on, switch warp off at once (real time), do not touch any input, screenshot
  every second until SECONDS. Used for checks R2-shadoworlds/c2, c4
  (what the Amiga shows between power-on and the language menu; the "main program in memory" time is only a rough marker).
- `case WORK CASE.py SLOT [--keep]`: run a normal case (boot first), like _r1_shadoworlds.
"""
import os, sys, time
ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
sys.path.insert(0, os.path.join(ROOT, 'tools'))
import sw_amiga_emu  # noqa: E402

_orig = sw_amiga_emu.SWEmu.launch.__func__


def _launch(cls, *a, **k):
    e = _orig(cls, *a, **k)
    e.st['main_bin'] = sw_amiga_emu.MAIN_BIN
    e.save()
    return e


sw_amiga_emu.SWEmu.launch = classmethod(_launch)


def intro(work, slot, seconds=150, disks=None, log=print):
    e = sw_amiga_emu.SWEmu.launch(work, slot, warp=False, disks=disks)
    e.wait_until(lambda: any(e.shot().resize((32, 24)).tobytes()), timeout=60, poll=0.1)
    e.set_warp(False)          # the launcher boots in warp whatever warp= says
    t0 = time.time()
    seen = None
    last = None
    out = []
    try:
        k = 0
        while time.time() - t0 < seconds:
            im = e.shot(f'intro-{k:03d}.png')
            sig = im.resize((16, 12)).tobytes()
            if seen is None:
                try:
                    b = e.find_base(timeout=0)
                except Exception:
                    b = None
                if b is not None:
                    seen = round(time.time() - t0, 1)
                    log(f'{seen:6.1f}s main program in memory (base {b})')
            changed = sig != last
            last = sig
            out.append((k, round(time.time() - t0, 1), changed))
            k += 1
            time.sleep(max(0.0, t0 + k - time.time()))
    finally:
        e.stop()
    return dict(main_seen_s=seen, frames=out)


if __name__ == '__main__':
    cmd = sys.argv[1]
    if cmd == 'intro':
        work, slot = sys.argv[2], int(sys.argv[3])
        secs = float(sys.argv[4]) if len(sys.argv) > 4 else 150
        disks = sys.argv[5] if len(sys.argv) > 5 else None
        r = intro(work, slot, secs, disks)
        print('main_seen_s', r['main_seen_s'])
        print('changes at', [(k, t) for k, t, c in r['frames'] if c])
    elif cmd == 'case':
        work, case, slot = sys.argv[2], sys.argv[3], int(sys.argv[4])
        sw_amiga_emu.run_case(case, slot, work, keep='--keep' in sys.argv)
