//! The item on the cursor (deviations.md D-C11): the slot whose item the player picked up
//! in a panel. The item stays in its slot until it is placed: another slot swaps the two, a
//! container box takes it, the character eats or drinks it, and a world click (use, put,
//! throw) first puts it into the hand, since every retail item order acts on the hand item.

use ll_sim::World;
use ll_sim::items::HAND;

/// The first empty pack slot (1–15) of member `m`.
pub fn free_slot(w: &World, m: usize) -> Option<usize> {
    (1..16).find(|&k| w.slot(m, k).is_none())
}

/// Put the item on the cursor (`held`, a slot of member `m`) into the hand, swapping with
/// the hand item, and take it off the cursor. A worn shield can't swap with a hand item that
/// isn't a shield: that one goes to a free pack slot first. Whether the hand holds an item
/// now (with nothing on the cursor: the hand item, if any).
pub fn bring_to_hand(w: &mut World, m: usize, held: &mut Option<usize>) -> bool {
    if let Some(s) = held.take()
        && s != HAND
        && !w.move_slot(m, s, HAND)
    {
        let free = free_slot(w, m);
        if !free.is_some_and(|k| w.move_slot(m, HAND, k) && w.move_slot(m, s, HAND)) {
            return false;
        }
    }
    w.slot(m, HAND).is_some()
}

/// A click on slot `t`: pick its item up, put the held one back (the same slot), or swap
/// the two (kept on the cursor if the sim refuses, as the shield slot does for a non-shield).
pub fn slot_click(w: &mut World, m: usize, held: &mut Option<usize>, t: usize) {
    match *held {
        Some(s) if s == t => *held = None,
        Some(s) => {
            if w.move_slot(m, s, t) {
                *held = None;
            }
        }
        None => *held = w.slot(m, t).map(|_| t),
    }
}

/// A click on box `k` of the container in the hand: the held item goes in, or with nothing
/// held, the box's item comes out to the first free pack slot.
pub fn content_click(w: &mut World, m: usize, held: &mut Option<usize>, k: usize) {
    match *held {
        Some(s) => {
            if w.slot_to_container(m, s) {
                *held = None;
            }
        }
        None => {
            if let Some(s) = free_slot(w, m) {
                w.container_to_slot(m, k, s);
            }
        }
    }
}

#[cfg(test)]
#[path = "../../ll-sim/tests/common/mod.rs"]
mod common;

#[cfg(test)]
mod tests {
    use super::*;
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
        slot_click(&mut w, 0, &mut held, 5);
        assert_eq!(held, None, "an empty slot picks up nothing");
        slot_click(&mut w, 0, &mut held, 3);
        assert_eq!(held, Some(3));
        slot_click(&mut w, 0, &mut held, 3);
        assert_eq!(held, None, "put back");
        slot_click(&mut w, 0, &mut held, 3);
        slot_click(&mut w, 0, &mut held, HAND);
        assert_eq!(
            (held, w.slot(0, HAND), w.slot(0, 3)),
            (None, Some(food), Some(sword))
        );
        // the armour slot takes only a shield: the food stays on the cursor
        slot_click(&mut w, 0, &mut held, HAND);
        slot_click(&mut w, 0, &mut held, ARMOUR_SLOT);
        assert_eq!((held, w.slot(0, ARMOUR_SLOT)), (Some(HAND), None));
    }

    #[test]
    fn the_worn_shield_to_the_hand() {
        let Some(mut w) = common::kitted_wizard_in(MAP, 0.5, 0.5) else {
            return;
        };
        let (sword, shield) = (w.slot(0, HAND).unwrap(), w.slot(0, ARMOUR_SLOT).unwrap());
        let mut held = Some(ARMOUR_SLOT);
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
        let mut held = Some(2);
        content_click(&mut w, 0, &mut held, 0);
        assert_eq!((held, w.slot(0, 2)), (None, None));
        assert_eq!(w.contents(chest), &[key]);
        content_click(&mut w, 0, &mut held, 0);
        assert_eq!(w.slot(0, 1), Some(key), "out to the first free slot");
        assert!(w.contents(chest).is_empty());
    }
}
