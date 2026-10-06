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

/// A block of Rust, in a bordered card like the ones on swift.org, with a
/// button that copies it.
///
/// The button exists because the text underneath cannot be selected.
/// `SelectableText` draws one string in one style, and a highlighted line is
/// one widget per token — so the two cannot be combined until the framework
/// has rich text with a selection that spans it. A copy button is what the
/// reader actually wanted anyway: nobody drags across a code sample for fun.
pub fn block(source: &str, palette: &Palette) -> Widget {
    let lines: Vec<Widget> = source.lines().map(|l| line(l, palette)).collect();
    let code = SingleChildScrollView::new(
        Column::new(lines).cross_axis_alignment(CrossAxisAlignment::Start).main_axis_size(MainAxisSize::Min),
    )
    // A sample wider than the column scrolls sideways rather than wrapping:
    // wrapped code is unreadable and uncopyable.
    .scroll_direction(Axis::Horizontal);

    Container::new()
        .decoration(
            BoxDecoration::new()
                .color(palette.code_background)
                .border(Border::all(palette.border, 1.0))
                .border_radius(BorderRadius::circular(12.0)),
        )
        .child(
            Stack::new(children![
                Padding::new(EdgeInsets::symmetric(18.0, 20.0), code),
                Positioned::new(copy_button(source, palette)).top(8.0).right(8.0),
            ])
            .fit(StackFit::Loose),
        )
        .into_widget()
}

/// Copies `text`, and says so for a moment afterwards.
pub struct CopyButton {
    text: String,
    palette: Palette,
}

pub struct CopyButtonState {
    /// Set when the text has just been copied, so the label can say so.
    copied: bool,
}

impl StatefulWidget for CopyButton {
    type State = CopyButtonState;
    fn create_state(&self) -> CopyButtonState {
        CopyButtonState { copied: false }
    }
}

impl State for CopyButtonState {
    type Widget = CopyButton;

    fn build(&self, context: &mut StateContext<'_, Self>) -> Widget {
        let widget = context.widget();
        let palette = widget.palette;
        let copied = self.copied;
        let text = widget.text.clone();

        let press = context.set_state_with(move |s, _: ()| {
            Clipboard::set_data(text.clone());
            s.copied = true;
        });

        MouseRegion::new(
            GestureDetector::new(
                AnimatedContainer::new()
                    .duration(std::time::Duration::from_millis(140))
                    .padding(EdgeInsets::symmetric(5.0, 10.0))
                    .decoration(
                        BoxDecoration::new()
                            .color(if copied { palette.accent } else { palette.border })
                            .border_radius(BorderRadius::circular(7.0)),
                    )
                    .child(Text::new(if copied { "Copied" } else { "Copy" }).style(
                        TextStyle::new()
                            .font_family("Inter")
                            .font_size(12.0)
                            .color(if copied { palette.on_accent } else { palette.muted })
                            .height(1.2),
                    )),
            )
            .on_tap(move || press(())),
        )
        .cursor(MouseCursor::Click)
        .into_widget()
    }
}

fn copy_button(text: &str, palette: &Palette) -> Widget {
    CopyButton { text: text.to_string(), palette: *palette }.into_widget()
}

/// A shell command, set apart the way a terminal sets it.
///
/// This one *is* selectable: there is nothing to highlight, so it is one
/// string in one style, which is exactly what `SelectableText` handles. Drag
/// across it, or press the button.
pub fn command(text: &str, palette: &Palette) -> Widget {
    let lines: Vec<Widget> = text
        .lines()
        .map(|l| {
            Row::new(children![
                Text::new("$").style(palette.mono(Type::CODE).color(palette.muted)),
                SizedBox::new().width(9.0),
                SelectableText::new(l.to_string())
                    .style(palette.mono(Type::CODE))
                    .selection_color(palette.accent.with_opacity(0.3))
                    .into_widget(),
            ])
            .main_axis_size(MainAxisSize::Min)
            .into_widget()
        })
        .collect();

    Container::new()
        .decoration(
            BoxDecoration::new()
                .color(palette.code_background)
                .border(Border::all(palette.border, 1.0))
                .border_radius(BorderRadius::circular(10.0)),
        )
        .child(
            Stack::new(children![
                Padding::new(
                    // Room on the right for the button, which floats over the
                    // top corner: a command block hugs its text, so without
                    // this the two sit on top of each other.
                    EdgeInsets::only().top(14.0).bottom(14.0).left(18.0).right(74.0),
                    Column::new(lines)
                        .cross_axis_alignment(CrossAxisAlignment::Start)
                        .main_axis_size(MainAxisSize::Min),
                ),
                Positioned::new(copy_button(text, palette)).top(7.0).right(7.0),
            ])
            .fit(StackFit::Loose),
        )
        .into_widget()
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::theme::Palette;
    use crust::geometry::Size;
    use crust::testing::WidgetTester;

    #[test]
    fn highlighting_never_loses_a_character() {
        // The samples are what people copy. A highlighter that drops a brace
        // hands them code that does not compile.
        let lines = [
            "fn main() {",
            "    let x = \"a string with } and // in it\";",
            "#[crust::main]",
            "    Text::new(self.count.to_string()),",
            "        .on_pressed(context.set_state(|s| s.count += 1)),",
            "// a comment with \"quotes\" and a { brace",
            "",
            "let r = 1..3;",
        ];
        for line in lines {
            let rebuilt: String = tokenize(line).into_iter().map(|(text, _)| text).collect();
            assert_eq!(rebuilt, line, "the tokens must put the line back together exactly");
        }
    }

    #[test]
    fn the_pieces_of_a_line_are_coloured_as_what_they_are() {
        let tokens = tokenize("    let count: i32 = 1; // start");
        let kind_of = |needle: &str| tokens.iter().find(|(t, _)| t == needle).map(|(_, k)| *k);
        assert_eq!(kind_of("let"), Some(Kind::Keyword));
        assert_eq!(kind_of("count"), Some(Kind::Plain));
        assert_eq!(kind_of("1"), Some(Kind::Number));
        assert_eq!(kind_of("// start"), Some(Kind::Comment));
    }

    #[test]
    fn a_macro_keeps_its_bang_and_a_type_is_told_from_a_name() {
        let tokens = tokenize("Column::new(children![Text::new(\"hi\")])");
        let seen: Vec<(&str, Kind)> = tokens.iter().map(|(t, k)| (t.as_str(), *k)).collect();
        assert!(seen.contains(&("Column", Kind::Type)), "{seen:?}");
        assert!(seen.contains(&("children!", Kind::Macro)), "the bang belongs to it: {seen:?}");
        assert!(seen.contains(&("new", Kind::Plain)), "{seen:?}");
        assert!(seen.iter().any(|(t, k)| *k == Kind::Str && t.contains("hi")), "{seen:?}");
    }

    #[test]
    fn a_comment_swallows_what_looks_like_code_after_it() {
        let tokens = tokenize("let a = 1; // let b = \"2\";");
        let comments: Vec<_> = tokens.iter().filter(|(_, k)| *k == Kind::Comment).collect();
        assert_eq!(comments.len(), 1, "one comment, not a comment and some code: {tokens:?}");
        assert_eq!(comments[0].0, "// let b = \"2\";");
    }

    #[test]
    fn an_unterminated_string_does_not_run_off_the_end() {
        // A line can be cut off mid-sample. It must still come back whole.
        let line = "let s = \"never closed";
        let rebuilt: String = tokenize(line).into_iter().map(|(t, _)| t).collect();
        assert_eq!(rebuilt, line);
    }

    #[test]
    fn a_space_between_two_tokens_survives_being_drawn() {
        // A line is one widget per token, and the gaps between tokens are
        // tokens too. The engine used to trim the whitespace off every line it
        // laid out, so a widget holding a single space drew nothing and the
        // samples read `fnmain()`. Fixed in `push_line` in crust/src/text.rs;
        // this is the check from the side that noticed.
        super::super::theme::load_fonts();
        let palette = Palette::dark();
        let mut tester = WidgetTester::with_size(
            ColoredBox::new(palette.background, block("fn main() {", &palette)),
            Size::new(600.0, 200.0),
        );
        tester.pump();

        let keyword = tester.find_text("fn").expect("the keyword");
        let name = tester.find_text("main").expect("the function name");
        assert!(
            name.left > keyword.left + keyword.width,
            "`fn` ends at {} and `main` starts at {} — they are touching",
            keyword.left + keyword.width,
            name.left
        );
    }
}
