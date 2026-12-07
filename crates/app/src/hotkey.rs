//! The global capture shortcut: parsing, checking, describing and
//! (re-)registering it.

use std::str::FromStr;

use anyhow::{anyhow, Context, Result};
use global_hotkey::hotkey::{Code, HotKey, Modifiers};
use global_hotkey::GlobalHotKeyManager;
use snip_core::keys::{self, Mods};

pub fn default_hotkey() -> HotKey {
    let mods = if cfg!(target_os = "macos") { Modifiers::META } else { Modifiers::CONTROL };
    HotKey::new(Some(mods | Modifiers::SHIFT), Code::Digit2)
}

pub fn mods_of(hotkey: &HotKey) -> Mods {
    let m = hotkey.mods;
    Mods {
        ctrl: m.contains(Modifiers::CONTROL),
        alt: m.contains(Modifiers::ALT),
        shift: m.contains(Modifiers::SHIFT),
        meta: m.contains(Modifiers::META),
    }
}

/// Human-readable form for the menu, toasts and logs: `⇧⌘2`, `Ctrl+Shift+2`.
pub fn describe(hotkey: &HotKey) -> String {
    keys::describe(mods_of(hotkey), &hotkey.key.to_string())
}

/// Build a hotkey from recorded modifiers and a W3C key code name, checking
/// that Snipr accepts it. The error is a sentence for the user.
pub fn from_parts(mods: Mods, code: &str) -> Result<HotKey, String> {
    keys::validate(mods, code).map_err(|r| r.message().to_owned())?;
    let code = Code::from_str(code).map_err(|_| "That key can't be used in a shortcut.".to_owned())?;
    let mut m = Modifiers::empty();
    m.set(Modifiers::CONTROL, mods.ctrl);
    m.set(Modifiers::ALT, mods.alt);
    m.set(Modifiers::SHIFT, mods.shift);
    m.set(Modifiers::META, mods.meta);
    Ok(HotKey::new(Some(m), code))
}

/// Parse a hotkey from the command line or the settings file
/// (`ctrl+shift+2`, `shift+meta+Digit2`, `f9`) and check it.
pub fn parse(spec: &str) -> Result<HotKey> {
    let hk = spec.parse::<HotKey>().with_context(|| format!("invalid hotkey '{spec}'"))?;
    keys::validate(mods_of(&hk), &hk.key.to_string())
        .map_err(|r| anyhow!("hotkey '{spec}' can't be used: {}", r.message()))?;
    Ok(hk)
}

/// The text form saved in the settings file; [`parse`] reads it back.
pub fn to_setting(hotkey: &HotKey) -> String {
    hotkey.into_string()
}

/// Owns the OS registration of the capture shortcut.
pub struct Hotkeys {
    manager: GlobalHotKeyManager,
    /// The shortcut in use (registered unless suspended).
    current: Option<HotKey>,
    registered: bool,
}

impl Hotkeys {
    pub fn new() -> Result<Self> {
        let manager = GlobalHotKeyManager::new().context("starting the global hotkey manager")?;
        Ok(Self { manager, current: None, registered: false })
    }

    pub fn current(&self) -> Option<HotKey> {
        self.current
    }

    /// Register `hotkey` in place of the current one. On failure (usually
    /// another app has it) nothing is registered and the old shortcut stays
    /// `current`, ready for [`resume`](Self::resume).
    pub fn set(&mut self, hotkey: HotKey) -> Result<()> {
        self.suspend();
        self.manager
            .register(hotkey)
            .with_context(|| format!("{} is already used by another app", describe(&hotkey)))?;
        self.current = Some(hotkey);
        self.registered = true;
        Ok(())
    }

    /// Stop listening for the shortcut (while a new one is being recorded,
    /// so pressing the old one records it instead of starting a capture).
    pub fn suspend(&mut self) {
        if let (true, Some(hk)) = (self.registered, self.current) {
            if let Err(e) = self.manager.unregister(hk) {
                tracing::warn!("unregistering {}: {e}", describe(&hk));
            }
        }
        self.registered = false;
    }

    /// Listen for the current shortcut again after [`suspend`](Self::suspend).
    pub fn resume(&mut self) {
        if let (false, Some(hk)) = (self.registered, self.current) {
            match self.manager.register(hk) {
                Ok(()) => self.registered = true,
                Err(e) => tracing::warn!("re-registering {}: {e}", describe(&hk)),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_and_describes() {
        let hk = parse("ctrl+shift+2").unwrap();
        assert_eq!(hk.key, Code::Digit2);
        assert!(describe(&hk).contains('2'));
        assert!(parse("not a hotkey").is_err());
        // Valid syntax, but it would swallow Ctrl+C everywhere.
        assert!(parse("ctrl+c").is_err());
        assert!(parse("f9").is_ok());
    }

    #[test]
    fn settings_round_trip() {
        for spec in ["ctrl+shift+2", "alt+shift+KeyT", "meta+alt+F12", "ctrl+alt+Space", "ctrl+alt+ArrowUp"] {
            let hk = parse(spec).unwrap();
            assert_eq!(parse(&to_setting(&hk)).unwrap(), hk, "{spec}");
        }
        assert_eq!(parse(&to_setting(&default_hotkey())).unwrap(), default_hotkey());
    }

    #[test]
    fn recorded_combinations() {
        let ctrl_alt = Mods { ctrl: true, alt: true, ..Mods::default() };
        let hk = from_parts(ctrl_alt, "KeyT").unwrap();
        assert_eq!(hk, HotKey::new(Some(Modifiers::CONTROL | Modifiers::ALT), Code::KeyT));
        assert!(from_parts(Mods { ctrl: true, ..Mods::default() }, "KeyC").is_err());
        assert!(from_parts(ctrl_alt, "NotAKey").is_err());
        assert!(from_parts(ctrl_alt, "Escape").is_err());
    }
}
