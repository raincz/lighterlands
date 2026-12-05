"""O4 variant: the other plate, 11321 at (25.5,10.5) -> teleporter 11336 (key 11350, code 8).
Same procedure as O4.py (three members, then the fourth). No pokes."""
import importlib.util, os
_s = importlib.util.spec_from_file_location('o4', os.path.join(os.path.dirname(os.path.abspath(__file__)), 'O4.py'))
O4 = importlib.util.module_from_spec(_s); _s.loader.exec_module(O4)
O4.SPOTS[:] = [(25.25, 10.25), (25.75, 10.25), (25.25, 10.75), (25.75, 10.75)]
O4.WATCH['plate'] = 11321


def level():
    lv, _ = O4.OA.exit_level(10, (25.5, 12.5), start=(4, 5))
    return lv


run = O4.run
