//! Keyboard shortcuts: how they are shown, and which ones Snipr accepts.
//!
//! Keys are identified by their W3C `code` name (`KeyA`, `Digit2`, `F9`,
//! `ArrowUp`, ...), which is what both winit's `KeyCode` (via `Debug`) and
//! global-hotkey's `Code` (via `Display`) produce, so the recorder window and
//! the hotkey registration agree without depending on each other.

/// Modifier keys held for a shortcut.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Mods {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    /// ⌘ on macOS, the Windows key on Windows, Super on Linux.
    pub meta: bool,
}

impl Mods {
    pub fn count(&self) -> usize {
        [self.ctrl, self.alt, self.shift, self.meta].iter().filter(|&&m| m).count()
    }

    pub fn is_empty(&self) -> bool {
        self.count() == 0
    }
}

const MAC: bool = cfg!(target_os = "macos");

/// Labels for the held modifiers, in the platform's usual order:
/// `⌃ ⌥ ⇧ ⌘` on macOS, `Ctrl Alt Shift Win` on Windows, `Ctrl Alt Shift Super`
/// on Linux.
pub fn modifier_labels(m: Mods) -> Vec<&'static str> {
    let meta = if MAC {
        "⌘"
    } else if cfg!(windows) {
        "Win"
    } else {
        "Super"
    };
    let all = [
        (m.ctrl, if MAC { "⌃" } else { "Ctrl" }),
        (m.alt, if MAC { "⌥" } else { "Alt" }),
        (m.shift, if MAC { "⇧" } else { "Shift" }),
        (m.meta, meta),
    ];
    all.iter().filter(|(on, _)| *on).map(|&(_, l)| l).collect()
}

/// True for codes of the modifier keys themselves (they never end a shortcut).
pub fn is_modifier_key(code: &str) -> bool {
    matches!(
        code,
        "ShiftLeft"
            | "ShiftRight"
            | "ControlLeft"
            | "ControlRight"
            | "AltLeft"
            | "AltRight"
            | "MetaLeft"
            | "MetaRight"
            | "SuperLeft"
            | "SuperRight"
            | "Hyper"
            | "Super"
            | "Meta"
            | "Fn"
            | "FnLock"
            | "CapsLock"
            | "NumLock"
    )
}

/// Keys that are fine as a shortcut with any modifiers, or none: they don't
/// type anything.
fn is_standalone_key(code: &str) -> bool {
    matches!(code, "PrintScreen" | "Pause" | "ScrollLock" | "Insert" | "Help")
        || code.strip_prefix('F').is_some_and(|n| n.parse::<u8>().is_ok_and(|n| (1..=24).contains(&n)))
}

/// Short, human label for a key code: `KeyT` → `T`, `Digit2` → `2`,
/// `ArrowUp` → `↑`, `Space` → `Space`.
pub fn key_label(code: &str) -> String {
    if let Some(c) = code.strip_prefix("Key").filter(|s| s.len() == 1) {
        return c.to_owned();
    }
    if let Some(d) = code.strip_prefix("Digit").filter(|s| s.len() == 1) {
        return d.to_owned();
    }
    if let Some(n) = code.strip_prefix("Numpad").filter(|s| s.len() == 1) {
        return format!("Num {n}");
    }
    let label = match code {
        "ArrowUp" => "↑",
        "ArrowDown" => "↓",
        "ArrowLeft" => "←",
        "ArrowRight" => "→",
        "Minus" => "-",
        "Equal" => "=",
        "BracketLeft" => "[",
        "BracketRight" => "]",
        "Backslash" | "IntlBackslash" => "\\",
        "Semicolon" => ";",
        "Quote" => "'",
        "Backquote" => "`",
        "Comma" => ",",
        "Period" => ".",
        "Slash" => "/",
        "Space" => "Space",
        "Tab" => "Tab",
        "Enter" | "NumpadEnter" if MAC => "⏎",
        "Enter" | "NumpadEnter" => "Enter",
        "Backspace" if MAC => "⌫",
        "Backspace" => "Backspace",
        "Delete" if MAC => "⌦",
        "Delete" => "Delete",
        "Escape" if MAC => "⎋",
        "Escape" => "Esc",
        "PageUp" => "Page Up",
        "PageDown" => "Page Down",
        "PrintScreen" => "Print Screen",
        "ScrollLock" => "Scroll Lock",
        "NumpadAdd" => "Num +",
        "NumpadSubtract" => "Num -",
        "NumpadMultiply" => "Num *",
        "NumpadDivide" => "Num /",
        "NumpadDecimal" => "Num .",
        other => other,
    };
    label.to_owned()
}

/// One label per key, in order: what the recorder draws as keycaps.
pub fn keycaps(m: Mods, code: Option<&str>) -> Vec<String> {
    let mut caps: Vec<String> = modifier_labels(m).into_iter().map(str::to_owned).collect();
    if let Some(c) = code {
        caps.push(key_label(c));
    }
    caps
}

/// The shortcut as text: `⌃⌥T` on macOS, `Ctrl+Alt+T` elsewhere.
pub fn describe(m: Mods, code: &str) -> String {
    let caps = keycaps(m, Some(code));
    if MAC {
        // Multi-letter keys (Space, F9) read better with a thin gap.
        let (mods, key) = caps.split_at(caps.len() - 1);
        let sep = if key[0].chars().count() > 1 && !mods.is_empty() { " " } else { "" };
        format!("{}{sep}{}", mods.concat(), key[0])
    } else {
        caps.join("+")
    }
}

/// Why a key combination can't be Snipr's shortcut.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rejection {
    /// Esc cancels the recorder (and closes the overlay).
    Escape,
    /// Typing keys need two modifiers, so the shortcut can't swallow normal
    /// typing or common app shortcuts like ⌘C / Ctrl+C.
    NeedsModifiers,
}

impl Rejection {
    pub fn message(self) -> &'static str {
        match self {
            Rejection::Escape => "Esc can't be used. It cancels a capture.",
            Rejection::NeedsModifiers if MAC => {
                "Use two modifiers, like ⇧⌘ or ⌃⌥, so it doesn't clash with typing or app shortcuts."
            }
            Rejection::NeedsModifiers => {
                "Use two modifiers, like Ctrl+Shift or Ctrl+Alt, so it doesn't clash with typing or app shortcuts."
            }
        }
    }
}

/// Check a complete combination (`code` must not be a modifier key).
///
/// - Function keys, Print Screen, Pause, Scroll Lock, Insert and Help work
///   with any modifiers, or none.
/// - Every other key needs at least two modifiers, one of them not Shift.
/// - Esc is never allowed.
pub fn validate(m: Mods, code: &str) -> Result<(), Rejection> {
    if code == "Escape" {
        return Err(Rejection::Escape);
    }
    if is_standalone_key(code) {
        return Ok(());
    }
    let non_shift = [m.ctrl, m.alt, m.meta].iter().filter(|&&b| b).count();
    if m.count() >= 2 && non_shift >= 1 {
        Ok(())
    } else {
        Err(Rejection::NeedsModifiers)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CMD_SHIFT: Mods = Mods { ctrl: false, alt: false, shift: true, meta: true };
    const CTRL: Mods = Mods { ctrl: true, alt: false, shift: false, meta: false };
    const SHIFT: Mods = Mods { ctrl: false, alt: false, shift: true, meta: false };

    #[test]
    fn labels() {
        assert_eq!(key_label("KeyT"), "T");
        assert_eq!(key_label("Digit2"), "2");
        assert_eq!(key_label("F12"), "F12");
        assert_eq!(key_label("ArrowLeft"), "←");
        assert_eq!(key_label("Numpad5"), "Num 5");
        assert_eq!(key_label("Slash"), "/");
    }

    #[test]
    fn modifier_order_and_count() {
        let all = Mods { ctrl: true, alt: true, shift: true, meta: true };
        assert_eq!(all.count(), 4);
        assert_eq!(modifier_labels(all).len(), 4);
        assert!(Mods::default().is_empty());
        let caps = keycaps(CMD_SHIFT, Some("Digit2"));
        assert_eq!(caps.len(), 3);
        assert_eq!(caps.last().unwrap(), "2");
    }

    #[test]
    fn describe_formats() {
        let d = describe(CMD_SHIFT, "Digit2");
        if MAC {
            assert_eq!(d, "⇧⌘2");
            assert_eq!(describe(CMD_SHIFT, "F9"), "⇧⌘ F9");
        } else {
            assert!(d.starts_with("Shift+") && d.ends_with("+2"));
        }
        assert_eq!(describe(Mods::default(), "F9"), "F9");
    }

    #[test]
    fn validation() {
        assert_eq!(validate(CMD_SHIFT, "Digit2"), Ok(()));
        assert_eq!(validate(Mods { ctrl: true, alt: true, ..Mods::default() }, "KeyT"), Ok(()));
        // Plain typing and single-modifier app shortcuts are refused.
        assert_eq!(validate(Mods::default(), "KeyT"), Err(Rejection::NeedsModifiers));
        assert_eq!(validate(SHIFT, "KeyT"), Err(Rejection::NeedsModifiers));
        assert_eq!(validate(CTRL, "KeyC"), Err(Rejection::NeedsModifiers));
        assert_eq!(validate(SHIFT, "Space"), Err(Rejection::NeedsModifiers));
        // Shift plus a real modifier is fine.
        assert_eq!(validate(Mods { alt: true, shift: true, ..Mods::default() }, "KeyX"), Ok(()));
        // Function keys don't type, so they work on their own.
        assert_eq!(validate(Mods::default(), "F9"), Ok(()));
        assert_eq!(validate(CTRL, "PrintScreen"), Ok(()));
        assert_eq!(validate(Mods::default(), "F25"), Err(Rejection::NeedsModifiers));
        // Esc is reserved, even with modifiers.
        assert_eq!(validate(CMD_SHIFT, "Escape"), Err(Rejection::Escape));
    }

    #[test]
    fn modifier_keys() {
        assert!(is_modifier_key("ShiftLeft"));
        assert!(is_modifier_key("SuperRight"));
        assert!(!is_modifier_key("KeyA"));
    }
}
