"""T9: Shadoworlds hub (level index 3, file 04): pull the JUNGLE room's brick 10546 and time until
the pad's teleporters (10526-10529) appear, in game ticks and in real seconds at normal speed.
Setup: the party is moved into the JUNGLE side room (61.5, 19.5) by a retargeted level-11
teleporter (sw_amiga_emu.goto). The pull is a real operate command (walk + script 7)."""
import time, struct
from _shadoworlds import real_rate

BRICK = 10546
PAD = (10526, 10527, 10528, 10529)


def run(e, log):
    e.goto(3, 61.5, 19.5, log=log)
    e.wait_ticks(60)
    e.shot('room.png')
    e.set_warp(False)
    time.sleep(3)
    rate0 = real_rate(e, 15)
    log(f'real tick rate before: {rate0:.2f}/s')
    b = e.find_obj(BRICK)
    pads = [e.find_obj(i) for i in PAD]
    brick0 = e.obj(b)[0x0A:0x16]
    e.command(3, e.leader(), int(61.5 * 256), int(18.5 * 256), b)
    t_cmd, k_cmd = time.time(), e.ticks()
    # the pull: the brick record changes (frame / state) when its tick handles the use request
    while e.obj(b)[0x0A:0x16] == brick0:
        time.sleep(0.002)
    t_pull, k_pull = time.time(), e.ticks()
    log(f'pulled at t{k_pull} ({t_pull - t_cmd:.2f}s after the command)')
    shown = None
    hidden = None
    while time.time() - t_pull < 40:
        v = [e.s16(e.obj_addr(p)) for p in pads]
        if shown is None and any(x >= 0 for x in v):
            shown = (time.time(), e.ticks())
            e.shot('flash.png')
            log(f'pad shown at t{shown[1]}: +{shown[1] - k_pull} ticks, {shown[0] - t_pull:.2f}s; {v}')
        if shown and all(x < 0 for x in v):
            hidden = (time.time(), e.ticks())
            log(f'pad hidden again at t{hidden[1]}')
            break
        time.sleep(0.002)
    rate1 = real_rate(e, 10)
    log(f'real tick rate after: {rate1:.2f}/s')
    return dict(rate_before=round(rate0, 2), rate_after=round(rate1, 2),
                pull_to_show_ticks=shown and shown[1] - k_pull,
                pull_to_show_s=shown and round(shown[0] - t_pull, 2),
                show_to_hide_ticks=hidden and hidden[1] - shown[1])
