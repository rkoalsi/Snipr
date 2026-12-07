//! Pixel helpers for 0x00RRGGBB softbuffer surfaces.

use image::RgbaImage;
use snip_core::Rect;

#[inline]
pub fn pack(r: u8, g: u8, b: u8) -> u32 {
    (r as u32) << 16 | (g as u32) << 8 | b as u32
}

/// Darken a pixel to ~45% brightness.
#[inline]
pub fn dim(p: u32) -> u32 {
    let f = |c: u32| ((c & 0xFF) * 115) >> 8;
    f(p >> 16) << 16 | f(p >> 8) << 8 | f(p)
}

/// Blend `fg` over `bg` with alpha 0..=255.
#[inline]
pub fn blend(bg: u32, fg: u32, a: u8) -> u32 {
    let a = a as u32;
    let mix = |s: u32| {
        let b = (bg >> s) & 0xFF;
        let f = (fg >> s) & 0xFF;
        ((f * a + b * (255 - a) + 127) / 255) << s
    };
    mix(16) | mix(8) | mix(0)
}

/// Build the bright and dimmed copies of `source` (a region of `img`) at
/// `size`, reusing the vectors' allocations. Nearest-neighbour scaling when
/// the window and screenshot sizes differ.
pub fn build_layers(
    img: &RgbaImage,
    source: Rect,
    size: (u32, u32),
    bright: &mut Vec<u32>,
    dimmed: &mut Vec<u32>,
) {
    let (w, h) = size;
    let n = (w * h) as usize;
    bright.clear();
    bright.reserve(n);
    let raw = img.as_raw();
    let stride = img.width() as usize * 4;
    let same = source.width == w && source.height == h;
    for y in 0..h {
        let sy = if same { y } else { (y as u64 * source.height as u64 / h as u64) as u32 };
        let row = (source.y + sy) as usize * stride;
        if same {
            let start = row + source.x as usize * 4;
            bright.extend(
                raw[start..start + w as usize * 4].as_chunks::<4>().0.iter().map(|p| pack(p[0], p[1], p[2])),
            );
        } else {
            bright.extend((0..w).map(|x| {
                let sx = source.x + (x as u64 * source.width as u64 / w as u64) as u32;
                let i = row + sx as usize * 4;
                pack(raw[i], raw[i + 1], raw[i + 2])
            }));
        }
    }
    dimmed.clear();
    dimmed.extend(bright.iter().map(|&p| dim(p)));
}

/// Fill a rounded rectangle with an anti-aliased edge, blended at `alpha`.
#[allow(clippy::too_many_arguments)]
pub fn fill_rounded_rect(
    buf: &mut [u32],
    stride: u32,
    height: u32,
    r: (i32, i32, i32, i32),
    radius: f32,
    rgb: u32,
    alpha: u8,
) {
    let (x0, y0, w, h) = r;
    if w <= 0 || h <= 0 {
        return;
    }
    // A radius over half the box would make the clamp below panic (min > max).
    let radius = radius.min(w as f32 / 2.0).min(h as f32 / 2.0).max(0.0);
    for y in y0.max(0)..(y0 + h).min(height as i32) {
        for x in x0.max(0)..(x0 + w).min(stride as i32) {
            // Distance outside the rounded corner, for anti-aliasing.
            let cx = (x as f32 + 0.5).clamp(x0 as f32 + radius, (x0 + w) as f32 - radius);
            let cy = (y as f32 + 0.5).clamp(y0 as f32 + radius, (y0 + h) as f32 - radius);
            let d = ((x as f32 + 0.5 - cx).powi(2) + (y as f32 + 0.5 - cy).powi(2)).sqrt() - radius;
            let cover = (0.5 - d).clamp(0.0, 1.0);
            if cover > 0.0 {
                let i = (y as u32 * stride + x as u32) as usize;
                buf[i] = blend(buf[i], rgb, (alpha as f32 * cover) as u8);
            }
        }
    }
}

/// 1px outline on the inside edge of `r`, blended at `alpha`.
pub fn outline_blend(buf: &mut [u32], stride: u32, r: Rect, rgb: u32, alpha: u8) {
    if r.is_empty() {
        return;
    }
    let s = stride as usize;
    let (x0, y0, x1, y1) = (r.x as usize, r.y as usize, (r.right() - 1) as usize, (r.bottom() - 1) as usize);
    for x in x0..=x1 {
        buf[y0 * s + x] = blend(buf[y0 * s + x], rgb, alpha);
        buf[y1 * s + x] = blend(buf[y1 * s + x], rgb, alpha);
    }
    for y in y0 + 1..y1 {
        buf[y * s + x0] = blend(buf[y * s + x0], rgb, alpha);
        buf[y * s + x1] = blend(buf[y * s + x1], rgb, alpha);
    }
}

/// 1px outline drawn on the inside edge of `r`.
pub fn outline(buf: &mut [u32], stride: u32, r: Rect, rgb: u32) {
    if r.is_empty() {
        return;
    }
    let s = stride as usize;
    let (x0, y0, x1, y1) = (r.x as usize, r.y as usize, (r.right() - 1) as usize, (r.bottom() - 1) as usize);
    buf[y0 * s + x0..=y0 * s + x1].fill(rgb);
    buf[y1 * s + x0..=y1 * s + x1].fill(rgb);
    for y in y0..=y1 {
        buf[y * s + x0] = rgb;
        buf[y * s + x1] = rgb;
    }
}

/// Blend an anti-aliased shape given by its signed distance function
/// (negative inside, in pixels) over the bounding box `(x0, y0, x1, y1)`.
fn fill_sdf(
    buf: &mut [u32],
    stride: u32,
    height: u32,
    bounds: (f32, f32, f32, f32),
    rgb: u32,
    sdf: impl Fn(f32, f32) -> f32,
) {
    let (x0, y0, x1, y1) = bounds;
    let ys = (y0.floor().max(0.0) as u32)..(y1.ceil().min(height as f32) as u32);
    for y in ys {
        for x in (x0.floor().max(0.0) as u32)..(x1.ceil().min(stride as f32) as u32) {
            let cover = (0.5 - sdf(x as f32 + 0.5, y as f32 + 0.5)).clamp(0.0, 1.0);
            if cover > 0.0 {
                let i = (y * stride + x) as usize;
                buf[i] = blend(buf[i], rgb, (cover * 255.0) as u8);
            }
        }
    }
}

/// Anti-aliased filled circle.
pub fn fill_circle(buf: &mut [u32], stride: u32, height: u32, c: (f32, f32), r: f32, rgb: u32) {
    let b = (c.0 - r - 1.0, c.1 - r - 1.0, c.0 + r + 1.0, c.1 + r + 1.0);
    fill_sdf(buf, stride, height, b, rgb, |x, y| ((x - c.0).powi(2) + (y - c.1).powi(2)).sqrt() - r);
}

/// Anti-aliased line segment with round caps, `width` pixels thick.
pub fn stroke_line(
    buf: &mut [u32],
    stride: u32,
    height: u32,
    a: (f32, f32),
    b: (f32, f32),
    width: f32,
    rgb: u32,
) {
    let h = width / 2.0;
    let bounds =
        (a.0.min(b.0) - h - 1.0, a.1.min(b.1) - h - 1.0, a.0.max(b.0) + h + 1.0, a.1.max(b.1) + h + 1.0);
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let len2 = (dx * dx + dy * dy).max(1e-6);
    fill_sdf(buf, stride, height, bounds, rgb, |x, y| {
        let t = (((x - a.0) * dx + (y - a.1) * dy) / len2).clamp(0.0, 1.0);
        ((x - a.0 - t * dx).powi(2) + (y - a.1 - t * dy).powi(2)).sqrt() - h
    });
}

/// Blend a full-width horizontal and full-height vertical 1px line through
/// (x, y): the crosshair guides.
pub fn guides(buf: &mut [u32], stride: u32, height: u32, x: u32, y: u32, rgb: u32, alpha: u8) {
    if y < height {
        let row = (y * stride) as usize;
        for p in &mut buf[row..row + stride as usize] {
            *p = blend(*p, rgb, alpha);
        }
    }
    if x < stride {
        for yy in 0..height {
            let i = (yy * stride + x) as usize;
            buf[i] = blend(buf[i], rgb, alpha);
        }
    }
}

/// Convert a 0RGB buffer to an image (previews and tests).
pub fn to_image(buf: &[u32], w: u32, h: u32) -> RgbaImage {
    RgbaImage::from_fn(w, h, |x, y| {
        let p = buf[(y * w + x) as usize];
        image::Rgba([(p >> 16) as u8, (p >> 8) as u8, p as u8, 255])
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dim_and_blend() {
        assert_eq!(dim(0xFFFFFF), pack(114, 114, 114));
        assert_eq!(blend(0x000000, 0xFFFFFF, 255), 0xFFFFFF);
        assert_eq!(blend(0x000000, 0xFFFFFF, 0), 0x000000);
    }

    #[test]
    fn rounded_rect_tolerates_oversized_radius() {
        let mut buf = vec![0u32; 20 * 10];
        // Radius bigger than half the box used to panic in f32::clamp.
        fill_rounded_rect(&mut buf, 20, 10, (2, 2, 6, 4), 50.0, 0xFFFFFF, 255);
        fill_rounded_rect(&mut buf, 20, 10, (2, 2, 0, 4), 3.0, 0xFFFFFF, 255);
        assert_ne!(buf[5 * 20 + 5], 0);
    }

    #[test]
    fn layers_scale_to_window() {
        let img = RgbaImage::from_fn(4, 2, |x, _| image::Rgba([x as u8 * 60, 0, 0, 255]));
        let (mut b, mut d) = (Vec::new(), Vec::new());
        build_layers(&img, Rect::new(0, 0, 4, 2), (2, 1), &mut b, &mut d);
        assert_eq!(b, vec![pack(0, 0, 0), pack(120, 0, 0)]);
        build_layers(&img, Rect::new(2, 0, 2, 2), (2, 2), &mut b, &mut d);
        assert_eq!(b[0], pack(120, 0, 0));
        assert_eq!(d.len(), 4);
    }
}
