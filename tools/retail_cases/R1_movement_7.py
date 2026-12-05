"""R1_movement_7: does monster_alert's write of $0100 into the attacking member's +0x1C cut a
weapon swing (M8/T7 showed it for punches)?

A harmless monster7 (HP 30000, attack 0, scan off). Run 1 (control): it is free, so the approach
bump alerts it and it enters melee (state 7) before the first blow: no alert at the blows.
Run 2: it is kept frozen (+0x11 held at 200, what FREEZE does; setup poke), so its AI never runs
and it stays in state 5 after the alert: every blow calls monster_alert ($107C2 -> $1527A), which
writes $0100 into the member's +0x1C. Member 0 takes the
retail sword 12048 (command 1), then attacks (command 6) from the next cell for 220 ticks; then
the same bare-handed. Logged per tick: member 0 script.position, frame, the monster's HP and
state. Expect for both: the swing script (2 or $12) is replaced by script 1 at the blow.

Result (2026-12-05, slot 17, checks/R1-movement/c7b): sword, free monster (melee): swing every 16
ticks, never cut. Sword, frozen monster (state 5): every swing cut at the blow (script 2.37 ->
1.0, damage still dealt), next swing 19 ticks after the last. Punch, frozen: cut every time,
every 9 ticks."""
import os, sys, struct, time
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from testmap import Level, retail_record
from _monsters import monster, show

MX, MY = 16.5, 17.5


def level():
    lv = Level()
    lv.room(8, 10, 30, 24)
    lv.start = (12, 17)
    lv.add(monster('monster7', MX, MY, 0x7F01, hp=30000, state=3, c28=250, scan=250, face=6,
                   terr=(int(MX), int(MY), 1, 1), attack=0, dmg=0))
    lv.add(retail_record(id=12048), 13.5, 17.5, x26=0x7F03, x14=(0, 1), x15=(0, 1))
    return lv


def watch(e, log, a, mode, n=220, frozen=False):
    rows, last = [], None
    t0 = e.ticks()
    m0 = e.obj_addr(0)
    while e.ticks() - t0 < n:
        if frozen:
            e.w8(a + 0x11, 200)
        r = e.rd(m0, 0x30)
        st = (r[0x1C], r[0x1D], struct.unpack('>H', r[0xA:0xC])[0], e.r16(a + 0x20), e.r8(a + 0x29))
        if st != last:
            rows.append((e.ticks() - t0,) + st)
            log(f'{mode} t+{e.ticks() - t0} member0 script {st[0]}.{st[1]} frame {st[2]} monster hp {st[3]} state {st[4]}')
            last = st
        time.sleep(0.002)
    return rows


def summary(rows):
    starts = [r[0] for p, r in zip(rows, rows[1:]) if r[1] in (2, 0x12) and p[1] not in (2, 0x12)]
    hits = [r[0] for p, r in zip(rows, rows[1:]) if r[4] != p[4]]
    cut = [r[0] for p, r in zip(rows, rows[1:]) if p[1] in (2, 0x12) and r[1] == 1 and r[2] == 0]
    seq = []
    for r in rows:
        if not seq or seq[-1] != r[1]:
            seq.append(r[1])
    return dict(swing_starts=starts[:20], gaps=sorted(set(b - a for a, b in zip(starts, starts[1:]))),
                hp_changes=len(hits), cuts_to_script1_pos0=len(cut), script_seq=seq[:30])


def run(e, log):
    show(e, {0x7F01: ''})
    i = e.find_obj(0x7F01)
    a = e.obj_addr(i)
    sw = e.find_obj(0x7F03)
    e.issue(lambda: e.take(0, sw), 0)
    e.wait_until(lambda: e.hand(0) == sw, timeout=60)
    log('hand', e.hand(0), 'sword', sw)
    res = {}
    for mode, frozen, bare in (('sword_free', False, False), ('sword_frozen', True, False), ('punch_frozen', True, True)):
        e.set_warp(True)
        e.walk(0, 13.5, 17.5); e.wait_ticks(40)
        if bare:
            e.w16(e.ctrl(0) + 8, 0xFFFF)                 # empty hand (setup poke)
        e.w16(a + 0x20, 30000); e.w8(a + 0x29, 3); e.w8(a + 0x11, 200 if frozen else 0)
        e.w16(a + 2, int(MX * 256)); e.w16(a + 4, int(MY * 256))
        e.wait_ticks(4)
        e.set_warp(False)
        e.issue(lambda: e.attack(0, i), 0)
        rows = watch(e, log, a, mode, frozen=frozen)
        res[mode] = summary(rows)
        log(mode, res[mode])
        e.w8(a + 0x11, 0)
    return res
