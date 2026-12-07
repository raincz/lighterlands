"""SIGN: how retail shows a sign's message (docs/ui.md, Messages) and which of level 1's two
stacked signs a click reads (docs/interaction.md, Stacked signs). Retail level 1 installed as
level 1 (its own object order kept: the examine picker's order matters; the eight monster5 left
out so the idle party survives), start cell (23, 18), by day, normal speed after boot.

Captures (NAME.png window shot, NAME-screen0/1.bin the two screen buffers' 4 planes, as PANEL.py):
  grave12068   the view at the stacked signs 10014 / 12068 (25.875, 17.5), no message
  click-K      the examine cursor (mode $A) clicked at points around (25.875, 17.5): which message
               comes up (the target ui_target_object $B19A is logged); only clicks that brought
               a box up are captured
  msg10014     sign 10014 examined directly (command 7 with its record as the target)
  msg12068     sign 12068 examined directly
The state line per capture has the box ($1E28: x, y, w, h) and the copper palette ($178C4);
tools/retail_cases/SIGN_compare.py composes the box from the bake and compares."""
import importlib.util, os, sys, time, json, struct
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
_s = importlib.util.spec_from_file_location('pa', os.path.join(os.path.dirname(os.path.abspath(__file__)), '_party-a.py'))
pa = importlib.util.module_from_spec(_s); _s.loader.exec_module(pa)
testmap = pa.testmap
cell = testmap.cell

TARGET = 0xB19A          # ui_target_object (long)
MSG_DARK = 0x1C1E
BOX = 0x1E28             # x, y, w, h words of the last message box


WARP = False


def level():
    lv = testmap.Level.from_retail(1)
    # the level's eight monster5 (skeletons) would kill the idle party: left out (the signs'
    # relative order, which the picker depends on, is kept)
    keep = []
    for r in lv.objects:
        t = struct.unpack('>h', r[:2])[0]
        if testmap.TYPE_NAMES[~t if t < 0 else t] != 'monster5':
            keep.append(r)
    lv.objects = keep
    lv.start = (23, 18)
    return lv


def state(e):
    t = e.r32(TARGET)
    tid = None
    if t < 0x80000000 and t >= pa.amiga_emu.OBJ_TABLE:
        tid = e.r16(t + 0x26)
    return dict(mode=e.r16(pa.UI + 0x112), target_id=tid, msg_dark=e.r8(MSG_DARK),
                box=[e.s16(BOX + 2 * k) for k in range(4)], first_w=e.s16(0x1E30),
                palette=[f'{e.r16(0x178C4 + 4 * k):03x}' for k in range(16)],
                leader=[round(v, 3) for v in pa.obj_xy(e, 0)], ticks=e.ticks())


def run(e, log):
    res = {}
    e.w16(pa.DAY_PHASE, 1); e.w16(pa.PHASE_CD, 16000); e.w16(pa.LIGHT_DIRTY, 1)
    e.wait_ticks(5)
    ids = {i: e.find_obj(i) for i in (10014, 12068)}
    log('indices', ids)

    def cap(name):
        bufs = [e.rd(e.r32(p), 4 * 0x1F40) for p in (0x186E8, 0x186EC)]
        st = state(e)
        e.shot(f'{name}.png')
        for k, b in enumerate(bufs):
            open(os.path.join(e.work, f'{name}-screen{k}.bin'), 'wb').write(b)
        res[name] = st
        log('CAPTURE', name, json.dumps(st))

    def park():
        e.mouse_to(150, 30, tol=2)

    def box_up():
        return e.r16(pa.UI + 0x112) == 8

    def close():
        e.key('Return'); time.sleep(0.8)
        if not e.wait_until(lambda: not box_up(), timeout=5):
            e.click(1); time.sleep(0.8)              # a click anywhere closes it too
            e.wait_until(lambda: not box_up(), timeout=5)

    def examine(idx, name):
        x, y = e.pos(idx)
        e.command(7, 0, cell(x - 0.75), cell(y), idx, 0)
        ok = e.wait_until(box_up, timeout=60)
        time.sleep(1.0)
        cap(name)
        log(name, 'box' if ok else 'NO BOX')
        close()

    park()
    time.sleep(1)
    cap('grave12068')
    # clicks with the examine cursor around the stacked signs
    for k, (dx, dy) in enumerate([(0, 0), (-0.4, 0), (0.3, 0), (0, -0.4), (0, 0.4), (-0.3, -0.3)]):
        e.set_mode(0xA)
        time.sleep(0.2)
        e.click_map(25.875 + dx, 17.5 + dy)
        ok = e.wait_until(box_up, timeout=20)
        time.sleep(0.8)
        if ok:
            cap(f'click-{k}')
        else:
            log(f'click-{k}', 'no box', json.dumps(state(e)))
        close()
        park()
    examine(ids[10014], 'msg10014')
    examine(ids[12068], 'msg12068')
    return {k: dict(target=v['target_id'], box=v['box'], dark=v['msg_dark']) for k, v in res.items()}
