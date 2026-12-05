"""E3: does anything change monster +0x14 bits 1/4 (avoid pits / teleporters) or +0x07 bits 1/2/5
(avoid switches / wanted light / light-sensitive) at runtime?

One retail record of each monster type (their own +0x07/+0x14), all set chasing member 0 with
whole-level territory, in a closed field with a pit, a teleporter and a floor switch. The party
stands still and is kept alive (HP re-poked). Every monster record's +0x07 and +0x14 is polled
continuously for ~4000 game ticks; every change (any bit) is logged with the tick."""
import os, sys, struct, time
from testmap import Level, retail_record, rec, cell, TYPE

# all 12 at once runs the game out of module heap ("out of heap!"), so two sets: E3_SET=a|b
SETS = {'a': 'monster4 monster5 monster7 tanubis trat'.split(),
        'b': 'monster1 monster2 monster6 tmummy tfireman tvalk'.split()}
TYPES = SETS[os.environ.get('E3_SET', 'a')]
SPOTS = [(20.5, 12.5), (24.5, 12.5), (28.5, 12.5), (32.5, 12.5), (20.5, 22.5), (24.5, 22.5),
         (28.5, 22.5), (32.5, 22.5), (36.5, 14.5), (36.5, 20.5), (16.5, 24.5), (16.5, 10.5)]


def level():
    lv = Level()
    lv.room(6, 6, 40, 28)
    lv.start = (10, 17)
    for k, (n, (x, y)) in enumerate(zip(TYPES, SPOTS)):
        r = retail_record(n)
        # no ranged attacks (+0x07 bit 7 off; the Anubis volleys killed the others), 999 HP
        lv.add(r, x, y, x00=TYPE[n], x07=(r[7] & 0x7F, 1), x20=999, x23=(0, 1), x12=(0x40, 1), x13=(0x40, 1), x1e=0, x1f=0, x26=0x7F10 + k,
               x28=1, x29=5, x2b=0, x16=0xFFFF)
    pit = retail_record('tpit')
    lv.add(pit, 15.5, 17.5, x12=0, x16=cell(30.5), x18=cell(26.5), x1b=0, x26=0x7F01)
    tele = retail_record('ttele')
    lv.add(tele, 15.5, 13.5, x00=TYPE['ttele'], x26=0x7F02)
    lv.add(retail_record('tfswitch'), 15.5, 21.5, x26=0x7F03)
    return lv


def run(e, log):
    ids = list(range(0x7F10, 0x7F10 + len(TYPES)))
    idx = {i: e.find_obj(i) for i in ids}
    log('indices', {f'{k:04x}': v for k, v in idx.items()})
    for i in range(4):
        log('member', i, e.obj(i).hex())
    ctrl = [e.ctrl(m) for m in range(4)]
    last = {}
    changes = []
    t0 = e.ticks()
    tl = time.time()
    while e.ticks() - t0 < 4000 and time.time() - tl < 240:
        n = e.nobj()
        tab = e.rd(0x44E20, 0x30 * n)
        byid = {struct.unpack('>H', tab[0x30 * k + 0x26:0x30 * k + 0x28])[0]: k for k in range(n)}
        for id_ in ids:
            i = byid.get(id_)
            if i is None:
                continue
            r = tab[0x30 * i:0x30 * i + 0x30]
            t = struct.unpack('>h', r[:2])[0]
            key = (t, r[7], r[0x14], r[0x15], r[0x29])
            prev = last.get(id_)
            if prev != key:
                if prev and (prev[1] != key[1] or prev[2] != key[2]):
                    changes.append((e.ticks() - t0, f'{id_:04x}', TYPES[id_ - 0x7F10], prev, key))
                    log(f'  t+{e.ticks() - t0} {TYPES[id_ - 0x7F10]} type/+07/+14/+15/state {prev} -> {key}')
                last[id_] = key
        for m in range(4):                       # keep the party alive
            if e.r16(e.obj_addr(m) + 0x20) < 15:
                e.w16(e.obj_addr(m) + 0x20, 30)
            e.w16(ctrl[m] + 0x44, 0)
        time.sleep(0.005)
    e.shot('e3.png')
    same = lambda a, b: (a if a >= 0 else ~a) == (b if b >= 0 else ~b)
    rel = [c for c in changes if same(c[3][0], c[4][0]) and
           ((c[3][1] ^ c[4][1]) & 0x26 or (c[3][2] ^ c[4][2]) & 0x12)]
    return {'ticks': e.ticks() - t0, 'n_changes': len(changes), 'relevant_bit_changes': rel[:20],
            'final': {TYPES[k - 0x7F10]: v for k, v in last.items()}}
