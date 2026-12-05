"""R1-8: R1-1 (the party standing in file 05's corridor at (27.5, 19.5), no HP held) run for 12000
ticks instead of 3000, to see whether the roaming monster6 10914 (seen arriving at t+2900 in R1-1)
reaches and hurts the party."""
import R1_shadoworlds_mechanics_1 as c1


def run(e, log):
    c1.N_TICKS = 12000
    return c1.run(e, log)
