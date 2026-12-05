"""Round-4 sound helpers (Shadoworlds Amiga).

Runner: `python tools/retail_cases/_r4_sound.py CASE.py WORK --slot N [--keep] [--wav]` is
`sw_amiga_emu.py run` with _r3_sound's launch workaround (the Shadoworlds program image is put back
into state.json) and, with --wav, FS-UAE's OpenAL mix written to WORK/audio.wav (48 kHz float32
stereo; set before launch, as _party-b.alsoft_env).

Hook: `install(e)` patches api_ee ($2CCE8, `tst.b $2CCE6`) into a jmp to a stub at $6D600 (chip RAM
$6D500..$6E900 stays zero at boot and across transits 11 -> 0 -> 11: R4_sound_0). The stub appends
a 16-byte record per request to a ring of 256 and then either drops the request or runs the
replaced instruction and jumps back:
  return address, slot, id, game tick (low word), play count $2CCE4 before the request,
  api_ee mute $2CCE6, cur_level (low byte), frame counter $3C8A2.
Drop control (for a single-request reference): with CTL_ON set, the first CTL_SKIP `$13` requests
are dropped, the next CTL_N pass, later ones are dropped, all before api_ee runs (they are still
logged: a dropped request leaves the play count unchanged)."""
import os, sys, struct, argparse, array, wave

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import _r3_sound as r3  # noqa: E402  (also patches SWEmu.launch)
import sw_amiga_emu  # noqa: E402

API_EE, PLAYS, MUTE = 0x2CCE8, 0x2CCE4, 0x2CCE6
TICKS, FRAMES, CUR_LEVEL = 0x3ED22, 0x3C8A2, 0x3ED32
MUTE_FRAMES = 0xE14A       # frames counted by the frame irq ($E2CA), cleared by sub_1B0A0
MUTE_ITER = 0x1B09E        # sub_1B0A0's tick counter (iterations of sub_1b0d0)
SCROLL = 0x14E18           # set during the view-scroll animation (sub_14c54)
STUB = 0x6D600
CTL_ON, CTL_N, CTL_SKIP = STUB + 0xF8, STUB + 0xF9, STUB + 0xFA
IDX = STUB + 0xFC
BUF = STUB + 0x100
N = 256


def stub_code():
    c = bytes.fromhex('48e78080')                                    # movem.l d0/a0,-(sp)
    c += bytes.fromhex('207c') + struct.pack('>I', BUF)               # movea.l #BUF,a0
    c += bytes.fromhex('3039') + struct.pack('>I', IDX)               # move.w IDX,d0
    c += bytes.fromhex('5279') + struct.pack('>I', IDX)               # addq.w #1,IDX
    c += bytes.fromhex('024000ff')                                    # andi.w #$ff,d0
    c += bytes.fromhex('e948')                                        # lsl.w #4,d0
    c += bytes.fromhex('d0c0')                                        # adda.w d0,a0
    c += bytes.fromhex('20ef0008')                                    # move.l 8(sp),(a0)+  ret
    c += bytes.fromhex('20ef000c')                                    # move.l 12(sp),(a0)+ slot,id
    c += bytes.fromhex('30f9') + struct.pack('>I', TICKS + 2)         # move.w ticks.lo,(a0)+
    c += bytes.fromhex('30f9') + struct.pack('>I', PLAYS)             # move.w plays,(a0)+
    c += bytes.fromhex('10f9') + struct.pack('>I', MUTE)              # move.b mute,(a0)+
    c += bytes.fromhex('10f9') + struct.pack('>I', CUR_LEVEL + 1)     # move.b level.lo,(a0)+
    c += bytes.fromhex('30f9') + struct.pack('>I', FRAMES)            # move.w frames,(a0)+
    c += bytes.fromhex('4cdf0101')                                    # movem.l (sp)+,d0/a0
    # drop control: labelled assembly, forward byte branches resolved below
    tail = bytes.fromhex('4a39') + struct.pack('>I', MUTE) + bytes.fromhex('4ef9') + struct.pack('>I', API_EE + 6)
    prog = [
        bytes.fromhex('4a39') + struct.pack('>I', CTL_ON),     # tst.b CTL_ON
        ('67', 'normal'),                                      # beq.s normal
        bytes.fromhex('0c6f00130006'),                         # cmpi.w #$13,6(sp)
        ('66', 'normal'),                                      # bne.s normal
        bytes.fromhex('4a39') + struct.pack('>I', CTL_SKIP),   # tst.b CTL_SKIP
        ('67', 'chkn'),                                        # beq.s chkn
        bytes.fromhex('5339') + struct.pack('>I', CTL_SKIP),   # subq.b #1,CTL_SKIP
        ('60', 'drop'),                                        # bra.s drop
        'chkn',
        bytes.fromhex('4a39') + struct.pack('>I', CTL_N),      # tst.b CTL_N
        ('67', 'drop'),                                        # beq.s drop
        bytes.fromhex('5339') + struct.pack('>I', CTL_N),      # subq.b #1,CTL_N
        ('60', 'normal'),                                      # bra.s normal
        'drop',
        bytes.fromhex('4e75'),                                 # rts
        'normal',
    ]
    pos, lab = 0, {}
    for it in prog:
        if isinstance(it, str):
            lab[it] = pos
        else:
            pos += 2 if isinstance(it, tuple) else len(it)
    out, pos = b'', 0
    for it in prog:
        if isinstance(it, str):
            continue
        if isinstance(it, tuple):
            pos += 2
            out += bytes.fromhex(it[0]) + bytes([lab[it[1]] - pos])
        else:
            pos += len(it); out += it
    return c + out + tail


def install(e, log=print):
    code = stub_code()
    assert len(code) < 0xF8, len(code)
    assert e.rd(API_EE, 6) == bytes.fromhex('4a390002cce6'), e.rd(API_EE, 6).hex()
    assert e.rd(STUB, 0x100 + 16 * N) == b'\0' * (0x100 + 16 * N), 'stub area not free'
    e.wr(STUB, code)
    e.wr(API_EE, bytes.fromhex('4ef9') + struct.pack('>I', STUB))
    e._r4 = dict(seen=0, code=code)
    log(f'api_ee hook at {STUB:#x} ({len(code)} bytes), ring {BUF:#x} x {N}')


def intact(e):
    return e.rd(STUB, len(e._r4['code'])) == e._r4['code'] and e.rd(API_EE, 2) == b'\x4e\xf9'


def single_exit(e, n, skip=0):
    """None: every $13 passes; n: the next `skip` $13 requests are dropped, then n pass, then the
    rest are dropped"""
    if n is None:
        e.w8(CTL_ON, 0)
    else:
        e.w8(CTL_N, n); e.w8(CTL_SKIP, skip); e.w8(CTL_ON, 1)


def log_since(e):
    h = e._r4
    n = e.r16(IDX)
    out = []
    if (n - h['seen']) & 0xFFFF > N:
        out.append('OVERFLOW')
        h['seen'] = (n - N) & 0xFFFF
    while h['seen'] != n:
        r = e.rd(BUF + 16 * (h['seen'] % N), 16)
        ret, slot, id_, tick, pl, mu, lv, fr = struct.unpack('>IHHHHBBH', r)
        out.append(dict(ret=ret, ev=r3.CALLERS.get(ret, hex(ret)), id=id_, slot=slot, tick=tick,
                        plays=pl, mute=mu, level=lv, frame=fr))
        h['seen'] = (h['seen'] + 1) & 0xFFFF
    return out


# ---------- audio ----------
def wav_path(e):
    return os.path.join(e.work, 'audio.wav')


def wav_frames(e):
    """number of stereo frames written so far (OpenAL wave writer: 44-byte header? use the data size)"""
    p = wav_path(e)
    if not os.path.exists(p):
        return None
    return max(0, (os.path.getsize(p) - 44) // 8)


def read_wav(path, start=0, end=None):
    """float32 stereo -> (left, right) arrays from frame start to end"""
    with open(path, 'rb') as f:
        hdr = f.read(12)
        assert hdr[:4] == b'RIFF' and hdr[8:12] == b'WAVE'
        fmt = None
        while True:
            h = f.read(8)
            if len(h) < 8:
                raise ValueError('no data chunk')
            cid, size = h[:4], struct.unpack('<I', h[4:])[0]
            if cid == b'fmt ':
                fmt = f.read(size)
            elif cid == b'data':
                off = f.tell()
                break
            else:
                f.seek(size, 1)
        tag, ch, rate, _, align, bits = struct.unpack('<HHIIHH', fmt[:16])
        f.seek(off + start * align)
        n = (end - start) if end is not None else -1
        raw = f.read(n * align if n >= 0 else -1)
    if bits == 32 and tag in (3, 0xFFFE):
        a = array.array('f'); a.frombytes(raw[:len(raw) // 4 * 4])
        scale = 1.0
    else:
        a = array.array('h'); a.frombytes(raw[:len(raw) // 2 * 2])
        scale = 1 / 32768
    left = [a[i] * scale for i in range(0, len(a) - 1, ch)]
    right = [a[i + 1] * scale for i in range(0, len(a) - 1, ch)] if ch > 1 else left
    return left, right, rate


def bursts(left, right, rate, thr=0.004, gap=0.03):
    """sound bursts: (start_s, end_s, peak_L, peak_R, rms_L, rms_R)"""
    out = []
    g = int(gap * rate)
    cur = None
    quiet = 0
    for i, (l, r) in enumerate(zip(left, right)):
        loud = abs(l) > thr or abs(r) > thr
        if loud:
            if cur is None:
                cur = [i, i]
            cur[1] = i
            quiet = 0
        elif cur is not None:
            quiet += 1
            if quiet > g:
                out.append(tuple(cur)); cur = None
    if cur:
        out.append(tuple(cur))
    res = []
    for a, b in out:
        L, R = left[a:b + 1], right[a:b + 1]
        n = len(L)
        res.append(dict(t0=round(a / rate, 4), t1=round(b / rate, 4), dur=round((b - a) / rate, 4),
                        peakL=round(max(abs(x) for x in L), 4), peakR=round(max(abs(x) for x in R), 4),
                        rmsL=round((sum(x * x for x in L) / n) ** .5, 5),
                        rmsR=round((sum(x * x for x in R) / n) ** .5, 5)))
    return res


if __name__ == '__main__':
    ap = argparse.ArgumentParser()
    ap.add_argument('case'); ap.add_argument('work')
    ap.add_argument('--slot', type=int, default=22); ap.add_argument('--keep', action='store_true')
    ap.add_argument('--wav', action='store_true')
    a = ap.parse_args()
    if a.wav:
        w = os.path.abspath(a.work)
        os.makedirs(w, exist_ok=True)
        conf = os.path.join(w, 'alsoft.conf')
        open(conf, 'w').write(f'[general]\ndrivers=wave\n[wave]\nfile={os.path.join(w, "audio.wav")}\n')
        os.environ['ALSOFT_CONF'] = conf
        os.environ['ALSOFT_DRIVERS'] = 'wave'
    sw_amiga_emu.run_case(a.case, a.slot, a.work, a.keep)
