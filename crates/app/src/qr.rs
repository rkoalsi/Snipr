//! QR code decoding with rxing.

use image::GrayImage;
use rxing::{BarcodeFormat, DecodeHints};

/// Decode a QR code in the image, if there is one.
pub fn decode(img: &GrayImage) -> Option<String> {
    let (w, h) = img.dimensions();
    // A QR code needs at least 21x21 modules; skip tiny or thin selections.
    if w < 21 || h < 21 {
        return None;
    }
    let mut hints = DecodeHints { AlsoInverted: Some(true), ..Default::default() };
    rxing::helpers::detect_in_luma_slice_with_hints(
        img.as_raw(),
        w,
        h,
        Some(BarcodeFormat::QR_CODE),
        &mut hints,
    )
    .ok()
    .map(|r| r.getText().to_string())
    .filter(|t| !t.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;
    use rxing::Writer;

    fn render_qr(text: &str, size: u32, invert: bool) -> GrayImage {
        let matrix = rxing::qrcode::QRCodeWriter
            .encode(text, &BarcodeFormat::QR_CODE, size as i32, size as i32)
            .unwrap();
        GrayImage::from_fn(matrix.getWidth(), matrix.getHeight(), |x, y| {
            let dark = matrix.get(x, y) != invert;
            image::Luma([if dark { 0 } else { 255 }])
        })
    }

    #[test]
    fn decodes_a_qr_code() {
        let img = render_qr("https://example.com/snipr", 200, false);
        assert_eq!(decode(&img).as_deref(), Some("https://example.com/snipr"));
    }

    #[test]
    fn decodes_an_inverted_qr_code() {
        let img = render_qr("dark mode", 200, true);
        assert_eq!(decode(&img).as_deref(), Some("dark mode"));
    }

    #[test]
    fn no_qr_in_blank_image() {
        assert_eq!(decode(&GrayImage::from_pixel(200, 200, image::Luma([255]))), None);
    }
}
