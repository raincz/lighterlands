#!/usr/bin/env python3
"""Minimal FAT12 (Atari ST / DOS floppy) lister/extractor.
usage: fat12.py IMAGE [OUTDIR]   (geometry can be overridden: --spt N --sides N)"""
import struct, sys, os

def bpb(d):
    bps, spc, res, nfat, nroot, tot, media, spf, spt, sides = struct.unpack('<HBHBHHBHHH', d[11:28])
    return dict(bps=bps, spc=spc, res=res, nfat=nfat, nroot=nroot, tot=tot, media=media, spf=spf, spt=spt, sides=sides)

def walk(d, b, out=None):
    bps = b['bps'] or 512
    fat_off = b['res'] * bps
    fat = d[fat_off:fat_off + b['spf'] * bps]
    def nxt(c):
        v = struct.unpack('<H', fat[c*3//2:c*3//2+2])[0]
        return (v >> 4) if c & 1 else (v & 0xfff)
    root_off = (b['res'] + b['nfat'] * b['spf']) * bps
    data_off = root_off + b['nroot'] * 32
    csz = b['spc'] * bps
    def chain(c):
        seen = set()
        while 2 <= c < 0xff0 and c not in seen:
            seen.add(c); yield c; c = nxt(c)
    def read(c, size=None):
        buf = b''.join(d[data_off+(x-2)*csz:data_off+(x-1)*csz] for x in chain(c))
        return buf if size is None else buf[:size]
    def ls(entries, path):
        for i in range(0, len(entries), 32):
            e = entries[i:i+32]
            if e[0] == 0: break
            if e[0] == 0xe5 or e[11] & 0x08: continue
            name = e[:8].decode('latin1').rstrip(); ext = e[8:11].decode('latin1').rstrip()
            fn = name + ('.' + ext if ext else '')
            if fn in ('.', '..'): continue
            attr, clus, size = e[11], struct.unpack('<H', e[26:28])[0], struct.unpack('<I', e[28:32])[0]
            p = f'{path}/{fn}'
            if attr & 0x10:
                print(f'{"<DIR>":>8}  clus={clus:4}  {p}')
                ls(read(clus), p)
            else:
                data = read(clus, size)
                flag = '' if len(data) == size else f'  !! short: got {len(data)}'
                print(f'{size:8}  clus={clus:4}  {p}{flag}')
                if out:
                    os.makedirs(os.path.dirname(out + p), exist_ok=True)
                    open(out + p, 'wb').write(data)
    ls(d[root_off:root_off + b['nroot']*32], '')

if __name__ == '__main__':
    a = sys.argv[1:]
    d = open(a[0], 'rb').read()
    b = bpb(d); print(b)
    walk(d, b, a[1] if len(a) > 1 else None)
