"""O3: level 8 "firegod": pull brick 10944, throw a lit torch across teleporter 10945 (53.5,21.5);
do pits 11111-11113 at (57.5, 20.5-22.5) close?
Setup (no pokes): blank level 1 with a lit wall torch (retail torch 11644) and an exit to retail
level 8 at (50.5,21.5). Member 0 takes the torch, all four walk into the exit. On level 8 member 1
walks into pit 11112 (lands east of the pits at (61.75,21.25)), then operates the brick; member 0,
at (52.5,21.5), throws the torch east toward (57,21.5) the tick the teleporter appears."""
import importlib.util, os, time
_s = importlib.util.spec_from_file_location('oa', os.path.join(os.path.dirname(os.path.abspath(__file__)), '_objects-a.py'))
OA = importlib.util.module_from_spec(_s); _s.loader.exec_module(OA)
from testmap import retail_record

DEST = (50.5, 21.5)


def level():
    def extra(lv):
        lv.add(retail_record(id=11644), 4.5, 2.0, x26=0x7F20)       # lit wall torch, north wall
    lv, _ = OA.exit_level(8, DEST, start=(4, 5), extra=extra)
    return lv


def run(e, log):
    OA.ui_target_cmd(e, 0, e.find_obj(0x7F20))
    e.wait_ticks(60)
    torch_id = 0x7F20
    assert OA.slots(e, 0)[0] == e.find_obj(torch_id), 'torch not taken'
    OA.go_through_exit(e, log)
    OA.walk(e, 1, 57.5, 21.5)                 # into pit 11112 -> east side
    OA.walk(e, 0, 52.5, 21.5)
    e.wait_until(lambda: OA.pos(e, 1)[0] > 60, timeout=120)
    e.wait_ticks(20)
    e.set_warp(False)                          # poll at game speed for the 8-tick window
    br, tp, ls = e.find_obj(10944), e.find_obj(10945), e.find_obj(11114)
    pits = [e.find_obj(i) for i in (11111, 11112, 11113)]
    torch = e.find_obj(torch_id)
    OA.ui_target_cmd(e, 1, br)
    t0 = e.ticks(); seen = None; ev = {}
    while e.ticks() - t0 < 300:
        t = e.ticks()
        st = (e.s16(OA.OBJ + 0x30 * tp), OA.pos(e, torch), e.r8(OA.OBJ + 0x30 * torch + 0x14),
              e.r8(OA.OBJ + 0x30 * torch + 6), tuple(e.s16(OA.OBJ + 0x30 * p) for p in pits))
        if st != seen:
            log(f't{t} tele type {st[0]} torch pos {st[1]} +14 {st[2]:#x} height {st[3]} pits {st[4]}')
            seen = st
        if 'tele_on' not in ev and st[0] > 0:
            ev['tele_on'] = t
            OA.throw(e, 0, 57.0, 21.5)
        if 'tele_on' in ev and 'tele_off' not in ev and st[0] < 0:
            ev['tele_off'] = t
        if 'sent' not in ev and st[1][0] < 40:
            ev['sent'] = t
        if 'landed' not in ev and 'sent' in ev and st[3] == 0:
            ev['landed'] = t
        if 'pits_hidden' not in ev and all(v < 0 for v in st[4]):
            ev['pits_hidden'] = t; e.wait_ticks(3); break
        time.sleep(0.01)
    e.shot('o3-end.png')
    ev['torch_final'] = OA.pos(e, torch)
    return ev
