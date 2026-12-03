#!/usr/bin/env python3
"""Tiny 68000 disassembler wrapper: dis68k.py FILE OFFSET LENGTH [VADDR]"""
import sys, capstone
f, off, ln = sys.argv[1], int(sys.argv[2], 0), int(sys.argv[3], 0)
va = int(sys.argv[4], 0) if len(sys.argv) > 4 else off
data = open(f, 'rb').read()[off:off+ln]
md = capstone.Cs(capstone.CS_ARCH_M68K, capstone.CS_MODE_BIG_ENDIAN | capstone.CS_MODE_M68K_000)
md.skipdata = True
for i in md.disasm(data, va):
    print(f"{i.address:08x}: {i.bytes.hex():20} {i.mnemonic:8} {i.op_str}")
