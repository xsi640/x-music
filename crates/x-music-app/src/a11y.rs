use std::collections::{HashMap, HashSet};

use gpui::{FocusHandle, KeyDownEvent};

/// Stable identity for a focusable control. Keys must describe the control's
/// business role or data identity rather than its position in a render pass.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum FocusKey {
    Named(&'static str),
    Scoped { namespace: &'static str, id: String },
}

impl FocusKey {
    pub const fn named(name: &'static str) -> Self {
        Self::Named(name)
    }

    pub fn scoped(namespace: &'static str, id: impl Into<String>) -> Self {
        Self::Scoped {
            namespace,
            id: id.into(),
        }
    }
}

impl From<&'static str> for FocusKey {
    fn from(name: &'static str) -> Self {
        Self::named(name)
    }
}

/// Persistent map of business keys to GPUI focus handles.
///
/// Entries survive re-renders, theme/locale changes, and responsive layout
/// changes. Callers remove entries only when the matching control can no
/// longer be rendered (for example when its route closes or its item is
/// deleted).
#[derive(Default)]
pub struct FocusRegistry {
    handles: HashMap<FocusKey, FocusHandle>,
}

impl FocusRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn get_or_insert_with(
        &mut self,
        key: FocusKey,
        create: impl FnOnce() -> FocusHandle,
    ) -> FocusHandle {
        self.handles.entry(key).or_insert_with(create).clone()
    }

    pub fn get(&self, key: &FocusKey) -> Option<&FocusHandle> {
        self.handles.get(key)
    }

    pub fn remove(&mut self, key: &FocusKey) -> Option<FocusHandle> {
        self.handles.remove(key)
    }

    pub fn retain(&mut self, keep: &HashSet<FocusKey>) {
        self.handles.retain(|key, _| keep.contains(key));
    }

    pub fn retain_where(&mut self, mut keep: impl FnMut(&FocusKey) -> bool) {
        self.handles.retain(|key, _| keep(key));
    }

    pub fn len(&self) -> usize {
        self.handles.len()
    }

    pub fn is_empty(&self) -> bool {
        self.handles.is_empty()
    }
}

/// Whether a raw key-down event should activate a custom focusable control.
///
/// Enter and Space are accepted with or without Shift. Held repeats and
/// shortcuts carrying command modifiers are ignored so text input, navigation,
/// and application shortcuts retain their meaning.
pub fn is_activation_key(event: &KeyDownEvent) -> bool {
    let stroke = &event.keystroke;
    !event.is_held
        && matches!(stroke.key.as_str(), "enter" | "space")
        && !stroke.modifiers.control
        && !stroke.modifiers.alt
        && !stroke.modifiers.platform
        && !stroke.modifiers.function
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::Keystroke;

    fn key_event(source: &'static str, is_held: bool) -> KeyDownEvent {
        KeyDownEvent {
            keystroke: Keystroke::parse(source).expect("test keystroke should parse"),
            is_held,
            prefer_character_input: false,
        }
    }

    #[test]
    fn activation_key_accepts_enter_and_space() {
        assert!(is_activation_key(&key_event("enter", false)));
        assert!(is_activation_key(&key_event("space", false)));
        assert!(is_activation_key(&key_event("shift-enter", false)));
        assert!(is_activation_key(&key_event("shift-space", false)));
    }

    #[test]
    fn activation_key_rejects_modifiers_and_key_repeats() {
        for stroke in [
            "ctrl-enter",
            "alt-space",
            "cmd-enter",
            "fn-space",
            "ctrl-alt-enter",
        ] {
            assert!(!is_activation_key(&key_event(stroke, false)), "{stroke}");
        }
        assert!(!is_activation_key(&key_event("enter", true)));
        assert!(!is_activation_key(&key_event("space", true)));
        assert!(!is_activation_key(&key_event("a", false)));
        assert!(!is_activation_key(&key_event("shift-a", false)));
    }

    #[test]
    fn focus_keys_use_business_identity() {
        assert_eq!(
            FocusKey::named("player.play"),
            FocusKey::from("player.play")
        );
        assert_ne!(
            FocusKey::named("player.play"),
            FocusKey::named("player.next")
        );
        assert_eq!(
            FocusKey::scoped("playlist-row", "playlist-42"),
            FocusKey::scoped("playlist-row", String::from("playlist-42"))
        );
        assert_ne!(
            FocusKey::scoped("track-row", "track-1"),
            FocusKey::scoped("track-row", "track-2")
        );
        assert_ne!(
            FocusKey::scoped("track-row", "track-1"),
            FocusKey::scoped("queue-row", "track-1")
        );

        let keys: HashSet<FocusKey> = [
            FocusKey::named("player.play"),
            FocusKey::scoped("playlist-row", "playlist-42"),
        ]
        .into_iter()
        .collect();
        assert_eq!(keys.len(), 2);
    }
}
