"""Helpers for the R4 monster checks (light-bound monsters and lit patches).

hide_others(e, keep)    hide every visible monster but the ids in keep (type -> ~t), and move
                        hidden ones to cell (2, 2) so a gate "show" can't drop them into the test.
LightTrack(e, log, ids) poll each tracked monster's cell, its light bits, +0x07 bit 6 and state;
                        log every lit/dark change, the first lit tick, every lit -> dark move,
                        and keep a cell histogram.
"""
import struct
from _monsters import snap, fmt, light_at, LIGHT_DIRTY

MONSTERS = set(range(31, 38)) | set(range(56, 62))


def hide_others(e, keep, park=(2, 2)):
    hidden, parked = [], []
    for i in range(4, e.nobj()):
        a = e.obj_addr(i)
        t = e.s16(a)
        tt = ~t if t < 0 else t
        rid = e.r16(a + 0x26)
        if tt not in MONSTERS or rid in keep:
            continue
        if t >= 0:
            e.w16(a, ~t & 0xFFFF)
            hidden.append(rid)
        else:
            parked.append(rid)
        e.w16(a + 2, park[0] * 256 + 0x80)
        e.w16(a + 4, park[1] * 256 + 0x80)
    e.w16(LIGHT_DIRTY, 1)
    return hidden, parked


class LightTrack:
    def __init__(self, e, log, ids):
        self.e, self.log = e, log
        self.idx = {r: e.find_obj(r) for r in ids}
        self.t0 = e.ticks()
        self.st = {r: dict(first_lit=None, lit_to_dark=[], dark_to_lit=[], last=None, cells={},
                           dark_cells={}, states={}, bit6={}, polls=0) for r in ids}

    def poll(self, quiet=False):
        e = self.e
        t = e.ticks() - self.t0
        for r, i in self.idx.items():
            d = snap(e, i)
            if d['type'] < 0 or d['type'] == -1:
                continue
            cx, cy = d['x'] >> 8, d['y'] >> 8
            L = light_at(e, cx, cy)
            s = self.st[r]
            lit = L != 0
            if s['last'] is not None and lit != s['last'] and not quiet:
                (s['dark_to_lit'] if lit else s['lit_to_dark']).append(t)
                self.log(f't+{t} {r:04x} {"dark->lit" if lit else "LIT->DARK"} ({cx},{cy}) L{L} {fmt(d)}')
            if lit and s['first_lit'] is None:
                s['first_lit'] = t
                self.log(f't+{t} {r:04x} first lit cell ({cx},{cy}) L{L}')
            s['last'] = lit
            key = f'{cx},{cy}'
            h = s['cells'] if lit else s['dark_cells']
            h[key] = h.get(key, 0) + 1
            s['states'][d['state']] = s['states'].get(d['state'], 0) + 1
            b6 = (d['f07'] >> 6) & 1
            s['bit6'][b6] = s['bit6'].get(b6, 0) + 1
            s['polls'] += 1
        return t

    def reset(self):
        for s in self.st.values():
            s.update(cells={}, dark_cells={}, states={}, bit6={}, polls=0, lit_to_dark=[], dark_to_lit=[])
        self.t0 = self.e.ticks()

    def summary(self):
        out = {}
        for r, s in self.st.items():
            out[f'{r:04x}'] = dict(first_lit=s['first_lit'], lit_to_dark=s['lit_to_dark'],
                                   dark_to_lit=s['dark_to_lit'], lit_cells=s['cells'],
                                   dark_cells=s['dark_cells'], states=s['states'], bit6=s['bit6'],
                                   polls=s['polls'], now=fmt(snap(self.e, self.idx[r])))
        return out
