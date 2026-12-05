"""R2_balance_2: shields against rats. Same free-roaming retail rat (trat 0x2f1f, attack 0, damage
class 0) next to the quick-start party; all members FORCE 0, HP 500 (above max, so regeneration
doesn't add HP back). Phase A: armour 0, N ticks. Phase B: armour 50 on every member (party record
+0x22 and ctrl +0x4D, what a frame-4 shield in slot 16 gives), N ticks. Damage per bite = total HP
lost / bites (bite = rat entering script 2). Expected from the code (to_hit $115BE): to-hit 75 ->
79.3 % real, 25 -> 25.4 %, band cut 1/20 of 0..2 = 0, so B/A ~ 0.32. Runs in warp."""
import os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from testmap import Level, retail_record
from _r1_monsters import PartyMonWatch

RAT = 0x7F02
N = int(os.environ.get('R2B2_N', 4800))


def level():
    lv = Level()
    lv.room(4, 10, 30, 24)
    lv.start = (12, 17)
    lv.add(retail_record(id=0x2f1f), 14.5, 17.5, x26=RAT, x16=(0xFFFF, 2), visible=True)
    return lv


def phase(e, log, w, tag):
    w.events, w.blows = [], []
    w.poll()
    t0 = e.ticks()
    hp0 = [e.r16(e.obj_addr(m) + 0x20) for m in range(4)]
    w.run(N, step=0.001)
    t1 = e.ticks()
    hp1 = [e.r16(e.obj_addr(m) + 0x20) for m in range(4)]
    loss = sum(o[0] - v[0] for (_, _, m, o, v) in w.events if v[0] < o[0])
    gain = sum(v[0] - o[0] for (_, _, m, o, v) in w.events if v[0] > o[0])
    tg = {}
    for _, _, t in w.blows:
        tg[t] = tg.get(t, 0) + 1
    r = dict(ticks=t1 - t0, bites=len(w.blows), targets=tg, hp0=hp0, hp1=hp1, loss=loss, gain=gain,
             per_bite=round(loss / max(1, len(w.blows)), 3),
             armour=[e.r8(e.obj_addr(m) + 0x22) for m in range(4)])
    log(tag, r)
    return r


def run(e, log):
    for m in range(4):
        e.w8(e.ctrl(m) + 0x52, 0)
        e.w16(e.obj_addr(m) + 0x20, 500)
    w = PartyMonWatch(e, log, [RAT], quiet=True)
    w.poll()
    w.run(400, step=0.001, until=lambda: len(w.blows) >= 1)
    res = {'A': phase(e, log, w, 'A')}
    e.shot('r2b2_A.png')
    for m in range(4):
        e.w8(e.obj_addr(m) + 0x22, 50)
        e.w8(e.ctrl(m) + 0x4D, 50)
        e.w8(e.ctrl(m) + 0x52, 0)
    res['B'] = phase(e, log, w, 'B')
    e.shot('r2b2_B.png')
    return res
