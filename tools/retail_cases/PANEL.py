"""PANEL: the main-screen per-member panel (the 48x60 portrait box; docs/ui.md), every state
captured for the bake comparison (tools/retail_cases/PANEL_compare.py). Lab level 1.

Each capture `NAME` writes, in the work dir: NAME.png (window shot, with the pointer),
NAME-screen0.bin / NAME-screen1.bin (the two screen buffers' 4 planes, `$186E8`/`$186EC`
pointers) and a state line in the log (layout, leader, masks, panel_highlight `$358E4`, cursor
mode, the copper palette `$178C4`, per member ctrl +$08 hand, +$2A, +$44..+$4A, +$50, HP).

Captures:
  base          layout 0 (bottom row), leader 0, nothing selected
  btn0..btn6    leader 0's panel button N pressed (0/1 captured while held: their highlight
                lasts only while the button is down)
  btn4put       button 3 then button 4 with a hand item: put/throw (both hands lit)
  layout1       after Esc: the corner layout
  leader2       portrait of member 2 clicked (it becomes leader; the click also presses the
                button under the pointer: the head, examine)
  hand          sword in member 0's hand, shield worn (slot 16), lit torch in member 1's hand
  hp            member 1 at about half HP, member 2 at 1 HP
  dmg           damage numbers: member 0 taken 123 (ctrl +$48 held), member 1 dealt 45 (+$46 held)
  away          member 2's away bit poked on (display only)
  unavail       member 1's map-cell pointer poked to a cell outside the leader's visibility: its face
  dead          member 3 killed (HP 0): the skull
"""
import importlib.util, os, sys, time, json
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
_s = importlib.util.spec_from_file_location('pa', os.path.join(os.path.dirname(os.path.abspath(__file__)), '_party-a.py'))
pa = importlib.util.module_from_spec(_s); _s.loader.exec_module(pa)
from _magic import give, addr  # noqa: E402
from testmap import retail_record  # noqa: E402

SWORD_ID, SHIELD_ID, TORCH2_ID = 0x7F40, 0x7F41, 0x7F42
HIGHLIGHT = 0x358E4
MODE = 0xDE0C
LAYOUT = 0x11C12


def level():
    lv = pa.lab_level(torch=True, chest=False, sign=False, stairs=False, door=False)
    lv.add(retail_record('tsword'), 14.5, 12.5, loose=True, x0a=0, x26=SWORD_ID)
    lv.add(retail_record('shield'), 14.5, 12.7, loose=True, x0a=3, x26=SHIELD_ID)
    lv.add(retail_record('ttorch'), 14.5, 12.9, loose=True, x0a=8, x15=(0x40, 1), x1e=(36, 1),
           x23=(0x24, 1), x26=TORCH2_ID)
    return lv


def state(e):
    s = dict(layout=e.r16(LAYOUT), leader=e.r16(pa.LEADER), away=e.r8(pa.AWAY), dead=e.r8(pa.DEAD),
             unavail=e.r8(pa.UNAVAIL), highlight=e.r8(HIGHLIGHT), mode=e.r16(MODE),
             palette=[f'{e.r16(0x178C4 + 4 * k):03x}' for k in range(16)],
             zones=[[e.s16(pa.PORTRAIT_ZONES + 8 * m + 2 * k) for k in range(4)] for m in range(4)],
             members=[])
    for m in range(4):
        c = e.ctrl(m)
        s['members'].append(dict(hand=e.s16(c + 8), shield=e.s16(c + 8 + 32), b2a=e.r8(c + 0x2A),
                                 d44=e.r16(c + 0x44), d46=e.r16(c + 0x46), d48=e.r16(c + 0x48),
                                 d4a=e.r16(c + 0x4A), hpmax=e.r16(c + 0x50), hp=e.r16(addr(m) + 0x20),
                                 pos=[e.s16(c + 0x56), e.s16(c + 0x58)],
                                 name=e.rd(c + 0x7C, 8).decode('latin1')))
    return s


def run(e, log):
    res = {}
    e.set_warp(False)
    e.wait_ticks(5)

    def cap(name, settle=0.6, poke=None):
        t0 = time.time()
        while time.time() - t0 < settle:
            if poke:
                poke()
            time.sleep(0.02)
        if poke:
            poke()
            time.sleep(0.03)
        bufs = [e.rd(e.r32(p), 4 * 0x1F40) for p in (0x186E8, 0x186EC)]
        st = state(e)                     # read with the poke still in force
        e.shot(f'{name}.png')
        for k, b in enumerate(bufs):
            open(os.path.join(e.work, f'{name}-screen{k}.bin'), 'wb').write(b)
        res[name] = st
        log('CAPTURE', name, json.dumps(st))

    def park():
        # pointer into the view, away from the panels
        e.mouse_to(150, 60, tol=2)

    park()
    cap('base')
    for b in range(7):
        x, y = pa.panel_point(e, 0, b)
        e.mouse_to(x, y, tol=0)
        if b in (0, 1):
            e.button(1, down=True); time.sleep(0.4)
            cap(f'btn{b}', settle=0.2)
            e.button(1, down=False); time.sleep(0.3)
        else:
            e.click(1); time.sleep(0.3)
            park()
            cap(f'btn{b}')
    # put/throw: hand item, attack cursor (button 3), then button 4
    give(e, 0, e.find_obj(SWORD_ID))
    e.wait_ticks(2)
    for b in (3, 4):
        x, y = pa.panel_point(e, 0, b)
        e.mouse_to(x, y, tol=0); e.click(1); time.sleep(0.3)
    park()
    cap('btn4put')
    # back to idle: examine cursor then a click in the view cancels nothing; use button 2 (walk)
    # and Esc-free reset by clicking the leader's head twice is not needed: just record.
    e.key('Escape'); time.sleep(1.0)
    park()
    cap('layout1')
    e.key('Escape'); time.sleep(1.0)
    x, y = pa.panel_point(e, 2, 6)
    e.mouse_to(x, y, tol=0); e.click(1); time.sleep(0.4)
    park()
    cap('leader2')
    # make member 0 leader again (its head: examine cursor)
    x, y = pa.panel_point(e, 0, 6)
    e.mouse_to(x, y, tol=0); e.click(1); time.sleep(0.4)
    park()
    # hand items: sword already in 0's hand; shield worn by 0; lit torch in 1's hand
    sh = e.find_obj(SHIELD_ID)
    a = addr(sh)
    e.w8(a + 0x14, e.r8(a + 0x14) | 1); e.w16(a + 0x16, 0); e.wr(a + 2, e.rd(addr(0) + 2, 4))
    e.w16(e.ctrl(0) + 8 + 32, sh * 0x30)
    give(e, 1, e.find_obj(TORCH2_ID))
    c1 = e.ctrl(1)
    e.w8(c1 + 0x2A, e.r8(c1 + 0x2A) | 1)          # the member light flag ($E2C0 would set it)
    e.wait_ticks(3)
    cap('hand')
    # HP bars
    e.w16(addr(1) + 0x20, max(1, e.r16(e.ctrl(1) + 0x50) // 2))
    e.w16(addr(2) + 0x20, 1)
    e.wait_ticks(2)
    cap('hp')
    # damage numbers, held by poking every 20 ms (each shows for two redraws in retail)
    c0 = e.ctrl(0)
    cap('dmg', settle=1.0, poke=lambda: (e.w16(c0 + 0x48, 123), e.w16(c1 + 0x46, 45)))
    time.sleep(0.5)
    cap('dmg_after', settle=0.6)
    # away emblem (display only)
    old = e.r8(pa.AWAY)
    cap('away', settle=0.6, poke=lambda: e.w8(pa.AWAY, old | 4))
    e.w8(pa.AWAY, old)
    # unavailable: member 1's map-cell pointer moved 40 cells east (off the leader's view)
    p32 = e.r32(c1 + 0x32)
    cap('unavail', settle=0.6, poke=lambda: e.w32(c1 + 0x32, p32 + 40))
    e.w32(c1 + 0x32, p32)
    # dead
    e.w16(addr(3) + 0x20, 0)
    e.wait_until(lambda: e.dead_mask() & 8, timeout=30)
    e.wait_ticks(15)
    cap('dead')
    return {k: dict(highlight=v['highlight'], mode=v['mode'], leader=v['leader'], layout=v['layout'])
            for k, v in res.items()}
