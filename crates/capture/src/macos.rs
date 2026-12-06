//! macOS Screen Recording permission handling.

use image::RgbaImage;

#[link(name = "CoreGraphics", kind = "framework")]
extern "C" {
    fn CGPreflightScreenCaptureAccess() -> bool;
    fn CGRequestScreenCaptureAccess() -> bool;
}

/// Fail with instructions if the permission hasn't been granted. The first
/// time, this also makes macOS show its permission prompt.
pub fn ensure_screen_recording_permission() -> anyhow::Result<()> {
    // SAFETY: plain CoreGraphics calls without arguments.
    if unsafe { CGPreflightScreenCaptureAccess() } {
        return Ok(());
    }
    unsafe { CGRequestScreenCaptureAccess() };
    Err(permission_error(None))
}

pub fn permission_error(detail: Option<String>) -> anyhow::Error {
    anyhow::Error::new(crate::PermissionDenied { detail })
}

/// Without permission, captures can come back fully transparent or a single
/// flat colour.
pub fn looks_blank(img: &RgbaImage) -> bool {
    let raw = img.as_raw();
    if raw.is_empty() {
        return true;
    }
    let first = &raw[..4];
    raw.as_chunks::<4>().0.iter().step_by(97).all(|p| p[3] == 0 || p[..] == *first)
}
