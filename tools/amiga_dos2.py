#!/usr/bin/env python3
"""List/extract Shadowlands Amiga data disk ('DOS2' file table).
usage: amiga_dos2.py DISK.adf [OUTDIR]"""
import struct, sys, os

def entries(d):
    assert d[:4] == b'DOS2', d[:4]
    end = struct.unpack('>H', d[12:14])[0]
    for off in range(0x10, end, 20):
        name = d[off:off+12].decode('latin1').strip()
        a, size = struct.unpack('>II', d[off+12:off+20])
        yield name, a >> 24, a & 0xffffff, size

if __name__ == '__main__':
    d = open(sys.argv[1], 'rb').read()
    out = sys.argv[2] if len(sys.argv) > 2 else None
    for name, flags, blk, size in entries(d):
        print(f'{name:14} flags={flags:02x} blk={blk:4} size={size}')
        if out:
            os.makedirs(out, exist_ok=True)
            open(os.path.join(out, name), 'wb').write(d[blk*512:blk*512+size])
