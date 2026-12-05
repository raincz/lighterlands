"""Helpers for the R2 shadoworlds-mechanics cases. Run a case with
    .venv/bin/python tools/retail_cases/_r2_shadoworlds_mechanics.py CASE.py WORK SLOT [--keep]
(the R1 helper's find_base workaround: SWEmu's MAIN_BIN override is ignored by Emu.find_base,
which reads self.st['main_bin'] set at launch to the SL image)."""
import os, sys, struct, math
HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.path.insert(0, os.path.join(os.path.dirname(HERE)))
from _r1_shadoworlds_mechanics import _patch, hp, near, MONS, SHOTS  # noqa: F401


def monsters(e, types=MONS):
    out = []
    for i, r in e.all_objs():
        t = struct.unpack('>h', r[:2])[0]
        if i < 4 or t < 0 or t not in types:
            continue
        x, y = struct.unpack('>HH', r[2:6])
        out.append(dict(i=i, t=t, id=struct.unpack('>H', r[0x26:0x28])[0], x=round(x / 256, 2),
                        y=round(y / 256, 2), st=r[0x29], tg=r[0x2B], hp=struct.unpack('>H', r[0x20:0x22])[0]))
    return out


if __name__ == '__main__':
    sw = _patch()
    sw.run_case(sys.argv[1], int(sys.argv[3]), sys.argv[2], keep='--keep' in sys.argv)
