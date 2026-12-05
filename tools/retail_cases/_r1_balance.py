"""Helpers for the R1 balance checks (R1_balance_*.py): an in-RAM counter stub for the weapon-wear
roll, and party/monster field snapshots.

Wear stub: the 8 bytes at $107A2 (bsr rng_lfsr; andi.w #3,d0) are replaced by `jsr STUB.l; nop`.
The stub (in the unused 68000 user-vector area, $200) counts, before the rng step:
  +0xF8  previous rng step carried (state bit 0 == 0)
  +0xFC  this step will carry (state bit 31 == 1)
and after it: +0xF0 calls, +0xF4 results with (d0 & 3) == 0 (= wear). The flags of the final
`tst.w d0` drive the original `bne` at $107AA, so the game's behaviour is unchanged."""
import struct

STUB = 0x200
CNT = 0x2F0          # calls, zeros, prev-carry, carry-now (longs)
RNG_STATE = 0x35376
WEAR_AT = 0x107A2
ORIG = bytes.fromhex('61007e8a02400003')

STUB_CODE = bytes.fromhex(
    '203900035376'      # move.l rng_state,d0
    '08000000'          # btst #0,d0
    '6604'              # bne.s +4
    '52b802f8'          # addq.l #1,$2F8.w
    '4a80'              # tst.l d0
    '6a04'              # bpl.s +4
    '52b802fc'          # addq.l #1,$2FC.w
    '4eb90001862e'      # jsr rng_lfsr
    '02400003'          # andi.w #3,d0
    '52b802f0'          # addq.l #1,$2F0.w
    '4a40'              # tst.w d0
    '6604'              # bne.s +4
    '52b802f4'          # addq.l #1,$2F4.w
    '4a40'              # tst.w d0
    '4e75')             # rts


def install_wear_counter(e, log=print):
    before = e.rd(STUB, 0x100)
    log('user-vector area $200..$2FF before patch nonzero bytes:', sum(1 for b in before if b))
    assert e.rd(WEAR_AT, 8) == ORIG, e.rd(WEAR_AT, 8).hex()
    e.wr(CNT, bytes(16))
    e.wr(STUB, STUB_CODE)
    e.wr(WEAR_AT, bytes.fromhex('4eb9') + struct.pack('>I', STUB) + bytes.fromhex('4e71'))


def wear_counts(e):
    return dict(zip(('calls', 'wear', 'prev_carry', 'carry_now'), struct.unpack('>4I', e.rd(CNT, 16))))


def remove_wear_counter(e):
    e.wr(WEAR_AT, ORIG)
