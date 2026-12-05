"""R4-sound 5 (Shadoworlds Amiga): which modules make the requests seen in R4-sound 1/3 (return
addresses $53D46: the `$13` per member at a teleport; $5477E (level 11) and $54F4C (level 0): `$00`
twice in the post-transit mute)? Maps each address to the module (module_ptrs $1B5C0, one long per
type, indexed by type: $11A6..$11AE) whose code starts nearest below it, on level 11 and on level 0, and lists that type's
objects on the level."""
import struct
import sw_amiga_emu as sw
import _r4_sound as r4  # noqa: F401  (launch workaround)

ADDRS = (0x53D46, 0x5477E, 0x54F4C)


def owners(e, log, tag):
    names = sw.sw_type_names()
    ptrs = {t: e.r32(0x1B5C0 + 4 * t) for t in range(1, 82)}   # long per type, type 0 first ($11A6..$11AE)
    out = {}
    for a in ADDRS:
        cand = [(a - p, t) for t, p in ptrs.items() if 0 < p <= a]
        d, t = min(cand) if cand else (None, None)
        objs = []
        for i, r in e.all_objs():
            ty = struct.unpack('>h', r[:2])[0]
            tt = ~ty if ty < 0 else ty
            if tt == t:
                objs.append((i, struct.unpack('>H', r[0x26:0x28])[0], round(struct.unpack('>H', r[2:4])[0] / 256, 2),
                             round(struct.unpack('>H', r[4:6])[0] / 256, 2), 'hidden' if ty < 0 else 'shown'))
        out[hex(a)] = dict(type=t, name=names.get(t), module=hex(ptrs.get(t, 0)), offset=hex(d) if d else None,
                           objs=objs[:12])
        log(tag, hex(a), out[hex(a)])
    return out


def run(e, log):
    L = e.leader(); p = e.pos(L)
    res = {'11': owners(e, log, 'L11')}
    e.goto(0, 42.5, 20.5, log=log); e.wait_ticks(30)
    res['0'] = owners(e, log, 'L0')
    return res
