"""R3 combat helper: static model of DOS MAIN.EXE's per-member level arrival (image $909E-$9129,
the Amiga's party_level_arrive $11D48) with the carry loop's carried-bones bug at $9191
(`mov cx,0x26; shl al,cl`: on a 186+ / DOSBox the count is masked to 6, so bit 6 ($40) is set
instead of the dead member's bit; on an 8086 nothing is set). The leader-by-away-mask table at
CS:$912A has 16 entries; a mask with bit 6 reads code bytes $916A-$9179 instead.

    .venv/bin/python tools/retail_cases/_r3_combat.py      # outcome table for every case
For dead member D, bones carrier C (bones directly in a slot), starting leader L and every arrival
order of the three living members: 'switch' (all-away $0F test at $90C4 or a negative table byte
at $90F9 -> $90CB), or 'STUCK' (game stays on the old level) with the final leader number.
"""
import struct, itertools, os
from collections import Counter

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))


def table():
    d = open(os.path.join(ROOT, 'reference/shadowlands/dos/MAIN.EXE'), 'rb').read()
    img = d[struct.unpack('<H', d[8:10])[0] * 16:]
    return img[0x912A:0x912A + 0x50]


def sim(T, D, C, L, order, carry_bit):
    """carry_bit: what the carry loop ORs in: 0x40 (186+), 0 (8086) or 1 << D (Amiga / intended)"""
    mask, leader = 0, L
    for m in order:
        if m == C:
            mask |= carry_bit
        mask |= 1 << m
        if mask == 0x0F:
            return 'switch(all away)'
        if m == leader:
            b = T[mask]
            if b & 0x80:
                return f'switch(table {b:02x})'
            leader = b
    return f'STUCK leader={leader}' + (' (dead)' if leader == D else ' (garbage)' if leader > 3 else '')


if __name__ == '__main__':
    T = table()
    print('table 00-0F', T[:16].hex(' '), '| 40-4F', T[0x40:].hex(' '))
    for name, cb in (('intended', None), ('186+/DOSBox', 0x40), ('8086', 0)):
        print(name)
        for D in range(4):
            liv = [m for m in range(4) if m != D]
            for L in range(4):
                c = Counter(sim(T, D, C, L, o, (1 << D) if cb is None else cb)
                            for C in liv for o in itertools.permutations(liv))
                print(f'  dead {D} leader {L}:', dict(c))
