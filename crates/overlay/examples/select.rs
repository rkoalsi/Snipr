//! Try the selection overlay on any image, without screen capture:
//! `cargo run -p snip-overlay --example select -- assets/samples/light.png`
//! The image is stretched over the monitor under the cursor.

use snip_capture::{Screenshot, Target};

fn main() -> anyhow::Result<()> {
    let path = std::env::args().nth(1).unwrap_or_else(|| "assets/samples/light.png".into());
    let image = image::open(&path)?.into_rgba8();
    let target = snip_capture::monitor_info_at_cursor().map(Target::Monitor).unwrap_or(Target::Desktop);
    let (_, rect) = snip_overlay::select_area(Screenshot { image, target })?;
    println!("selection: {rect:?}");
    Ok(())
}
