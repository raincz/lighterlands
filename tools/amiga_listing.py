#!/usr/bin/env python3
"""Annotated listing of a raw Amiga program image (e.g. the Shadowlands main program).

usage: amiga_listing.py MAIN.bin OUTDIR [--base 0x1000] [--symbols FILE] [--entry ADDR ...]

Recursive-descent disassembly from the entry points (default: base), following branches and
calls; absolute immediates/lea/pea that point at unvisited addresses inside the image are tried as
code too (vector installs such as `move.l #handler,$6e(a6)`), but only when they decode cleanly.
Everything not reached as code is shown as data (hex + ASCII).

Writes to OUTDIR:
  listing.asm   the whole image, labelled; symbol names from --symbols and xref comments
  xrefs.txt     every referenced address -> list of referencing instruction addresses (with kind)
  subs.txt      call targets (jsr/bsr) with caller count
Symbol file format: one per line `ADDR  name  [comment]`; '#' starts a comment line.
A comment starting with [data] marks a data address (never tried as code); other symbols are tried as code entries.
"""
import sys, re, argparse, collections
import capstone
from capstone import m68k

ap = argparse.ArgumentParser()
ap.add_argument('image'); ap.add_argument('outdir')
ap.add_argument('--base', type=lambda s: int(s, 0), default=0x1000)
ap.add_argument('--symbols')
ap.add_argument('--entry', type=lambda s: int(s, 0), nargs='*', default=[])
ap.add_argument('--api', type=lambda s: int(s, 0), help='engine API block (long pointer table, a6); its code pointers become entries named api_<off>')
ap.add_argument('--api-len', type=lambda s: int(s, 0), default=0x200)
a = ap.parse_args()

data = open(a.image, 'rb').read()
BASE, END = a.base, a.base + len(data)
inimg = lambda x: BASE <= x < END and x % 2 == 0

syms, symcmt, symdata = {}, {}, {}
if a.symbols:
    for ln in open(a.symbols):
        ln = ln.strip()
        if not ln or ln.startswith('#'): continue
        p = ln.split(None, 2)
        ad = int(p[0].lstrip('$'), 16)
        syms[ad] = p[1]
        symdata[ad] = len(p) > 2 and p[2].startswith('[data]')
        if len(p) > 2: symcmt[ad] = p[2]

api = {}   # block offset -> target
if a.api:
    import struct
    for o in range(0, a.api_len, 2):
        q = a.api - BASE + o
        v = struct.unpack('>I', data[q:q + 4])[0]
        if BASE <= v < END and v % 2 == 0 and v >= 0x1100:
            api[o] = v
            a.entry.append(v)
            if v not in syms: syms[v] = f'api_{o:x}'
            symcmt[v] = (symcmt.get(v, '') + f' [api {o:#x}(a6)]').strip()

md = capstone.Cs(capstone.CS_ARCH_M68K, capstone.CS_MODE_BIG_ENDIAN | capstone.CS_MODE_M68K_000)
md.detail = True

insns = {}            # addr -> insn
xrefs = collections.defaultdict(list)   # target -> [(src, kind)]
calls = collections.Counter()
STOP = {'rts', 'rte', 'rtr', 'jmp', 'bra', 'illegal'}
BR = re.compile(r'^(b[a-z]{2}|bra|bsr|db[a-z]{1,2}|jsr|jmp)(\.[bwsl])?$')
ABS = re.compile(r'\$([0-9a-f]+)(?:\.[wl])?')

BTST_PC = re.compile(r'^(#\$[0-9a-f]+, (?:-?\$)?)([0-9a-f]+)(\(pc.*)$')

def ops_of(i):
    """operand string, corrected: capstone resolves d(PC) against the opcode word + 2, but in
    'btst #n,d(pc)' the displacement follows the immediate word, so the target is 2 higher"""
    o = i.op_str
    if i.mnemonic.startswith('btst'):
        m = BTST_PC.match(o)
        if m:
            o = f'{m.group(1)}{int(m.group(2), 16) + 2:x}{m.group(3)}'
    return o

def decode(addr):
    off = addr - BASE
    for i in md.disasm(data[off:off + 10], addr, count=1):
        return i
    return None

def targets(i):
    """(flow targets, data refs) of an instruction."""
    mn = i.mnemonic.split('.')[0]
    flow, refs = [], []
    ops = ops_of(i)
    if BR.match(i.mnemonic) or mn in ('bra', 'bsr', 'jsr', 'jmp'):
        # last operand is the destination for b/db; for jsr/jmp absolute only
        m = re.search(r'\$([0-9a-f]+)(?:\.[wl])?$', ops)
        if m and '(' not in ops.split(',')[-1]:
            flow.append(int(m.group(1), 16))
        elif m and '(pc' in ops:
            pass
        return flow, refs
    for m in ABS.finditer(ops):
        v = int(m.group(1), 16)
        refs.append(v)
    return flow, refs

def kind_of(i):
    mn = i.mnemonic.split('.')[0]
    if mn in ('jsr', 'bsr'): return 'call'
    if mn in ('jmp', 'bra') or mn.startswith('b') or mn.startswith('db'): return 'jump'
    if mn in ('lea', 'pea'): return 'addr'
    if ops_of(i).startswith('#'): return 'imm'
    return 'mem'

work = collections.deque([BASE] + a.entry)
tentative = set()
def run(queue, strict):
    """Follow code from queue; in strict mode abandon a path on any undecodable instruction."""
    while queue:
        pc = queue.popleft()
        path = []
        while inimg(pc) and pc not in insns:
            i = decode(pc)
            if i is None:
                break
            path.append(i)
            insns[pc] = i
            fl, _ = targets(i)
            mn = i.mnemonic.split('.')[0]
            for t in fl:
                if inimg(t): queue.append(t)
            if mn in STOP: break
            pc += i.size
run(work, False)

# second pass: absolute immediates / lea targets that look like code entry points
changed_once = []
changed = True
while changed:
    changed = False
    cands = []
    for ad, i in list(insns.items()):
        _, refs = targets(i)
        mn = i.mnemonic.split('.')[0]
        if mn in ('lea', 'pea') or ops_of(i).startswith('#$'):
            for v in refs:
                if inimg(v) and v not in insns:
                    cands.append(v)
    if not changed_once:
        cands += [v for v in syms if inimg(v) and not symdata.get(v)]
        changed_once.append(1)
    for v in cands:
        # accept only if it decodes to >= 3 instructions without hitting garbage, ends cleanly
        pc, n, ok = v, 0, False
        while n < 64 and inimg(pc):
            if pc in insns: ok = n >= 1; break
            i = decode(pc)
            if i is None or i.bytes[:2] == b'\0\0' or i.mnemonic.startswith('dc'): break
            n += 1
            if i.mnemonic.split('.')[0] in STOP: ok = n >= 2; break
            pc += i.size
        if ok and v not in insns:
            run(collections.deque([v]), True); changed = True

for ad, i in insns.items():
    fl, refs = targets(i)
    k = kind_of(i)
    for t in fl:
        xrefs[t].append((ad, k))
        if k == 'call': calls[t] += 1
    for v in refs:
        if v >= 0x100: xrefs[v].append((ad, k))

labels = {}
for t in xrefs:
    if t in syms: labels[t] = syms[t]
    elif t in calls: labels[t] = f'sub_{t:x}'
    elif t in insns: labels[t] = f'loc_{t:x}'
    else: labels[t] = f'dat_{t:x}'
for s in syms: labels[s] = syms[s]

def fmt_ops(ops):
    if api:
        ops = re.sub(r'\$([0-9a-f]+)\(a6\)', lambda m: m.group(0) + (f'{{api? {labels.get(api[int(m.group(1),16)], hex(api[int(m.group(1),16)]))}}}' if int(m.group(1),16) in api else ''), ops)
    def rep(m):
        v = int(m.group(1), 16)
        return labels[v] if v in labels and (inimg(v) or v in syms) else m.group(0)
    return ABS.sub(rep, ops)

import os
os.makedirs(a.outdir, exist_ok=True)
with open(os.path.join(a.outdir, 'listing.asm'), 'w') as out:
    out.write(f'; {a.image}: base ${BASE:x}, {len(data)} bytes, {len(insns)} instructions decoded\n')
    pc = BASE
    while pc < END:
        if pc in labels:
            src = xrefs.get(pc, [])
            cs = ', '.join(f'{s:x}{k[0]}' for s, k in src[:12]) + (f' +{len(src)-12}' if len(src) > 12 else '')
            out.write(f'\n{labels[pc]}:' + (f'    ; {symcmt[pc]}' if pc in symcmt else '') + (f'    ; xref {cs}' if cs else '') + '\n')
        if pc in insns:
            i = insns[pc]
            out.write(f'  {pc:06x}: {i.bytes.hex():20} {i.mnemonic:8} {fmt_ops(ops_of(i))}\n')
            pc += i.size
        else:
            n = 2
            while n < 16 and pc + n < END and (pc + n) not in insns and (pc + n) not in labels:
                n += 2
            b = data[pc - BASE:pc - BASE + n]
            asc = ''.join(chr(c) if 32 <= c < 127 else '.' for c in b)
            out.write(f'  {pc:06x}: {b.hex(" ", 2):40} dc  |{asc}|\n')
            pc += n

with open(os.path.join(a.outdir, 'xrefs.txt'), 'w') as out:
    for t in sorted(xrefs):
        out.write(f'{t:06x} {labels.get(t, "")}: ' + ' '.join(f'{s:x}:{k}' for s, k in sorted(set(xrefs[t]))) + '\n')
with open(os.path.join(a.outdir, 'subs.txt'), 'w') as out:
    for t, n in sorted(calls.items()):
        out.write(f'{t:06x} {labels[t]} callers={n}\n')
print(f'{len(insns)} insns, {len(calls)} subs, {len(xrefs)} xref targets', file=sys.stderr)
