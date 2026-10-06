//! Code samples, syntax-highlighted.
//!
//! The colours are Xcode's, which is what swift.org sets its samples in — the
//! magenta keywords and red strings are a large part of why that site reads
//! the way it does.
//!
//! Crust has no rich text yet: a styled run inside a paragraph is a separate
//! `Text` widget. So a line of code is a `Row` of them, one per token. That
//! works here precisely because the font is monospace — every token is as wide
//! as its characters, so the columns still line up.

use crust::widgets::*;

use super::theme::{Palette, Type};

/// What a token is, which is all the highlighter needs to decide a colour.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Plain,
    Keyword,
    Str,
    Number,
    Comment,
    /// A capitalised identifier: `Column`, `TextStyle`.
    Type,
    /// `children!`, `println!`.
    Macro,
    /// `#[crust::main]`.
    Attribute,
}

/// The words Rust reserves, plus the few that are not keywords but read like
/// them (`true`, `false`, `Self`).
const KEYWORDS: &[&str] = &[
    "as", "async", "await", "break", "const", "continue", "crate", "dyn", "else", "enum", "extern", "false", "fn",
    "for", "if", "impl", "in", "let", "loop", "match", "mod", "move", "mut", "pub", "ref", "return", "self", "Self",
    "static", "struct", "trait", "true", "type", "unsafe", "use", "where", "while",
];

/// Splits one line into coloured pieces.
///
/// This is a highlighter for a web page, not a parser: it never has to be
/// right about code that does not compile, and getting a token wrong costs a
/// colour rather than a build. What it does have to do is never lose a
/// character, because the result is what the reader copies.
pub fn tokenize(line: &str) -> Vec<(String, Kind)> {
    let chars: Vec<char> = line.chars().collect();
    let mut out: Vec<(String, Kind)> = Vec::new();
    let mut i = 0;

    while i < chars.len() {
        let c = chars[i];

        // A comment runs to the end of the line, so nothing after it matters.
        if c == '/' && chars.get(i + 1) == Some(&'/') {
            out.push((chars[i..].iter().collect(), Kind::Comment));
            break;
        }

        // A string, with escapes, up to the closing quote or the line's end.
        if c == '"' {
            let start = i;
            i += 1;
            while i < chars.len() {
                if chars[i] == '\\' {
                    i += 2;
                    continue;
                }
                if chars[i] == '"' {
                    i += 1;
                    break;
                }
                i += 1;
            }
            out.push((chars[start..i.min(chars.len())].iter().collect(), Kind::Str));
            continue;
        }

        // An attribute, `#[...]`, taken whole.
        if c == '#' && chars.get(i + 1) == Some(&'[') {
            let start = i;
            while i < chars.len() && chars[i] != ']' {
                i += 1;
            }
            i = (i + 1).min(chars.len());
            out.push((chars[start..i].iter().collect(), Kind::Attribute));
            continue;
        }

        if c.is_ascii_digit() {
            let start = i;
            while i < chars.len() && (chars[i].is_ascii_alphanumeric() || chars[i] == '.' || chars[i] == '_') {
                // `1..3` is a range, not a float: stop before the second dot.
                if chars[i] == '.' && chars.get(i + 1) == Some(&'.') {
                    break;
                }
                i += 1;
            }
            out.push((chars[start..i].iter().collect(), Kind::Number));
            continue;
        }

        if c.is_alphabetic() || c == '_' {
            let start = i;
            while i < chars.len() && (chars[i].is_alphanumeric() || chars[i] == '_') {
                i += 1;
            }
            let word: String = chars[start..i].iter().collect();
            // `children!` is one token including the bang, so the macro reads
            // as a unit rather than a name with punctuation after it.
            let kind = if chars.get(i) == Some(&'!') {
                i += 1;
                Kind::Macro
            } else if KEYWORDS.contains(&word.as_str()) {
                Kind::Keyword
            } else if word.chars().next().is_some_and(|c| c.is_uppercase()) {
                Kind::Type
            } else {
                Kind::Plain
            };
            let text: String = chars[start..i].iter().collect();
            out.push((text, kind));
            continue;
        }

        // Everything else — punctuation, spaces — one run at a time, so a line
        // of code is not one widget per character.
        let start = i;
        while i < chars.len() {
            let c = chars[i];
            if c.is_alphanumeric() || c == '_' || c == '"' || (c == '/' && chars.get(i + 1) == Some(&'/')) {
                break;
            }
            if c == '#' && chars.get(i + 1) == Some(&'[') {
                break;
            }
            i += 1;
        }
        out.push((chars[start..i].iter().collect(), Kind::Plain));
    }
    out
}

impl Kind {
    /// Xcode's colours, which is what swift.org sets its samples in.
    fn color(self, palette: &Palette) -> Color {
        if palette.dark {
            match self {
                Kind::Plain => Color(0xFFFFFFFF),
                Kind::Keyword => Color(0xFFFF79B3),
                Kind::Str => Color(0xFFFF8170),
                Kind::Number => Color(0xFFD9C97C),
                Kind::Comment => Color(0xFF7F8C98),
                Kind::Type => Color(0xFF4EB0CC),
                Kind::Macro => Color(0xFFFF79B3),
                Kind::Attribute => Color(0xFFCC9768),
            }
        } else {
            match self {
                Kind::Plain => Color(0xFF1A1A1A),
                Kind::Keyword => Color(0xFFAD3DA4),
                Kind::Str => Color(0xFFD12F1B),
                Kind::Number => Color(0xFF272AD8),
                Kind::Comment => Color(0xFF707F8C),
                Kind::Type => Color(0xFF047CB0),
                Kind::Macro => Color(0xFFAD3DA4),
                Kind::Attribute => Color(0xFF947100),
            }
        }
    }
}

/// One line, as a row of coloured pieces.
fn line(source: &str, palette: &Palette) -> Widget {
    // An empty line still has to take a line's height, or a blank line in a
    // sample collapses and the code closes up.
    if source.trim().is_empty() {
        return SizedBox::new().height(Type::CODE * 1.65).into_widget();
    }
    let spans: Vec<Widget> = tokenize(source)
        .into_iter()
        .map(|(text, kind)| {
            Text::new(text).style(palette.mono(Type::CODE).color(kind.color(palette))).into_widget()
        })
        .collect();
    Row::new(spans).main_axis_size(MainAxisSize::Min).cross_axis_alignment(CrossAxisAlignment::Start).into_widget()
}

/// A block of Rust, in a bordered card like the ones on swift.org.
pub fn block(source: &str, palette: &Palette) -> Widget {
    let lines: Vec<Widget> = source.lines().map(|l| line(l, palette)).collect();
    Container::new()
        .padding(EdgeInsets::symmetric(18.0, 20.0))
        .decoration(
            BoxDecoration::new()
                .color(palette.code_background)
                .border(Border::all(palette.border, 1.0))
                .border_radius(BorderRadius::circular(12.0)),
        )
        .child(
            SingleChildScrollView::new(
                Column::new(lines).cross_axis_alignment(CrossAxisAlignment::Start).main_axis_size(MainAxisSize::Min),
            )
            // A sample that is wider than the column scrolls sideways rather
            // than wrapping: wrapped code is unreadable and uncopyable.
            .scroll_direction(Axis::Horizontal),
        )
        .into_widget()
}

/// A shell command, set apart the way a terminal sets it. Not highlighted —
/// there is nothing to highlight, and a prompt coloured like Rust would be a
/// lie about what it is.
pub fn command(text: &str, palette: &Palette) -> Widget {
    let lines: Vec<Widget> = text
        .lines()
        .map(|l| {
            Row::new(children![
                Text::new("$").style(palette.mono(Type::CODE).color(palette.muted)),
                SizedBox::new().width(9.0),
                Text::new(l.to_string()).style(palette.mono(Type::CODE)),
            ])
            .main_axis_size(MainAxisSize::Min)
            .into_widget()
        })
        .collect();
    Container::new()
        .padding(EdgeInsets::symmetric(14.0, 18.0))
        .decoration(
            BoxDecoration::new()
                .color(palette.code_background)
                .border(Border::all(palette.border, 1.0))
                .border_radius(BorderRadius::circular(10.0)),
        )
        .child(Column::new(lines).cross_axis_alignment(CrossAxisAlignment::Start).main_axis_size(MainAxisSize::Min))
        .into_widget()
}
