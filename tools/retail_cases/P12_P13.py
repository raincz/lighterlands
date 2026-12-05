"""P12 keys (H, F, Esc, F1-F5, Help) and P13 formation presets (screenshots after walking in
formation). A closed field; the party walks in formation northwards with each preset."""
import importlib.util, os, time, struct
from testmap import Level

_s = importlib.util.spec_from_file_location('pb', os.path.join(os.path.dirname(__file__), '_party-b.py'))
pb = importlib.util.module_from_spec(_s); _s.loader.exec_module(pb)


def level():
    lv = Level()
    lv.room(6, 4, 40, 30)
    lv.start = (20, 24)
    return lv


def keyprobe(e, keysym, raw):
    """press and hold a host key; report whether the game's key_table byte went to $FF"""
    pb.key_down(e, keysym, True)
    seen = False
    for _ in range(20):
        if e.r8(pb.KEYS + raw):
            seen = True; break
        time.sleep(0.02)
    pb.key_down(e, keysym, False)
    time.sleep(0.2)
    return seen


def run(e, log):
    res = {}
    L = e.r16(pb.LEADER)
    log('leader', L, pb.fmt_members(e))
    # ---- H: pause ----
    t0 = e.ticks(); time.sleep(1); t1 = e.ticks()
    e.key('h'); time.sleep(0.5)
    t2 = e.ticks(); time.sleep(3); t3 = e.ticks()
    e.shot('paused.png')
    e.key('h'); time.sleep(1); t4 = e.ticks()
    res['H'] = f'ticks/1s before {t1 - t0}; during pause 3 s: {t3 - t2}; after unpause 1 s: {t4 - t3}'
    log(res['H'])
    # ---- F: footsteps flag ----
    f0 = e.r8(pb.FOOTSTEPS); e.key('f'); time.sleep(0.5); f1 = e.r8(pb.FOOTSTEPS)
    e.key('f'); time.sleep(0.5); f2 = e.r8(pb.FOOTSTEPS)
    res['F'] = f'footsteps_enabled {f0:02x} -> {f1:02x} -> {f2:02x}'
    log(res['F'])
    # ---- Esc: portrait layout ----
    p0 = pb.panels(e)
    e.shot('esc0.png'); e.key('Escape'); time.sleep(1.0); e.shot('esc1.png'); p1 = pb.panels(e)
    e.key('Escape'); time.sleep(1.0); e.shot('esc2.png'); p2 = pb.panels(e)
    res['Esc'] = f'portrait panel zones (x,y,w,h) {p0} -> Esc -> {p1} -> Esc -> {p2}'
    log(res['Esc'])
    # ---- Help: does the host key reach the game? ----
    for ks in ('Help', 'End', 'Insert', 'Menu', 'Page_Up', 'Page_Down', 'Home', 'F11'):
        try:
            ok = keyprobe(e, ks, 0x5F)
        except Exception as x:
            ok = f'err {x}'
        log('Help probe', ks, ok)
        if ok is True:
            res['Help_key'] = ks
            break
    # ---- F1-F5 and formation walk ----
    pb.panel_button(e, L, 5); time.sleep(0.5)          # walk in formation
    log('cursor mode after button 5:', e.r16(pb.CURSOR_MODE), 'leader +14', hex(e.r8(e.obj_addr(L) + 0x14)))
    shapes = {}
    def walk_to(ty):
        if e.r16(pb.CURSOR_MODE) != 4:
            pb.panel_button(e, L, 5); time.sleep(0.3)
        e.command(0, L, int(20.5 * 256), int(ty * 256))
        e.wait_ticks(10)
        for _ in range(100):
            e.wait_ticks(4)
            if all(not (e.r8(e.obj_addr(i) + 0x14) & 2) for i in range(4)):
                break
        e.wait_ticks(12)
    for p in range(5):
        e.key(f'F{p + 1}'); time.sleep(0.5)
        cur = e.r16(pb.PRESET_CUR)
        g = pb.grids(e)
        walk_to(24.5)
        walk_to(12.5)
        ms = pb.members(e)
        lx, ly = ms[L]['x'], ms[L]['y']
        rel = ' '.join(f'{m["i"]}:({m["x"] - lx:+.2f},{m["y"] - ly:+.2f})' for m in ms)
        e.shot(f'preset{p}.png')
        shapes[p] = f'cur {cur} grids {g}; walked north, positions rel. to leader {L}: {rel}'
        log('F%d' % (p + 1), shapes[p], 'cursor', e.r16(pb.CURSOR_MODE))
    res['presets'] = shapes
    # F-keys ignored in walk-cursor mode 2?
    pb.panel_button(e, L, 2); time.sleep(0.5)
    m = e.r16(pb.CURSOR_MODE); c0 = e.r16(pb.PRESET_CUR)
    e.key('F2'); time.sleep(0.5); c1 = e.r16(pb.PRESET_CUR)
    res['F_in_mode2'] = f'cursor mode {m}: preset {c0} -> F2 -> {c1}'
    log(res['F_in_mode2'])
    return res
