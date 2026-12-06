# Compression formats

Two off-the-shelf crunchers are used. Both decode **backwards**, from the end of the stream towards the start of the output. Both decoders have been verified byte-exact against independent references.

| Extension | Cruncher | Where |
|---|---|---|
| `.CRU` `.CAL` `.CRL` (DOS) | Pack-Ice, old `Ice!` variant | DOS only |
| `.pak` / `.PAK` | ByteKiller (Amiga) | Amiga and DOS (`sprites.pak` is a container, see below) |
| `.huf` | Huffman (see below; levels.md) | both, byte-identical |

Reference implementations: `tools/unice.py`, `tools/unbk.py`, `tools/unhuf.py`.

## Pack-Ice (`Ice!`)

```
+0  'Ice!'
+4  u32 BE  packed length, including this 12-byte header (the file may carry trailing 0x1A padding: TITLE.CRU)
+8  u32 BE  unpacked length
... bitstream, consumed from offset packed_len backwards
```

This is the pre-2.4 variant. It differs from the commonly documented Pack-Ice 2.4 (`ICE!`) in three ways:
- **32-bit bit buffer.** Read as big-endian longs from the end. The refill does `addx`, so the top bit of the new long comes out immediately and the old carry becomes the sentinel. 2.4 uses an 8-bit buffer.
- **Offset biases are all one higher than 2.4:**
  - 2-byte match: 6 bits + 0, or 9 bits + 0x40
  - longer matches: 8 bits + 0x20 / 5 bits + 0 / 12 bits + 0x120
  - No negative-offset correction is needed.
- The literal-run and length tables are the same as 2.4.

End-of-stream: after every match the decoder returns to the literal flag first, exactly like the 68k routine, and only then tests for the end. The bit read after decoding finishes is the **picture flag**. When it is set, the last 32000 bytes go through the ST bitplane un-transposition (groups of 4 words). `TITLE.CRU` uses it.

Verified:
- `TITLE.CRU` == Amiga disk 1 blocks 44–106 (title picture)
- `GRA/PFACES.CRU` == Amiga `faces.dat`

## ByteKiller (`.pak`)

```
+0        u32 BE  packed length (whole file, header included; the file on disk may be longer, e.g. map slots)
...       bitstream
plen-12   u32     initial bit buffer
plen-8    u32     checksum: XOR of all longs consumed, must end at 0
plen-4    u32     unpacked length
```

The bit buffer is consumed LSB-first. On refill, `roxr` with X=1 inserts the sentinel. Commands, written as a bit sequence:

| Bits | Meaning |
|---|---|
| `0 0` + 3 bits n | n+1 literal bytes (8 bits each) |
| `0 1` + 8 bits off | copy 2 bytes from +off |
| `1 00` + 9 bits off | copy 3 bytes |
| `1 01` + 10 bits off | copy 4 bytes |
| `1 10` + 8 bits n + 12 bits off | copy n+1 bytes |
| `1 11` + 8 bits n | n+9 literal bytes |

The output is written backwards. A copy reads from `out[pos + off]`, which has already been written.

Verified: all 14 `mmapNNN.pak` decode with checksum 0. Their output is identical to the DOS `MMAPNNN.CRU` decoded with Pack-Ice (VF map 7 excepted, see `sources.md`). `CHARGEN.PAK` and `INVENT3.PAK` decode to 32000-byte ST screens.
