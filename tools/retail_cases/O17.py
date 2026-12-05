"""O17 (Amiga re-check of a DOS confirmation): on retail level 1, one food ration thrown onto the
invisible plate 10933 at (11.5, 21.5) shows teleporter 10269 and, 8 ticks later, chest 12491.
Setup poke: ration 10012 put into the leader's hand. The leader first walks alone to (11.5, 19.0). The throw is a real command 5 (deltas from
the thrower, as ui_mode_put_throw $B5B8 builds it)."""
import os, importlib.util
_s = importlib.util.spec_from_file_location('ob', os.path.join(os.path.dirname(__file__), '_objects-b.py'))
ob = importlib.util.module_from_spec(_s); _s.loader.exec_module(ob)


def level():
    return None


def run(e, log):
    food, tele, chest, plate = e.find_obj(10012), e.find_obj(10269), e.find_obj(12491), e.find_obj(10933)
    log('food', food, 'tele', tele, 'chest', chest, 'plate', plate)
    ob.give(e, 0, food)
    e.command(0, 0, int(11.5 * 256), int(19.0 * 256))      # walk clear of the party first
    e.wait_until(lambda: ob.opos(e, 0) == (11.5, 19.0), timeout=60)
    log('leader at', ob.opos(e, 0), 'tick', e.ticks())
    e.wait_ticks(4)
    lx, ly = e.r16(ob.oaddr(0) + 2), e.r16(ob.oaddr(0) + 4)
    e.command(5, 0, int(11.5 * 256) - lx, int(21.5 * 256) - ly)
    t0 = e.ticks()
    last = None
    t_tele = t_chest = None
    for k in range(400):
        e.wait_ticks(1)
        st = (ob.otype(e, food), ob.opos(e, food), e.r8(ob.oaddr(food) + 6), ob.otype(e, tele), ob.otype(e, chest),
              hex(e.r8(ob.oaddr(plate) + 0x14)))
        if st != last:
            log(f't+{e.ticks() - t0} food type/pos/height {st[:3]} tele {st[3]} chest {st[4]} plate+14 {st[5]}')
            last = st
        if t_tele is None and st[3] > 0:
            t_tele = e.ticks() - t0
            e.shot('tele.png')
        if t_chest is None and st[4] > 0:
            t_chest = e.ticks() - t0
            e.wait_ticks(4); e.shot('chest.png')
            break
    return {'tele_shown_tick': t_tele, 'chest_shown_tick': t_chest,
            'food_pos': ob.opos(e, food), 'plate_state': hex(e.r8(ob.oaddr(plate) + 0x14))}
