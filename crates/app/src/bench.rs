//! `snip ocr --bench`: latency of the recognition pipeline on sample images.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use anyhow::{Context, Result};
use snip_core::{timing, JoinMode};

use crate::{engine, pipeline};

pub fn run(images: &[PathBuf], iterations: usize, join: JoinMode) -> Result<()> {
    let images = if images.is_empty() { default_samples()? } else { images.to_vec() };
    let iterations = iterations.max(1);
    timing::set_timings_enabled(false);

    let t = Instant::now();
    let engine = engine::load_blocking()?;
    println!("engine load + warm-up: {:.0} ms", timing::ms(t.elapsed()));
    println!(
        "{} iterations per image, {} build, {} threads\n",
        iterations,
        if cfg!(debug_assertions) { "debug" } else { "release" },
        std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1)
    );
    println!("{:<14} {:>11} {:>9} {:>9} {:>9} {:>9}", "image", "size", "p50", "p95", "min", "max");

    for path in &images {
        let img = image::open(path).with_context(|| format!("opening {}", path.display()))?.into_rgba8();
        let first = pipeline::recognize(engine.as_ref(), &img, join)?;
        let mut times: Vec<Duration> = (0..iterations)
            .map(|_| {
                let t = Instant::now();
                let _ = pipeline::recognize(engine.as_ref(), &img, join);
                t.elapsed()
            })
            .collect();
        times.sort();
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        println!(
            "{:<14} {:>11} {:>7.1}ms {:>7.1}ms {:>7.1}ms {:>7.1}ms",
            name,
            format!("{}x{}", img.width(), img.height()),
            timing::ms(percentile(&times, 50)),
            timing::ms(percentile(&times, 95)),
            timing::ms(times[0]),
            timing::ms(*times.last().unwrap()),
        );
        for line in first.text.lines() {
            println!("    | {line}");
        }
    }
    Ok(())
}

/// Nearest-rank percentile of sorted samples.
fn percentile(sorted: &[Duration], p: usize) -> Duration {
    let rank = (p * sorted.len()).div_ceil(100).max(1);
    sorted[rank.min(sorted.len()) - 1]
}

fn default_samples() -> Result<Vec<PathBuf>> {
    let candidates =
        [PathBuf::from("assets/samples"), Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/samples")];
    let dir = candidates.iter().find(|d| d.is_dir()).context("assets/samples not found; pass image paths")?;
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir)?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("png")))
        .collect();
    files.sort();
    Ok(files)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn percentiles() {
        let v: Vec<Duration> = (1..=20).map(Duration::from_millis).collect();
        assert_eq!(percentile(&v, 50), Duration::from_millis(10));
        assert_eq!(percentile(&v, 95), Duration::from_millis(19));
        assert_eq!(percentile(&v[..1], 95), Duration::from_millis(1));
    }
}
