//! Text styling, fonts (system and custom families) and line layout.

use std::cell::RefCell;
use std::collections::HashMap;
use std::ops::BitOr;
use std::rc::Rc;
use std::sync::Mutex;

use crate::color::Color;
use crate::geometry::Size;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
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

/// Upright or italic (Flutter's `FontStyle`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum FontStyle {
    #[default]
    Normal,
    Italic,
}

impl FontStyle {
    pub const NORMAL: FontStyle = FontStyle::Normal;
    pub const ITALIC: FontStyle = FontStyle::Italic;
}

/// Lines drawn with text. Combine with `|`: `TextDecoration::UNDERLINE | TextDecoration::LINE_THROUGH`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct TextDecoration {
    pub underline: bool,
    pub overline: bool,
    pub line_through: bool,
}

impl TextDecoration {
    pub const NONE: TextDecoration = TextDecoration { underline: false, overline: false, line_through: false };
    pub const UNDERLINE: TextDecoration = TextDecoration { underline: true, overline: false, line_through: false };
    pub const OVERLINE: TextDecoration = TextDecoration { underline: false, overline: true, line_through: false };
    pub const LINE_THROUGH: TextDecoration = TextDecoration { underline: false, overline: false, line_through: true };

    /// Flutter's `TextDecoration.combine([...])`.
    pub fn combine(decorations: &[TextDecoration]) -> TextDecoration {
        decorations.iter().fold(TextDecoration::NONE, |a, b| a | *b)
    }

    pub fn is_none(&self) -> bool {
        *self == TextDecoration::NONE
    }
}

impl BitOr for TextDecoration {
    type Output = TextDecoration;
    fn bitor(self, o: TextDecoration) -> TextDecoration {
        TextDecoration {
            underline: self.underline || o.underline,
            overline: self.overline || o.overline,
            line_through: self.line_through || o.line_through,
        }
    }
}

/// How text that doesn't fit is shown.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TextOverflow {
    /// Cut off at the edge.
    #[default]
    Clip,
    /// End with "…".
    Ellipsis,
    /// Paint past the edge.
    Visible,
}

impl TextOverflow {
    pub const CLIP: TextOverflow = TextOverflow::Clip;
    pub const ELLIPSIS: TextOverflow = TextOverflow::Ellipsis;
    pub const VISIBLE: TextOverflow = TextOverflow::Visible;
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

/// A font family name. Copyable: names are interned once.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct FontFamily(&'static str);

impl FontFamily {
    pub fn new(name: &str) -> FontFamily {
        static NAMES: Mutex<Vec<&'static str>> = Mutex::new(Vec::new());
        let mut names = NAMES.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(n) = names.iter().find(|n| **n == name) {
            return FontFamily(n);
        }
        let leaked: &'static str = Box::leak(name.to_string().into_boxed_str());
        names.push(leaked);
        FontFamily(leaked)
    }

    pub fn name(&self) -> &'static str {
        self.0
    }
}

impl From<&str> for FontFamily {
    fn from(s: &str) -> Self {
        FontFamily::new(s)
    }
}

impl From<String> for FontFamily {
    fn from(s: String) -> Self {
        FontFamily::new(&s)
    }
}

impl From<&String> for FontFamily {
    fn from(s: &String) -> Self {
        FontFamily::new(s)
    }
}

/// How text should look. Every field is optional so styles can be merged,
/// exactly like Flutter's `TextStyle`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TextStyle {
    pub font_size: Option<f32>,
    pub color: Option<Color>,
    pub font_weight: Option<FontWeight>,
    pub font_style: Option<FontStyle>,
    pub font_family: Option<FontFamily>,
    /// Line height as a multiple of the font size.
    pub height: Option<f32>,
    pub letter_spacing: Option<f32>,
    pub word_spacing: Option<f32>,
    pub background_color: Option<Color>,
    pub decoration: Option<TextDecoration>,
    pub decoration_color: Option<Color>,
    pub decoration_thickness: Option<f32>,
}

impl TextStyle {
    pub const fn new() -> Self {
        Self {
            font_size: None,
            color: None,
            font_weight: None,
            font_style: None,
            font_family: None,
            height: None,
            letter_spacing: None,
            word_spacing: None,
            background_color: None,
            decoration: None,
            decoration_color: None,
            decoration_thickness: None,
        }
    }

    /// The style used when no `DefaultTextStyle` is in scope.
    pub const fn fallback() -> Self {
        let mut s = Self::new();
        s.font_size = Some(14.0);
        s.color = Some(Color(0xDD00_0000));
        s.font_weight = Some(FontWeight::NORMAL);
        s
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

    pub const fn font_style(mut self, v: FontStyle) -> Self {
        self.font_style = Some(v);
        self
    }

    /// Uses a font family registered in `pubspec.yaml` (`crust: fonts:`) or with [`FontLoader`].
    pub fn font_family(mut self, family: impl Into<FontFamily>) -> Self {
        self.font_family = Some(family.into());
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

    pub const fn word_spacing(mut self, v: f32) -> Self {
        self.word_spacing = Some(v);
        self
    }

    pub const fn background_color(mut self, v: Color) -> Self {
        self.background_color = Some(v);
        self
    }

    pub const fn decoration(mut self, v: TextDecoration) -> Self {
        self.decoration = Some(v);
        self
    }

    pub const fn decoration_color(mut self, v: Color) -> Self {
        self.decoration_color = Some(v);
        self
    }

    pub const fn decoration_thickness(mut self, v: f32) -> Self {
        self.decoration_thickness = Some(v);
        self
    }

    /// Returns a new style where the non-null fields of `other` override this one.
    pub fn merge(&self, other: &TextStyle) -> TextStyle {
        TextStyle {
            font_size: other.font_size.or(self.font_size),
            color: other.color.or(self.color),
            font_weight: other.font_weight.or(self.font_weight),
            font_style: other.font_style.or(self.font_style),
            font_family: other.font_family.or(self.font_family),
            height: other.height.or(self.height),
            letter_spacing: other.letter_spacing.or(self.letter_spacing),
            word_spacing: other.word_spacing.or(self.word_spacing),
            background_color: other.background_color.or(self.background_color),
            decoration: other.decoration.or(self.decoration),
            decoration_color: other.decoration_color.or(self.decoration_color),
            decoration_thickness: other.decoration_thickness.or(self.decoration_thickness),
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

    pub(crate) fn weight(&self) -> FontWeight {
        self.font_weight.unwrap_or_default()
    }

    pub(crate) fn italic(&self) -> bool {
        self.font_style == Some(FontStyle::Italic)
    }
}

// ---------------------------------------------------------------------------
// Fonts
// ---------------------------------------------------------------------------

pub(crate) struct Glyph {
    pub metrics: fontdue::Metrics,
    pub bitmap: Vec<u8>,
}

struct Face {
    font: fontdue::Font,
    /// The original font file, needed by the GPU backend (which rasterizes
    /// outlines itself) and kept alive for the lifetime of the app.
    bytes: std::sync::Arc<[u8]>,
    weight: u16,
    italic: bool,
}

/// A parsed font together with the file it came from.
struct LoadedFont {
    font: fontdue::Font,
    bytes: std::sync::Arc<[u8]>,
}

/// The face chosen for a style, plus what has to be synthesized.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct FaceChoice {
    pub face: usize,
    pub fake_bold: bool,
    pub fake_italic: bool,
}

type GlyphKey = (usize, char, u32);

struct FontSystem {
    /// How many entries of `REGISTERED` have been loaded.
    applied: usize,
    faces: Vec<Face>,
    /// The system font's faces.
    default_family: Vec<usize>,
    families: HashMap<String, Vec<usize>>,
    glyphs: HashMap<GlyphKey, Rc<Glyph>>,
    advances: HashMap<GlyphKey, f32>,
}

/// Candidate (regular, bold) system font files, tried in order.
const FONT_CANDIDATES: &[(&str, &str)] = &[
    // Android
    ("/system/fonts/RobotoStatic-Regular.ttf", "/system/fonts/RobotoStatic-Bold.ttf"),
    ("/system/fonts/Roboto-Regular.ttf", "/system/fonts/Roboto-Bold.ttf"),
    ("/system/fonts/DroidSans.ttf", "/system/fonts/DroidSans-Bold.ttf"),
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

/// System italic faces, tried when available.
const ITALIC_CANDIDATES: &[&str] = &[
    "C:\\Windows\\Fonts\\segoeuii.ttf",
    "C:\\Windows\\Fonts\\ariali.ttf",
    "/usr/share/fonts/truetype/dejavu/DejaVuSans-Oblique.ttf",
];

/// Bold faces to try when the regular font's own bold file is missing.
const BOLD_FALLBACKS: &[&str] = &[
    "/system/fonts/Roboto-Bold.ttf",
    "/system/fonts/DroidSans-Bold.ttf",
    "C:\\Windows\\Fonts\\segoeuib.ttf",
    "C:\\Windows\\Fonts\\arialbd.ttf",
];

/// Whether a TrueType/OpenType file is a variable font (has an `fvar` table).
/// fontdue only renders a variable font's default instance, so a "Bold" file
/// that is really variable would render at regular weight.
fn is_variable_font(bytes: &[u8]) -> bool {
    let num_tables = bytes.get(4..6).map(|b| u16::from_be_bytes([b[0], b[1]]) as usize).unwrap_or(0);
    (0..num_tables).any(|i| bytes.get(12 + i * 16..12 + i * 16 + 4) == Some(b"fvar"))
}

fn parse_font(bytes: &[u8]) -> Option<LoadedFont> {
    let font = fontdue::Font::from_bytes(bytes, fontdue::FontSettings::default()).ok()?;
    Some(LoadedFont { font, bytes: std::sync::Arc::from(bytes) })
}

fn load_font(path: &str) -> Option<LoadedFont> {
    parse_font(&std::fs::read(path).ok()?)
}

/// Loads a font only if it is a static (non-variable) face.
fn load_static_font(path: &str) -> Option<LoadedFont> {
    let bytes = std::fs::read(path).ok()?;
    if is_variable_font(&bytes) {
        return None;
    }
    parse_font(&bytes)
}

/// Every font registered with [`register_font`] (append-only). Each thread's
/// font system picks up entries it hasn't loaded yet.
static REGISTERED: Mutex<Vec<RegisteredFont>> = Mutex::new(Vec::new());

/// (family, font file bytes, weight, italic)
type RegisteredFont = (String, std::sync::Arc<[u8]>, u16, bool);

impl FontSystem {
    fn load() -> FontSystem {
        let mut fs = FontSystem {
            applied: 0,
            faces: Vec::new(),
            default_family: Vec::new(),
            families: HashMap::new(),
            glyphs: HashMap::new(),
            advances: HashMap::new(),
        };
        let (regular, bold) = Self::system_fonts();
        let id = fs.add_face(regular, 400, false);
        fs.default_family.push(id);
        if let Some(b) = bold {
            let id = fs.add_face(b, 700, false);
            fs.default_family.push(id);
        }
        if let Some(i) = ITALIC_CANDIDATES.iter().find_map(|p| load_static_font(p)) {
            let id = fs.add_face(i, 400, true);
            fs.default_family.push(id);
        }
        fs.sync();
        fs
    }

    /// Loads fonts registered since the last sync.
    fn sync(&mut self) {
        let new: Vec<_> = {
            let all = REGISTERED.lock().unwrap_or_else(|e| e.into_inner());
            if all.len() == self.applied {
                return;
            }
            all[self.applied..].to_vec()
        };
        self.applied += new.len();
        for (family, bytes, weight, italic) in new {
            self.register(&family, &bytes, weight, italic);
        }
    }

    fn system_fonts() -> (LoadedFont, Option<LoadedFont>) {
        // 1. Explicit override.
        if let Ok(path) = std::env::var("CRUST_FONT") {
            if let Some(regular) = load_font(&path) {
                let bold = std::env::var("CRUST_FONT_BOLD").ok().and_then(|p| load_font(&p));
                return (regular, bold);
            }
            eprintln!("crust: could not load CRUST_FONT={path}, falling back to system fonts");
        }
        // 2. Well-known system fonts.
        for (regular, bold) in FONT_CANDIDATES {
            if let Some(font) = load_font(regular) {
                let bold = std::iter::once(*bold).chain(BOLD_FALLBACKS.iter().copied()).find_map(load_static_font);
                return (font, bold);
            }
        }
        panic!("crust: no usable font found. Set the CRUST_FONT environment variable to the path of a .ttf file.");
    }

    fn add_face(&mut self, loaded: LoadedFont, weight: u16, italic: bool) -> usize {
        self.faces.push(Face { font: loaded.font, bytes: loaded.bytes, weight, italic });
        self.faces.len() - 1
    }

    /// The font file behind a face, for renderers that rasterize outlines.
    fn font_data(&self, face: usize) -> Option<std::sync::Arc<[u8]>> {
        self.faces.get(face).map(|f| f.bytes.clone())
    }

    /// The glyph a character maps to in a face (0 when it is missing).
    fn glyph_index(&self, face: usize, c: char) -> u16 {
        self.faces.get(face).map(|f| f.font.lookup_glyph_index(c)).unwrap_or(0)
    }

    fn register(&mut self, family: &str, bytes: &[u8], weight: u16, italic: bool) -> bool {
        match parse_font(bytes) {
            Some(font) => {
                let id = self.add_face(font, weight, italic);
                self.families.entry(family.to_string()).or_default().push(id);
                true
            }
            None => {
                eprintln!("crust: could not parse a font for family '{family}'");
                false
            }
        }
    }

    /// Picks the closest face (CSS-style weight matching, italic preferred when asked).
    fn choose(&self, style: &TextStyle) -> FaceChoice {
        let family = style
            .font_family
            .and_then(|f| self.families.get(f.name()))
            .filter(|faces| !faces.is_empty())
            .unwrap_or(&self.default_family);
        let want_weight = style.weight().0 as i32;
        let want_italic = style.italic();
        let best = *family
            .iter()
            .min_by_key(|&&id| {
                let face = &self.faces[id];
                let italic_penalty = if face.italic == want_italic { 0 } else { 10_000 };
                italic_penalty + (face.weight as i32 - want_weight).abs()
            })
            .expect("font family has faces");
        let face = &self.faces[best];
        FaceChoice {
            face: best,
            fake_bold: want_weight >= 600 && face.weight < 600,
            fake_italic: want_italic && !face.italic,
        }
    }

    fn key(face: usize, c: char, px: f32) -> GlyphKey {
        (face, c, (px * 4.0).round() as u32)
    }

    fn advance(&mut self, face: usize, c: char, px: f32) -> f32 {
        let key = Self::key(face, c, px);
        if let Some(a) = self.advances.get(&key) {
            return *a;
        }
        let a = self.faces[face].font.metrics(c, key.2 as f32 / 4.0).advance_width;
        self.advances.insert(key, a);
        a
    }

    fn glyph(&mut self, face: usize, c: char, px: f32) -> Rc<Glyph> {
        let key = Self::key(face, c, px);
        if let Some(g) = self.glyphs.get(&key) {
            return g.clone();
        }
        let (metrics, bitmap) = self.faces[face].font.rasterize(c, key.2 as f32 / 4.0);
        let g = Rc::new(Glyph { metrics, bitmap });
        self.glyphs.insert(key, g.clone());
        g
    }

    /// (ascent, natural line height) in pixels for the given font size.
    fn line_metrics(&self, face: usize, px: f32) -> (f32, f32) {
        match self.faces[face].font.horizontal_line_metrics(px) {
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
        let fs = slot.get_or_insert_with(FontSystem::load);
        fs.sync();
        f(fs)
    })
}

/// Registers one font file under a family name. `weight` is 100–900.
///
/// Fonts declared in `pubspec.yaml` under `crust: fonts:` are registered
/// automatically by `#[crust::main]`.
pub fn register_font(family: &str, bytes: &[u8], weight: u16, italic: bool) {
    REGISTERED.lock().unwrap_or_else(|e| e.into_inner()).push((family.to_string(), bytes.into(), weight, italic));
    crate::framework::mark_needs_build();
}

/// Whether a family has been registered.
pub fn has_font_family(family: &str) -> bool {
    REGISTERED.lock().unwrap_or_else(|e| e.into_inner()).iter().any(|p| p.0 == family)
}

/// Loads fonts at runtime, like Flutter's `FontLoader`:
///
/// ```ignore
/// FontLoader::new("Lobster").add_font(RootBundle::load("fonts/Lobster.ttf")?).load();
/// ```
pub struct FontLoader {
    family: String,
    fonts: Vec<(Vec<u8>, u16, bool)>,
}

impl FontLoader {
    pub fn new(family: impl Into<String>) -> Self {
        FontLoader { family: family.into(), fonts: Vec::new() }
    }

    /// Adds a regular (400, upright) face.
    pub fn add_font(self, bytes: impl Into<Vec<u8>>) -> Self {
        self.add_face(bytes, 400, false)
    }

    pub fn add_face(mut self, bytes: impl Into<Vec<u8>>, weight: u16, italic: bool) -> Self {
        self.fonts.push((bytes.into(), weight, italic));
        self
    }

    pub fn load(self) {
        for (bytes, weight, italic) in self.fonts {
            register_font(&self.family, &bytes, weight, italic);
        }
    }
}

pub(crate) fn choose_face(style: &TextStyle) -> FaceChoice {
    with_fonts(|fs| fs.choose(style))
}

pub(crate) fn glyph(face: usize, c: char, px: f32) -> Rc<Glyph> {
    with_fonts(|fs| fs.glyph(face, c, px))
}

/// The advance width of `c` in logical pixels.
#[cfg_attr(not(feature = "gpu"), allow(dead_code))]
pub(crate) fn advance(face: usize, c: char, px: f32) -> f32 {
    with_fonts(|fs| fs.advance(face, c, px))
}

/// The font file behind a face, used by the GPU backend.
#[cfg_attr(not(feature = "gpu"), allow(dead_code))]
pub(crate) fn font_data(face: usize) -> Option<std::sync::Arc<[u8]>> {
    with_fonts(|fs| fs.font_data(face))
}

/// The glyph id of `c` in `face`, used by the GPU backend.
#[cfg_attr(not(feature = "gpu"), allow(dead_code))]
pub(crate) fn glyph_index(face: usize, c: char) -> u16 {
    with_fonts(|fs| fs.glyph_index(face, c))
}

/// Extra horizontal advance added after `c` by letter and word spacing.
pub(crate) fn spacing_after(c: char, style: &TextStyle) -> f32 {
    let mut s = style.letter_spacing.unwrap_or(0.0);
    if c == ' ' {
        s += style.word_spacing.unwrap_or(0.0);
    }
    s
}

/// Width in logical pixels of a single run of text (no wrapping).
pub fn measure_text(text: &str, style: &TextStyle) -> f32 {
    let px = style.resolved_size();
    let choice = choose_face(style);
    let extra = if choice.fake_bold { (px / 20.0).round().max(1.0) * 0.5 } else { 0.0 };
    with_fonts(|fs| text.chars().map(|c| fs.advance(choice.face, c, px) + spacing_after(c, style) + extra).sum())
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
        Self::with_overflow(text, style, max_width, max_lines, TextOverflow::Ellipsis)
    }

    pub fn with_overflow(
        text: &str,
        style: &TextStyle,
        max_width: f32,
        max_lines: Option<usize>,
        overflow: TextOverflow,
    ) -> TextLayout {
        let px = style.resolved_size();
        let face = choose_face(style).face;
        let (ascent, natural) = with_fonts(|fs| fs.line_metrics(face, px));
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
        let truncated = match max_lines {
            Some(max) if lines.len() > max => {
                lines.truncate(max.max(1));
                true
            }
            _ => false,
        };
        if overflow == TextOverflow::Ellipsis && max_width.is_finite() {
            if let Some(last) = lines.last_mut() {
                if truncated || last.width > max_width {
                    ellipsize(last, style, max_width);
                }
            }
        }
        let width = lines.iter().fold(0.0f32, |w, l| w.max(l.width)).ceil();
        let height = (lines.len() as f32 * line_height).ceil();
        TextLayout { lines, size: Size::new(width, height), line_height, baseline, style: *style }
    }
}

fn ellipsize(line: &mut TextLine, style: &TextStyle, max_width: f32) {
    let mut t = line.text.trim_end().to_string();
    t.push('…');
    while t.chars().count() > 1 && measure_text(&t, style) > max_width {
        t.pop();
        t.pop();
        t.push('…');
    }
    line.width = measure_text(&t, style);
    line.text = t;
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
