"""Round-3 Shadoworlds helper.

- Same workaround as _r1/_r2_shadoworlds: SWEmu.launch does not record the Shadoworlds main_bin.
- `case WORK CASE.py SLOT [--keep]`: run a case (boot first).
- `intro_input WORK SLOT [SECONDS] [START]`: like _r2_shadoworlds.intro (power on, warp off, a screenshot every
  second), but from START seconds on it pokes the machine every second with input: left click, right click,
  Space, Return, Escape (rotating). Compare the screen-change timeline with the no-input run R2-shadoworlds/c4
  (logo 7-11 s, Teque 13-16 s, credits 18-22 s, story 24-46 s, title 50-54 s, language menu 58 s).
  Used for check R3-shadoworlds/c1 (does input skip the Amiga stage-2 intro?).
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

INPUTS = ['b1', 'b3', 'space', 'Return', 'Escape']


def intro_input(work, slot, seconds=70, start=4, log=print):
    e = sw_amiga_emu.SWEmu.launch(work, slot, warp=False)
    e.wait_until(lambda: any(e.shot().resize((32, 24)).tobytes()), timeout=60, poll=0.1)
    e.set_warp(False)
    t0 = time.time()
    last = None
    out = []
    try:
        x0, y0, x1, y1 = e.window_box()
        e._motion((x0 + x1) // 2, (y0 + y1) // 2)
        k = 0
        while time.time() - t0 < seconds:
            im = e.shot(f'intro-{k:03d}.png')
            sig = im.resize((16, 12)).tobytes()
            changed = sig != last
            last = sig
            inp = None
            if time.time() - t0 >= start:
                inp = INPUTS[k % len(INPUTS)]
                if inp.startswith('b'):
                    e.click(int(inp[1]))
                else:
                    e.key(inp)
            out.append((k, round(time.time() - t0, 1), changed, inp))
            log(k, out[-1])
            k += 1
            time.sleep(max(0.0, t0 + k - time.time()))
    finally:
        e.stop()
    return out


if __name__ == '__main__':
    cmd = sys.argv[1]
    if cmd == 'intro_input':
        work, slot = sys.argv[2], int(sys.argv[3])
        secs = float(sys.argv[4]) if len(sys.argv) > 4 else 70
        start = float(sys.argv[5]) if len(sys.argv) > 5 else 4
        r = intro_input(work, slot, secs, start)
        print('changes at', [(k, t) for k, t, c, i in r if c])
    elif cmd == 'case':
        # `case WORK CASE.py SLOT [--keep]`: a normal case (boot first), with the main_bin workaround
        work, case, slot = sys.argv[2], sys.argv[3], int(sys.argv[4])
        sw_amiga_emu.run_case(case, slot, work, keep='--keep' in sys.argv)
