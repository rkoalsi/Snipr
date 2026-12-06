//! Crop -> preprocess -> (QR || OCR) -> text.

use std::time::Instant;

use anyhow::Result;
use image::RgbaImage;
use snip_core::preprocess::preprocess;
use snip_core::{join_lines, JoinMode, OcrEngine, Stopwatch};

use crate::qr;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    Qr,
    Ocr,
}

#[derive(Debug)]
pub struct Recognized {
    pub text: String,
    /// `None` when nothing was found.
    pub source: Option<Source>,
}

/// Recognise the text (or QR payload) in an already-cropped selection.
pub fn recognize(engine: &dyn OcrEngine, crop: &RgbaImage, join: JoinMode) -> Result<Recognized> {
    let mut sw = Stopwatch::start("recognize");
    let pre = preprocess(crop);
    sw.lap("preprocess");

    // QR decoding and OCR run at the same time; QR wins if it decodes.
    let (qr, ocr) = std::thread::scope(|s| {
        let qr = s.spawn(|| {
            let t = Instant::now();
            (qr::decode(&pre.original_gray), t.elapsed())
        });
        let t = Instant::now();
        let ocr = engine.recognize_gray(&pre.image);
        let ocr_time = t.elapsed();
        (qr.join().expect("QR thread panicked"), (ocr, ocr_time))
    });
    let ((qr, qr_time), (lines, ocr_time)) = (qr, ocr);
    sw.lap("qr||ocr");
    sw.record("  qr", qr_time);
    sw.record("  ocr", ocr_time);

    let result = if let Some(payload) = qr {
        Recognized { text: payload, source: Some(Source::Qr) }
    } else {
        let text = join_lines(&lines?, join);
        let source = (!text.is_empty()).then_some(Source::Ocr);
        Recognized { text, source }
    };
    sw.lap("join");
    tracing::debug!(
        inverted = pre.inverted,
        scale = pre.scale,
        text_height = ?pre.text_height,
        "preprocess"
    );
    sw.report();
    Ok(result)
}
