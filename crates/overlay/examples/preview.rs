//! Render the overlay and toast designs to PNGs, without opening windows.
//! `cargo run -p snip-overlay --example preview -- <screenshot.png> <out-dir>`

use snip_core::Rect;
use snip_overlay::{preview_toast, ToastKind, ToastSpec};

fn main() -> anyhow::Result<()> {
    let mut args = std::env::args().skip(1);
    let shot = image::open(args.next().unwrap_or_else(|| "assets/samples/light.png".into()))?.into_rgba8();
    let out = std::path::PathBuf::from(args.next().unwrap_or_else(|| ".".into()));
    std::fs::create_dir_all(&out)?;
    let (w, h) = shot.dimensions();

    snip_overlay::preview_overlay(&shot, None, (w * 2 / 3, h * 2 / 3), 2.0)
        .save(out.join("overlay-idle.png"))?;
    let sel = Rect::new(w / 6, h / 3, w / 2, h / 4);
    snip_overlay::preview_overlay(&shot, Some(sel), (sel.right(), sel.bottom()), 2.0)
        .save(out.join("overlay-drag.png"))?;

    let toasts = [
        ("success", ToastSpec::new(ToastKind::Success, "Copied to clipboard", "“Snipr turns any text on your screen into text you can paste. Press the hotkey…”")),
        ("qr", ToastSpec::new(ToastKind::Success, "QR code copied", "https://example.com/snipr")),
        ("empty", ToastSpec::new(ToastKind::Warning, "No text found", "Try selecting a larger area, or text with more contrast.")),
        ("error", ToastSpec::new(ToastKind::Error, "Screen Recording permission needed", "Turn on Snipr in System Settings → Privacy & Security → Screen Recording, then reopen Snipr.")),
        ("ready", ToastSpec::new(ToastKind::Info, "Snipr is running", "Press ⌘⇧2 to copy text from anywhere on screen.")),
    ];
    for (name, spec) in &toasts {
        for dark in [true, false] {
            let file = format!("toast-{name}-{}.png", if dark { "dark" } else { "light" });
            preview_toast(spec, 2.0, dark).save(out.join(file))?;
        }
    }
    println!("wrote previews to {}", out.display());
    Ok(())
}
