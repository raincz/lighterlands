"""SWING: what the party's action poses look like (combat.md, Party animation scripts). Member 0,
sword in hand, swings at a monster due north, east, south and west of it (command 6 as the UI
builds it), then takes the sword from the floor and the torch from the north wall. At chosen
script frames the member's own tick is held (setup poke: +0x10/+0x11 = $FF, its next tick 256
game ticks away) and the screen is shot, with the member's facing (+0x08), frame (+0x0A),
script (+0x1C) and position logged: swing-<dir>.png, take-floor.png, take-wall.png, with both
screen buffers (<label>-screen0/1.bin) and the palette. The target is hidden before the shot.
The draw (`$D762`-`$D78A`) shows frame n of facing f from tplayer pixel data + bank(f) + the
frame table's offset, so the swing's frames (12-27) and the handling poses (5-11) must show
facing 7. Lab room of the timing checks (T1-T8)."""
import os, sys, struct
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from _timing import *  # noqa


def level():
    return timing_level()


def hold_at(e, frames, label, log, timeout=120, hide=None):
    """wait for member 0's frame to be one of `frames`, hold its tick (hide the target so it
    doesn't cover the member), shoot and dump both screen buffers (`$186E8`, `$186EC`: 4 planes
    of 40 x 200 bytes) and the copper palette (`$178C4`)"""
    a = OBJ
    got = e.wait_until(lambda: e.r16(a + 0x0A) in frames, timeout=timeout, poll=0.001)
    e.w8(a + 0x10, 0xFF); e.w8(a + 0x11, 0xFF)
    st = dict(facing=e.r8(a + 8), frame=e.r16(a + 0x0A), script=e.r8(a + 0x1C), entry=e.r8(a + 0x1D),
              pos=[e.r16(a + 2) / 256, e.r16(a + 4) / 256], found=bool(got))
    if hide is not None:
        deactivate(e, hide)
    e.wait_ticks(3)
    st['frame_after_3_ticks'] = e.r16(a + 0x0A)
    st['facing_after_3_ticks'] = e.r8(a + 8)
    e.shot(f'{label}.png')
    for k, ptr in enumerate((0x186E8, 0x186EC)):
        open(os.path.join(e.work, f'{label}-screen{k}.bin'), 'wb').write(e.rd(e.r32(ptr), 4 * 0x1F40))
    st['palette'] = [f'{e.r16(0x178C4 + 4 * k):03x}' for k in range(16)]
    log(label, st)
    e.w8(a + 0x10, 0); e.w8(a + 0x11, 0)
    return st


def run(e, log):
    out = {}
    e.w16(OBJ + 0x20, 999)
    assert take_item(e, 0, e.find_obj(ID_SWORD)), 'no sword'
    fi = activate(e, ID_FIGHTER, period=0xFF, hp=30000)
    fa = OBJ + 0x30 * fi
    e.set_warp(False)
    # the swing entries: north 12-15, east 16-19, south 20-23, west 24-27; hold the 2nd frame
    for name, (dx, dy), fr in (('north', (0, -1), 13), ('east', (1, 0), 17), ('south', (0, 1), 21),
                               ('west', (-1, 0), 25)):
        walk_to(e, 0, 16.5, 17.5)
        e.w16(fa + 2, cell(16.5 + dx)); e.w16(fa + 4, cell(17.5 + dy))
        e.w8(fa + 0x10, 0xFF); e.w8(fa + 0x11, 0xFF)
        x, y = struct.unpack('>HH', e.rd(fa + 2, 4))
        retry_cmd(e, 0, lambda: enqueue(e, 6, 0, x, y, fa, 0), lambda: e.r8(OBJ + 0x15) & 0x10)
        out[name] = hold_at(e, (fr,), f'swing-{name}', log, hide=fi)   # a hidden target ends the attack
        wait_idle(e, 0)
        activate(e, ID_FIGHTER)
    deactivate(e, fi)
    # floor: put the sword down, take it again (script 9: frames 5-7 at facing 7)
    drop_hand(e, 0)
    walk_to(e, 0, 16.5, 17.5)
    si = e.find_obj(ID_SWORD)
    retry_cmd(e, 0, lambda: take(e, 0, si), lambda: e.r8(OBJ + 0x14) & 0x10)
    out['take-floor'] = hold_at(e, (6,), 'take-floor', log)
    wait_idle(e, 0)
    # north wall torch (script 7: frames 8-9 at facing 7)
    drop_hand(e, 0)
    ti = e.find_obj(ID_TORCH_WALL)
    r = e.obj(ti)
    tx, ty = struct.unpack('>HH', r[2:6])
    retry_cmd(e, 0, lambda: enqueue(e, 1, 0, tx, ty + 0x60, OBJ + 0x30 * ti, 0x00020000),
              lambda: e.r8(OBJ + 0x14) & 0x10)
    out['take-wall'] = hold_at(e, (9,), 'take-wall', log)
    return out
