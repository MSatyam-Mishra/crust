//! Box decorations: background color, border, corner radius and shadow.

use crate::canvas::Canvas;
use crate::color::Color;
use crate::geometry::{BorderRadius, Rect};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BorderSide {
    pub color: Color,
    pub width: f32,
}

impl BorderSide {
    /// No line at all (`BorderSide.none`).
    pub const NONE: BorderSide = BorderSide { color: Color(0x0000_0000), width: 0.0 };

    pub const fn new(color: Color, width: f32) -> Self {
        Self { color, width }
    }
}

impl Default for BorderSide {
    fn default() -> Self {
        Self { color: Color(0xFF00_0000), width: 1.0 }
    }
}

/// A uniform border on all four sides.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Border {
    pub side: BorderSide,
}

impl Border {
    pub const fn all(color: Color, width: f32) -> Self {
        Self { side: BorderSide::new(color, width) }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BoxShadow {
    pub color: Color,
    /// Rough equivalent of Material elevation (blur + offset).
    pub elevation: f32,
}

impl BoxShadow {
    pub const fn new(color: Color, elevation: f32) -> Self {
        Self { color, elevation }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BoxShape {
    #[default]
    Rectangle,
    Circle,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct BoxDecoration {
    pub color: Option<Color>,
    pub border: Option<Border>,
    pub border_radius: Option<BorderRadius>,
    pub box_shadow: Vec<BoxShadow>,
    pub shape: BoxShape,
}

impl BoxDecoration {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }

    pub fn border(mut self, border: Border) -> Self {
        self.border = Some(border);
        self
    }

    pub fn border_radius(mut self, radius: BorderRadius) -> Self {
        self.border_radius = Some(radius);
        self
    }

    pub fn box_shadow(mut self, shadows: Vec<BoxShadow>) -> Self {
        self.box_shadow = shadows;
        self
    }

    pub fn shape(mut self, shape: BoxShape) -> Self {
        self.shape = shape;
        self
    }

    fn radius_for(&self, rect: Rect) -> f32 {
        match self.shape {
            BoxShape::Circle => rect.width.min(rect.height) / 2.0,
            BoxShape::Rectangle => self.border_radius.map(|r| r.radius).unwrap_or(0.0),
        }
    }

    pub fn paint(&self, canvas: &mut Canvas, rect: Rect) {
        let radius = self.radius_for(rect);
        for shadow in &self.box_shadow {
            canvas.draw_shadow(rect, radius, shadow.elevation, shadow.color);
        }
        if let Some(color) = self.color {
            canvas.draw_rrect(rect, radius, color);
        }
        if let Some(border) = self.border {
            if border.side.width > 0.0 {
                canvas.stroke_rrect(rect, radius, border.side.color, border.side.width);
            }
        }
    }

    /// Whether this decoration paints anything that should absorb pointer events.
    pub fn is_opaque(&self) -> bool {
        self.color.map(|c| !c.is_transparent()).unwrap_or(false) || self.border.is_some()
    }
}
