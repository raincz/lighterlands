"""P17: click a destination while the controlled character is falling into a pit.

A closed field, a pit (same level, lands at (30.5,10.5)). The leader is sent into the pit with an
injected walk; while its script (+0x1C) is the fall, a real left click on the floor is made
(walk cursor). Control: the same click while standing."""
import importlib.util, os, time, struct
from testmap import Level, retail_record, cell

_s = importlib.util.spec_from_file_location('pb', os.path.join(os.path.dirname(__file__), '_party-b.py'))
pb = importlib.util.module_from_spec(_s); _s.loader.exec_module(pb)

PIT = 0x7D01
CLICK = (100, 70)          # a floor spot in the view (pointer coordinates)
BLOCKING = 0x10828         # ui_mouse_handler: scripts whose bit is set here ignore clicks


def level():
    lv = Level()
    lv.room(6, 4, 40, 30)
    lv.start = (20, 24)
    lv.add(retail_record('tpit'), 23.5, 24.5, x12=0, x16=cell(30.5), x18=cell(10.5), x1b=0, x26=PIT)
    return lv


def state(e, L):
    r = e.obj(L); c = e.ctrl(L)
    x, y = struct.unpack('>HH', r[2:6])
    tx, ty = struct.unpack('>HH', e.rd(c, 4))
    return dict(t=e.ticks(), pos=(x / 256, y / 256), s=r[0x1c], f14=r[0x14], tgt=(tx / 256, ty / 256),
                q=[e.s16(pb.CMDQ + 16 * k) for k in range(6)], mode=e.r16(pb.CURSOR_MODE))


def run(e, log):
    res = {}
    L = e.r16(pb.LEADER)
    pb.panel_button(e, L, 2); time.sleep(0.4)            # walk cursor (leader alone)
    log('cursor mode', e.r16(pb.CURSOR_MODE))
    # control click while standing
    e.mouse_to(*CLICK, tol=0); time.sleep(0.2)
    s0 = state(e, L)
    e.click(); time.sleep(0.4)
    s1 = state(e, L)
    res['control'] = f'standing: before {s0} after click {s1}'
    log(res['control'])
    e.wait_ticks(60)
    log('after control walk', state(e, L))
    # walk back next to the pit, then into it
    e.command(0, L, cell(21.5), cell(24.5)); e.wait_ticks(80)
    log('start', state(e, L))
    e.set_warp(False); time.sleep(0.3)
    e.mouse_to(*CLICK, tol=0)
    e.command(0, L, cell(23.5), cell(24.5))
    seen = []
    clicked = None
    t0 = time.time()
    while time.time() - t0 < 25:
        st = state(e, L)
        if not seen or (st['s'], st['pos'], st['f14'], st['tgt']) != (seen[-1]['s'], seen[-1]['pos'], seen[-1]['f14'], seen[-1]['tgt']):
            seen.append(st); log('  ', st)
        if clicked is None and (BLOCKING >> st['s']) & 1 and st['s'] != 3:
            time.sleep(0.1)
            e.shot('falling.png')
            b = state(e, L)
            e.click()
            time.sleep(0.15)
            a = state(e, L)
            clicked = (b, a)
            log('CLICK during script', b['s'], 'before', b, 'after', a)
        if clicked and st['s'] == 0 and not st['f14'] & 2 and time.time() - t0 > 3:
            break
        time.sleep(0.02)
    e.set_warp(True)
    e.wait_ticks(60)
    end = state(e, L)
    log('end', end)
    e.shot('landed.png')
    res['fall'] = dict(clicked=str(clicked), scripts=sorted({s['s'] for s in seen}), end=str(end))
    return res
