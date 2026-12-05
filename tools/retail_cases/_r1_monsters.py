"""Helpers for the round-1 monsters.md checks (R1_monsters_*): per-tick party HP/FORCE/pending
and monster AI field tracing in one poll loop."""
import struct, time
from _monsters import snap, fmt, STATES


class PartyMonWatch:
    """Log every change of member HP / FORCE / pending damage and of the monsters' AI fields.
    events: list of (tick, kind, data)."""

    def __init__(self, e, log, mon_ids, members=range(4), quiet=False):
        self.e, self.log, self.mon_ids, self.members, self.quiet = e, log, mon_ids, list(members), quiet
        self.a = {m: e.obj_addr(m) for m in self.members}
        self.c = {m: e.ctrl(m) for m in self.members}
        self.last = {}
        self.events = []
        self.blows = []          # (tick, monster id, target) at each entry into script 2
        self.mlast = {}

    def poll(self):
        e = self.e
        t = e.ticks()
        for m in self.members:
            v = (e.r16(self.a[m] + 0x20), e.r8(self.c[m] + 0x52), e.r16(self.c[m] + 0x44), e.r16(self.c[m] + 0x48))
            if self.last.get(m) != v:
                if m in self.last:
                    o = self.last[m]
                    self.events.append((t, 'member', m, o, v))
                    if not self.quiet:
                        self.log(f't{t} m{m} hp {o[0]}->{v[0]} force {o[1]}->{v[1]} pend {v[2]} shown {v[3]}')
                self.last[m] = v
        for id_ in self.mon_ids:
            i = e.find_obj(id_)
            d = snap(e, i) if i is not None else None
            key = None if d is None else (d['state'], d['tgt'], d['script'], d['hp'], d['x'] >> 5, d['y'] >> 5)
            if self.mlast.get(id_, 'x') != key:
                old = self.mlast.get(id_)
                if d is not None and d['script'] == 2 and (old is None or old == 'x' or old[2] != 2):
                    self.blows.append((t, id_, d['tgt']))
                self.mlast[id_] = key
                if not self.quiet:
                    self.log(f't{t} {id_:04x} {fmt(d)}')
        return t

    def run(self, ticks, step=0.004, until=None):
        t0 = self.e.ticks()
        while self.e.ticks() - t0 < ticks:
            self.poll()
            if until and until():
                break
            time.sleep(step)
        return self.poll()
