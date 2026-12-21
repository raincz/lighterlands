//! The quick-start party as a game (party.md, The template party, Formations, Commands and
//! the leader, Levels; combat.md, Game over): a new game, the party following its leader in
//! the corner formation (deviations.md D-C19), members walking through each other (D-P10), the leader rules across
//! levels (D-P7, D-K14), death to bones and the game over.

use ll_sim::collision;
use ll_sim::sheet::Life;
use ll_sim::{CELL, World};
use serde_json::json;

mod common;
use common::at;

/// Where member `m` stands in the formation (the preset in use, at its facing) when member
/// 0 stands at `lead`.
fn spot_of(w: &World, lead: (i32, i32), m: usize) -> (i32, i32) {
    let f = &w.formation;
    f.spot(lead, f.place_of(0).unwrap().1, f.place_of(m).unwrap().1)
}

/// The quick-start party in a synthetic world, member 0 at (x, y) cells and the others in
/// formation around it, everyone facing north-east (up the screen: the formation as the
/// panel draws it, on whole cells).
fn party_in(map: &str, x: f32, y: f32) -> Option<World> {
    let mut w = common::synthetic(map)?;
    w.formation.facing = 1;
    let r = w.rules.rules().clone();
    let lead = (at(x), at(y));
    w.party = (r.party.template.iter().enumerate())
        .map(|(n, t)| {
            let (px, py) = spot_of(&w, lead, n);
            let mut mb = w.new_member(t, 0, px, py);
            mb.body.facing = 1;
            mb
        })
        .collect();
    Some(w)
}

fn positions(w: &World) -> Vec<(i32, i32)> {
    w.party.iter().map(|m| (m.body.x, m.body.y)).collect()
}

const ROOM: &str = "
##################
#................#
#................#
#................#
#................#
#................#
#................#
#................#
#................#
##################
";

/// party.md, The template party; `party_place_start` `$42AC`: a new game starts on the
/// bake's start level with the four templates in order, under their given names (D-P11),
/// mortal, with retail's stats, food, water and FORCE 70, empty slots, facing south, each on
/// its quarter-cell spot of the start cell (12, 17); member 0 leads.
#[test]
fn a_new_game() {
    let Some(d) = common::shadowlands() else {
        return;
    };
    let w = World::new_game(d.clone()).unwrap();
    assert!(w.quick_start());
    assert_eq!(w.level.index, d.start_level);
    assert_eq!((w.leader, w.party.len(), w.tick), (0, 4, 0));
    let names: Vec<&str> = w.party.iter().map(|m| m.sheet.name.as_str()).collect();
    assert_eq!(names, ["HELVER", "NANOCK", "KORVASH", "RATHOR"]);
    // (combat level, magic level, strength, HP): MAGICIAN, WARRIOR, ORC, PRIEST
    let stats = [
        (1, 2, 14, 16),
        (2, 1, 20, 20),
        (2, 2, 17, 17),
        (1, 2, 12, 18),
    ];
    let spots = [(0x40, 0x40), (0xC0, 0x40), (0x40, 0xC0), (0xC0, 0xC0)];
    for (n, m) in w.party.iter().enumerate() {
        let s = &m.sheet;
        assert_eq!(
            (s.combat_level, s.magic_level, s.strength, s.hp),
            stats[n],
            "member {n}"
        );
        assert_eq!((s.max_strength, s.max_hp), (stats[n].2, stats[n].3));
        assert_eq!((s.food, s.water, s.force, s.armour), (70, 70, 70, 0));
        assert_eq!((s.combat_xp, s.magic_xp), (0, 0));
        assert!(!m.powers.invulnerable && !m.powers.infinite_force && !m.powers.light);
        assert!(m.slots.iter().all(Option::is_none), "empty slots");
        assert_eq!((m.level, m.body.facing, m.life), (0, 4, Life::Alive));
        assert_eq!(
            (m.body.x, m.body.y),
            (12 * CELL + spots[n].0, 17 * CELL + spots[n].1)
        );
        assert!(collision::wall_free(
            &w.level, m.body.x, m.body.y, 0x40, 0x40
        ));
    }
}

/// Where member `m` stands in the formation around member `lead` where it stands now: the
/// formation whose corner for `lead` is `lead`'s spot on the lattice (D-C19).
fn corner_around(w: &World, lead: usize, m: usize) -> (i32, i32) {
    let b = &w.party[lead].body;
    let f = &w.formation;
    f.spot(
        (b.x, b.y),
        f.place_of(lead).unwrap().1,
        f.place_of(m).unwrap().1,
    )
}

/// Every member but `lead` stands at its corner around `lead` (`corner_around`).
fn at_corners(w: &World, lead: usize) {
    for (m, &p) in positions(w).iter().enumerate() {
        if m != lead {
            assert_eq!(p, corner_around(w, lead, m), "member {m}");
        }
    }
}

/// Step until nobody has walked or had a walk for 20 ticks in a row.
fn settle(w: &mut World, max: u32) {
    let mut still = 0;
    for _ in 0..max {
        let before = positions(w);
        w.step();
        let idle = w
            .party
            .iter()
            .all(|m| m.target.is_none() && m.heading.is_none());
        still = if idle && positions(w) == before {
            still + 1
        } else {
            0
        };
        if still >= 20 {
            return;
        }
    }
    panic!(
        "the party didn't settle in {max} ticks: {:x?}",
        positions(w)
    );
}

fn chebyshev(a: (i32, i32), b: (i32, i32)) -> i32 {
    (a.0 - b.0).abs().max((a.1 - b.1).abs())
}

/// D-C19 (party.md, Formations): the floor click walks the leader to the point, and the
/// others, following it every tick, end at their corners around where it stands.
#[test]
fn the_party_follows_the_leader_to_a_point() {
    let Some(mut w) = party_in(ROOM, 4.5, 4.5) else {
        return;
    };
    let to = (at(10.5) + 5, at(5.5) + 7); // off the lattice: snapped
    w.order_lead_walk(to.0, to.1);
    assert!(w.follow);
    // the others set off as soon as the leader steps (after its turn east)
    for _ in 0..4 {
        w.step();
    }
    assert!(w.party[1..].iter().all(|m| m.target.is_some()));
    settle(&mut w, 400);
    let p = positions(&w);
    assert_eq!(p[0], (at(10.5), at(5.5)), "the leader got there");
    at_corners(&w, 0);
}

/// D-C20: after a formation walk, the followers take the leader's facing once the party has
/// come to rest (retail's tick step 11 copies it every tick); later turns of the leader's,
/// on the spot, are its own.
#[test]
fn stopped_followers_take_the_leader_s_facing() {
    let Some(mut w) = party_in(ROOM, 4.5, 4.5) else {
        return;
    };
    w.order_lead_walk(at(10.5), at(5.5));
    settle(&mut w, 400);
    let facing = w.party[0].body.facing;
    assert!(
        w.party[1..].iter().all(|m| m.body.facing == facing),
        "{:?} vs {facing}",
        w.party.iter().map(|m| m.body.facing).collect::<Vec<_>>()
    );
    // the leader turns on the spot, nobody walks: the others keep their facing
    w.party[0].body.facing = (facing + 3) & 7;
    for _ in 0..5 {
        w.step();
    }
    assert!(
        w.party[1..].iter().all(|m| m.body.facing == facing),
        "{:?} vs {facing}",
        w.party.iter().map(|m| m.body.facing).collect::<Vec<_>>()
    );
}

/// D-C20: while the leader punches a creature to its west, the standing followers don't
/// turn with the punch's facing ops; the leader punches with the west entry's pose and
/// stands facing the creature between punches (its entry's last facing op).
#[test]
fn the_followers_stay_put_while_the_leader_fights() {
    let Some(mut w) = party_in(ROOM, 6.5, 3.5) else {
        return;
    };
    // the leader at the block's back, the others ahead of it (north and east): the west free
    let (a, b) = (
        w.formation.place_of(0).unwrap(),
        w.formation.place_of(3).unwrap(),
    );
    assert!(w.formation.move_pawn(a, b));
    let lead = (w.party[0].body.x, w.party[0].body.y);
    for m in 1..4 {
        let (x, y) = spot_of(&w, lead, m);
        w.move_member_to(m, 0, x, y);
    }
    w.follow = true;
    for _ in 0..30 {
        w.step();
    }
    let before: Vec<u8> = w.party[1..].iter().map(|m| m.body.facing).collect();
    let (lx, ly) = (w.party[0].body.x, w.party[0].body.y);
    let p = json!({"hp": 5000, "home": [0, 0], "range": [64, 64], "attack": 0});
    // in reach at once (boxes touching), so the leader doesn't step and the party stays;
    // west, outside the formation (a creature across a corner's walk line moves that
    // member to another spot, D-C19)
    let i = w.place("monster7", lx - 0x80, ly, p);
    w.level.objects[i].frozen = true;
    assert!(w.order_attack(0, i));
    let (mut poses, mut stands) = (0, 0);
    for _ in 0..80 {
        w.step();
        let after: Vec<u8> = w.party[1..].iter().map(|m| m.body.facing).collect();
        assert_eq!(after, before, "the followers turned");
        let l = &w.party[0].body;
        // the punch's west entry (combat.md, Party animation scripts: 98–100)
        if (98..=100).contains(&l.frame) {
            poses += 1;
        } else if l.frame == 0 {
            stands += 1;
            assert_eq!(l.facing, 6, "standing toward the creature");
        }
    }
    assert!(poses > 20 && stands > 0, "poses {poses}, stands {stands}");
    assert_eq!(
        (w.party[0].body.x, w.party[0].body.y),
        (lx, ly),
        "the leader never stepped"
    );
}

/// D-C19: a leader stopped short of the clicked point by a wall has the others gather around
/// where it stopped, not around the point.
#[test]
fn the_party_gathers_where_the_leader_stops() {
    let map = "
##################
#.......#........#
#.......#........#
#.......#........#
#.......#........#
#.......#........#
#.......#........#
##################
";
    let Some(mut w) = party_in(map, 3.5, 3.5) else {
        return;
    };
    // member 0 leads from the block's front left: walking east, the others form up behind
    // and beside it, west of the wall
    w.order_lead_walk(at(13.5), at(4.5));
    settle(&mut w, 400);
    let p = positions(&w);
    assert!(
        p[0].0 < 8 * CELL && p[0].0 >= 8 * CELL - 0x60,
        "the leader stopped at the wall: {:x?}",
        p[0]
    );
    at_corners(&w, 0);
    for (m, q) in p.iter().enumerate().skip(1) {
        assert!(q.0 < 8 * CELL, "member {m} west of the wall");
    }
}

/// D-C19: the leader walking a corridor (two cells wide, the formation's corners partly in
/// the rock) has the others trail it, never far, and gather when it stops: each at the spot
/// the formation gives it there (its corner or the nearest free spot by it).
#[test]
fn the_party_trails_the_leader_down_a_corridor() {
    let map = "
######################
#.....################
#.....################
#.....................
#.....................
#.....################
#.....################
######################
";
    let Some(mut w) = party_in(map, 3.5, 4.5) else {
        return;
    };
    w.order_lead_walk(at(17.5), at(3.5));
    let mut farthest = 0;
    for _ in 0..140 {
        w.step();
        let p = positions(&w);
        for m in 1..4 {
            farthest = farthest.max(chebyshev(p[m], p[0]));
        }
    }
    // (the block facing east, a map axis, is spread by √2: two cells deep and wide, so in a
    // corridor two cells wide a side member queues behind the back one)
    assert!(farthest <= 5 * CELL, "a follower fell {farthest:x} behind");
    settle(&mut w, 600);
    let p = positions(&w);
    assert_eq!(p[0], (at(17.5), at(3.5)));
    let spots = w.follow_targets(0);
    assert_eq!(spots.len(), 3);
    for (m, s) in spots {
        assert_eq!(p[m], s, "member {m} at its spot");
        assert!(chebyshev(s, corner_around(&w, 0, m)) <= CELL);
        assert!(
            p[m].0 > 11 * CELL,
            "member {m} came down the corridor: {:x?}",
            p[m]
        );
        assert!(
            (3 * CELL..5 * CELL).contains(&p[m].1),
            "member {m} in the corridor"
        );
    }
}

/// party.md, Formations (`$A9B4`, FORM): pressing the left leg assembles the party around the
/// leader where it stands and starts it following: the leader keeps its place (its pending
/// walk cancelled), the others walk to their corners of the formation whose corner for the
/// leader is the leader's spot. A second press, the leader walking off meanwhile, stops it
/// and they gather around its new place.
#[test]
fn the_formation_leg_assembles_around_the_leader() {
    use ll_sim::panel::{Button, Mode};
    let Some(mut w) = party_in(ROOM, 4.5, 4.5) else {
        return;
    };
    // scatter (in the leader's sight), the leader (member 3, the south-east corner) off the
    // lattice
    for (m, (x, y)) in [(0, (6.5, 7.5)), (1, (14.5, 2.5)), (2, (9.5, 1.5))] {
        w.move_member_to(m, 0, at(x), at(y));
    }
    w.order_walk(3, at(10.5) + 5, at(5.5) + 9);
    common::run_until(&mut w, 400, |w| w.party.iter().all(|m| m.target.is_none())).unwrap();
    w.leader = 3;
    let lead = (w.party[3].body.x, w.party[3].body.y);
    assert_eq!(
        w.panel_press(3, Button::Formation, None),
        Some(Mode::Formation)
    );
    assert!(w.follow);
    settle(&mut w, 400);
    let p = positions(&w);
    assert_eq!(p[3], lead, "the leader stays");
    at_corners(&w, 3);

    // the leader walks off; pressed again on the way, it stops and the others come
    w.order_walk(3, at(14.5), at(7.5));
    for _ in 0..12 {
        w.step();
    }
    w.panel_press(3, Button::Formation, Some(Mode::Formation));
    assert!(w.party[3].target.is_none(), "the press stops the leader");
    let lead = (w.party[3].body.x, w.party[3].body.y);
    settle(&mut w, 400);
    let p = positions(&w);
    assert_eq!(p[3], lead);
    for (m, s) in w.follow_targets(3) {
        assert_eq!(p[m], s, "member {m}");
        assert!(chebyshev(s, corner_around(&w, 3, m)) <= CELL, "member {m}");
    }
}

/// party.md, Formations: the right leg (retail's walk button) stops the following: the
/// leader then walks alone and the others stay. A leader change stops it too, and so does
/// the leader's death.
#[test]
fn the_right_leg_stops_the_following() {
    use ll_sim::panel::Button;
    let Some(mut w) = party_in(ROOM, 4.5, 4.5) else {
        return;
    };
    // facing north-east, as `party_in` laid the formation: the leg moves nobody
    w.party[0].body.facing = 1;
    w.panel_press(0, Button::Formation, None);
    assert!(w.follow);
    w.panel_press(0, Button::Walk, None);
    assert!(!w.follow);
    let before = positions(&w);
    w.order_walk(0, at(1.5), at(1.5));
    settle(&mut w, 300);
    let p = positions(&w);
    assert_eq!(p[0], (at(1.5), at(1.5)));
    assert_eq!(&p[1..], &before[1..], "the others stayed");

    w.order_lead_walk(at(8.5), at(4.5));
    assert!(w.set_leader(1));
    assert!(!w.follow, "a leader change stops it");

    w.order_lead_walk(at(10.5), at(4.5));
    w.party[1].sheet.hp = 0;
    w.step();
    assert!(!w.follow, "so does the leader's death");
}

/// party.md, Formations (`$10F6A`, FORM): a member out of the leader's sight (its cell not
/// visible from the leader's) doesn't follow; it joins once the leader comes in sight.
#[test]
fn out_of_sight_members_wait() {
    let map = "
####################
#........#.........#
#........#.........#
#..................#
#........#.........#
#........#.........#
####################
";
    let Some(mut w) = party_in(map, 3.5, 3.5) else {
        return;
    };
    // member 3 beyond the wall, out of the leader's sight
    w.move_member_to(3, 0, at(13.5), at(1.5));
    assert!(!w.visible_cells(0).contains(&w.party[3].body.cell()));
    let away = (w.party[3].body.x, w.party[3].body.y);
    w.order_lead_walk(at(4.5), at(3.5));
    settle(&mut w, 300);
    assert_eq!(positions(&w)[3], away, "out of sight: it stayed");
    assert_eq!(positions(&w)[1], corner_around(&w, 0, 1));
    // the leader walks through the gap, where it sees member 3, who comes
    w.order_lead_walk(at(11.5), at(3.5));
    settle(&mut w, 400);
    let p = positions(&w);
    assert_ne!(p[3], away, "in sight: it came");
    assert!(chebyshev(p[3], corner_around(&w, 0, 3)) <= CELL);
}

/// The following skips members who are dead, asleep or on another level; they keep their
/// places, and the others' spots keep clear of them.
#[test]
fn following_skips_the_dead_asleep_and_away() {
    let Some(mut w) = party_in(ROOM, 4.5, 4.5) else {
        return;
    };
    w.party[1].sheet.hp = 0;
    common::run_until(&mut w, 30, |w| w.party[1].life == Life::Dead).unwrap();
    w.set_asleep(2, true);
    w.party[3].level = 1;
    let before = positions(&w);
    w.order_lead_walk(at(11.5), at(4.5));
    settle(&mut w, 300);
    let after = positions(&w);
    assert_eq!(after[0], (at(11.5), at(4.5)));
    assert!(w.party[2].asleep, "not woken");
    assert_eq!(&after[1..], &before[1..]);
    assert!(w.follow_targets(0).is_empty());

    // the held direction leaves them too
    w.order_party_heading(Some(2));
    assert!(w.party[0].heading.is_some());
    assert!(w.party[1..].iter().all(|m| m.heading.is_none()));
}

/// D-C19: held keys walk the leader, the others following: they stay near it on the way and
/// stand at their corners when it stops. Letting go stops the leader.
#[test]
fn held_keys_keep_the_party_together() {
    let Some(mut w) = party_in(ROOM, 4.5, 4.5) else {
        return;
    };
    for (m, f) in [0u8, 4, 6, 1].into_iter().enumerate() {
        w.party[m].body.facing = f;
    }
    let start = positions(&w);
    w.order_party_heading(Some(1)); // north-east: up the screen, the way the formation faces
    assert!(w.follow);
    let mut farthest = 0;
    for _ in 0..16 {
        w.step();
        let p = positions(&w);
        for (m, &q) in p.iter().enumerate().skip(1) {
            farthest = farthest.max(chebyshev(q, corner_around(&w, 0, m)));
        }
    }
    assert!(farthest <= CELL, "a follower fell {farthest:x} behind");
    let now = positions(&w);
    let moved = (now[0].0 - start[0].0, now[0].1 - start[0].1);
    assert!(moved.0 > 0 && moved.0 == -moved.1, "moved {moved:?}");
    w.order_party_heading(None);
    assert!(w.party.iter().all(|m| m.heading.is_none()));
    settle(&mut w, 200);
    at_corners(&w, 0);
}

/// A formation spot in the rock, or beyond a wall from the leader, gives way to the nearest
/// spot within a cell that a member can stand on and walk to straight from the leader;
/// spots stay apart and on the lattice.
#[test]
fn follow_fallback_at_walls() {
    let map = "
##########
#...#....#
#...#....#
#...#....#
#...#....#
##########
";
    let Some(mut w) = party_in(map, 2.5, 2.5) else {
        return;
    };
    let half = (0x40, 0x40);
    // member 0 leads facing west against the west wall: the block's other members would
    // stand in the rock; then facing east by the inner wall, beyond which they'd stand
    for (facing, lead, east_limit) in [
        (6u8, (at(1.5), at(2.5)), 4 * CELL),
        (2, (at(3.5), at(2.5)), 4 * CELL),
    ] {
        w.move_member_to(0, 0, lead.0, lead.1);
        w.formation.facing = facing;
        let t = w.follow_targets(0);
        assert_eq!(t.iter().map(|&(m, _)| m).collect::<Vec<_>>(), [1, 2, 3]);
        for &(m, p) in &t {
            let want = corner_around(&w, 0, m);
            assert!(
                collision::wall_free(&w.level, p.0, p.1, half.0, half.1),
                "{m} at {p:x?}"
            );
            assert!(
                p.0 >= CELL + 0x40 && p.0 <= east_limit - 0x40,
                "{m} in the west room: {p:x?}"
            );
            assert!(chebyshev(p, want) <= CELL, "{m} near its spot");
            assert_eq!((p.0 & 0x1f, p.1 & 0x1f), (0, 0), "on the lattice");
        }
        for (i, &(_, a)) in t.iter().enumerate() {
            for &(_, b) in &t[i + 1..] {
                assert!(!collision::overlap(a, half, b, half), "{a:x?} {b:x?}");
            }
        }
    }
}

/// movement.md, Formation (`party_stairs_bump` `$10C28` → `$10D14`): the leader the party
/// follows takes the stairs and the others walk into them after it.
#[test]
fn the_party_follows_the_leader_down_the_stairs() {
    let Some(d) = common::shadowlands() else {
        return;
    };
    let mut w = World::new_game(d).unwrap();
    let st = common::by_id(&w, 10029);
    let (sx, sy) = (w.level.objects[st].x, w.level.objects[st].y);
    let (dl, _, _) = w.level.objects[st].destination().unwrap();
    // the party gathered two cells south of the stairs, then the leader walks into them
    let (lx, ly) = (sx - 0x80, sy + 2 * CELL);
    w.move_member_to(0, 0, lx, ly);
    for m in 1..w.party.len() {
        let (sx2, sy2) = spot_of(&w, (lx, ly), m);
        // (a spot in the rock: anywhere free near the leader; the assembly sorts them out)
        let (x, y) = w
            .free_spot_near(sx2, sy2)
            .or_else(|| w.free_spot_near(lx, ly + m as i32 * CELL))
            .unwrap();
        w.move_member_to(m, 0, x, y);
    }
    // assembled facing the stairs (north), the others behind the leader
    w.party[0].body.facing = 0;
    w.order_assemble(0);
    settle(&mut w, 400);
    w.order_lead_walk(sx, sy);
    common::run_until(&mut w, 400, |w| w.party.iter().all(|m| m.level == dl)).unwrap();
    assert_eq!(w.level.index, dl);
}

/// D-P10: members walk through one another, as retail's (`$98F4` skips them), with or
/// without PATHFINDING: two walking head-on swap places, one walks straight through another
/// standing.
#[test]
fn members_pass_through_each_other() {
    for pathfinding in [false, true] {
        let Some(mut w) = party_in(ROOM, 4.5, 4.5) else {
            return;
        };
        w.pathfinding = pathfinding;
        let (x0, y0) = (w.party[0].body.x, w.party[0].body.y);
        w.move_member_to(1, 0, x0 + 2 * CELL, y0);
        w.move_member_to(2, 0, x0, y0 + 2 * CELL);
        w.move_member_to(3, 0, x0 + 2 * CELL, y0 + 2 * CELL);
        // member 1 walks west straight through member 0, standing
        w.order_walk(1, x0 - 2 * CELL, y0);
        common::run_until(&mut w, 100, |w| w.party[1].target.is_none()).unwrap();
        let b = &w.party[1].body;
        assert_eq!((b.x, b.y), (x0 - 2 * CELL, y0), "walked through member 0");
        assert_eq!((w.party[0].body.x, w.party[0].body.y), (x0, y0));
        // head-on: 0 and 1 swap places along one line
        w.order_walk(0, x0 - 2 * CELL, y0);
        w.order_walk(1, x0, y0);
        common::run_until(&mut w, 200, |w| {
            w.party[0].target.is_none() && w.party[1].target.is_none()
        })
        .unwrap();
        assert_eq!(
            w.party[0].body.x,
            x0 - 2 * CELL,
            "pathfinding {pathfinding}"
        );
        assert_eq!(w.party[1].body.x, x0, "pathfinding {pathfinding}");
        assert_eq!(w.party[1].body.y, y0, "straight, not around");
    }
}

/// combat.md, Death and resurrection, Game over (`$17DFA`, C11): the last member's death
/// event, then 39 game ticks, then the game over; until then the game goes on.
#[test]
fn game_over_after_the_last_death() {
    let Some(mut w) = party_in(ROOM, 4.5, 4.5) else {
        return;
    };
    for m in &mut w.party {
        m.sheet.hp = 0;
    }
    common::run_until(&mut w, 40, |w| w.party_dead()).unwrap();
    let t = w.last_death.unwrap();
    assert_eq!(t, w.tick);
    assert!(!w.game_over());
    for _ in 0..38 {
        w.step();
        assert!(!w.game_over(), "tick {}", w.tick - t);
    }
    w.step();
    assert!(w.game_over());
    assert_eq!(w.tick - t, 39);
    // a revival before then would have ended it: one living member, no game over
    let Some(mut w) = party_in(ROOM, 4.5, 4.5) else {
        return;
    };
    for m in &mut w.party[1..] {
        m.sheet.hp = 0;
    }
    for _ in 0..100 {
        w.step();
    }
    assert!(!w.party_dead() && !w.game_over());
}

/// A monster against the party: it bites one member after another to bones (each its own,
/// holding the member's FORCE + 1, the member hidden and following them), the dead leader
/// stays leader while others stand (D-K14), and the game ends 39 ticks after the last.
#[test]
fn a_monster_kills_the_party() {
    let Some(mut w) = party_in(ROOM, 4.5, 4.5) else {
        return;
    };
    let p = json!({"hp": 9999, "home": [0, 0], "range": [64, 64], "period": 1,
                   "aggression": 5, "sight": 16});
    let i = w.place("monster7", at(8.5), at(4.5), p);
    let a = w.level.objects[i].monster.as_mut().unwrap();
    a.state = ll_sim::monster::CHASE;
    a.target = Some(0);
    let mut died = Vec::new();
    for _ in 0..20_000 {
        w.step();
        for m in 0..4 {
            if w.party[m].life == Life::Dead && !died.contains(&m) {
                died.push(m);
                if died.len() < 4 {
                    assert_eq!(w.leader, 0, "the leader stays, dead or alive");
                }
            }
        }
        if w.game_over() {
            break;
        }
    }
    assert_eq!(died.len(), 4, "all four died: {died:?}");
    assert!(w.game_over());
    for m in 0..4 {
        let bones: Vec<_> = (w.level.objects.iter())
            .filter(|o| !o.gone && o.bones_of == Some(m))
            .collect();
        assert_eq!(bones.len(), 1, "member {m}'s bones");
        assert!(w.party[m].body.hidden);
        assert_eq!(
            (w.party[m].body.x, w.party[m].body.y),
            (bones[0].x, bones[0].y)
        );
    }
}

/// party.md, Levels (P6, P7) with four members, and D-P7: a leader who takes the stairs
/// alone hands the lead to the lowest-numbered member still here; clicking an away member
/// takes the game to its level and back; when the last member standing leaves, the game
/// follows; a dead leader stays leader while others stand, and when they have all gone the
/// game follows them and the lowest of them leads.
#[test]
fn leaders_across_levels() {
    let Some(d) = common::shadowlands() else {
        return;
    };
    let mut w = World::new_game(d).unwrap();
    let st = common::by_id(&w, 10029);
    let (sx, sy) = (w.level.objects[st].x, w.level.objects[st].y);
    let (dl, _, _) = w.level.objects[st].destination().unwrap();
    // one member at a time walks north into the stairs from two cells south of them
    let take_stairs = |w: &mut World, m: usize| {
        let taken: Vec<(i32, i32)> = (0..4)
            .filter(|&k| k != m && w.party[k].level == 0)
            .map(|k| (w.party[k].body.x, w.party[k].body.y))
            .collect();
        let (x, y) = (sx, sy + 2 * CELL);
        // a spot clear of the others: across from the stairs' column
        let (x, y) = (-4..=4)
            .map(|k| (x + k * 0x80, y))
            .find(|&p| {
                collision::wall_free(&w.level, p.0, p.1, 0x40, 0x40)
                    && taken
                        .iter()
                        .all(|&t| !collision::overlap(p, (0x40, 0x40), t, (0x40, 0x40)))
            })
            .unwrap();
        w.move_member_to(m, 0, x, y);
        w.order_walk(m, sx, sy);
        common::run_until(w, 100, |w| w.party[m].level == dl).unwrap();
    };
    take_stairs(&mut w, 0);
    w.step();
    assert_eq!(
        (w.level.index, w.leader),
        (dl, 0),
        "the game followed the leader (the user's; retail passes the lead to member 1)"
    );
    // clicking a member on the other level takes the game there and back
    assert!(w.set_leader(2));
    assert_eq!(w.level.index, 0, "the leader-level check switched");
    w.step();
    assert_eq!((w.level.index, w.leader), (0, 2));
    // another member taking the stairs leaves the game with the leader
    take_stairs(&mut w, 1);
    w.step();
    assert_eq!((w.level.index, w.leader), (0, 2));
    take_stairs(&mut w, 2);
    w.step();
    assert_eq!((w.level.index, w.leader), (dl, 2), "with the leader again");
    take_stairs(&mut w, 3);
    w.step();
    assert_eq!(
        (w.level.index, w.leader),
        (dl, 2),
        "the game went with the last one and stays with the leader"
    );

    // a dead leader: member 0 dies on level 1, the others leave
    let Some(d) = common::shadowlands() else {
        return;
    };
    let mut w = World::new_game(d).unwrap();
    w.party[0].sheet.hp = 0;
    common::run_until(&mut w, 30, |w| w.party[0].life == Life::Dead).unwrap();
    assert_eq!(w.leader, 0);
    take_stairs(&mut w, 1);
    take_stairs(&mut w, 2);
    assert_eq!(
        (w.level.index, w.leader),
        (0, 0),
        "dead leader stays leader"
    );
    take_stairs(&mut w, 3);
    assert_eq!(
        (w.level.index, w.leader),
        (dl, 1),
        "the game follows the living"
    );
    assert_eq!(w.party[0].level, 0, "the bones stay behind");
    // a click on the dead member's panel, its bones alone on their level, does nothing
    assert!(!w.set_leader(0), "refused");
    w.step();
    assert_eq!((w.level.index, w.leader), (dl, 1), "the game stayed");

    // wizard mode: with the wizard in the party, a companion leader taking the stairs takes
    // the view along (no hand-over to the wizard)
    let Some(d) = common::shadowlands() else {
        return;
    };
    let mut w = World::new_game(d).unwrap();
    w.party[0].powers = ll_sim::party::Powers::WIZARD;
    assert!(w.wizard_party());
    assert!(w.set_leader(1));
    take_stairs(&mut w, 1);
    assert_eq!(
        (w.level.index, w.leader),
        (dl, 1),
        "the view followed the leader"
    );
}

/// ui.md, What the panel shows: the skull for the dead, the leader's figure, the figure, the
/// away emblem for another level, the face out of the leader's sight; first match wins.
#[test]
fn panel_pictures() {
    use ll_sim::panel::Portrait::*;
    let map = "
############
#.....#....#
#.....#....#
#.....#....#
#.....#....#
############
";
    let Some(mut w) = party_in(map, 3.5, 2.5) else {
        return;
    };
    assert_eq!(w.portraits(), [Leader, Figure, Figure, Figure]);
    w.move_member_to(1, 0, at(8.5), at(2.5)); // beyond the wall
    w.party[2].level = 1;
    w.party[3].sheet.hp = 0;
    common::run_until(&mut w, 30, |w| w.party[3].life == Life::Dead).unwrap();
    assert_eq!(w.portraits(), [Leader, Face, Away, Skull]);
    w.party[0].sheet.hp = 0;
    common::run_until(&mut w, 30, |w| w.party[0].life == Life::Dead).unwrap();
    assert_eq!(w.leader, 0);
    assert_eq!(w.portraits()[0], Skull);
}

/// A member landing where others already stand (an elevator two fit in, taken by the other
/// two after them) takes a free spot only where a straight walk from the landing point
/// reaches: never through a wall into the closed room beside the elevator; with none free,
/// the landing point itself, overlapping (they may walk apart, D-P10).
#[test]
fn landings_never_cross_a_wall() {
    // the elevator: cell (3, 2), walled (thin walls, as the levels') west, north and south,
    // open east onto the floor
    let map = "
########
#......#
#......#
#......#
########
";
    let Some(mut w) = party_in(map, 5.5, 1.5) else {
        return;
    };
    let width = w.level.width;
    let tile = |x: i32, y: i32| (y * width + x) as usize;
    w.level.tiles[tile(3, 2)].block_west = true;
    w.level.tiles[tile(3, 2)].block_north = true;
    w.level.tiles[tile(3, 3)].block_north = true;
    // member 0's landing spot and the one east of it taken
    let (sx, sy) = ll_sim::party::SPOT[0];
    let spot = (3 * CELL + sx, 2 * CELL + sy);
    w.move_member_to(1, 0, spot.0, spot.1);
    w.move_member_to(2, 0, spot.0 + 0x80, spot.1);
    w.move_member_to(3, 0, at(6.5), at(3.5));
    w.place_member(0, 0, at(3.5), at(2.5));
    let b = &w.party[0].body;
    let cell = (b.x / CELL, b.y / CELL);
    assert!(
        cell.0 >= 3 && cell.1 == 2,
        "member 0 landed in the elevator or east of it, not beyond its walls: {:x?}",
        (b.x, b.y)
    );
}

/// D-C19 with PATHFINDING: the party follows its leader through a one-cell doorway, all of
/// it, from wherever it stands, through a door in either wall. A member pressed to the
/// door frame's corner, a hair off the doorway's line, routes by its cell's centre (the
/// planner used to find no way from there); one whose corner is out of the leader's sight
/// once the leader is through keeps following (`Member::trailing`; retail's would stop).
#[test]
fn the_party_follows_through_a_doorway() {
    const ACROSS: &str = "
        ##################
        #................#
        #................#
        #................#
        #................#
        ########.#########
        #................#
        #................#
        #................#
        #................#
        ##################";
    const ALONG: &str = "
        ###########
        #....#....#
        #....#....#
        #....#....#
        #....#....#
        #.........#
        #....#....#
        #....#....#
        #....#....#
        ###########";
    type Cells = fn(f32) -> (f32, f32);
    type Through = fn(&ll_sim::party::Member) -> bool;
    let cases: [(&str, Cells, Cells, Through); 2] = [
        (ACROSS, |a| (a, 8.5), |b| (b, 2.5), |m| m.body.y < 5 * CELL),
        (ALONG, |a| (2.5, a), |b| (8.5, b), |m| m.body.x > 5 * CELL),
    ];
    for (map, from, to, through) in cases {
        for a in [3.5, 5.5, 7.5] {
            for b in [2.5, 5.5, 7.5] {
                let (sx, sy) = from(a);
                let Some(mut w) = party_in(map, sx, sy) else {
                    return;
                };
                let (tx, ty) = to(b);
                w.order_lead_walk(at(tx), at(ty));
                for _ in 0..600 {
                    w.step();
                }
                let behind: Vec<_> = (w.party.iter().enumerate())
                    .filter(|(_, m)| !through(m))
                    .map(|(k, m)| (k, (m.body.x, m.body.y)))
                    .collect();
                assert!(
                    behind.is_empty(),
                    "from {:?} to {:?}: {behind:?} behind",
                    (sx, sy),
                    (tx, ty)
                );
            }
        }
    }
}

/// D-C19: a formation walking a corridor one cell wide keeps to it. A member whose spot in
/// the formation falls beyond the corridor's wall (in a parallel corridor, reached only the
/// long way round) takes a spot in the leader's corridor instead of turning back to walk
/// round to it (the user, 2026-12-21).
#[test]
fn a_formation_keeps_to_a_narrow_corridor() {
    const TWIN: &str = "
        ########################
        #......................#
        #.######################
        #......................#
        ########################";
    for preset in 0..5 {
        let Some(mut w) = party_in(TWIN, 5.5, 1.5) else {
            return;
        };
        w.pathfinding = true;
        // single file in the upper corridor, the leader in front
        for (k, m) in w.party.iter_mut().enumerate() {
            (m.body.x, m.body.y) = (at(5.5 - k as f32), at(1.5));
        }
        w.select_formation(preset);
        let lead = w.leader;
        let movers: Vec<usize> = (0..w.party.len())
            .filter(|&m| w.same_grid(lead, m))
            .collect();
        w.order_lead_walk(at(20.5), at(1.5));
        for t in 0..400 {
            w.step();
            let strays: Vec<_> = (w.party.iter().enumerate())
                .filter(|(_, m)| m.body.cell().1 != 1)
                .map(|(k, m)| (k, m.body.cell()))
                .collect();
            assert!(strays.is_empty(), "F{}, tick {t}: {strays:?}", preset + 1);
        }
        let ends: Vec<_> = movers.iter().map(|&m| w.party[m].body.cell().0).collect();
        assert!(ends.iter().all(|&x| x >= 13), "F{}: {ends:?}", preset + 1);
    }
}
