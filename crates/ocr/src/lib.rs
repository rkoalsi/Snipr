//! [`OcrsEngine`]: the pure-Rust `ocrs` OCR engine behind Snipr's
//! [`OcrEngine`](snip_core::OcrEngine) trait.

mod models;

use std::path::Path;

use anyhow::{Context, Result};
use image::{GrayImage, RgbaImage};
use ocrs::{ImageSource, OcrEngineParams, TextItem};
use rten::Model;
use snip_core::{OcrEngine, Rect, TextLine};

pub use models::{ensure_models, model_dir, ModelPaths};

// TODO(native-ocr): `snip_ocr::vision::VisionEngine` (macOS, Apple Vision) and
// `snip_ocr::winrt::WinOcrEngine` (Windows.Media.Ocr) would live next to this
// engine and be picked at startup, falling back to ocrs.

pub struct OcrsEngine {
    engine: ocrs::OcrEngine,
}

impl OcrsEngine {
    /// Load the models from the cache directory, downloading them first if
    /// needed.
    pub fn load_default() -> Result<Self> {
        let paths = ensure_models(&model_dir()?)?;
        Self::load(&paths.detection, &paths.recognition)
    }

    pub fn load(detection: &Path, recognition: &Path) -> Result<Self> {
        let detection_model = Model::load_file(detection)
            .with_context(|| format!("loading detection model {}", detection.display()))?;
        let recognition_model = Model::load_file(recognition)
            .with_context(|| format!("loading recognition model {}", recognition.display()))?;
        let engine = ocrs::OcrEngine::new(OcrEngineParams {
            detection_model: Some(detection_model),
            recognition_model: Some(recognition_model),
            ..Default::default()
        })?;
        Ok(Self { engine })
    }

    /// Run the models once on a tiny image so the first real capture doesn't
    /// pay for lazy initialisation (thread pools, weight packing, ...).
    pub fn warm_up(&self) -> Result<()> {
        let mut img = GrayImage::from_pixel(160, 48, image::Luma([255]));
        for y in 18..30 {
            for x in 20..140 {
                if (x / 6) % 2 == 0 {
                    img.put_pixel(x, y, image::Luma([0]));
                }
            }
        }
        self.recognize_bytes(img.as_raw(), img.dimensions()).map(|_| ())
    }

    fn recognize_bytes(&self, bytes: &[u8], dims: (u32, u32)) -> Result<Vec<TextLine>> {
        if dims.0 == 0 || dims.1 == 0 {
            return Ok(Vec::new());
        }
        let input = self.engine.prepare_input(ImageSource::from_bytes(bytes, dims)?)?;
        let words = self.engine.detect_words(&input)?;
        let lines = self.engine.find_text_lines(&input, &words);
        let texts = self.engine.recognize_text(&input, &lines)?;
        Ok(texts
            .into_iter()
            .flatten()
            .filter_map(|line| {
                let text = line.to_string();
                // Single characters are usually spurious detections.
                if text.trim().chars().count() <= 1 {
                    return None;
                }
                let r = line.bounding_rect();
                let bbox = Rect::from_corners(
                    (r.left() as f64, r.top() as f64),
                    (r.right() as f64, r.bottom() as f64),
                );
                // ocrs doesn't expose per-line confidence.
                Some(TextLine { text, bbox, confidence: 1.0 })
            })
            .collect())
    }
}

impl OcrEngine for OcrsEngine {
    fn recognize(&self, img: &RgbaImage) -> Result<Vec<TextLine>> {
        self.recognize_bytes(img.as_raw(), img.dimensions())
    }

    fn recognize_gray(&self, img: &GrayImage) -> Result<Vec<TextLine>> {
        self.recognize_bytes(img.as_raw(), img.dimensions())
    }

    fn name(&self) -> &'static str {
        "ocrs"
    }
}
