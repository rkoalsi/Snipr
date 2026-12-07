//! A small, non-activating toast card for confirmations and errors.
//!
//! Drawn by Snipr itself (no OS notification service), so it looks the same
//! and always shows up on macOS, Windows and Linux. It never takes focus and
//! lets clicks pass through.
//!
//! ```text
//!  ╭──────────────────────────────────────────╮
//!  │  ( ✓ )  Copied to clipboard              │
//!  │         “The quick brown fox jumps…”     │
//!  ╰──────────────────────────────────────────╯
//! ```

use std::num::NonZeroU32;
use std::rc::Rc;
use std::time::{Duration, Instant};

use anyhow::{anyhow, Context, Result};
use winit::dpi::{LogicalPosition, LogicalSize, PhysicalPosition, PhysicalSize};
use winit::event::WindowEvent;
use winit::event_loop::ActiveEventLoop;
use winit::monitor::MonitorHandle;
use winit::window::{Theme, Window, WindowId, WindowLevel};

use crate::draw;
use crate::text::{self, Weight};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToastKind {
    Success,
    Info,
    Warning,
    Error,
}

#[derive(Clone, Debug)]
pub struct ToastSpec {
    pub kind: ToastKind,
    pub title: String,
    pub body: String,
    pub duration: Duration,
}

impl ToastSpec {
    pub fn new(kind: ToastKind, title: impl Into<String>, body: impl Into<String>) -> Self {
        let duration = match kind {
            ToastKind::Success => Duration::from_millis(2200),
            ToastKind::Info | ToastKind::Warning => Duration::from_millis(3000),
            ToastKind::Error => Duration::from_millis(6000),
        };
        Self { kind, title: title.into(), body: body.into(), duration }
    }
}

// Layout, in logical pixels.
const PAD_X: f32 = 16.0;
const PAD_Y: f32 = 14.0;
const ICON: f32 = 30.0;
const GAP: f32 = 12.0;
const TITLE_PX: f32 = 14.0;
const BODY_PX: f32 = 12.5;
const LINE_GAP: f32 = 3.0;
const MIN_W: f32 = 240.0;
const MAX_W: f32 = 420.0;
pub(crate) const RADIUS: f32 = 14.0;
/// Distance from the bottom of the monitor (clears the Dock / taskbar).
const BOTTOM_MARGIN: f32 = 120.0;
const FADE: Duration = Duration::from_millis(250);

pub(crate) struct Palette {
    pub bg: u32,
    pub border: u32,
    pub title: u32,
    pub body: u32,
}

pub(crate) const DARK: Palette = Palette { bg: 0x2A2A2D, border: 0x46464B, title: 0xF5F5F7, body: 0xA9A9AF };
pub(crate) const LIGHT: Palette = Palette { bg: 0xFFFFFF, border: 0xD9D9DE, title: 0x1D1D1F, body: 0x6E6E73 };

pub(crate) fn accent(kind: ToastKind, dark: bool) -> u32 {
    match (kind, dark) {
        (ToastKind::Success, true) => 0x30D158,
        (ToastKind::Success, false) => 0x28A745,
        (ToastKind::Info, true) => 0x0A84FF,
        (ToastKind::Info, false) => 0x007AFF,
        (ToastKind::Warning, true) => 0xFF9F0A,
        (ToastKind::Warning, false) => 0xF08C00,
        (ToastKind::Error, true) => 0xFF453A,
        (ToastKind::Error, false) => 0xE5372D,
    }
}

/// Text laid out for one scale factor.
struct Layout {
    title: String,
    body: Vec<String>,
    /// Logical size of the card.
    size: (f32, f32),
}

fn layout(spec: &ToastSpec, sf: f32) -> Layout {
    let text_max = (MAX_W - PAD_X * 2.0 - ICON - GAP) * sf;
    let (mut title, mut tw) = (spec.title.clone(), 0.0);
    if let Some(g) = text::glyphs(TITLE_PX * sf, Weight::Semibold) {
        let mut g = g.borrow_mut();
        title = g.fit(&spec.title, text_max);
        tw = g.measure(&title);
    }
    let (mut body, mut bw) = (Vec::new(), 0.0f32);
    if let Some(g) = text::glyphs(BODY_PX * sf, Weight::Regular) {
        let mut g = g.borrow_mut();
        body = if spec.body.is_empty() {
            Vec::new()
        } else {
            g.wrap(&spec.body, text_max, if spec.kind == ToastKind::Error { 3 } else { 2 })
        };
        bw = body.iter().map(|l| g.measure(l)).fold(0.0, f32::max);
    }
    let text_w = tw.max(bw) / sf;
    let w = (PAD_X * 2.0 + ICON + GAP + text_w).clamp(MIN_W, MAX_W);
    let text_h =
        TITLE_PX * 1.25 + if body.is_empty() { 0.0 } else { LINE_GAP + body.len() as f32 * BODY_PX * 1.3 };
    let h = PAD_Y * 2.0 + ICON.max(text_h);
    Layout { title, body, size: (w.ceil(), h.ceil()) }
}

/// Paint the card into `buf` (physical pixels, `w`×`h`).
fn paint(buf: &mut Vec<u32>, w: u32, h: u32, sf: f32, spec: &ToastSpec, l: &Layout, dark: bool) {
    let p = if dark { &DARK } else { &LIGHT };
    buf.clear();
    buf.resize((w * h) as usize, p.bg);

    // 1px border following the rounded corners (macOS clips the window to
    // the same radius; elsewhere the corners are square or rounded by DWM).
    let radius = if cfg!(target_os = "macos") { RADIUS * sf } else { 0.0 };
    let (wi, hi) = (w as i32, h as i32);
    draw::fill_rounded_rect(buf, w, h, (0, 0, wi, hi), radius, p.border, 255);
    draw::fill_rounded_rect(buf, w, h, (1, 1, wi - 2, hi - 2), (radius - 1.0).max(0.0), p.bg, 255);

    // Text block, vertically centred.
    let title_h = TITLE_PX * 1.25 * sf;
    let body_lh = BODY_PX * 1.3 * sf;
    let block_h =
        title_h + if l.body.is_empty() { 0.0 } else { LINE_GAP * sf + l.body.len() as f32 * body_lh };
    let top = (h as f32 - block_h) / 2.0;

    // Icon: coloured disc with a white glyph, centred on the text block.
    let d = ICON * sf;
    let c = (PAD_X * sf + d / 2.0, h as f32 / 2.0);
    let col = accent(spec.kind, dark);
    draw::fill_circle(buf, w, h, c, d / 2.0, col);
    let at = |fx: f32, fy: f32| (c.0 - d / 2.0 + fx * d, c.1 - d / 2.0 + fy * d);
    let stroke = 0.105 * d;
    match spec.kind {
        ToastKind::Success => {
            draw::stroke_line(buf, w, h, at(0.29, 0.52), at(0.44, 0.66), stroke, 0xFFFFFF);
            draw::stroke_line(buf, w, h, at(0.44, 0.66), at(0.72, 0.37), stroke, 0xFFFFFF);
        }
        ToastKind::Warning | ToastKind::Error => {
            draw::stroke_line(buf, w, h, at(0.5, 0.28), at(0.5, 0.55), stroke, 0xFFFFFF);
            draw::fill_circle(buf, w, h, at(0.5, 0.72), stroke * 0.62, 0xFFFFFF);
        }
        ToastKind::Info => {
            draw::fill_circle(buf, w, h, at(0.5, 0.30), stroke * 0.62, 0xFFFFFF);
            draw::stroke_line(buf, w, h, at(0.5, 0.46), at(0.5, 0.72), stroke, 0xFFFFFF);
        }
    }

    let x = ((PAD_X + ICON + GAP) * sf) as i32;
    if let Some(g) = text::glyphs(TITLE_PX * sf, Weight::Semibold) {
        let g = g.borrow();
        let y = top + (title_h - g.line_height) / 2.0;
        g.draw(buf, w, h, x, y as i32, &l.title, p.title);
    }
    if let Some(g) = text::glyphs(BODY_PX * sf, Weight::Regular) {
        let g = g.borrow();
        let mut y = top + title_h + LINE_GAP * sf;
        for line in &l.body {
            g.draw(buf, w, h, x, (y + (body_lh - g.line_height) / 2.0) as i32, line, p.body);
            y += body_lh;
        }
    }
}

enum Phase {
    Visible { until: Instant },
    FadingOut { until: Instant },
}

pub struct Toast {
    window: Rc<Window>,
    surface: softbuffer::Surface<Rc<Window>, Rc<Window>>,
    _context: softbuffer::Context<Rc<Window>>,
    spec: ToastSpec,
    layout: Layout,
    dark: bool,
    pixels: Vec<u32>,
    size: (u32, u32),
    phase: Phase,
    first_present: bool,
}

/// What the caller should do after [`Toast::tick`].
pub enum Tick {
    /// Wake up again at this time.
    WaitUntil(Instant),
    /// The toast is finished; drop it.
    Done,
}

impl Toast {
    /// Show a toast near the bottom centre of `monitor` (or the primary
    /// monitor).
    pub fn show(
        event_loop: &ActiveEventLoop,
        spec: ToastSpec,
        monitor: Option<MonitorHandle>,
    ) -> Result<Self> {
        let monitor = monitor
            .or_else(|| event_loop.primary_monitor())
            .or_else(|| event_loop.available_monitors().next());
        let sf = monitor.as_ref().map_or(1.0, |m| m.scale_factor()) as f32;
        let dark = event_loop.system_theme().is_none_or(|t| t == Theme::Dark);
        let layout = layout(&spec, sf);
        let (lw, lh) = layout.size;

        let mut attrs = Window::default_attributes()
            .with_title("Snipr")
            .with_decorations(false)
            .with_resizable(false)
            .with_window_level(WindowLevel::AlwaysOnTop)
            .with_active(false)
            .with_visible(false);
        if let Some(m) = &monitor {
            let (mp, ms, msf) = (m.position(), m.size(), m.scale_factor());
            if cfg!(target_os = "macos") {
                // Logical (point) coordinates on macOS.
                let mp = mp.to_logical::<f64>(msf);
                let ms = ms.to_logical::<f64>(msf);
                let x = mp.x + (ms.width - lw as f64) / 2.0;
                let y = mp.y + ms.height - BOTTOM_MARGIN as f64 - lh as f64;
                attrs =
                    attrs.with_position(LogicalPosition::new(x, y)).with_inner_size(LogicalSize::new(lw, lh));
            } else {
                let (pw, ph) = ((lw * sf).round() as i32, (lh * sf).round() as i32);
                let x = mp.x + (ms.width as i32 - pw) / 2;
                let y = mp.y + ms.height as i32 - (BOTTOM_MARGIN * sf) as i32 - ph;
                attrs = attrs
                    .with_position(PhysicalPosition::new(x, y))
                    .with_inner_size(PhysicalSize::new(pw, ph));
            }
        } else {
            attrs = attrs.with_inner_size(LogicalSize::new(lw, lh));
        }
        attrs = crate::platform::toast_attributes(attrs);

        let window = Rc::new(event_loop.create_window(attrs).context("creating toast window")?);
        let _ = window.set_cursor_hittest(false);
        let context = softbuffer::Context::new(window.clone()).map_err(|e| anyhow!("softbuffer: {e}"))?;
        let surface =
            softbuffer::Surface::new(&context, window.clone()).map_err(|e| anyhow!("softbuffer: {e}"))?;
        crate::platform::toast_created(&window, RADIUS as f64);

        let mut toast = Self {
            window,
            surface,
            _context: context,
            spec,
            layout,
            dark,
            pixels: Vec::new(),
            size: (0, 0),
            phase: Phase::Visible { until: Instant::now() },
            first_present: true,
        };
        toast.rerender();
        let _ = toast.present();
        crate::platform::toast_show(&toast.window);
        toast.window.request_redraw();
        toast.phase = Phase::Visible { until: Instant::now() + toast.spec.duration };
        Ok(toast)
    }

    pub fn window_id(&self) -> WindowId {
        self.window.id()
    }

    pub fn handle_event(&mut self, event: &WindowEvent) {
        match event {
            WindowEvent::RedrawRequested => {
                if let Err(e) = self.present() {
                    tracing::debug!("toast present failed: {e:#}");
                }
            }
            WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } => {
                self.rerender();
                self.window.request_redraw();
            }
            _ => {}
        }
    }

    /// Advance the show → fade → done timeline.
    pub fn tick(&mut self, now: Instant) -> Tick {
        match self.phase {
            Phase::Visible { until } if now < until => Tick::WaitUntil(until),
            Phase::Visible { .. } => {
                if crate::platform::toast_fade_out(&self.window) {
                    let until = now + FADE;
                    self.phase = Phase::FadingOut { until };
                    Tick::WaitUntil(until)
                } else {
                    Tick::Done
                }
            }
            Phase::FadingOut { until } if now < until => Tick::WaitUntil(until),
            Phase::FadingOut { .. } => Tick::Done,
        }
    }

    /// Re-lay out and paint at the window's current size and scale.
    fn rerender(&mut self) {
        let s = self.window.inner_size();
        let (w, h) = (s.width.max(1), s.height.max(1));
        let sf = self.window.scale_factor() as f32;
        self.layout = layout(&self.spec, sf);
        paint(&mut self.pixels, w, h, sf, &self.spec, &self.layout, self.dark);
        if let (Some(nw), Some(nh)) = (NonZeroU32::new(w), NonZeroU32::new(h)) {
            let _ = self.surface.resize(nw, nh);
        }
        self.size = (w, h);
    }

    fn present(&mut self) -> Result<()> {
        let mut buf = self.surface.buffer_mut().map_err(|e| anyhow!("{e}"))?;
        if buf.len() != self.pixels.len() {
            return Ok(());
        }
        buf.copy_from_slice(&self.pixels);
        buf.present().map_err(|e| anyhow!("{e}"))?;
        if self.first_present {
            self.first_present = false;
            crate::platform::toast_presented(&self.window);
        }
        Ok(())
    }
}

impl Drop for Toast {
    fn drop(&mut self) {
        self.window.set_visible(false);
    }
}

/// Render a toast into an image, without a window. For design previews.
#[doc(hidden)]
pub fn preview_toast(spec: &ToastSpec, sf: f32, dark: bool) -> image::RgbaImage {
    let l = layout(spec, sf);
    let (w, h) = ((l.size.0 * sf).round() as u32, (l.size.1 * sf).round() as u32);
    let mut buf = Vec::new();
    paint(&mut buf, w, h, sf, spec, &l, dark);
    draw::to_image(&buf, w, h)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layout_respects_width_limits() {
        let short = layout(&ToastSpec::new(ToastKind::Success, "Copied", ""), 1.0);
        assert!(short.size.0 >= MIN_W && short.size.0 <= MAX_W);
        let long = layout(&ToastSpec::new(ToastKind::Error, "x".repeat(300), "word ".repeat(200)), 2.0);
        assert!(long.size.0 <= MAX_W);
        assert!(long.body.len() <= 3);
    }

    #[test]
    fn paint_fills_the_buffer() {
        let spec = ToastSpec::new(ToastKind::Success, "Copied to clipboard", "hello world");
        let l = layout(&spec, 1.0);
        let mut buf = Vec::new();
        paint(&mut buf, 300, 60, 1.0, &spec, &l, true);
        assert_eq!(buf.len(), 300 * 60);
        // The icon disc is drawn in the accent colour.
        let icon_px = buf[(30 * 300 + 22) as usize];
        assert_ne!(icon_px, DARK.bg);
    }
}
