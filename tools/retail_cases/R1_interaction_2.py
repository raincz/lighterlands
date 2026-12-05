"""R1_interaction_2: can a hovered thrown item stay frozen for good (interaction.md, Hover quirk)?

The stuck case needs three things in one main-loop iteration M:
  1. the teleporter's scan puts the item in phase 1 (+0x14 bits 2 and 7) in game tick M;
  2. a gate hide reaches the teleporter in M's event pass, so its tick M+1 is the deferred hide
     (ttele+$164), which sends only objects with bit 2 set;
  3. the hover blink (picker $B1A0 in the frame interrupt, bit 2 := bit 0 of the flip counter
     $3537D, which frame_flip $18560 increments once per iteration) clears bit 2 before tick M+1:
     the parity after M's flip must be 0, i.e. $3537D odd during tick M.
Natural alignment of 1 and 2 is a matter of luck, so it is forced: a breakpoint at ttele+$14E
(the phase-1 'bset #7,$14(a1)') stops the emulation in tick M, and a real hide event (action 2,
delay 0) is written into a free entry of the event queue $3537E there; the game's own event pass
runs it later in the same iteration. The blink is real: take cursor (mode 3, setup poke) with the
pointer on the floor point (CX, 13.5). With CX = 14.5 (the teleporter's centre, as O13) the sword
is already within the picker's $80 one tick before it reaches the teleporter (x 14.0), so phase 1
happens only when the parity is 'clear' and the flip after it always sets bit 2 again (run 1: 2
phase-1 breaks, both even $3537D, both sent; 2 blink-on sends). With CX = 14.625 the sword enters
the picker's range in the same tick it overlaps the teleporter (x 14.25), after the scan, so the
parity is free. Attempts repeat until both parities were seen.
After a stuck item: wait 200 ticks, then a real show event (action 3, wakes every trigger) to see
whether it is released.
Level: O13's room, retail teleporter 10737's record at (14.5, 13.5), destination (14.5, 17.5).
The leader throws a sword (real command 5) from (11.5, 13.5) towards (18.5, 13.5)."""
import os, re, time, struct, importlib.util
_s = importlib.util.spec_from_file_location('ob', os.path.join(os.path.dirname(__file__), '_objects-b.py'))
ob = importlib.util.module_from_spec(_s); _s.loader.exec_module(ob)
from testmap import Level, retail_record

TX, TY = 14.5, 13.5
CX = float(__import__('os').environ.get('R1I2_CX', '14.625'))   # pointer x (cells) on row TY
TID, SID = 0x7F01, 0x7F02
FLIP = 0x3537D
EVQ = 0x3537E


def level():
    lv = Level()
    lv.room(8, 10, 22, 20)
    lv.start = (11, 13)
    lv.add(retail_record(id=10737), TX, TY, x12=0, x16=int(TX * 256), x18=int(17.5 * 256), x26=TID)
    lv.add(retail_record(id=12048), 20.5, 19.5, x14=(0, 1), x26=SID)
    return lv


def add_event(e, tid, action):
    for k in range(48):
        a = EVQ + 10 * k
        if e.r16(a) == 0xFFFF:
            e.wr(a, struct.pack('>HHHHH', 0, tid, action, 0, e.r16(0x358DA)))
            return k
    raise RuntimeError('event queue full')


def st(e, i):
    r = e.obj(i)
    return (round(struct.unpack('>H', r[2:4])[0] / 256, 3), round(struct.unpack('>H', r[4:6])[0] / 256, 3),
            r[6], hex(r[0x14]), r[9])


def attempt(e, log, n, tele, sw):
    TA = ob.oaddr(tele)
    # setup: teleporter visible, leader at (11.5, 13.5) with the sword in hand, take cursor on T
    if e.s16(TA) < 0:
        e.w16(TA, ~e.s16(TA))
    e.w8(TA + 7, e.r8(TA + 7) & 0xFE)
    e.command(0, 0, int(11.5 * 256), int(13.5 * 256))
    e.wait_until(lambda: ob.opos(e, 0) == (11.5, 13.5), timeout=60)
    e.wait_ticks(3)
    ob.give(e, 0, sw)
    e.w8(ob.oaddr(sw) + 0x14, e.r8(ob.oaddr(sw) + 0x14) & ~0x84 & 0xFF | 1)
    e.wait_ticks(2)
    ob.set_mode(e, 3)
    e.mouse_to(*ob.screen_of(e, CX, TY), tol=0)
    time.sleep(0.2)
    base = e.r32(TA + 0x0C)
    bp = base + 0x14E
    e.dbg(f'f {bp:x}')
    e.go()
    lx, ly = e.r16(ob.oaddr(0) + 2), e.r16(ob.oaddr(0) + 4)
    e.command(5, 0, int(18.5 * 256) - lx, int(13.5 * 256) - ly)
    s = e.wait_break(timeout=25)
    res = dict(attempt=n)
    if s is not None:
        a1 = re.findall(r'A1 ([0-9A-Fa-f]{8})', s)
        res['a1'] = a1[-1] if a1 else None
    if s is None:
        log(f'attempt {n}: no phase-1 break (blink-on case: sent on first contact?)', st(e, sw))
        e.dbg(f'f {bp:x}'); e.go()   # 'f ADDR' toggles; 'fd' does not clear in this FS-UAE
        e.wait_ticks(40)
        res['phase1'] = False
        ob.set_mode(e, 0)
        return res
    pcs = re.findall(r'PC[:= ]+([0-9A-Fa-f]{6,8})', s)
    tk = e.ticks()
    P = e.r8(FLIP)
    res.update(phase1=True, pc=pcs[-1] if pcs else None, tick=tk, flip_byte=P,
               item_at_break=st(e, sw), tele07=hex(e.r8(TA + 7)))
    k = add_event(e, TID, 2)
    res['event_slot'] = k
    e.dbg(f'f {bp:x}'); e.go()   # 'f ADDR' toggles; 'fd' does not clear in this FS-UAE
    # watch
    rows, last = [], None
    t0 = e.ticks()
    while e.ticks() - t0 < 60:
        cur = (e.ticks() - t0, e.s16(TA), hex(e.r8(TA + 7)), st(e, sw), e.r8(FLIP) & 1, hex(e.r32(ob.TARGET)))
        if cur[1:] != (last[1:] if last else None):
            rows.append(cur); last = cur
        time.sleep(0.003)
    res['trace'] = rows
    hidden = e.s16(TA) < 0
    frozen = bool(e.r8(ob.oaddr(sw) + 0x14) & 0x80)
    res.update(tele_hidden=hidden, item_frozen=frozen, item_end=st(e, sw))
    log(f'attempt {n}: a1 {res.get("a1")} (sword {ob.oaddr(sw):x}), item at break {res["item_at_break"]}; flip byte at break {P:#x} (parity after flip {(P + 1) & 1}); '
        f'tele hidden {hidden}; item frozen {frozen} {st(e, sw)}')
    for r in rows:
        log('   ', r)
    if hidden and frozen:
        e.shot(f'stuck{n}.png')
        t1 = e.ticks()
        e.wait_ticks(200)
        res['after_200'] = st(e, sw)
        log('   after 200 more ticks:', st(e, sw), 'tick', e.ticks() - t1)
        ob.set_mode(e, 0)
        e.mouse_to(300, 20)
        time.sleep(0.2)
        add_event(e, TID, 3)                   # a gate show (wakes every trigger)
        rows2, last = [], None
        t0 = e.ticks()
        while e.ticks() - t0 < 60:
            cur = (e.ticks() - t0, e.s16(TA), hex(e.r8(TA + 7)), st(e, sw))
            if cur[1:] != (last[1:] if last else None):
                rows2.append(cur); last = cur
            time.sleep(0.003)
        res['after_show'] = rows2
        log('   after a show event:')
        for r in rows2:
            log('   ', r)
    ob.set_mode(e, 0)
    return res


def run(e, log):
    e.set_warp(False)          # game speed, so the per-tick trace after the break is complete
    tele, sw = e.find_obj(TID), e.find_obj(SID)
    out = []
    seen = set()
    for n in range(1, 13):
        r = attempt(e, log, n, tele, sw)
        out.append({k: v for k, v in r.items() if k not in ('trace', 'after_show')})
        if r.get('phase1'):
            seen.add(('stuck' if r.get('item_frozen') and r.get('tele_hidden') else 'sent'))
        if len(seen) == 2 and n >= 4:
            break
        # let any landed sword settle
        e.wait_ticks(30)
    return out
