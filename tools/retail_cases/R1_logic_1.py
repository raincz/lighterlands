"""R1-logic 1: P10's losing run, traced with debugger breakpoints instead of host sampling.

Question (logic.md Open): in P10 the plate registered the press in the same tick the member was
moved off the level. Does the plate sense a position or contact recorded before the transfer?
Layout = P10 with P10_DY=0.375 (exit 3/8 cell north of the plate centre).
Breakpoints: $FA52 game_tick_objects (tick boundary), plate module +$B0 (weight scan entry, only
while the +0x28 countdown runs), plate module +$D8 (pressed), $10BBA (exit bump transfer).
At each break: member 0 position/level byte, plate frame/+0x28/+0x07, ticks."""
import os, struct, importlib.util
os.environ.setdefault('P10_DY', '0.375')
_s = importlib.util.spec_from_file_location('p10', os.path.join(os.path.dirname(__file__), 'P10.py'))
p10 = importlib.util.module_from_spec(_s); _s.loader.exec_module(p10)
from testmap import cell

level = p10.level


def snap(e, P):
    pi = e.find_obj(P)
    if pi is None or e.r16(0x358DA) != 0:
        return dict(t=e.ticks(), level=e.r16(0x358DA), note='level switched (plate gone)')
    pa = e.obj_addr(pi)
    r0 = e.rd(e.obj_addr(0), 0x30)
    rp = e.rd(pa, 0x30)
    return dict(t=e.ticks(), m0=(struct.unpack('>H', r0[2:4])[0] / 256, struct.unpack('>H', r0[4:6])[0] / 256),
                m0_lv=r0[0x1b], m0_09=r0[9], plate_frame=struct.unpack('>H', rp[0xA:0xC])[0],
                plate_28=rp[0x28], plate_07=hex(rp[7]), plate_14=hex(rp[0x14]))


def run(e, log):
    pb = p10.pb
    L = e.r16(pb.LEADER)
    p10.walk_cursor(e, L)
    others = [m for m in range(4) if m != L]
    for m in others:
        e.command(0, m, cell(14.5), cell(8.5))
        e.wait_until(lambda: e.r8(0x3557C) & (1 << m), timeout=60)
    e.command(0, L, cell(20.5), cell(22.5)); e.wait_ticks(100)
    pi = e.find_obj(p10.P)
    mod = e.r32(e.obj_addr(pi) + 0x0C)
    log('leader', L, 'plate idx', pi, 'module', hex(mod), 'away', hex(e.r8(0x3557C)))
    e.command(0, L, cell(20.5), cell(18.5 - p10.DY))
    e.wait_ticks(15)                                   # get near: leader around y 20.6
    log('before breaks', snap(e, p10.P))
    names = {0xFA52: 'tick_start', mod + 0xB0: 'plate_scan', mod + 0xD8: 'plate_pressed', 0x10BBA: 'exit_bump'}
    e.dbg(*[f'f {a:x}' for a in names])

    def name(pc):              # the debugger stops one instruction past the breakpoint
        for k in (0, 2, 4, 6, 8):
            if pc is not None and pc - k in names:
                return names[pc - k]
        return hex(pc) if pc is not None else '?'
    hits = []
    for k in range(60):
        e.go()
        s = e.wait_break(timeout=20)
        if s is None:
            log('no break'); break
        import re
        pcs = re.findall(r'PC[:= ]+([0-9A-Fa-f]{6,8})', s)
        pc = int(pcs[-1], 16) if pcs else None
        h = dict(at=name(pc), **snap(e, p10.P))
        hits.append(h); log(h)
        if h['at'] == 'exit_bump':
            # a few more breaks to see the plate after the transfer and the level switch
            for j in range(4):
                e.go(); s = e.wait_break(timeout=20)
                pcs = re.findall(r'PC[:= ]+([0-9A-Fa-f]{6,8})', s or '')
                pc = int(pcs[-1], 16) if pcs else None
                h = dict(at=name(pc), **snap(e, p10.P))
                hits.append(h); log(h)
                if 'note' in h:
                    break
            break
    # (left in the debugger; the food outcome per DY is P10's: lost at 0.375, shown at 0.5)
    return {'dy': p10.DY, 'hits': hits}
