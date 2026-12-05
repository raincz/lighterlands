#!/usr/bin/env python3
"""Run a retail check case (tools/retail_cases/<ID>.py) in the Amiga emulator.

usage: retail_run.py CASE.py [--slot N] [--work DIR] [--keep] [--no-warp]

A case module defines:
  level()          -> testmap.Level (the replacement level 1), or None for the retail game
  run(emu, log)    -> drives the game after boot (emu: amiga_emu.Emu, warp is on); returns a
                      dict of findings, which is printed as JSON on the last line.
Optional: SAVE_DISK = True (blank writable save disk; host F6 inserts it in DF0, F7 puts disk 1 back),
EXTRA_CFG = 'fs-uae config lines', WARP = False to run at normal speed after boot (needed only for real-time measurements;
warp can also be switched with emu.set_warp()).
Screenshots and logs land in the work dir (default: a fresh dir under $TMPDIR).
"""
import os, sys, json, time, argparse, tempfile, traceback
ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, os.path.join(ROOT, 'tools'))
import amiga_emu  # noqa: E402

ap = argparse.ArgumentParser()
ap.add_argument('case')
ap.add_argument('--slot', type=int, default=0)
ap.add_argument('--work')
ap.add_argument('--keep', action='store_true', help='leave the emulator running (amiga_emu.py stop WORK)')
ap.add_argument('--no-warp', action='store_true')
a = ap.parse_args()

m = amiga_emu.load_case(a.case)
name = os.path.splitext(os.path.basename(a.case))[0]
work = a.work or tempfile.mkdtemp(prefix=f'll-{name}-')
lv = m.level() if hasattr(m, 'level') else None
files = (lv.disk_files() if hasattr(lv, 'disk_files') else lv) if lv is not None else None
warp = not a.no_warp and getattr(m, 'WARP', True)
e = amiga_emu.Emu.launch(work, a.slot, files, warp=warp, save_disk=getattr(m, 'SAVE_DISK', False),
                         extra_cfg=getattr(m, 'EXTRA_CFG', ''))
logf = open(os.path.join(work, 'log.txt'), 'w')


def log(*x):
    s = ' '.join(str(v) for v in x)
    print(s, flush=True); logf.write(s + '\n'); logf.flush()


log(f'case {name}, work {work}, display {e.display}')
res = None
try:
    e.boot(log=log)
    e.shot('start.png')
    res = m.run(e, log)
    e.shot('end.png')
except Exception:
    log(traceback.format_exc())
    try:
        e.shot('error.png')
    except Exception:
        pass
    res = {'error': traceback.format_exc().splitlines()[-1]}
finally:
    if not a.keep:
        e.stop()
log('RESULT ' + json.dumps(res))
