"""C2 with a small (0x40) creature: monster7 instead of monster4 (0x80), same four set-ups.
The reach-gap reasoning in combat.md predicts sidesteps/air swings mainly for 0x40 creatures."""
import os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import C2
from _combat import MONSTER7

C2.TPL, C2.TYPE = MONSTER7, 37
level, run = C2.level, C2.run
