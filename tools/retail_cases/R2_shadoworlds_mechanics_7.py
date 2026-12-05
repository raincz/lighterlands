"""R2-7: R2-5 on file 03 only (index 2 at (5.5, 35.5)). In R2-5 the party, HP held at 999 by a 50 ms
poll while the monsters converged in warp, was killed there ("YOU HAVE FAILED IN YOUR QUEST" at tick
2240) before the first measurement; the converge now runs at real speed with a 10 ms poll."""
import R2_shadoworlds_mechanics_5 as c5


def run(e, log):
    c5.SPOTS = [(2, 5.5, 35.5)]
    return c5.run(e, log)
