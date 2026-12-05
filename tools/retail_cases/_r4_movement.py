"""Helpers for the round-4 movement.md checks (R4_movement_*.py).

    import importlib.util, os
    _s = importlib.util.spec_from_file_location('r4m', os.path.join(os.path.dirname(os.path.abspath(__file__)), '_r4_movement.py'))
    r4m = importlib.util.module_from_spec(_s); _s.loader.exec_module(r4m)

Sampler(e, probes)   background thread reading Amiga memory with its own /proc/PID/mem fd (pread),
                     so it can sample every few ms while the main thread drives the game (e.g. a
                     blocking go_through_exit). probes: {name: (addr, size)} or
                     {name: fn(sampler) -> value}; .rows = list of (wall time, values...) recorded
                     on every change. Sampler.by_id(id_, off, size) reads a field of the object with
                     global id +0x26 = id_, re-resolved on every sample (indices change at a load).
"""
import importlib.util, os, sys, threading, time, struct

HERE = os.path.dirname(os.path.abspath(__file__))
_s = importlib.util.spec_from_file_location('r3m', os.path.join(HERE, '_r3_movement.py'))
r3m = importlib.util.module_from_spec(_s); _s.loader.exec_module(r3m)
OA, oaddr, plate, route = r3m.OA, r3m.oaddr, r3m.plate, r3m.route

TICKS = 0x358CA
CUR_LEVEL = 0x358DA
SFX_COUNT = 0x28456
SFX_MUTE = 0x28458
GATES = 0x33000


class Sampler:
    def __init__(self, e, probes, period=0.002):
        self.e, self.probes, self.period = e, probes, period
        if e.base is None:
            e.find_base()
        self.fd = os.open(f'/proc/{e.st["uae"]}/mem', os.O_RDONLY)
        self.rows, self._stop = [], False
        self.t = threading.Thread(target=self._run, daemon=True)

    def read(self, addr, size):
        b = os.pread(self.fd, size, self.e.base + addr)
        return int.from_bytes(b, 'big')

    def snap(self):
        n = self.read(0x33006, 2) + 1
        if n > 0x200:
            n = 0x200
        t = os.pread(self.fd, 0x30 * n, self.e.base + 0x44E20)
        self.ids = {}
        for i in range(n):
            if t[0x30 * i:0x30 * i + 2] == b'\xff\xff':
                continue
            self.ids.setdefault(int.from_bytes(t[0x30 * i + 0x26:0x30 * i + 0x28], 'big'), i)
        self.tab = t

    def by_id(self, id_, off, size):
        i = self.ids.get(id_)
        if i is None:
            return -1
        return int.from_bytes(self.tab[0x30 * i + off:0x30 * i + off + size], 'big')

    def _run(self):
        last = None
        while not self._stop:
            try:
                self.snap()
                st = tuple(p(self) if callable(p) else self.read(*p) for p in self.probes.values())
            except Exception as ex:          # keep sampling through transient read errors
                self.err = repr(ex)
                time.sleep(self.period)
                continue
            if st != last:
                self.rows.append((time.time(),) + st)
                last = st
            time.sleep(self.period)

    def start(self):
        self.t.start(); return self

    def stop(self):
        self._stop = True; self.t.join(); os.close(self.fd)
        return self.rows

    def fmt(self, row):
        return ' '.join(f'{k}={v:x}' for k, v in zip(self.probes, row[1:]))
