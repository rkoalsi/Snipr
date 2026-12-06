use image::{GrayImage, RgbaImage};

use crate::geom::Rect;

/// One recognised line of text, in the pixel coordinates of the image that was
/// passed to the engine.
#[derive(Clone, Debug, PartialEq)]
pub struct TextLine {
    pub text: String,
    pub bbox: Rect,
    /// 0.0..=1.0. Engines that don't report confidence use 1.0.
    pub confidence: f32,
}

impl TextLine {
    pub fn new(text: impl Into<String>, bbox: Rect) -> Self {
        Self { text: text.into(), bbox, confidence: 1.0 }
    }
}

/// A text recognition backend.
///
/// The POC ships one implementation, `snip_ocr::OcrsEngine` (pure Rust).
// TODO(native-ocr): add an Apple Vision backend (VNRecognizeTextRequest) for macOS
// and a Windows.Media.Ocr backend for Windows behind this trait. Both are much
// faster than a CPU model and support many more languages.
pub trait OcrEngine: Send + Sync {
    fn recognize(&self, img: &RgbaImage) -> anyhow::Result<Vec<TextLine>>;

    /// Recognise text in an already-preprocessed greyscale image. The default
    /// expands it to RGBA; engines that work on greyscale should override this
    /// to skip the conversion.
    fn recognize_gray(&self, img: &GrayImage) -> anyhow::Result<Vec<TextLine>> {
        self.recognize(&image::DynamicImage::ImageLuma8(img.clone()).into_rgba8())
    }

    /// Human-readable engine name for logs.
    fn name(&self) -> &'static str;
}
