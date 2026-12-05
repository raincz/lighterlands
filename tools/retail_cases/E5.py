"""E5: the monster reach probe ($11514) against a wall.

A monster4 (box $80) is placed exactly centred at (20.5, 16.5), idle (look state, late scan). Cell (20,15), the row ahead of its north face, has a west wall stub.
Member 0 walks round the east side to touch the north face; then the monster is put in melee
with member 0 (+0x2B/+0x28/+0x29 as a bump would set them), so it turns north and its
front slab (one unit thick, full $80 width, touching x = 20.0 exactly, which counts as crossing)
reaches the stub. A 0x80 monster can't walk into that spot itself (its step box would hit the
stub first, earlier runs run1-nowall/run2-gap), so this is the only way into the situation. Breakpoints (UAE debugger):
  $11560  after box_wall_check: Z=1 = the slab touched a wall; d4 = the stale reach used next
  $115A6  'in reach' exit: a1 = the member found
  $115A2  'nobody' exit
Members 1-3 are sent far away (top-left corner) first, so any 'in reach' for them is the quirk."""
import os, sys, re, struct, time
from testmap import Level, retail_record, cell, TYPE

M4 = (20.5, 16.5)         # exactly centred; placed in melee (state 7) with member 0
NORTH = (20.5, 15.75)     # member 0 ends here, touching the monster's north face


def level():
    lv = Level()
    lv.room(6, 8, 34, 26)
    lv.wall_w(20, 15)      # a wall stub: west edge of cell (20,15) only (the row ahead of the monster)
    lv.start = (20, 17)
    r = retail_record('monster4')
    lv.add(r, *M4, x07=(0, 1), x14=(0, 1), x12=(1, 1), x13=(1, 1), x1e=(20, 1), x1f=(16, 1),   # territory = its own cell: no scans
           x20=999,
           x23=(0, 1), x25=(0x99, 1), x26=0x7F01, x08=(4, 1), x28=0, x29=3, x2a=(0xFF, 1), x2b=1, x1c=0, x16=0xFFFF)
    return lv


REG = re.compile(r'([DA][0-7]) ([0-9A-F]{8})')


def regs(s):
    r = dict(REG.findall(s))
    m = re.search(r'Z=(\d)', s)
    r['Z'] = m.group(1) if m else '?'
    pc = re.findall(r'^([0-9A-F]{8}) ', s, re.M)
    r['PC'] = pc[-1] if pc else '?'
    return r


def run(e, log):
    i = e.find_obj(0x7F01)
    a = e.obj_addr(i)
    # it may have shuffled inside its one-cell territory during boot: put it back exactly centred
    e.w8(a + 0x29, 3); e.w8(a + 0x2A, 0xFF)
    e.wr(a + 2, struct.pack('>HH', cell(M4[0]), cell(M4[1])))
    for m, (x, y) in zip((1, 2, 3), ((8.5, 9.5), (9.5, 9.5), (10.5, 9.5))):
        e.command(0, m, cell(x), cell(y))
    e.wait_ticks(60)
    # member 0 walks round the monster's east side to its north face (not crossing the stub)
    for wx, wy in ((21.25, 17.25), (21.25, 15.75), NORTH):
        e.command(0, 0, cell(wx), cell(wy)); e.wait_ticks(40)
    pos = [(e.r16(e.obj_addr(m) + 2) / 256, e.r16(e.obj_addr(m) + 4) / 256) for m in range(4)]
    r = e.rd(a, 0x30)
    log('members', pos, 'monster state', r[0x29], 'target', r[0x2B], 'facing', r[8],
        'at', struct.unpack('>HH', r[2:6]))
    hp0 = [e.r16(e.obj_addr(m) + 0x20) for m in range(4)]
    out = e.dbg('f 11560', 'f 115a6', 'f 115a2')          # emulation paused from here
    log(out[-200:])
    e.wr(a + 2, struct.pack('>HH', cell(M4[0]), cell(M4[1])))     # exactly centred again (it walks
    e.w8(a + 8, 0)                                                 # in its cell), facing north,
    e.w8(a + 0x2B, 0); e.w8(a + 0x28, 0); e.w8(a + 0x29, 7)       # melee with member 0
    t0 = e.ticks()
    hits = []
    for k in range(16):
        e.go()
        s = e.wait_break(timeout=20)
        if s is None:
            log('no break'); break
        rg = regs(s)
        a1 = int(rg.get('A1', '0'), 16)
        a0 = int(rg.get('A0', '0'), 16)
        who = (a1 - 0x44E20) // 0x30 if 0x44E20 <= a1 < 0x50000 else None
        h = dict(pc=rg['PC'], Z=rg['Z'], d4=rg.get('D4'), d7=rg.get('D7'), a0=hex(a0), a1=hex(a1), a1_idx=who,
                 tick=e.ticks() - t0)
        hits.append(h)
        log(h)
    # (the emulator is left in the debugger: 'fd' + 'g' after wait_break did not resume reliably)
    r = e.rd(a, 0x30)
    hp1 = [e.r16(e.obj_addr(m) + 0x20) for m in range(4)]
    log('monster state', r[0x29], 'target', r[0x2B], 'script', r[0x1C], 'HP', hp0, hp1)
    return {'members': pos, 'breaks': hits, 'hp_before': hp0, 'hp_after': hp1, 'monster_target_after': r[0x2B]}
