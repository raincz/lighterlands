//! The item on the cursor (deviations.md D-C11): the slot whose item the player picked up
//! on a sheet, with its owner. The item stays in its slot until it
//! is placed: another slot swaps the two (another member's slot: a give, D-C17, while the
//! two are in giving reach, D-C16), a container box takes it, the mouth or the member's
//! corner panel (or its sheet's name strip) eats or drinks it, and a world click (use, put, throw) first puts it into
//! its owner's hand, since every retail item order acts on the hand item.
//! Also the context cursor's rule for casting at a figure (`context_cast_fits`).

use ll_input::CastAim;
use ll_sim::World;
use ll_sim::items::HAND;
use ll_sim::magic::{CastClick, CastTarget};

/// The item on the cursor: its owner and slot.
pub type Held = Option<(usize, usize)>;

/// The first empty pack slot (1–15) of member `m`.
pub fn free_slot(w: &World, m: usize) -> Option<usize> {
    (1..16).find(|&k| w.slot(m, k).is_none())
}

/// Put the item on the cursor (`held`, a slot of member `m`) into the hand, swapping with
/// the hand item, and take it off the cursor. A worn shield can't swap with a hand item that
/// isn't a shield: that one goes to a free pack slot first. Whether the hand holds an item
/// now (with nothing on the cursor: the hand item, if any).
pub fn bring_to_hand(w: &mut World, m: usize, held: &mut Held) -> bool {
    if let Some((hm, s)) = *held {
        if hm != m {
            return false;
        }
        *held = None;
        if s != HAND && !w.move_slot(m, s, HAND) {
            let free = free_slot(w, m);
            if !free.is_some_and(|k| w.move_slot(m, HAND, k) && w.move_slot(m, s, HAND)) {
                return false;
            }
        }
    }
    w.slot(m, HAND).is_some()
}

/// A click on member `m`'s slot `t`: pick its item up, put the held one back (the same
/// slot), or put it there, swapping (`World::give`: between two members only in giving
/// reach; kept on the cursor if the sim refuses, as the shield slot does for a non-shield).
pub fn slot_click(w: &mut World, held: &mut Held, m: usize, t: usize) {
    match *held {
        Some((hm, s)) if hm == m && s == t => *held = None,
        Some((hm, s)) => {
            if w.give(hm, s, m, t) {
                *held = None;
            }
        }
        None => *held = w.slot(m, t).map(|_| (m, t)),
    }
}

/// A click on box `k` of the container in member `m`'s hand: the held item goes in (from
/// another member: given into a free pack slot first, and back if the container refuses);
/// with nothing held the box's item comes out to the first free pack slot.
pub fn content_click(w: &mut World, held: &mut Held, m: usize, k: usize) {
    match *held {
        Some((hm, s)) if hm == m => {
            if w.slot_to_container(m, s) {
                *held = None;
            }
        }
        Some((hm, s)) => {
            let Some(f) = free_slot(w, m) else { return };
            if !w.give(hm, s, m, f) {
                return;
            }
            if w.slot_to_container(m, f) {
                *held = None;
            } else {
                w.give(m, f, hm, s);
            }
        }
        None => {
            if let Some(s) = free_slot(w, m) {
                w.container_to_slot(m, k, s);
            }
        }
    }
}

/// Is the item in member `m`'s slot `s` food or a flask with a potion in it
/// (`World::consumable`)?
pub fn edible(w: &World, m: usize, s: usize) -> bool {
    w.slot(m, s).is_some_and(|i| w.consumable(i))
}

/// Member `m`'s mouth (the sheet's mouth, retail's mouth zone, or the member's corner
/// panel): the held item is eaten or drunk (another member's is given first, into a free
/// pack slot); with nothing held, the hand item if it is food or a flask. Whether it was.
pub fn mouth(w: &mut World, held: &mut Held, m: usize) -> bool {
    match *held {
        Some((hm, s)) if edible(w, hm, s) => {
            let s = if hm == m {
                s
            } else {
                let Some(f) = free_slot(w, m) else {
                    return false;
                };
                if !w.give(hm, s, m, f) {
                    return false;
                }
                f
            };
            *held = None;
            w.consume(m, s)
        }
        Some(_) => false,
        None => edible(w, m, HAND) && w.consume(m, HAND),
    }
}

/// The held item dropped on member `m`'s corner panel: food or a flask is eaten or drunk
/// (`mouth`); anything else goes into `m`'s hand, swapping (retail's give onto the
/// portrait's hand box; from `m`'s own pack, into its hand). Whether it went.
pub fn portrait_drop(w: &mut World, held: &mut Held, m: usize) -> bool {
    let Some((hm, s)) = *held else { return false };
    if edible(w, hm, s) {
        return mouth(w, held, m);
    }
    if (hm == m && s == HAND) || w.give(hm, s, m, HAND) {
        *held = None;
        return true;
    }
    false
}

/// Does the context cursor's cast click fit what is under it (deviations.md D-C11)? With a
/// scroll or book in member `m`'s hand, aimed at `aim` (a figure under the cursor), the click
/// would do `click` (`World::cast_click`): a castable spell that acts on a member fits a party
/// member, any other castable spell a creature; a book page that can't be cast is turned on
/// either. Anything else keeps the click's plain meaning.
pub fn context_cast_fits(w: &World, m: usize, aim: &CastAim, click: CastClick) -> bool {
    if !aim.on_figure {
        return false;
    }
    let on_member = match aim.target {
        Some(CastTarget::Member(_)) => true,
        Some(CastTarget::Object(i)) if w.level.objects[i].attackable() => false,
        _ => return false,
    };
    match click {
        CastClick::Ordered => w
            .hand_spell(m)
            .and_then(|(scroll, _)| w.level.objects[scroll].spell())
            .and_then(|spell| w.rules.rules().magic.spells.get(spell))
            .is_some_and(|sp| sp.effect.on_member() == on_member),
        CastClick::PageTurned => true,
        CastClick::Altar | CastClick::Refused => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::common;
    use ll_sim::items::ARMOUR_SLOT;
    use serde_json::json;

    const MAP: &str = "......\n......\n......";

    #[test]
    fn pick_swap_and_put_back() {
        let Some(mut w) = common::wizard_in(MAP, 0.5, 0.5) else {
            return;
        };
        let sword = common::give(&mut w, 0, "tsword", HAND, json!({}));
        let food = common::give(&mut w, 0, "tfood", 3, json!({}));
        let mut held = None;
        slot_click(&mut w, &mut held, 0, 5);
        assert_eq!(held, None, "an empty slot picks up nothing");
        slot_click(&mut w, &mut held, 0, 3);
        assert_eq!(held, Some((0, 3)));
        slot_click(&mut w, &mut held, 0, 3);
        assert_eq!(held, None, "put back");
        slot_click(&mut w, &mut held, 0, 3);
        slot_click(&mut w, &mut held, 0, HAND);
        assert_eq!(
            (held, w.slot(0, HAND), w.slot(0, 3)),
            (None, Some(food), Some(sword))
        );
        // the armour slot takes only a shield: the food stays on the cursor
        slot_click(&mut w, &mut held, 0, HAND);
        slot_click(&mut w, &mut held, 0, ARMOUR_SLOT);
        assert_eq!((held, w.slot(0, ARMOUR_SLOT)), (Some((0, HAND)), None));
    }

    #[test]
    fn the_worn_shield_to_the_hand() {
        let Some(mut w) = common::kitted_wizard_in(MAP, 0.5, 0.5) else {
            return;
        };
        let (sword, shield) = (w.slot(0, HAND).unwrap(), w.slot(0, ARMOUR_SLOT).unwrap());
        let mut held = Some((0, ARMOUR_SLOT));
        assert!(bring_to_hand(&mut w, 0, &mut held));
        assert_eq!(held, None);
        assert_eq!(
            (w.slot(0, HAND), w.slot(0, ARMOUR_SLOT)),
            (Some(shield), None)
        );
        let k = (1..16).find(|&k| w.slot(0, k) == Some(sword));
        assert!(k.is_some(), "the sword went to a free pack slot");
        // nothing on the cursor: the hand item is used as it is
        assert!(bring_to_hand(&mut w, 0, &mut None));
    }

    #[test]
    fn container_boxes() {
        let Some(mut w) = common::wizard_in(MAP, 0.5, 0.5) else {
            return;
        };
        let chest = common::give(&mut w, 0, "tchest", HAND, json!({}));
        let key = common::give(&mut w, 0, "tkey", 2, json!({}));
        let mut held = Some((0, 2));
        content_click(&mut w, &mut held, 0, 0);
        assert_eq!((held, w.slot(0, 2)), (None, None));
        assert_eq!(w.contents(chest), &[key]);
        content_click(&mut w, &mut held, 0, 0);
        assert_eq!(w.slot(0, 1), Some(key), "out to the first free slot");
        assert!(w.contents(chest).is_empty());
    }

    /// Between two members in reach: a slot click gives (swapping back), a container box of
    /// the other's chest takes the item, the other's mouth eats it, the other's portrait
    /// puts it into the hand; out of reach everything is refused and the item stays on the
    /// cursor.
    #[test]
    fn between_members() {
        let Some(mut w) = common::wizard_in(MAP, 0.5, 0.5) else {
            return;
        };
        assert_eq!(w.spawn_companions(), 3);
        let key = common::give(&mut w, 0, "tkey", 2, json!({}));
        let chest = common::give(&mut w, 1, "tchest", HAND, json!({}));
        let mut held = None;
        slot_click(&mut w, &mut held, 0, 2);
        slot_click(&mut w, &mut held, 1, 4);
        assert_eq!((held, w.slot(1, 4), w.slot(0, 2)), (None, Some(key), None));
        // back, into the other's chest
        slot_click(&mut w, &mut held, 1, 4);
        content_click(&mut w, &mut held, 0, 0);
        assert_eq!(held, Some((1, 4)), "the wizard holds no container");
        let food = common::give(&mut w, 0, "tfood", 5, json!({}));
        held = Some((0, 5));
        let water = w.party[2].sheet.food;
        assert!(mouth(&mut w, &mut held, 2));
        assert_eq!(held, None);
        assert!(w.party[2].sheet.food > water || w.level.objects[food].gone);
        // the portrait: into the hand
        held = Some((1, 4));
        assert!(portrait_drop(&mut w, &mut held, 0));
        assert_eq!((w.slot(0, HAND), w.slot(1, 4)), (Some(key), None));
        // out of reach: refused
        let far = w.party[0].body.x + 0x200;
        let (y, lvl) = (w.party[0].body.y, w.level.index);
        w.move_member_to(3, lvl, far, y);
        held = Some((0, HAND));
        slot_click(&mut w, &mut held, 3, 1);
        assert_eq!((held, w.slot(3, 1)), (Some((0, HAND)), None));
        let _ = chest;
    }

    /// An empty flask on another member's mouth or panel isn't drunk: the mouth refuses it
    /// and keeps it on the cursor (no unasked give); the panel puts it in the hand.
    #[test]
    fn an_empty_flask_is_not_drunk() {
        let Some(mut w) = common::wizard_in(MAP, 0.5, 0.5) else {
            return;
        };
        assert_eq!(w.spawn_companions(), 3);
        let flask = common::give(&mut w, 0, "tflask", 3, json!({"frame": 0}));
        let mut held = Some((0, 3));
        assert!(!mouth(&mut w, &mut held, 1));
        assert_eq!((held, w.slot(0, 3)), (Some((0, 3)), Some(flask)));
        assert!(portrait_drop(&mut w, &mut held, 1));
        assert_eq!((held, w.slot(1, HAND)), (None, Some(flask)));
    }

    /// The context cursor casts a member spell on a member and any other spell on a
    /// creature; an unusable book page turns on either; a ball spell on a member, a member
    /// spell on a creature or a click off any figure keep their plain meaning.
    #[test]
    fn context_casts_fit_their_targets() {
        let Some(mut w) = common::kitted_wizard_in(MAP, 0.5, 0.5) else {
            return;
        };
        let p = json!({"hp": 200, "home": [0, 0], "range": [64, 64]});
        let monster = w.place("monster5", common::at(3.5), common::at(1.5), p);
        let book = w.slot(0, 13).unwrap();
        assert!(w.move_slot(0, 13, HAND));
        let fits = |w: &World, target, on_figure| {
            let aim = CastAim {
                point: (0, 0),
                target: Some(target),
                on_figure,
            };
            let (x, y) = match target {
                CastTarget::Member(k) => (w.party[k].body.x, w.party[k].body.y),
                CastTarget::Object(i) => (w.level.objects[i].x, w.level.objects[i].y),
            };
            let click = w.cast_click(0, book, x, y, Some(target));
            context_cast_fits(w, 0, &aim, click)
        };
        let (me, it) = (CastTarget::Member(0), CastTarget::Object(monster));
        // page 1: FIREBALL
        assert!(fits(&w, it, true));
        assert!(!fits(&w, it, false), "not on its figure");
        assert!(!fits(&w, me, true), "no fireball at the wizard");
        // page 6: HEAL
        w.level.objects[book].page = 5;
        assert!(fits(&w, me, true));
        assert!(!fits(&w, it, true), "no HEAL at a creature");
        // spent: the page turns
        let heal = w.contents(book)[5];
        w.level.objects[heal].charges = 1;
        assert!(fits(&w, me, true) && fits(&w, it, true));
    }
}
