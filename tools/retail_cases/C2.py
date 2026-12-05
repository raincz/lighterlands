"""C2 (re-check on the Amiga): do attacks diagonally or in a corridor swing at thin air / sidestep?
Member 0 (fists; combat level poked to 40 so the to-hit is 99 %: a blow that doesn't hurt is,
with 98 % certainty, a swing at nothing) attacks a monster4 (harmless: attack 0, class 0):
  D: still monster (AI period $60) approached diagonally in the open (3.25 cells on both axes),
  C: still monster in a 1-cell-wide east-west corridor,
  W: a wandering monster (normal AI) in the open, not yet aware of the party,
  F: a monster already fighting member 2 (state 5, target 2), normal AI.
Only the phase's monster is visible (the others hidden by a setup poke). Blows are counted from
combat XP changes (grouped within 3 ticks), hurt blows from the monster's HP."""
import os, sys, struct
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from testmap import Level
from _combat import monster, MONSTER4, Tracer, member_fields, obj_fields, pos

TPL, TYPE = MONSTER4, 34          # C2_small.py swaps in monster7 (a 0x40 creature)


def level():
    lv = Level()
    lv.room(8, 10, 20, 24)               # field
    lv.room(21, 17, 35, 17)              # corridor, one cell high
    lv.wall_w(21, 17, on=False)          # opening field -> corridor
    lv.start = (12, 17)
    lv.add(monster(TPL, 15.5, 20.5, 999, 0x7F01, period=0x60, box=(8, 10, 13, 15)))
    lv.add(monster(TPL, 28.5, 17.5, 999, 0x7F02, period=0x60, box=(21, 17, 15, 1)))
    lv.add(monster(TPL, 16.5, 12.5, 999, 0x7F03, state=0, box=(8, 10, 13, 15)))
    lv.add(monster(TPL, 10.5, 22.5, 999, 0x7F04, state=5, target=2, box=(8, 10, 13, 15)))
    return lv




def phase(e, log, mi, name, n, others):
    """Only monster mi is visible (the others are hidden by a setup poke), so every blow can only
    hit mi or nothing. Blows = XP changes grouped within 3 ticks."""
    a = e.obj_addr(mi)
    for o in others:
        e.w16(e.obj_addr(o), 0xFFFF ^ TYPE)      # hidden
    e.w16(a, TYPE)
    tr = Tracer(e, log, member_fields(e, 0, [('xp', 0x36, 2)]) +
                [('m0.face', e.obj_addr(0) + 8, 1, False)] +
                obj_fields(e, mi, name, [('st', 0x29, 1), ('hp', 0x20, 2), ('x', 2, 2), ('y', 4, 2)]))
    tr.poll()
    mx, my = pos(e, mi)
    log(f'--- t{e.ticks()} attack command on {name}')
    e.command(6, 0, mx, my, mi)
    t0 = e.ticks()
    blows = []                 # [tick, hp_before]
    xp = e.r16(e.ctrl(0) + 0x36)
    while e.ticks() - t0 < n:
        cur = tr.poll()
        if cur['m0.xp'] != xp:
            xp = cur['m0.xp']
            if not blows or e.ticks() - blows[-1][0] > 3:
                blows.append([e.ticks(), cur[f'{name}.hp'], cur['m0.x'], cur['m0.y'], cur['m0.face'],
                              cur[f'{name}.x'], cur[f'{name}.y']])
    # a blow hurt if the HP fell within 3 ticks: compare with the next blow's HP-before
    hp_end = e.r16(a + 0x20)
    hurt = air = 0
    for i, b in enumerate(blows):
        nxt = blows[i + 1][1] if i + 1 < len(blows) else hp_end
        if nxt < b[1]:
            hurt += 1
        else:
            air += 1
            log(f'  blow at t{b[0]} did no damage: member ({b[2]:#x},{b[3]:#x}) facing {b[4]}, '
                f'monster ({b[5]:#x},{b[6]:#x})')
    moves = sum(1 for t, ch in tr.rows if blows and t > blows[0][0] and ('m0.x' in ch or 'm0.y' in ch))
    r = {'blows': len(blows), 'hurt': hurt, 'no_damage': air, 'damage': 999 - hp_end,
         'member_moves_after_first_blow': moves}
    log(name, r)
    return r


def run(e, log):
    ids = {'D': 0x7F01, 'C': 0x7F02, 'W': 0x7F03, 'F': 0x7F04}
    idx = {k: e.find_obj(v) for k, v in ids.items()}
    e.w8(e.obj_addr(0) + 0x24, 40)       # setup: combat level 40 -> to-hit 99
    for m in range(4):                   # setup: everyone survives
        e.w16(e.obj_addr(m) + 0x20, 300)
    e.set_warp(False)
    res = {}
    for k, n in (('D', 300), ('W', 400), ('F', 400), ('C', 450)):
        res[k] = phase(e, log, idx[k], k, n, [v for j, v in idx.items() if j != k])
        e.shot(f'c2_{k}.png')
        e.w16(e.obj_addr(idx[k]) + 0x20, 0)       # remove it (dies) before the next phase
        e.wait_ticks(30)
    return res
