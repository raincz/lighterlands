#!/usr/bin/env python3
"""Shadowlands .huf (wallsc/floorsc) Huffman archive decoder — transcribed from Amiga main @ $2F82.
Layout:
  u16 count
  count x { u32 pos ; u32 size }      pos = (byte_offset << 4) | first_bit (MSB-first, words)
  u16 root_rel  ; u16 tree_bytes     tree base = header+count*8+4; root = base-2+root_rel
  tree: nodes are 2 words [child_if_1, child_if_0]; >=0 -> node at base+value, <0 -> leaf (low byte)
"""
import struct, sys

def entries(d):
    n = struct.unpack('>H', d[:2])[0]
    return [struct.unpack('>II', d[2+8*i:10+8*i]) for i in range(n)]

def decode(d, idx):
    n = struct.unpack('>H', d[:2])[0]
    hdr = 2 + 8*n
    base = hdr + 2
    root = hdr + struct.unpack('>H', d[hdr:hdr+2])[0]
    pos, size = entries(d)[idx]
    bit = (pos >> 4) * 8 + (pos & 15)
    out = bytearray()
    node = root
    w = lambda o: struct.unpack('>h', d[o:o+2])[0]
    while len(out) < size:
        b = (d[bit >> 3] >> (7 - (bit & 7))) & 1; bit += 1
        v = w(node) if b else w(node + 2)
        if v < 0:
            out.append(v & 0xff); node = root
        else:
            node = base + v
    return bytes(out)

if __name__ == '__main__':
    d = open(sys.argv[1], 'rb').read()
    for i, (p, s) in enumerate(entries(d)):
        print(i, hex(p), s, len(decode(d, i)))
