//! Tray icon and menu.

use anyhow::{Context, Result};
use global_hotkey::hotkey::HotKey;
use tray_icon::menu::accelerator::Accelerator;
use tray_icon::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, TrayIcon, TrayIconBuilder};

pub const ID_CAPTURE: &str = "capture";
pub const ID_JOIN: &str = "join-lines";
pub const ID_QUIT: &str = "quit";

pub struct Tray {
    _icon: TrayIcon,
    status: MenuItem,
    join: CheckMenuItem,
}

impl Tray {
    /// `hotkey`: shown next to "Capture Text" when it is registered.
    pub fn new(hotkey: Option<HotKey>, join_lines: bool) -> Result<Self> {
        let status = MenuItem::new(status_text("loading OCR model…"), false, None);
        let accel = hotkey.map(|h| Accelerator::new(h.mods, h.key));
        let capture = MenuItem::with_id(ID_CAPTURE, "Capture Text", true, accel);
        let join = CheckMenuItem::with_id(ID_JOIN, "Join Lines into a Paragraph", true, join_lines, None);
        let quit = MenuItem::with_id(ID_QUIT, "Quit Snipr", true, None);

        let menu = Menu::new();
        menu.append_items(&[
            &status,
            &PredefinedMenuItem::separator(),
            &capture,
            &join,
            &PredefinedMenuItem::separator(),
            &quit,
        ])?;

        let (rgba, size) = icon_rgba(cfg!(target_os = "macos"));
        let icon = Icon::from_rgba(rgba, size, size)?;
        let builder = TrayIconBuilder::new()
            .with_menu(Box::new(menu))
            .with_tooltip(format!("Snipr {}", snip_core::VERSION));
        // macOS tints template icons to match the menu bar. `with_icon_templated`
        // only exists in the macOS build of tray-icon, so this must be a
        // compile-time `#[cfg]`, not a `cfg!()` branch.
        #[cfg(target_os = "macos")]
        let builder = builder.with_icon_templated(icon);
        #[cfg(not(target_os = "macos"))]
        let builder = builder.with_icon(icon);
        let icon = builder.build().context("creating the tray icon")?;
        Ok(Self { _icon: icon, status, join })
    }

    pub fn set_status(&self, status: Option<&str>) {
        self.status.set_text(match status {
            Some(s) => status_text(s),
            None => format!("Snipr {}", snip_core::VERSION),
        });
    }

    pub fn join_lines(&self) -> bool {
        self.join.is_checked()
    }
}

fn status_text(s: &str) -> String {
    format!("Snipr {} — {s}", snip_core::VERSION)
}

/// Draw the tray icon: a selection box (corner brackets) around two lines of
/// "text". macOS gets a black template glyph; elsewhere a white glyph on a
/// rounded blue tile so it shows on both light and dark taskbars.
fn icon_rgba(template: bool) -> (Vec<u8>, u32) {
    const S: u32 = 44;
    let mut px = vec![0u8; (S * S * 4) as usize];
    let mut put = |x: u32, y: u32, rgba: [u8; 4]| {
        if x < S && y < S {
            let i = ((y * S + x) * 4) as usize;
            px[i..i + 4].copy_from_slice(&rgba);
        }
    };

    let fg = if template { [0, 0, 0, 255] } else { [255, 255, 255, 255] };
    if !template {
        // Rounded tile.
        let r = 9.0f32;
        for y in 0..S {
            for x in 0..S {
                let cx = (x as f32 + 0.5).clamp(r, S as f32 - r);
                let cy = (y as f32 + 0.5).clamp(r, S as f32 - r);
                let d = ((x as f32 + 0.5 - cx).powi(2) + (y as f32 + 0.5 - cy).powi(2)).sqrt();
                if d <= r {
                    put(x, y, [37, 99, 235, 255]);
                }
            }
        }
    }

    let (m, t, len) = if template { (4u32, 4u32, 12u32) } else { (8, 3, 9) };
    let fill = |put: &mut dyn FnMut(u32, u32, [u8; 4]), x0: u32, y0: u32, w: u32, h: u32| {
        for y in y0..y0 + h {
            for x in x0..x0 + w {
                put(x, y, fg);
            }
        }
    };
    let far = S - m;
    // Corner brackets.
    for (cx, cy, dx, dy) in [(m, m, 1i32, 1i32), (far, m, -1, 1), (m, far, 1, -1), (far, far, -1, -1)] {
        let hx = if dx > 0 { cx } else { cx - len };
        let vy = if dy > 0 { cy } else { cy - len };
        let hy = if dy > 0 { cy } else { cy - t };
        let vx = if dx > 0 { cx } else { cx - t };
        fill(&mut put, hx, hy, len, t);
        fill(&mut put, vx, vy, t, len);
    }
    // Two lines of "text".
    let (bar, gap) = if template { (4, 5) } else { (3, 5) };
    let mid = S / 2;
    fill(&mut put, m + 8, mid - bar - gap / 2, S - 2 * (m + 8), bar);
    fill(&mut put, m + 8, mid + gap / 2 + 1, (S - 2 * (m + 8)) * 2 / 3, bar);
    (px, S)
}
