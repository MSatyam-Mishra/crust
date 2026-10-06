//! Vector icons drawn by the engine (no icon font required).

use std::rc::Rc;

use crate::canvas::{Canvas, Path};
use crate::color::Color;
use crate::framework::{BuildContext, ReadContext, IntoWidget, RenderObjectWidget, Widget};
use crate::geometry::{BoxConstraints, Offset, Rect, Size};
use crate::render::{HitTestResult, RenderObject};

/// Describes an icon. Built-in icons live in [`Icons`].
#[derive(Clone, Copy)]
pub struct IconData {
    shape: Shape,
}

/// How an icon is drawn: by running code, or by reading SVG path data.
#[derive(Clone, Copy)]
enum Shape {
    Painted(fn(&mut Canvas, &Grid, Color)),
    /// The `d` attribute of an SVG `<path>`, on the same 24×24 grid.
    Svg(&'static str),
}

impl IconData {
    /// A custom icon painted on a 24×24 design grid.
    pub const fn custom(painter: fn(&mut Canvas, &Grid, Color)) -> Self {
        IconData { shape: Shape::Painted(painter) }
    }

    /// An icon from SVG path data — the `d` attribute of a `<path>`, on the
    /// same 24×24 grid.
    ///
    /// This is how to use a published icon set: Simple Icons, Lucide, Material
    /// Symbols all ship their shapes this way, and a logo drawn from its real
    /// outline looks like the logo. One approximated by hand does not.
    ///
    /// ```no_run
    /// use crust::widgets::*;
    ///
    /// const WINDOWS: IconData =
    ///     IconData::svg("M0 0h11.377v11.372H0Zm12.623 0H24v11.372H12.623Z");
    /// ```
    pub const fn svg(data: &'static str) -> Self {
        IconData { shape: Shape::Svg(data) }
    }

    fn paint(&self, canvas: &mut Canvas, grid: &Grid, color: Color) {
        match self.shape {
            Shape::Painted(painter) => painter(canvas, grid, color),
            Shape::Svg(data) => {
                let path = crate::svg_path::parse(data);
                canvas.fill_path(&grid.path(&path), color);
            }
        }
    }
}

/// Maps a 24×24 design grid onto the icon's rect.
pub struct Grid {
    pub origin: Offset,
    pub unit: f32,
}

impl Grid {
    pub fn p(&self, x: f32, y: f32) -> Offset {
        Offset::new(self.origin.dx + x * self.unit, self.origin.dy + y * self.unit)
    }
    pub fn path(&self, p: &Path) -> Path {
        p.transformed(self.origin, self.unit)
    }
    pub fn stroke(&self) -> f32 {
        2.0 * self.unit
    }
    pub fn line(&self, canvas: &mut Canvas, x1: f32, y1: f32, x2: f32, y2: f32, color: Color) {
        canvas.draw_line(self.p(x1, y1), self.p(x2, y2), color, self.stroke());
    }
    pub fn polyline(&self, canvas: &mut Canvas, pts: &[(f32, f32)], color: Color) {
        let mut path = Path::new();
        for (i, (x, y)) in pts.iter().enumerate() {
            if i == 0 {
                path.move_to(*x, *y);
            } else {
                path.line_to(*x, *y);
            }
        }
        canvas.stroke_path(&self.path(&path), color, self.stroke());
    }
    pub fn fill_polygon(&self, canvas: &mut Canvas, pts: &[(f32, f32)], color: Color) {
        let mut path = Path::new();
        for (i, (x, y)) in pts.iter().enumerate() {
            if i == 0 {
                path.move_to(*x, *y);
            } else {
                path.line_to(*x, *y);
            }
        }
        path.close();
        canvas.fill_path(&self.path(&path), color);
    }
}

fn heart() -> Path {
    let mut p = Path::new();
    p.move_to(12.0, 20.5)
        .cubic_to(5.0, 15.0, 2.0, 12.0, 2.0, 8.5)
        .cubic_to(2.0, 5.4, 4.4, 3.0, 7.5, 3.0)
        .cubic_to(9.3, 3.0, 11.0, 3.9, 12.0, 5.3)
        .cubic_to(13.0, 3.9, 14.7, 3.0, 16.5, 3.0)
        .cubic_to(19.6, 3.0, 22.0, 5.4, 22.0, 8.5)
        .cubic_to(22.0, 12.0, 19.0, 15.0, 12.0, 20.5)
        .close();
    p
}

/// Material-style icons: `Icon::new(Icons::ADD)`.
pub struct Icons;

impl Icons {
    pub const ADD: IconData = IconData::custom(|c, g, col| {
        g.line(c, 12.0, 5.0, 12.0, 19.0, col);
        g.line(c, 5.0, 12.0, 19.0, 12.0, col);
    });
    pub const REMOVE: IconData = IconData::custom(|c, g, col| g.line(c, 5.0, 12.0, 19.0, 12.0, col));
    pub const CLOSE: IconData = IconData::custom(|c, g, col| {
        g.line(c, 6.0, 6.0, 18.0, 18.0, col);
        g.line(c, 18.0, 6.0, 6.0, 18.0, col);
    });
    pub const CHECK: IconData =
        IconData::custom(|c, g, col| g.polyline(c, &[(4.5, 12.5), (9.0, 17.0), (19.5, 6.5)], col));
    pub const ARROW_BACK: IconData = IconData::custom(|c, g, col| {
        g.line(c, 20.0, 12.0, 5.0, 12.0, col);
        g.polyline(c, &[(11.0, 5.0), (4.0, 12.0), (11.0, 19.0)], col);
    });
    pub const ARROW_FORWARD: IconData = IconData::custom(|c, g, col| {
        g.line(c, 4.0, 12.0, 19.0, 12.0, col);
        g.polyline(c, &[(13.0, 5.0), (20.0, 12.0), (13.0, 19.0)], col);
    });
    pub const CHEVRON_LEFT: IconData =
        IconData::custom(|c, g, col| g.polyline(c, &[(15.0, 6.0), (9.0, 12.0), (15.0, 18.0)], col));
    pub const CHEVRON_RIGHT: IconData =
        IconData::custom(|c, g, col| g.polyline(c, &[(9.0, 6.0), (15.0, 12.0), (9.0, 18.0)], col));
    pub const MENU: IconData = IconData::custom(|c, g, col| {
        for y in [6.0, 12.0, 18.0] {
            g.line(c, 3.0, y, 21.0, y, col);
        }
    });
    pub const MORE_VERT: IconData = IconData::custom(|c, g, col| {
        for y in [5.0, 12.0, 19.0] {
            c.draw_circle(g.p(12.0, y), 2.0 * g.unit, col);
        }
    });
    /// The row-actions button every data table has at the end of a row.
    pub const MORE_HORIZ: IconData = IconData::custom(|c, g, col| {
        for x in [5.0, 12.0, 19.0] {
            c.draw_circle(g.p(x, 12.0), 2.0 * g.unit, col);
        }
    });
    /// Two arrows back to back: a column that can be sorted, but is not.
    pub const SWAP_VERT: IconData = IconData::custom(|c, g, col| {
        g.line(c, 8.0, 20.0, 8.0, 5.0, col);
        g.polyline(c, &[(4.0, 9.0), (8.0, 5.0), (12.0, 9.0)], col);
        g.line(c, 16.0, 4.0, 16.0, 19.0, col);
        g.polyline(c, &[(12.0, 15.0), (16.0, 19.0), (20.0, 15.0)], col);
    });
    pub const SEARCH: IconData = IconData::custom(|c, g, col| {
        c.stroke_circle(g.p(9.5, 9.5), 5.5 * g.unit, col, g.stroke());
        g.line(c, 13.8, 13.8, 20.0, 20.0, col);
    });
    pub const FAVORITE: IconData = IconData::custom(|c, g, col| c.fill_path(&g.path(&heart()), col));
    pub const FAVORITE_BORDER: IconData =
        IconData::custom(|c, g, col| c.stroke_path(&g.path(&heart()), col, g.stroke()));
    pub const STAR: IconData = IconData::custom(|c, g, col| {
        let mut pts = Vec::with_capacity(10);
        for i in 0..10 {
            let r = if i % 2 == 0 { 10.0 } else { 4.2 };
            let a = std::f32::consts::PI * (i as f32 / 5.0) - std::f32::consts::FRAC_PI_2;
            pts.push((12.0 + r * a.cos(), 12.5 + r * a.sin()));
        }
        g.fill_polygon(c, &pts, col);
    });
    pub const HOME: IconData = IconData::custom(|c, g, col| {
        g.fill_polygon(
            c,
            &[(4.0, 21.0), (4.0, 10.0), (12.0, 3.0), (20.0, 10.0), (20.0, 21.0), (14.5, 21.0), (14.5, 15.0), (9.5, 15.0), (9.5, 21.0)],
            col,
        );
    });
    pub const DELETE: IconData = IconData::custom(|c, g, col| {
        g.fill_polygon(c, &[(6.0, 7.0), (18.0, 7.0), (17.0, 21.0), (7.0, 21.0)], col);
        g.line(c, 4.0, 5.0, 20.0, 5.0, col);
        g.line(c, 9.5, 3.5, 14.5, 3.5, col);
    });
    pub const EDIT: IconData = IconData::custom(|c, g, col| {
        g.fill_polygon(c, &[(4.0, 20.0), (4.0, 16.5), (15.0, 5.5), (18.5, 9.0), (7.5, 20.0)], col);
        g.fill_polygon(c, &[(16.2, 4.3), (17.3, 3.2), (20.8, 6.7), (19.7, 7.8)], col);
    });
    pub const PERSON: IconData = IconData::custom(|c, g, col| {
        c.draw_circle(g.p(12.0, 8.0), 4.0 * g.unit, col);
        let mut p = Path::new();
        p.move_to(4.0, 20.0)
            .cubic_to(4.0, 15.5, 8.0, 14.0, 12.0, 14.0)
            .cubic_to(16.0, 14.0, 20.0, 15.5, 20.0, 20.0)
            .close();
        c.fill_path(&g.path(&p), col);
    });
    pub const INFO: IconData = IconData::custom(|c, g, col| {
        c.stroke_circle(g.p(12.0, 12.0), 9.0 * g.unit, col, g.stroke());
        g.line(c, 12.0, 11.0, 12.0, 17.0, col);
        c.draw_circle(g.p(12.0, 7.5), 1.3 * g.unit, col);
    });
    pub const SETTINGS: IconData = IconData::custom(|c, g, col| {
        c.stroke_circle(g.p(12.0, 12.0), 6.0 * g.unit, col, 3.0 * g.unit);
        for i in 0..8 {
            let a = std::f32::consts::PI * i as f32 / 4.0;
            let (s, co) = a.sin_cos();
            c.draw_line(g.p(12.0 + 7.0 * co, 12.0 + 7.0 * s), g.p(12.0 + 10.0 * co, 12.0 + 10.0 * s), col, 3.0 * g.unit);
        }
    });
    pub const CIRCLE: IconData = IconData::custom(|c, g, col| c.draw_circle(g.p(12.0, 12.0), 8.0 * g.unit, col));
    pub const ARROW_UPWARD: IconData = IconData::custom(|c, g, col| {
        g.line(c, 12.0, 20.0, 12.0, 5.0, col);
        g.polyline(c, &[(5.0, 11.0), (12.0, 4.0), (19.0, 11.0)], col);
    });
    pub const ARROW_DOWNWARD: IconData = IconData::custom(|c, g, col| {
        g.line(c, 12.0, 4.0, 12.0, 19.0, col);
        g.polyline(c, &[(5.0, 13.0), (12.0, 20.0), (19.0, 13.0)], col);
    });
    pub const FIRST_PAGE: IconData = IconData::custom(|c, g, col| {
        g.line(c, 6.0, 6.0, 6.0, 18.0, col);
        g.polyline(c, &[(17.0, 6.0), (11.0, 12.0), (17.0, 18.0)], col);
    });
    pub const LAST_PAGE: IconData = IconData::custom(|c, g, col| {
        g.line(c, 18.0, 6.0, 18.0, 18.0, col);
        g.polyline(c, &[(7.0, 6.0), (13.0, 12.0), (7.0, 18.0)], col);
    });
    pub const REFRESH: IconData = IconData::custom(|c, g, col| {
        let mut p = Path::new();
        p.add_arc(Offset::new(12.0, 12.0), 7.0, -0.35, 5.2);
        c.stroke_path(&g.path(&p), col, g.stroke());
        g.fill_polygon(c, &[(20.5, 3.5), (20.5, 10.0), (14.0, 10.0)], col);
    });
    pub const IMAGE: IconData = IconData::custom(|c, g, col| {
        c.stroke_rrect(Rect::from_ltwh(g.p(3.0, 3.0).dx, g.p(3.0, 3.0).dy, 18.0 * g.unit, 18.0 * g.unit), 2.0 * g.unit, col, g.stroke());
        g.fill_polygon(c, &[(6.0, 17.5), (10.0, 12.0), (13.0, 15.5), (15.0, 13.0), (18.0, 17.5)], col);
        c.draw_circle(g.p(15.5, 8.5), 1.6 * g.unit, col);
    });
    pub const BROKEN_IMAGE: IconData = IconData::custom(|c, g, col| {
        g.polyline(c, &[(3.0, 12.0), (3.0, 3.0), (21.0, 3.0), (21.0, 11.0), (17.0, 14.0), (13.0, 11.0), (9.0, 14.0), (3.0, 12.0)], col);
        g.polyline(c, &[(3.0, 16.0), (9.0, 18.0), (13.0, 15.0), (17.0, 18.0), (21.0, 15.0), (21.0, 21.0), (3.0, 21.0), (3.0, 16.0)], col);
    });
    pub const PHOTO_CAMERA: IconData = IconData::custom(|c, g, col| {
        g.fill_polygon(c, &[(2.0, 7.0), (7.0, 7.0), (9.0, 4.5), (15.0, 4.5), (17.0, 7.0), (22.0, 7.0), (22.0, 20.0), (2.0, 20.0)], col);
        c.draw_circle(g.p(12.0, 13.0), 4.6 * g.unit, Color(0xFFFF_FFFF).with_opacity(col.opacity()));
        c.draw_circle(g.p(12.0, 13.0), 3.0 * g.unit, col);
    });
    pub const PHOTO_LIBRARY: IconData = IconData::custom(|c, g, col| {
        g.polyline(c, &[(3.0, 7.0), (3.0, 21.0), (17.0, 21.0)], col);
        c.stroke_rrect(Rect::from_ltwh(g.p(7.0, 3.0).dx, g.p(7.0, 3.0).dy, 14.0 * g.unit, 14.0 * g.unit), 1.5 * g.unit, col, g.stroke());
        g.fill_polygon(c, &[(9.5, 14.5), (12.5, 10.5), (14.5, 13.0), (16.0, 11.5), (18.5, 14.5)], col);
    });
    pub const ATTACH_FILE: IconData = IconData::custom(|c, g, col| {
        let mut p = Path::new();
        p.move_to(16.5, 6.0)
            .line_to(16.5, 17.5)
            .cubic_to(16.5, 22.0, 8.5, 22.0, 8.5, 17.5)
            .line_to(8.5, 5.0)
            .cubic_to(8.5, 1.5, 13.5, 1.5, 13.5, 5.0)
            .line_to(13.5, 16.5)
            .cubic_to(13.5, 18.0, 11.5, 18.0, 11.5, 16.5)
            .line_to(11.5, 6.0);
        c.stroke_path(&g.path(&p), col, 1.7 * g.unit);
    });
    pub const FOLDER: IconData = IconData::custom(|c, g, col| {
        g.fill_polygon(c, &[(2.0, 5.0), (9.0, 5.0), (11.0, 7.0), (22.0, 7.0), (22.0, 19.0), (2.0, 19.0)], col);
    });
    pub const DESCRIPTION: IconData = IconData::custom(|c, g, col| {
        g.polyline(c, &[(14.0, 3.0), (5.0, 3.0), (5.0, 21.0), (19.0, 21.0), (19.0, 8.0), (14.0, 3.0), (14.0, 8.0), (19.0, 8.0)], col);
        g.line(c, 8.5, 13.0, 15.5, 13.0, col);
        g.line(c, 8.5, 17.0, 15.5, 17.0, col);
    });
    pub const UPLOAD: IconData = IconData::custom(|c, g, col| {
        g.line(c, 12.0, 16.0, 12.0, 4.0, col);
        g.polyline(c, &[(7.0, 9.0), (12.0, 4.0), (17.0, 9.0)], col);
        g.line(c, 5.0, 20.0, 19.0, 20.0, col);
    });
    pub const DOWNLOAD: IconData = IconData::custom(|c, g, col| {
        g.line(c, 12.0, 4.0, 12.0, 16.0, col);
        g.polyline(c, &[(7.0, 11.0), (12.0, 16.0), (17.0, 11.0)], col);
        g.line(c, 5.0, 20.0, 19.0, 20.0, col);
    });
    pub const CLOUD: IconData = IconData::custom(|c, g, col| {
        let mut p = Path::new();
        p.move_to(6.5, 19.0)
            .cubic_to(3.0, 19.0, 2.0, 16.0, 2.5, 14.5)
            .cubic_to(3.0, 12.5, 4.5, 11.5, 6.2, 11.3)
            .cubic_to(6.8, 7.0, 10.0, 5.0, 12.5, 5.0)
            .cubic_to(16.0, 5.0, 18.5, 7.5, 19.0, 10.5)
            .cubic_to(21.5, 11.0, 22.5, 13.0, 22.0, 15.5)
            .cubic_to(21.5, 17.5, 20.0, 19.0, 18.0, 19.0)
            .close();
        c.fill_path(&g.path(&p), col);
    });
    pub const ERROR_OUTLINE: IconData = IconData::custom(|c, g, col| {
        c.stroke_circle(g.p(12.0, 12.0), 9.0 * g.unit, col, g.stroke());
        g.line(c, 12.0, 7.0, 12.0, 13.0, col);
        c.draw_circle(g.p(12.0, 16.5), 1.3 * g.unit, col);
    });
}

/// Theme for descendant icons (color and size).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct IconThemeData {
    pub color: Option<Color>,
    pub size: Option<f32>,
}

pub struct IconTheme {
    data: IconThemeData,
    child: Widget,
}

impl IconTheme {
    pub fn new<M>(data: IconThemeData, child: impl IntoWidget<M>) -> Self {
        IconTheme { data, child: child.into_widget() }
    }

    pub fn of(context: &impl ReadContext) -> IconThemeData {
        context.read::<IconThemeData>().map(|d| *d).unwrap_or_default()
    }
}

impl RenderObjectWidget for IconTheme {
    fn create_render_object(&self, cx: &mut BuildContext) -> Box<dyn RenderObject> {
        let parent = Self::of(cx);
        let merged = IconThemeData { color: self.data.color.or(parent.color), size: self.data.size.or(parent.size) };
        cx.provide(Rc::new(merged), |cx| cx.build_child(0, &self.child))
    }
}

/// Displays an [`IconData`].
pub struct Icon {
    icon: IconData,
    size: Option<f32>,
    color: Option<Color>,
}

impl Icon {
    pub fn new(icon: IconData) -> Self {
        Icon { icon, size: None, color: None }
    }

    pub fn size(mut self, size: f32) -> Self {
        self.size = Some(size);
        self
    }

    pub fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }
}

impl RenderObjectWidget for Icon {
    fn create_render_object(&self, cx: &mut BuildContext) -> Box<dyn RenderObject> {
        let theme = IconTheme::of(cx);
        Box::new(RenderIcon {
            icon: self.icon,
            icon_size: self.size.or(theme.size).unwrap_or(24.0),
            color: self.color.or(theme.color).unwrap_or(Color(0xDD00_0000)),
            size: Size::ZERO,
        })
    }
}

struct RenderIcon {
    icon: IconData,
    icon_size: f32,
    color: Color,
    size: Size,
}

impl RenderObject for RenderIcon {
    fn layout(&mut self, c: BoxConstraints) -> Size {
        self.size = c.constrain(Size::square(self.icon_size));
        self.size
    }
    fn size(&self) -> Size {
        self.size
    }
    fn paint(&self, canvas: &mut Canvas, offset: Offset) {
        let rect = Rect::from_offset_size(offset, self.size);
        let d = self.icon_size.min(rect.width).min(rect.height);
        let origin = Offset::new(rect.left + (rect.width - d) / 2.0, rect.top + (rect.height - d) / 2.0);
        self.icon.paint(canvas, &Grid { origin, unit: d / 24.0 }, self.color);
    }
    fn hit_test(&self, position: Offset, _result: &mut HitTestResult) -> bool {
        self.size.contains(position)
    }
}
