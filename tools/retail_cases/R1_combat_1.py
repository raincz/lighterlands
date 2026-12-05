"""R1 combat 1: do rats hurt the party, and how fast?
A retail rat record (level 2 free roamer: AI period 1, whole-level territory, attack 0, defence 0,
damage class 0 = 0..2, aggression 0, sight $10) is placed 3 cells east of the party.
Members' HP are poked to 200 (no deaths); armour stays 0.
Phase A (900 ticks, real time): FORCE as at a new game (70).
Phase B (900 ticks): FORCE poked to 0 for all members, so every blow that gets through shows in HP.
Traced: rat state/script/target/cooldown/position, every member's HP, FORCE, pending damage."""
import os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from testmap import Level, retail_record
from _combat import Tracer, obj_fields

WARP = False
N = 900


def level():
    lv = Level()
    lv.room(8, 10, 26, 24)
    lv.start = (12, 17)
    lv.add(retail_record('trat', nth=1), 15.5, 17.5, x26=0x7F02)
    return lv


def fields(e, ri):
    f = obj_fields(e, ri, 'rat', [('st', 0x29, 1), ('scr', 0x1C, 2), ('tgt', 0x2B, 1), ('cd', 0x28, 1),
                                  ('x', 2, 2), ('y', 4, 2)])
    for m in range(4):
        a = e.obj_addr(m)
        f.append((f'm{m}.hp', a + 0x20, 2, False))
        f.append((f'm{m}.force', (lambda m=m: e.ctrl(m) + 0x52), 1, False))
        f.append((f'm{m}.pend', (lambda m=m: e.ctrl(m) + 0x44), 2, False))
    return f


def summary(rows, t0, t1):
    hp_loss = {m: 0 for m in range(4)}
    force_loss = {m: 0 for m in range(4)}
    last = {}
    blows = []
    for t, ch in rows:
        for k, v in ch.items():
            if k.endswith('.hp') or k.endswith('.force'):
                m = int(k[1]); p = last.get(k)
                if p is not None and v < p and t0 <= t <= t1:
                    (hp_loss if k.endswith('.hp') else force_loss)[m] += p - v
                last[k] = v
            if k == 'rat.scr' and t0 <= t <= t1:
                blows.append((t, v))
    return hp_loss, force_loss


def run(e, log):
    ri = e.find_obj(0x7F02)
    for m in range(4):
        e.w16(e.obj_addr(m) + 0x20, 200)
    log('rat record', e.obj(ri).hex())
    log('FORCE', [e.r8(e.ctrl(m) + 0x52) for m in range(4)], 'armour', [e.r8(e.obj_addr(m) + 0x22) for m in range(4)])
    tr = Tracer(e, log, fields(e, ri))
    tr.poll()
    t0 = e.ticks()
    tr.run(N)
    e.shot('r1c1_a.png')
    ta = e.ticks()
    resA = summary(tr.rows, t0, ta)
    hpA = [e.r16(e.obj_addr(m) + 0x20) for m in range(4)]
    fA = [e.r8(e.ctrl(m) + 0x52) for m in range(4)]
    log('phase A', ta - t0, 'ticks; hp', hpA, 'force', fA, 'losses', resA)
    for m in range(4):
        e.w8(e.ctrl(m) + 0x52, 0)
    tr.poll()
    tb0 = e.ticks()
    tr.run(N)
    e.shot('r1c1_b.png')
    tb = e.ticks()
    resB = summary(tr.rows, tb0 + 1, tb)
    hpB = [e.r16(e.obj_addr(m) + 0x20) for m in range(4)]
    log('phase B', tb - tb0, 'ticks; hp', hpB, 'losses', resB)
    return {'A': {'ticks': ta - t0, 'hp': hpA, 'force': fA, 'hp_loss': resA[0], 'force_loss': resA[1]},
            'B': {'ticks': tb - tb0, 'hp': hpB, 'hp_loss': resB[0], 'force_loss': resB[1]}}
