"""R4-monsters 2: do light-bound monsters other than rats drift into the lit part of a partly lit box
and stay there? (census: R4_monsters_1)
Retail level R4_LEVEL installed as level 1 (testmap.Level.from_retail), party at R4_START (default
(5,5)), outside the tracked boxes. Every other monster is hidden (and parked at (2,2)), so only the
tracked ones (R4_IDS, hex, comma separated) move; they keep their retail records and initial state.
R4_SEED pokes another LFSR state ($35376). Polled every 10 game ticks for R4_T ticks (stops
R4_AFTER ticks after every tracked monster has been lit, if R4_EARLY=1)."""
import os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from testmap import Level
from _r4_monsters import hide_others, LightTrack

LEVEL = int(os.environ.get('R4_LEVEL', 10))
IDS = [int(v, 16) for v in os.environ.get('R4_IDS', '2c7a,2c7b,2c7c').split(',')]
TICKS = int(os.environ.get('R4_T', 30000))
AFTER = int(os.environ.get('R4_AFTER', 4000))
START = tuple(int(v) for v in os.environ.get('R4_START', '5,5').split(','))


def level():
    lv = Level.from_retail(LEVEL)
    lv.start = START
    return lv


def run(e, log):
    seed = os.environ.get('R4_SEED')
    if seed:
        e.w32(0x35376, int(seed, 16))
    hidden, parked = hide_others(e, set(IDS))
    log(f'level {LEVEL} hid {len(hidden)}, parked {len(parked)}; seed {seed}; tracking {[hex(i) for i in IDS]}')
    e.wait_ticks(3)
    tr = LightTrack(e, log, IDS)
    while True:
        t = tr.poll()
        if t >= TICKS:
            break
        fl = [s['first_lit'] for s in tr.st.values()]
        if os.environ.get('R4_EARLY', '1') == '1' and all(v is not None for v in fl) and t > max(fl) + AFTER:
            break
        e.wait_ticks(10)
    out = tr.summary()
    out['ticks'] = t
    for k, v in out.items():
        log(k, v)
    return out
