//! Global hotkey registration.

use anyhow::{Context, Result};
use global_hotkey::hotkey::{Code, HotKey, Modifiers};
use global_hotkey::GlobalHotKeyManager;

pub fn default_hotkey() -> HotKey {
    let mods = if cfg!(target_os = "macos") { Modifiers::META } else { Modifiers::CONTROL };
    HotKey::new(Some(mods | Modifiers::SHIFT), Code::Digit2)
}

/// Human-readable form for the menu and logs.
pub fn describe(hotkey: &HotKey) -> String {
    let mut parts = Vec::new();
    let m = hotkey.mods;
    let mac = cfg!(target_os = "macos");
    if m.contains(Modifiers::CONTROL) {
        parts.push(if mac { "⌃" } else { "Ctrl" });
    }
    if m.contains(Modifiers::ALT) {
        parts.push(if mac { "⌥" } else { "Alt" });
    }
    if m.contains(Modifiers::SHIFT) {
        parts.push(if mac { "⇧" } else { "Shift" });
    }
    if m.contains(Modifiers::META) {
        parts.push(if mac { "⌘" } else { "Super" });
    }
    let key = hotkey.key.to_string();
    let key = key.strip_prefix("Digit").or_else(|| key.strip_prefix("Key")).unwrap_or(&key).to_owned();
    if mac {
        format!("{}{key}", parts.concat())
    } else {
        parts.push(&key);
        parts.join("+")
    }
}

pub fn parse(spec: Option<&str>) -> Result<HotKey> {
    match spec {
        None => Ok(default_hotkey()),
        Some(s) => s.parse::<HotKey>().with_context(|| format!("invalid hotkey '{s}'")),
    }
}

/// Register the hotkey. The manager must stay alive for it to keep working.
pub fn register(hotkey: HotKey) -> Result<GlobalHotKeyManager> {
    let manager = GlobalHotKeyManager::new().context("starting the global hotkey manager")?;
    manager
        .register(hotkey)
        .with_context(|| format!("registering {} (is another app using it?)", describe(&hotkey)))?;
    Ok(manager)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_and_describes() {
        let hk = parse(Some("ctrl+shift+2")).unwrap();
        assert_eq!(hk.key, Code::Digit2);
        let d = describe(&hk);
        assert!(d.contains('2'));
        assert!(parse(Some("not a hotkey")).is_err());
    }
}
