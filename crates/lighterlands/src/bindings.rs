//! The player's key bindings: which physical keys do each game action (`Action`), kept in
//! the settings file (`settings.rs`) under `controls.keymap`: per action a list of winit's
//! key names (`"move_up": ["KeyW", "ArrowUp"]`), only the actions the player changed. The
//! map is the `common_game_settings` crate's (`bindings`): a key belongs to one action, the
//! locked ones keep their keys, slots stay packed; `Bindings` here speaks winit's `KeyCode`.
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

use common_game_settings::bindings::{self as lib, Device, Layout};
use ll_render::winit::keyboard::KeyCode;
use serde::{Deserialize, Serialize};

/// The actions, declared once: the `Action` enum, Lighterlands' table (`ACTIONS`) and the
/// settings crate's view of them (`LIB_ACTIONS`, the shipped `DEFAULTS`), all in menu order.
macro_rules! actions {
    ($($act:ident $key:literal $label:literal [$($k:ident),*] $help:literal $kind:ident $locked:literal;)*) => {
        /// A game action bound to keys. The order is `ACTIONS`'.
        #[derive(Clone, Copy, PartialEq, Eq, Debug)]
        pub enum Action {
            $($act),*
        }

        /// Every action, in menu order.
        pub const ACTIONS: &[Binding] = &[$(Binding {
            action: Action::$act,
            key: $key,
            label: $label,
            help: $help,
            locked: $locked,
        }),*];

        const LIB_ACTIONS: &[lib::Action] = &[$(lib::Action {
            id: $key,
            label: $label,
            group: "",
            help: $help,
            kind: lib::Kind::$kind,
            rule: lib::ModRule::Exact,
        }),*];

        const DEFAULTS: &[(&str, &[&str])] = &[$(($key, &[$(stringify!($k)),*])),*];
    };
}

actions! {
    MoveUp "move_up" "MOVE UP" [KeyW, ArrowUp] "WALK AWAY FROM THE VIEWER" Hold false;
    MoveDown "move_down" "MOVE DOWN" [KeyS, ArrowDown] "WALK TOWARDS THE VIEWER" Hold false;
    MoveLeft "move_left" "MOVE LEFT" [KeyA, ArrowLeft] "WALK LEFT ON THE SCREEN" Hold false;
    MoveRight "move_right" "MOVE RIGHT" [KeyD, ArrowRight] "WALK RIGHT ON THE SCREEN" Hold false;
    TurnLeft "turn_left" "TURN VIEW LEFT" [KeyQ] "TURN THE VIEW A QUARTER" Hold false;
    TurnRight "turn_right" "TURN VIEW RIGHT" [KeyE] "TURN THE VIEW A QUARTER" Hold false;
    ZoomIn "zoom_in" "ZOOM IN" [KeyZ] "ZOOM THE VIEW IN (ALSO THE WHEEL)" Hold false;
    ZoomOut "zoom_out" "ZOOM OUT" [KeyX] "ZOOM THE VIEW OUT (ALSO THE WHEEL)" Hold false;
    ResetView "reset_view" "RESET VIEW" [KeyR] "BACK TO THE ORIGINAL VIEW" Press false;
    Inventory "inventory" "INVENTORY" [KeyI] "OPEN OR CLOSE THE LEADER'S INVENTORY" Press false;
    PrevItem "prev_item" "PREVIOUS ITEM" [BracketLeft] "TURN THE LEADER'S RING OF ITEMS BACK" Press false;
    NextItem "next_item" "NEXT ITEM" [BracketRight] "TURN THE LEADER'S RING OF ITEMS ON" Press false;
    EatDrink "eat_drink" "EAT OR DRINK" [KeyF] "THE LEADER EATS OR DRINKS THE HAND ITEM" Press false;
    Torch "torch" "TORCH" [KeyT] "LIGHT OR PUT OUT THE TORCH, OR PAUSE ALL LIGHT" Press false;
    Lamp "lamp" "HEAD LAMP" [KeyH] "SWITCH THE LEADER'S HEAD LAMP (SHADOWORLDS)" Press false;
    Tactical "tactical" "TACTICAL ACTION" [Space] "PLAN ORDERS, THEN LAUNCH THEM AT ONCE" Press false;
    TacticalAll "tactical_all" "EXECUTE BY ALL" [KeyG] "THE PLAN'S ONE ORDER, FOR EVERYONE, AT ONCE" Press false;
    FormationPanel "formation_panel" "FORMATION PANEL" [Tab] "SHOW OR HIDE THE FORMATION PANEL" Press false;
    Formation1 "formation_1" "FORMATION 1" [F1] "CHOOSE FORMATION PRESET 1" Press false;
    Formation2 "formation_2" "FORMATION 2" [F2] "CHOOSE FORMATION PRESET 2" Press false;
    Formation3 "formation_3" "FORMATION 3" [F3] "CHOOSE FORMATION PRESET 3" Press false;
    Formation4 "formation_4" "FORMATION 4" [F4] "CHOOSE FORMATION PRESET 4" Press false;
    Formation5 "formation_5" "FORMATION 5" [F5] "CHOOSE FORMATION PRESET 5" Press false;
    Menu "menu" "GAME MENU" [KeyP] "PAUSE AND OPEN THE GAME MENU" Press true;
}

/// One action: how it is stored and shown.
pub struct Binding {
    pub action: Action,
    /// Its key in the file (`controls.keymap.<key>`).
    pub key: &'static str,
    /// The label in the menu.
    pub label: &'static str,
    /// One line of help.
    pub help: &'static str,
    /// Shown, but not rebound (the keys that work the menu): its keys stay its own.
    pub locked: bool,
}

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

/// Keys as the settings crate sees them: two slots, no modifiers, the locked actions fixed,
/// input names winit's (`KEYS`).
pub static LAYOUT: Layout = Layout {
    path: "controls.keymap",
    noun: "key",
    slots: 2,
    modifiers: &[],
    actions: LIB_ACTIONS,
    defaults: DEFAULTS,
    fixed: &["menu"],
    known: |name| key_by_name(name).is_some(),
    label: |name| {
        key_by_name(name)
            .and_then(key_label)
            .unwrap_or(name)
            .to_string()
    },
    carries: |_| None,
};

/// The keyboard, as a device of the settings crate.
pub struct Keys;

impl Device for Keys {
    const LAYOUT: &'static Layout = &LAYOUT;
}

/// The keys of every action (in `ACTIONS`' order), two slots each. A key is bound to one
/// action at most.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Bindings(lib::Bindings<Keys>);

impl Bindings {
    /// The settings crate's map.
    pub fn inner(&self) -> &lib::Bindings<Keys> {
        &self.0
    }

    /// Action `a`'s keys.
    pub fn keys(&self, a: Action) -> [Option<KeyCode>; 2] {
        let b = self.0.get(a.binding().key);
        let k = |s: usize| b.get(s).and_then(|b| key_by_name(&b.input));
        [k(0), k(1)]
    }

    /// The action key `k` does.
    pub fn action(&self, k: KeyCode) -> Option<Action> {
        let a = self.0.resolve(key_name(k)?, &[])?;
        Action::by_key(a.id)
    }

    /// Bind key `k` (None: unbind) to slot `slot` (0, 1) of action `a`. A key bound
    /// elsewhere moves here (taken from that action); a key that can't be bound (not in
    /// `KEYS`, or a locked action's), or a locked action, changes nothing. Whether it
    /// changed anything.
    pub fn bind(&mut self, a: Action, slot: usize, k: Option<KeyCode>) -> bool {
        let slot = slot.min(1);
        let id = a.binding().key;
        if a.binding().locked {
            return false;
        }
        let before = self.0.clone();
        match k {
            None => self.0.clear(id, slot),
            Some(k) => {
                let Some(name) = key_name(k) else {
                    return false;
                };
                let b = lib::Binding {
                    input: name.to_string(),
                    mods: 0,
                };
                if self.0.assign(id, slot, b).is_err() {
                    return false;
                }
            }
        }
        self.0 != before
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
        LAYOUT.check().unwrap();
        let d = Bindings::default();
        for (k, b) in ACTIONS.iter().enumerate() {
            assert_eq!(b.action as usize, k, "{}", b.key);
            assert!(!b.help.is_empty() && b.help.len() <= 48, "{}", b.key);
            for key in d.keys(b.action).iter().flatten() {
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
    fn bind_takes() {
        let mut b = Bindings::default();
        // T onto the inventory: taken from the torch, which is left without a key
        assert!(b.bind(Action::Inventory, 0, Some(KeyCode::KeyT)));
        assert_eq!(b.keys(Action::Inventory), [Some(KeyCode::KeyT), None]);
        assert_eq!(b.keys(Action::Torch), [None, None]);
        // a key into an empty second slot; the action it came from keeps its other key
        assert!(b.bind(Action::Torch, 1, Some(KeyCode::KeyW)));
        assert_eq!(b.keys(Action::MoveUp), [Some(KeyCode::ArrowUp), None]);
        assert_eq!(b.keys(Action::Torch), [Some(KeyCode::KeyW), None], "packed");
        assert_eq!(b.action(KeyCode::KeyW), Some(Action::Torch));
        // unbinding, and keys that can't be bound
        assert!(b.bind(Action::Torch, 0, None));
        assert_eq!(b.keys(Action::Torch), [None, None]);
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
        // the same key again changes nothing
        assert!(b.bind(Action::Torch, 0, Some(KeyCode::KeyI)));
        assert!(!b.bind(Action::Torch, 0, Some(KeyCode::KeyI)));
    }

    /// In the file: an action's list of key names, read back the same.
    #[test]
    fn file_values() {
        let mut b = Bindings::default();
        assert_eq!(
            b.keys(Action::MoveUp),
            [Some(KeyCode::KeyW), Some(KeyCode::ArrowUp)]
        );
        b.bind(Action::MoveUp, 0, Some(KeyCode::KeyE));
        let v = serde_json::to_value(&b).unwrap();
        assert_eq!(v["move_up"], serde_json::json!(["KeyE", "ArrowUp"]));
        let back: Bindings = serde_json::from_value(v).unwrap();
        assert_eq!(back, b);
    }
}
