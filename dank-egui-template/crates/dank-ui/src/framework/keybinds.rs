use egui::{Context, Key};
use std::collections::BTreeMap;

/// How a dynamic keybind behaves when pressed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeybindMode {
    Toggle,
    Hold,
    Action,
}

/// Registered dynamic keybind record.
#[derive(Debug, Clone)]
pub struct KeybindEntry {
    pub id: String,
    pub plugin_id: String,
    pub label: String,
    pub key: Option<Key>,
    pub mode: KeybindMode,
    /// `false` when its owning plugin is temporarily unloaded (preserves `key` across unload/reload!).
    pub active: bool,
}

/// Event fired when a registered keybind activates during [`KeybindRegistry::poll`].
#[derive(Debug, Clone)]
pub struct KeybindTrigger {
    pub id: String,
    pub plugin_id: String,
    pub mode: KeybindMode,
    pub held: bool,
}

/// Currently hovered bindable GUI element (captured during frame layout).
#[derive(Debug, Clone)]
struct HoverTarget {
    id: String,
    plugin_id: String,
    label: String,
    mode: KeybindMode,
}

/// Confirmation request emitted when the user presses a key while hovering any bindable GUI element.
#[derive(Debug, Clone)]
pub struct PendingHoverBind {
    pub id: String,
    pub plugin_id: String,
    pub label: String,
    pub mode: KeybindMode,
    pub proposed_key: Key,
    pub existing_key: Option<Key>,
    pub conflict_id: Option<String>,
    pub conflict_label: Option<String>,
}

/// Returns `true` for keys suitable for quick hover-to-keybind assignment (skips bare navigation keys).
pub fn is_hover_bindable_key(key: Key) -> bool {
    !matches!(
        key,
        Key::Escape
            | Key::Enter
            | Key::Tab
            | Key::Space
            | Key::Backspace
            | Key::Delete
            | Key::ArrowUp
            | Key::ArrowDown
            | Key::ArrowLeft
            | Key::ArrowRight
            | Key::Copy
            | Key::Cut
            | Key::Paste
    )
}

/// Dynamic runtime keybind registry with explicit click-capture, **universal hover-to-keybind**,
/// conflict detection, and TextEdit focus safety.
#[derive(Debug, Default)]
pub struct KeybindRegistry {
    binds: BTreeMap<String, KeybindEntry>,
    capturing_id: Option<String>,
    hovered_this_frame: Option<HoverTarget>,
    hovered_last_frame: Option<HoverTarget>,
    pending_hover_bind: Option<PendingHoverBind>,
    /// Set to `true` by the host while any modal/overlay is open so hover-bind doesn't trigger behind modals.
    pub suppress_hover_bind: bool,
    /// Suppresses local key polling for N frames (e.g., right after a global OS hotkey restores the window).
    suppress_poll_frames: u8,
}

impl KeybindRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register(
        &mut self,
        id: impl Into<String>,
        plugin_id: impl Into<String>,
        label: impl Into<String>,
        default_key: Option<Key>,
        mode: KeybindMode,
    ) {
        let id = id.into();
        if let Some(existing) = self.binds.get_mut(&id) {
            // Preserve user's assigned keybind across hot-unload / hot-reload!
            existing.plugin_id = plugin_id.into();
            existing.label = label.into();
            existing.mode = mode;
            existing.active = true;
        } else {
            self.binds.insert(
                id.clone(),
                KeybindEntry {
                    id,
                    plugin_id: plugin_id.into(),
                    label: label.into(),
                    key: default_key,
                    mode,
                    active: true,
                },
            );
        }
    }

    /// Marks all keybinds owned by `plugin_id` active or dormant without wiping user-assigned keys.
    pub fn set_plugin_active(&mut self, plugin_id: &str, active: bool) {
        if !active {
            if let Some(cap) = &self.capturing_id {
                if self.binds.get(cap).is_some_and(|b| b.plugin_id == plugin_id) {
                    self.capturing_id = None;
                }
            }
            if self
                .pending_hover_bind
                .as_ref()
                .is_some_and(|p| p.plugin_id == plugin_id)
            {
                self.pending_hover_bind = None;
            }
        }
        for b in self.binds.values_mut() {
            if b.plugin_id == plugin_id {
                b.active = active;
            }
        }
    }

    pub fn unregister_plugin(&mut self, plugin_id: &str) {
        self.set_plugin_active(plugin_id, false);
    }

    pub fn get(&self, id: &str) -> Option<&KeybindEntry> {
        self.binds.get(id)
    }

    pub fn key_of(&self, id: &str) -> Option<Key> {
        self.binds.get(id).and_then(|b| b.key)
    }

    pub fn set_key(&mut self, id: &str, key: Option<Key>) {
        if let Some(b) = self.binds.get_mut(id) {
            b.key = key;
        }
    }

    pub fn is_capturing(&self, id: &str) -> bool {
        self.capturing_id.as_deref() == Some(id)
    }

    pub fn is_capturing_any(&self) -> bool {
        self.capturing_id.is_some()
    }

    pub fn start_capture(&mut self, id: impl Into<String>) {
        let id = id.into();
        if self.capturing_id.as_deref() == Some(id.as_str()) {
            self.capturing_id = None;
        } else {
            self.capturing_id = Some(id);
        }
    }

    /// Call during UI rendering when ANY hover-bindable element (sidebar tab, toggle, button, card)
    /// is hovered by the pointer. Pressing a key while hovering opens the Bind Confirmation modal!
    pub fn report_hovered(
        &mut self,
        id: impl Into<String>,
        plugin_id: impl Into<String>,
        label: impl Into<String>,
        mode: KeybindMode,
    ) {
        self.hovered_this_frame = Some(HoverTarget {
            id: id.into(),
            plugin_id: plugin_id.into(),
            label: label.into(),
            mode,
        });
    }

    /// Extracts the hovered target reported during this frame (handy for merging scoped registries).
    pub fn take_hovered_target(&mut self) -> Option<(String, String, String, KeybindMode)> {
        self.hovered_this_frame
            .take()
            .map(|h| (h.id, h.plugin_id, h.label, h.mode))
    }

    /// Returns the active hover-bind confirmation prompt if waiting for user approval.
    pub fn pending_hover_bind(&self) -> Option<&PendingHoverBind> {
        self.pending_hover_bind.as_ref()
    }

    /// Confirms the pending hover-bind (reassigning from any conflicting target) and returns `(label, key)`.
    pub fn confirm_hover_bind(&mut self) -> Option<(String, Key)> {
        let pending = self.pending_hover_bind.take()?;
        if let Some(cid) = pending.conflict_id {
            if let Some(other) = self.binds.get_mut(&cid) {
                other.key = None;
            }
        }
        self.register(
            pending.id.clone(),
            pending.plugin_id,
            pending.label.clone(),
            Some(pending.proposed_key),
            pending.mode,
        );
        self.set_key(&pending.id, Some(pending.proposed_key));
        Some((pending.label, pending.proposed_key))
    }

    /// Unbinds the target referenced by the pending hover-bind prompt.
    pub fn unbind_pending_hover_target(&mut self) -> Option<String> {
        let pending = self.pending_hover_bind.take()?;
        self.set_key(&pending.id, None);
        Some(pending.label)
    }

    /// Cancels the pending hover-bind confirmation modal.
    pub fn cancel_hover_bind(&mut self) {
        self.pending_hover_bind = None;
    }

    /// Suppresses local key polling for `frames` frames (prevents double-trigger or accidental hover-bind
    /// on the frame a global OS hotkey restores & focuses the window).
    pub fn suppress_next_frames(&mut self, frames: u8) {
        self.suppress_poll_frames = self.suppress_poll_frames.max(frames);
    }

    /// Registers a keybind loaded from a saved profile (`Documents/dank/profiles/*.cfg`),
    /// explicitly applying `saved_key` even if the entry was already registered with a default.
    pub fn register_restored(
        &mut self,
        id: impl Into<String>,
        plugin_id: impl Into<String>,
        label: impl Into<String>,
        saved_key: Option<Key>,
        mode: KeybindMode,
    ) {
        let id = id.into();
        let pid = plugin_id.into();
        let lbl = label.into();
        if let Some(existing) = self.binds.get_mut(&id) {
            existing.key = saved_key;
            existing.mode = mode;
            if !lbl.is_empty() {
                existing.label = lbl;
            }
        } else {
            self.binds.insert(
                id.clone(),
                KeybindEntry {
                    id,
                    plugin_id: pid,
                    label: lbl,
                    key: saved_key,
                    mode,
                    active: true,
                },
            );
        }
    }

    pub fn iter(&self) -> impl Iterator<Item = &KeybindEntry> {
        self.binds.values().filter(|b| b.active)
    }

    /// Iterates ALL registered keybinds (including dormant binds for unloaded plugins) for profile saving.
    pub fn iter_all(&self) -> impl Iterator<Item = &KeybindEntry> {
        self.binds.values()
    }

    /// Processes click-capture, hover-to-keybind interception, and regular hotkey dispatch.
    pub fn poll(&mut self, ctx: &Context) -> Vec<KeybindTrigger> {
        // Rotate hover tracking from previous frame's layout
        self.hovered_last_frame = self.hovered_this_frame.take();
        let mut triggers = Vec::new();

        if self.suppress_poll_frames > 0 {
            self.suppress_poll_frames -= 1;
            return triggers;
        }

        // 1. If confirmation modal is currently showing, suppress regular hotkeys
        if self.pending_hover_bind.is_some() {
            return triggers;
        }

        // 2. Handle explicit click-capture ("Press Key...")
        if let Some(cap_id) = self.capturing_id.clone() {
            let mut captured = None;
            ctx.input(|i| {
                for ev in &i.events {
                    if let egui::Event::Key {
                        key,
                        pressed: true,
                        ..
                    } = ev
                    {
                        captured = Some(*key);
                        break;
                    }
                }
            });
            if let Some(k) = captured {
                if let Some(b) = self.binds.get_mut(&cap_id) {
                    b.key = if k == Key::Escape { None } else { Some(k) };
                }
                self.capturing_id = None;
            }
            return triggers;
        }

        // 3. Do not intercept or fire hotkeys while typing in any TextEdit
        if ctx.wants_keyboard_input() {
            return triggers;
        }

        // 4. Universal Hover-to-Keybind: if pointer is hovering a bindable element & user presses a key,
        //    ask for confirmation instead of firing!
        if !self.suppress_hover_bind {
            if let Some(target) = self.hovered_last_frame.clone() {
                let mut pressed_key = None;
                ctx.input(|i| {
                    for ev in &i.events {
                        if let egui::Event::Key {
                            key,
                            pressed: true,
                            repeat: false,
                            ..
                        } = ev
                        {
                            if is_hover_bindable_key(*key) {
                                pressed_key = Some(*key);
                                break;
                            }
                        }
                    }
                });

                if let Some(k) = pressed_key {
                    let existing_key = self.key_of(&target.id);
                    // Find if another active element currently uses `k`
                    let conflict = self
                        .binds
                        .values()
                        .find(|b| b.active && b.id != target.id && b.key == Some(k))
                        .map(|b| (b.id.clone(), b.label.clone()));
                    self.pending_hover_bind = Some(PendingHoverBind {
                        id: target.id,
                        plugin_id: target.plugin_id,
                        label: target.label,
                        mode: target.mode,
                        proposed_key: k,
                        existing_key,
                        conflict_id: conflict.as_ref().map(|(id, _)| id.clone()),
                        conflict_label: conflict.map(|(_, lbl)| lbl),
                    });
                    return triggers;
                }
            }
        }

        // 5. Normal hotkey polling (active binds only)
        ctx.input(|i| {
            for bind in self.binds.values().filter(|b| b.active) {
                let Some(key) = bind.key else {
                    continue;
                };
                match bind.mode {
                    KeybindMode::Toggle | KeybindMode::Action => {
                        if i.key_pressed(key) {
                            triggers.push(KeybindTrigger {
                                id: bind.id.clone(),
                                plugin_id: bind.plugin_id.clone(),
                                mode: bind.mode,
                                held: true,
                            });
                        }
                    }
                    KeybindMode::Hold => {
                        triggers.push(KeybindTrigger {
                            id: bind.id.clone(),
                            plugin_id: bind.plugin_id.clone(),
                            mode: bind.mode,
                            held: i.key_down(key),
                        });
                    }
                }
            }
        });

        triggers
    }
}
