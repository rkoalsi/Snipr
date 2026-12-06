//! Clipboard and notifications.

use anyhow::{Context, Result};

/// Max characters of the result shown in the notification.
const PREVIEW_CHARS: usize = 60;

pub fn preview(text: &str) -> String {
    let flat: String = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if flat.chars().count() <= PREVIEW_CHARS {
        flat
    } else {
        let cut: String = flat.chars().take(PREVIEW_CHARS - 1).collect();
        format!("{}…", cut.trim_end())
    }
}

/// Show a desktop notification without blocking the caller. Failures are
/// logged to stderr: notifications are a nicety.
pub fn notify(summary: &str, body: &str) {
    let (summary, body) = (summary.to_owned(), body.to_owned());
    let _ = std::thread::Builder::new().name("notify".into()).spawn(move || {
        if let Err(e) = show_notification(&summary, &body) {
            eprintln!("snip: notification failed ({e}); {summary}: {body}");
        }
    });
}

fn show_notification(summary: &str, body: &str) -> Result<()> {
    #[cfg(target_os = "macos")]
    {
        static INIT: std::sync::Once = std::sync::Once::new();
        INIT.call_once(|| {
            if crate::platform::in_app_bundle() {
                let _ = notify_rust::set_application("dev.snipr.Snipr");
            }
        });
    }
    let mut n = notify_rust::Notification::new();
    n.summary(summary).body(body).appname("Snipr");
    #[cfg(all(unix, not(target_os = "macos")))]
    n.timeout(notify_rust::Timeout::Milliseconds(4000));
    n.show().map(|_| ()).map_err(|e| anyhow::anyhow!("{e}"))
}

/// Owns the clipboard for the life of the process. On Linux the selection
/// is served by the owning process, so the daemon keeps this alive.
pub struct ClipboardOut {
    clipboard: Option<arboard::Clipboard>,
}

impl ClipboardOut {
    pub fn new() -> Self {
        Self { clipboard: None }
    }

    pub fn set_text(&mut self, text: &str) -> Result<()> {
        if self.clipboard.is_none() {
            self.clipboard = Some(arboard::Clipboard::new().context("opening the clipboard")?);
        }
        self.clipboard.as_mut().unwrap().set_text(text).context("writing to the clipboard")
    }
}

/// Linux: hand the text to a detached child process that keeps serving the
/// clipboard after `snip capture` exits, until something else is copied.
#[cfg(target_os = "linux")]
pub fn set_clipboard_detached(text: &str) -> Result<()> {
    use std::io::Write;
    use std::os::unix::process::CommandExt;
    use std::process::{Command, Stdio};

    let mut child = Command::new(std::env::current_exe()?)
        .arg("__hold-clipboard")
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .process_group(0)
        .spawn()
        .context("starting clipboard helper")?;
    child.stdin.take().unwrap().write_all(text.as_bytes())?;
    Ok(())
}

/// The `__hold-clipboard` helper: read text from stdin, own the clipboard
/// until another app takes it.
pub fn hold_clipboard_from_stdin() -> Result<()> {
    use std::io::Read;
    let mut text = String::new();
    std::io::stdin().read_to_string(&mut text)?;
    let mut clipboard = arboard::Clipboard::new()?;
    #[cfg(target_os = "linux")]
    {
        use arboard::SetExtLinux;
        clipboard.set().wait().text(text)?;
    }
    #[cfg(not(target_os = "linux"))]
    clipboard.set_text(text)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::preview;

    #[test]
    fn preview_truncates_and_flattens() {
        assert_eq!(preview("hello\nworld"), "hello world");
        let long = "a".repeat(100);
        let p = preview(&long);
        assert_eq!(p.chars().count(), 60);
        assert!(p.ends_with('…'));
    }
}
