"""O18: level 4's hidden brick 10406 at (32.5, 0) -> gate 27 -> destroyable wall 10407 at (39.5, 6),
the way out of the trapped room. Broken in DOS. Here: the whole retail level 4 (map, llist record,
objects, gates) installed as level 1, the party starting inside the trapped room at (33, 2).
The brick is operated with a real command 3 (as ui_mode_take builds it); then the leader is sent
to walk through the wall's position."""
import os, importlib.util
_s = importlib.util.spec_from_file_location('ob', os.path.join(os.path.dirname(__file__), '_objects-b.py'))
ob = importlib.util.module_from_spec(_s); _s.loader.exec_module(ob)


def level():
    lv = ob.RetailLevel(4)
    lv.start = (33, 2)
    return lv


def run(e, log):
    brick, wall = e.find_obj(10406), e.find_obj(10407)
    mf = e.r32(ob.MAP_FLAGS)
    cellflag = lambda: e.r8(mf + 6 * 64 + 39)   # cell (39, 6): its north edge is the wall
    log('brick', brick, e.obj(brick).hex(), '\nwall', wall, e.obj(wall).hex(), '\ncell(39,6) flags', hex(cellflag()))
    e.shot('before.png')
    # first: the wall is solid -> a walk through it stops at the wall
    e.command(0, 0, int(39.5 * 256), int(7.5 * 256))
    e.wait_ticks(60)
    before_walk = ob.opos(e, 0)
    log('walk south before brick: leader at', before_walk)
    ob.act(e, 3, 0, brick)
    t0 = e.ticks()
    last = None
    for k in range(200):
        e.wait_ticks(1)
        st = (e.obj(brick)[0x14], e.obj(brick)[0x0A:0x0C].hex(), e.s16(ob.oaddr(wall)), e.obj(wall)[0x14], cellflag(), ob.opos(e, 0))
        if st != last:
            log(f't+{e.ticks() - t0} brick+14 {st[0]:#x} frame {st[1]} wall type {st[2]} +14 {st[3]:#x} cell {st[4]:#x} leader {st[5]}')
            last = st
    e.shot('after-brick.png')
    e.command(0, 0, int(39.5 * 256), int(5.5 * 256))
    e.wait_ticks(80)
    log('leader at', ob.opos(e, 0))
    e.command(0, 0, int(39.5 * 256), int(7.5 * 256))
    e.wait_ticks(40)
    after_walk = ob.opos(e, 0)
    log('walk south after brick: leader at', after_walk)
    e.shot('after-walk.png')
    return {'leader_before': before_walk, 'leader_after': after_walk, 'cell_flags_end': hex(cellflag()),
            'wall_type_end': e.s16(ob.oaddr(wall))}
