"""FIREBALL and MINE against a 999-HP scorpion (monster6, defence 90; retail record 12111):
spells have no to-hit and no armour cut (magic.md). The caster walks clear of the party first
(a ball cast past a member bursts on the party, S2). Magic level 4 (setup poke)."""
import importlib.util, os
_s = importlib.util.spec_from_file_location('sc', os.path.join(os.path.dirname(__file__), 'SCORPION.py'))
sc_mod = importlib.util.module_from_spec(_s); _s.loader.exec_module(sc_mod)
from testmap import retail_record, rec

def level():
    lv = sc_mod.level()
    lv.add(rec(retail_record('tscroll'), x29=(3, 1), x1e=(50, 1), x1f=(50, 1)), 10.5, 15.5,
           visible=True, loose=True, x26=0x7F04)     # MINE
    return lv

def run(e, log):
    sc, fb, mn = e.find_obj(sc_mod.SCORP), e.find_obj(0x7F03), e.find_obj(0x7F04)
    sc_mod.tough(e)
    e.w8(e.ctrl(0) + 0x3B, 4)
    e.issue(lambda: e.walk(0, 15.5, 21.5), 0); e.wait_ticks(80); sc_mod.tough(e)
    log('caster at', e.pos(0), 'scorpion at', e.pos(sc))
    res = {}
    for name, idx in (('fireball', fb), ('mine', mn)):
        e.give(0, idx)
        before = e.r16(e.obj_addr(sc) + 0x20)
        x, y = e.pos(sc)
        e.issue(lambda: e.cast(0, idx, x, y, target=sc), 0, m14=0, m15=0x40)
        for _ in range(16):
            e.wait_ticks(10); sc_mod.tough(e)
        after = e.r16(e.obj_addr(sc) + 0x20)
        res[name] = before - after
        log(f'{name}: scorpion HP {before} -> {after}, scroll +1E {e.r8(e.obj_addr(idx) + 0x1E)}')
        e.issue(lambda: e.walk(0, 15.5, 21.5), 0); e.wait_ticks(40)
    e.shot('spells.png')
    return res
