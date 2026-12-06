//! Text rendering with the system UI font (SF on macOS, Segoe UI on Windows,
//! Noto/DejaVu/Cantarell on Linux).
//!
//! Glyphs are rasterised on demand by [`GlyphCache::prepare`], which callers
//! run outside their draw paths, so drawing a frame never allocates. Caches are
//! shared per thread (all UI runs on the event-loop thread).

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use ab_glyph::{Font, FontVec, PxScale, ScaleFont, VariableFont};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Weight {
    Regular,
    Semibold,
}

/// Candidate font files, most preferred first.
const REGULAR: &[&str] = &[
    "/System/Library/Fonts/SFNS.ttf",
    "/System/Library/Fonts/Helvetica.ttc",
    "C:\\Windows\\Fonts\\segoeui.ttf",
    "C:\\Windows\\Fonts\\arial.ttf",
    "/usr/share/fonts/truetype/noto/NotoSans-Regular.ttf",
    "/usr/share/fonts/noto/NotoSans-Regular.ttf",
    "/usr/share/fonts/google-noto/NotoSans-Regular.ttf",
    "/usr/share/fonts/google-noto-vf/NotoSans[wght].ttf",
    "/usr/share/fonts/cantarell/Cantarell-VF.otf",
    "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
    "/usr/share/fonts/TTF/DejaVuSans.ttf",
    "/usr/share/fonts/dejavu-sans-fonts/DejaVuSans.ttf",
    "/usr/share/fonts/truetype/ubuntu/Ubuntu-R.ttf",
];

const SEMIBOLD: &[&str] = &[
    "/System/Library/Fonts/SFNS.ttf",
    "C:\\Windows\\Fonts\\seguisb.ttf",
    "C:\\Windows\\Fonts\\segoeuib.ttf",
    "/usr/share/fonts/truetype/noto/NotoSans-SemiBold.ttf",
    "/usr/share/fonts/noto/NotoSans-SemiBold.ttf",
    "/usr/share/fonts/google-noto/NotoSans-SemiBold.ttf",
    "/usr/share/fonts/google-noto-vf/NotoSans[wght].ttf",
    "/usr/share/fonts/cantarell/Cantarell-VF.otf",
    "/usr/share/fonts/truetype/noto/NotoSans-Bold.ttf",
    "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf",
    "/usr/share/fonts/TTF/DejaVuSans-Bold.ttf",
    "/usr/share/fonts/dejavu-sans-fonts/DejaVuSans-Bold.ttf",
    "/usr/share/fonts/truetype/ubuntu/Ubuntu-M.ttf",
];

fn load_font(weight: Weight) -> Option<FontVec> {
    let lists: &[&[&str]] = match weight {
        Weight::Regular => &[REGULAR],
        Weight::Semibold => &[SEMIBOLD, REGULAR],
    };
    lists.iter().flat_map(|l| l.iter()).find_map(|path| {
        let data = std::fs::read(path).ok()?;
        let mut font = FontVec::try_from_vec_and_index(data, 0).ok()?;
        // Variable fonts (SF, Cantarell, Noto VF): pick the weight. A no-op
        // for static fonts.
        font.set_variation(b"wght", if weight == Weight::Semibold { 600.0 } else { 400.0 });
        tracing::debug!("font {weight:?}: {path}");
        Some(font)
    })
}

pub type SharedGlyphs = Rc<RefCell<GlyphCache>>;

thread_local! {
    static CACHES: RefCell<HashMap<(u32, Weight), Option<SharedGlyphs>>> = RefCell::new(HashMap::new());
}

/// The shared cache for a pixel size and weight, or `None` when no system
/// font could be loaded (the UI then draws no text).
pub fn glyphs(px: f32, weight: Weight) -> Option<SharedGlyphs> {
    let key = ((px * 4.0).round() as u32, weight);
    CACHES.with(|c| {
        c.borrow_mut()
            .entry(key)
            .or_insert_with(|| {
                let font = load_font(weight)?;
                let mut cache = GlyphCache::new(font, px);
                cache.prepare(" 0123456789×·…");
                Some(Rc::new(RefCell::new(cache)))
            })
            .clone()
    })
}

struct Glyph {
    id: ab_glyph::GlyphId,
    mask: Vec<u8>,
    width: u32,
    height: u32,
    /// Offset of the mask's top-left from the pen position on the baseline.
    left: i32,
    top: i32,
    advance: f32,
}

pub struct GlyphCache {
    font: FontVec,
    scale: PxScale,
    glyphs: HashMap<char, Glyph>,
    pub ascent: f32,
    pub line_height: f32,
}

impl GlyphCache {
    fn new(font: FontVec, px: f32) -> Self {
        let scale = PxScale::from(px);
        let scaled = font.as_scaled(scale);
        let (ascent, line_height) = (scaled.ascent(), scaled.height());
        Self { font, scale, glyphs: HashMap::new(), ascent, line_height }
    }

    /// Rasterise any characters of `text` not yet in the cache.
    pub fn prepare(&mut self, text: &str) {
        for c in text.chars() {
            if self.glyphs.contains_key(&c) {
                continue;
            }
            let id = self.font.glyph_id(c);
            if id.0 == 0 && c != ' ' {
                continue; // not in this font
            }
            let advance = self.font.as_scaled(self.scale).h_advance(id);
            let glyph = id.with_scale_and_position(self.scale, ab_glyph::point(0.0, 0.0));
            let g = match self.font.outline_glyph(glyph) {
                None => Glyph { id, mask: Vec::new(), width: 0, height: 0, left: 0, top: 0, advance },
                Some(outline) => {
                    let b = outline.px_bounds();
                    let (w, h) = (b.width() as u32, b.height() as u32);
                    let mut mask = vec![0u8; (w * h) as usize];
                    outline.draw(|x, y, cov| {
                        if x < w && y < h {
                            mask[(y * w + x) as usize] = (cov.clamp(0.0, 1.0) * 255.0) as u8;
                        }
                    });
                    Glyph {
                        id,
                        mask,
                        width: w,
                        height: h,
                        left: b.min.x as i32,
                        top: b.min.y as i32,
                        advance,
                    }
                }
            };
            self.glyphs.insert(c, g);
        }
    }

    /// Width of `text` in pixels (prepared characters only), with kerning.
    pub fn measure(&self, text: &str) -> f32 {
        let scaled = self.font.as_scaled(self.scale);
        let mut prev = None;
        let mut w = 0.0;
        for g in text.chars().filter_map(|c| self.glyphs.get(&c)) {
            if let Some(p) = prev {
                w += scaled.kern(p, g.id);
            }
            w += g.advance;
            prev = Some(g.id);
        }
        w
    }

    /// `text` shortened with an ellipsis to fit `max_width`.
    pub fn fit(&mut self, text: &str, max_width: f32) -> String {
        self.prepare(text);
        if self.measure(text) <= max_width {
            return text.to_owned();
        }
        let budget = max_width - self.measure("…");
        let mut out = String::new();
        let mut w = 0.0;
        for c in text.chars() {
            let a = self.glyphs.get(&c).map_or(0.0, |g| g.advance);
            if w + a > budget {
                break;
            }
            w += a;
            out.push(c);
        }
        format!("{}…", out.trim_end())
    }

    /// Word-wrap into at most `max_lines` lines of `max_width`; the last line
    /// is ellipsised if text remains.
    pub fn wrap(&mut self, text: &str, max_width: f32, max_lines: usize) -> Vec<String> {
        self.prepare(text);
        let mut lines: Vec<String> = Vec::new();
        let mut words = text.split_whitespace().peekable();
        while words.peek().is_some() && lines.len() < max_lines {
            let mut line = String::new();
            while let Some(&word) = words.peek() {
                let candidate = if line.is_empty() { word.to_owned() } else { format!("{line} {word}") };
                if self.measure(&candidate) <= max_width || line.is_empty() {
                    line = candidate;
                    words.next();
                    if self.measure(&line) > max_width {
                        break; // a single over-long word; ellipsised below
                    }
                } else {
                    break;
                }
            }
            lines.push(line);
        }
        if let Some(last) = lines.last_mut() {
            let rest: Vec<&str> = words.collect();
            let full = if rest.is_empty() { last.clone() } else { format!("{last} {}", rest.join(" ")) };
            *last = self.fit(&full, max_width);
        }
        lines
    }

    /// Draw `text` with its top-left at (x, y) in colour `rgb`. Characters
    /// that were never prepared are skipped.
    #[allow(clippy::too_many_arguments)]
    pub fn draw(&self, buf: &mut [u32], stride: u32, height: u32, x: i32, y: i32, text: &str, rgb: u32) {
        let baseline = y + self.ascent.round() as i32;
        let scaled = self.font.as_scaled(self.scale);
        let mut pen = x as f32;
        let mut prev = None;
        for c in text.chars() {
            let Some(g) = self.glyphs.get(&c) else { continue };
            if let Some(p) = prev {
                pen += scaled.kern(p, g.id);
            }
            prev = Some(g.id);
            let gx = pen.round() as i32 + g.left;
            let gy = baseline + g.top;
            for row in 0..g.height as i32 {
                let py = gy + row;
                if py < 0 || py >= height as i32 {
                    continue;
                }
                for col in 0..g.width as i32 {
                    let px = gx + col;
                    if px < 0 || px >= stride as i32 {
                        continue;
                    }
                    let a = g.mask[(row as u32 * g.width + col as u32) as usize];
                    if a > 0 {
                        let i = (py as u32 * stride + px as u32) as usize;
                        buf[i] = crate::draw::blend(buf[i], rgb, a);
                    }
                }
            }
            pen += g.advance;
        }
    }
}
