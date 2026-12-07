//! Settings kept between runs: the capture shortcut and the join-lines
//! toggle. A small `key = value` file in the per-user config directory:
//!
//! - macOS: `~/Library/Application Support/dev.snipr.Snipr/settings.conf`
//! - Windows: `%APPDATA%\snipr\Snipr\config\settings.conf`
//! - Linux: `~/.config/snipr/settings.conf`
//!
//! `SNIP_CONFIG_DIR` overrides the directory. Unknown keys and bad values are
//! ignored (with a warning), so a hand-edited file can't stop Snipr starting.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};

const FILE: &str = "settings.conf";
/// Refuse to read anything bigger: the real file is a few dozen bytes.
const MAX_BYTES: u64 = 64 * 1024;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Settings {
    /// In global-hotkey syntax, e.g. `shift+meta+Digit2`.
    pub hotkey: Option<String>,
    pub join_lines: Option<bool>,
}

impl Settings {
    pub fn path() -> Option<PathBuf> {
        if let Some(dir) = std::env::var_os("SNIP_CONFIG_DIR") {
            return Some(PathBuf::from(dir).join(FILE));
        }
        directories::ProjectDirs::from("dev", "snipr", "Snipr").map(|d| d.config_dir().join(FILE))
    }

    /// Load from [`path`](Self::path). Missing or unreadable files give the
    /// defaults.
    pub fn load() -> Self {
        let Some(path) = Self::path() else { return Self::default() };
        match Self::load_from(&path) {
            Ok(s) => s,
            Err(e) => {
                tracing::warn!("ignoring settings file: {e:#}");
                Self::default()
            }
        }
    }

    fn load_from(path: &Path) -> Result<Self> {
        match std::fs::metadata(path) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Self::default()),
            Err(e) => return Err(e).with_context(|| format!("reading {}", path.display())),
            Ok(m) if m.len() > MAX_BYTES => anyhow::bail!("{} is too large", path.display()),
            Ok(_) => {}
        }
        let text = std::fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
        Ok(Self::parse(&text))
    }

    pub fn parse(text: &str) -> Self {
        let mut s = Self::default();
        for (n, line) in text.lines().enumerate() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let Some((key, value)) = line.split_once('=') else {
                tracing::warn!("settings line {}: expected `key = value`", n + 1);
                continue;
            };
            let value = value.trim();
            match key.trim() {
                "hotkey" if !value.is_empty() => s.hotkey = Some(value.to_owned()),
                "join_lines" => match value {
                    "true" => s.join_lines = Some(true),
                    "false" => s.join_lines = Some(false),
                    _ => tracing::warn!("settings line {}: join_lines must be true or false", n + 1),
                },
                other => tracing::warn!("settings line {}: unknown setting `{other}`", n + 1),
            }
        }
        s
    }

    pub fn to_text(&self) -> String {
        let mut out = String::from("# Snipr settings. Change them from the tray menu.\n");
        if let Some(h) = &self.hotkey {
            out.push_str(&format!("hotkey = {h}\n"));
        }
        if let Some(j) = self.join_lines {
            out.push_str(&format!("join_lines = {j}\n"));
        }
        out
    }

    pub fn save(&self) -> Result<()> {
        let path = Self::path().context("could not determine the user's config directory")?;
        self.save_to(&path)
    }

    /// Write via a temporary file and rename, so a crash never leaves a
    /// half-written file.
    fn save_to(&self, path: &Path) -> Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).with_context(|| format!("creating {}", dir.display()))?;
        }
        let tmp = path.with_extension("conf.tmp");
        std::fs::write(&tmp, self.to_text()).with_context(|| format!("writing {}", tmp.display()))?;
        std::fs::rename(&tmp, path).with_context(|| format!("saving {}", path.display()))?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_and_format_round_trip() {
        let s = Settings { hotkey: Some("shift+meta+Digit2".into()), join_lines: Some(true) };
        assert_eq!(Settings::parse(&s.to_text()), s);
        assert_eq!(Settings::parse(""), Settings::default());
    }

    #[test]
    fn tolerates_junk() {
        let s =
            Settings::parse("# c\n\nnonsense\ncolour = blue\njoin_lines = maybe\nhotkey =  ctrl+alt+t \n");
        assert_eq!(s, Settings { hotkey: Some("ctrl+alt+t".into()), join_lines: None });
    }

    #[test]
    fn saves_and_loads_a_file() {
        let dir = std::env::temp_dir().join(format!("snipr-settings-test-{}", std::process::id()));
        let path = dir.join("nested").join(FILE);
        let s = Settings { hotkey: Some("ctrl+alt+KeyT".into()), join_lines: Some(false) };
        s.save_to(&path).unwrap();
        assert_eq!(Settings::load_from(&path).unwrap(), s);
        // Missing file: defaults, not an error.
        assert_eq!(Settings::load_from(&dir.join("missing.conf")).unwrap(), Settings::default());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
