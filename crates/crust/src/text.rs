//! Text styling, font loading and line layout.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use crate::color::Color;
use crate::geometry::Size;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct FontWeight(pub u16);

impl FontWeight {
    pub const W100: FontWeight = FontWeight(100);
    pub const W200: FontWeight = FontWeight(200);
    pub const W300: FontWeight = FontWeight(300);
    pub const W400: FontWeight = FontWeight(400);
    pub const W500: FontWeight = FontWeight(500);
    pub const W600: FontWeight = FontWeight(600);
    pub const W700: FontWeight = FontWeight(700);
    pub const W800: FontWeight = FontWeight(800);
    pub const W900: FontWeight = FontWeight(900);
    pub const NORMAL: FontWeight = FontWeight::W400;
    pub const BOLD: FontWeight = FontWeight::W700;
    // SwiftUI names.
    pub const ULTRA_LIGHT: FontWeight = FontWeight::W200;
    pub const THIN: FontWeight = FontWeight::W100;
    pub const LIGHT: FontWeight = FontWeight::W300;
    pub const REGULAR: FontWeight = FontWeight::W400;
    pub const MEDIUM: FontWeight = FontWeight::W500;
    pub const SEMIBOLD: FontWeight = FontWeight::W600;
    pub const HEAVY: FontWeight = FontWeight::W800;
    pub const BLACK: FontWeight = FontWeight::W900;

    pub fn is_bold(&self) -> bool {
        self.0 >= 600
    }
}

impl Default for FontWeight {
    fn default() -> Self {
        FontWeight::NORMAL
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TextAlign {
    #[default]
    Start,
    Left,
    Center,
    Right,
    End,
}

/// How text should look. Every field is optional so styles can be merged,
/// exactly like Flutter's `TextStyle`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TextStyle {
    pub font_size: Option<f32>,
    pub color: Option<Color>,
    pub font_weight: Option<FontWeight>,
    /// Line height as a multiple of the font size.
    pub height: Option<f32>,
    pub letter_spacing: Option<f32>,
}

impl TextStyle {
    pub const fn new() -> Self {
        Self { font_size: None, color: None, font_weight: None, height: None, letter_spacing: None }
    }

    /// The style used when no `DefaultTextStyle` is in scope.
    pub const fn fallback() -> Self {
        Self {
            font_size: Some(14.0),
            color: Some(Color(0xDD00_0000)),
            font_weight: Some(FontWeight::NORMAL),
            height: None,
            letter_spacing: None,
        }
    }

    pub const fn font_size(mut self, v: f32) -> Self {
        self.font_size = Some(v);
        self
    }

    pub const fn color(mut self, v: Color) -> Self {
        self.color = Some(v);
        self
    }

    pub const fn font_weight(mut self, v: FontWeight) -> Self {
        self.font_weight = Some(v);
        self
    }

    pub const fn height(mut self, v: f32) -> Self {
        self.height = Some(v);
        self
    }

    pub const fn letter_spacing(mut self, v: f32) -> Self {
        self.letter_spacing = Some(v);
        self
    }

    /// Returns a new style where the non-null fields of `other` override this one.
    pub fn merge(&self, other: &TextStyle) -> TextStyle {
        TextStyle {
            font_size: other.font_size.or(self.font_size),
            color: other.color.or(self.color),
            font_weight: other.font_weight.or(self.font_weight),
            height: other.height.or(self.height),
            letter_spacing: other.letter_spacing.or(self.letter_spacing),
        }
    }

    /// Flutter's `copyWith`: a copy to chain overrides onto,
    /// e.g. `style.copy_with().font_size(20.0)`.
    pub fn copy_with(&self) -> TextStyle {
        *self
    }

    pub(crate) fn resolved_size(&self) -> f32 {
        self.font_size.unwrap_or(14.0)
    }

    pub(crate) fn resolved_color(&self) -> Color {
        self.color.unwrap_or(Color(0xDD00_0000))
    }

    pub(crate) fn is_bold(&self) -> bool {
        self.font_weight.map(|w| w.is_bold()).unwrap_or(false)
    }
}

// ---------------------------------------------------------------------------
// Font loading
// ---------------------------------------------------------------------------

pub(crate) struct Glyph {
    pub metrics: fontdue::Metrics,
    pub bitmap: Vec<u8>,
}

type GlyphKey = (char, u32, bool);

struct FontSystem {
    regular: fontdue::Font,
    bold: Option<fontdue::Font>,
    glyphs: HashMap<GlyphKey, Rc<Glyph>>,
    advances: HashMap<GlyphKey, f32>,
}

/// Candidate (regular, bold) system font files, tried in order.
const FONT_CANDIDATES: &[(&str, &str)] = &[
    // Windows
    ("C:\\Windows\\Fonts\\segoeui.ttf", "C:\\Windows\\Fonts\\segoeuib.ttf"),
    ("C:\\Windows\\Fonts\\arial.ttf", "C:\\Windows\\Fonts\\arialbd.ttf"),
    // macOS
    ("/System/Library/Fonts/Supplemental/Arial.ttf", "/System/Library/Fonts/Supplemental/Arial Bold.ttf"),
    ("/Library/Fonts/Arial.ttf", "/Library/Fonts/Arial Bold.ttf"),
    ("/System/Library/Fonts/Helvetica.ttc", "/System/Library/Fonts/Helvetica.ttc"),
    // Linux
    ("/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf", "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf"),
    ("/usr/share/fonts/TTF/DejaVuSans.ttf", "/usr/share/fonts/TTF/DejaVuSans-Bold.ttf"),
    ("/usr/share/fonts/dejavu/DejaVuSans.ttf", "/usr/share/fonts/dejavu/DejaVuSans-Bold.ttf"),
    ("/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf", "/usr/share/fonts/truetype/liberation/LiberationSans-Bold.ttf"),
    ("/usr/share/fonts/noto/NotoSans-Regular.ttf", "/usr/share/fonts/noto/NotoSans-Bold.ttf"),
    ("/usr/share/fonts/truetype/noto/NotoSans-Regular.ttf", "/usr/share/fonts/truetype/noto/NotoSans-Bold.ttf"),
];

fn load_font(path: &str) -> Option<fontdue::Font> {
    let bytes = std::fs::read(path).ok()?;
    fontdue::Font::from_bytes(bytes, fontdue::FontSettings::default()).ok()
}

impl FontSystem {
    fn load() -> FontSystem {
        // 1. Explicit override, e.g. a font bundled in `assets/fonts/`.
        if let Ok(path) = std::env::var("CRUST_FONT") {
            if let Some(regular) = load_font(&path) {
                let bold = std::env::var("CRUST_FONT_BOLD").ok().and_then(|p| load_font(&p));
                return FontSystem::new(regular, bold);
            }
            eprintln!("crust: could not load CRUST_FONT={path}, falling back to system fonts");
        }
        // 2. Well-known system fonts.
        for (regular, bold) in FONT_CANDIDATES {
            if let Some(font) = load_font(regular) {
                return FontSystem::new(font, load_font(bold));
            }
        }
        panic!(
            "crust: no usable font found. Set the CRUST_FONT environment variable \
             to the path of a .ttf file."
        );
    }

    fn new(regular: fontdue::Font, bold: Option<fontdue::Font>) -> Self {
        FontSystem { regular, bold, glyphs: HashMap::new(), advances: HashMap::new() }
    }

    fn font(&self, bold: bool) -> &fontdue::Font {
        match (&self.bold, bold) {
            (Some(b), true) => b,
            _ => &self.regular,
        }
    }

    fn key(c: char, px: f32, bold: bool) -> GlyphKey {
        (c, (px * 4.0).round() as u32, bold)
    }

    fn advance(&mut self, c: char, px: f32, bold: bool) -> f32 {
        let key = Self::key(c, px, bold);
        if let Some(a) = self.advances.get(&key) {
            return *a;
        }
        let a = self.font(bold).metrics(c, key.1 as f32 / 4.0).advance_width;
        self.advances.insert(key, a);
        a
    }

    fn glyph(&mut self, c: char, px: f32, bold: bool) -> Rc<Glyph> {
        let key = Self::key(c, px, bold);
        if let Some(g) = self.glyphs.get(&key) {
            return g.clone();
        }
        let (metrics, bitmap) = self.font(bold).rasterize(c, key.1 as f32 / 4.0);
        let g = Rc::new(Glyph { metrics, bitmap });
        self.glyphs.insert(key, g.clone());
        g
    }

    /// (ascent, natural line height) in pixels for the given font size.
    fn line_metrics(&self, px: f32, bold: bool) -> (f32, f32) {
        match self.font(bold).horizontal_line_metrics(px) {
            Some(m) => (m.ascent, m.ascent - m.descent + m.line_gap),
            None => (px * 0.8, px * 1.2),
        }
    }
}

thread_local! {
    static FONTS: RefCell<Option<FontSystem>> = const { RefCell::new(None) };
}

fn with_fonts<R>(f: impl FnOnce(&mut FontSystem) -> R) -> R {
    FONTS.with(|cell| {
        let mut slot = cell.borrow_mut();
        f(slot.get_or_insert_with(FontSystem::load))
    })
}

pub(crate) fn glyph(c: char, px: f32, bold: bool) -> Rc<Glyph> {
    with_fonts(|fs| fs.glyph(c, px, bold))
}

/// Width in logical pixels of a single run of text (no wrapping).
pub fn measure_text(text: &str, style: &TextStyle) -> f32 {
    let px = style.resolved_size();
    let bold = style.is_bold();
    let spacing = style.letter_spacing.unwrap_or(0.0);
    with_fonts(|fs| text.chars().map(|c| fs.advance(c, px, bold) + spacing).sum())
}

// ---------------------------------------------------------------------------
// Layout
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
pub struct TextLine {
    pub text: String,
    pub width: f32,
}

/// The result of laying out a paragraph: wrapped lines plus metrics.
#[derive(Clone, Debug)]
pub struct TextLayout {
    pub lines: Vec<TextLine>,
    pub size: Size,
    pub line_height: f32,
    /// Distance from the top of a line to its baseline.
    pub baseline: f32,
    pub style: TextStyle,
}

impl TextLayout {
    pub fn new(text: &str, style: &TextStyle, max_width: f32, max_lines: Option<usize>) -> TextLayout {
        let px = style.resolved_size();
        let bold = style.is_bold();
        let (ascent, natural) = with_fonts(|fs| fs.line_metrics(px, bold));
        let (line_height, baseline) = match style.height {
            Some(h) => {
                let lh = h * px;
                (lh, (lh - natural) / 2.0 + ascent)
            }
            None => (natural, ascent),
        };

        let mut lines = Vec::new();
        for paragraph in text.split('\n') {
            wrap_paragraph(paragraph, style, max_width, &mut lines);
        }
        if let Some(max) = max_lines {
            if lines.len() > max {
                lines.truncate(max.max(1));
                if let Some(last) = lines.last_mut() {
                    let mut t = last.text.trim_end().to_string();
                    t.push('…');
                    while t.chars().count() > 1 && measure_text(&t, style) > max_width {
                        t.pop();
                        t.pop();
                        t.push('…');
                    }
                    last.width = measure_text(&t, style);
                    last.text = t;
                }
            }
        }
        let width = lines.iter().fold(0.0f32, |w, l| w.max(l.width)).ceil();
        let height = (lines.len() as f32 * line_height).ceil();
        TextLayout { lines, size: Size::new(width, height), line_height, baseline, style: *style }
    }
}

fn wrap_paragraph(paragraph: &str, style: &TextStyle, max_width: f32, out: &mut Vec<TextLine>) {
    let push = |text: String, out: &mut Vec<TextLine>| {
        let trimmed = text.trim_end().to_string();
        let width = measure_text(&trimmed, style);
        out.push(TextLine { text: trimmed, width });
    };
    if !max_width.is_finite() {
        push(paragraph.to_string(), out);
        return;
    }
    let mut current = String::new();
    let mut current_w = 0.0;
    for word in paragraph.split_inclusive(' ') {
        let word_w = measure_text(word, style);
        let word_w_trimmed = measure_text(word.trim_end(), style);
        if current_w + word_w_trimmed > max_width && !current.is_empty() {
            push(std::mem::take(&mut current), out);
            current_w = 0.0;
        }
        if word_w_trimmed > max_width {
            // A single word that doesn't fit: break it between characters.
            for c in word.chars() {
                let cw = measure_text(c.encode_utf8(&mut [0; 4]), style);
                if current_w + cw > max_width && !current.is_empty() {
                    push(std::mem::take(&mut current), out);
                    current_w = 0.0;
                }
                current.push(c);
                current_w += cw;
            }
        } else {
            current.push_str(word);
            current_w += word_w;
        }
    }
    push(current, out);
}
