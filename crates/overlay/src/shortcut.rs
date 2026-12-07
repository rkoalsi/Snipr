//! The "Change Shortcut" window: records a new key combination for Capture
//! Text. Styled like the toasts (same palette, font and corner radius).
//!
//! ```text
//!  ╭──────────────────────────────────────────────╮
//!  │  (⌨)  Change Shortcut                         │
//!  │       Press the keys you want to use…        │
//!  │  ┌────────────────────────────────────────┐  │
//!  │  │            [⌃] [⌥] [T]                 │  │
//!  │  └────────────────────────────────────────┘  │
//!  │  Current shortcut: ⇧⌘2                       │
//!  │  [Reset to Default]                [Cancel]  │
//!  ╰──────────────────────────────────────────────╯
//! ```
//!
//! The window only reports what was pressed ([`RecorderAction`]); the app
//! validates it, registers the hotkey and calls [`ShortcutRecorder::reject`]
//! if that fails.

use std::num::NonZeroU32;
use std::rc::Rc;

use anyhow::{anyhow, Context, Result};
use snip_core::keys::{self, Mods};
use winit::dpi::{LogicalPosition, LogicalSize, PhysicalPosition, PhysicalSize};
use winit::event::{ElementState, KeyEvent, MouseButton, WindowEvent};
use winit::event_loop::ActiveEventLoop;
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::monitor::MonitorHandle;
use winit::window::{CursorIcon, Theme, Window, WindowId, WindowLevel};

use crate::draw;
use crate::text::{self, Weight};
use crate::toast::{accent, ToastKind, DARK, LIGHT, RADIUS};

/// What the user did in the recorder.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RecorderAction {
    /// A full combination (modifiers plus a non-modifier key) was pressed.
    /// `code` is the W3C key code name, e.g. `KeyT`.
    Record { mods: Mods, code: String },
    /// "Reset to Default" was clicked.
    Reset,
    /// Cancel, Esc, the window was closed, or it lost focus.
    Cancel,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Button {
    Reset,
    Cancel,
}

/// What the key field shows.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Field {
    /// Waiting for input: placeholder text.
    Idle,
    /// Modifiers held so far.
    Held(Mods),
    /// The last combination, refused: shown with the reason.
    Rejected { caps: Vec<String>, message: String },
}

/// Everything a frame depends on.
#[derive(Clone, Debug)]
struct View {
    current: String,
    field: Field,
    hover: Option<Button>,
    pressed: Option<Button>,
}

// Layout, in logical pixels.
const W: f32 = 400.0;
const H: f32 = 252.0;
const PAD: f32 = 20.0;
const ICON: f32 = 30.0;
const GAP: f32 = 12.0;
const TITLE_PX: f32 = 15.0;
const BODY_PX: f32 = 12.5;
const FIELD_TOP: f32 = 74.0;
const FIELD_H: f32 = 64.0;
const CAP_H: f32 = 34.0;
const CAP_PX: f32 = 15.0;
const STATUS_TOP: f32 = FIELD_TOP + FIELD_H + 10.0;
const BUTTON_H: f32 = 30.0;
const BUTTON_PX: f32 = 13.0;

const PLACEHOLDER: &str = "Type a new shortcut";
const SUBTITLE: &str = "Press the keys you want to use for Capture Text.";
const RESET: &str = "Reset to Default";
const CANCEL: &str = "Cancel";

struct Colors {
    bg: u32,
    border: u32,
    title: u32,
    body: u32,
    field: u32,
    cap: u32,
    cap_border: u32,
    button: u32,
    button_hover: u32,
    button_pressed: u32,
    focus: u32,
    error: u32,
    info: u32,
}

fn colors(dark: bool) -> Colors {
    let p = if dark { &DARK } else { &LIGHT };
    let (field, cap, cap_border, button, button_hover, button_pressed) = if dark {
        (0x1F1F22, 0x3A3A3E, 0x525257, 0x3A3A3E, 0x46464B, 0x525257)
    } else {
        (0xF5F5F7, 0xFFFFFF, 0xC7C7CC, 0xF0F0F3, 0xE5E5EA, 0xD9D9DE)
    };
    Colors {
        bg: p.bg,
        border: p.border,
        title: p.title,
        body: p.body,
        field,
        cap,
        cap_border,
        button,
        button_hover,
        button_pressed,
        focus: accent(ToastKind::Info, dark),
        error: accent(ToastKind::Error, dark),
        info: accent(ToastKind::Info, dark),
    }
}

/// A button and its physical rectangle (x, y, width, height).
type ButtonRect = (Button, (i32, i32, i32, i32));

/// Physical rectangles of the two buttons, for painting and hit-testing.
fn button_rects(sf: f32, w: u32, h: u32) -> [ButtonRect; 2] {
    let pad_x = 14.0 * sf;
    let width = |label: &str| {
        let tw = text::glyphs(BUTTON_PX * sf, Weight::Regular).map_or(label.len() as f32 * 7.0 * sf, |g| {
            let mut g = g.borrow_mut();
            g.prepare(label);
            g.measure(label)
        });
        (tw + pad_x * 2.0).max(84.0 * sf).round() as i32
    };
    let bh = (BUTTON_H * sf).round() as i32;
    let y = h as i32 - (PAD * sf).round() as i32 - bh;
    let x0 = (PAD * sf).round() as i32;
    let cw = width(CANCEL);
    let cx = w as i32 - x0 - cw;
    [(Button::Reset, (x0, y, width(RESET), bh)), (Button::Cancel, (cx, y, cw, bh))]
}

fn hit(rects: &[ButtonRect; 2], p: (f64, f64)) -> Option<Button> {
    rects
        .iter()
        .find(|(_, (x, y, w, h))| {
            p.0 >= *x as f64 && p.0 < (*x + *w) as f64 && p.1 >= *y as f64 && p.1 < (*y + *h) as f64
        })
        .map(|(b, _)| *b)
}

/// Paint the window into `buf` (physical pixels, `w`×`h`).
fn paint(buf: &mut Vec<u32>, w: u32, h: u32, sf: f32, v: &View, dark: bool) {
    let c = colors(dark);
    buf.clear();
    buf.resize((w * h) as usize, c.bg);
    let (wi, hi) = (w as i32, h as i32);
    let s = |v: f32| (v * sf).round() as i32;

    // Card edge (macOS clips the window to the same radius; Windows 11
    // rounds it with DWM; elsewhere it stays square).
    let radius = if cfg!(target_os = "macos") { RADIUS * sf } else { 0.0 };
    draw::fill_rounded_rect(buf, w, h, (0, 0, wi, hi), radius, c.border, 255);
    draw::fill_rounded_rect(buf, w, h, (1, 1, wi - 2, hi - 2), (radius - 1.0).max(0.0), c.bg, 255);

    // Header icon: blue disc with a small keyboard.
    let d = ICON * sf;
    let center = (PAD * sf + d / 2.0, PAD * sf + d / 2.0);
    draw::fill_circle(buf, w, h, center, d / 2.0, c.info);
    let (kw, kh) = (0.56 * d, 0.38 * d);
    let (kx, ky) = ((center.0 - kw / 2.0).round() as i32, (center.1 - kh / 2.0).round() as i32);
    draw::fill_rounded_rect(buf, w, h, (kx, ky, kw as i32, kh as i32), 2.0 * sf, 0xFFFFFF, 255);
    let key = (kw / 6.5).max(1.0);
    for row in 0..2 {
        for col in 0..4 {
            let x = kx as f32 + key * 0.75 + col as f32 * key * 1.45;
            let y = ky as f32 + key * 0.7 + row as f32 * key * 1.35;
            draw::fill_rounded_rect(
                buf,
                w,
                h,
                (x as i32, y as i32, key as i32, key as i32),
                0.0,
                c.info,
                255,
            );
        }
    }
    let space_y = ky as f32 + key * 0.7 + 2.0 * key * 1.35;
    draw::fill_rounded_rect(
        buf,
        w,
        h,
        (
            (kx as f32 + key * 1.5) as i32,
            space_y as i32,
            (kw - key * 3.0) as i32,
            (key * 0.8).max(1.0) as i32,
        ),
        0.0,
        c.info,
        255,
    );

    // Title and subtitle.
    let tx = s(PAD + ICON + GAP);
    let text_max = (W - PAD * 2.0 - ICON - GAP) * sf;
    if let Some(g) = text::glyphs(TITLE_PX * sf, Weight::Semibold) {
        let mut g = g.borrow_mut();
        let t = g.fit("Change Shortcut", text_max);
        g.draw(buf, w, h, tx, s(PAD - 1.0), &t, c.title);
    }
    if let Some(g) = text::glyphs(BODY_PX * sf, Weight::Regular) {
        let mut g = g.borrow_mut();
        let t = g.fit(SUBTITLE, text_max);
        g.draw(buf, w, h, tx, s(PAD + TITLE_PX * 1.25 + 3.0), &t, c.body);
    }

    // Key field.
    let (fx, fy, fw, fh) = (s(PAD), s(FIELD_TOP), wi - 2 * s(PAD), s(FIELD_H));
    let rejected = matches!(v.field, Field::Rejected { .. });
    let edge = if rejected { c.error } else { c.focus };
    let bw = (1.5 * sf).round().max(1.0) as i32;
    draw::fill_rounded_rect(buf, w, h, (fx, fy, fw, fh), 10.0 * sf, edge, 255);
    draw::fill_rounded_rect(
        buf,
        w,
        h,
        (fx + bw, fy + bw, fw - 2 * bw, fh - 2 * bw),
        10.0 * sf - bw as f32,
        c.field,
        255,
    );

    let caps: Vec<String> = match &v.field {
        Field::Idle => Vec::new(),
        Field::Held(m) => keys::keycaps(*m, None),
        Field::Rejected { caps, .. } => caps.clone(),
    };
    if caps.is_empty() {
        if let Some(g) = text::glyphs(14.0 * sf, Weight::Regular) {
            let mut g = g.borrow_mut();
            g.prepare(PLACEHOLDER);
            let tw = g.measure(PLACEHOLDER) as i32;
            let ty = fy + (fh - g.line_height as i32) / 2;
            g.draw(buf, w, h, fx + (fw - tw) / 2, ty, PLACEHOLDER, c.body);
        }
    } else if let Some(g) = text::glyphs(CAP_PX * sf, Weight::Semibold) {
        let mut g = g.borrow_mut();
        for cap in &caps {
            g.prepare(cap);
        }
        let ch = s(CAP_H);
        let cap_pad = s(10.0);
        let gap = s(6.0);
        let widths: Vec<i32> = caps.iter().map(|t| (g.measure(t) as i32 + cap_pad * 2).max(ch)).collect();
        let total: i32 = widths.iter().sum::<i32>() + gap * (caps.len() as i32 - 1);
        let mut x = fx + (fw - total) / 2;
        let cy = fy + (fh - ch) / 2;
        for (cap, cw) in caps.iter().zip(&widths) {
            // Border, with a 1px lip at the bottom like a physical key.
            draw::fill_rounded_rect(buf, w, h, (x, cy, *cw, ch + s(1.0)), 7.0 * sf, c.cap_border, 255);
            draw::fill_rounded_rect(buf, w, h, (x + 1, cy + 1, cw - 2, ch - 2), 7.0 * sf - 1.0, c.cap, 255);
            let tw = g.measure(cap) as i32;
            g.draw(buf, w, h, x + (cw - tw) / 2, cy + (ch - g.line_height as i32) / 2, cap, c.title);
            x += cw + gap;
        }
    }

    // Status line under the field: the reason for a rejection, or the
    // current shortcut.
    if let Some(g) = text::glyphs(BODY_PX * sf, Weight::Regular) {
        let mut g = g.borrow_mut();
        let max = fw as f32;
        let (lines, color) = match &v.field {
            Field::Rejected { message, .. } => (g.wrap(message, max, 2), c.error),
            _ => (vec![g.fit(&format!("Current shortcut: {}", v.current), max)], c.body),
        };
        let lh = (BODY_PX * 1.3 * sf).round() as i32;
        for (i, line) in lines.iter().enumerate() {
            g.draw(buf, w, h, fx, s(STATUS_TOP) + i as i32 * lh, line, color);
        }
    }

    // Buttons.
    for (b, (x, y, bw2, bh)) in button_rects(sf, w, h) {
        let fill = if v.pressed == Some(b) {
            c.button_pressed
        } else if v.hover == Some(b) {
            c.button_hover
        } else {
            c.button
        };
        draw::fill_rounded_rect(buf, w, h, (x, y, bw2, bh), 7.0 * sf, c.border, 255);
        draw::fill_rounded_rect(buf, w, h, (x + 1, y + 1, bw2 - 2, bh - 2), 7.0 * sf - 1.0, fill, 255);
        let label = if b == Button::Reset { RESET } else { CANCEL };
        if let Some(g) = text::glyphs(BUTTON_PX * sf, Weight::Regular) {
            let mut g = g.borrow_mut();
            g.prepare(label);
            let tw = g.measure(label) as i32;
            g.draw(buf, w, h, x + (bw2 - tw) / 2, y + (bh - g.line_height as i32) / 2, label, c.title);
        }
    }
}

fn mods_from(m: &winit::event::Modifiers) -> Mods {
    let s = m.state();
    Mods { ctrl: s.control_key(), alt: s.alt_key(), shift: s.shift_key(), meta: s.super_key() }
}

pub struct ShortcutRecorder {
    window: Rc<Window>,
    surface: softbuffer::Surface<Rc<Window>, Rc<Window>>,
    _context: softbuffer::Context<Rc<Window>>,
    view: View,
    held: Mods,
    dark: bool,
    pixels: Vec<u32>,
    cursor: (f64, f64),
    /// Losing focus cancels, but only after the window has had it (some
    /// window managers never focus it at all).
    had_focus: bool,
}

impl ShortcutRecorder {
    /// Open the recorder centred on `monitor` (or the primary monitor).
    /// `current` is the shortcut in use, as text (e.g. `⇧⌘2`).
    pub fn open(event_loop: &ActiveEventLoop, current: &str, monitor: Option<MonitorHandle>) -> Result<Self> {
        let monitor = monitor
            .or_else(|| event_loop.primary_monitor())
            .or_else(|| event_loop.available_monitors().next());
        let dark = event_loop.system_theme().is_none_or(|t| t == Theme::Dark);

        let mut attrs = Window::default_attributes()
            .with_title("Snipr: Change Shortcut")
            .with_decorations(false)
            .with_resizable(false)
            .with_window_level(WindowLevel::AlwaysOnTop)
            .with_visible(false);
        if let Some(m) = &monitor {
            let (mp, ms, msf) = (m.position(), m.size(), m.scale_factor());
            if cfg!(target_os = "macos") {
                let mp = mp.to_logical::<f64>(msf);
                let ms = ms.to_logical::<f64>(msf);
                let x = mp.x + (ms.width - W as f64) / 2.0;
                let y = mp.y + (ms.height - H as f64) / 3.0;
                attrs =
                    attrs.with_position(LogicalPosition::new(x, y)).with_inner_size(LogicalSize::new(W, H));
            } else {
                let (pw, ph) = ((W as f64 * msf).round() as i32, (H as f64 * msf).round() as i32);
                let x = mp.x + (ms.width as i32 - pw) / 2;
                let y = mp.y + (ms.height as i32 - ph) / 3;
                attrs = attrs
                    .with_position(PhysicalPosition::new(x, y))
                    .with_inner_size(PhysicalSize::new(pw, ph));
            }
        } else {
            attrs = attrs.with_inner_size(LogicalSize::new(W, H));
        }
        attrs = crate::platform::panel_attributes(attrs);

        let window = Rc::new(event_loop.create_window(attrs).context("creating the shortcut window")?);
        let context = softbuffer::Context::new(window.clone()).map_err(|e| anyhow!("softbuffer: {e}"))?;
        let surface =
            softbuffer::Surface::new(&context, window.clone()).map_err(|e| anyhow!("softbuffer: {e}"))?;
        crate::platform::panel_created(&window, RADIUS as f64);

        let mut rec = Self {
            window,
            surface,
            _context: context,
            view: View { current: current.to_owned(), field: Field::Idle, hover: None, pressed: None },
            held: Mods::default(),
            dark,
            pixels: Vec::new(),
            cursor: (-1.0, -1.0),
            had_focus: false,
        };
        rec.rerender();
        let _ = rec.present();
        crate::platform::panel_show(&rec.window);
        rec.window.set_visible(true);
        rec.window.focus_window();
        rec.window.request_redraw();
        Ok(rec)
    }

    pub fn window_id(&self) -> WindowId {
        self.window.id()
    }

    /// Show that `mods`+`code` can't be used, and why. The next key press
    /// starts over.
    pub fn reject(&mut self, mods: Mods, code: &str, message: &str) {
        self.view.field =
            Field::Rejected { caps: keys::keycaps(mods, Some(code)), message: message.to_owned() };
        self.refresh();
    }

    /// Close the window and give focus back to the previous app.
    pub fn close(self) {
        self.window.set_visible(false);
        crate::platform::after_close();
    }

    pub fn handle_event(&mut self, event: &WindowEvent) -> Option<RecorderAction> {
        match event {
            WindowEvent::CloseRequested => return Some(RecorderAction::Cancel),
            WindowEvent::Focused(true) => self.had_focus = true,
            WindowEvent::Focused(false) if self.had_focus => return Some(RecorderAction::Cancel),
            WindowEvent::ModifiersChanged(m) => {
                self.held = mods_from(m);
                // Holding modifiers after a rejection starts a new attempt.
                if !self.held.is_empty() {
                    self.view.field = Field::Held(self.held);
                } else if matches!(self.view.field, Field::Held(_)) {
                    self.view.field = Field::Idle;
                }
                self.refresh();
            }
            WindowEvent::KeyboardInput {
                event:
                    KeyEvent {
                        physical_key: PhysicalKey::Code(code), state: ElementState::Pressed, repeat, ..
                    },
                ..
            } => {
                if *repeat {
                    return None;
                }
                if *code == KeyCode::Escape && self.held.is_empty() {
                    return Some(RecorderAction::Cancel);
                }
                let name = format!("{code:?}");
                if keys::is_modifier_key(&name) {
                    return None;
                }
                return Some(RecorderAction::Record { mods: self.held, code: name });
            }
            WindowEvent::CursorMoved { position, .. } => {
                self.cursor = (position.x, position.y);
                let hover = self.hit();
                if hover != self.view.hover {
                    self.view.hover = hover;
                    self.window.set_cursor(if hover.is_some() {
                        CursorIcon::Pointer
                    } else {
                        CursorIcon::Default
                    });
                    self.refresh();
                }
            }
            WindowEvent::CursorLeft { .. } => {
                self.cursor = (-1.0, -1.0);
                if self.view.hover.take().is_some() || self.view.pressed.take().is_some() {
                    self.refresh();
                }
            }
            WindowEvent::MouseInput { state: ElementState::Pressed, button: MouseButton::Left, .. } => {
                self.view.pressed = self.hit();
                self.refresh();
            }
            WindowEvent::MouseInput { state: ElementState::Released, button: MouseButton::Left, .. } => {
                let pressed = self.view.pressed.take();
                let released = self.hit();
                self.refresh();
                if pressed.is_some() && pressed == released {
                    return Some(match released {
                        Some(Button::Reset) => RecorderAction::Reset,
                        _ => RecorderAction::Cancel,
                    });
                }
            }
            WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } => self.refresh(),
            WindowEvent::RedrawRequested => {
                if let Err(e) = self.present() {
                    tracing::debug!("shortcut window present failed: {e:#}");
                }
            }
            _ => {}
        }
        None
    }

    fn hit(&self) -> Option<Button> {
        let s = self.window.inner_size();
        hit(&button_rects(self.window.scale_factor() as f32, s.width, s.height), self.cursor)
    }

    fn refresh(&mut self) {
        self.rerender();
        self.window.request_redraw();
    }

    fn rerender(&mut self) {
        let s = self.window.inner_size();
        let (w, h) = (s.width.max(1), s.height.max(1));
        paint(&mut self.pixels, w, h, self.window.scale_factor() as f32, &self.view, self.dark);
        if let (Some(nw), Some(nh)) = (NonZeroU32::new(w), NonZeroU32::new(h)) {
            let _ = self.surface.resize(nw, nh);
        }
    }

    fn present(&mut self) -> Result<()> {
        let mut buf = self.surface.buffer_mut().map_err(|e| anyhow!("{e}"))?;
        if buf.len() != self.pixels.len() {
            return Ok(());
        }
        buf.copy_from_slice(&self.pixels);
        buf.present().map_err(|e| anyhow!("{e}"))?;
        Ok(())
    }
}

impl Drop for ShortcutRecorder {
    fn drop(&mut self) {
        self.window.set_visible(false);
    }
}

/// What a design preview of the recorder should show.
#[doc(hidden)]
pub enum PreviewState<'a> {
    Idle,
    Held(Mods),
    Rejected(Mods, &'a str, &'a str),
}

/// Render the recorder into an image, without a window. For design previews.
#[doc(hidden)]
pub fn preview_recorder(
    current: &str,
    state: PreviewState,
    hover_cancel: bool,
    sf: f32,
    dark: bool,
) -> image::RgbaImage {
    let field = match state {
        PreviewState::Idle => Field::Idle,
        PreviewState::Held(m) => Field::Held(m),
        PreviewState::Rejected(m, code, msg) => {
            Field::Rejected { caps: keys::keycaps(m, Some(code)), message: msg.to_owned() }
        }
    };
    let view = View {
        current: current.to_owned(),
        field,
        hover: hover_cancel.then_some(Button::Cancel),
        pressed: None,
    };
    let (w, h) = ((W * sf).round() as u32, (H * sf).round() as u32);
    let mut buf = Vec::new();
    paint(&mut buf, w, h, sf, &view, dark);
    draw::to_image(&buf, w, h)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn buttons_hit_test() {
        let (w, h) = (400, 252);
        let rects = button_rects(1.0, w, h);
        let (_, (x, y, bw, bh)) = rects[1];
        assert_eq!(hit(&rects, ((x + bw / 2) as f64, (y + bh / 2) as f64)), Some(Button::Cancel));
        let (_, (x, y, _, _)) = rects[0];
        assert_eq!(hit(&rects, (x as f64 + 2.0, y as f64 + 2.0)), Some(Button::Reset));
        assert_eq!(hit(&rects, (5.0, 5.0)), None);
        // The buttons sit inside the window and don't overlap.
        assert!(rects[0].1 .0 + rects[0].1 .2 < rects[1].1 .0);
        assert!(rects[1].1 .0 + rects[1].1 .2 <= w as i32);
    }

    #[test]
    fn paints_every_state() {
        let m = Mods { ctrl: true, alt: true, ..Mods::default() };
        for state in [PreviewState::Idle, PreviewState::Held(m), PreviewState::Rejected(m, "KeyC", "No.")] {
            for dark in [true, false] {
                let img = preview_recorder("⇧⌘2", state_clone(&state), false, 2.0, dark);
                assert_eq!(img.dimensions(), (800, 504));
            }
        }
    }

    fn state_clone<'a>(s: &PreviewState<'a>) -> PreviewState<'a> {
        match s {
            PreviewState::Idle => PreviewState::Idle,
            PreviewState::Held(m) => PreviewState::Held(*m),
            PreviewState::Rejected(m, c, t) => PreviewState::Rejected(*m, c, t),
        }
    }
}
