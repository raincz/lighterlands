"""O9: level 4 shop, coin slot 10328 under sign 10331 "BREAD - 2 COPPER". Data: the slot's copper
counter (+0x20) is 3. Retail level 4 installed as level 1, party at (30, 14) below the shop.
Setup poke: one copper coin (frame 2, one of level 4's three) put into the leader's hand before
each use; the use is a real command 4 built as ui_mode_main ($AE36-$AE90) builds it."""
import os, struct, importlib.util
_s = importlib.util.spec_from_file_location('ob', os.path.join(os.path.dirname(__file__), '_objects-b.py'))
ob = importlib.util.module_from_spec(_s); _s.loader.exec_module(ob)


def level():
    lv = ob.RetailLevel(4)
    lv.start = (30, 14)
    return lv


def run(e, log):
    slot, sign = e.find_obj(10328), e.find_obj(10331)
    foods = [e.find_obj(i) for i in (10334, 10337)]
    coins = [i for i in range(4, e.nobj()) if ob.otype(e, i) == 22 and e.r16(ob.oaddr(i) + 0x0A) == 2]
    log('slot', slot, e.obj(slot).hex(), 'coins (copper)', coins, 'foods', foods)
    ctr = lambda: (e.r8(ob.oaddr(slot) + 0x1A), e.r8(ob.oaddr(slot) + 0x21), e.r8(ob.oaddr(slot) + 0x20))
    res = []
    e.shot('before.png')
    for n, c in enumerate(coins[:3] + coins[:1], 1):
        if n == 4:      # a 4th use with a coin that is already gone would be meaningless; skip
            break
        ob.give(e, 0, c)
        e.wait_ticks(2)
        ob.act(e, 4, 0, slot)
        e.wait_ticks(60)
        st = dict(coin=n, counters_gold_silver_copper=ctr(), slot14=hex(e.r8(ob.oaddr(slot) + 0x14)),
                  coin_type=ob.otype(e, c), hand=ob.hand(e, 0), leader=ob.opos(e, 0),
                  foods=[(ob.otype(e, f), ob.opos(e, f)) for f in foods])
        log(st)
        res.append(st)
        e.shot(f'after-coin{n}.png')
    e.wait_ticks(30)
    res.append(dict(end_foods=[(ob.otype(e, f), ob.opos(e, f)) for f in foods]))
    e.shot('end-food.png')
    return res
