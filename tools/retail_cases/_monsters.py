"""Shared helpers for the monster retail checks (M1-M9, M12).

monster(tpl, x, y, ...)  builds a monster record from a retail template with the AI fields set
explicitly (state, target, territory, flags), so a case starts from a known state.
snap(e, idx) / Watch     read the AI fields of a live monster and log their changes per tick.
"""
import struct, time
from testmap import rec, cell, retail_record, TYPE

# record offsets (monsters.md "Record fields")
FIELDS = dict(x=(0x02, '>H'), y=(0x04, '>H'), f07=(0x07, 'B'), face=(0x08, 'B'), frame=(0x0A, '>H'),
              per=(0x10, 'B'), cnt=(0x11, 'B'), script=(0x1C, 'B'), spos=(0x1D, 'B'), hp=(0x20, '>H'),
              c28=(0x28, 'B'), state=(0x29, 'B'), scan=(0x2A, 'B'), tgt=(0x2B, 'B'), hp2e=(0x2E, 'B'),
              cool=(0x2F, 'B'))
STATES = {0: 'walk', 1: 'turnL', 2: 'turnR', 3: 'look', 4: 'dying', 5: 'chase', 6: 'pursue', 7: 'melee',
          8: 'ranged'}
SFX_COUNT = 0x28456          # word, ++ per effect actually played (not muted)
SFX_MUTE = 0x28458
LIGHT_DIRTY = 0x33070
MAPFLAGS = 0x34B4C           # pointer to the flags array (64 bytes per row)


def monster(tpl, x, y, id_, hp=50, state=5, target=0, terr=(0, 0, 0x40, 0x40), f07=0, face=6,
            period=1, avoid=0, aggr=0x99, sight=0x40, c28=1, scan=1, hp2e=None, attack=0, defence=0,
            dmg=0, hidden=True, **extra):
    """terr = (corner x, corner y, size x, size y) in cells. Default: harmless, whole level,
    already chasing `target`. hp2e None = low byte of hp (no first-tick grunt)."""
    if isinstance(tpl, str):
        tpl = retail_record(tpl)
    f = dict(x02=cell(x), x04=cell(y), x07=(f07, 1), x08=(face, 1), x10=(period, 1), x11=(0, 1),
             x12=(terr[2], 1), x13=(terr[3], 1), x14=(avoid, 1), x15=(0, 1), x16=(0xFFFF, 2),
             x18=(0, 2), x1b=(0, 1), x1c=(0x0100, 2), x1e=(terr[0], 1), x1f=(terr[1], 1), x20=(hp, 2),
             x22=(defence, 1), x23=(dmg, 1), x24=(attack, 1), x25=(aggr, 1), x26=(id_, 2), x28=(c28, 1),
             x29=(state, 1), x2a=(scan, 1), x2b=(target, 1), x2c=(sight, 1), x2d=(0, 1),
             x2e=((hp & 0xFF) if hp2e is None else hp2e, 1), x2f=(0, 1))
    t = struct.unpack('>h', tpl[:2])[0]
    t = ~t if t < 0 else t        # the template's type, visible
    # stored hidden: show() makes it appear (what a gate's "show" does)
    f['x00'] = ((~t if hidden else t) & 0xFFFF, 2)
    f.update(extra)
    return rec(tpl, **f)


def show(e, ids):
    """make hidden objects appear (type ~t -> t), as the gate action "show" does (no sound)"""
    for id_ in ids:
        i = e.find_obj(id_)
        a = e.obj_addr(i)
        t = e.s16(a)
        if t < 0:
            e.w16(a, ~t)
    e.w16(LIGHT_DIRTY, 1)


def snap(e, idx):
    r = e.obj(idx)
    d = {'type': struct.unpack('>h', r[:2])[0]}
    for k, (o, fmt) in FIELDS.items():
        d[k] = struct.unpack_from(fmt, r, o)[0]
    return d


def fmt(d):
    if d is None:
        return 'gone'
    return (f"t{d['type']} ({d['x'] / 256:6.3f},{d['y'] / 256:6.3f}) face{d['face']} "
            f"{STATES.get(d['state'], d['state'])}({d['state']}) c28={d['c28']} scan={d['scan']} "
            f"tgt={d['tgt']} scr={d['script']}.{d['spos']} fr={d['frame']} hp={d['hp']} 2e={d['hp2e']} "
            f"f07={d['f07']:02x} per={d['per']} cnt={d['cnt']} cool={d['cool']}")


class Watch:
    """Poll monsters (by id) and log every change of the chosen fields with the game tick."""

    def __init__(self, e, log, ids, keys=('x', 'y', 'face', 'state', 'tgt', 'script', 'hp', 'type'),
                 quiet_xy=False):
        self.e, self.log, self.ids, self.keys = e, log, ids, keys
        self.last = {}
        self.hist = {i: [] for i in ids}     # (tick, snap)
        self.quiet_xy = quiet_xy

    def idx(self, id_):
        return self.e.find_obj(id_)

    def poll(self):
        t = self.e.ticks()
        for id_ in self.ids:
            i = self.idx(id_)
            d = snap(self.e, i) if i is not None else None
            if d is not None and d['type'] == -1:
                d = None
            key = None if d is None else tuple(d[k] for k in self.keys)
            if self.last.get(id_, 'x') != key:
                self.last[id_] = key
                self.hist[id_].append((t, d))
                self.log(f't{t} {id_:04x} {fmt(d)}')
        return t

    def run(self, ticks, step=0.01, until=None):
        t0 = self.e.ticks()
        while self.e.ticks() - t0 < ticks:
            self.poll()
            if until and until():
                break
            time.sleep(step)
        return self.poll()


def party(e, n=4):
    out = []
    for i in range(n):
        r = e.obj(i)
        x, y = struct.unpack('>HH', r[2:6])
        out.append(dict(x=x / 256, y=y / 256, hp=struct.unpack('>H', r[0x20:0x22])[0], face=r[8],
                        script=r[0x1C], spos=r[0x1D]))
    return out


def light_at(e, x, y):
    base = e.r32(MAPFLAGS)
    return e.r8(base + y * 64 + x) & 3


def walk(e, member, x, y):
    """walk command to a map position in cells (snapped to the 1/8 lattice by the game)"""
    return e.command(0, member, cell(x), cell(y))


class Shots:
    """Track projectile records (default type 17 tfireb): creation tick, start position, velocity
    (+0x16/+0x18 per tick), damage (+0x1E), shooter (+0x20 = table offset), later positions."""

    def __init__(self, e, log, types=(17,)):
        self.e, self.log, self.types = e, log, types
        self.live = {}       # index -> entry
        self.all = []

    def poll(self):
        e = self.e
        t = e.ticks()
        n = e.nobj()
        tab = e.rd(0x44E20, 0x30 * n)
        seen = set()
        for i in range(4, n):
            r = tab[0x30 * i:0x30 * i + 0x30]
            ty = struct.unpack('>h', r[:2])[0]
            if ty not in self.types:
                continue
            x, y = struct.unpack('>HH', r[2:6])
            shooter = struct.unpack('>H', r[0x20:0x22])[0] // 0x30       # shooter's table index
            vel = struct.unpack('>hh', r[0x16:0x1A])
            ent = self.live.get(i)
            if ent is None or ent['shooter'] != shooter or ent['vel'] != vel:
                ent = dict(idx=i, t0=t, start=(x, y), last=(x, y), shooter=shooter, vel=vel, face=r[8],
                           dmg=struct.unpack('>H', r[0x1E:0x20])[0], path=[(t, x, y)])
                self.live[i] = ent
                self.all.append(ent)
                self.log(f't{t} shot #{len(self.all)} idx{i} at ({x / 256:.3f},{y / 256:.3f}) face{r[8]} '
                         f'vel {vel} dmg {ent["dmg"]} shooter idx {shooter} {r.hex()}')
            else:
                if (x, y) != ent['last']:
                    ent['path'].append((t, x, y))
                ent['last'] = (x, y)
            seen.add(i)
        for i in list(self.live):
            if i not in seen:
                del self.live[i]
        return t
