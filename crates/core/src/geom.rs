//! Integer pixel rectangles and the coordinate conversions between logical
//! (DPI-independent) and physical (device) pixels.

/// An axis-aligned rectangle in pixel coordinates. `x`/`y` is the top-left
/// corner; the rectangle covers `x..x+width` and `y..y+height`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Rect {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

impl Rect {
    pub const fn new(x: u32, y: u32, width: u32, height: u32) -> Self {
        Self { x, y, width, height }
    }

    /// The smallest pixel rectangle that contains the area between two
    /// (possibly unordered) corner points, e.g. the start and end of a drag.
    /// Negative coordinates are clamped to zero.
    pub fn from_corners(a: (f64, f64), b: (f64, f64)) -> Self {
        let x0 = a.0.min(b.0).max(0.0).floor();
        let y0 = a.1.min(b.1).max(0.0).floor();
        let x1 = a.0.max(b.0).max(0.0).ceil();
        let y1 = a.1.max(b.1).max(0.0).ceil();
        Self::new(x0 as u32, y0 as u32, (x1 - x0) as u32, (y1 - y0) as u32)
    }

    pub const fn right(&self) -> u32 {
        self.x + self.width
    }

    pub const fn bottom(&self) -> u32 {
        self.y + self.height
    }

    pub const fn is_empty(&self) -> bool {
        self.width == 0 || self.height == 0
    }

    pub fn center_y(&self) -> f64 {
        self.y as f64 + self.height as f64 / 2.0
    }

    /// Clip to `0..width` × `0..height`.
    pub fn clamp_to(self, width: u32, height: u32) -> Self {
        let x = self.x.min(width);
        let y = self.y.min(height);
        Self::new(x, y, self.right().min(width) - x, self.bottom().min(height) - y)
    }

    /// Number of rows shared by `self` and `other`.
    pub fn vertical_overlap(&self, other: &Rect) -> u32 {
        let top = self.y.max(other.y);
        let bottom = self.bottom().min(other.bottom());
        bottom.saturating_sub(top)
    }

    /// Smallest rectangle containing both.
    pub fn union(&self, other: &Rect) -> Rect {
        let x = self.x.min(other.x);
        let y = self.y.min(other.y);
        Rect::new(x, y, self.right().max(other.right()) - x, self.bottom().max(other.bottom()) - y)
    }

    /// Scale by independent factors, rounding outwards so the scaled rectangle
    /// never loses a partially covered pixel.
    pub fn scale(self, sx: f64, sy: f64) -> Rect {
        let x0 = (self.x as f64 * sx).floor();
        let y0 = (self.y as f64 * sy).floor();
        let x1 = (self.right() as f64 * sx).ceil();
        let y1 = (self.bottom() as f64 * sy).ceil();
        Rect::new(x0 as u32, y0 as u32, (x1 - x0) as u32, (y1 - y0) as u32)
    }

    /// Map a rectangle from a surface of size `from` onto one of size `to`
    /// that shows the same content (for example from the overlay window's
    /// physical size onto the screenshot's pixel size), clamped to `to`.
    pub fn map_between(self, from: (u32, u32), to: (u32, u32)) -> Rect {
        if from == to || from.0 == 0 || from.1 == 0 {
            return self.clamp_to(to.0, to.1);
        }
        self.scale(to.0 as f64 / from.0 as f64, to.1 as f64 / from.1 as f64).clamp_to(to.0, to.1)
    }

    /// Translate by an offset.
    pub const fn offset(self, dx: u32, dy: u32) -> Rect {
        Rect::new(self.x + dx, self.y + dy, self.width, self.height)
    }
}

/// Convert a logical coordinate to physical pixels for a display with the
/// given scale factor (2.0 on a Retina display, 1.25/1.5 on scaled Windows
/// displays, ...).
pub fn logical_to_physical(v: f64, scale_factor: f64) -> f64 {
    v * scale_factor
}

/// Inverse of [`logical_to_physical`].
pub fn physical_to_logical(v: f64, scale_factor: f64) -> f64 {
    v / scale_factor
}

/// Convert a rectangle given in logical coordinates (x, y, width, height) to
/// physical pixels, rounding outwards.
pub fn logical_rect_to_physical(x: f64, y: f64, w: f64, h: f64, scale_factor: f64) -> Rect {
    Rect::from_corners(
        (logical_to_physical(x, scale_factor), logical_to_physical(y, scale_factor)),
        (logical_to_physical(x + w, scale_factor), logical_to_physical(y + h, scale_factor)),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn from_corners_normalises_drag_direction() {
        let a = Rect::from_corners((10.0, 20.0), (110.0, 70.0));
        let b = Rect::from_corners((110.0, 70.0), (10.0, 20.0));
        assert_eq!(a, Rect::new(10, 20, 100, 50));
        assert_eq!(a, b);
    }

    #[test]
    fn from_corners_rounds_outwards_and_clamps_negative() {
        assert_eq!(Rect::from_corners((1.5, 2.2), (3.1, 4.9)), Rect::new(1, 2, 3, 3));
        assert_eq!(Rect::from_corners((-5.0, -5.0), (4.0, 4.0)), Rect::new(0, 0, 4, 4));
    }

    #[test]
    fn logical_to_physical_on_retina() {
        assert_eq!(logical_to_physical(100.0, 2.0), 200.0);
        assert_eq!(physical_to_logical(200.0, 2.0), 100.0);
        assert_eq!(logical_rect_to_physical(10.0, 20.0, 30.0, 40.0, 2.0), Rect::new(20, 40, 60, 80));
    }

    #[test]
    fn logical_to_physical_with_fractional_scale() {
        // 125% scaling on Windows: 10.0 logical -> 12.5 physical. Rounding
        // outwards must keep the partially covered pixels.
        let r = logical_rect_to_physical(10.0, 10.0, 10.0, 10.0, 1.25);
        assert_eq!(r, Rect::new(12, 12, 13, 13));
        // 150%
        assert_eq!(logical_rect_to_physical(0.0, 0.0, 100.0, 50.0, 1.5), Rect::new(0, 0, 150, 75));
    }

    #[test]
    fn physical_and_logical_round_trip() {
        for scale in [1.0, 1.25, 1.5, 1.75, 2.0, 3.0] {
            let v = 123.0;
            assert!((physical_to_logical(logical_to_physical(v, scale), scale) - v).abs() < 1e-9);
        }
    }

    #[test]
    fn map_between_window_and_screenshot() {
        // Window reports a logical-sized surface (1440x900) while the
        // screenshot is the physical 2880x1800 image.
        let sel = Rect::new(100, 50, 200, 100);
        assert_eq!(sel.map_between((1440, 900), (2880, 1800)), Rect::new(200, 100, 400, 200));
        // Same size is the identity.
        assert_eq!(sel.map_between((2880, 1800), (2880, 1800)), sel);
        // Selections past the edge are clamped.
        let edge = Rect::new(1400, 880, 100, 100);
        assert_eq!(edge.map_between((1440, 900), (2880, 1800)), Rect::new(2800, 1760, 80, 40));
    }

    #[test]
    fn overlap_and_union() {
        let a = Rect::new(0, 0, 10, 10);
        let b = Rect::new(5, 6, 10, 10);
        assert_eq!(a.vertical_overlap(&b), 4);
        assert_eq!(a.union(&b), Rect::new(0, 0, 15, 16));
        assert_eq!(a.vertical_overlap(&Rect::new(0, 20, 5, 5)), 0);
    }
}
