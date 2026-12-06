//! Image preprocessing before OCR: greyscale, dark-mode inversion and
//! upscaling of small text.

use image::{imageops, GrayImage, RgbaImage};

/// Tunables for [`preprocess_with`].
#[derive(Clone, Copy, Debug)]
pub struct PreprocessOptions {
    /// Always upscale selections shorter than this (physical pixels).
    pub min_height: u32,
    /// Upscale when the estimated text line height is below this.
    pub small_text_px: u32,
    /// Never upscale past this width or height.
    pub max_side: u32,
}

impl Default for PreprocessOptions {
    fn default() -> Self {
        Self { min_height: 40, small_text_px: 16, max_side: 4096 }
    }
}

/// The OCR-ready image and what was done to it.
pub struct Preprocessed {
    /// Dark text on a light background.
    pub image: GrayImage,
    /// Greyscale at the original size and polarity, used for QR decoding.
    pub original_gray: GrayImage,
    pub inverted: bool,
    /// 1 or 2. Divide engine coordinates by this to get back to the input.
    pub scale: u32,
    pub mean_brightness: f32,
    pub text_height: Option<u32>,
}

pub fn preprocess(img: &RgbaImage) -> Preprocessed {
    preprocess_with(img, &PreprocessOptions::default())
}

pub fn preprocess_with(img: &RgbaImage, opts: &PreprocessOptions) -> Preprocessed {
    let original_gray = to_grayscale(img);
    let mean = mean_brightness(&original_gray);
    let mut gray = original_gray.clone();
    let inverted = mean < 0.5;
    if inverted {
        invert(&mut gray);
    }

    let text_height = estimate_text_height(&gray);
    let small = gray.height() < opts.min_height || text_height.is_some_and(|h| h < opts.small_text_px);
    let fits = gray.width() * 2 <= opts.max_side && gray.height() * 2 <= opts.max_side;
    let (image, scale) = if small && fits && !gray.is_empty() {
        (imageops::resize(&gray, gray.width() * 2, gray.height() * 2, imageops::FilterType::Lanczos3), 2)
    } else {
        (gray, 1)
    };

    Preprocessed { image, original_gray, inverted, scale, mean_brightness: mean, text_height }
}

/// BT.601 luma, alpha ignored. Integer maths: this runs on every capture.
pub fn to_grayscale(img: &RgbaImage) -> GrayImage {
    let mut out = Vec::with_capacity((img.width() * img.height()) as usize);
    out.extend(
        img.as_raw()
            .as_chunks::<4>()
            .0
            .iter()
            .map(|p| ((p[0] as u32 * 77 + p[1] as u32 * 150 + p[2] as u32 * 29 + 128) >> 8) as u8),
    );
    GrayImage::from_raw(img.width(), img.height(), out).expect("buffer size matches")
}

/// Mean brightness in 0.0..=1.0. Returns 1.0 for an empty image.
pub fn mean_brightness(img: &GrayImage) -> f32 {
    let raw = img.as_raw();
    if raw.is_empty() {
        return 1.0;
    }
    let sum: u64 = raw.iter().map(|&v| v as u64).sum();
    sum as f32 / (raw.len() as f32 * 255.0)
}

pub fn invert(img: &mut GrayImage) {
    for v in img.iter_mut() {
        *v = 255 - *v;
    }
}

/// Estimate the typical height of a text line (in pixels) from the horizontal
/// projection profile of the binarised image. Expects dark text on light.
/// Returns `None` when no text-like rows are found.
pub fn estimate_text_height(img: &GrayImage) -> Option<u32> {
    let (w, h) = img.dimensions();
    if w == 0 || h == 0 {
        return None;
    }
    let (lo, hi) = img.iter().fold((255u8, 0u8), |(lo, hi), &v| (lo.min(v), hi.max(v)));
    if hi - lo < 32 {
        return None; // flat image, no text
    }
    // Otsu returns the last value of the dark class, so ink is `<= level`.
    let level = imageproc::contrast::otsu_level(img).clamp(lo, hi - 1);
    // A row counts as ink if a few pixels in it are darker than the threshold.
    let min_ink = (w / 200).max(1);
    let ink_rows: Vec<bool> = img
        .as_raw()
        .chunks_exact(w as usize)
        .map(|row| row.iter().filter(|&&v| v <= level).count() as u32 >= min_ink)
        .collect();

    let mut runs = Vec::new();
    let mut run = 0u32;
    for &ink in ink_rows.iter().chain(std::iter::once(&false)) {
        if ink {
            run += 1;
        } else if run > 0 {
            // Ignore 1-2px runs (rules, underlines, noise).
            if run > 2 {
                runs.push(run);
            }
            run = 0;
        }
    }
    if runs.is_empty() {
        return None;
    }
    runs.sort_unstable();
    Some(runs[runs.len() / 2])
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;

    fn solid(w: u32, h: u32, v: u8) -> RgbaImage {
        RgbaImage::from_pixel(w, h, Rgba([v, v, v, 255]))
    }

    /// Draw `lines` horizontal bars of height `line_h` (fake text lines).
    fn striped(w: u32, h: u32, bg: u8, fg: u8, line_h: u32, gap: u32) -> RgbaImage {
        let mut img = solid(w, h, bg);
        let mut y = gap;
        while y + line_h < h {
            for yy in y..y + line_h {
                for x in 10..w - 10 {
                    img.put_pixel(x, yy, Rgba([fg, fg, fg, 255]));
                }
            }
            y += line_h + gap;
        }
        img
    }

    #[test]
    fn light_mode_is_not_inverted() {
        let p = preprocess(&striped(300, 200, 250, 20, 30, 20));
        assert!(!p.inverted);
        assert_eq!(p.image.get_pixel(0, 0).0[0], 250);
    }

    #[test]
    fn dark_mode_is_inverted_to_dark_on_light() {
        let p = preprocess(&striped(300, 200, 30, 230, 30, 20));
        assert!(p.inverted);
        assert!(p.mean_brightness < 0.5);
        // Background (was 30) becomes light, text (was 230) becomes dark.
        assert_eq!(p.image.get_pixel(0, 0).0[0], 255 - 30);
        assert_eq!(p.image.get_pixel(50, 25).0[0], 255 - 230);
        // QR decoding keeps the original polarity.
        assert_eq!(p.original_gray.get_pixel(0, 0).0[0], 30);
    }

    #[test]
    fn brightness_boundary() {
        assert!(!preprocess(&solid(10, 10, 255)).inverted);
        assert!(preprocess(&solid(10, 10, 0)).inverted);
        assert!((mean_brightness(&to_grayscale(&solid(4, 4, 51))) - 0.2).abs() < 0.01);
    }

    #[test]
    fn short_selection_is_upscaled_2x() {
        let p = preprocess(&striped(200, 30, 255, 0, 12, 6));
        assert_eq!(p.scale, 2);
        assert_eq!(p.image.dimensions(), (400, 60));
    }

    #[test]
    fn small_text_in_tall_selection_is_upscaled() {
        let p = preprocess(&striped(400, 300, 255, 0, 10, 20));
        assert_eq!(p.text_height, Some(10));
        assert_eq!(p.scale, 2);
    }

    #[test]
    fn large_text_is_left_alone() {
        let p = preprocess(&striped(400, 300, 255, 0, 40, 60));
        assert_eq!(p.text_height, Some(40));
        assert_eq!(p.scale, 1);
        assert_eq!(p.image.dimensions(), (400, 300));
    }

    #[test]
    fn grayscale_uses_luma_weights() {
        let img = RgbaImage::from_pixel(1, 1, Rgba([255, 0, 0, 255]));
        assert_eq!(to_grayscale(&img).get_pixel(0, 0).0[0], 77);
    }
}
