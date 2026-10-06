//! The painting surface. Everything Crust draws goes through [`Canvas`], which
//! rasterizes vector shapes and text into a pixel buffer (Crust's engine does not
//! use a webview or native widgets — it owns every pixel, like Flutter).
//!
//! The current backend is a CPU rasterizer (tiny-skia). A GPU backend can be
//! added behind the same API without touching any widget code.

use tiny_skia::{FillRule, Mask, Paint, PathBuilder, Pixmap, PixmapPaint, Stroke, Transform};

use crate::color::Color;
use crate::geometry::{Offset, Rect, Size};
use crate::text::{self, TextAlign, TextLayout, TextStyle};

/// A vector path in logical pixels.
#[derive(Clone, Debug, Default)]
pub struct Path {
    cmds: Vec<PathCmd>,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum PathCmd {
    MoveTo(f32, f32),
    LineTo(f32, f32),
    QuadTo(f32, f32, f32, f32),
    CubicTo(f32, f32, f32, f32, f32, f32),
    Close,
}

impl Path {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn move_to(&mut self, x: f32, y: f32) -> &mut Self {
        self.cmds.push(PathCmd::MoveTo(x, y));
        self
    }

    pub fn line_to(&mut self, x: f32, y: f32) -> &mut Self {
        self.cmds.push(PathCmd::LineTo(x, y));
        self
    }

    pub fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) -> &mut Self {
        self.cmds.push(PathCmd::QuadTo(x1, y1, x, y));
        self
    }

    pub fn cubic_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) -> &mut Self {
        self.cmds.push(PathCmd::CubicTo(x1, y1, x2, y2, x, y));
        self
    }

    pub fn close(&mut self) -> &mut Self {
        self.cmds.push(PathCmd::Close);
        self
    }

    pub fn add_rect(&mut self, r: Rect) -> &mut Self {
        self.move_to(r.left, r.top)
            .line_to(r.right(), r.top)
            .line_to(r.right(), r.bottom())
            .line_to(r.left, r.bottom())
            .close()
    }

    pub fn add_rrect(&mut self, r: Rect, radius: f32) -> &mut Self {
        let rad = radius.min(r.width / 2.0).min(r.height / 2.0).max(0.0);
        if rad <= 0.0 {
            return self.add_rect(r);
        }
        let k = rad * 0.552_284_8;
        let (l, t, rr, b) = (r.left, r.top, r.right(), r.bottom());
        self.move_to(l + rad, t)
            .line_to(rr - rad, t)
            .cubic_to(rr - rad + k, t, rr, t + rad - k, rr, t + rad)
            .line_to(rr, b - rad)
            .cubic_to(rr, b - rad + k, rr - rad + k, b, rr - rad, b)
            .line_to(l + rad, b)
            .cubic_to(l + rad - k, b, l, b - rad + k, l, b - rad)
            .line_to(l, t + rad)
            .cubic_to(l, t + rad - k, l + rad - k, t, l + rad, t)
            .close()
    }

    /// Adds an arc of a circle as a new sub-path. Angles are in radians,
    /// clockwise from the positive x axis (like Flutter's `addArc`).
    pub fn add_arc(&mut self, center: Offset, radius: f32, start_angle: f32, sweep_angle: f32) -> &mut Self {
        let segments = ((sweep_angle.abs() / std::f32::consts::FRAC_PI_2).ceil() as usize).max(1);
        let step = sweep_angle / segments as f32;
        // Cubic Bézier approximation of a circular arc of angle `step`.
        let k = 4.0 / 3.0 * (step / 4.0).tan();
        let point = |a: f32| (center.dx + radius * a.cos(), center.dy + radius * a.sin());
        let (x0, y0) = point(start_angle);
        self.move_to(x0, y0);
        for i in 0..segments {
            let a0 = start_angle + step * i as f32;
            let a1 = a0 + step;
            let (x1, y1) = point(a0);
            let (x2, y2) = point(a1);
            self.cubic_to(
                x1 - k * radius * a0.sin(),
                y1 + k * radius * a0.cos(),
                x2 + k * radius * a1.sin(),
                y2 - k * radius * a1.cos(),
                x2,
                y2,
            );
        }
        self
    }

    pub fn add_circle(&mut self, center: Offset, radius: f32) -> &mut Self {
        let r = Rect::from_ltwh(center.dx - radius, center.dy - radius, radius * 2.0, radius * 2.0);
        self.add_rrect(r, radius)
    }

    /// Returns a copy of this path scaled by `scale` and then translated by `offset`.
    pub fn transformed(&self, offset: Offset, scale: f32) -> Path {
        let tx = |x: f32| x * scale + offset.dx;
        let ty = |y: f32| y * scale + offset.dy;
        let cmds = self
            .cmds
            .iter()
            .map(|c| match *c {
                PathCmd::MoveTo(x, y) => PathCmd::MoveTo(tx(x), ty(y)),
                PathCmd::LineTo(x, y) => PathCmd::LineTo(tx(x), ty(y)),
                PathCmd::QuadTo(x1, y1, x, y) => PathCmd::QuadTo(tx(x1), ty(y1), tx(x), ty(y)),
                PathCmd::CubicTo(x1, y1, x2, y2, x, y) => {
                    PathCmd::CubicTo(tx(x1), ty(y1), tx(x2), ty(y2), tx(x), ty(y))
                }
                PathCmd::Close => PathCmd::Close,
            })
            .collect();
        Path { cmds }
    }

    /// The commands that make up this path (used by the GPU backend).
    #[cfg_attr(not(feature = "gpu"), allow(dead_code))]
    pub(crate) fn commands(&self) -> &[PathCmd] {
        &self.cmds
    }

    fn to_skia(&self) -> Option<tiny_skia::Path> {
        let mut pb = PathBuilder::new();
        for c in &self.cmds {
            match *c {
                PathCmd::MoveTo(x, y) => pb.move_to(x, y),
                PathCmd::LineTo(x, y) => pb.line_to(x, y),
                PathCmd::QuadTo(x1, y1, x, y) => pb.quad_to(x1, y1, x, y),
                PathCmd::CubicTo(x1, y1, x2, y2, x, y) => pb.cubic_to(x1, y1, x2, y2, x, y),
                PathCmd::Close => pb.close(),
            }
        }
        pb.finish()
    }
}

/// A decoded image that can be drawn onto a [`Canvas`].
pub struct ImageData {
    pub(crate) pixmap: Pixmap,
}

impl std::fmt::Debug for ImageData {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "ImageData({}x{})", self.pixmap.width(), self.pixmap.height())
    }
}

/// Images larger than this (in either dimension) are scaled down when decoded,
/// so a 50-megapixel photo doesn't use hundreds of megabytes.
pub const MAX_DECODED_DIMENSION: u32 = 4096;

impl ImageData {
    /// Decodes PNG bytes.
    pub fn from_png(bytes: &[u8]) -> Option<ImageData> {
        Self::decode(bytes).ok()
    }

    /// Decodes a PNG, JPEG, GIF (first frame), WebP or BMP image, applying the
    /// EXIF orientation of camera photos.
    pub fn decode(bytes: &[u8]) -> Result<ImageData, String> {
        Self::decode_sized(bytes, None, None)
    }

    /// Like [`ImageData::decode`], scaling the image down to fit within
    /// `max_width` × `max_height` (Flutter's `cacheWidth` / `cacheHeight`).
    pub fn decode_sized(bytes: &[u8], max_width: Option<u32>, max_height: Option<u32>) -> Result<ImageData, String> {
        let rgba = Self::decode_image(bytes, max_width, max_height)?.to_rgba8();
        let (w, h) = rgba.dimensions();
        Self::from_rgba(w, h, rgba.into_raw()).ok_or_else(|| "invalid image size".to_string())
    }

    /// Decodes an image without converting it to a [`Pixmap`], for code that
    /// needs to re-encode it (the image picker's `max_width` / `image_quality`).
    pub(crate) fn decode_image(bytes: &[u8], max_width: Option<u32>, max_height: Option<u32>) -> Result<image::DynamicImage, String> {
        use image::ImageDecoder;
        let reader = image::ImageReader::new(std::io::Cursor::new(bytes)).with_guessed_format().map_err(|e| e.to_string())?;
        let mut decoder = reader.into_decoder().map_err(|e| e.to_string())?;
        let orientation = decoder.orientation().unwrap_or(image::metadata::Orientation::NoTransforms);
        let mut img = image::DynamicImage::from_decoder(decoder).map_err(|e| e.to_string())?;
        img.apply_orientation(orientation);
        let limit_w = max_width.unwrap_or(MAX_DECODED_DIMENSION).clamp(1, MAX_DECODED_DIMENSION);
        let limit_h = max_height.unwrap_or(MAX_DECODED_DIMENSION).clamp(1, MAX_DECODED_DIMENSION);
        if img.width() > limit_w || img.height() > limit_h {
            img = img.resize(limit_w, limit_h, image::imageops::FilterType::Triangle);
        }
        Ok(img)
    }

    /// Wraps straight (non-premultiplied) RGBA pixels.
    pub fn from_rgba(width: u32, height: u32, mut rgba: Vec<u8>) -> Option<ImageData> {
        for px in rgba.as_chunks_mut::<4>().0 {
            let a = px[3] as u16;
            if a < 255 {
                for c in &mut px[..3] {
                    *c = ((*c as u16 * a + 127) / 255) as u8;
                }
            }
        }
        let size = tiny_skia::IntSize::from_wh(width, height)?;
        Pixmap::from_vec(rgba, size).map(|pixmap| ImageData { pixmap })
    }

    /// The decoded pixels as premultiplied RGBA, for the GPU backend.
    #[cfg_attr(not(feature = "gpu"), allow(dead_code))]
    pub(crate) fn rgba_bytes(&self) -> Vec<u8> {
        self.pixmap.data().to_vec()
    }

    /// Width and height in pixels.
    pub fn dimensions(&self) -> (u32, u32) {
        (self.pixmap.width(), self.pixmap.height())
    }

    pub fn size(&self) -> Size {
        Size::new(self.pixmap.width() as f32, self.pixmap.height() as f32)
    }
}

/// One painting operation, recorded when the canvas builds a display list for
/// the GPU backend instead of rasterizing straight away.
///
/// Only the GPU backend reads the contents; the tester records them too, which
/// is why they exist in CPU-only builds.
#[derive(Clone, Debug)]
#[cfg_attr(not(feature = "gpu"), allow(dead_code))]
pub(crate) enum Command {
    Clear(Color),
    Rect { rect: Rect, radius: f32, color: Color },
    StrokeRect { rect: Rect, radius: f32, color: Color, width: f32 },
    Circle { center: Offset, radius: f32, color: Color },
    StrokeCircle { center: Offset, radius: f32, color: Color, width: f32 },
    Line { from: Offset, to: Offset, color: Color, width: f32 },
    FillPath { path: Path, color: Color },
    StrokePath { path: Path, color: Color, width: f32 },
    Shadow { rect: Rect, radius: f32, elevation: f32, color: Color },
    Image { image: std::rc::Rc<ImageData>, dst: Rect },
    Glyphs(GlyphRun),
    PushClip { rect: Rect, radius: f32 },
    PopClip,
    PushOpacity(f32),
    PopOpacity,
    PushLayer,
    PopLayer(Matrix),
}

impl Command {
    /// The command's name, for tests and debugging.
    pub(crate) fn name(&self) -> &'static str {
        match self {
            Command::Clear(_) => "Clear",
            Command::Rect { .. } => "Rect",
            Command::StrokeRect { .. } => "StrokeRect",
            Command::Circle { .. } => "Circle",
            Command::StrokeCircle { .. } => "StrokeCircle",
            Command::Line { .. } => "Line",
            Command::FillPath { .. } => "FillPath",
            Command::StrokePath { .. } => "StrokePath",
            Command::Shadow { .. } => "Shadow",
            Command::Image { .. } => "Image",
            Command::Glyphs(_) => "Glyphs",
            Command::PushClip { .. } => "PushClip",
            Command::PopClip => "PopClip",
            Command::PushOpacity(_) => "PushOpacity",
            Command::PopOpacity => "PopOpacity",
            Command::PushLayer => "PushLayer",
            Command::PopLayer(_) => "PopLayer",
        }
    }
}

/// A run of positioned glyphs in one font, size and color.
#[derive(Clone, Debug)]
#[cfg_attr(not(feature = "gpu"), allow(dead_code))]
pub(crate) struct GlyphRun {
    pub face: usize,
    /// Font size in logical pixels.
    pub font_size: f32,
    pub color: Color,
    /// Synthetic italic: horizontal skew of the glyphs.
    pub skew: f32,
    /// Synthetic bold: outline width, or 0.
    pub bold_stroke: f32,
    /// `(glyph id, x, baseline y)` in logical pixels.
    pub glyphs: Vec<(u16, f32, f32)>,
}

pub struct Canvas {
    pixmap: Pixmap,
    scale: f32,
    /// Stack of clips, in logical coordinates, innermost last.
    clips: Vec<Clip>,
    /// The clip stack drawn out, built only when a draw actually needs it.
    mask: Option<Mask>,
    /// Whether `mask` describes the clips that are on the stack now.
    mask_valid: bool,
    opacity: Vec<f32>,
    /// Offscreen groups pushed by [`Canvas::push_layer`], innermost last.
    layers: Vec<Layer>,
    /// When enabled (by the widget tester), records every text run painted.
    text_log: Option<Vec<(String, Rect)>>,
    /// When set, painting is recorded instead of rasterized (GPU backend).
    display: Option<Vec<Command>>,
    /// Physical size, which a recording canvas keeps without a pixmap.
    physical: (u32, u32),
}

/// The canvas state saved while painting into an offscreen group.
struct Layer {
    pixmap: Pixmap,
    clips: Vec<Clip>,
    mask: Option<Mask>,
    mask_valid: bool,
    opacity: Vec<f32>,
}

/// One clip on the stack.
#[derive(Clone, Copy)]
struct Clip {
    /// The clip's rectangle, already intersected with everything above it.
    bounds: Rect,
    /// This clip's own rectangle, which is what gets drawn into the mask.
    shape: Rect,
    radius: f32,
    /// A rectangle that is inside every clip on the stack, corners included.
    /// Anything painted within it cannot cross a clip edge, and so needs no
    /// mask — which is most of what a screen paints.
    safe: Rect,
}

/// A 2D affine transform in logical pixels, like Flutter's `Matrix4` for the
/// cases a box UI needs: translation, scale, rotation and skew.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Matrix {
    pub sx: f32,
    pub ky: f32,
    pub kx: f32,
    pub sy: f32,
    pub tx: f32,
    pub ty: f32,
}

impl Default for Matrix {
    fn default() -> Self {
        Matrix::IDENTITY
    }
}

impl Matrix {
    pub const IDENTITY: Matrix = Matrix { sx: 1.0, ky: 0.0, kx: 0.0, sy: 1.0, tx: 0.0, ty: 0.0 };

    pub const fn translate(dx: f32, dy: f32) -> Matrix {
        Matrix { tx: dx, ty: dy, ..Matrix::IDENTITY }
    }

    pub const fn scale(sx: f32, sy: f32) -> Matrix {
        Matrix { sx, sy, ..Matrix::IDENTITY }
    }

    /// Rotation by `radians`, clockwise on screen.
    pub fn rotate(radians: f32) -> Matrix {
        let (s, c) = radians.sin_cos();
        Matrix { sx: c, ky: s, kx: -s, sy: c, tx: 0.0, ty: 0.0 }
    }

    pub fn skew(kx: f32, ky: f32) -> Matrix {
        Matrix { kx, ky, ..Matrix::IDENTITY }
    }

    /// `self` followed by `other`.
    pub fn then(self, other: Matrix) -> Matrix {
        Matrix {
            sx: self.sx * other.sx + self.ky * other.kx,
            ky: self.sx * other.ky + self.ky * other.sy,
            kx: self.kx * other.sx + self.sy * other.kx,
            sy: self.kx * other.ky + self.sy * other.sy,
            tx: self.tx * other.sx + self.ty * other.kx + other.tx,
            ty: self.tx * other.ky + self.ty * other.sy + other.ty,
        }
    }

    /// The same transform applied about `origin` instead of about (0, 0).
    pub fn about(self, origin: Offset) -> Matrix {
        Matrix::translate(-origin.dx, -origin.dy).then(self).then(Matrix::translate(origin.dx, origin.dy))
    }

    pub fn is_identity(&self) -> bool {
        *self == Matrix::IDENTITY
    }

    /// Maps a point through this transform.
    pub fn apply(&self, p: Offset) -> Offset {
        Offset::new(self.sx * p.dx + self.kx * p.dy + self.tx, self.ky * p.dx + self.sy * p.dy + self.ty)
    }

    /// The inverse, or `None` when the transform collapses to a line or point.
    pub fn invert(&self) -> Option<Matrix> {
        let det = self.sx * self.sy - self.kx * self.ky;
        if det.abs() < 1e-9 {
            return None;
        }
        let inv = 1.0 / det;
        Some(Matrix {
            sx: self.sy * inv,
            ky: -self.ky * inv,
            kx: -self.kx * inv,
            sy: self.sx * inv,
            tx: (self.kx * self.ty - self.sy * self.tx) * inv,
            ty: (self.ky * self.tx - self.sx * self.ty) * inv,
        })
    }

    fn to_skia(self) -> Transform {
        Transform::from_row(self.sx, self.ky, self.kx, self.sy, self.tx, self.ty)
    }
}

fn sk_color(c: Color, opacity: f32) -> tiny_skia::Color {
    let a = (c.alpha() as f32 * opacity).round().clamp(0.0, 255.0) as u8;
    tiny_skia::Color::from_rgba8(c.red(), c.green(), c.blue(), a)
}

thread_local! {
    /// The glyphs of the run being drawn, reused from one run to the next so
    /// that drawing text allocates nothing.
    static RUN_GLYPHS: std::cell::Cell<Vec<text::DrawGlyph>> = const { std::cell::Cell::new(Vec::new()) };
}

/// The rectangle a path fits in, in logical pixels.
fn skia_bounds(path: &tiny_skia::Path) -> Rect {
    let b = path.bounds();
    Rect::from_ltwh(b.left(), b.top(), b.width(), b.height())
}

/// `(v + 127) / 255`, the way blending wants it, without dividing.
#[inline(always)]
fn div255(v: u32) -> u32 {
    let t = v + 128;
    (t + (t >> 8)) >> 8
}

impl Canvas {
    pub(crate) fn new(width: u32, height: u32, scale: f32) -> Canvas {
        Canvas {
            pixmap: Pixmap::new(width.max(1), height.max(1)).expect("invalid canvas size"),
            scale,
            clips: Vec::new(),
            mask: None,
            mask_valid: true,
            opacity: Vec::new(),
            layers: Vec::new(),
            text_log: None,
            display: None,
            physical: (width.max(1), height.max(1)),
        }
    }

    /// Takes the pixels this canvas has drawn, as an image that can be drawn
    /// into another one. Used by [`CachedPaint`](crate::widgets::CachedPaint)
    /// to paint an expensive, unchanging subtree once.
    pub(crate) fn into_image(self) -> ImageData {
        ImageData { pixmap: self.pixmap }
    }

    /// A canvas that records what would be painted, for the GPU backend.
    pub(crate) fn recording(width: u32, height: u32, scale: f32) -> Canvas {
        let mut canvas = Canvas::new(1, 1, scale);
        canvas.display = Some(Vec::new());
        canvas.physical = (width.max(1), height.max(1));
        canvas
    }

    pub(crate) fn take_display_list(&mut self) -> Vec<Command> {
        match &mut self.display {
            Some(list) => std::mem::take(list),
            None => Vec::new(),
        }
    }

    /// Records `command`; returns false when the canvas rasterizes instead.
    fn record(&mut self, command: Command) -> bool {
        match &mut self.display {
            Some(list) => {
                list.push(command);
                true
            }
            None => false,
        }
    }

    pub(crate) fn record_text(&mut self) {
        self.text_log = Some(Vec::new());
    }

    pub(crate) fn take_text_log(&mut self) -> Vec<(String, Rect)> {
        self.text_log.take().unwrap_or_default()
    }

    /// Encodes the current pixels as a PNG file.
    pub fn save_png(&self, path: impl AsRef<std::path::Path>) -> Result<(), String> {
        self.pixmap.save_png(path).map_err(|e| e.to_string())
    }

    /// The colour of one pixel, at a position in logical pixels. Transparent
    /// for anything outside the canvas.
    pub(crate) fn pixel(&self, at: Offset) -> Color {
        let x = (at.dx * self.scale) as i64;
        let y = (at.dy * self.scale) as i64;
        if x < 0 || y < 0 || x >= self.pixmap.width() as i64 || y >= self.pixmap.height() as i64 {
            return Color(0);
        }
        let i = (y as usize * self.pixmap.width() as usize + x as usize) * 4;
        let data = self.pixmap.data();
        // The frame holds colours multiplied by their alpha; a test wants the
        // colour as it was asked for.
        let a = data[i + 3] as u32;
        let unpremultiply = |v: u8| match (v as u32 * 255 + a / 2).checked_div(a) {
            Some(v) => v.min(255) as u8,
            // Nothing was painted here, so there is no colour to recover.
            None => 0,
        };
        Color::from_argb(data[i + 3], unpremultiply(data[i]), unpremultiply(data[i + 1]), unpremultiply(data[i + 2]))
    }

    pub(crate) fn physical_size(&self) -> (u32, u32) {
        self.physical
    }

    pub(crate) fn pixels(&self) -> &[u8] {
        self.pixmap.data()
    }

    /// Device pixel ratio.
    pub fn scale(&self) -> f32 {
        self.scale
    }

    pub fn clear(&mut self, color: Color) {
        if self.record(Command::Clear(color)) {
            return;
        }
        self.pixmap.fill(sk_color(color, 1.0));
    }

    fn transform(&self) -> Transform {
        Transform::from_scale(self.scale, self.scale)
    }

    fn global_opacity(&self) -> f32 {
        self.opacity.iter().product()
    }

    fn paint(&self, color: Color) -> Paint<'static> {
        let mut p = Paint::default();
        p.set_color(sk_color(color, self.global_opacity()));
        p.anti_alias = true;
        p
    }

    pub fn draw_rect(&mut self, rect: Rect, color: Color) {
        if self.record(Command::Rect { rect, radius: 0.0, color }) {
            return;
        }
        if color.is_transparent() || rect.is_empty() {
            return;
        }
        if let Some(r) = tiny_skia::Rect::from_xywh(rect.left, rect.top, rect.width, rect.height) {
            let paint = self.paint(color);
            let t = self.transform();
            let masked = self.needs_mask(rect);
            let mask = if masked { self.mask.as_ref() } else { None };
            self.pixmap.fill_rect(r, &paint, t, mask);
        }
    }

    pub fn draw_rrect(&mut self, rect: Rect, radius: f32, color: Color) {
        if self.record(Command::Rect { rect, radius, color }) {
            return;
        }
        if radius <= 0.0 {
            return self.draw_rect(rect, color);
        }
        let mut p = Path::new();
        p.add_rrect(rect, radius);
        self.fill_path(&p, color);
    }

    pub fn stroke_rrect(&mut self, rect: Rect, radius: f32, color: Color, width: f32) {
        if self.record(Command::StrokeRect { rect, radius, color, width }) {
            return;
        }
        let mut p = Path::new();
        p.add_rrect(rect.deflate(width / 2.0), (radius - width / 2.0).max(0.0));
        self.stroke_path(&p, color, width);
    }

    pub fn draw_circle(&mut self, center: Offset, radius: f32, color: Color) {
        if self.record(Command::Circle { center, radius, color }) {
            return;
        }
        let mut p = Path::new();
        p.add_circle(center, radius);
        self.fill_path(&p, color);
    }

    pub fn stroke_circle(&mut self, center: Offset, radius: f32, color: Color, width: f32) {
        if self.record(Command::StrokeCircle { center, radius, color, width }) {
            return;
        }
        let mut p = Path::new();
        p.add_circle(center, radius);
        self.stroke_path(&p, color, width);
    }

    pub fn draw_line(&mut self, from: Offset, to: Offset, color: Color, width: f32) {
        if self.record(Command::Line { from, to, color, width }) {
            return;
        }
        let mut p = Path::new();
        p.move_to(from.dx, from.dy).line_to(to.dx, to.dy);
        self.stroke_path(&p, color, width);
    }

    pub fn fill_path(&mut self, path: &Path, color: Color) {
        if self.display.is_some() {
            self.record(Command::FillPath { path: path.clone(), color });
            return;
        }
        if color.is_transparent() {
            return;
        }
        if let Some(p) = path.to_skia() {
            let paint = self.paint(color);
            let t = self.transform();
            let masked = self.needs_mask(skia_bounds(&p));
            let mask = if masked { self.mask.as_ref() } else { None };
            self.pixmap.fill_path(&p, &paint, FillRule::Winding, t, mask);
        }
    }

    pub fn stroke_path(&mut self, path: &Path, color: Color, width: f32) {
        if self.display.is_some() {
            self.record(Command::StrokePath { path: path.clone(), color, width });
            return;
        }
        if color.is_transparent() {
            return;
        }
        if let Some(p) = path.to_skia() {
            let paint = self.paint(color);
            let stroke = Stroke {
                width,
                line_cap: tiny_skia::LineCap::Round,
                line_join: tiny_skia::LineJoin::Round,
                ..Stroke::default()
            };
            let t = self.transform();
            let masked = self.needs_mask(skia_bounds(&p).inflate(width));
            let mask = if masked { self.mask.as_ref() } else { None };
            self.pixmap.stroke_path(&p, &paint, &stroke, t, mask);
        }
    }

    /// Approximates a Material elevation shadow under a rounded rect.
    pub fn draw_shadow(&mut self, rect: Rect, radius: f32, elevation: f32, color: Color) {
        if elevation <= 0.0 {
            return;
        }
        if self.record(Command::Shadow { rect, radius, elevation, color }) {
            return;
        }
        let steps = 6;
        let base = rect.translate(Offset::new(0.0, elevation * 0.5));
        for i in 0..steps {
            let t = (i + 1) as f32 / steps as f32;
            let spread = elevation * 0.6 * (1.0 - t);
            let alpha = 0.22 / steps as f32 * (0.5 + t);
            self.draw_rrect(base.inflate(spread), radius + spread, color.with_opacity(color.opacity() * alpha));
        }
    }

    pub fn draw_image(&mut self, image: &std::rc::Rc<ImageData>, dst: Rect) {
        if self.display.is_some() {
            self.record(Command::Image { image: image.clone(), dst });
            return;
        }
        let (iw, ih) = (image.pixmap.width() as f32, image.pixmap.height() as f32);
        if iw == 0.0 || ih == 0.0 || dst.is_empty() {
            return;
        }
        let sx = self.scale * dst.width / iw;
        let sy = self.scale * dst.height / ih;
        let t = Transform::from_row(sx, 0.0, 0.0, sy, dst.left * self.scale, dst.top * self.scale);
        let paint = PixmapPaint {
            opacity: self.global_opacity(),
            quality: tiny_skia::FilterQuality::Bilinear,
            ..PixmapPaint::default()
        };
        let masked = self.needs_mask(dst);
        let mask = if masked { self.mask.as_ref() } else { None };
        self.pixmap.draw_pixmap(0, 0, image.pixmap.as_ref(), &paint, t, mask);
    }

    /// Draws a laid-out paragraph. `box_width` is used for alignment.
    pub fn draw_text(&mut self, layout: &TextLayout, offset: Offset, align: TextAlign, box_width: f32) {
        let color = layout.style.resolved_color();
        for (i, line) in layout.lines.iter().enumerate() {
            let dx = match align {
                TextAlign::Center => (box_width - line.width) / 2.0,
                TextAlign::Right | TextAlign::End => box_width - line.width,
                _ => 0.0,
            };
            let baseline = offset.dy + i as f32 * layout.line_height + layout.baseline;
            // The paragraph was shaped when it was laid out; drawing it again
            // is just placing the glyphs.
            self.draw_shaped(&line.text, &line.glyphs, offset.dx + dx.max(0.0), baseline, &layout.style, color);
        }
    }

    /// Draws a single line of text with its baseline at `baseline`.
    pub fn draw_text_run(&mut self, text: &str, x: f32, baseline: f32, style: &TextStyle, color: Color) {
        let shaped = text::shape(text, style);
        self.draw_shaped(text, &shaped, x, baseline, style, color);
    }

    /// Draws text that has already been shaped — which is how paragraphs are
    /// drawn, since shaping them again for every frame would be wasted work.
    pub(crate) fn draw_shaped(
        &mut self,
        text: &str,
        shaped: &text::ShapedText,
        x: f32,
        baseline: f32,
        style: &TextStyle,
        color: Color,
    ) {
        let width = shaped.width;
        let size = style.resolved_size();
        if let Some(log) = self.text_log.as_mut() {
            log.push((text.to_string(), Rect::from_ltwh(x, baseline - size * 0.8, width, size)));
        }
        if let Some(bg) = style.background_color {
            self.draw_rect(Rect::from_ltwh(x, baseline - size * 0.95, width, size * 1.25), bg);
        }

        let choice = text::choose_face(style);
        if self.display.is_some() {
            self.record_glyphs(shaped, x, baseline, style, color, choice);
            self.draw_text_decorations(x, baseline, style, color, width);
            return;
        }
        let px = size * self.scale;
        let base = baseline * self.scale;
        let opacity = self.global_opacity() * color.opacity();
        let clip = self.physical_clip();
        // Synthetic bold: overdraw each glyph a few pixels to the right
        // (about 5% of the font size). The width was widened to match when the
        // text was shaped.
        let embolden = if choice.fake_bold { (px / 20.0).round().max(1.0) as i32 } else { 0 };
        // Synthetic italic: shear rows by ~12° around the baseline.
        let shear_base = choice.fake_italic.then_some(base.round() as i32);
        // The whole run is looked up in one go: reaching the fonts costs more
        // than drawing a glyph does.
        let mut run = RUN_GLYPHS.with(|r| r.take());
        text::run_glyphs(&shaped.glyphs, px, &mut run);
        for (glyph, drawable) in shaped.glyphs.iter().zip(run.iter()) {
            // Emoji are drawn in the font's own colours, either as a picture
            // or as coloured outlines stacked up.
            match drawable {
                text::DrawGlyph::Color(text::ColorGlyph::Picture { image, size }) => {
                    let fit = px / size.height.max(1.0) / self.scale;
                    let dst = Rect::from_ltwh(
                        x + glyph.x,
                        baseline - px * 0.8 / self.scale + glyph.y,
                        size.width * fit,
                        size.height * fit,
                    );
                    self.draw_image(image, dst);
                }
                text::DrawGlyph::Color(text::ColorGlyph::Layers(layers)) => {
                    for (id, layer_color) in layers.iter() {
                        let g = text::glyph(glyph.face, *id, px);
                        let pen = (x + glyph.x) * self.scale;
                        let gx = (pen + g.metrics.xmin as f32).round() as i32;
                        let gy = (base + glyph.y * self.scale - g.metrics.height as f32 - g.metrics.ymin as f32)
                            .round() as i32;
                        let layer_opacity = opacity * layer_color.opacity();
                        self.blend_coverage(
                            gx,
                            gy,
                            g.metrics.width,
                            g.metrics.height,
                            &g.bitmap,
                            *layer_color,
                            layer_opacity,
                            clip,
                            shear_base,
                        );
                    }
                }
                text::DrawGlyph::Plain(g) => {
                    let pen = (x + glyph.x) * self.scale;
                    let gx = (pen + g.metrics.xmin as f32).round() as i32;
                    let gy = (base + glyph.y * self.scale - g.metrics.height as f32 - g.metrics.ymin as f32).round() as i32;
                    for dx in 0..=embolden {
                        self.blend_coverage(gx + dx, gy, g.metrics.width, g.metrics.height, &g.bitmap, color, opacity, clip, shear_base);
                    }
                }
            }
        }
        RUN_GLYPHS.with(|r| r.set(run));

        self.draw_text_decorations(x, baseline, style, color, width);
    }

    /// Underline, overline and strike-through for a text run.
    fn draw_text_decorations(&mut self, x: f32, baseline: f32, style: &TextStyle, color: Color, width: f32) {
        let decoration = style.decoration.unwrap_or_default();
        if decoration.is_none() {
            return;
        }
        let size = style.resolved_size();
        let line_color = style.decoration_color.unwrap_or(color);
        let thickness = style.decoration_thickness.unwrap_or(1.0) * (size / 14.0).max(1.0);
        let mut line = |y: f32| {
            self.draw_rect(Rect::from_ltwh(x, y - thickness / 2.0, width, thickness), line_color);
        };
        if decoration.underline {
            line(baseline + size * 0.12);
        }
        if decoration.overline {
            line(baseline - size * 0.9);
        }
        if decoration.line_through {
            line(baseline - size * 0.3);
        }
    }

    /// Records shaped glyphs (positions in logical pixels) for the GPU backend.
    /// One run per font: a line that mixes an app font with an emoji font is
    /// drawn as two.
    fn record_glyphs(
        &mut self,
        shaped: &text::ShapedText,
        x: f32,
        baseline: f32,
        style: &TextStyle,
        color: Color,
        choice: text::FaceChoice,
    ) {
        let size = style.resolved_size();
        let opacity = self.global_opacity();
        let color = color.with_opacity(color.opacity() * opacity);
        let mut run: Vec<(u16, f32, f32)> = Vec::new();
        let mut face = choice.face;
        for glyph in &shaped.glyphs {
            if glyph.face != face && !run.is_empty() {
                let glyphs = std::mem::take(&mut run);
                self.record(Command::Glyphs(GlyphRun {
                    face,
                    font_size: size,
                    color,
                    skew: if choice.fake_italic { -0.21 } else { 0.0 },
                    bold_stroke: if choice.fake_bold { (size / 24.0).max(0.5) } else { 0.0 },
                    glyphs,
                }));
            }
            face = glyph.face;
            run.push((glyph.id, x + glyph.x, baseline + glyph.y));
        }
        if !run.is_empty() {
            self.record(Command::Glyphs(GlyphRun {
                face,
                font_size: size,
                color,
                // Synthetic italic leans the glyphs by about 12 degrees.
                skew: if choice.fake_italic { -0.21 } else { 0.0 },
                bold_stroke: if choice.fake_bold { (size / 24.0).max(0.5) } else { 0.0 },
                glyphs: run,
            }));
        }
    }

    fn physical_clip(&self) -> (i32, i32, i32, i32) {
        let (w, h) = (self.pixmap.width() as i32, self.pixmap.height() as i32);
        match self.clips.last().map(|c| c.bounds) {
            Some(r) => (
                ((r.left * self.scale).floor() as i32).max(0),
                ((r.top * self.scale).floor() as i32).max(0),
                ((r.right() * self.scale).ceil() as i32).min(w),
                ((r.bottom() * self.scale).ceil() as i32).min(h),
            ),
            None => (0, 0, w, h),
        }
    }

    #[allow(clippy::too_many_arguments)]
    /// Blends one glyph's coverage into the frame.
    ///
    /// This is the hottest loop in the renderer — a screen of text is a couple
    /// of thousand of these — so it stays in integers, works a row at a time
    /// over a slice the compiler can vectorize, and decides what is clipped
    /// once per row instead of once per pixel.
    #[allow(clippy::too_many_arguments)]
    fn blend_coverage(
        &mut self,
        x0: i32,
        y0: i32,
        w: usize,
        h: usize,
        coverage: &[u8],
        color: Color,
        opacity: f32,
        clip: (i32, i32, i32, i32),
        shear_base: Option<i32>,
    ) {
        if w == 0 || h == 0 || coverage.len() < w * h {
            return;
        }
        let alpha = (opacity.clamp(0.0, 1.0) * 255.0).round() as u32;
        if alpha == 0 {
            return;
        }
        let stride = self.pixmap.width() as usize;
        let (cr, cg, cb) = (color.red() as u32, color.green() as u32, color.blue() as u32);
        // The rows of the glyph that are inside the clip.
        let first_row = (clip.1 - y0).max(0);
        let last_row = (clip.3 - y0).min(h as i32);
        let data = self.pixmap.data_mut();
        for row in first_row..last_row {
            let py = y0 + row;
            let shift = shear_base.map(|b| ((b - py) as f32 * 0.21).round() as i32).unwrap_or(0);
            // And the columns, once for the whole row.
            let first_col = (clip.0 - x0 - shift).max(0);
            let last_col = (clip.2 - x0 - shift).min(w as i32);
            if first_col >= last_col {
                continue;
            }
            let (first_col, last_col) = (first_col as usize, last_col as usize);
            let coverage = &coverage[row as usize * w + first_col..row as usize * w + last_col];
            let left = py as usize * stride + (x0 + first_col as i32 + shift) as usize;
            let pixels = &mut data[left * 4..(left + (last_col - first_col)) * 4];
            for (pixel, &cov) in pixels.as_chunks_mut::<4>().0.iter_mut().zip(coverage) {
                let cov = cov as u32;
                if cov == 0 {
                    continue;
                }
                let a = if alpha == 255 { cov } else { div255(cov * alpha) };
                if a == 255 {
                    pixel[0] = cr as u8;
                    pixel[1] = cg as u8;
                    pixel[2] = cb as u8;
                    pixel[3] = 255;
                    continue;
                }
                let inv = 255 - a;
                pixel[0] = div255(cr * a + pixel[0] as u32 * inv) as u8;
                pixel[1] = div255(cg * a + pixel[1] as u32 * inv) as u8;
                pixel[2] = div255(cb * a + pixel[2] as u32 * inv) as u8;
                pixel[3] = div255(255 * a + pixel[3] as u32 * inv) as u8;
            }
        }
    }

    /// Restricts painting to `rect` (intersected with the current clip) until [`Canvas::pop_clip`].
    pub fn push_clip(&mut self, rect: Rect) {
        self.push_clip_rrect(rect, 0.0);
    }

    /// Like [`Canvas::push_clip`] with rounded corners. (Text is clipped to the bounding rect.)
    pub fn push_clip_rrect(&mut self, rect: Rect, radius: f32) {
        // A rounded clip holds anything inside the rectangle it would fit
        // around, corners and all, so that much is safely inside it.
        let own_safe = if radius > 0.0 { rect.deflate(radius) } else { rect };
        let (bounds, safe) = match self.clips.last() {
            Some(prev) => (prev.bounds.intersect(&rect), prev.safe.intersect(&own_safe)),
            None => (rect, own_safe),
        };
        self.clips.push(Clip { bounds, shape: rect, radius, safe });
        if self.record(Command::PushClip { rect, radius }) {
            return;
        }
        // Drawing the clip out is left until something is painted that
        // actually crosses its edge. Most frames never need it.
        self.mask_valid = false;
    }

    pub fn pop_clip(&mut self) {
        self.clips.pop();
        if self.record(Command::PopClip) {
            return;
        }
        self.mask_valid = false;
    }

    /// Whether what is about to be painted has to go through the clip mask,
    /// building the mask if it does. A shape that fits inside every clip on
    /// the stack does not, which spares the frame a screen-sized mask.
    fn needs_mask(&mut self, bounds: Rect) -> bool {
        if self.clips.is_empty() {
            return false;
        }
        let Some(safe) = self.clips.last().map(|c| c.safe) else { return false };
        if bounds.left >= safe.left
            && bounds.top >= safe.top
            && bounds.right() <= safe.right()
            && bounds.bottom() <= safe.bottom()
        {
            return false;
        }
        self.rebuild_mask();
        self.mask.is_some()
    }

    fn rebuild_mask(&mut self) {
        if self.mask_valid {
            return;
        }
        self.mask_valid = true;
        if self.clips.is_empty() {
            self.mask = None;
            return;
        }
        // The mask is as big as the screen, so it is kept and cleared rather
        // than allocated again for every clip.
        let (w, h) = (self.pixmap.width(), self.pixmap.height());
        let mut mask = match self.mask.take() {
            Some(mask) if mask.width() == w && mask.height() == h => {
                let mut mask = mask;
                mask.clear();
                mask
            }
            _ => match Mask::new(w, h) {
                Some(mask) => mask,
                None => return,
            },
        };
        let t = self.transform();
        for (i, &Clip { shape, radius, .. }) in self.clips.iter().enumerate() {
            let (shape, radius) = (&shape, &radius);
            let mut p = Path::new();
            p.add_rrect(*shape, *radius);
            let Some(path) = p.to_skia() else {
                mask.clear();
                break;
            };
            if i == 0 {
                mask.fill_path(&path, FillRule::Winding, *radius > 0.0, t);
            } else {
                mask.intersect_path(&path, FillRule::Winding, *radius > 0.0, t);
            }
        }
        self.mask = Some(mask);
    }

    /// Multiplies the opacity of everything painted until [`Canvas::pop_opacity`].
    pub fn push_opacity(&mut self, opacity: f32) {
        self.opacity.push(opacity.clamp(0.0, 1.0));
        self.record(Command::PushOpacity(opacity.clamp(0.0, 1.0)));
    }

    pub fn pop_opacity(&mut self) {
        self.opacity.pop();
        self.record(Command::PopOpacity);
    }

    /// Starts painting into an offscreen group. Everything drawn until the
    /// matching [`Canvas::pop_layer`] is composited back through a transform,
    /// which is how rotation, scale and group opacity are applied to text and
    /// images as well as to shapes.
    pub fn push_layer(&mut self) {
        if self.record(Command::PushLayer) {
            return;
        }
        let Some(fresh) = Pixmap::new(self.pixmap.width(), self.pixmap.height()) else { return };
        let saved = Layer {
            pixmap: std::mem::replace(&mut self.pixmap, fresh),
            clips: std::mem::take(&mut self.clips),
            mask: self.mask.take(),
            mask_valid: std::mem::replace(&mut self.mask_valid, true),
            opacity: std::mem::take(&mut self.opacity),
        };
        self.layers.push(saved);
    }

    /// Composites the group started by [`Canvas::push_layer`] back onto the
    /// canvas through `matrix` (in logical pixels).
    pub fn pop_layer(&mut self, matrix: Matrix) {
        if self.record(Command::PopLayer(matrix)) {
            return;
        }
        let Some(saved) = self.layers.pop() else { return };
        let layer = std::mem::replace(&mut self.pixmap, saved.pixmap);
        self.clips = saved.clips;
        self.mask = saved.mask;
        self.mask_valid = saved.mask_valid;
        self.opacity = saved.opacity;
        // The layer holds device pixels, so the logical transform is conjugated
        // by the device scale before it is applied.
        let s = self.scale;
        let device = Transform::from_scale(s, s).pre_concat(matrix.to_skia()).pre_concat(Transform::from_scale(1.0 / s, 1.0 / s));
        let paint = PixmapPaint {
            opacity: self.global_opacity(),
            quality: tiny_skia::FilterQuality::Bilinear,
            ..PixmapPaint::default()
        };
        self.rebuild_mask();
        self.pixmap.draw_pixmap(0, 0, layer.as_ref(), &paint, device, self.mask.as_ref());
    }

}
