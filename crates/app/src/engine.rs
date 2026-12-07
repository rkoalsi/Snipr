//! Loading the OCR engine once and sharing it.

use std::sync::{Arc, OnceLock};
use std::time::Instant;

use anyhow::{anyhow, Result};
use snip_core::OcrEngine;
use snip_ocr::OcrsEngine;

pub type SharedEngine = Arc<dyn OcrEngine>;

/// Load and warm up the default engine on the current thread.
pub fn load_blocking() -> Result<SharedEngine> {
    let t = Instant::now();
    // TODO(native-ocr): prefer Apple Vision / Windows.Media.Ocr when available.
    let engine = OcrsEngine::load_default()?;
    let loaded = t.elapsed();
    engine.warm_up()?;
    tracing::info!(
        "OCR engine '{}' ready (load {:.0} ms, warm-up {:.0} ms)",
        engine.name(),
        loaded.as_secs_f64() * 1000.0,
        (t.elapsed() - loaded).as_secs_f64() * 1000.0
    );
    Ok(Arc::new(engine))
}

/// An engine being loaded on a background thread. Cloneable; `get` blocks
/// until loading has finished.
#[derive(Clone)]
pub struct EngineSlot(Arc<OnceLock<Result<SharedEngine, String>>>);

impl EngineSlot {
    /// Start loading in the background; `on_done` runs on the loader thread.
    pub fn load_in_background(on_done: impl FnOnce(Result<(), String>) + Send + 'static) -> Self {
        let slot = Self(Arc::new(OnceLock::new()));
        let cell = slot.0.clone();
        std::thread::Builder::new()
            .name("ocr-load".into())
            .spawn(move || {
                let result = load_blocking().map_err(|e| format!("{e:#}"));
                let status = result.as_ref().map(|_| ()).map_err(Clone::clone);
                let _ = cell.set(result);
                on_done(status);
            })
            .expect("spawning loader thread");
        slot
    }

    /// True once loading has finished with an error.
    pub fn failed(&self) -> bool {
        matches!(self.0.get(), Some(Err(_)))
    }

    pub fn get(&self) -> Result<SharedEngine> {
        self.0.wait().clone().map_err(|e| anyhow!("OCR engine failed to load: {e}"))
    }
}
