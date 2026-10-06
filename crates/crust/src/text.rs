//! Text styling, fonts (system and custom families) and line layout.

use std::cell::RefCell;
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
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
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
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

    /// Uses a font family registered in `crust.yaml` (`crust: fonts:`) or with [`FontLoader`].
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

/// Where a rasterized glyph sits, in pixels, relative to the pen.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct GlyphMetrics {
    pub width: usize,
    pub height: usize,
    /// Distance from the pen to the left edge of the bitmap.
    pub xmin: i32,
    /// Distance from the baseline to the bottom edge of the bitmap.
    pub ymin: i32,
}

/// One glyph, drawn: a coverage value per pixel.
pub(crate) struct Glyph {
    pub metrics: GlyphMetrics,
    pub bitmap: Vec<u8>,
}

struct Face {
    /// The original font file, kept for the lifetime of the app: the shaper
    /// and the GPU backend both read it in place.
    bytes: std::sync::Arc<[u8]>,
    /// The shaper for this face: turns text into positioned glyphs, with the
    /// kerning, ligatures, joining and reordering the font asks for.
    ///
    /// It is also the font's outlines and metrics, since a `rustybuzz::Face`
    /// is a `ttf_parser::Face`, which reads what it is asked for and nothing
    /// else — which is why opening a font costs microseconds.
    shaper: Option<rustybuzz::Face<'static>>,
    weight: u16,
    italic: bool,
    /// Whether this font draws anything in colour (emoji), worked out once.
    /// Most do not, and then no glyph of theirs needs looking up twice.
    colored: std::cell::Cell<Option<bool>>,
}

impl Face {
    /// The font's tables, for metrics and outlines.
    fn parsed(&self) -> Option<&ttf_parser::Face<'static>> {
        self.shaper.as_ref().map(|shaper| shaper.as_ref())
    }

    /// Whether this font has any colour in it at all.
    fn colored(&self) -> bool {
        if let Some(known) = self.colored.get() {
            return known;
        }
        let tables = self.parsed().map(|face| face.tables());
        let colored = tables.is_some_and(|t| t.colr.is_some() || t.cbdt.is_some() || t.sbix.is_some() || t.svg.is_some());
        self.colored.set(Some(colored));
        colored
    }

    /// Whether this font can draw a character at all.
    fn has(&self, c: char) -> bool {
        self.parsed().and_then(|face| face.glyph_index(c)).is_some()
    }
}

/// A font file that has been read and checked.
struct LoadedFont {
    bytes: std::sync::Arc<[u8]>,
}

/// The face chosen for a style, plus what has to be synthesized.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct FaceChoice {
    pub face: usize,
    pub fake_bold: bool,
    pub fake_italic: bool,
}

/// A glyph in a face, at a size in quarter-pixels.
type GlyphKey = (usize, u16, u32);

struct FontSystem {
    /// How many entries of `REGISTERED` have been loaded.
    applied: usize,
    faces: Vec<Face>,
    /// The system font's faces.
    default_family: Vec<usize>,
    families: HashMap<String, Vec<usize>>,
    glyphs: HashMap<GlyphKey, Rc<Glyph>>,
    /// Which face was found to have a character, so the search is done once.
    fallbacks: HashMap<(usize, char), Option<usize>>,
    /// Emoji and other glyphs that are pictures rather than outlines.
    color_glyphs: HashMap<GlyphKey, Option<ColorGlyph>>,
    /// How to shape a given font, direction and script. Working this out is
    /// most of what shaping costs, and it is the same for every run.
    plans: HashMap<(usize, bool, rustybuzz::Script), Rc<rustybuzz::ShapePlan>>,
    /// System fallback fonts that have been read, whether or not anything is
    /// drawn with them yet. Each file is read at most once.
    fallback_pool: Vec<(&'static str, LoadedFont)>,
    /// How far down the list of candidate files the search has got.
    scanned_fallbacks: usize,
}

/// Fonts to look in for characters the app's own fonts do not have: emoji,
/// Chinese, Japanese, Korean, Arabic, Hebrew, Indic scripts. Tried in order,
/// and only when something is actually missing.
const FALLBACK_CANDIDATES: &[&str] = &[
    // Android
    "/system/fonts/NotoColorEmoji.ttf",
    "/system/fonts/NotoSansCJK-Regular.ttc",
    "/system/fonts/NotoSansArabic-Regular.ttf",
    "/system/fonts/NotoSansHebrew-Regular.ttf",
    "/system/fonts/NotoSansDevanagari-Regular.ttf",
    "/system/fonts/NotoSansThai-Regular.ttf",
    "/system/fonts/DroidSansFallback.ttf",
    // Windows
    "C:\\Windows\\Fonts\\seguiemj.ttf",
    "C:\\Windows\\Fonts\\msyh.ttc",
    "C:\\Windows\\Fonts\\meiryo.ttc",
    "C:\\Windows\\Fonts\\malgun.ttf",
    "C:\\Windows\\Fonts\\Nirmala.ttc",
    "C:\\Windows\\Fonts\\mangal.ttf",
    "C:\\Windows\\Fonts\\Gadugi.ttf",
    "C:\\Windows\\Fonts\\leelawui.ttf",
    "C:\\Windows\\Fonts\\tahoma.ttf",
    "C:\\Windows\\Fonts\\seguisym.ttf",
    // macOS
    "/System/Library/Fonts/Apple Color Emoji.ttc",
    "/System/Library/Fonts/PingFang.ttc",
    "/System/Library/Fonts/Hiragino Sans GB.ttc",
    "/Library/Fonts/Arial Unicode.ttf",
    "/System/Library/Fonts/Supplemental/Arial Unicode.ttf",
    // Linux
    "/usr/share/fonts/truetype/noto/NotoColorEmoji.ttf",
    "/usr/share/fonts/noto/NotoColorEmoji.ttf",
    "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
    "/usr/share/fonts/truetype/noto/NotoSansArabic-Regular.ttf",
    "/usr/share/fonts/truetype/noto/NotoSansDevanagari-Regular.ttf",
    "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
];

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
/// A variable font is only drawn at its default instance, so a "Bold" file
/// that is really variable would come out at regular weight.
fn is_variable_font(bytes: &[u8]) -> bool {
    let num_tables = bytes.get(4..6).map(|b| u16::from_be_bytes([b[0], b[1]]) as usize).unwrap_or(0);
    (0..num_tables).any(|i| bytes.get(12 + i * 16..12 + i * 16 + 4) == Some(b"fvar"))
}

/// Whether these bytes are a font this can draw with. Reading the tables is
/// lazy, so this is a check, not a parse.
fn parse_font(bytes: &[u8]) -> Option<LoadedFont> {
    ttf_parser::Face::parse(bytes, 0).ok()?;
    Some(LoadedFont { bytes: std::sync::Arc::from(bytes) })
}

/// Whether a font file has a character, without keeping it open.
fn font_has(font: &LoadedFont, c: char) -> bool {
    ttf_parser::Face::parse(&font.bytes, 0).ok().and_then(|face| face.glyph_index(c)).is_some()
}

/// Collects a glyph's outline into a path the rasterizer understands.
struct OutlineCollector {
    path: tiny_skia::PathBuilder,
}

impl ttf_parser::OutlineBuilder for OutlineCollector {
    fn move_to(&mut self, x: f32, y: f32) {
        self.path.move_to(x, y);
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.path.line_to(x, y);
    }
    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        self.path.quad_to(x1, y1, x, y);
    }
    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        self.path.cubic_to(x1, y1, x2, y2, x, y);
    }
    fn close(&mut self) {
        self.path.close();
    }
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

/// How many fonts have been registered, readable without taking the lock.
/// Every glyph drawn asks whether there is a new font, and a lock per glyph is
/// a measurable part of a frame.
static REGISTERED_COUNT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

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
            fallbacks: HashMap::new(),
            color_glyphs: HashMap::new(),
            plans: HashMap::new(),
            fallback_pool: Vec::new(),
            scanned_fallbacks: 0,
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
    ///
    /// In a browser the first registered font is already the system one, so it
    /// is not added twice.
    fn sync(&mut self) {
        if REGISTERED_COUNT.load(std::sync::atomic::Ordering::Acquire) == self.applied {
            return;
        }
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
        // A browser has no font files to read, and an iOS app may not read the
        // system's: both bring their own, declared under `crust: fonts:` in
        // crust.yaml and compiled in.
        #[cfg(any(target_family = "wasm", target_os = "ios"))]
        {
            let registered = REGISTERED.lock().unwrap_or_else(|e| e.into_inner());
            let first = registered.iter().find_map(|(_, bytes, _, _)| parse_font(bytes));
            return match first {
                Some(font) => (font, None),
                None => panic!(
                    "crust: this platform lends an app no fonts, so it brings its own. Add one to crust.yaml:\\n\\
                     \\n  crust:\\n    fonts:\\n      - family: Inter\\n        fonts:\\n          - asset: assets/fonts/Inter-Regular.ttf\\n"
                ),
            };
        }
        #[cfg(not(any(target_family = "wasm", target_os = "ios")))]
        {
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
    }

    fn add_face(&mut self, loaded: LoadedFont, weight: u16, italic: bool) -> usize {
        // The shaper borrows the font file for as long as it lives, and fonts
        // live as long as the app does, so it is given its own copy to keep.
        let owned: &'static [u8] = Box::leak(loaded.bytes.to_vec().into_boxed_slice());
        let shaper = rustybuzz::Face::from_slice(owned, 0);
        self.faces.push(Face { bytes: loaded.bytes, shaper, weight, italic, colored: std::cell::Cell::new(None) });
        self.faces.len() - 1
    }

    /// Whether a face can draw a character at all.
    fn has_glyph(&self, face: usize, c: char) -> bool {
        self.faces.get(face).is_some_and(|f| f.has(c))
    }

    /// The face to draw `c` with, starting from the one the style asked for.
    /// Anything the app's own fonts do not have — emoji, Chinese, Arabic — is
    /// looked for in the system's other fonts, once.
    fn face_for_char(&mut self, primary: usize, c: char) -> usize {
        if c == '\n' || self.faces[primary].has(c) {
            return primary;
        }
        if let Some(found) = self.fallbacks.get(&(primary, c)) {
            return found.unwrap_or(primary);
        }
        // Anything else already loaded (the app's fonts, then the system one).
        let loaded: Option<usize> = (0..self.faces.len()).find(|&id| id != primary && self.faces[id].has(c));
        let found = loaded.or_else(|| self.load_fallback_for(c));
        self.fallbacks.insert((primary, c), found);
        found.unwrap_or(primary)
    }

    /// Looks through the system's other fonts for one that has `c`.
    ///
    /// Files are read at most once each and kept aside, so a page with emoji,
    /// Chinese and Arabic on it reads each font once, and a character no font
    /// on this machine has costs one pass and never another.
    fn load_fallback_for(&mut self, c: char) -> Option<usize> {
        // Fonts already read for an earlier character.
        if let Some(index) = self.fallback_pool.iter().position(|(_, f)| font_has(f, c)) {
            let (_, font) = self.fallback_pool.remove(index);
            return Some(self.add_face(font, 400, false));
        }
        while self.scanned_fallbacks < FALLBACK_CANDIDATES.len() {
            let path = FALLBACK_CANDIDATES[self.scanned_fallbacks];
            self.scanned_fallbacks += 1;
            let Some(font) = load_font(path) else { continue };
            if font_has(&font, c) {
                return Some(self.add_face(font, 400, false));
            }
            // Not this character, but it may have the next one.
            self.fallback_pool.push((path, font));
        }
        None
    }

    /// Turns one run of text in one face into positioned glyphs, appending them
    /// to `out` and moving the pen along.
    fn shape_run(&mut self, run: Run<'_>, out: &mut Vec<ShapedGlyph>, pen: &mut f32) {
        let Run { text, face, px, rtl, start, style } = run;
        let Some(shaper) = self.faces[face].shaper.as_ref() else {
            // A font the shaper could not read: fall back to plain advances.
            for (i, c) in text.char_indices() {
                out.push(ShapedGlyph { face, id: 0, x: *pen, y: 0.0, advance: px / 2.0, cluster: start + i });
                *pen += px / 2.0 + spacing_after(c, style);
            }
            return;
        };
        let scale = px / shaper.units_per_em() as f32;
        let direction =
            if rtl { rustybuzz::Direction::RightToLeft } else { rustybuzz::Direction::LeftToRight };
        let mut buffer = rustybuzz::UnicodeBuffer::new();
        buffer.push_str(text);
        buffer.set_direction(direction);
        buffer.guess_segment_properties();
        let script = buffer.script();
        let key = (face, rtl, script);
        let plan = match self.plans.get(&key) {
            Some(plan) => plan.clone(),
            None => {
                let plan = Rc::new(rustybuzz::ShapePlan::new(shaper, direction, Some(script), None, &[]));
                self.plans.insert(key, plan.clone());
                plan
            }
        };
        let shaper = self.faces[face].shaper.as_ref().expect("checked above");
        let shaped = rustybuzz::shape_with_plan(shaper, &plan, buffer);
        let infos = shaped.glyph_infos();
        let positions = shaped.glyph_positions();
        for (info, position) in infos.iter().zip(positions) {
            let advance = position.x_advance as f32 * scale;
            let cluster = start + info.cluster as usize;
            out.push(ShapedGlyph {
                face,
                id: info.glyph_id as u16,
                x: *pen + position.x_offset as f32 * scale,
                y: -position.y_offset as f32 * scale,
                advance,
                cluster,
            });
            // Letter and word spacing are the app's, not the font's.
            let c = text[info.cluster as usize..].chars().next().unwrap_or(' ');
            *pen += advance + spacing_after(c, style);
        }
    }

    /// The font file behind a face, for renderers that rasterize outlines.
    fn font_data(&self, face: usize) -> Option<std::sync::Arc<[u8]>> {
        self.faces.get(face).map(|f| f.bytes.clone())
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

    fn key(face: usize, id: u16, px: f32) -> GlyphKey {
        (face, id, (px * 4.0).round() as u32)
    }

    fn glyph(&mut self, face: usize, id: u16, px: f32) -> Rc<Glyph> {
        let key = Self::key(face, id, px);
        if let Some(g) = self.glyphs.get(&key) {
            return g.clone();
        }
        let g = Rc::new(self.rasterize(face, id, key.2 as f32 / 4.0));
        self.glyphs.insert(key, g.clone());
        g
    }

    /// The picture for a glyph, in fonts that draw in colour (emoji). `None`
    /// for ordinary glyphs, which are outlines and are rasterized instead.
    fn color_glyph(&mut self, face: usize, id: u16, px: f32) -> Option<ColorGlyph> {
        if !self.faces.get(face)?.colored() {
            return None;
        }
        let key = Self::key(face, id, px);
        if let Some(found) = self.color_glyphs.get(&key) {
            return found.clone();
        }
        let found = self.read_color_glyph(face, id, px);
        self.color_glyphs.insert(key, found.clone());
        found
    }

    fn read_color_glyph(&self, face: usize, id: u16, px: f32) -> Option<ColorGlyph> {
        let bytes = self.faces.get(face)?.bytes.clone();
        let parsed = ttf_parser::Face::parse(&bytes, 0).ok()?;
        let glyph = ttf_parser::GlyphId(id);
        // Emoji fonts store pictures at fixed sizes; ask for the one closest to
        // the size being drawn.
        if let Some(raster) = parsed.glyph_raster_image(glyph, px.max(1.0) as u16) {
            if let Ok(image) = crate::canvas::ImageData::decode(raster.data) {
                return Some(ColorGlyph::Picture { size: image.size(), image: Rc::new(image) });
            }
        }
        // Otherwise the colour is in the outlines themselves.
        let colr = parsed.tables().colr?;
        let mut painter = LayerPainter { layers: Vec::new(), pending: None, unsupported: false };
        colr.paint(glyph, 0, &mut painter, &[], ttf_parser::RgbaColor::new(0, 0, 0, 255))?;
        if painter.layers.is_empty() || painter.unsupported {
            return None;
        }
        Some(ColorGlyph::Layers(Rc::new(painter.layers)))
    }

    /// (ascent, natural line height) in pixels for the given font size.
    fn line_metrics(&self, face: usize, px: f32) -> (f32, f32) {
        let Some(parsed) = self.faces.get(face).and_then(|f| f.parsed()) else {
            return (px * 0.8, px * 1.2);
        };
        let scale = px / parsed.units_per_em() as f32;
        let ascent = parsed.ascender() as f32 * scale;
        let descent = parsed.descender() as f32 * scale;
        let gap = parsed.line_gap() as f32 * scale;
        (ascent, ascent - descent + gap)
    }

    /// Draws one glyph at `px`: the font's outline, filled by the same
    /// rasterizer that draws everything else.
    fn rasterize(&self, face: usize, id: u16, px: f32) -> Glyph {
        let empty = Glyph { metrics: GlyphMetrics::default(), bitmap: Vec::new() };
        let Some(parsed) = self.faces.get(face).and_then(|f| f.parsed()) else { return empty };
        let mut builder = OutlineCollector { path: tiny_skia::PathBuilder::new() };
        let Some(bounds) = parsed.outline_glyph(ttf_parser::GlyphId(id), &mut builder) else { return empty };
        let Some(outline) = builder.path.finish() else { return empty };

        let scale = px / parsed.units_per_em() as f32;
        // The glyph's box in pixels, grown by one so anti-aliased edges fit.
        let left = (bounds.x_min as f32 * scale).floor() - 1.0;
        let bottom = (bounds.y_min as f32 * scale).floor() - 1.0;
        let right = (bounds.x_max as f32 * scale).ceil() + 1.0;
        let top = (bounds.y_max as f32 * scale).ceil() + 1.0;
        let width = (right - left).max(1.0) as u32;
        let height = (top - bottom).max(1.0) as u32;
        if width > 4096 || height > 4096 {
            return empty;
        }

        // Font outlines go up from the baseline; pixels go down the screen.
        let transform = tiny_skia::Transform::from_row(scale, 0.0, 0.0, -scale, -left, top);
        let Some(mut mask) = tiny_skia::Mask::new(width, height) else { return empty };
        mask.fill_path(&outline, tiny_skia::FillRule::Winding, true, transform);

        Glyph {
            metrics: GlyphMetrics {
                width: width as usize,
                height: height as usize,
                xmin: left as i32,
                ymin: bottom as i32,
            },
            bitmap: mask.data().to_vec(),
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
/// Fonts declared in `crust.yaml` under `crust: fonts:` are registered
/// automatically by `#[crust::main]`.
pub fn register_font(family: &str, bytes: &[u8], weight: u16, italic: bool) {
    {
        let mut registered = REGISTERED.lock().unwrap_or_else(|e| e.into_inner());
        registered.push((family.to_string(), bytes.into(), weight, italic));
        REGISTERED_COUNT.store(registered.len(), std::sync::atomic::Ordering::Release);
    }
    // Text already laid out may be measured differently with the new font.
    clear_layout_cache();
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

/// The rasterized bitmap of one glyph, by its number in the font.
pub(crate) fn glyph(face: usize, id: u16, px: f32) -> Rc<Glyph> {
    with_fonts(|fs| fs.glyph(face, id, px))
}

/// One glyph as it is about to be drawn: a coverage bitmap, or the colours a
/// font draws an emoji in.
pub(crate) enum DrawGlyph {
    Plain(Rc<Glyph>),
    Color(ColorGlyph),
}

/// Looks up every glyph of a run at once.
///
/// A screen of text is a few thousand glyphs, and reaching the fonts costs
/// more than drawing one does, so a run pays that once instead of per glyph.
pub(crate) fn run_glyphs(glyphs: &[ShapedGlyph], px: f32, out: &mut Vec<DrawGlyph>) {
    out.clear();
    out.reserve(glyphs.len());
    with_fonts(|fs| {
        for g in glyphs {
            match fs.color_glyph(g.face, g.id, px) {
                Some(color) => out.push(DrawGlyph::Color(color)),
                None => out.push(DrawGlyph::Plain(fs.glyph(g.face, g.id, px))),
            }
        }
    });
}

// ---------------------------------------------------------------------------
// Shaping
// ---------------------------------------------------------------------------

/// One glyph, placed. Shaping turns text into these: which glyph of which font,
/// and where it goes — which is not one glyph per character, because fonts join
/// letters, stack marks and reorder syllables.
#[derive(Clone, Copy, Debug)]
pub struct ShapedGlyph {
    /// The font this glyph belongs to. One line can use several: the app's font
    /// for its own language, another for emoji or Chinese.
    pub face: usize,
    /// The glyph's number in that font.
    pub id: u16,
    /// Where to draw it, from the start of the run.
    pub x: f32,
    pub y: f32,
    pub advance: f32,
    /// The byte in the original text this glyph came from. Several glyphs can
    /// share one (a letter and its accent), and one glyph can cover several
    /// characters (a ligature).
    pub cluster: usize,
}

/// A glyph a font draws in colour, which is how emoji work. Fonts do this in
/// one of two ways, and both are in use: Android, macOS and most Linux systems
/// store a picture per emoji, Windows stores a stack of coloured outlines.
#[derive(Clone)]
pub(crate) enum ColorGlyph {
    /// A picture (PNG) at a fixed size.
    Picture { image: Rc<crate::canvas::ImageData>, size: Size },
    /// Outlines to draw on top of each other, each in its own colour.
    Layers(Rc<Vec<(u16, crate::color::Color)>>),
}

/// Collects the coloured outlines a font stacks up to draw one emoji.
/// Everything beyond flat colours (gradients, blending, transforms) belongs to
/// a later version of the format and is ignored; the flat layers are what
/// emoji fonts in the wild use.
struct LayerPainter {
    layers: Vec<(u16, crate::color::Color)>,
    pending: Option<u16>,
    /// The font asked for something this painter cannot do — a gradient, a
    /// blend mode — so the glyph is left to be drawn as a plain outline rather
    /// than as a few of its pieces.
    unsupported: bool,
}

impl ttf_parser::colr::Painter<'_> for LayerPainter {
    fn outline_glyph(&mut self, glyph: ttf_parser::GlyphId) {
        self.pending = Some(glyph.0);
    }

    fn paint(&mut self, paint: ttf_parser::colr::Paint<'_>) {
        match (self.pending.take(), paint) {
            (Some(glyph), ttf_parser::colr::Paint::Solid(color)) => self.layers.push((
                glyph,
                crate::color::Color::from_argb(color.alpha, color.red, color.green, color.blue),
            )),
            _ => self.unsupported = true,
        }
    }

    fn push_clip(&mut self) {}
    fn push_clip_box(&mut self, _: ttf_parser::colr::ClipBox) {}
    fn pop_clip(&mut self) {}
    fn push_layer(&mut self, _: ttf_parser::colr::CompositeMode) {}
    fn pop_layer(&mut self) {}
    fn push_transform(&mut self, _: ttf_parser::Transform) {}
    fn pop_transform(&mut self) {}
}

/// A stretch of text that is shaped in one go: one font, one direction.
struct Run<'a> {
    text: &'a str,
    face: usize,
    px: f32,
    rtl: bool,
    /// Where this piece starts in the whole string, so glyphs can point back
    /// at the characters they came from.
    start: usize,
    style: &'a TextStyle,
}

/// A run of text turned into glyphs.
#[derive(Clone, Debug, Default)]
pub struct ShapedText {
    pub glyphs: Vec<ShapedGlyph>,
    pub width: f32,
}

/// Text, the parts of a style that move it, and whether it is italic.
type ShapeKey = (String, [u64; 4], bool);

thread_local! {
    static SHAPED: RefCell<HashMap<ShapeKey, Rc<ShapedText>>> = RefCell::new(HashMap::new());
}

/// How many runs of shaped text are held, for tests and the debug tools.
pub fn shape_cache_len() -> usize {
    SHAPED.with(|c| c.borrow().len())
}

fn clear_shape_cache() {
    SHAPED.with(|c| c.borrow_mut().clear());
}

/// Shapes one run of text: no wrapping, no line breaking, just the glyphs.
///
/// The result is kept, because shaping is not cheap and the same words are
/// drawn frame after frame.
pub fn shape(text: &str, style: &TextStyle) -> Rc<ShapedText> {
    let key = (text.to_string(), style_bits(style), style.italic());
    if let Some(shaped) = SHAPED.with(|c| c.borrow().get(&key).cloned()) {
        return shaped;
    }
    let shaped = Rc::new(shape_uncached(text, style));
    SHAPED.with(|c| {
        let mut cache = c.borrow_mut();
        // Shaped runs are small, but a long page of unique text should not grow
        // without end.
        if cache.len() >= LAYOUT_CACHE_CAPACITY * 4 {
            cache.clear();
        }
        cache.insert(key, shaped.clone());
    });
    shaped
}

fn shape_uncached(text: &str, style: &TextStyle) -> ShapedText {
    if text.is_empty() {
        return ShapedText::default();
    }
    let px = style.resolved_size();
    let choice = choose_face(style);
    // Synthetic bold widens every glyph, so the line is as wide as it is drawn.
    let extra = if choice.fake_bold { (px / 20.0).round().max(1.0) * 0.5 } else { 0.0 };
    let mut glyphs = Vec::new();
    let mut pen = 0.0;
    with_fonts(|fs| {
        for (range, rtl) in visual_runs(text) {
            let run = &text[range.clone()];
            // Within a run, characters that this font cannot draw are shaped
            // with a font that can.
            let mut start = 0;
            let mut current = fs.face_for_char(choice.face, run.chars().next().unwrap_or(' '));
            for (i, c) in run.char_indices() {
                // Characters that join what is around them — the zero-width
                // joiner in an emoji like 👩‍💻, a skin tone, an accent — belong
                // to the run they are in, whatever font that is. Everything
                // else goes back to the font the style asked for as soon as it
                // can draw it, so English after Chinese looks like English.
                let face = if fs.has_glyph(choice.face, c) && !joins_neighbours(c) {
                    choice.face
                } else if fs.has_glyph(current, c) {
                    current
                } else {
                    fs.face_for_char(choice.face, c)
                };
                if face != current && i > start {
                    let piece = Run { text: &run[start..i], face: current, px, rtl, start: range.start + start, style };
                    fs.shape_run(piece, &mut glyphs, &mut pen);
                    start = i;
                }
                current = face;
            }
            if start < run.len() {
                let piece = Run { text: &run[start..], face: current, px, rtl, start: range.start + start, style };
                fs.shape_run(piece, &mut glyphs, &mut pen);
            }
        }
    });
    if extra > 0.0 {
        for (i, glyph) in glyphs.iter_mut().enumerate() {
            glyph.x += extra * i as f32;
            glyph.advance += extra;
        }
        pen += extra * glyphs.len() as f32;
    }
    ShapedText { glyphs, width: pen }
}

/// Whether a character is part of whatever comes before it rather than a thing
/// of its own: joiners, variation selectors, skin tones and combining marks.
fn joins_neighbours(c: char) -> bool {
    matches!(c,
        '\u{200C}' | '\u{200D}'          // zero-width non-joiner, joiner
        | '\u{FE0E}' | '\u{FE0F}'        // text and emoji presentation
        | '\u{1F3FB}'..='\u{1F3FF}'      // skin tones
        | '\u{0300}'..='\u{036F}'        // combining marks
        | '\u{20D0}'..='\u{20FF}'        // combining marks for symbols
        | '\u{E0020}'..='\u{E007F}'      // tag characters (flags)
    )
}

/// The pieces of a line in the order they are drawn, and whether each runs
/// right to left. Plain left-to-right text is one piece, which is the usual
/// case and costs nothing.
fn visual_runs(text: &str) -> Vec<(std::ops::Range<usize>, bool)> {
    if text.is_ascii() {
        return vec![(0..text.len(), false)];
    }
    let info = unicode_bidi::BidiInfo::new(text, None);
    let Some(paragraph) = info.paragraphs.first() else {
        return vec![(0..text.len(), false)];
    };
    let (levels, ranges) = info.visual_runs(paragraph, paragraph.range.clone());
    ranges
        .into_iter()
        .map(|range| {
            let rtl = levels.get(range.start).is_some_and(|level| level.is_rtl());
            (range, rtl)
        })
        .collect()
}

/// The font file behind a face, used by the GPU backend.
#[cfg_attr(not(feature = "gpu"), allow(dead_code))]
pub(crate) fn font_data(face: usize) -> Option<std::sync::Arc<[u8]>> {
    with_fonts(|fs| fs.font_data(face))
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
    shape(text, style).width
}

// ---------------------------------------------------------------------------
// Layout
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
pub struct TextLine {
    pub text: String,
    pub width: f32,
    /// Where this line begins in the whole paragraph, counted in characters.
    ///
    /// A line's own `text` has its trailing spaces trimmed, so the lines do
    /// not add up to the original — this is what says where each one came
    /// from. An editable field needs it to put the caret on the right line.
    pub start: usize,
    /// The line turned into glyphs, ready to draw.
    pub glyphs: Rc<ShapedText>,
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

/// What a laid-out paragraph depends on. Two paragraphs with the same key have
/// the same layout, so it is worked out once and shared.
#[derive(Clone, PartialEq, Eq, Hash)]
struct LayoutKey {
    text: String,
    /// The style, as bits: `TextStyle` holds floats, which cannot be hashed.
    style: [u64; 4],
    width: u32,
    max_lines: Option<usize>,
    overflow: TextOverflow,
}

/// Laying out a paragraph means measuring every word, so it is by far the most
/// expensive part of a frame. Most paragraphs are the same from frame to frame
/// — a label that did not change, a list row that scrolled — so the result is
/// kept until the text, the style, the width or the fonts change.
struct LayoutCache {
    entries: HashMap<LayoutKey, (Rc<TextLayout>, u64)>,
    /// Bumped by every lookup, so the oldest entries can be found.
    clock: u64,
}

/// Enough paragraphs for several screens, and small: a layout is a few strings.
const LAYOUT_CACHE_CAPACITY: usize = 4096;

thread_local! {
    static LAYOUTS: RefCell<LayoutCache> = RefCell::new(LayoutCache { entries: HashMap::new(), clock: 0 });
}

/// Drops every cached layout. Called when a font is added, because the same
/// text may now be measured differently.
pub(crate) fn clear_layout_cache() {
    LAYOUTS.with(|c| c.borrow_mut().entries.clear());
    clear_shape_cache();
}

/// How many paragraphs are laid out and waiting to be reused. Mostly of
/// interest to the debug tools, and to tests that check the cache is cleared.
pub fn layout_cache_len() -> usize {
    LAYOUTS.with(|c| c.borrow().entries.len())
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
        (*Self::shared(text, style, max_width, max_lines, overflow)).clone()
    }

    /// The same as [`TextLayout::with_overflow`], but shared rather than copied.
    /// Render objects keep this, so a screen of unchanged text costs nothing to
    /// lay out again.
    pub fn shared(
        text: &str,
        style: &TextStyle,
        max_width: f32,
        max_lines: Option<usize>,
        overflow: TextOverflow,
    ) -> Rc<TextLayout> {
        let key = LayoutKey {
            text: text.to_string(),
            style: style_bits(style),
            // Widths are measured in logical pixels; a quarter of one is finer
            // than any difference a layout can show.
            width: (max_width.clamp(0.0, 1.0e6) * 4.0) as u32,
            max_lines,
            overflow,
        };
        let hit = LAYOUTS.with(|c| {
            let mut cache = c.borrow_mut();
            cache.clock += 1;
            let clock = cache.clock;
            cache.entries.get_mut(&key).map(|entry| {
                entry.1 = clock;
                entry.0.clone()
            })
        });
        if let Some(layout) = hit {
            // The cache is keyed on what moves the text, not on what colours it,
            // so a layout shared with a differently coloured paragraph is copied
            // and given the caller's own style to paint with.
            if layout.style == *style {
                return layout;
            }
            return Rc::new(TextLayout { style: *style, ..(*layout).clone() });
        }
        let layout = Rc::new(Self::measure(text, style, max_width, max_lines, overflow));
        LAYOUTS.with(|c| {
            let mut cache = c.borrow_mut();
            if cache.entries.len() >= LAYOUT_CACHE_CAPACITY {
                evict_oldest(&mut cache);
            }
            let clock = cache.clock;
            cache.entries.insert(key, (layout.clone(), clock));
        });
        layout
    }

    fn measure(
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
        let mut start = 0;
        for paragraph in text.split('\n') {
            wrap_paragraph(paragraph, style, max_width, start, &mut lines);
            // Past this paragraph, and past the newline that ended it.
            start += paragraph.chars().count() + 1;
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

/// Half the cache, oldest first, so one big screen cannot push out everything
/// that is still on another.
fn evict_oldest(cache: &mut LayoutCache) {
    let mut ages: Vec<(u64, LayoutKey)> =
        cache.entries.iter().map(|(key, (_, used))| (*used, key.clone())).collect();
    ages.sort_by_key(|(used, _)| *used);
    for (_, key) in ages.into_iter().take(LAYOUT_CACHE_CAPACITY / 2) {
        cache.entries.remove(&key);
    }
}

/// Every part of a style that changes how text is laid out, as bits that can be
/// hashed. Colours and decorations are deliberately left out: they change how
/// text looks, not where it goes, so they must not split the cache.
fn style_bits(style: &TextStyle) -> [u64; 4] {
    let f = |v: Option<f32>| v.map(|v| v.to_bits() as u64 | 1 << 32).unwrap_or(0);
    let family = match style.font_family {
        Some(family) => {
            let mut h = std::collections::hash_map::DefaultHasher::new();
            family.hash(&mut h);
            h.finish()
        }
        None => 0,
    };
    [
        f(style.font_size),
        f(style.height),
        f(style.letter_spacing) ^ (f(style.word_spacing) << 1),
        family
            ^ ((style.font_weight.map(|w| w.0 as u64 + 1).unwrap_or(0)) << 32)
            ^ ((style.font_style.map(|s| s as u64 + 1).unwrap_or(0)) << 48),
    ]
}

fn ellipsize(line: &mut TextLine, style: &TextStyle, max_width: f32) {
    let mut t = line.text.trim_end().to_string();
    t.push('…');
    while t.chars().count() > 1 && measure_text(&t, style) > max_width {
        t.pop();
        t.pop();
        t.push('…');
    }
    line.glyphs = shape(&t, style);
    line.width = line.glyphs.width;
    line.text = t;
}

/// Breaks a paragraph into lines that fit `max_width`.
///
/// Where a line may be broken is decided by the Unicode line breaking
/// algorithm, so this works for languages that do not put spaces between words
/// (Chinese, Japanese, Thai) as well as for those that do, and it never breaks
/// inside a word, after an opening bracket, or before a closing one.
/// Turns byte offsets inside one paragraph into character indexes in the whole
/// text. Lines only ever start further along than the one before, so keeping
/// the last answer makes this one walk over the paragraph rather than one per
/// line.
struct CharIndex<'a> {
    paragraph: &'a str,
    /// Where this paragraph starts in the whole text, in characters.
    base: usize,
    byte: usize,
    index: usize,
}

impl<'a> CharIndex<'a> {
    fn new(paragraph: &'a str, base: usize) -> CharIndex<'a> {
        CharIndex { paragraph, base, byte: 0, index: base }
    }

    fn at(&mut self, byte: usize) -> usize {
        if byte < self.byte {
            self.byte = 0;
            self.index = self.base;
        }
        self.index += self.paragraph[self.byte..byte].chars().count();
        self.byte = byte;
        self.index
    }
}

/// Adds one line, remembering where in the text it started.
///
/// `trim` drops the trailing spaces, which is what a line that was *broken*
/// wants: the space the break ate should not be drawn, or it pushes the text
/// away from the edge it broke at and shows up under a right or centre
/// alignment.
///
/// A line that was not broken keeps every character it was given. That matters
/// more than it sounds: `Text::new(" ")` is a space wide rather than nothing,
/// which is what lets a line of syntax-highlighted code be built out of one
/// widget per token — the gaps between them are tokens too.
fn push_line(text: &str, at: usize, style: &TextStyle, index: &mut CharIndex, out: &mut Vec<TextLine>, trim: bool) {
    let text = if trim { text.trim_end() } else { text };
    let glyphs = shape(text, style);
    out.push(TextLine { start: index.at(at), text: text.to_string(), width: glyphs.width, glyphs });
}

fn wrap_paragraph(paragraph: &str, style: &TextStyle, max_width: f32, base: usize, out: &mut Vec<TextLine>) {
    let mut index = CharIndex::new(paragraph, base);
    if !max_width.is_finite() || paragraph.is_empty() {
        push_line(paragraph, 0, style, &mut index, out, false);
        return;
    }

    let mut line_start = 0;
    let mut last_fit: Option<usize> = None;
    for (end, _) in unicode_linebreak::linebreaks(paragraph) {
        let candidate = &paragraph[line_start..end];
        if measure_text(candidate.trim_end(), style) <= max_width {
            last_fit = Some(end);
            continue;
        }
        match last_fit {
            // Break at the last opportunity that fitted.
            Some(fit) if fit > line_start => {
                push_line(&paragraph[line_start..fit], line_start, style, &mut index, out, true);
                line_start = fit;
                // The piece that did not fit may still be too wide on its own.
                if measure_text(paragraph[line_start..end].trim_end(), style) <= max_width {
                    last_fit = Some(end);
                } else {
                    line_start =
                        break_oversized(&paragraph[line_start..end], line_start, style, max_width, &mut index, out);
                    last_fit = None;
                }
            }
            // One unbreakable piece wider than the box: break between characters.
            _ => {
                line_start =
                    break_oversized(&paragraph[line_start..end], line_start, style, max_width, &mut index, out);
                last_fit = None;
            }
        }
    }
    if line_start < paragraph.len() {
        push_line(&paragraph[line_start..], line_start, style, &mut index, out, false);
    }
}

/// Breaks a piece with no break opportunity in it (a very long word, a URL)
/// between characters. Returns where the caller should carry on from.
fn break_oversized(
    piece: &str,
    offset: usize,
    style: &TextStyle,
    max_width: f32,
    index: &mut CharIndex,
    out: &mut Vec<TextLine>,
) -> usize {
    let mut start = 0;
    let mut width = 0.0;
    let mut last = 0;
    for (i, c) in piece.char_indices() {
        let cw = measure_text(c.encode_utf8(&mut [0; 4]), style);
        if width + cw > max_width && i > start {
            let text = &piece[start..i];
            let glyphs = shape(text, style);
            out.push(TextLine { start: index.at(offset + start), text: text.to_string(), width: glyphs.width, glyphs });
            start = i;
            width = 0.0;
        }
        width += cw;
        last = i + c.len_utf8();
    }
    if start < last {
        let text = &piece[start..last];
        let glyphs = shape(text, style);
        out.push(TextLine { start: index.at(offset + start), text: text.to_string(), width: glyphs.width, glyphs });
    }
    offset + piece.len()
}
