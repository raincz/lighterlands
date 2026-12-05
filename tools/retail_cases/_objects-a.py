"""Shared helpers for the O1-O8 retail checks (objects/puzzles batch A).

Import from a case with:  OA = _load_helper()  (see _helper() below; the file name has a dash).
- retail map/objects/gates of any level (static), ASCII map dump
- exit_to(): a level-1 test map whose exit hands the party to a retail level
- party helpers: give items, walk all members, member positions
"""
import os, sys, struct, time
sys.path.insert(0, os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
import testmap
from testmap import (Level, retail_record, rec, cell, level_records, describe, disk_file, bk_decode,
                     express_levels, TYPE_NAMES)

DISK = None


def _disk():
    global DISK
    if DISK is None:
        DISK = open(testmap.DISK2, 'rb').read()
    return DISK


def level_dims(n):
    ll = disk_file('llist.obj', _disk())[40 * (n - 1):40 * n]
    return struct.unpack('>HH', ll[:4])


def level_map(n):
    w, h = level_dims(n)
    m = disk_file(f'mmap{n:03}.pak', _disk())
    raw, _ = bk_decode(m, struct.unpack('>I', m[:4])[0], 4)
    return w, h, raw[:w * h], raw[w * h:2 * w * h]


def tname(r):
    t = struct.unpack('>h', r[:2])[0]
    return TYPE_NAMES[~t if t < 0 else t], t < 0


def objs(n, box=None):
    out = []
    for i, r in enumerate(level_records(n)):
        x, y = struct.unpack('>HH', r[2:6])
        if box and not (box[0] <= x / 256 < box[2] and box[1] <= y / 256 < box[3]):
            continue
        out.append((i, r))
    return out


def gates(n):
    """parsed gates of level n: list of dict(off, mode, inputs, target, action, delay, revert)"""
    t = express_levels(disk_file('express.pak', _disk()))[n - 1]
    p, out = 0, []
    while t[p + 1] != 0xFF:
        k = (t[p + 1] & 7) + 1
        ins = [struct.unpack('>HH', t[p + 4 + 4 * j:p + 8 + 4 * j]) for j in range(k)]
        q = p + 4 + 4 * k
        tgt, act, d, rv = struct.unpack('>HHBB', t[q:q + 6])
        out.append(dict(off=p, mode=t[p + 2], inputs=ins, target=tgt, action=act, delay=d, revert=rv))
        p = q + 6
    return out


def ascii_map(n, x0, y0, x1, y1):
    """rows of text: each cell 2 chars: west wall '|', north wall '_' (drawn as overline marker)."""
    w, h, A, B = level_map(n)
    lines = ['    ' + ''.join(f'{x % 100:<3}' if x % 2 == 0 else '   ' for x in range(x0, x1 + 1))]
    for y in range(y0, y1 + 1):
        top, mid = '    ', f'{y:3} '
        for x in range(x0, x1 + 1):
            a = A[y * w + x] if 0 <= x < w and 0 <= y < h else 0
            top += '+' + ('--' if a & 0x20 else '  ')
            mid += ('|' if a & 0x10 else ' ') + f'{a & 15:x} '
        lines += [top, mid]
    return '\n'.join(lines)


def exit_level(target_level, dest, start=(5, 5), extra=None):
    """Blank level 1 with one exit at (8.5, 5.5) that sends whoever walks into it to retail level
    `target_level` (1-based) at dest (x, y). Returns (Level, exit index)."""
    lv = Level()
    lv.room(2, 2, 12, 9)
    lv.start = start
    ex = retail_record(id=10898)          # a level-8 texit used as template
    i = lv.add(ex, 8.5, 5.5, x12=(target_level - 1, 2), x16=cell(dest[0]), x18=cell(dest[1]),
               x1b=(0, 1), x26=0x7F10)
    if extra:
        extra(lv)
    return lv, i


# ---------- live game ----------
OBJ = 0x44E20


def pos(e, i):
    x, y = struct.unpack('>HH', e.rd(OBJ + 0x30 * i + 2, 4))
    return x / 256, y / 256


def walk(e, member, x, y):
    return e.command(0, member, cell(x), cell(y))


def go_through_exit(e, log, ex_xy=(8.5, 5.5), timeout_ticks=600):
    """walk every member into the exit until the level changes"""
    lvl0 = e.r16(0x358DA)
    t0 = e.ticks()
    for m in range(4):
        for _ in range(6):
            if e.r16(0x358DA) != lvl0:
                break
            walk(e, m, *ex_xy)
            e.wait_ticks(25)
            rec_ = e.obj(m)
            if rec_[0x1b] != 0 or e.r8(0x3557C) & (1 << m):
                break
    ok = e.wait_until(lambda: e.r16(0x358DA) != lvl0, timeout=120)
    e.wait_ticks(10)
    log(f't{e.ticks()} level now {e.r16(0x358DA)} (was {lvl0}); party at '
        + ' '.join(f'{pos(e, m)}' for m in range(4)))
    return ok


def give(e, member, slot, obj_index):
    """put object index into a member's inventory slot (setup poke). The item is marked carried
    the way the game does it: +0x1B kept, position = member; carried flag see note."""
    c = e.ctrl(member)
    e.w16(c + 8 + 2 * slot, obj_index)


def find_type(e, name, hidden=None):
    t = testmap.TYPE[name]
    out = []
    for i in range(4, e.nobj()):
        v = e.s16(OBJ + 0x30 * i)
        if v == t or (hidden is not False and v == ~t):
            out.append(i)
    return out


def ui_target_cmd(e, member, idx, wall=None, cmd=None):
    """Build a take/operate command exactly as ui_mode_take ($B09A) does for object idx.
    wall: None = auto (wall-mounted class bit +0x24 bit 3 of the module), True/False to force."""
    a = OBJ + 0x30 * idx
    x, y = e.r16(a + 2), e.r16(a + 4)
    mod = e.r32(a + 0x0C)
    m36 = e.r8(mod + 0x36)
    c = 3 if m36 & 4 else 1
    if cmd is not None:
        c = cmd
    if wall is None:
        wall = bool(e.r8(a + 0x15) & 8) or bool(e.r8(mod + 0x24) & 8)   # wall-mounted
    d3 = 0
    if wall:
        d7 = 0xC0 if m36 & 2 else 0x60
        if y & 0xFF == 0:
            d3, y = 2, y + d7
        else:
            d3, x = 1, x - d7
    return e.command(c, member, x, y, idx, d3)


def use_on_cmd(e, member, idx, wall=None):
    """command 4 (use the hand item on idx: lock, slot, altar, fountain) like $AE6E builds it,
    using the object's own position as the clicked point"""
    a = OBJ + 0x30 * idx
    x, y = e.r16(a + 2), e.r16(a + 4)
    mod = e.r32(a + 0x0C)
    m36 = e.r8(mod + 0x36)
    if wall is None:
        wall = bool(e.r8(a + 0x15) & 8) or bool(e.r8(mod + 0x24) & 8)   # wall-mounted
    d3 = 0
    if wall:
        d7 = 0xC0 if m36 & 2 else 0x60
        if y & 0xFF == 0:
            d3, y = 2, y + d7
        else:
            d3, x = 1, x - d7
    return e.command(4, member, x, y, idx, d3)


def slots(e, member):
    c = e.ctrl(member)
    return [s if s < 0 else s // 0x30 for s in struct.unpack('>17h', e.rd(c + 8, 34))]


def take(e, member, idx, log=None, ticks=200):
    ui_target_cmd(e, member, idx)
    ok = e.wait_until(lambda: slots(e, member)[0] == idx, timeout=60)
    if log:
        log(f't{e.ticks()} member {member} take obj {idx}: {"ok" if ok else "FAILED"}')
    return bool(ok)


def walk_wait(e, member, x, y, timeout=60, tol=0.2):
    """queue a walk (re-queued if the member was busy and dropped it) and wait to arrive"""
    t0 = time.time()
    while time.time() - t0 < timeout:
        walk(e, member, x, y)
        for _ in range(40):
            e.wait_ticks(2)
            px, py = pos(e, member)
            if abs(px - x) <= tol and abs(py - y) <= tol:
                e.wait_ticks(3)
                return True
            if not (e.r8(OBJ + 0x30 * member + 0x14) & 2):
                break
    return False


def track_flight(e, idx, log, max_ticks=200, extra=None):
    """log an item's position/height/+0x14/type each tick until it has been at height 0 and
    unmoved for 10 ticks. Returns list of (tick, x, y, height, flags14, type)."""
    hist, seen, still = [], None, 0
    t0 = e.ticks()
    last_t = None
    while e.ticks() - t0 < max_ticks:
        t = e.ticks()
        if t == last_t:
            time.sleep(0.003); continue
        last_t = t
        a = OBJ + 0x30 * idx
        st = (round(e.r16(a + 2) / 256, 4), round(e.r16(a + 4) / 256, 4), e.r8(a + 6), e.r8(a + 0x14), e.s16(a))
        if extra:
            st = st + (extra(),)
        if st != seen:
            log(f'  t{t} obj{idx} x {st[0]} y {st[1]} h {st[2]} +14 {st[3]:#x} type {st[4]}' + (f' {st[5]}' if extra else ''))
            hist.append((t,) + st); seen = st; still = 0
        else:
            still += 1
            if st[2] == 0 and still >= 10 and t - t0 > 5:
                break
    return hist


def throw(e, member, tx, ty):
    """command 5: its x/y are the DELTA from the thrower to the target point (1/256 cell), not a
    map position: the handler $135BA feeds them straight to vec_toward ($13844)."""
    a = OBJ + 0x30 * member
    return e.command(5, member, cell(tx) - e.r16(a + 2), cell(ty) - e.r16(a + 4))


def enqueue_raw(e, cmd, member, words):
    """write a command entry: cmd, member, then up to 6 raw words (x, y, ...)"""
    body = struct.pack('>H', member) + b''.join(struct.pack('>H', w & 0xFFFF) for w in words)
    body = body.ljust(14, b'\0')
    for k in range(6):
        a = 0x33960 + 16 * k
        if e.s16(a) < 0:
            e.wr(a + 2, body)
            e.w16(a, cmd)
            return k
    raise RuntimeError('command queue full')


def put(e, member, x, y):
    """command 2 as ui_mode_put_throw ($B470) builds it for a floor point: walk x, walk y,
    height flags 0, put x, put y"""
    return enqueue_raw(e, 2, member, [cell(x), cell(y), 0, cell(x), cell(y)])


def state(e, idx):
    """compact state of an object: type, x, y, frame +0x0A, +0x14, +0x15"""
    a = OBJ + 0x30 * idx
    r = e.rd(a, 0x30)
    t, x, y = struct.unpack('>hHH', r[:6])
    return (t, round(x / 256, 3), round(y / 256, 3), struct.unpack('>H', r[0x0A:0x0C])[0], r[0x14], r[0x15])


def watch(e, log, objs, ticks, extra=None, stop=None):
    """log state changes of {name: index} every game tick for `ticks` ticks.
    extra: {name: callable} logged too; stop(e) -> True ends early. Returns final states."""
    seen = {}
    t0 = e.ticks(); last = None; wall = time.time()
    while e.ticks() - t0 < ticks:
        t = e.ticks()
        if t == last:
            if time.time() - wall > 15:
                log(f'  t{t} game ticks stalled (game over or paused): watch ends')
                break
            time.sleep(0.003); continue
        last = t; wall = time.time()
        cur = {k: state(e, i) for k, i in objs.items()}
        if extra:
            cur.update({k: f() for k, f in extra.items()})
        for k, v in cur.items():
            if seen.get(k) != v:
                log(f'  t{t} {k}: {v}')
        seen = cur
        if stop and stop(e):
            break
    return seen


def gate_mode(e, off):
    """runtime mode byte of the gate at byte offset `off` in the current level's list ($33000)"""
    return e.r8(e.r32(0x33000) + off + 2)


def issue(e, fn, member, tries=15, m14=0x02, m15=0x7F):
    """call fn() (which queues a command for member) until the member visibly takes it up
    (+0x14 bit 1 walking or +0x15 action bits): cmd_process drops commands of a busy member."""
    for _ in range(tries):
        fn()
        for _ in range(4):
            e.wait_ticks(1)
            if e.r8(OBJ + 0x30 * member + 0x14) & m14 or e.r8(OBJ + 0x30 * member + 0x15) & m15:
                return True
            if e.s16(0x33960) < 0 and all(e.s16(0x33960 + 16 * k) < 0 for k in range(6)):
                pass
        e.wait_ticks(4)
    return False
