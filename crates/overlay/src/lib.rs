//! Freeze-frame area selector.
//!
//! Shows a screenshot fullscreen, dimmed, on the monitor it was taken from.
//! The user drags a box; the box is shown undimmed with a 1px outline.
//! Releasing the mouse confirms, Esc (or right click) cancels.
//!
//! [`Overlay`] plugs into an existing winit event loop (the daemon has one);
//! [`select_area`] runs its own loop for one-shot use.

mod draw;
mod platform;
mod shortcut;
mod text;
mod toast;

pub use shortcut::{preview_recorder, PreviewState, RecorderAction, ShortcutRecorder};
pub use toast::{preview_toast, Tick, Toast, ToastKind, ToastSpec};

use std::num::NonZeroU32;
use std::rc::Rc;

use anyhow::{anyhow, Context, Result};
use image::RgbaImage;
use snip_capture::{Screenshot, Target};
use snip_core::Rect;
use winit::application::ApplicationHandler;
use winit::dpi::PhysicalPosition;
use winit::event::{ElementState, KeyEvent, MouseButton, WindowEvent};
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::keyboard::{Key, NamedKey};
use winit::monitor::MonitorHandle;
use winit::window::{CursorIcon, Window, WindowId, WindowLevel};

const HINT: &str = "Drag over text to copy it";
const HINT_KEY: &str = "esc";
const HINT_TAIL: &str = "to cancel";
const OUTLINE: u32 = 0xFFFFFF;
const HALO: u32 = 0x000000;
const PILL_BG: u32 = 0x1C1C1E;
const PILL_FG: u32 = 0xF5F5F7;
const PILL_FG_DIM: u32 = 0xA1A1A6;
const KEY_BG: u32 = 0x3A3A3C;
const GUIDE: u32 = 0xFFFFFF;

/// Text styles used by the overlay, prepared once per scale factor.
struct Fonts {
    hint: text::SharedGlyphs,
    key: text::SharedGlyphs,
    badge: text::SharedGlyphs,
}

impl Fonts {
    fn new(sf: f64) -> Option<Self> {
        let sf = sf as f32;
        let fonts = Self {
            hint: text::glyphs(14.0 * sf, text::Weight::Regular)?,
            key: text::glyphs(11.5 * sf, text::Weight::Semibold)?,
            badge: text::glyphs(12.0 * sf, text::Weight::Semibold)?,
        };
        fonts.hint.borrow_mut().prepare(&format!("{HINT}{HINT_TAIL}"));
        fonts.key.borrow_mut().prepare(HINT_KEY);
        fonts.badge.borrow_mut().prepare("0123456789 ×");
        Some(fonts)
    }
}

/// How a selection ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// The selected area, in the screenshot's pixel coordinates.
    Selected(Rect),
    Cancelled,
}

pub struct Overlay {
    window: Rc<Window>,
    // Declared before `window`'s last Rc is dropped; holds the context alive.
    surface: softbuffer::Surface<Rc<Window>, Rc<Window>>,
    _context: softbuffer::Context<Rc<Window>>,
    shot: RgbaImage,
    target: Target,
    /// Region of `shot` that the window shows.
    source: Rect,
    /// Physical window size the layers below were built for.
    size: (u32, u32),
    bright: Vec<u32>,
    dimmed: Vec<u32>,
    scale_factor: f64,
    fonts: Option<Fonts>,
    cursor: PhysicalPosition<f64>,
    drag_start: Option<PhysicalPosition<f64>>,
    shown: bool,
}

impl Overlay {
    /// Open the overlay for `shot` on the monitor it was captured from.
    pub fn open(event_loop: &ActiveEventLoop, shot: Screenshot) -> Result<Self> {
        let Screenshot { image, target } = shot;
        let mut attrs = Window::default_attributes()
            .with_title("Snipr")
            .with_decorations(false)
            .with_resizable(false)
            .with_window_level(WindowLevel::AlwaysOnTop)
            .with_visible(false);
        attrs = platform::place(attrs, event_loop, &target, find_monitor(event_loop, &target));

        let window = Rc::new(event_loop.create_window(attrs).context("creating overlay window")?);
        platform::after_create(&window);
        window.set_cursor(CursorIcon::Crosshair);

        let context = softbuffer::Context::new(window.clone()).map_err(|e| anyhow!("softbuffer: {e}"))?;
        let surface =
            softbuffer::Surface::new(&context, window.clone()).map_err(|e| anyhow!("softbuffer: {e}"))?;

        let scale_factor = window.scale_factor();
        let mut overlay = Self {
            window,
            surface,
            _context: context,
            source: Rect::new(0, 0, image.width(), image.height()),
            shot: image,
            target,
            size: (0, 0),
            bright: Vec::new(),
            dimmed: Vec::new(),
            scale_factor,
            fonts: Fonts::new(scale_factor),
            cursor: PhysicalPosition::new(0.0, 0.0),
            drag_start: None,
            shown: false,
        };
        overlay.sync_size();
        // Draw before showing so the window never flashes empty; platforms
        // that ignore drawing to hidden windows redraw once it's visible.
        let _ = overlay.redraw();
        overlay.window.set_visible(true);
        overlay.window.focus_window();
        overlay.window.request_redraw();
        overlay.shown = true;
        Ok(overlay)
    }

    pub fn window_id(&self) -> WindowId {
        self.window.id()
    }

    /// The monitor the overlay is on (where a follow-up toast should appear).
    pub fn monitor(&self) -> Option<MonitorHandle> {
        self.window.current_monitor()
    }

    /// Close the window and hand back the screenshot for cropping.
    pub fn close(self) -> RgbaImage {
        self.window.set_visible(false);
        platform::after_close();
        self.shot
    }

    /// Feed a window event. Returns `Some` once the user has confirmed or
    /// cancelled.
    pub fn handle_event(&mut self, event: &WindowEvent) -> Option<Outcome> {
        match event {
            WindowEvent::CloseRequested => return Some(Outcome::Cancelled),
            WindowEvent::KeyboardInput {
                event:
                    KeyEvent { logical_key: Key::Named(NamedKey::Escape), state: ElementState::Pressed, .. },
                ..
            } => return Some(Outcome::Cancelled),
            WindowEvent::CursorMoved { position, .. } => {
                self.cursor = *position;
                // Crosshair guides follow the cursor before dragging; the
                // selection follows it while dragging.
                self.window.request_redraw();
            }
            WindowEvent::MouseInput { state: ElementState::Pressed, button: MouseButton::Left, .. } => {
                self.drag_start = Some(self.cursor);
                self.window.request_redraw();
            }
            WindowEvent::MouseInput { state: ElementState::Released, button: MouseButton::Left, .. } => {
                let sel = self.selection();
                self.drag_start = None;
                match sel {
                    // A click without a real drag: stay open, let them try again.
                    Some(r) if r.width >= 4 && r.height >= 4 => {
                        return Some(Outcome::Selected(self.to_image(r)));
                    }
                    _ => self.window.request_redraw(),
                }
            }
            WindowEvent::MouseInput { state: ElementState::Pressed, button: MouseButton::Right, .. } => {
                return Some(Outcome::Cancelled);
            }
            WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } => {
                let sf = self.window.scale_factor();
                if sf != self.scale_factor {
                    self.scale_factor = sf;
                    self.fonts = Fonts::new(sf);
                }
                self.sync_size();
                self.window.request_redraw();
            }
            WindowEvent::RedrawRequested => {
                if let Err(e) = self.redraw() {
                    tracing::warn!("overlay redraw failed: {e:#}");
                }
            }
            _ => {}
        }
        None
    }

    /// Current drag rectangle in window pixels.
    fn selection(&self) -> Option<Rect> {
        let start = self.drag_start?;
        let r = Rect::from_corners((start.x, start.y), (self.cursor.x, self.cursor.y));
        Some(r.clamp_to(self.size.0, self.size.1))
    }

    /// Map a window-pixel rectangle onto the screenshot.
    fn to_image(&self, r: Rect) -> Rect {
        r.map_between(self.size, (self.source.width, self.source.height)).offset(self.source.x, self.source.y)
    }

    /// Rebuild the cached layers if the window size changed. Allocates, but
    /// only on open and resize, never per frame.
    fn sync_size(&mut self) {
        let s = self.window.inner_size();
        let size = (s.width.max(1), s.height.max(1));
        if matches!(self.target, Target::Desktop) {
            self.source = platform::desktop_region(&self.window, &self.shot);
        }
        if size == self.size && !self.bright.is_empty() {
            return;
        }
        self.size = size;
        draw::build_layers(&self.shot, self.source, size, &mut self.bright, &mut self.dimmed);
        if let (Some(w), Some(h)) = (NonZeroU32::new(size.0), NonZeroU32::new(size.1)) {
            if let Err(e) = self.surface.resize(w, h) {
                tracing::warn!("surface resize failed: {e}");
            }
        }
    }

    fn redraw(&mut self) -> Result<()> {
        let frame = Frame {
            size: self.size,
            selection: self.selection().filter(|r| !r.is_empty()),
            image_selection: self.selection().filter(|r| !r.is_empty()).map(|r| self.to_image(r)),
            cursor: (self.cursor.x.max(0.0) as u32, self.cursor.y.max(0.0) as u32),
            dragging: self.drag_start.is_some(),
            sf: self.scale_factor as f32,
        };
        let mut buf = self.surface.buffer_mut().map_err(|e| anyhow!("{e}"))?;
        if buf.len() != self.dimmed.len() {
            // The surface hasn't caught up with a resize yet.
            return Ok(());
        }
        paint_frame(&mut buf, &frame, &self.bright, &self.dimmed, self.fonts.as_ref());
        self.window.pre_present_notify();
        buf.present().map_err(|e| anyhow!("{e}"))?;
        Ok(())
    }
}

/// Everything a frame depends on besides the cached layers.
struct Frame {
    size: (u32, u32),
    /// In window pixels.
    selection: Option<Rect>,
    /// The same selection in screenshot pixels (for the size badge).
    image_selection: Option<Rect>,
    cursor: (u32, u32),
    dragging: bool,
    sf: f32,
}

/// Draw one overlay frame. No allocation: this runs on every mouse move.
fn paint_frame(buf: &mut [u32], f: &Frame, bright: &[u32], dimmed: &[u32], fonts: Option<&Fonts>) {
    let (w, h) = f.size;
    let (selection, image_sel, cursor, dragging, sf) =
        (f.selection, f.image_selection, f.cursor, f.dragging, f.sf);
    buf.copy_from_slice(dimmed);

    if let Some(r) = selection {
        for y in r.y..r.bottom() {
            let i = (y * w + r.x) as usize;
            let j = i + r.width as usize;
            buf[i..j].copy_from_slice(&bright[i..j]);
        }
        // White outline with a faint dark halo just outside it, so the
        // edge reads on both light and dark content.
        if r.x > 0 && r.y > 0 && r.right() < w && r.bottom() < h {
            let halo = Rect::new(r.x - 1, r.y - 1, r.width + 2, r.height + 2);
            draw::outline_blend(buf, w, halo, HALO, 70);
        }
        draw::outline(buf, w, r, OUTLINE);
    } else if !dragging {
        draw::guides(buf, w, h, cursor.0, cursor.1, GUIDE, 48);
    }

    if let Some(fonts) = fonts {
        match (selection, image_sel) {
            (Some(r), Some(img_r)) => {
                // Size badge under the selection (above it near the bottom edge).
                let badge = fonts.badge.borrow();
                let mut label = [0u8; 32];
                let label = format_size(&mut label, img_r.width, img_r.height);
                let pad = (9.0 * sf) as i32;
                let bh = (badge.line_height + 8.0 * sf) as i32;
                let bw = badge.measure(label) as i32 + pad * 2;
                let gap = (8.0 * sf) as i32;
                let bx = (r.x as i32).min(w as i32 - bw - gap).max(gap);
                let below = r.bottom() as i32 + gap;
                let by = if below + bh < h as i32 { below } else { (r.y as i32 - gap - bh).max(gap) };
                draw::fill_rounded_rect(buf, w, h, (bx, by, bw, bh), 6.0 * sf, PILL_BG, 225);
                let ty = by + (bh - badge.line_height as i32) / 2;
                badge.draw(buf, w, h, bx + pad, ty, label, PILL_FG);
            }
            _ if !dragging => {
                // Hint pill at the top centre:  Drag over text to copy it  [esc] to cancel
                let hint = fonts.hint.borrow();
                let key = fonts.key.borrow();
                let pad = (16.0 * sf) as i32;
                let gap = (10.0 * sf) as i32;
                let space = (6.0 * sf) as i32;
                let key_pad = (6.0 * sf) as i32;
                let ph = (hint.line_height + 16.0 * sf) as i32;
                let kh = (key.line_height + 4.0 * sf) as i32;
                let kw = key.measure(HINT_KEY) as i32 + key_pad * 2;
                let t1 = hint.measure(HINT) as i32;
                let t2 = hint.measure(HINT_TAIL) as i32;
                let pw = pad * 2 + t1 + gap * 2 + (1.0 * sf) as i32 + kw + space + t2;
                let px = (w as i32 - pw) / 2;
                let py = (56.0 * sf) as i32;
                draw::fill_rounded_rect(buf, w, h, (px, py, pw, ph), ph as f32 / 2.0, PILL_BG, 232);
                let ty = py + (ph - hint.line_height as i32) / 2;
                let mut x = px + pad;
                hint.draw(buf, w, h, x, ty, HINT, PILL_FG);
                x += t1 + gap;
                // Thin divider.
                let div_h = (ph as f32 * 0.45) as i32;
                draw::fill_rounded_rect(
                    buf,
                    w,
                    h,
                    (x, py + (ph - div_h) / 2, (1.0 * sf).max(1.0) as i32, div_h),
                    0.0,
                    PILL_FG_DIM,
                    120,
                );
                x += (1.0 * sf) as i32 + gap;
                let ky = py + (ph - kh) / 2;
                draw::fill_rounded_rect(buf, w, h, (x, ky, kw, kh), 4.0 * sf, KEY_BG, 255);
                key.draw(buf, w, h, x + key_pad, ky + (kh - key.line_height as i32) / 2, HINT_KEY, PILL_FG);
                x += kw + space;
                hint.draw(buf, w, h, x, ty, HINT_TAIL, PILL_FG_DIM);
            }
            _ => {}
        }
    }
}

/// Render a frame of the overlay over `img` into an image, without a window.
/// For design previews (`cargo run -p snip-overlay --example preview`).
#[doc(hidden)]
pub fn preview_overlay(img: &RgbaImage, selection: Option<Rect>, cursor: (u32, u32), sf: f64) -> RgbaImage {
    let size = img.dimensions();
    let (mut bright, mut dimmed) = (Vec::new(), Vec::new());
    draw::build_layers(img, Rect::new(0, 0, size.0, size.1), size, &mut bright, &mut dimmed);
    let frame = Frame {
        size,
        selection,
        image_selection: selection,
        cursor,
        dragging: selection.is_some(),
        sf: sf as f32,
    };
    let mut buf = vec![0u32; dimmed.len()];
    paint_frame(&mut buf, &frame, &bright, &dimmed, Fonts::new(sf).as_ref());
    draw::to_image(&buf, size.0, size.1)
}

/// Format "W × H" into a stack buffer (no allocation in the redraw path).
fn format_size(buf: &mut [u8; 32], w: u32, h: u32) -> &str {
    use std::io::Write;
    let mut cur = std::io::Cursor::new(&mut buf[..]);
    let _ = write!(cur, "{w} × {h}");
    let n = cur.position() as usize;
    std::str::from_utf8(&buf[..n]).unwrap_or("")
}

/// The winit monitor that matches the captured one. xcap reports macOS
/// geometry in points and Windows/X11 geometry in physical pixels, so compare
/// against both of winit's (physical) position and its logical equivalent.
fn find_monitor(event_loop: &ActiveEventLoop, target: &Target) -> Option<MonitorHandle> {
    let Target::Monitor(info) = target else { return None };
    event_loop.available_monitors().min_by_key(|m| {
        let p = m.position();
        let s = m.scale_factor();
        let phys = (p.x - info.x).abs() + (p.y - info.y).abs();
        let logical = ((p.x as f64 / s) as i32 - info.x).abs() + ((p.y as f64 / s) as i32 - info.y).abs();
        phys.min(logical)
    })
}

/// Run a one-shot selection with its own event loop. Returns the screenshot
/// (for cropping) and the selected area.
///
/// winit allows one event loop per process, so long-running apps should
/// embed [`Overlay`] in their own loop instead.
pub fn select_area(shot: Screenshot) -> Result<(RgbaImage, Option<Rect>)> {
    struct OneShot {
        shot: Option<Screenshot>,
        overlay: Option<Overlay>,
        result: Option<(RgbaImage, Option<Rect>)>,
        error: Option<anyhow::Error>,
    }
    impl ApplicationHandler for OneShot {
        fn resumed(&mut self, event_loop: &ActiveEventLoop) {
            if let Some(shot) = self.shot.take() {
                match Overlay::open(event_loop, shot) {
                    Ok(o) => self.overlay = Some(o),
                    Err(e) => {
                        self.error = Some(e);
                        event_loop.exit();
                    }
                }
            }
        }
        fn window_event(&mut self, event_loop: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
            let Some(overlay) = self.overlay.as_mut() else { return };
            if let Some(outcome) = overlay.handle_event(&event) {
                let img = self.overlay.take().unwrap().close();
                let rect = match outcome {
                    Outcome::Selected(r) => Some(r),
                    Outcome::Cancelled => None,
                };
                self.result = Some((img, rect));
                event_loop.exit();
            }
        }
    }

    let event_loop = platform::event_loop_builder().build()?;
    let mut app = OneShot { shot: Some(shot), overlay: None, result: None, error: None };
    event_loop.run_app(&mut app)?;
    if let Some(e) = app.error {
        return Err(e);
    }
    app.result.context("overlay closed without a result")
}

/// An event loop builder with the platform tweaks Snipr wants (no Dock icon
/// on macOS).
pub fn event_loop<T: 'static>() -> Result<EventLoop<T>> {
    Ok(platform::event_loop_builder_with_user_event::<T>().build()?)
}

#[cfg(test)]
mod tests {
    #[test]
    fn size_label() {
        let mut b = [0u8; 32];
        assert_eq!(super::format_size(&mut b, 640, 120), "640 × 120");
    }
}
