"""R1 combat 6 (= R1_combat_4 phase W in a corridor): the monster7's 1-cell strip territory
(x 15, y 10..23) is walled on both sides, with one opening to the west at y 17, so the member can
reach it only through the gap, and a monster walking N/S along the strip moves out of the member's
reach slab. The monster can take the member as a target only once the member stands in the strip."""
import os, sys, importlib
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
_c = importlib.import_module('R1_combat_4')
_c.CORRIDOR = True
_c.ONLY_W = True
WARP = False
level = _c.level
run = _c.run
