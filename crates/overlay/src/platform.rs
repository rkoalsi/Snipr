//! Per-platform window placement and tweaks.

use image::RgbaImage;
use snip_capture::Target;
use snip_core::Rect;
use winit::event_loop::{ActiveEventLoop, EventLoop, EventLoopBuilder};
use winit::monitor::MonitorHandle;
use winit::window::{Window, WindowAttributes};

pub fn event_loop_builder() -> EventLoopBuilder<()> {
    let mut b = EventLoop::builder();
    tweak_builder(&mut b);
    b
}

pub fn event_loop_builder_with_user_event<T: 'static>() -> EventLoopBuilder<T> {
    let mut b = EventLoop::<T>::with_user_event();
    tweak_builder(&mut b);
    b
}

#[allow(unused_variables)]
fn tweak_builder<T: 'static>(b: &mut EventLoopBuilder<T>) {
    #[cfg(target_os = "macos")]
    {
        use winit::platform::macos::{ActivationPolicy, EventLoopBuilderExtMacOS};
        // Accessory: no Dock icon, no menu bar takeover.
        b.with_activation_policy(ActivationPolicy::Accessory).with_default_menu(false);
    }
}

/// Size and place the overlay over the captured monitor.
#[allow(unused_variables)]
pub fn place(
    attrs: WindowAttributes,
    event_loop: &ActiveEventLoop,
    target: &Target,
    monitor: Option<MonitorHandle>,
) -> WindowAttributes {
    #[cfg(target_os = "macos")]
    {
        use winit::dpi::{LogicalPosition, LogicalSize};
        use winit::platform::macos::WindowAttributesExtMacOS;
        // macOS "borderless fullscreen" means a new Space with an animation.
        // Instead cover the screen with a plain borderless window. xcap gives
        // the monitor in points, which is winit's logical space on macOS.
        let attrs = attrs.with_has_shadow(false);
        if let Target::Monitor(m) = target {
            return attrs
                .with_position(LogicalPosition::new(m.x, m.y))
                .with_inner_size(LogicalSize::new(m.width, m.height));
        }
        attrs.with_fullscreen(Some(winit::window::Fullscreen::Borderless(monitor)))
    }
    #[cfg(not(target_os = "macos"))]
    {
        #[cfg(windows)]
        let attrs = {
            use winit::platform::windows::WindowAttributesExtWindows;
            attrs.with_skip_taskbar(true)
        };
        // Windows/X11: borderless fullscreen on the matched monitor is instant.
        // Wayland: the compositor picks the output (we can't know the cursor's).
        attrs.with_fullscreen(Some(winit::window::Fullscreen::Borderless(monitor)))
    }
}

#[allow(unused_variables)]
pub fn after_create(window: &Window) {
    #[cfg(target_os = "macos")]
    macos::raise_above_menu_bar(window);
}

pub fn after_close() {
    #[cfg(target_os = "macos")]
    macos::hide_app();
}

/// On Wayland the portal returns the whole desktop. Show the part that
/// belongs to the monitor the overlay landed on. Assumes all monitors share a
/// scale factor; with one monitor the whole image is used.
pub fn desktop_region(window: &Window, img: &RgbaImage) -> Rect {
    let full = Rect::new(0, 0, img.width(), img.height());
    let monitors: Vec<MonitorHandle> = window.available_monitors().collect();
    let (Some(current), true) = (window.current_monitor(), monitors.len() > 1) else {
        return full;
    };
    let (mut x0, mut y0, mut x1, mut y1) = (i32::MAX, i32::MAX, i32::MIN, i32::MIN);
    for m in &monitors {
        let (p, s) = (m.position(), m.size());
        x0 = x0.min(p.x);
        y0 = y0.min(p.y);
        x1 = x1.max(p.x + s.width as i32);
        y1 = y1.max(p.y + s.height as i32);
    }
    let (bw, bh) = ((x1 - x0).max(1) as u32, (y1 - y0).max(1) as u32);
    let p = current.position();
    let s = current.size();
    let r = Rect::new((p.x - x0) as u32, (p.y - y0) as u32, s.width, s.height);
    let mapped = r.map_between((bw, bh), (img.width(), img.height()));
    if mapped.is_empty() {
        full
    } else {
        mapped
    }
}

/// Window attributes for a toast: no focus, no taskbar entry, and on X11 a
/// notification window the window manager leaves alone.
pub fn toast_attributes(attrs: WindowAttributes) -> WindowAttributes {
    #[cfg(target_os = "macos")]
    {
        use winit::platform::macos::WindowAttributesExtMacOS;
        // Transparent so the rounded layer mask shows the desktop behind the
        // corners; shown later with a fade (`toast_show`).
        attrs.with_transparent(true).with_has_shadow(true)
    }
    #[cfg(windows)]
    {
        use winit::platform::windows::WindowAttributesExtWindows;
        // Visible at creation with `active = false` shows it without
        // activating; `set_visible(true)` later would steal focus.
        attrs.with_skip_taskbar(true).with_visible(true)
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        use winit::platform::x11::{WindowAttributesExtX11, WindowType};
        attrs
            .with_override_redirect(true)
            .with_x11_window_type(vec![WindowType::Notification])
            .with_visible(true)
    }
}

/// Platform styling once the toast window and its surface exist.
#[allow(unused_variables)]
pub fn toast_created(window: &Window, radius: f64) {
    #[cfg(target_os = "macos")]
    macos::style_toast(window, radius);
    #[cfg(windows)]
    windows::round_corners(window);
}

/// Bring the toast on screen (macOS: fade in without activating Snipr).
#[allow(unused_variables)]
pub fn toast_show(window: &Window) {
    #[cfg(target_os = "macos")]
    macos::show_toast(window);
}

/// After the first frame is on screen.
#[allow(unused_variables)]
pub fn toast_presented(window: &Window) {
    #[cfg(target_os = "macos")]
    macos::invalidate_shadow(window);
}

/// Start a fade-out. Returns false where fading isn't supported, in which
/// case the caller just closes the toast.
#[allow(unused_variables)]
pub fn toast_fade_out(window: &Window) -> bool {
    #[cfg(target_os = "macos")]
    return macos::fade_out(window);
    #[cfg(not(target_os = "macos"))]
    false
}

/// Window attributes for a panel (the shortcut recorder): a focusable,
/// borderless card styled like the toasts.
pub fn panel_attributes(attrs: WindowAttributes) -> WindowAttributes {
    #[cfg(target_os = "macos")]
    {
        use winit::platform::macos::WindowAttributesExtMacOS;
        attrs.with_transparent(true).with_has_shadow(true)
    }
    #[cfg(not(target_os = "macos"))]
    attrs
}

/// Platform styling once the panel window and its surface exist.
#[allow(unused_variables)]
pub fn panel_created(window: &Window, radius: f64) {
    #[cfg(target_os = "macos")]
    macos::style_panel(window, radius);
    #[cfg(windows)]
    windows::round_corners(window);
}

/// Before showing a panel: Snipr hides itself after each capture (to hand
/// focus back), so bring it back or the panel can't take keyboard focus.
#[allow(unused_variables)]
pub fn panel_show(window: &Window) {
    #[cfg(target_os = "macos")]
    macos::unhide_app();
}

#[cfg(target_os = "macos")]
mod macos {
    use objc2::runtime::AnyObject;
    use objc2::{class, msg_send};
    use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use winit::window::Window;

    /// NSScreenSaverWindowLevel: above the menu bar and the Dock.
    const SCREEN_SAVER_LEVEL: isize = 1000;
    /// NSStatusWindowLevel: above normal and floating windows.
    const STATUS_LEVEL: isize = 25;
    /// canJoinAllSpaces | stationary | ignoresCycle | fullScreenAuxiliary:
    /// also appear over apps in native fullscreen.
    const COLLECTION_BEHAVIOR: usize = 1 | (1 << 4) | (1 << 6) | (1 << 8);

    /// The window's NSView and NSWindow.
    fn handles(window: &Window) -> Option<(*mut AnyObject, *mut AnyObject)> {
        let handle = window.window_handle().ok()?;
        let RawWindowHandle::AppKit(h) = handle.as_raw() else { return None };
        let view = h.ns_view.as_ptr() as *mut AnyObject;
        // SAFETY: ns_view is a valid NSView owned by the live winit window.
        let ns_window: *mut AnyObject = unsafe { msg_send![view, window] };
        (!ns_window.is_null()).then_some((view, ns_window))
    }

    fn app() -> *mut AnyObject {
        // SAFETY: NSApplication is initialised by winit; main thread only.
        unsafe { msg_send![class!(NSApplication), sharedApplication] }
    }

    // SAFETY (all functions below): plain AppKit/CoreAnimation property
    // setters on objects owned by a live winit window, called on the main
    // thread where winit runs.

    pub fn raise_above_menu_bar(window: &Window) {
        let Some((_, ns_window)) = handles(window) else { return };
        unsafe {
            // We hide the app after each capture (see `hide_app`); bring it
            // back so this overlay can become key and receive Esc.
            let _: () = msg_send![app(), unhide: std::ptr::null_mut::<AnyObject>()];
            let _: () = msg_send![ns_window, setLevel: SCREEN_SAVER_LEVEL];
            let _: () = msg_send![ns_window, setCollectionBehavior: COLLECTION_BEHAVIOR];
        }
    }

    /// Give focus back to the app the user was in.
    pub fn hide_app() {
        unsafe {
            let _: () = msg_send![app(), hide: std::ptr::null_mut::<AnyObject>()];
        }
    }

    pub fn style_toast(window: &Window, radius: f64) {
        let Some((view, ns_window)) = handles(window) else { return };
        unsafe {
            let _: () = msg_send![ns_window, setLevel: STATUS_LEVEL];
            let _: () = msg_send![ns_window, setCollectionBehavior: COLLECTION_BEHAVIOR];
            let _: () = msg_send![ns_window, setIgnoresMouseEvents: true];
            let _: () = msg_send![ns_window, setAlphaValue: 0.0f64];
            // Round the corners by masking the view's layer (softbuffer draws
            // into a sublayer of it).
            let _: () = msg_send![view, setWantsLayer: true];
            let layer: *mut AnyObject = msg_send![view, layer];
            if !layer.is_null() {
                let _: () = msg_send![layer, setCornerRadius: radius];
                let _: () = msg_send![layer, setMasksToBounds: true];
            }
        }
    }

    pub fn style_panel(window: &Window, radius: f64) {
        let Some((view, ns_window)) = handles(window) else { return };
        unsafe {
            let _: () = msg_send![ns_window, setLevel: STATUS_LEVEL];
            let _: () = msg_send![ns_window, setCollectionBehavior: COLLECTION_BEHAVIOR];
            let _: () = msg_send![view, setWantsLayer: true];
            let layer: *mut AnyObject = msg_send![view, layer];
            if !layer.is_null() {
                let _: () = msg_send![layer, setCornerRadius: radius];
                let _: () = msg_send![layer, setMasksToBounds: true];
            }
        }
    }

    pub fn unhide_app() {
        unsafe {
            let _: () = msg_send![app(), unhide: std::ptr::null_mut::<AnyObject>()];
        }
    }

    pub fn show_toast(window: &Window) {
        let Some((_, ns_window)) = handles(window) else { return };
        unsafe {
            // Show Snipr's windows again without taking focus from the app
            // the user is working in.
            let _: () = msg_send![app(), unhideWithoutActivation];
            let _: () = msg_send![ns_window, orderFrontRegardless];
            let animator: *mut AnyObject = msg_send![ns_window, animator];
            let _: () = msg_send![animator, setAlphaValue: 1.0f64];
        }
    }

    pub fn invalidate_shadow(window: &Window) {
        let Some((_, ns_window)) = handles(window) else { return };
        unsafe {
            let _: () = msg_send![ns_window, invalidateShadow];
        }
    }

    pub fn fade_out(window: &Window) -> bool {
        let Some((_, ns_window)) = handles(window) else { return false };
        unsafe {
            let animator: *mut AnyObject = msg_send![ns_window, animator];
            let _: () = msg_send![animator, setAlphaValue: 0.0f64];
        }
        true
    }
}

#[cfg(windows)]
mod windows {
    use windows_sys::Win32::Graphics::Dwm::{
        DwmSetWindowAttribute, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND,
    };
    use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use winit::window::Window;

    /// Windows 11 rounded corners (and the matching shadow). Ignored on
    /// Windows 10, where the toast stays square.
    pub fn round_corners(window: &Window) {
        let Ok(handle) = window.window_handle() else { return };
        let RawWindowHandle::Win32(h) = handle.as_raw() else { return };
        let pref = DWMWCP_ROUND;
        // SAFETY: valid HWND of a live window; the attribute value is a
        // DWM_WINDOW_CORNER_PREFERENCE passed by pointer with its size.
        unsafe {
            DwmSetWindowAttribute(
                h.hwnd.get() as _,
                DWMWA_WINDOW_CORNER_PREFERENCE as u32,
                &pref as *const _ as *const _,
                std::mem::size_of_val(&pref) as u32,
            );
        }
    }
}
