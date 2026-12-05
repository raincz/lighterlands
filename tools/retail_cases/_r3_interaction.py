"""Helpers for the R3_interaction cases (interaction.md open list, round 3).

load(name, file): import a hyphenated / case module from tools/retail_cases.
Enqueue counter: cmd_enqueue ($138CE) starts with 'tst.b dat_13490; bne.b rts' (6+2 bytes). The
counter patch replaces the tst.b with 'addq.w #1,$ABE6.l' (52 79 0000 ABE6): the word at $ABE6 lies in
ui_click_sound_dead, code with no reference, so it is free. After the addq the counter is non-zero, so
the bne returns at once: every call is counted and NO command is queued (the leader stays idle, so the
UI state the handler sees does not change). unpatch() restores the original bytes.
"""
import os, importlib.util
HERE = os.path.dirname(os.path.abspath(__file__))

ENQ = 0x138CE
ORIG = bytes.fromhex('4a3900013490')
PATCH = bytes.fromhex('52790000abe6')
COUNTER = 0xABE6
CURSOR_MODE = 0xDE0C
TARGET = 0xB19A


def load(name, fn):
    s = importlib.util.spec_from_file_location(name, os.path.join(HERE, fn))
    m = importlib.util.module_from_spec(s); s.loader.exec_module(m)
    return m


def patch_count(e):
    assert e.rd(ENQ, 6) in (ORIG, PATCH), e.rd(ENQ, 6).hex()
    e.w16(COUNTER, 0)
    e.wr(ENQ, PATCH)


def unpatch(e):
    e.wr(ENQ, ORIG)


def count(e):
    return e.r16(COUNTER)


def reset(e):
    e.w16(COUNTER, 0)
