"""Shared helpers for the magic checks (S1-S12, docs/retail-checks.md).

Setup pokes used here (state set before the tested behaviour runs):
  give()      puts an object into a member's hand exactly as pick-up ($13B96) does: record +0x14 b0
              (carried), +0x16 = holder offset, position = holder, hand slot = object offset, old
              hand item pushed to the first free slot. Weight/light resync is not called.
  set_magic() writes ctrl +0x3B (magic level).
cast() queues command 8 exactly as ui_attack_or_cast ($AF54) builds it:
  word 8, word member, word x, word y (1/256 cell), long scroll record, long target record (-1).
"""
import struct
from testmap import Level, retail_record, rec, cell

OBJ = 0x44E20
CMDQ = 0x33960
SCROLL = retail_record('tscroll')
SPELLS = ['FIREBALL', 'LIGHT', 'ARMOUR', 'MINE', 'FREEZE', 'HEAL', 'STRENGTH', 'WATERBALL',
          'DARKNESS', 'LIGHTENING', 'POISON CLOUD', 'MULTI FIREBALL', 'MULTI WATERBALL', 'UNLOCK',
          'UNDEAD']


def scroll(spell, id_, power=50):
    """a loose scroll record (place with lv.add(scroll(..), x, y))"""
    return rec(SCROLL, x29=(spell, 1), x1e=(power, 1), x1f=(power, 1), x26=id_)


def addr(i):
    return OBJ + 0x30 * i


def give(e, member, idx):
    c = e.ctrl(member)
    a = addr(idx)
    e.w8(a + 0x14, e.r8(a + 0x14) | 1)
    e.w16(a + 0x16, member * 0x30)
    e.wr(a + 2, e.rd(addr(member) + 2, 4))
    hand = e.s16(c + 8)
    if hand >= 0:
        for s in range(1, 16):
            if e.s16(c + 8 + 2 * s) < 0:
                e.w16(c + 8 + 2 * s, hand)
                break
    e.w16(c + 8, idx * 0x30)


def hand(e, member, slot=0):
    v = e.s16(e.ctrl(member) + 8 + 2 * slot)
    return None if v < 0 else v // 0x30


def set_magic(e, member, lvl):
    e.w8(e.ctrl(member) + 0x3B, lvl)


def magic(e, member):
    return e.r8(e.ctrl(member) + 0x3B)


def cast(e, member, x, y, scroll_idx, target_idx=None):
    tgt = 0xFFFFFFFF if target_idx is None else addr(target_idx)
    body = struct.pack('>HHHII', member, cell(x) & 0xFFFF, cell(y) & 0xFFFF, addr(scroll_idx), tgt)
    for k in range(6):
        a = CMDQ + 16 * k
        if e.s16(a) < 0:
            e.wr(a + 2, body)
            e.w16(a, 8)
            return k
    raise RuntimeError('command queue full')


def pos(e, i):
    x, y = struct.unpack('>HH', e.rd(addr(i) + 2, 4))
    return x / 256, y / 256


def hp(e, i):
    return e.r16(addr(i) + 0x20)


def typ(e, i):
    return e.s16(addr(i))


def find_type(e, t):
    """indices of live objects of type t (hidden ones too, as ~t)"""
    out = []
    for i in range(4, e.nobj()):
        v = e.s16(addr(i))
        if v == t or v == ~t:
            out.append(i)
    return out


def member_state(e, m):
    c = e.ctrl(m)
    return dict(hp=hp(e, m), pend=e.r16(c + 0x44), force=e.r8(c + 0x52), type=typ(e, m),
                pos=pos(e, m), face=e.r8(addr(m) + 0x08))


def snap(e):
    """compact table of non-party objects: idx type pos hp"""
    out = []
    for i in range(4, e.nobj()):
        t = typ(e, i)
        if t == -1:
            continue
        out.append((i, t, pos(e, i), hp(e, i)))
    return out


def tough(e, hp_=200, members=range(4)):
    """setup: raise HP and max HP so a test blast doesn't end the game; food/water full"""
    for m in members:
        e.w16(addr(m) + 0x20, hp_)
        e.w16(e.ctrl(m) + 0x50, hp_)
        e.w8(e.ctrl(m) + 0x40, 70)
        e.w8(e.ctrl(m) + 0x41, 70)


def floor_click(e):
    """the map point of the last view click (pick_floor_point saves it at $CA7A/$CA7C, 1/256 cell)"""
    return e.s16(0xCA7A) / 256, e.s16(0xCA7C) / 256


def penned(tpl, x, y, hp_, id_):
    """a monster kept on its own cell: territory 1x1 at its cell, aggression 0, sight 1, visible,
    no carried item, HP hp_ (set in both +0x20 and +0x2E)"""
    t = struct.unpack('>h', tpl[:2])[0]
    return rec(tpl, x00=(t if t >= 0 else ~t, 2), x02=cell(x), x04=cell(y), x12=(1, 1), x13=(1, 1),
               x16=0xFFFF, x1e=(int(x), 1), x1f=(int(y), 1), x20=hp_, x25=(0, 1), x2c=(1, 1),
               x29=(0, 1), x2e=(hp_ & 0xFF, 1), x26=id_, x1b=(0, 1))
