//! Per-stage timing. Printed to stderr in debug builds, or in any build when
//! `SNIP_TIMINGS=1` is set.

use std::sync::atomic::{AtomicU8, Ordering};
use std::time::{Duration, Instant};

/// 0 = not decided yet, 1 = off, 2 = on.
static ENABLED: AtomicU8 = AtomicU8::new(0);

pub fn timings_enabled() -> bool {
    match ENABLED.load(Ordering::Relaxed) {
        0 => {
            let on = cfg!(debug_assertions) || std::env::var_os("SNIP_TIMINGS").is_some_and(|v| v != "0");
            set_timings_enabled(on);
            on
        }
        v => v == 2,
    }
}

/// Override the default (e.g. to keep benchmark output clean).
pub fn set_timings_enabled(on: bool) {
    ENABLED.store(if on { 2 } else { 1 }, Ordering::Relaxed);
}

/// Measures consecutive stages of a pipeline.
pub struct Stopwatch {
    label: &'static str,
    start: Instant,
    last: Instant,
    stages: Vec<(&'static str, Duration)>,
}

impl Stopwatch {
    pub fn start(label: &'static str) -> Self {
        let now = Instant::now();
        Self { label, start: now, last: now, stages: Vec::new() }
    }

    /// Record the time since the previous lap (or start) under `stage`.
    pub fn lap(&mut self, stage: &'static str) -> Duration {
        let now = Instant::now();
        let d = now - self.last;
        self.last = now;
        self.stages.push((stage, d));
        d
    }

    /// Record a stage measured elsewhere (e.g. on another thread).
    pub fn record(&mut self, stage: &'static str, d: Duration) {
        self.stages.push((stage, d));
    }

    pub fn total(&self) -> Duration {
        self.start.elapsed()
    }

    /// Print the stages if timings are enabled.
    pub fn report(&self) {
        if !timings_enabled() {
            return;
        }
        let stages: Vec<String> = self.stages.iter().map(|(n, d)| format!("{n}={:.1}ms", ms(*d))).collect();
        eprintln!("[timing] {}: {} | total={:.1}ms", self.label, stages.join(" "), ms(self.total()));
    }
}

pub fn ms(d: Duration) -> f64 {
    d.as_secs_f64() * 1000.0
}
