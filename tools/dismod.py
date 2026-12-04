#!/usr/bin/env python3
"""Disassemble the code part of a type module (Amiga .obj), labelling handler entry points.
usage: dismod.py MODULE.obj"""
import sys, struct, capstone
d = open(sys.argv[1], 'rb').read()
W = lambda o: struct.unpack('>H', d[o:o+2])[0]
S = lambda o: struct.unpack('>h', d[o:o+2])[0]
hdr = W(0x0a)
ents = {}
if W(0x02): ents[W(0x02)] = 'AI(+02)'
if S(0x04) < 0: ents[-S(0x04)] = 'ICON(+04)'
if W(0x06): ents[W(0x06)] = 'INIT(+06)'
if W(0x0c): ents[W(0x0c)] = 'TICK(+0C)'
# code starts after frame table: find smallest entry
start = min(ents) if ents else hdr
print('# header', ' '.join(f'{W(o):04x}' for o in range(0, 0x44, 2)))
print('# entries', {hex(k): v for k, v in ents.items()}, 'pixels at', hex(hdr))
md = capstone.Cs(capstone.CS_ARCH_M68K, capstone.CS_MODE_BIG_ENDIAN | capstone.CS_MODE_M68K_000)
md.skipdata = True
for i in md.disasm(d[start:hdr], start):
    if i.address in ents: print(f'\n{ents[i.address]}:')
    print(f'  {i.address:04x}: {i.mnemonic:8} {i.op_str}')
