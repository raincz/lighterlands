"""C4 (re-check on the Amiga): can a rat be targeted or hurt?
(a) UI: in the attack cursor mode (ui mode 6, poked; the panel button normally sets it) the pointer
    sweeps the whole view on a 5-pixel grid and every object the picker reports in
    ui_target_object ($B19A) is recorded. A still monster4 and a sword on the floor are the controls.
(b) Engine: a command 6 (attack) aimed at the rat is injected directly (bypassing the picker); the
    member's script and the rat's HP are traced. Then an arrow volley at the rat (bow, cmd 6).
Party HP poked to 300 (the rat bites)."""
import os, sys, time, struct
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from testmap import Level, retail_record
from _combat import monster, MONSTER4, Tracer, member_fields, obj_fields, pos, take

UI = 0xDCFA


def level():
    lv = Level()
    lv.room(8, 10, 26, 24)
    lv.start = (12, 17)
    lv.add(monster(MONSTER4, 15.5, 14.5, 999, 0x7F01, period=0x60, box=(40, 30, 1, 1)))
    lv.add(retail_record('trat', nth=1), 15.5, 19.5, x26=0x7F02)
    lv.add(retail_record('tsword', nth=0), 10.5, 15.5, x26=0x7F03, x14=(0, 1), x15=(0, 1))
    lv.add(retail_record('tbow'), 10.5, 19.5, x26=0x7F04, x14=(0, 1), x15=(0, 1), x1e=(30, 1), x1f=(30, 1))
    return lv


def sweep(e, log, step=5):
    seen = {}
    for gy in range(2, 162, step):
        for gx in range(2, 318, step):
            e.w16(UI + 0x112, 6)
            e.mouse_to(gx, gy, tol=1); time.sleep(0.02)
            t = e.r32(0xB19A)
            if t & 0x80000000 == 0:
                i = (t - 0x44E20) // 0x30
                seen.setdefault(i, []).append((gx, gy))
    return seen


def run(e, log):
    for m in range(4):
        e.w16(e.obj_addr(m) + 0x20, 300)
    e.set_warp(False)
    mi, ri, si, bi = (e.find_obj(i) for i in (0x7F01, 0x7F02, 0x7F03, 0x7F04))
    names = {mi: 'monster4', ri: 'trat', si: 'tsword', bi: 'tbow'}
    log(f'objects {names}')
    e.shot('c4_start.png')
    seen = sweep(e, log)
    pick = {names.get(k, f'obj{k}'): (len(v), v[:3]) for k, v in seen.items()}
    log('picked under the pointer:', pick)
    log('rat at', pos(e, ri), 'monster at', pos(e, mi))
    e.w16(UI + 0x112, 0)
    res = {'ui_picked': pick}
    # (b) direct command 6 on the rat, fists
    ra = e.obj_addr(ri)
    tr = Tracer(e, log, member_fields(e, 0, [('xp', 0x36, 2)]) + obj_fields(e, ri, 'rat', [('hp', 0x20, 2), ('x', 2, 2), ('y', 4, 2)]))
    tr.poll()
    hp0 = e.r16(ra + 0x20)
    x, y = pos(e, ri)
    e.command(6, 0, x, y, ri)
    tr.run(250)
    e.shot('c4_melee.png')
    res['melee'] = {'rat_hp_before': hp0, 'rat_hp_after': e.r16(ra + 0x20), 'xp_after': e.r16(e.ctrl(0) + 0x36),
                    'member_scr': hex(e.r16(e.obj_addr(0) + 0x1C))}
    # (c) bow
    ok = take(e, 0, bi, log)
    x, y = pos(e, ri)
    ch0 = e.r8(e.obj_addr(bi) + 0x1E)
    e.command(6, 0, x, y, ri)
    tr.run(200)
    res['bow'] = {'took': ok, 'charges': (ch0, e.r8(e.obj_addr(bi) + 0x1E)), 'rat_hp_after': e.r16(ra + 0x20)}
    e.shot('c4_bow.png')
    return res
