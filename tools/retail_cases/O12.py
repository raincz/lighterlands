"""O12: with a torch in hand, try to use it on a lock (mouse-driven, cursor mode 6).
Retail lock 10250 (code 1, north wall) at (12.5, 10.0) in a walled room; party at (12, 12).
Setup pokes: an unlit torch (wall torch 10661's record, frame 14 = unlit carried) in the leader's
hand, a code-1 key in slot 1; cursor mode set to 6 (what panel button 3 selects).
The hover/picker ($B284 -> ui_target_object $B19A) and the click are real: the pointer is moved
over the lock's wall face and the left button clicked. The command the click built is read back
from the command build buffer $339C0. Then the same with the key in hand (control)."""
import os, time, struct, importlib.util
_s = importlib.util.spec_from_file_location('ob', os.path.join(os.path.dirname(__file__), '_objects-b.py'))
ob = importlib.util.module_from_spec(_s); _s.loader.exec_module(ob)
from testmap import Level, retail_record

BUF = 0x339C0


def level():
    lv = Level()
    lv.room(8, 10, 17, 16)
    lv.start = (12, 12)
    lv.add(retail_record(id=10250), 12.5, 10.0, x22=0xFFFF, x24=0xFFFF, x26=0x7F01)
    lv.add(retail_record(id=10661), 15.5, 15.5, x0a=14, x26=0x7F02)
    lv.add(retail_record(id=10433), 14.5, 15.5, x20=(1, 1), x26=0x7F03)
    return lv


def find_hover(e, idx, log):
    """scan the pointer around the object's floor point until the picker reports it"""
    want = ob.oaddr(idx)
    fx, fy = ob.screen_of(e, *ob.opos(e, idx))
    log('floor point on screen', fx, fy, 'view base', ob.view_base(e))
    for dy in range(0, -60, -4):
        for dx in (0, -4, 4, -8, 8):
            e.mouse_to(fx + dx, fy + dy, tol=1)
            time.sleep(0.12)
            if e.r32(ob.TARGET) == want:
                return fx + dx, fy + dy
    return None


def swap01(e):
    c = e.ctrl(0)
    a, b = e.r16(c + 8), e.r16(c + 10)
    e.w16(c + 8, b); e.w16(c + 10, a)


def click_here(e, log, label, lock):
    e.wr(BUF, b'\xff' * 16)
    tgt_hover = e.r32(ob.TARGET)
    e.shot(f'{label}-hover.png')
    e.click()
    time.sleep(0.3)
    buf = e.rd(BUF, 16)
    cmd, mem, x, y, tgt, ex = struct.unpack('>HHHHIH', buf[:14])
    t0 = e.ticks(); track = []
    while e.ticks() - t0 < 60:
        p = ob.opos(e, 0)
        if not track or track[-1] != p:
            track.append(p)
        e.wait_ticks(1)
    r = dict(label=label, hover_target=hex(tgt_hover), lock_hovered=tgt_hover == ob.oaddr(lock),
             built_cmd=None if cmd == 0xFFFF else cmd, cmd_x=x / 256, cmd_y=y / 256, cmd_target=hex(tgt),
             extra=ex, leader_track=track[::2] + track[-1:], lock14=hex(e.r8(ob.oaddr(lock) + 0x14)),
             hand=ob.hand(e, 0), mode_after=e.r16(ob.CURSOR_MODE))
    log(r)
    e.shot(f'{label}-after.png')
    return r


def run(e, log):
    lock, torch, key = e.find_obj(0x7F01), e.find_obj(0x7F02), e.find_obj(0x7F03)
    ob.give(e, 0, key)
    ob.give(e, 0, torch, slot=1)
    e.wait_ticks(3)
    ob.set_mode(e, 6)
    time.sleep(0.2)
    pt = find_hover(e, lock, log)          # with the key in hand: where the lock is picked
    log('lock picked at pointer', pt)
    res = []
    for label in ('torch', 'key'):
        swap01(e)                          # torch to the hand first, then the key back
        e.command(0, 0, int(12.5 * 256), int(12.5 * 256))
        e.wait_ticks(40)
        ob.set_mode(e, 6)
        e.mouse_to(pt[0] + 20, pt[1] + 20); time.sleep(0.3)
        e.mouse_to(*pt, tol=0); time.sleep(0.4)
        res.append(click_here(e, log, label, lock))
    return res
