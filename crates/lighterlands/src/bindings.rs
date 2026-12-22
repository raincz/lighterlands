//! The player's key bindings: which physical keys do each game action (`Action`), kept in
//! the settings file (`settings.rs`) as `key_<action> = "<key> <key>"` lines, a line of
//! winit's key names (`KeyW`, `ArrowUp`; `""` unbound).
//!
//! An action has up to two keys. Keys are physical (where they sit, not what they print),
//! so the defaults (WASD and the rest) keep their places on any layout. Only keys in
//! `KEYS` can be bound: not the modifiers (Shift, Alt, Ctrl, Super), nor Esc and Enter,
//! which with the rest of the fixed keys the game reads whatever the bindings:
//! - Esc closes what is open, then asks to leave; Enter closes a message; Alt+Enter
//!   toggles fullscreen;
//! - in the menu, the arrows, Enter, Esc, Backspace, Delete, Page Up / Down and Space
//!   (the move bindings and the menu key work there too);
//! - 1–4 (the top row; not bindable) choose the member of that number: it becomes the
//!   leader, and the leader's own number opens or closes its sheet (design.md, Playtest
//!   round two); in wizard mode they are its tools;
//! - in wizard mode, its development keys (1–5, comma, period), when no action has them.
//!
//! The mouse is not bound (the action system is built on its two buttons). The menu's
//! controls page (`menu.rs`) lists the actions and then, greyed, what can't be rebound:
//! the locked actions (the game menu's key) and `FIXED`.

use ll_render::winit::keyboard::KeyCode;

/// A game action bound to keys. The order is `ACTIONS`'.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Action {
    MoveUp,
    MoveDown,
    MoveLeft,
    MoveRight,
    TurnLeft,
    TurnRight,
    ZoomIn,
    ZoomOut,
    ResetView,
    Inventory,
    PrevItem,
    NextItem,
    EatDrink,
    Torch,
    Lamp,
    Tactical,
    TacticalAll,
    FormationPanel,
    Formation1,
    Formation2,
    Formation3,
    Formation4,
    Formation5,
    Menu,
}

/// One action: how it is stored, shown and bound by default.
pub struct Binding {
    pub action: Action,
    /// The key in the settings file (`key_` and this).
    pub key: &'static str,
    /// The label in the menu.
    pub label: &'static str,
    /// The default keys.
    pub default: [Option<KeyCode>; 2],
    /// One line of help.
    pub help: &'static str,
    /// Shown, but not rebound (the keys that work the menu): its keys stay its own.
    pub locked: bool,
}

const fn one(k: KeyCode) -> [Option<KeyCode>; 2] {
    [Some(k), None]
}

const fn two(a: KeyCode, b: KeyCode) -> [Option<KeyCode>; 2] {
    [Some(a), Some(b)]
}

/// Every action, in menu order.
pub const ACTIONS: [Binding; 24] = [
    Binding {
        action: Action::MoveUp,
        key: "move_up",
        label: "MOVE UP",
        default: two(KeyCode::KeyW, KeyCode::ArrowUp),
        help: "WALK AWAY FROM THE VIEWER",
        locked: false,
    },
    Binding {
        action: Action::MoveDown,
        key: "move_down",
        label: "MOVE DOWN",
        default: two(KeyCode::KeyS, KeyCode::ArrowDown),
        help: "WALK TOWARDS THE VIEWER",
        locked: false,
    },
    Binding {
        action: Action::MoveLeft,
        key: "move_left",
        label: "MOVE LEFT",
        default: two(KeyCode::KeyA, KeyCode::ArrowLeft),
        help: "WALK LEFT ON THE SCREEN",
        locked: false,
    },
    Binding {
        action: Action::MoveRight,
        key: "move_right",
        label: "MOVE RIGHT",
        default: two(KeyCode::KeyD, KeyCode::ArrowRight),
        help: "WALK RIGHT ON THE SCREEN",
        locked: false,
    },
    Binding {
        action: Action::TurnLeft,
        key: "turn_left",
        label: "TURN VIEW LEFT",
        default: one(KeyCode::KeyQ),
        help: "TURN THE VIEW A QUARTER",
        locked: false,
    },
    Binding {
        action: Action::TurnRight,
        key: "turn_right",
        label: "TURN VIEW RIGHT",
        default: one(KeyCode::KeyE),
        help: "TURN THE VIEW A QUARTER",
        locked: false,
    },
    Binding {
        action: Action::ZoomIn,
        key: "zoom_in",
        label: "ZOOM IN",
        default: one(KeyCode::KeyZ),
        help: "ZOOM THE VIEW IN (ALSO THE WHEEL)",
        locked: false,
    },
    Binding {
        action: Action::ZoomOut,
        key: "zoom_out",
        label: "ZOOM OUT",
        default: one(KeyCode::KeyX),
        help: "ZOOM THE VIEW OUT (ALSO THE WHEEL)",
        locked: false,
    },
    Binding {
        action: Action::ResetView,
        key: "reset_view",
        label: "RESET VIEW",
        default: one(KeyCode::KeyR),
        help: "BACK TO THE ORIGINAL VIEW",
        locked: false,
    },
    Binding {
        action: Action::Inventory,
        key: "inventory",
        label: "INVENTORY",
        default: one(KeyCode::KeyI),
        help: "OPEN OR CLOSE THE LEADER'S INVENTORY",
        locked: false,
    },
    Binding {
        action: Action::PrevItem,
        key: "prev_item",
        label: "PREVIOUS ITEM",
        default: one(KeyCode::BracketLeft),
        help: "TURN THE LEADER'S RING OF ITEMS BACK",
        locked: false,
    },
    Binding {
        action: Action::NextItem,
        key: "next_item",
        label: "NEXT ITEM",
        default: one(KeyCode::BracketRight),
        help: "TURN THE LEADER'S RING OF ITEMS ON",
        locked: false,
    },
    Binding {
        action: Action::EatDrink,
        key: "eat_drink",
        label: "EAT OR DRINK",
        default: one(KeyCode::KeyF),
        help: "THE LEADER EATS OR DRINKS THE HAND ITEM",
        locked: false,
    },
    Binding {
        action: Action::Torch,
        key: "torch",
        label: "TORCH",
        default: one(KeyCode::KeyT),
        help: "LIGHT OR PUT OUT THE TORCH, OR PAUSE ALL LIGHT",
        locked: false,
    },
    Binding {
        action: Action::Lamp,
        key: "lamp",
        label: "HEAD LAMP",
        default: one(KeyCode::KeyH),
        help: "SWITCH THE LEADER'S HEAD LAMP (SHADOWORLDS)",
        locked: false,
    },
    Binding {
        action: Action::Tactical,
        key: "tactical",
        label: "TACTICAL ACTION",
        default: one(KeyCode::Space),
        help: "PLAN ORDERS, THEN LAUNCH THEM AT ONCE",
        locked: false,
    },
    Binding {
        action: Action::TacticalAll,
        key: "tactical_all",
        label: "EXECUTE BY ALL",
        default: one(KeyCode::KeyG),
        help: "THE PLAN'S ONE ORDER, FOR EVERYONE, AT ONCE",
        locked: false,
    },
    Binding {
        action: Action::FormationPanel,
        key: "formation_panel",
        label: "FORMATION PANEL",
        default: one(KeyCode::Tab),
        help: "SHOW OR HIDE THE FORMATION PANEL",
        locked: false,
    },
    Binding {
        action: Action::Formation1,
        key: "formation_1",
        label: "FORMATION 1",
        default: one(KeyCode::F1),
        help: "CHOOSE FORMATION PRESET 1",
        locked: false,
    },
    Binding {
        action: Action::Formation2,
        key: "formation_2",
        label: "FORMATION 2",
        default: one(KeyCode::F2),
        help: "CHOOSE FORMATION PRESET 2",
        locked: false,
    },
    Binding {
        action: Action::Formation3,
        key: "formation_3",
        label: "FORMATION 3",
        default: one(KeyCode::F3),
        help: "CHOOSE FORMATION PRESET 3",
        locked: false,
    },
    Binding {
        action: Action::Formation4,
        key: "formation_4",
        label: "FORMATION 4",
        default: one(KeyCode::F4),
        help: "CHOOSE FORMATION PRESET 4",
        locked: false,
    },
    Binding {
        action: Action::Formation5,
        key: "formation_5",
        label: "FORMATION 5",
        default: one(KeyCode::F5),
        help: "CHOOSE FORMATION PRESET 5",
        locked: false,
    },
    Binding {
        action: Action::Menu,
        key: "menu",
        label: "GAME MENU",
        default: one(KeyCode::KeyP),
        help: "PAUSE AND OPEN THE GAME MENU",
        locked: true,
    },
];

impl Action {
    /// Its entry in `ACTIONS`.
    pub fn binding(self) -> &'static Binding {
        &ACTIONS[self as usize]
    }

    /// The action with file key `key` (without `key_`).
    pub fn by_key(key: &str) -> Option<Action> {
        ACTIONS.iter().find(|b| b.key == key).map(|b| b.action)
    }

    /// The formation preset it chooses (0–4).
    pub fn formation(self) -> Option<usize> {
        match self {
            Action::Formation1 => Some(0),
            Action::Formation2 => Some(1),
            Action::Formation3 => Some(2),
            Action::Formation4 => Some(3),
            Action::Formation5 => Some(4),
            _ => None,
        }
    }
}

/// The controls that can't be rebound, shown under the actions on the controls page: the
/// label, the keys, the help.
pub const FIXED: [(&str, &str, &str); 7] = [
    (
        "CHOOSE MEMBER",
        "1-4",
        "LEADER BY NUMBER; THE LEADER'S: ITS SHEET",
    ),
    (
        "CLOSE OR LEAVE",
        "ESC",
        "CLOSE WHAT IS OPEN, ELSE LEAVE THE GAME",
    ),
    ("CLOSE MESSAGE", "ENTER", "CLOSE THE MESSAGE SHOWN"),
    (
        "FULLSCREEN",
        "ALT+ENTER",
        "SWITCH BETWEEN WINDOW AND FULLSCREEN",
    ),
    (
        "ACT",
        "LEFT BUTTON",
        "THE ACTION FOR WHAT IS UNDER THE POINTER",
    ),
    (
        "CANCEL",
        "RIGHT BUTTON",
        "LET GO OF THE ACTION CHOSEN, OR THE ITEM",
    ),
    ("ZOOM", "WHEEL", "ZOOM THE VIEW; OVER A LIST, SCROLL IT"),
];

/// The keys that can be bound: the key, its name in the file (winit's), its label in the
/// menu (the plaque font has ASCII from `!` to `` ` `` and the letters).
macro_rules! keys {
    ($($k:ident $label:literal),* $(,)?) => {
        pub const KEYS: &[(KeyCode, &str, &str)] = &[$((KeyCode::$k, stringify!($k), $label)),*];
    };
}

keys![
    KeyA "A", KeyB "B", KeyC "C", KeyD "D", KeyE "E", KeyF "F", KeyG "G", KeyH "H",
    KeyI "I", KeyJ "J", KeyK "K", KeyL "L", KeyM "M", KeyN "N", KeyO "O", KeyP "P",
    KeyQ "Q", KeyR "R", KeyS "S", KeyT "T", KeyU "U", KeyV "V", KeyW "W", KeyX "X",
    KeyY "Y", KeyZ "Z",
    Digit0 "0", Digit5 "5", Digit6 "6", Digit7 "7", Digit8 "8", Digit9 "9",
    F1 "F1", F2 "F2", F3 "F3", F4 "F4", F5 "F5", F6 "F6", F7 "F7", F8 "F8", F9 "F9",
    F10 "F10", F11 "F11", F12 "F12",
    ArrowUp "UP", ArrowDown "DOWN", ArrowLeft "LEFT", ArrowRight "RIGHT",
    Space "SPACE", Tab "TAB", Backspace "BACKSPACE", Insert "INSERT", Delete "DELETE",
    Home "HOME", End "END", PageUp "PAGE UP", PageDown "PAGE DOWN",
    Backquote "`", Minus "-", Equal "=", BracketLeft "[", BracketRight "]",
    Backslash "\\", Semicolon ";", Quote "'", Comma ",", Period ".", Slash "/",
    IntlBackslash "<>",
    Numpad0 "NUM 0", Numpad1 "NUM 1", Numpad2 "NUM 2", Numpad3 "NUM 3", Numpad4 "NUM 4",
    Numpad5 "NUM 5", Numpad6 "NUM 6", Numpad7 "NUM 7", Numpad8 "NUM 8", Numpad9 "NUM 9",
    NumpadAdd "NUM +", NumpadSubtract "NUM -", NumpadMultiply "NUM *",
    NumpadDivide "NUM /", NumpadDecimal "NUM .",
];

/// Key `k`'s name in the file, if it can be bound.
pub fn key_name(k: KeyCode) -> Option<&'static str> {
    KEYS.iter().find(|e| e.0 == k).map(|e| e.1)
}

/// Key `k`'s label in the menu, if it can be bound.
pub fn key_label(k: KeyCode) -> Option<&'static str> {
    KEYS.iter().find(|e| e.0 == k).map(|e| e.2)
}

/// The key named `name` in the file (case ignored).
pub fn key_by_name(name: &str) -> Option<KeyCode> {
    KEYS.iter()
        .find(|e| e.1.eq_ignore_ascii_case(name))
        .map(|e| e.0)
}

/// The keys of every action (in `ACTIONS`' order), two slots each. A key is bound to one
/// action at most.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Bindings([[Option<KeyCode>; 2]; ACTIONS.len()]);

impl Default for Bindings {
    fn default() -> Self {
        let mut v = [[None; 2]; ACTIONS.len()];
        for (k, b) in ACTIONS.iter().enumerate() {
            v[k] = b.default;
        }
        Bindings(v)
    }
}

impl Bindings {
    /// Action `a`'s keys.
    pub fn keys(&self, a: Action) -> [Option<KeyCode>; 2] {
        self.0[a as usize]
    }

    /// The action key `k` does.
    pub fn action(&self, k: KeyCode) -> Option<Action> {
        self.0
            .iter()
            .position(|ks| ks.contains(&Some(k)))
            .map(|i| ACTIONS[i].action)
    }

    /// Bind key `k` (None: unbind) to slot `slot` (0, 1) of action `a`. A key bound
    /// elsewhere moves here, and the key it replaces goes to where it was (a swap); a key
    /// that can't be bound (not in `KEYS`, or a locked action's), or a locked action,
    /// changes nothing. Whether it changed anything.
    pub fn bind(&mut self, a: Action, slot: usize, k: Option<KeyCode>) -> bool {
        let slot = slot.min(1);
        let locked = |b: Option<Action>| b.is_some_and(|b| b.binding().locked);
        if locked(Some(a)) || k.is_some_and(|k| key_name(k).is_none() || locked(self.action(k))) {
            return false;
        }
        let old = self.0[a as usize][slot];
        if old == k {
            return false;
        }
        if let Some(k) = k {
            for ks in self.0.iter_mut() {
                for s in ks.iter_mut() {
                    if *s == Some(k) {
                        *s = old;
                    }
                }
            }
        }
        self.0[a as usize][slot] = k;
        self.tidy_all();
        true
    }

    /// Every action's keys first-slot first (`tidy`).
    fn tidy_all(&mut self) {
        for b in &ACTIONS {
            self.tidy(b.action);
        }
    }

    /// Action `a`'s keys first-slot first (an empty first slot takes the second key).
    fn tidy(&mut self, a: Action) {
        let ks = &mut self.0[a as usize];
        if ks[0].is_none() || ks[0] == ks[1] {
            ks[0] = ks[1].take();
        }
    }

    /// Set action `key` (the file key without `key_`) from its file value `value`: key
    /// names apart by spaces, two at most. A key already bound (earlier in the file) or one
    /// that can't be bound is an error, and the action keeps its default.
    /// A locked action's line is skipped (its keys are fixed).
    pub fn set_by_key(&mut self, key: &str, value: &str) -> Result<(), String> {
        let a = Action::by_key(key).ok_or_else(|| format!("unknown action key_{key:?}"))?;
        if a.binding().locked {
            return Ok(());
        }
        let mut ks = [None; 2];
        let names: Vec<&str> = value.split_whitespace().collect();
        if names.len() > 2 {
            return Err(format!("key_{key} = {value:?}: two keys at most"));
        }
        for (slot, name) in names.iter().enumerate() {
            let k = key_by_name(name)
                .ok_or_else(|| format!("key_{key} = {value:?}: {name:?} can't be bound"))?;
            ks[slot] = Some(k);
        }
        // a key taken by an action set earlier in the file (or a locked one) stays there;
        // a default one moves
        for k in ks.iter().flatten() {
            if let Some(b) = self.action(*k).filter(|&b| b != a)
                && (self.0[b as usize] != b.binding().default || b.binding().locked)
            {
                return Err(format!(
                    "key_{key} = {value:?}: {} is already key_{}",
                    key_name(*k).unwrap_or("?"),
                    b.binding().key
                ));
            }
        }
        for k in ks.iter().flatten() {
            for s in self.0.iter_mut().flatten() {
                if *s == Some(*k) {
                    *s = None;
                }
            }
        }
        self.0[a as usize] = ks;
        self.tidy_all();
        Ok(())
    }

    /// Action `a`'s file value.
    pub fn value(&self, a: Action) -> String {
        let names: Vec<&str> = self.0[a as usize]
            .iter()
            .flatten()
            .filter_map(|&k| key_name(k))
            .collect();
        names.join(" ")
    }

    /// The camera's and the walk's keys (`ll_input::CamKeys`).
    pub fn cam_keys(&self) -> ll_input::CamKeys {
        let k = |a: Action| self.keys(a);
        ll_input::CamKeys([
            k(Action::MoveUp),
            k(Action::MoveDown),
            k(Action::MoveLeft),
            k(Action::MoveRight),
            k(Action::TurnLeft),
            k(Action::TurnRight),
            k(Action::ZoomIn),
            k(Action::ZoomOut),
        ])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registry() {
        let d = Bindings::default();
        for (k, b) in ACTIONS.iter().enumerate() {
            assert_eq!(b.action as usize, k, "{}", b.key);
            assert!(!b.help.is_empty() && b.help.len() <= 48, "{}", b.key);
            for key in b.default.iter().flatten() {
                assert!(key_name(*key).is_some(), "{}: {key:?}", b.key);
                assert_eq!(d.action(*key), Some(b.action), "{key:?} bound once");
            }
        }
        // the defaults are the editor's camera keys
        assert_eq!(d.cam_keys(), ll_input::CamKeys::default());
        for (k, name, label) in KEYS {
            assert_eq!(key_by_name(name), Some(*k));
            assert_eq!(format!("{k:?}"), *name, "winit's name");
            assert!(label.chars().all(|c| (' '..='`').contains(&c)), "{label}");
        }
    }

    #[test]
    fn bind_swaps() {
        let mut b = Bindings::default();
        // T onto the inventory: I goes to the torch
        assert!(b.bind(Action::Inventory, 0, Some(KeyCode::KeyT)));
        assert_eq!(b.keys(Action::Inventory), [Some(KeyCode::KeyT), None]);
        assert_eq!(b.keys(Action::Torch), [Some(KeyCode::KeyI), None]);
        // a key into an empty slot leaves a hole where it was, filled from the second slot
        assert!(b.bind(Action::Torch, 1, Some(KeyCode::KeyW)));
        assert_eq!(b.keys(Action::MoveUp), [Some(KeyCode::ArrowUp), None]);
        assert_eq!(b.action(KeyCode::KeyW), Some(Action::Torch));
        // unbinding, and keys that can't be bound
        assert!(b.bind(Action::Torch, 0, None));
        assert_eq!(b.keys(Action::Torch), [Some(KeyCode::KeyW), None]);
        assert!(!b.bind(Action::Torch, 0, Some(KeyCode::Escape)));
        assert!(!b.bind(Action::Torch, 0, Some(KeyCode::ShiftLeft)));
        // the game menu's key is locked, both ways
        assert!(!b.bind(Action::Menu, 0, Some(KeyCode::KeyM)));
        assert!(!b.bind(Action::Torch, 0, Some(KeyCode::KeyP)));
        // 1–4 choose members by number: fixed (design.md, Playtest round two)
        for k in [KeyCode::Digit1, KeyCode::Digit4] {
            assert!(!b.bind(Action::Torch, 0, Some(k)));
        }
        assert!(FIXED.iter().any(|f| f.1 == "1-4"));
        assert_eq!(b.action(KeyCode::KeyP), Some(Action::Menu));
    }

    #[test]
    fn file_values() {
        let mut b = Bindings::default();
        assert_eq!(b.value(Action::MoveUp), "KeyW ArrowUp");
        // ESDF: E and F leave their defaults
        b.set_by_key("move_up", "KeyE ArrowUp").unwrap();
        b.set_by_key("move_left", "KeyMeta").unwrap_err();
        b.set_by_key("move_right", "KeyF").unwrap();
        assert_eq!(b.keys(Action::TurnRight), [None, None]);
        assert_eq!(b.keys(Action::EatDrink), [None, None]);
        assert_eq!(b.action(KeyCode::KeyF), Some(Action::MoveRight));
        // a key set earlier in the file is kept there
        let e = b.set_by_key("torch", "KeyE").unwrap_err();
        assert!(e.contains("key_move_up"), "{e}");
        b.set_by_key("torch", "").unwrap();
        assert_eq!(b.keys(Action::Torch), [None, None]);
        b.set_by_key("torch", "KeyA KeyB KeyC").unwrap_err();
        b.set_by_key("nonsense", "KeyA").unwrap_err();
        // a locked action's line is skipped, and its key can't be taken
        b.set_by_key("menu", "KeyM").unwrap();
        assert_eq!(b.keys(Action::Menu), [Some(KeyCode::KeyP), None]);
        b.set_by_key("torch", "KeyP").unwrap_err();
    }
}
