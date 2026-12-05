"""C5: small hits while FORCE is full leave HP alone and shrink FORCE.
C6: hits taken with the inventory open: does HP drop by more than the hit (residual applied twice)?
A real monster4 (damage class 1 = 1..3, attack 60 so it lands almost every blow, chasing the party
from the next cell) hits whichever member is in its reach (all HP poked to 200, FORCE 70).
Phase 1 (main view, FORCE 70): per hit, FORCE drop and HP drop.
Phase 2 (inventory open by right-clicking portrait 0, FORCE poked to 0): per hit, HP drop
(must be 1..3, once).
Phase 3 (inventory open): pending damage ctrl+0x44 poked to 1..20 with FORCE 0 and 70."""
import os, sys, time
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from testmap import Level
from _combat import monster, MONSTER4

PORTRAIT0 = (25, 167)        # game pointer coordinates of portrait 0


def level():
    lv = Level()
    lv.room(8, 10, 26, 24)
    lv.start = (12, 17)
    lv.add(monster(MONSTER4, 14.5, 17.5, 999, 0x7F01, state=5, target=0, attack=60, dmg_class=1))
    return lv


def watch(e, log, n_ticks, tag):
    """HP and FORCE of all four members; one event per change"""
    a = [e.obj_addr(m) for m in range(4)]; c = [e.ctrl(m) for m in range(4)]
    last = [(e.r16(a[m] + 0x20), e.r8(c[m] + 0x52)) for m in range(4)]
    ev = []
    t0 = e.ticks()
    while e.ticks() - t0 < n_ticks:
        for m in range(4):
            h, f = e.r16(a[m] + 0x20), e.r8(c[m] + 0x52)
            hp, fo = last[m]
            if (h, f) != (hp, fo):
                ev.append((e.ticks(), m, hp - h, fo - f))
                log(f'{tag} t{e.ticks()} member {m} hp {hp}->{h} (-{hp - h}) force {fo}->{f} (-{fo - f})')
                last[m] = (h, f)
        time.sleep(0.003)
    return ev


def run(e, log):
    a = e.obj_addr(0); c = e.ctrl(0)
    e.set_warp(False)
    for m in range(4):                                # setup: HP / max HP 200, FORCE 70
        e.w16(e.obj_addr(m) + 0x20, 200); e.w16(e.ctrl(m) + 0x50, 200); e.w8(e.ctrl(m) + 0x52, 70)
    log(f'force {e.r8(c + 0x52)}, monster state {e.r8(e.obj_addr(4) + 0x29)}')
    res = {}
    ev = watch(e, log, 400, 'main')
    res['main_force_full'] = ev
    e.shot('c5_main.png')
    # inventory
    e.click_at(*PORTRAIT0, b=3); time.sleep(1.5)
    e.shot('c6_inventory.png')
    for m in range(4):
        e.w8(e.ctrl(m) + 0x52, 0)
    ev = watch(e, log, 400, 'inv')
    res['inv_force0'] = ev
    tri = []
    for f in (0, 70):
        for d in (1, 2, 3, 4, 5, 10, 20):
            e.w8(c + 0x52, f); h0 = e.r16(a + 0x20)
            e.w16(c + 0x44, d); e.wait_ticks(6)
            tri.append((f, d, h0 - e.r16(a + 0x20), f - e.r8(c + 0x52)))
    log('poked pending (force, d, hp drop, force drop):', tri)
    res['inv_poked'] = tri
    e.shot('c6_inventory_end.png')
    return res
