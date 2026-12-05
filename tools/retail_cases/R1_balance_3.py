"""R1_balance_3: bite cadence of the slower retail rats (5 of 22 trat records have AI period 2).
Same as R1_balance_2 with the rat's +0x10 poked to 2; phase B (FORCE 0, HP 200) only, 900 ticks."""
import os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from testmap import Level, retail_record
import importlib
b2 = importlib.import_module('R1_balance_2')

WARP = False


def level():
    lv = Level()
    lv.room(8, 10, 26, 24)
    lv.start = (12, 17)
    lv.add(retail_record('trat', nth=1), 15.5, 17.5, x26=0x7F02, x10=(2, 1))
    return lv


def run(e, log):
    ri = e.find_obj(0x7F02)
    log('rat period', e.r8(e.obj_addr(ri) + 0x10))
    for n in range(4):
        e.w8(e.ctrl(n) + 0x52, 0)
        e.w16(e.obj_addr(n) + 0x20, 200)
    return {'B': b2.phase(e, log, ri, 900, 'B')}
