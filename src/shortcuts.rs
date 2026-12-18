//! Keyboard and mouse controls for the desk.
//!
//! The person asked for a game-style controls screen: every action has a
//! **primary** and a **secondary** shortcut, a mouse side button can be bound
//! just like a key, and the labels name the keys the way that person's own
//! computer names them (Ctrl on Windows/Linux, Cmd on a Mac).
//!
//! One [`InputTrigger`] is either a key plus its normalized modifiers, or one
//! of the three spare mouse buttons. "Command" is stored as one flag instead of
//! a Windows Ctrl flag and a Mac Cmd flag: on a Mac it means Command, on every
//! other system it means Ctrl. That keeps one saved file working on all three
//! platforms and makes duplicate detection honest.
//!
//! The map lives in `AppData`, so bindings travel with data.json. Older files
//! that saved a plain list of bindings (the first version of this screen) are
//! still read: the first entry becomes Primary and the second Secondary. A
//! missing action falls back to its built-in default, never to "unbound".

use egui::{InputState, Key, Modifiers, PointerButton};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Every action the desk can run from the keyboard or mouse. Keep this list
/// short and useful: a front-desk person should be able to learn it in a day.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
#[serde(rename_all = "snake_case")]
pub enum ActionId {
    NavigateBack,
    NavigateForward,
    GoFrontDesk,
    GoSchedule,
    GoMoney,
    GoTeam,
    GoSettings,
    NewBooking,
    FocusSearch,
    QuickRefresh,
    Undo,
    CloseModal,
}

/// Which of an action's two slots is being shown or captured.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Slot {
    Primary,
    Secondary,
}

impl Slot {
    pub fn label(self) -> &'static str {
        match self {
            Slot::Primary => "Primary",
            Slot::Secondary => "Secondary",
        }
    }

}

/// One row on the Controls & shortcuts screen.
pub struct ActionDef {
    pub id: ActionId,
    pub label: &'static str,
    pub hint: &'static str,
}

/// The screen lists these in this order: the two history controls first, then
/// the numbered hub jumps, then the daily tools, then the two safety keys.
pub const ACTIONS: [ActionDef; 12] = [
    ActionDef {
        id: ActionId::NavigateBack,
        label: "Navigate back",
        hint: "Mouse 4 (Back) or Alt+Left. Steps to the screen you were just on.",
    },
    ActionDef {
        id: ActionId::NavigateForward,
        label: "Navigate forward",
        hint: "Mouse 5 (Forward) or Alt+Right. Steps back to where you came from after going back.",
    },
    ActionDef {
        id: ActionId::GoFrontDesk,
        label: "Go to Today (Front desk)",
        hint: "Jumps to the arrivals and approvals board.",
    },
    ActionDef {
        id: ActionId::GoSchedule,
        label: "Go to Schedule",
        hint: "Jumps to the week calendar, classes and time off.",
    },
    ActionDef {
        id: ActionId::GoMoney,
        label: "Go to Money",
        hint: "Jumps to bookings and payments, then the shop or gym fees in that row.",
    },
    ActionDef {
        id: ActionId::GoTeam,
        label: "Go to Team & walls",
        hint: "Jumps to coaches, the time clock and the lobby displays.",
    },
    ActionDef {
        id: ActionId::GoSettings,
        label: "Go to Settings",
        hint: "Jumps to gym setup, optional features and this screen.",
    },
    ActionDef {
        id: ActionId::NewBooking,
        label: "New booking / quick walk-in",
        hint: "Opens the same add-a-booking card as the + Walk-up button.",
    },
    ActionDef {
        id: ActionId::FocusSearch,
        label: "Focus search / filter",
        hint: "Puts the cursor in the search box on Bookings, Classes or Coaches.",
    },
    ActionDef {
        id: ActionId::QuickRefresh,
        label: "Quick refresh / sync view",
        hint: "Pulls in bookings parents just made and redraws the desk. Changes nothing else.",
    },
    ActionDef {
        id: ActionId::Undo,
        label: "Undo last snapshot / action",
        hint: "Opens the same safety-copy undo as Settings, with its confirm step. Never fires while you are typing.",
    },
    ActionDef {
        id: ActionId::CloseModal,
        label: "Close modal / cancel",
        hint: "Closes the open details card, add-a-booking card or confirm box. Escape also leaves a text box without closing anything.",
    },
];

impl ActionId {
    pub fn label(self) -> &'static str {
        ACTIONS
            .iter()
            .find(|def| def.id == self)
            .map(|def| def.label)
            .unwrap_or("Control")
    }
}

/// The three mouse buttons worth binding. Left and right stay for clicking.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "snake_case")]
pub enum MouseButton {
    /// Mouse 4, the lower side button: `PointerButton::Extra1`.
    Back,
    /// Mouse 5, the upper side button: `PointerButton::Extra2`.
    Forward,
    /// Pressing the scroll wheel: `PointerButton::Middle`.
    Middle,
}

impl MouseButton {
    pub fn label(self) -> &'static str {
        match self {
            MouseButton::Back => "Mouse 4 (Back)",
            MouseButton::Forward => "Mouse 5 (Forward)",
            MouseButton::Middle => "Mouse 3 (Middle)",
        }
    }

    pub fn pointer(self) -> PointerButton {
        match self {
            MouseButton::Back => PointerButton::Extra1,
            MouseButton::Forward => PointerButton::Extra2,
            MouseButton::Middle => PointerButton::Middle,
        }
    }

    fn from_pointer(button: PointerButton) -> Option<Self> {
        match button {
            PointerButton::Extra1 => Some(MouseButton::Back),
            PointerButton::Extra2 => Some(MouseButton::Forward),
            PointerButton::Middle => Some(MouseButton::Middle),
            _ => None,
        }
    }
}

/// One keyboard combination or one spare mouse button.
///
/// The key is stored by egui's English name ("N", "F5", "Left", "Escape") so
/// the JSON file stays readable and an unknown key saved by a future version
/// simply stops matching instead of breaking the whole desk.
///
/// `command` is the normalized shortcut key: Ctrl on Windows/Linux and Cmd on
/// macOS. The older file shape had separate `ctrl`/`cmd` booleans; both are
/// folded into `command` while loading, so an upgraded desk keeps working.
#[derive(Clone, PartialEq, Eq, Debug, Default, Serialize)]
pub struct InputTrigger {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mouse: Option<MouseButton>,
    #[serde(default, skip_serializing_if = "is_false")]
    pub command: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub alt: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub shift: bool,
}

fn is_false(value: &bool) -> bool {
    !*value
}

impl<'de> Deserialize<'de> for InputTrigger {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        use serde::de::Error as _;
        let value = serde_json::Value::deserialize(deserializer)?;
        let map = value
            .as_object()
            .ok_or_else(|| D::Error::custom("a shortcut should be an object"))?;
        let key = map
            .get("key")
            .and_then(|value| value.as_str())
            .map(|value| value.to_string());
        let mouse = map
            .get("mouse")
            .cloned()
            .and_then(|value| serde_json::from_value(value).ok());
        let bool_at = |name: &str| {
            map.get(name)
                .and_then(|value| value.as_bool())
                .unwrap_or(false)
        };
        Ok(InputTrigger {
            key,
            mouse,
            // The first version saved Ctrl and Mac Cmd as two flags. Both mean
            // the one normalized Command shortcut now.
            command: bool_at("command") || bool_at("ctrl") || bool_at("cmd"),
            alt: bool_at("alt"),
            shift: bool_at("shift"),
        })
    }
}

impl InputTrigger {
    pub fn from_key(key: Key) -> Self {
        InputTrigger {
            key: Some(key.name().to_string()),
            ..Default::default()
        }
    }

    pub fn from_mouse(mouse: MouseButton) -> Self {
        InputTrigger {
            mouse: Some(mouse),
            ..Default::default()
        }
    }

    pub fn command(mut self) -> Self {
        self.command = true;
        self
    }

    pub fn alt(mut self) -> Self {
        self.alt = true;
        self
    }

    #[allow(dead_code)] // Used by the capture tests; kept for future defaults.
    pub fn shift(mut self) -> Self {
        self.shift = true;
        self
    }

    /// True when this is the normalized Command/Ctrl combination. The typing
    /// guard lets these through while a text box has the cursor.
    pub fn is_command_shortcut(&self) -> bool {
        self.command && self.mouse.is_none()
    }

    /// Short text for a slot in Settings, named for the computer it runs on.
    pub fn display(&self) -> String {
        if let Some(mouse) = self.mouse {
            return mouse.label().to_string();
        }
        let mut parts: Vec<String> = Vec::new();
        if self.command {
            parts.push(command_name().to_string());
        }
        if self.alt {
            // macOS calls Alt the Option key. Naming it Option avoids a coach
            // hunting for a key that is not printed on their keyboard.
            parts.push(if cfg!(target_os = "macos") { "Option" } else { "Alt" }.to_string());
        }
        if self.shift {
            parts.push("Shift".to_string());
        }
        if let Some(key) = self.key.as_deref().and_then(Key::from_name) {
            parts.push(pretty_key(key).to_string());
        } else if let Some(raw) = &self.key {
            parts.push(raw.clone());
        } else {
            parts.push("Unset".to_string());
        }
        parts.join("+")
    }

    fn modifiers_match(&self, modifiers: &Modifiers) -> bool {
        // egui's `command` is Ctrl on Windows/Linux and Cmd on macOS, which is
        // exactly the normalized shortcut key this map stores.
        if self.command != modifiers.command {
            return false;
        }
        if self.alt != modifiers.alt {
            return false;
        }
        if self.shift != modifiers.shift {
            return false;
        }
        true
    }

    /// True on the frame this trigger is pressed. The dispatcher calls this
    /// only after the typing guard has had its say.
    pub fn pressed(&self, input: &InputState) -> bool {
        if let Some(mouse) = self.mouse {
            // Mouse buttons are pressed without the keyboard modifiers in the
            // captured trigger, so they do not demand a held Ctrl/Alt/Shift.
            return input.pointer.button_pressed(mouse.pointer());
        }
        if !self.modifiers_match(&input.modifiers) {
            return false;
        }
        if let Some(key) = self.key.as_deref().and_then(Key::from_name) {
            return input.key_pressed(key);
        }
        false
    }
}

/// The typing guard used by the dispatcher. While a text box has the cursor,
/// only a Command/Ctrl combination may run an action: it cannot insert a
/// letter, so the form's text is never disturbed. Undo and Close stay with the
/// text box itself, and Escape is handled separately (leave the field first).
pub fn allowed_while_typing(action: ActionId, trigger: &InputTrigger) -> bool {
    trigger.is_command_shortcut() && !matches!(action, ActionId::Undo | ActionId::CloseModal)
}

/// The name this computer prints on its modifier key.
pub fn command_name() -> &'static str {
    if cfg!(target_os = "macos") {
        "Cmd"
    } else {
        "Ctrl"
    }
}

fn pretty_key(key: Key) -> &'static str {
    match key {
        Key::ArrowLeft => "Left",
        Key::ArrowRight => "Right",
        Key::ArrowUp => "Up",
        Key::ArrowDown => "Down",
        Key::Escape => "Esc",
        Key::PageUp => "PgUp",
        Key::PageDown => "PgDn",
        Key::Backspace => "Backspace",
        Key::Enter => "Enter",
        Key::Delete => "Del",
        _ => key.name(),
    }
}

/// Read the next key or spare mouse button from this frame, for the capture
/// mode. Escape is never captured: it is the way out of capture mode. A bare
/// modifier press produces no key event here, so holding Ctrl or Shift waits
/// quietly for the actual key.
pub fn trigger_from_input(input: &InputState) -> Option<InputTrigger> {
    for event in &input.events {
        match event {
            egui::Event::Key {
                key,
                pressed: true,
                repeat: false,
                modifiers,
                ..
            } => {
                if *key == Key::Escape {
                    continue;
                }
                let mut trigger = InputTrigger::from_key(*key);
                trigger.command = modifiers.command;
                trigger.alt = modifiers.alt;
                trigger.shift = modifiers.shift;
                return Some(trigger);
            }
            egui::Event::PointerButton {
                button,
                pressed: true,
                modifiers,
                ..
            } => {
                if let Some(mouse) = MouseButton::from_pointer(*button) {
                    let mut trigger = InputTrigger::from_mouse(mouse);
                    // Modifiers are not part of a mouse trigger. Keep them out
                    // so a held key during the click cannot make the new
                    // binding impossible to press again.
                    trigger.command = false;
                    trigger.alt = false;
                    trigger.shift = false;
                    let _ = modifiers;
                    return Some(trigger);
                }
            }
            _ => {}
        }
    }
    None
}

/// One action's two slots. The first version of the controls screen saved a
/// bare list; a custom loader turns that list into Primary + Secondary so an
/// older data.json still opens.
#[derive(Clone, PartialEq, Eq, Debug, Default, Serialize)]
pub struct ActionSlots {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub primary: Option<InputTrigger>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub secondary: Option<InputTrigger>,
}

impl ActionSlots {
    pub fn get(&self, slot: Slot) -> Option<&InputTrigger> {
        match slot {
            Slot::Primary => self.primary.as_ref(),
            Slot::Secondary => self.secondary.as_ref(),
        }
    }

    pub fn set(&mut self, slot: Slot, trigger: Option<InputTrigger>) {
        match slot {
            Slot::Primary => self.primary = trigger,
            Slot::Secondary => self.secondary = trigger,
        }
    }
}

impl<'de> Deserialize<'de> for ActionSlots {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        use serde::de::Error as _;
        let value = serde_json::Value::deserialize(deserializer)?;
        match value {
            serde_json::Value::Null => Ok(ActionSlots::default()),
            serde_json::Value::Array(items) => {
                let mut triggers: Vec<InputTrigger> = Vec::new();
                for item in items {
                    if let Ok(trigger) = serde_json::from_value(item) {
                        triggers.push(trigger);
                    }
                }
                Ok(ActionSlots {
                    primary: triggers.first().cloned(),
                    secondary: triggers.get(1).cloned(),
                })
            }
            serde_json::Value::Object(mut map) => {
                // Also accept a single old-style trigger object.
                if map.contains_key("key") || map.contains_key("mouse") {
                    let trigger: InputTrigger =
                        serde_json::from_value(serde_json::Value::Object(map))
                            .map_err(D::Error::custom)?;
                    return Ok(ActionSlots {
                        primary: Some(trigger),
                        secondary: None,
                    });
                }
                let primary = map
                    .remove("primary")
                    .and_then(|value| serde_json::from_value(value).ok());
                let secondary = map
                    .remove("secondary")
                    .and_then(|value| serde_json::from_value(value).ok());
                Ok(ActionSlots {
                    primary,
                    secondary,
                })
            }
            _ => Err(D::Error::custom(
                "a shortcut row should be a list or a primary/secondary object",
            )),
        }
    }
}

/// The saved shortcut map. Missing actions get their defaults, so an older
/// data.json opens with working shortcuts instead of an empty list.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct KeybindConfig {
    #[serde(default)]
    pub bindings: BTreeMap<ActionId, ActionSlots>,
}

impl Default for KeybindConfig {
    fn default() -> Self {
        let mut bindings = BTreeMap::new();
        for def in ACTIONS {
            bindings.insert(def.id, defaults(def.id));
        }
        KeybindConfig { bindings }
    }
}

impl KeybindConfig {
    /// Both slots for an action. An action that was never saved (an older file,
    /// or a newly added action such as Quick refresh) shows its defaults.
    pub fn get(&self, action: ActionId) -> ActionSlots {
        self.bindings
            .get(&action)
            .cloned()
            .unwrap_or_else(|| defaults(action))
    }

    pub fn trigger(&self, action: ActionId, slot: Slot) -> Option<InputTrigger> {
        self.get(action).get(slot).cloned()
    }

    /// Put one trigger in one slot. `None` clears that slot only.
    pub fn set_slot(&mut self, action: ActionId, slot: Slot, trigger: Option<InputTrigger>) {
        let mut slots = self.get(action);
        slots.set(slot, trigger);
        self.bindings.insert(action, slots);
    }

    pub fn clear_slot(&mut self, action: ActionId, slot: Slot) {
        self.set_slot(action, slot, None);
    }

    /// Clear both slots for one action.
    pub fn clear(&mut self, action: ActionId) {
        self.bindings.insert(action, ActionSlots::default());
    }

    pub fn reset(&mut self, action: ActionId) {
        self.bindings.insert(action, defaults(action));
    }

    pub fn reset_all(&mut self) {
        *self = KeybindConfig::default();
    }

    /// The first slot anywhere that already uses this exact trigger. The action
    /// being rebound is skipped for the same slot, but its *other* slot is
    /// checked: Primary and Secondary must not be identical.
    pub fn conflict(
        &self,
        action: ActionId,
        slot: Slot,
        trigger: &InputTrigger,
    ) -> Option<(ActionId, Slot)> {
        for def in ACTIONS {
            for candidate in [Slot::Primary, Slot::Secondary] {
                if def.id == action && candidate == slot {
                    continue;
                }
                if self.trigger(def.id, candidate).as_ref() == Some(trigger) {
                    return Some((def.id, candidate));
                }
            }
        }
        None
    }

    /// Trade the captured trigger with the slot that already owned it. Both
    /// actions keep a way in: the captured slot takes the new combination and
    /// the other slot takes whatever the captured slot used to hold (or
    /// nothing, if it was empty).
    pub fn swap_slots(
        &mut self,
        action: ActionId,
        slot: Slot,
        trigger: InputTrigger,
        other_action: ActionId,
        other_slot: Slot,
    ) {
        if action == other_action && slot == other_slot {
            return;
        }
        let old = self.trigger(action, slot);
        self.set_slot(other_action, other_slot, old);
        self.set_slot(action, slot, Some(trigger));
    }

    /// Keep the new trigger and leave the other slot empty.
    pub fn overwrite(
        &mut self,
        action: ActionId,
        slot: Slot,
        trigger: InputTrigger,
        other_action: ActionId,
        other_slot: Slot,
    ) {
        if action == other_action && slot == other_slot {
            return;
        }
        self.clear_slot(other_action, other_slot);
        self.set_slot(action, slot, Some(trigger));
    }

    /// Every bound trigger for one action, Primary first.
    #[allow(dead_code)] // Used by the controls tests.
    pub fn triggers(&self, action: ActionId) -> Vec<InputTrigger> {
        let slots = self.get(action);
        [slots.primary, slots.secondary].into_iter().flatten().collect()
    }

    /// The first trigger for an action that matches this frame, if any. The
    /// ordering is Primary, then Secondary.
    pub fn pressed(&self, action: ActionId, input: &InputState) -> Option<(Slot, InputTrigger)> {
        for slot in [Slot::Primary, Slot::Secondary] {
            if let Some(trigger) = self.trigger(action, slot) {
                if trigger.pressed(input) {
                    return Some((slot, trigger));
                }
            }
        }
        None
    }
}

/// The out-of-the-box controls. Mouse side buttons and the keyboard
/// alternatives sit side by side, because some mice have no side buttons and
/// some laptops have no extra buttons at all.
///
/// Deliberate platform notes:
/// - The hub jumps use Command/Ctrl + a number, which is not a system shortcut
///   on Windows or Linux and does not clash with the usual text-editing keys.
/// - We avoid Command+H / Command+Q / Command+M (macOS hide, quit and minimize)
///   and Command+W (close window) in defaults. Command+1..5 is safe there.
/// - Wayland compositors sometimes reserve the mouse side buttons for their own
///   navigation. Alt+Left / Alt+Right remain the keyboard way in.
pub fn defaults(action: ActionId) -> ActionSlots {
    let mut slots = ActionSlots::default();
    match action {
        ActionId::NavigateBack => {
            slots.primary = Some(InputTrigger::from_mouse(MouseButton::Back));
            slots.secondary = Some(InputTrigger::from_key(Key::ArrowLeft).alt());
        }
        ActionId::NavigateForward => {
            slots.primary = Some(InputTrigger::from_mouse(MouseButton::Forward));
            slots.secondary = Some(InputTrigger::from_key(Key::ArrowRight).alt());
        }
        ActionId::GoFrontDesk => {
            slots.primary = Some(InputTrigger::from_key(Key::Num1).command());
        }
        ActionId::GoSchedule => {
            slots.primary = Some(InputTrigger::from_key(Key::Num2).command());
        }
        ActionId::GoMoney => {
            slots.primary = Some(InputTrigger::from_key(Key::Num3).command());
        }
        ActionId::GoTeam => {
            slots.primary = Some(InputTrigger::from_key(Key::Num4).command());
        }
        ActionId::GoSettings => {
            slots.primary = Some(InputTrigger::from_key(Key::Num5).command());
        }
        ActionId::NewBooking => {
            slots.primary = Some(InputTrigger::from_key(Key::N).command());
        }
        ActionId::FocusSearch => {
            slots.primary = Some(InputTrigger::from_key(Key::K).command());
            slots.secondary = Some(InputTrigger::from_key(Key::F).command());
        }
        ActionId::QuickRefresh => {
            slots.primary = Some(InputTrigger::from_key(Key::F5));
            slots.secondary = Some(InputTrigger::from_key(Key::R).command());
        }
        ActionId::Undo => {
            slots.primary = Some(InputTrigger::from_key(Key::Z).command());
        }
        ActionId::CloseModal => {
            slots.primary = Some(InputTrigger::from_key(Key::Escape));
        }
    }
    slots
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_action_has_a_default_and_a_clear_description() {
        assert_eq!(ACTIONS.len(), 12, "the controls table lists every action");
        for def in ACTIONS {
            assert!(!def.label.trim().is_empty());
            assert!(!def.hint.trim().is_empty());
            let slots = defaults(def.id);
            assert!(
                slots.primary.is_some(),
                "{} needs a working primary",
                def.label
            );
            for trigger in [slots.primary, slots.secondary].into_iter().flatten() {
                assert!(
                    trigger.key.is_some() || trigger.mouse.is_some(),
                    "{} has an empty trigger",
                    def.label
                );
                assert!(!trigger.display().trim().is_empty());
            }
        }
    }

    #[test]
    fn the_defaults_match_the_requested_controls() {
        let config = KeybindConfig::default();
        assert_eq!(
            config.trigger(ActionId::NavigateBack, Slot::Primary),
            Some(InputTrigger::from_mouse(MouseButton::Back))
        );
        assert_eq!(
            config.trigger(ActionId::NavigateBack, Slot::Secondary),
            Some(InputTrigger::from_key(Key::ArrowLeft).alt())
        );
        assert_eq!(
            config.trigger(ActionId::NavigateForward, Slot::Primary),
            Some(InputTrigger::from_mouse(MouseButton::Forward))
        );
        assert_eq!(
            config.trigger(ActionId::NavigateForward, Slot::Secondary),
            Some(InputTrigger::from_key(Key::ArrowRight).alt())
        );
        for (action, key) in [
            (ActionId::GoFrontDesk, Key::Num1),
            (ActionId::GoSchedule, Key::Num2),
            (ActionId::GoMoney, Key::Num3),
            (ActionId::GoTeam, Key::Num4),
            (ActionId::GoSettings, Key::Num5),
        ] {
            assert_eq!(
                config.trigger(action, Slot::Primary),
                Some(InputTrigger::from_key(key).command())
            );
            assert_eq!(config.trigger(action, Slot::Secondary), None);
        }
        assert_eq!(
            config.trigger(ActionId::NewBooking, Slot::Primary),
            Some(InputTrigger::from_key(Key::N).command())
        );
        assert_eq!(
            config.trigger(ActionId::FocusSearch, Slot::Primary),
            Some(InputTrigger::from_key(Key::K).command())
        );
        assert_eq!(
            config.trigger(ActionId::FocusSearch, Slot::Secondary),
            Some(InputTrigger::from_key(Key::F).command())
        );
        assert_eq!(
            config.trigger(ActionId::QuickRefresh, Slot::Primary),
            Some(InputTrigger::from_key(Key::F5))
        );
        assert_eq!(
            config.trigger(ActionId::QuickRefresh, Slot::Secondary),
            Some(InputTrigger::from_key(Key::R).command())
        );
        assert_eq!(
            config.trigger(ActionId::Undo, Slot::Primary),
            Some(InputTrigger::from_key(Key::Z).command())
        );
        assert_eq!(
            config.trigger(ActionId::CloseModal, Slot::Primary),
            Some(InputTrigger::from_key(Key::Escape))
        );
    }

    #[test]
    fn labels_name_the_keys_of_this_computer() {
        let expected_command = if cfg!(target_os = "macos") { "Cmd" } else { "Ctrl" };
        assert_eq!(
            InputTrigger::from_key(Key::K).command().display(),
            format!("{expected_command}+K")
        );
        let alt = InputTrigger::from_key(Key::ArrowLeft).alt().display();
        if cfg!(target_os = "macos") {
            assert_eq!(alt, "Option+Left");
        } else {
            assert_eq!(alt, "Alt+Left");
        }
        assert_eq!(
            InputTrigger::from_mouse(MouseButton::Back).display(),
            "Mouse 4 (Back)"
        );
        assert_eq!(
            InputTrigger::from_mouse(MouseButton::Forward).display(),
            "Mouse 5 (Forward)"
        );
        assert_eq!(
            InputTrigger::from_mouse(MouseButton::Middle).display(),
            "Mouse 3 (Middle)"
        );
        assert_eq!(
            InputTrigger::from_key(Key::N).command().shift().display(),
            format!("{expected_command}+Shift+N")
        );
    }

    #[test]
    fn the_defaults_do_not_collide_with_each_other() {
        let config = KeybindConfig::default();
        let mut seen: Vec<InputTrigger> = Vec::new();
        for def in ACTIONS {
            for trigger in config.triggers(def.id) {
                assert!(
                    !seen.contains(&trigger),
                    "{} reuses {}",
                    def.label,
                    trigger.display()
                );
                seen.push(trigger);
            }
        }
    }

    #[test]
    fn a_saved_desk_keeps_both_slots_and_cleared_actions() {
        let mut config = KeybindConfig::default();
        config.set_slot(
            ActionId::NewBooking,
            Slot::Primary,
            Some(InputTrigger::from_key(Key::F9)),
        );
        config.set_slot(
            ActionId::NewBooking,
            Slot::Secondary,
            Some(InputTrigger::from_key(Key::F10)),
        );
        config.clear(ActionId::Undo);
        let text = serde_json::to_string(&config).expect("shortcuts save");
        let back: KeybindConfig = serde_json::from_str(&text).expect("shortcuts load");
        assert_eq!(
            back.trigger(ActionId::NewBooking, Slot::Primary),
            Some(InputTrigger::from_key(Key::F9))
        );
        assert_eq!(
            back.trigger(ActionId::NewBooking, Slot::Secondary),
            Some(InputTrigger::from_key(Key::F10))
        );
        assert!(back.triggers(ActionId::Undo).is_empty(), "clear stays cleared");
    }

    #[test]
    fn an_old_controls_file_loads_as_primary_and_secondary() {
        // Exactly the shape the earlier screen wrote: a list of bindings, with
        // ctrl/cmd booleans and a separate Mac Command flag.
        let old = r#"{
            "bindings": {
                "navigate_back": [
                    {"key":"Left","ctrl":false,"cmd":false,"alt":true,"shift":false},
                    {"mouse":"back","ctrl":false,"cmd":false,"alt":false,"shift":false}
                ],
                "go_front_desk": [
                    {"key":"1","ctrl":true,"cmd":false,"alt":false,"shift":false}
                ],
                "undo": []
            }
        }"#;
        let config: KeybindConfig = serde_json::from_str(old).expect("old controls load");
        assert_eq!(
            config.trigger(ActionId::NavigateBack, Slot::Primary),
            Some(InputTrigger::from_key(Key::ArrowLeft).alt())
        );
        assert_eq!(
            config.trigger(ActionId::NavigateBack, Slot::Secondary),
            Some(InputTrigger::from_mouse(MouseButton::Back))
        );
        assert_eq!(
            config.trigger(ActionId::GoFrontDesk, Slot::Primary),
            Some(InputTrigger::from_key(Key::Num1).command())
        );
        assert!(config.triggers(ActionId::Undo).is_empty());
        // A brand-new action that the old file never heard of still works.
        assert_eq!(
            config.trigger(ActionId::QuickRefresh, Slot::Primary),
            Some(InputTrigger::from_key(Key::F5))
        );
        let empty: KeybindConfig = serde_json::from_str("{}").expect("missing field loads");
        assert!(empty.trigger(ActionId::GoSchedule, Slot::Primary).is_some());
    }

    #[test]
    fn a_conflict_can_be_swapped_or_overwritten() {
        let mut config = KeybindConfig::default();
        let clash = config
            .trigger(ActionId::GoSchedule, Slot::Primary)
            .expect("schedule has a shortcut");
        assert_eq!(
            config.conflict(ActionId::GoFrontDesk, Slot::Primary, &clash),
            Some((ActionId::GoSchedule, Slot::Primary))
        );
        // Swap: Front desk takes Ctrl/Cmd+2 and Schedule gets Front desk's old
        // Ctrl/Cmd+1, so both keep a way in.
        config.swap_slots(
            ActionId::GoFrontDesk,
            Slot::Primary,
            clash.clone(),
            ActionId::GoSchedule,
            Slot::Primary,
        );
        assert_eq!(
            config.trigger(ActionId::GoFrontDesk, Slot::Primary),
            Some(clash.clone())
        );
        assert_eq!(
            config.trigger(ActionId::GoSchedule, Slot::Primary),
            Some(InputTrigger::from_key(Key::Num1).command())
        );
        // The combination now belongs to Front desk, so Schedule sees it as
        // the owner and does not also keep a copy.
        assert_eq!(
            config.conflict(ActionId::GoSchedule, Slot::Primary, &clash),
            Some((ActionId::GoFrontDesk, Slot::Primary))
        );

        // Overwrite: the captured action keeps the key and the other Slot is
        // emptied instead of silently keeping a duplicate.
        let undo = config
            .trigger(ActionId::Undo, Slot::Primary)
            .expect("undo has a shortcut");
        config.overwrite(
            ActionId::GoMoney,
            Slot::Secondary,
            undo.clone(),
            ActionId::Undo,
            Slot::Primary,
        );
        assert_eq!(
            config.trigger(ActionId::GoMoney, Slot::Secondary),
            Some(undo.clone())
        );
        assert_eq!(config.trigger(ActionId::Undo, Slot::Primary), None);
    }

    #[test]
    fn primary_and_secondary_of_one_action_must_differ() {
        let mut config = KeybindConfig::default();
        let primary = config
            .trigger(ActionId::FocusSearch, Slot::Primary)
            .expect("focus search has a primary");
        assert_eq!(
            config.conflict(ActionId::FocusSearch, Slot::Secondary, &primary),
            Some((ActionId::FocusSearch, Slot::Primary))
        );
        let secondary = config
            .trigger(ActionId::FocusSearch, Slot::Secondary)
            .expect("focus search has a secondary");
        config.swap_slots(
            ActionId::FocusSearch,
            Slot::Secondary,
            primary.clone(),
            ActionId::FocusSearch,
            Slot::Primary,
        );
        assert_eq!(
            config.trigger(ActionId::FocusSearch, Slot::Secondary),
            Some(primary)
        );
        assert_eq!(
            config.trigger(ActionId::FocusSearch, Slot::Primary),
            Some(secondary)
        );
    }

    #[test]
    fn reset_all_brings_the_defaults_back() {
        let mut config = KeybindConfig::default();
        config.clear(ActionId::Undo);
        config.set_slot(
            ActionId::FocusSearch,
            Slot::Primary,
            Some(InputTrigger::from_key(Key::F3)),
        );
        config.reset_all();
        assert_eq!(config.triggers(ActionId::Undo).len(), 1);
        assert_eq!(
            config.trigger(ActionId::FocusSearch, Slot::Primary),
            Some(InputTrigger::from_key(Key::K).command())
        );
    }

    #[test]
    fn a_capture_ignores_escape_and_reads_extra_mouse_buttons() {
        use egui::{Event, RawInput};
        let mut raw = RawInput::default();
        raw.events.push(Event::Key {
            key: Key::Escape,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::default(),
        });
        let ctx = egui::Context::default();
        let _ = ctx.run(raw, |_| {});
        let input = ctx.input(|i| i.clone());
        assert_eq!(
            trigger_from_input(&input),
            None,
            "Escape cancels instead of binding"
        );

        for (button, expected) in [
            (PointerButton::Extra1, MouseButton::Back),
            (PointerButton::Extra2, MouseButton::Forward),
            (PointerButton::Middle, MouseButton::Middle),
        ] {
            let mut raw = RawInput::default();
            raw.events.push(Event::PointerButton {
                pos: egui::Pos2::ZERO,
                button,
                pressed: true,
                modifiers: Modifiers::default(),
            });
            let ctx = egui::Context::default();
            let _ = ctx.run(raw, |_| {});
            let input = ctx.input(|i| i.clone());
            assert_eq!(
                trigger_from_input(&input),
                Some(InputTrigger::from_mouse(expected))
            );
        }
    }

    #[test]
    fn typing_guard_lets_command_through_but_never_plain_keys() {
        let command_k = InputTrigger::from_key(Key::K).command();
        let plain_k = InputTrigger::from_key(Key::K);
        let f5 = InputTrigger::from_key(Key::F5);
        let back_button = InputTrigger::from_mouse(MouseButton::Back);
        let escape = InputTrigger::from_key(Key::Escape);
        let undo = InputTrigger::from_key(Key::Z).command();

        assert!(allowed_while_typing(ActionId::FocusSearch, &command_k));
        assert!(!allowed_while_typing(ActionId::FocusSearch, &plain_k));
        assert!(!allowed_while_typing(ActionId::QuickRefresh, &f5));
        assert!(!allowed_while_typing(ActionId::NavigateBack, &back_button));
        assert!(!allowed_while_typing(ActionId::CloseModal, &escape));
        // Command+Z belongs to the text box, not to the desk snapshot.
        assert!(!allowed_while_typing(ActionId::Undo, &undo));
        // A different Command combination still reaches the desk.
        assert!(allowed_while_typing(ActionId::NewBooking, &command_k));
    }

    #[test]
    fn a_capture_normalizes_ctrl_to_command() {
        use egui::{Event, RawInput};
        let mut raw = RawInput::default();
        raw.events.push(Event::Key {
            key: Key::K,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers {
                ctrl: true,
                command: true,
                ..Default::default()
            },
        });
        let ctx = egui::Context::default();
        let _ = ctx.run(raw, |_| {});
        let input = ctx.input(|i| i.clone());
        let trigger = trigger_from_input(&input).expect("the key press is captured");
        assert!(trigger.command);
        assert!(!trigger.alt);
        assert!(!trigger.shift);
    }
}
