"""R1_interaction_1: does a monster in the way cancel a take, as furniture does (O11)?

Like O11: the leader (alone) is walked to the west end of a row, then a real command 1 (take, as
ui_mode_take builds it for a floor item) targets a sword three cells east.
- row 0: a monster4 between, frozen by its +0x14 bit 7 (the teleporter freeze: its tick is
  skipped, so it can't move or turn), to test pure blocking;
- row 1: no obstacle (control).
The monster is stored frozen in the level data (+0x14 = $80): unfrozen ones walk to the party at
once (first attempt) and block it before the test starts.
Code reading: party_step $10B4C -> loc_10CB4: a creature blocker gets monster_alert ($1527A); with
no attack order the code goes to $10C6C (ctrl +0x30 += 1), and $103FC/$10402 then clears the
action bits."""
import os, sys, struct, importlib.util
_s = importlib.util.spec_from_file_location('ob', os.path.join(os.path.dirname(__file__), '_objects-b.py'))
ob = importlib.util.module_from_spec(_s); _s.loader.exec_module(ob)
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from testmap import Level, retail_record, rec, cell

MONSTER4 = bytes.fromhex('0022286032200026000000000004d9ca00003e3f1200302d000046060100010000a932053c992fe10100010040000000')
ROWS = [(11.5, 'frozen'), (14.5, None)]


def monster(x, y, id_):
    """M10's harmless monster4, but idle (+0x1C 0) instead of chasing"""
    return rec(MONSTER4, x02=cell(x), x04=cell(y), x07=0x00, x08=6, x10=(1, 1), x11=0,
               x12=(0x40, 1), x13=(0x40, 1), x14=(0x80, 1), x15=0, x16=0xFFFF, x18=(0, 2),
               x1b=0, x1c=0x0000, x1e=0, x1f=0, x20=50, x22=0, x23=0, x24=0, x25=0x99,
               x26=id_, x28=1, x29=5, x2a=1, x2b=0, x2c=0x40, x2d=0, x2e=50, x2f=0)


def level():
    lv = Level()
    lv.room(8, 10, 22, 19)
    lv.start = (9, 11)
    sw = retail_record(id=12048)
    for k, (y, m) in enumerate(ROWS):
        lv.add(sw, 17.5, y, x14=(0, 1), x26=0x7F10 + k)
        if m:
            lv.add(monster(14.5, y, 0x7F20 + k))
    return lv


def run(e, log):
    res = []
    log('monster at start', e.obj(e.find_obj(0x7F20)).hex())
    for k, (y, m) in enumerate(ROWS):
        s = e.find_obj(0x7F10 + k)
        mi = e.find_obj(0x7F20 + k) if m else None
        e.command(0, 0, int(11.5 * 256), int(y * 256))
        e.wait_ticks(80)
        start = ob.opos(e, 0)
        ob.act(e, 1, 0, s)
        track = []
        t0 = e.ticks()
        ctrl30 = []
        while e.ticks() - t0 < 80:
            p = ob.opos(e, 0)
            mp = ob.opos(e, mi) if mi is not None else None
            c30 = e.r16(e.ctrl(0) + 0x30)
            st = (p, mp, hex(e.r8(ob.oaddr(0) + 0x14)), hex(e.r8(ob.oaddr(0) + 0x15)), c30)
            if not track or track[-1][1:] != st:
                track.append((e.ticks() - t0,) + st)
            e.wait_ticks(1)
        r = dict(row=k, obstacle=m, start=start, end=ob.opos(e, 0), taken=e.hand(0) == s,
                 sword_pos=ob.opos(e, s), member14=hex(e.r8(ob.oaddr(0) + 0x14)),
                 member15=hex(e.r8(ob.oaddr(0) + 0x15)), script=e.r8(ob.oaddr(0) + 0x1C),
                 monster=(e.obj(mi).hex() if mi is not None else None), track=track)
        log(r); res.append(r)
        e.shot(f'row{k}.png')
    return res
