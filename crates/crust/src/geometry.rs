//! Geometry primitives: offsets, sizes, rects, insets, alignment and box constraints.
//!
//! All values are in *logical pixels*; the renderer multiplies by the device
//! pixel ratio when painting.

use std::ops::{Add, Mul, Neg, Sub};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Offset {
    pub dx: f32,
    pub dy: f32,
}

impl Offset {
    pub const ZERO: Offset = Offset::new(0.0, 0.0);

    pub const fn new(dx: f32, dy: f32) -> Self {
        Self { dx, dy }
    }

    pub fn distance(self) -> f32 {
        (self.dx * self.dx + self.dy * self.dy).sqrt()
    }
}

impl Add for Offset {
    type Output = Offset;
    fn add(self, o: Offset) -> Offset {
        Offset::new(self.dx + o.dx, self.dy + o.dy)
    }
}

impl Sub for Offset {
    type Output = Offset;
    fn sub(self, o: Offset) -> Offset {
        Offset::new(self.dx - o.dx, self.dy - o.dy)
    }
}

impl Neg for Offset {
    type Output = Offset;
    fn neg(self) -> Offset {
        Offset::new(-self.dx, -self.dy)
    }
}

impl Mul<f32> for Offset {
    type Output = Offset;
    fn mul(self, s: f32) -> Offset {
        Offset::new(self.dx * s, self.dy * s)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Size {
    pub width: f32,
    pub height: f32,
}

impl Size {
    pub const ZERO: Size = Size::new(0.0, 0.0);
    pub const INFINITE: Size = Size::new(f32::INFINITY, f32::INFINITY);

    pub const fn new(width: f32, height: f32) -> Self {
        Self { width, height }
    }

    pub const fn square(dimension: f32) -> Self {
        Self::new(dimension, dimension)
    }

    pub fn contains(&self, p: Offset) -> bool {
        p.dx >= 0.0 && p.dy >= 0.0 && p.dx < self.width && p.dy < self.height
    }

    pub fn shortest_side(&self) -> f32 {
        self.width.min(self.height)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub left: f32,
    pub top: f32,
    pub width: f32,
    pub height: f32,
}

impl Rect {
    pub const fn from_ltwh(left: f32, top: f32, width: f32, height: f32) -> Self {
        Self { left, top, width, height }
    }

    pub fn from_ltrb(left: f32, top: f32, right: f32, bottom: f32) -> Self {
        Self::from_ltwh(left, top, right - left, bottom - top)
    }

    pub fn from_offset_size(offset: Offset, size: Size) -> Self {
        Self::from_ltwh(offset.dx, offset.dy, size.width, size.height)
    }

    pub fn right(&self) -> f32 {
        self.left + self.width
    }

    pub fn bottom(&self) -> f32 {
        self.top + self.height
    }

    pub fn top_left(&self) -> Offset {
        Offset::new(self.left, self.top)
    }

    pub fn size(&self) -> Size {
        Size::new(self.width, self.height)
    }

    pub fn center(&self) -> Offset {
        Offset::new(self.left + self.width / 2.0, self.top + self.height / 2.0)
    }

    pub fn is_empty(&self) -> bool {
        self.width <= 0.0 || self.height <= 0.0
    }

    pub fn contains(&self, p: Offset) -> bool {
        p.dx >= self.left && p.dy >= self.top && p.dx < self.right() && p.dy < self.bottom()
    }

    pub fn intersect(&self, other: &Rect) -> Rect {
        let l = self.left.max(other.left);
        let t = self.top.max(other.top);
        let r = self.right().min(other.right());
        let b = self.bottom().min(other.bottom());
        Rect::from_ltwh(l, t, (r - l).max(0.0), (b - t).max(0.0))
    }

    pub fn translate(&self, offset: Offset) -> Rect {
        Rect::from_ltwh(self.left + offset.dx, self.top + offset.dy, self.width, self.height)
    }

    pub fn inflate(&self, delta: f32) -> Rect {
        Rect::from_ltwh(
            self.left - delta,
            self.top - delta,
            self.width + 2.0 * delta,
            self.height + 2.0 * delta,
        )
    }

    pub fn deflate(&self, delta: f32) -> Rect {
        self.inflate(-delta)
    }

    /// The rectangle left when `insets` are taken off each side.
    pub fn deflate_insets(&self, insets: EdgeInsets) -> Rect {
        Rect::from_ltwh(
            self.left + insets.left,
            self.top + insets.top,
            (self.width - insets.horizontal()).max(0.0),
            (self.height - insets.vertical()).max(0.0),
        )
    }
}

/// Insets on each side of a box, like Flutter's `EdgeInsets`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EdgeInsets {
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
}

impl EdgeInsets {
    pub const ZERO: EdgeInsets = EdgeInsets::from_ltrb(0.0, 0.0, 0.0, 0.0);

    pub const fn all(value: f32) -> Self {
        Self::from_ltrb(value, value, value, value)
    }

    pub const fn from_ltrb(left: f32, top: f32, right: f32, bottom: f32) -> Self {
        Self { left, top, right, bottom }
    }

    /// `EdgeInsets.symmetric(vertical: v, horizontal: h)`.
    pub const fn symmetric(vertical: f32, horizontal: f32) -> Self {
        Self::from_ltrb(horizontal, vertical, horizontal, vertical)
    }

    /// Start of an `EdgeInsets.only(...)` chain: `EdgeInsets::only().left(8.0).top(4.0)`.
    pub const fn only() -> Self {
        Self::ZERO
    }

    pub const fn left(mut self, v: f32) -> Self {
        self.left = v;
        self
    }

    pub const fn top(mut self, v: f32) -> Self {
        self.top = v;
        self
    }

    pub const fn right(mut self, v: f32) -> Self {
        self.right = v;
        self
    }

    pub const fn bottom(mut self, v: f32) -> Self {
        self.bottom = v;
        self
    }

    /// Sum of left and right insets.
    pub fn horizontal(&self) -> f32 {
        self.left + self.right
    }

    /// Sum of top and bottom insets.
    pub fn vertical(&self) -> f32 {
        self.top + self.bottom
    }

    pub fn top_left(&self) -> Offset {
        Offset::new(self.left, self.top)
    }
}

/// A point within a rectangle, where (-1, -1) is the top-left and (1, 1) the bottom-right.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Alignment {
    pub x: f32,
    pub y: f32,
}

impl Alignment {
    pub const TOP_LEFT: Alignment = Alignment::new(-1.0, -1.0);
    pub const TOP_CENTER: Alignment = Alignment::new(0.0, -1.0);
    pub const TOP_RIGHT: Alignment = Alignment::new(1.0, -1.0);
    pub const CENTER_LEFT: Alignment = Alignment::new(-1.0, 0.0);
    pub const CENTER: Alignment = Alignment::new(0.0, 0.0);
    pub const CENTER_RIGHT: Alignment = Alignment::new(1.0, 0.0);
    pub const BOTTOM_LEFT: Alignment = Alignment::new(-1.0, 1.0);
    pub const BOTTOM_CENTER: Alignment = Alignment::new(0.0, 1.0);
    pub const BOTTOM_RIGHT: Alignment = Alignment::new(1.0, 1.0);
    // SwiftUI names.
    pub const TOP_LEADING: Alignment = Alignment::TOP_LEFT;
    pub const TOP: Alignment = Alignment::TOP_CENTER;
    pub const TOP_TRAILING: Alignment = Alignment::TOP_RIGHT;
    pub const LEADING: Alignment = Alignment::CENTER_LEFT;
    pub const TRAILING: Alignment = Alignment::CENTER_RIGHT;
    pub const BOTTOM_LEADING: Alignment = Alignment::BOTTOM_LEFT;
    pub const BOTTOM: Alignment = Alignment::BOTTOM_CENTER;
    pub const BOTTOM_TRAILING: Alignment = Alignment::BOTTOM_RIGHT;

    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }

    /// Offset of a child of size `child` placed inside `parent` according to this alignment.
    pub fn inscribe(&self, parent: Size, child: Size) -> Offset {
        let free_w = parent.width - child.width;
        let free_h = parent.height - child.height;
        Offset::new(free_w * (self.x + 1.0) / 2.0, free_h * (self.y + 1.0) / 2.0)
    }
}

/// Uniform corner radius. Flutter supports per-corner radii; Crust keeps one radius for now.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct BorderRadius {
    pub radius: f32,
}

impl BorderRadius {
    pub const ZERO: BorderRadius = BorderRadius { radius: 0.0 };

    pub const fn circular(radius: f32) -> Self {
        Self { radius }
    }

    pub const fn all(radius: f32) -> Self {
        Self { radius }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Axis {
    Horizontal,
    #[default]
    Vertical,
}

/// Immutable layout constraints, identical in spirit to Flutter's `BoxConstraints`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BoxConstraints {
    pub min_width: f32,
    pub max_width: f32,
    pub min_height: f32,
    pub max_height: f32,
}

impl Default for BoxConstraints {
    fn default() -> Self {
        Self::UNBOUNDED
    }
}

fn clamp(v: f32, min: f32, max: f32) -> f32 {
    v.max(min).min(max)
}

impl BoxConstraints {
    pub const UNBOUNDED: BoxConstraints = BoxConstraints::new(0.0, f32::INFINITY, 0.0, f32::INFINITY);

    pub const fn new(min_width: f32, max_width: f32, min_height: f32, max_height: f32) -> Self {
        Self { min_width, max_width, min_height, max_height }
    }

    pub const fn tight(size: Size) -> Self {
        Self::new(size.width, size.width, size.height, size.height)
    }

    pub fn tight_for(width: Option<f32>, height: Option<f32>) -> Self {
        Self::new(
            width.unwrap_or(0.0),
            width.unwrap_or(f32::INFINITY),
            height.unwrap_or(0.0),
            height.unwrap_or(f32::INFINITY),
        )
    }

    pub const fn loose(size: Size) -> Self {
        Self::new(0.0, size.width, 0.0, size.height)
    }

    /// Constraints that force the child to fill all available space.
    pub const fn expand() -> Self {
        Self::new(f32::INFINITY, f32::INFINITY, f32::INFINITY, f32::INFINITY)
    }

    pub fn constrain(&self, size: Size) -> Size {
        Size::new(
            clamp(size.width, self.min_width, self.max_width),
            clamp(size.height, self.min_height, self.max_height),
        )
    }

    pub fn constrain_width(&self, width: f32) -> f32 {
        clamp(width, self.min_width, self.max_width)
    }

    pub fn constrain_height(&self, height: f32) -> f32 {
        clamp(height, self.min_height, self.max_height)
    }

    pub fn deflate(&self, insets: EdgeInsets) -> Self {
        let h = insets.horizontal();
        let v = insets.vertical();
        let min_width = (self.min_width - h).max(0.0);
        let min_height = (self.min_height - v).max(0.0);
        Self::new(
            min_width,
            (self.max_width - h).max(min_width),
            min_height,
            (self.max_height - v).max(min_height),
        )
    }

    pub fn loosen(&self) -> Self {
        Self::new(0.0, self.max_width, 0.0, self.max_height)
    }

    /// Returns these constraints clamped so they respect `outer`.
    pub fn enforce(&self, outer: BoxConstraints) -> Self {
        Self::new(
            clamp(self.min_width, outer.min_width, outer.max_width),
            clamp(self.max_width, outer.min_width, outer.max_width),
            clamp(self.min_height, outer.min_height, outer.max_height),
            clamp(self.max_height, outer.min_height, outer.max_height),
        )
    }

    pub fn tighten(&self, width: Option<f32>, height: Option<f32>) -> Self {
        let mut c = *self;
        if let Some(w) = width {
            let w = clamp(w, self.min_width, self.max_width);
            c.min_width = w;
            c.max_width = w;
        }
        if let Some(h) = height {
            let h = clamp(h, self.min_height, self.max_height);
            c.min_height = h;
            c.max_height = h;
        }
        c
    }

    pub fn has_bounded_width(&self) -> bool {
        self.max_width.is_finite()
    }

    pub fn has_bounded_height(&self) -> bool {
        self.max_height.is_finite()
    }

    pub fn is_tight(&self) -> bool {
        self.min_width >= self.max_width && self.min_height >= self.max_height
    }

    pub fn biggest(&self) -> Size {
        Size::new(self.max_width, self.max_height)
    }

    pub fn smallest(&self) -> Size {
        Size::new(self.min_width, self.min_height)
    }
}
