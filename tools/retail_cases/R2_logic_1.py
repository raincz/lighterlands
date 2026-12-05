"""R2-logic 1: can a gate event hit a freed record that kept its id? (logic.md Open, $2D26)

evt_find_target ($2D26) matches +0x26 only; object_consume ($2EF4, api_9e) and monster death
($154CA) set the type to $FFFF and keep +0x26. event_show ($2C84) does `tst.w (a0); bpl; not.w`,
so a show on a $FFFF record would turn it into type 0.

Blank level 1, room (2,2)-(20,12), party start (10,10):
  lock LK (retail 10052 record, code 1, gates cut) at (6.875, 5.5) on a wall at x 7
  key K (retail 10053, code 1) hidden at (8.5, 8.5)
  plate P1 (retail 10293, weight 80..3999) at (10.5, 6.5): gate mode 1 (revert on release),
      show K, delay 0  (the retail level 5 monster gates 524-594 have the same shape)
  plate P2 at (14.5, 6.5): gate mode 1, show monster M, delay 0
  monster M (retail 10616, monster7) hidden at (18.5, 4.5)
  filler ration at (3.5, 11.5) as the last record, so objtab_trim_tail can't drop K or M.
Key: member 1 stands on P1 (K appears), member 0 takes K and uses it on LK (consumed, type $FFFF),
member 1 steps off (hide events on the freed K) and back on (show event on the freed K).
Monster: member 2 on P2 (M appears), M's HP poked to 0 (normal death path, type $FFFF),
member 2 steps off and back on. Logs the records every tick around each step."""
import importlib.util, os, struct, time
_s = importlib.util.spec_from_file_location('oa', os.path.join(os.path.dirname(os.path.abspath(__file__)), '_objects-a.py'))
OA = importlib.util.module_from_spec(_s); _s.loader.exec_module(OA)
from testmap import Level, retail_record

LK, K, P1, P2, M, FIL = 0x7F50, 0x7F53, 0x7F61, 0x7F62, 0x7F70, 0x7F7F
OBJ = 0x44E20


def level():
    lv = Level()
    lv.room(2, 2, 20, 12)
    lv.wall_w(7, 5)
    lv.start = (10, 10)
    lv.add(retail_record(id=10052), 6.875, 5.5, x12=0xFFFF, x1e=0xFFFF, x22=0xFFFF, x24=0xFFFF,
           x20=(1, 1), x26=LK)
    lv.add(retail_record(id=10053), 8.5, 8.5, x20=(1, 1), x26=K, visible=False)
    g1 = lv.gate([(P1, 0)], target=K, action=3, mode=1)
    g2 = lv.gate([(P2, 0)], target=M, action=3, mode=1)
    plate = retail_record(id=10293)
    lv.add(plate, 10.5, 6.5, x26=P1, x22=g1, x24=0xFFFF, x1e=0xFFFF, x12=0xFFFF)
    lv.add(plate, 14.5, 6.5, x26=P2, x22=g2, x24=0xFFFF, x1e=0xFFFF, x12=0xFFFF)
    lv.add(retail_record(id=10616), 18.5, 4.5, x26=M, visible=False)
    lv.add(retail_record('tfood'), 3.5, 11.5, x26=FIL)
    return lv


def rec(e, i):
    r = e.rd(OBJ + 0x30 * i, 0x30)
    t, x, y = struct.unpack('>hHH', r[:6])
    return dict(type=t, pos=(round(x / 256, 3), round(y / 256, 3)), id=hex(struct.unpack('>H', r[0x26:0x28])[0]),
                f14=hex(r[0x14]), s1c=hex(struct.unpack('>H', r[0x1C:0x1E])[0]),
                hp=struct.unpack('>H', r[0x20:0x22])[0], frame=struct.unpack('>H', r[0x0A:0x0C])[0])


def events(e):
    out = []
    for k in range(48):
        d, t, a, g, l = struct.unpack('>HHHHH', e.rd(0x3537E + 10 * k, 10))
        if d != 0xFFFF:
            out.append((d, hex(t), a, g))
    return out


def trace(e, log, idxs, ticks, tag):
    last = None; t0 = e.ticks(); wall = time.time(); rows = []
    while e.ticks() - t0 < ticks:
        t = e.ticks()
        if t == last:
            if time.time() - wall > 15:
                log(tag, 'ticks stalled at', t); rows.append(('stall', t)); break
            time.sleep(0.002); continue
        last = t; wall = time.time()
        cur = {k: rec(e, i) for k, i in idxs.items()}
        cur['ev'] = [x for x in events(e) if x[1] in (hex(K), hex(M))]
        cur['n'] = e.r16(0x33006)
        if not rows or rows[-1][1] != cur:
            log(f'  {tag} t{t}', cur); rows.append((t, cur))
    return rows


def walk_to(e, m, x, y, timeout=60):
    for _ in range(5):
        e.issue(lambda: OA.walk(e, m, x, y), m)
        if e.wait_until(lambda: abs(OA.pos(e, m)[0] - x) < 0.2 and abs(OA.pos(e, m)[1] - y) < 0.2, timeout=timeout):
            return True
    return False


def run(e, log):
    res = {}
    ik, im, ilk = e.find_obj(K), e.find_obj(M), e.find_obj(LK)
    log('indices K', ik, 'M', im, 'LK', ilk, 'count-1', e.r16(0x33006))
    e.wait_ticks(10)
    idx = {'K': ik, 'M': im}
    log('start', {k: rec(e, i) for k, i in idx.items()})
    # ---- key ----
    walk_to(e, 1, 10.5, 6.5)
    e.wait_ticks(10)
    res['K_on_P1'] = rec(e, ik)
    log('member 1 on P1', res['K_on_P1'])
    OA.take(e, 0, ik, log)
    e.wait_ticks(10)
    log('hand 0', OA.slots(e, 0)[:3], 'K', rec(e, ik))
    log('use accepted', OA.issue(e, lambda: OA.use_on_cmd(e, 0, ilk), 0, m15=0x05))
    e.wait_until(lambda: e.s16(OBJ + 0x30 * ik) == -1, timeout=30)
    e.wait_ticks(5)
    res['K_consumed'] = rec(e, ik)
    res['LK_after_use'] = rec(e, ilk)
    log('K after use', res['K_consumed'], 'lock', res['LK_after_use'], 'hand 0', OA.slots(e, 0)[:3])
    e.issue(lambda: OA.walk(e, 1, 10.5, 9.5), 1)
    res['K_release'] = trace(e, log, idx, 30, 'P1 off')[-3:]
    e.issue(lambda: OA.walk(e, 1, 10.5, 6.5), 1)
    rows = trace(e, log, idx, 80, 'P1 on')
    res['K_reshow'] = rows[-6:]
    e.shot('k-reshow.png')
    res['K_final'] = rec(e, ik)
    # ---- monster ----
    walk_to(e, 2, 14.5, 6.5)
    e.wait_ticks(5)
    log('member 2 on P2: M', rec(e, im))
    e.w16(OBJ + 0x30 * im + 0x20, 0)
    e.wait_until(lambda: e.s16(OBJ + 0x30 * im) == -1, timeout=60)
    e.wait_ticks(3)
    res['M_dead'] = rec(e, im)
    log('M dead', res['M_dead'])
    e.issue(lambda: OA.walk(e, 2, 14.5, 9.5), 2)
    trace(e, log, idx, 30, 'P2 off')
    e.issue(lambda: OA.walk(e, 2, 14.5, 6.5), 2)
    rows = trace(e, log, idx, 150, 'P2 on')
    res['M_reshow'] = rows[-6:]
    e.shot('m-reshow.png')
    res['M_final'] = rec(e, im)
    res['K_end'] = rec(e, ik)
    res['ticks_alive'] = e.ticks()
    return res
