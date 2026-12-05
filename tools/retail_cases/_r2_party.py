"""Helpers for the round-2 party.md checks (R2_party_*): re-exports the round-1 helpers
(_r1_party: portraits, member/party state) and adds a few addresses."""
import os, importlib.util

_s = importlib.util.spec_from_file_location('r1', os.path.join(os.path.dirname(os.path.abspath(__file__)), '_r1_party.py'))
r1 = importlib.util.module_from_spec(_s); _s.loader.exec_module(r1)

SCROLL = 0x12898            # view scroll step counter (6..0)
VIEW_ORIGIN = 0x18446       # long: map-flag pointer at the view origin
FRAMES_C5A4 = 0xC5A4        # word, ++ per frame irq (reset during a scroll)
FLIP_FRAMES = 0x32F9E       # word, ++ per frame irq, cleared by frame_flip
FLIPS = 0x3537A             # long, ++ per frame_flip call
SFX_FRAMES_SINCE = 0x283F0  # word, ++ per frame irq, cleared by sfx_request
CMDQ = 0x33960


def bones_of(e, member):
    """object index of the bones whose +0x29 is member (party_make_bones), or None"""
    for i in range(4, e.nobj()):
        a = e.obj_addr(i)
        if e.s16(a) == 12 and e.r8(a + 0x29) == member:
            return i
    return None


def cmdq(e):
    """the six command-queue entries as (cmd, member, x, y) words"""
    out = []
    for k in range(6):
        a = CMDQ + 16 * k
        out.append((e.s16(a), e.r16(a + 2), e.r16(a + 4), e.r16(a + 6)))
    return out
