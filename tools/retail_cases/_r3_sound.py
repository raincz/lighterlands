"""Round-3 sound helpers (Shadoworlds Amiga).

Runner: `python tools/retail_cases/_r3_sound.py CASE.py WORK --slot N [--keep]` is
`sw_amiga_emu.py run` with a workaround: amiga_emu.Emu.launch now stores its own (Shadowlands)
main_bin in state.json, and find_base prefers that over sw_amiga_emu's MAIN_BIN, so a plain
`sw_amiga_emu.py run/boot` never finds the Shadoworlds program ("program never appeared in
memory"). We put the Shadoworlds image back into the state right after launch.

Hooks: `install_hooks(e)` patches 6 bytes at api_ee ($2CCE8, `tst.b $2CCE6`) and at $12DAC in
gun_fire_shot (`move.w (a1),d2; subi.w #$43,d2`) into jmps to stubs in free chip RAM
($6D502..$6E9DE, all zero at boot and on level index 0). Each stub appends a 16-byte record to a
ring buffer, runs the replaced instructions and jumps back (jmp keeps the flags):
  api_ee:  return address, slot word, id word, game tick, frame counter $3C8A2, play count $2CCE4
           before the request (CALLERS maps known return addresses to names);
  shot:    game tick, a0 (shooter record), a1 (new projectile), projectile type, frame counter.
`sfx_log(e)` / `shot_log(e)` return the records added since the last call.
"""
import os, sys, struct, argparse

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(os.path.dirname(HERE))
sys.path.insert(0, os.path.join(ROOT, 'tools'))
sys.path.insert(0, HERE)
import sw_amiga_emu  # noqa: E402

API_EE = 0x2CCE8
PLAYS = 0x2CCE4
TICKS = 0x3ED22
FRAMES = 0x3C8A2

_orig_launch = sw_amiga_emu.SWEmu.launch.__func__


def _launch(cls, *a, **k):
    e = _orig_launch(cls, *a, **k)
    e.st['main_bin'] = sw_amiga_emu.MAIN_BIN
    e.base = None
    e.save()
    return e


sw_amiga_emu.SWEmu.launch = classmethod(_launch)


def free_runs(e, lo=0x1000, hi=0x80000, minlen=0x400):
    d = e.rd(lo, hi - lo)
    out, i = [], 0
    while i < len(d):
        if d[i] == 0:
            j = i
            while j < len(d) and d[j] == 0:
                j += 1
            if j - i >= minlen:
                out.append((lo + i, j - i))
            i = j
        else:
            i += 1
    return out


def _ring_head(buf, n_mask, areg):
    """common stub head: push d0/aN, aN = buf + 16 * (idx++ & mask); idx word at buf-4"""
    idx = buf - 4
    push = {0: '48e78080', 2: '48e78020'}[areg]
    c = bytes.fromhex(push)
    c += struct.pack('>H', 0x207C | (areg << 9)) + struct.pack('>I', buf)   # movea.l #buf,aN
    c += bytes.fromhex('3039') + struct.pack('>I', idx)  # move.w idx,d0
    c += bytes.fromhex('5279') + struct.pack('>I', idx)  # addq.w #1,idx
    c += bytes.fromhex('0240') + struct.pack('>H', n_mask)  # andi.w #mask,d0
    c += bytes.fromhex('e948')                           # lsl.w #4,d0
    c += struct.pack('>H', 0xD0C0 | (areg << 9))         # adda.w d0,aN
    return c


def stub_sfx(buf):
    """api_ee entry: record return address, (slot, id), tick, frame, play count"""
    c = _ring_head(buf, 0xFF, 0)
    c += bytes.fromhex('20ef0008')                       # move.l 8(sp),(a0)+   return address
    c += bytes.fromhex('20ef000c')                       # move.l 12(sp),(a0)+  slot, id
    c += bytes.fromhex('20f9') + struct.pack('>I', TICKS)   # move.l ticks,(a0)+
    c += bytes.fromhex('30f9') + struct.pack('>I', FRAMES)  # move.w frames,(a0)+
    c += bytes.fromhex('30f9') + struct.pack('>I', PLAYS)   # move.w plays,(a0)+
    c += bytes.fromhex('4cdf0101')                       # movem.l (sp)+,d0/a0
    c += bytes.fromhex('4a39') + struct.pack('>I', 0x2CCE6)  # tst.b $2cce6   (replaced)
    c += bytes.fromhex('4ef9') + struct.pack('>I', API_EE + 6)  # jmp $2ccee
    return c


SHOT_AT = 0x12DAC      # in gun_fire_shot: a1 = the new projectile, a0 = the shooter's record


def stub_shot(buf):
    """$12DAC (move.w (a1),d2; subi.w #$43,d2): record tick, a0, a1, projectile type, frame"""
    c = _ring_head(buf, 0x1F, 2)
    c += bytes.fromhex('24f9') + struct.pack('>I', TICKS)   # move.l ticks,(a2)+
    c += bytes.fromhex('24c8')                           # move.l a0,(a2)+
    c += bytes.fromhex('24c9')                           # move.l a1,(a2)+
    c += bytes.fromhex('34d1')                           # move.w (a1),(a2)+
    c += bytes.fromhex('34f9') + struct.pack('>I', FRAMES)  # move.w frames,(a2)+
    c += bytes.fromhex('4cdf0401')                       # movem.l (sp)+,d0/a2
    c += bytes.fromhex('3411') + bytes.fromhex('04420043')  # move.w (a1),d2; subi.w #$43,d2 (replaced)
    c += bytes.fromhex('4ef9') + struct.pack('>I', SHOT_AT + 6)  # jmp $12db2
    return c


STUB_SFX = 0x6D600      # free chip RAM $6D502..$6E9DE (zero at boot and on level index 0)
STUB_SHOT = 0x6E690


def install_hooks(e, log=print, shots=True):
    """api_ee hook (ring of 256 at STUB_SFX+0x80) and, optionally, the gun-shot hook (ring of 32)"""
    e._hooks = {}
    for name, at, stub, mk, orig, n in (('sfx', API_EE, STUB_SFX, stub_sfx, '4a390002cce6', 256),
                                        ('shot', SHOT_AT, STUB_SHOT, stub_shot, '341104420043', 32)):
        if name == 'shot' and not shots:
            continue
        buf = stub + 0x80
        code = mk(buf)
        assert len(code) < 0x7C, (name, len(code))
        assert e.rd(at, 6) == bytes.fromhex(orig), (name, e.rd(at, 6).hex())
        assert e.rd(stub, 0x80 + 16 * n) == b'\0' * (0x80 + 16 * n), f'{name} stub area not free'
        e.wr(stub, code)
        e.wr(at, bytes.fromhex('4ef9') + struct.pack('>I', stub))
        e._hooks[name] = dict(buf=buf, idx=buf - 4, seen=0, n=n, code=code, stub=stub)
        log(f'{name} hook at {stub:#x}, ring {buf:#x} x {n}')


def hooks_intact(e):
    return all(e.rd(h['stub'], len(h['code'])) == h['code'] for h in e._hooks.values())


def _read(e, name):
    h = e._hooks[name]
    n = e.r16(h['idx'])
    out = []
    if (n - h['seen']) & 0xFFFF > h['n']:
        out.append('OVERFLOW')
        h['seen'] = (n - h['n']) & 0xFFFF
    while h['seen'] != n:
        k = h['seen'] % h['n']
        out.append(e.rd(h['buf'] + 16 * k, 16))
        h['seen'] = (h['seen'] + 1) & 0xFFFF
    return out


def sfx_log(e):
    """new api_ee requests: dicts(ret, id, slot, tick, frame, plays_before)"""
    out = []
    for r in _read(e, 'sfx'):
        if r == 'OVERFLOW':
            out.append(r); continue
        ret, slot, id_, tick, fr, pl = struct.unpack('>IHHIHH', r)
        out.append(dict(ret=ret, id=id_, slot=slot, tick=tick, frame=fr, plays=pl))
    return out


def shot_log(e):
    """new gun shots: dicts(tick, shooter (object index), proj (index), type, frame)"""
    out = []
    for r in _read(e, 'shot'):
        if r == 'OVERFLOW':
            out.append(r); continue
        tick, a0, a1, ty, fr = struct.unpack('>IIIhH', r)
        out.append(dict(tick=tick, shooter=(a0 - 0x40FF0) // 0x30, proj=(a1 - 0x40FF0) // 0x30, type=ty, frame=fr))
    return out


CALLERS = {  # return address (jsr api_ee.l site + 6) -> event
    0x2c22: 'text',  # jsr at 0x2c1c
    0x31aa: 'wall',  # jsr at 0x31a4
    0x344e: 'show',  # jsr at 0x3448
    0xf680: 'land',  # jsr at 0xf67a
    0x1222e: 'hit_item',  # jsr at 0x12228
    0x12240: 'hit_bare',  # jsr at 0x1223a
    0x1236e: 'consume',  # jsr at 0x12368
    0x12418: 'consume',  # jsr at 0x12412
    0x125da: 'exit',  # jsr at 0x125d4
    0x131d4: 'gun_tick',  # jsr at 0x131ce
    0x131f6: 'gun_flush',  # jsr at 0x131f0
    0x17624: 'mon_hurt',  # jsr at 0x1761e
    0x17ab0: 'mon_blow',  # jsr at 0x17aaa
    0x17eee: 'mon_death',  # jsr at 0x17ee8
    0x18046: 'tlaser1',  # jsr at 0x18040
    0x19110: 'levelup',  # jsr at 0x1910a
    0x191aa: 'levelup',  # jsr at 0x191a4
}


if __name__ == '__main__':
    ap = argparse.ArgumentParser()
    ap.add_argument('case'); ap.add_argument('work')
    ap.add_argument('--slot', type=int, default=24); ap.add_argument('--keep', action='store_true')
    a = ap.parse_args()
    sw_amiga_emu.run_case(a.case, a.slot, a.work, a.keep)
