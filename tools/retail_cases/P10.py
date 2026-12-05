"""P10: a floor plate whose gate shows something with delay 0, and the level left on the same step.

Main loop order (listing $17CE8..$17D78): game tick (party steps, then the plate scans) ->
level switch if all four are away ($17D20: level_store_objects $1320 frees delay-0 events) ->
use_queue_run -> events_run_due -> gates_evaluate. So a plate pressed in tick N fires its gate
after tick N; the delay-0 event runs in iteration N+1 *after* that iteration's tick. If the last
member leaves the level in tick N+1 (an exit bump transfers at once, $10BBA), the event is freed.

Layout (open field, start (20,24)):
  calibration: plate PC (10.5,18.5) -> show food FC; exit EC (30.5,17.5) -> same level (34.5,26.5)
  test:        plate P (20.5,18.5)  -> show food F (22.5,26.5), delay 0
               exit E north of P at (20.5, 18.5 - P10_DY) -> level 2 (2.25,3.125), the arrival of
               the retail level-1 stairs; exit E2 (14.5,8.5) -> level 2 for the other three
  return: level 2's retail stairs 10032 at (1.5,0.5) lead back to level 1 (61.6,0.5).
P10_MODE=calib: only the calibration walks (per-tick log of the leader and the plate).
P10_DY (default 1.0) and P10_EXITW: exit offset from the plate centre."""
import importlib.util, os, time, struct
from testmap import Level, retail_record, cell

_s = importlib.util.spec_from_file_location('pb', os.path.join(os.path.dirname(__file__), '_party-b.py'))
pb = importlib.util.module_from_spec(_s); _s.loader.exec_module(pb)

MODE = os.environ.get('P10_MODE', 'test')
DY = float(os.environ.get('P10_DY', '1.0'))
PC, FC, EC = 0x7B01, 0x7B02, 0x7B03
P, F, E, E2 = 0x7B11, 0x7B12, 0x7B13, 0x7B14


def level():
    lv = Level()
    lv.room(6, 4, 40, 30)
    lv.start = (20, 24)
    plate = retail_record(id=10293)
    food = retail_record('tfood')
    ex = retail_record(id=10397)
    gc = lv.gate([(PC, 0)], FC, 3, delay=0)
    g = lv.gate([(P, 0)], F, 3, delay=0)
    lv.add(plate, 10.5, 18.5, x26=PC, x22=gc, x24=0xFFFF, x1e=0xFFFF, x12=0xFFFF)
    lv.add(food, 12.5, 26.5, x00=0xFFE4, x14=(0, 1), x26=FC)
    lv.add(ex, 30.5, 17.5, x12=0, x16=cell(34.5), x18=cell(26.5), x26=EC)
    lv.add(plate, 20.5, 18.5, x26=P, x22=g, x24=0xFFFF, x1e=0xFFFF, x12=0xFFFF)
    lv.add(food, 22.5, 26.5, x00=0xFFE4, x14=(0, 1), x26=F)
    lv.add(ex, 20.5, 18.5 - DY, x12=1, x16=cell(2.25), x18=cell(3.125), x26=E)
    lv.add(ex, 14.5, 8.5, x12=1, x16=cell(2.25), x18=cell(3.125), x26=E2)
    return lv


def obj_state(e, id_):
    i = e.find_obj(id_)
    if i is None:
        return None
    r = e.obj(i)
    return dict(i=i, type=struct.unpack('>h', r[:2])[0], frame=struct.unpack('>H', r[0x0A:0x0C])[0],
                f14=r[0x14], lv=r[0x1b])


def tick_log(e, log, L, ids, secs, stop=None):
    """log the leader and objects once per game tick (normal speed)"""
    last = None; rows = []
    t0 = time.time()
    while time.time() - t0 < secs:
        t = e.ticks()
        if t != last:
            r = e.obj(L)
            x, y = struct.unpack('>HH', r[2:6])
            row = dict(t=t, pos=(x / 256, y / 256), s=r[0x1c], lvl=e.r16(0x358DA),
                       away=e.r8(0x3557C), objs={hex(k): obj_state(e, k) for k in ids}, ev=pb.events(e))
            rows.append(row); log('   ', row)
            last = t
            if stop and stop(row):
                break
        time.sleep(0.003)
    return rows


def walk_cursor(e, L):
    pb.panel_button(e, L, 2); time.sleep(0.3)


def run(e, log):
    res = {}
    L = e.r16(pb.LEADER)
    walk_cursor(e, L)
    log('mode', MODE, 'DY', DY, 'leader', L)
    if MODE == 'calib':
        e.command(0, L, cell(10.5), cell(22.5)); e.wait_ticks(80)
        e.set_warp(False); time.sleep(0.5)
        e.command(0, L, cell(10.5), cell(14.5))
        res['plate'] = len(tick_log(e, log, L, [PC, FC], 6.0))
        e.set_warp(True)
        e.command(0, L, cell(30.5), cell(22.5)); e.wait_ticks(120)
        e.set_warp(False); time.sleep(0.5)
        e.command(0, L, cell(30.5), cell(14.5))
        res['exit'] = len(tick_log(e, log, L, [EC], 6.0))
        e.set_warp(True)
        return res
    # ---- the other three go to level 2 first (exit E2) ----
    others = [m for m in range(4) if m != L]
    for m in others:
        e.command(0, m, cell(14.5), cell(8.5))            # at the exit itself
        ok = e.wait_until(lambda: e.r8(0x3557C) & (1 << m), timeout=60)
        log(f'member {m} away: {bool(ok)} mask {e.r8(0x3557C):02x}')
    e.command(0, L, cell(20.5), cell(22.5)); e.wait_ticks(100)
    log('leader ready', pb.fmt_members(e), 'F', obj_state(e, F), 'events', pb.events(e))
    e.set_warp(False); time.sleep(0.5)
    e.command(0, L, cell(20.5), cell(18.5 - DY))          # walk at the exit itself (through the plate)
    rows = tick_log(e, log, L, [P, F, E], 12.0, stop=lambda r: r['lvl'] != 0)
    e.set_warp(True)
    e.wait_until(lambda: e.r16(0x358DA) == 1 and e.ticks() > rows[-1]['t'] + 5, timeout=60)
    time.sleep(1); e.shot('level2.png')
    res['switch'] = dict(level=e.r16(0x358DA), events_after=pb.events(e), last_rows=[str(r) for r in rows[-4:]])
    log('on level 2:', res['switch'], pb.fmt_members(e))
    # ---- back: every member walks into the level 2 stairs at (1.5,0.5) ----
    for m in range(4):
        e.command(0, m, cell(1.5), cell(0.75))
    ok = e.wait_until(lambda: e.r16(0x358DA) == 0, timeout=120)
    e.wait_ticks(30)
    log('back on level 1:', bool(ok), pb.fmt_members(e))
    res['return'] = dict(back=bool(ok), food_F=obj_state(e, F), events=pb.events(e))
    log(res['return'])
    e.shot('back.png')
    return res
