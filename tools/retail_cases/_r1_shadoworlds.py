"""Round-1 Shadoworlds helper. Works around a harness regression: amiga_emu.Emu.launch now records
st['main_bin'] (default: the Shadowlands program) and find_base prefers it, but SWEmu.launch does
not pass the Shadoworlds image, so SWEmu.boot fails with 'program never appeared in memory'.
Usage: python tools/retail_cases/_r1_shadoworlds.py WORK CASE.py SLOT"""
import os, sys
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

if __name__ == '__main__':
    work, case, slot = sys.argv[1], sys.argv[2], int(sys.argv[3])
    sw_amiga_emu.run_case(case, slot, work, keep='--keep' in sys.argv)
