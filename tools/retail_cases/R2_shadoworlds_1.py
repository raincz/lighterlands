"""R2_shadoworlds_1: what retail does after the ending. game_running ($3C8A0) is cleared (what the
code-14 lock does); main_loop's bset at $1AAA0 then finds it clear and jumps to the ending routine
$1904A (load end.dat, fade, play it with $18D4A, then `bra.s *` at $19098).
Breakpoints at $1904A and $19098 time the run; afterwards the PC is sampled, the mouse is clicked
and keys are pressed, and the PC is sampled again. Screenshots during the animation and after."""
import time, re

FRAME_COUNT = 0x3C8A2


def _pc(e):
    out = e.dbg('r')
    m = re.search(r'PC\s*[:=]?\s*([0-9A-Fa-f]{6,8})', out)
    return (m.group(1) if m else None), out


def run(e, log):
    res = {}
    e.set_warp(False)
    e.dbg('f 1904a', 'f 19098')
    e.go()
    e.w8(0x3C8A0, 0)
    s = e.wait_break(timeout=60)
    res['hit_start'] = bool(s and '1904A' in s.upper())
    log('break 1:', (s or '')[-400:])
    t0 = time.time()
    e.go()
    s = None
    for k in range(60):
        s = e.wait_break(timeout=2)
        if s:
            break
        e.shot(f'end-{k:02d}.png')
    t1 = time.time()
    res['hit_hang'] = bool(s and '19098' in s.upper())
    res['anim_wall_s'] = round(t1 - t0, 1)
    log('break 2 after', res['anim_wall_s'], 's:', (s or '')[-400:])
    e.dbg('fd')                          # delete the breakpoints
    e.go()
    time.sleep(3)
    e.shot('after-0.png')
    pcs = []
    for k in range(3):
        pc, out = _pc(e)
        pcs.append(pc)
        e.go(); time.sleep(1)
    res['pc_idle'] = pcs
    # input: clicks and keys
    e.click(1); time.sleep(1); e.click(2); time.sleep(1)
    for k in ('Return', 'space', 'Escape', 'F1'):
        e.key(k); time.sleep(0.5)
    time.sleep(3)
    e.shot('after-input.png')
    pcs = []
    for k in range(3):
        pc, out = _pc(e)
        pcs.append(pc)
        e.go(); time.sleep(1)
    res['pc_after_input'] = pcs
    log('last regs:', out[-600:])
    return res
