//! Capture the monitor under the mouse cursor at full physical resolution.
//!
//! macOS, Windows and X11 use `xcap`. Wayland doesn't let clients read the
//! screen or the global cursor position, so there we ask the
//! xdg-desktop-portal for a (non-interactive) screenshot of the desktop.

use std::time::Instant;

use anyhow::{Context, Result};
use image::RgbaImage;

mod cursor;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "linux")]
mod wayland;

pub use cursor::cursor_position;

/// A frozen frame of the screen.
pub struct Screenshot {
    /// Physical pixels.
    pub image: RgbaImage,
    pub target: Target,
}

/// What the screenshot covers.
#[derive(Clone, Debug)]
pub enum Target {
    /// One monitor. Its geometry is in the OS's global desktop coordinates:
    /// points on macOS, physical pixels on Windows and X11.
    Monitor(MonitorInfo),
    /// The whole desktop (Wayland portal); the overlay works out which part
    /// of it to show.
    Desktop,
}

#[derive(Clone, Debug)]
pub struct MonitorInfo {
    pub name: String,
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    pub scale_factor: f64,
}

/// Screen capture isn't allowed (macOS Screen Recording permission).
/// Callers can `downcast_ref` an `anyhow::Error` to this to show a
/// tailored message.
#[derive(Debug)]
pub struct PermissionDenied {
    pub detail: Option<String>,
}

impl std::fmt::Display for PermissionDenied {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(
            "Snipr needs Screen Recording permission.\n\
             Open System Settings → Privacy & Security → Screen & System Audio Recording, \
             turn on Snipr (or the terminal you run it from), then quit and restart Snipr.",
        )?;
        if let Some(d) = &self.detail {
            write!(f, "\n(capture error: {d})")?;
        }
        Ok(())
    }
}

impl std::error::Error for PermissionDenied {}

/// True inside a Wayland session.
pub fn is_wayland() -> bool {
    cfg!(target_os = "linux")
        && (std::env::var_os("WAYLAND_DISPLAY").is_some_and(|v| !v.is_empty())
            || std::env::var("XDG_SESSION_TYPE").is_ok_and(|v| v.eq_ignore_ascii_case("wayland")))
}

/// Capture the monitor the mouse cursor is on (the whole desktop on Wayland).
pub fn capture_monitor_at_cursor() -> Result<Screenshot> {
    #[cfg(target_os = "linux")]
    if is_wayland() {
        return wayland::capture_portal();
    }

    #[cfg(target_os = "macos")]
    macos::ensure_screen_recording_permission()?;

    let t = Instant::now();
    let (monitor, info) = monitor_at_cursor()?;
    let image = monitor.capture_image().map_err(|e| {
        #[cfg(target_os = "macos")]
        return macos::permission_error(Some(e.to_string()));
        #[cfg(not(target_os = "macos"))]
        anyhow::anyhow!("screen capture failed: {e}")
    })?;

    #[cfg(target_os = "macos")]
    if macos::looks_blank(&image) {
        return Err(macos::permission_error(None));
    }

    tracing::debug!(
        monitor = %info.name,
        size = ?image.dimensions(),
        scale = info.scale_factor,
        elapsed_ms = t.elapsed().as_secs_f64() * 1000.0,
        "captured monitor"
    );
    Ok(Screenshot { image, target: Target::Monitor(info) })
}

/// Geometry of the monitor under the cursor (or the primary one), without
/// capturing it. Not available on Wayland.
pub fn monitor_info_at_cursor() -> Result<MonitorInfo> {
    monitor_at_cursor().map(|(_, info)| info)
}

fn monitor_at_cursor() -> Result<(xcap::Monitor, MonitorInfo)> {
    let monitor = cursor_position()
        .and_then(|(x, y)| xcap::Monitor::from_point(x, y).ok())
        .or_else(primary_monitor)
        .context("no monitor found")?;
    let info = MonitorInfo {
        name: monitor.name().unwrap_or_default(),
        x: monitor.x()?,
        y: monitor.y()?,
        width: monitor.width()?,
        height: monitor.height()?,
        scale_factor: monitor.scale_factor().unwrap_or(1.0) as f64,
    };
    Ok((monitor, info))
}

fn primary_monitor() -> Option<xcap::Monitor> {
    let monitors = xcap::Monitor::all().ok()?;
    let primary = monitors.iter().position(|m| m.is_primary().unwrap_or(false)).unwrap_or(0);
    monitors.into_iter().nth(primary)
}
