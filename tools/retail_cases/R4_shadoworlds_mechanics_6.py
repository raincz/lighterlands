"""R4-6: control for R4-2 (two guns on one target): the same scenarios with party HP held at 999.
R4-2 showed the gunner that stops is killed by the other gunner's shots (friendly fire). If that is
the only cause, both gunners must fire for the whole window when no member can die.
Runs R4-2's run() unchanged; its poll loop's time.sleep is wrapped so that every poll also writes
party HP back to 999 (setup poke). Env R4G as in R4-2 (default 'F0B1d2'); R4G_N ticks (default 150)."""
import os, time as _time
os.environ.setdefault('R4G', 'F0B1d2')
os.environ.setdefault('R4G_N', '150')
import R4_shadoworlds_mechanics_2 as base

_E = {}


class _T:
    def sleep(self, s):
        e = _E.get('e')
        if e is not None:
            for m in range(4):
                a = e.obj_addr(m)
                if e.r16(a + 0x20) < 999:
                    e.w16(a + 0x20, 999)
        _time.sleep(s)

    def __getattr__(self, k):
        return getattr(_time, k)


base.time = _T()


def run(e, log):
    _E['e'] = e
    r = base.run(e, log)
    r['hp_held'] = True
    return r
