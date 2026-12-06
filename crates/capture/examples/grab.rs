//! Capture the monitor under the cursor and save it as a PNG.
//! `cargo run -p snip-capture --example grab -- out.png`

fn main() -> anyhow::Result<()> {
    let out = std::env::args().nth(1).unwrap_or_else(|| "capture.png".into());
    let t = std::time::Instant::now();
    let shot = snip_capture::capture_monitor_at_cursor()?;
    println!(
        "captured {:?} in {:.1} ms: {:?}",
        shot.image.dimensions(),
        t.elapsed().as_secs_f64() * 1e3,
        shot.target
    );
    shot.image.save(&out)?;
    println!("saved {out}");
    Ok(())
}
