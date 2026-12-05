"""R1-sound 1: a third effect requested while the first is still playing on its channel pair.

Three visible floor plates (retail plate 10293) in a row; the leader (footsteps off) steps on each:
  A  (14.5,20.5): x22 -> gate delay 0 show food A1, x24 -> gate delay 0 show food A2
       plate $0C (sample 12, period 700, 0.22 s) on pair X, then two shows $15 (sample 13, period
       1100, 0.47 s) in one tick: the first on the other pair Y, the second back on X while the
       plate sample still plays.
  B  (18.5,20.5): x22 -> show food B1 only (reference: plate + one show, as P18 plate C).
  C  (22.5,20.5): as A (repeat).
Logged per request (from _r1_sound.watch): tick, frames since the previous request, played (count
delta), wav size. FS-UAE's mix goes to WORK/audio.wav (48 kHz float stereo); samples 12 and 13 are
saved as s12.raw / s13.raw for the model fit (analysis in R1_sound_1_ana.py)."""
import os, sys, time
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from testmap import Level, retail_record, cell
import _r1_sound as rs

WARP = True
PL = {'A': (14.5, 0x7C01, 2), 'B': (18.5, 0x7C02, 1), 'C': (22.5, 0x7C03, 2)}


def level():
    rs.wav_env()
    lv = Level()
    lv.room(6, 4, 40, 30)
    lv.start = (20, 24)
    plate = retail_record(id=10293)
    food = retail_record('tfood')
    for k, (x, pid, n) in PL.items():
        outs = []
        for j in range(n):
            fid = pid + 0x10 * (j + 1)
            outs.append(lv.gate([(pid, 0)], fid, 3, delay=0))
            lv.add(food, x + 0.25 * j, 12.5, x00=0xFFE4, x14=(0, 1), x26=fid)
        lv.add(plate, x, 20.5, x26=pid, x22=outs[0], x24=outs[1] if n > 1 else 0xFFFF, x1e=0xFFFF,
               x12=0xFFFF)
    return lv


def run(e, log):
    res = {}
    open(os.path.join(e.work, 's12.raw'), 'wb').write(rs.sample(e, 12))
    open(os.path.join(e.work, 's13.raw'), 'wb').write(rs.sample(e, 13))
    L = e.r16(rs.pb.LEADER)
    e.key('f'); time.sleep(0.3)
    log('footsteps', e.r8(rs.FOOTSTEPS), 'mute', e.r8(rs.SFX_MUTE), 'wav', rs.wav_size(e))
    rs.pb.panel_button(e, L, 2); time.sleep(0.3)
    for k, (x, pid, n) in PL.items():
        e.command(0, L, cell(x), cell(22.5))
        e.wait_ticks(60)
        e.set_warp(False); time.sleep(1.0)
        log(f'plate {k}: stepping on, tick {e.ticks()}, wav {rs.wav_size(e)}')
        e.command(0, L, cell(x), cell(20.5))
        evs = rs.watch(e, 5.0, log, k)
        res[k] = evs
        e.shot(f'plate_{k}.png')
        e.set_warp(True)
        e.command(0, L, cell(x), cell(22.5)); e.wait_ticks(40)
    res['count_final'] = e.r16(rs.SFX_PLAY_COUNT)
    return res
