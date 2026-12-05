"""R2-sound 2b (Shadoworlds Amiga): which effect ids do melee and throwing request, and do they play?

Setup as R2_sound_2 (W5 room, level index 0, monster4 10136 defence 0, HP held at 999; SW monster4
has no sounds). A UAE breakpoint on api_ee $2CCE8 logs every request: id (6(sp)), pitch slot
(4(sp)), game tick and the play count $2CCE4 at the call; the play count at the next break (or the
end) tells whether it played. Requests that fail the $9FFEF mask ($2CD04) leave the count alone.
  fists: hand slot emptied, attack command at the monster (walks up, punches)
  sword: sword 10952 in hand, the same
  throw: sword thrown 3 cells west (toward the monster)"""
import re, time, struct
from _shadoworlds import give, slots

MON, SWORD = 10136, 10952
PLAYS = 0x2CCE4
REG = re.compile(r'([DA][0-7]) ([0-9A-F]{8})')


def idle(e, L, timeout=20):
    a = e.obj_addr(L)
    e.w16(a + 0x1C, 0); e.w16(a + 0x10, 0); e.w16(a + 0x0A, 0)
    e.wait_ticks(5)


def requests(e, log, secs, m):
    rows = []
    ma = e.obj_addr(m)
    e.dbg('f 2cce8')
    t0 = time.time()
    while time.time() - t0 < secs:
        e.go()
        s = e.wait_break(timeout=max(1, secs - (time.time() - t0)))
        if s is None:
            break
        r = dict(REG.findall(s))
        sp = int(r['A7'], 16)
        slot, id_ = struct.unpack('>HH', e.rd(sp + 4, 4))
        rows.append(dict(tick=e.ticks(), id=id_, slot=slot, plays=e.r16(PLAYS), ret=e.r32(sp)))
        if e.r16(ma + 0x20) < 900:
            e.w16(ma + 0x20, 999)
    # leave the debugger
    e.dbg('fd'); e.go()
    time.sleep(0.5)
    end = e.r16(PLAYS)
    for i, row in enumerate(rows):
        nxt = rows[i + 1]['plays'] if i + 1 < len(rows) else end
        row['played'] = (nxt - row['plays']) & 0xFFFF
        row['ret'] = hex(row['ret'])
    return rows


def run(e, log):
    res = {}
    e.goto(0, 42.5, 20.5, log=log)
    e.wait_ticks(30)
    L = e.leader()
    m = e.find_obj(MON)
    ma = e.obj_addr(m)
    e.w8(ma + 0x22, 0); e.w16(ma + 0x20, 999)
    sw = e.find_obj(SWORD)
    for tag, hand in (('fists', None), ('sword', sw)):
        idle(e, L)
        if hand is None:
            e.w16(e.ctrl(L) + 8, 0xFFFF)
        else:
            give(e, L, hand, 0)
        e.wait_ticks(3)
        log(tag, 'slots', slots(e, L)[:2], 'script', e.r8(e.obj_addr(L) + 0x1C))
        e.command(6, L, e.r16(ma + 2), e.r16(ma + 4), m)
        hp0 = e.r16(ma + 0x20)
        rows = requests(e, log, 25, m)
        log(f'[{tag}]', rows)
        res[tag] = [(r['tick'], hex(r['id']), r['slot'], r['played'], r['ret']) for r in rows]
    idle(e, L)
    give(e, L, sw, 0)
    e.wait_ticks(3)
    e.command(5, L, -3 * 256 & 0xFFFF, 0)
    rows = requests(e, log, 15, m)
    log('[throw]', rows, 'sword', e.pos(sw), hex(e.r8(e.obj_addr(sw) + 0x14)), 'hand', slots(e, L)[0])
    res['throw'] = [(r['tick'], hex(r['id']), r['slot'], r['played'], r['ret']) for r in rows]
    e.shot('end.png')
    return res
