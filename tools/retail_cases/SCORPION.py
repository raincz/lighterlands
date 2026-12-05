"""Can the party hurt a 999-HP scorpion (monster6, defence 90)? Retail record 12111 (level 11),
boxed 1x1 next to the party. The WARRIOR (combat level 2) attacks with a full sword for 3000
ticks; party HP is held high (setup poke) so the fight runs. Then a FIREBALL at magic level 4."""
import struct
from testmap import Level, retail_record, rec, cell

SCORP = 0x7F01


def level():
    lv = Level()
    lv.room(8, 10, 26, 24)
    lv.start = (12, 17)
    lv.add(retail_record('tsword', nth=0), 10.5, 18.5, visible=True, loose=True, x1e=(99, 1), x1f=(99, 1), x26=0x7F02)
    lv.add(rec(retail_record('tscroll'), x29=(0, 1), x1e=(50, 1), x1f=(50, 1)), 10.5, 16.5,
           visible=True, loose=True, x26=0x7F03)     # FIREBALL
    m = retail_record(id=12111)
    lv.add(m, 15.5, 17.5, visible=True, x1b=(0, 1), x12=(1, 1), x13=(1, 1), x1e=(15, 1), x1f=(17, 1), x26=SCORP)
    return lv


def tough(e):
    for k in range(4):
        c = e.ctrl(k)
        e.w16(e.obj_addr(k) + 0x20, 900); e.w16(c + 0x50, 999)
        e.w8(c + 0x40, 70); e.w8(c + 0x41, 70); e.w8(c + 0x52, 70)


def run(e, log):
    W = 1                                  # WARRIOR
    sc = e.find_obj(SCORP); sw = e.find_obj(0x7F02); fb = e.find_obj(0x7F03)
    log('scorpion', e.obj(sc).hex())
    tough(e)
    e.give(W, sw)
    lvl0 = e.r8(e.obj_addr(W) + 0x24)
    hp0 = e.r16(e.obj_addr(sc) + 0x20)
    e.issue(lambda: e.attack(W, sc), W)
    hits, last, xp_blows = [], hp0, 0
    t0 = e.ticks()
    while e.ticks() - t0 < 3000:
        e.wait_ticks(1)
        tough(e)
        if e.dead_mask():
            log(f't{e.ticks()} dead mask {e.dead_mask():#x}'); break
        if e.ticks() % 100 == 0:
            if not (e.r8(e.obj_addr(W) + 0x15) & 0x10):   # attack bit gone: re-issue
                e.issue(lambda: e.attack(W, sc), W)
        hp = e.r16(e.obj_addr(sc) + 0x20)
        if hp != last:
            hits.append(last - hp); last = hp
    lvl1 = e.r8(e.obj_addr(W) + 0x24)
    xp = e.r16(e.ctrl(W) + 0x36)
    log(f'melee: {len(hits)} hits in 3000 ticks, damage {hits}, HP {hp0} -> {last}, combat level {lvl0} -> {lvl1}')
    # FIREBALL from member 0 at magic level 4, aimed at the scorpion
    e.issue(lambda: e.walk(W, 12.5, 20.5), W); e.wait_ticks(60)
    e.w8(e.ctrl(0) + 0x3B, 4)
    e.give(0, fb)
    before = e.r16(e.obj_addr(sc) + 0x20)
    x, y = e.pos(sc)
    e.issue(lambda: e.cast(0, fb, x, y, target=sc), 0, m14=0, m15=0x40)
    e.wait_ticks(80)
    after = e.r16(e.obj_addr(sc) + 0x20)
    log(f'fireball: HP {before} -> {after}; caster hand {e.hand(0)}, scroll +1E {e.r8(e.obj_addr(fb) + 0x1E)}')
    e.shot('scorpion.png')
    return {'melee_hits': len(hits), 'melee_damage': hits, 'hp_after_melee': last,
            'combat_level': [lvl0, lvl1], 'fireball_damage': before - after}
