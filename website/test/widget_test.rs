//! The site, tested the way any Crust app is: build it, pump it, read what
//! reached the screen.
//!
//! Two things shape these tests. The page is a `ListView`, so it only builds
//! what is on screen — a test for something further down renders that section
//! on its own rather than scrolling to it. And a headline wraps, so a check
//! for a sentence joins the lines back together first.

#[path = "../lib/main.rs"]
#[allow(dead_code, unused_attributes)]
mod app;

use app::code::{self, Kind};
use app::theme::Palette;
use crust::geometry::Size;
use crust::testing::WidgetTester;
use crust::widgets::*;

/// A desktop-sized window with the bundled fonts loaded, which is what the
/// real page has — `#[crust::main]` does the loading for a real run.
fn desktop() -> WidgetTester {
    app::theme::load_fonts();
    let mut tester = WidgetTester::with_size(app::Site, Size::new(1280.0, 900.0));
    tester.pump();
    tester
}

/// One section on its own, at a given width.
fn section(child: Widget, width: f32) -> WidgetTester {
    app::theme::load_fonts();
    let mut tester = WidgetTester::with_size(
        ColoredBox::new(Palette::dark().background, SingleChildScrollView::new(child)),
        Size::new(width, 1400.0),
    );
    tester.pump();
    tester
}

/// Everything on screen as one string, so a check does not depend on where a
/// line happens to break.
fn prose(tester: &WidgetTester) -> String {
    tester.texts().join(" ")
}

#[test]
fn the_page_says_what_crust_is_before_anything_else() {
    let tester = desktop();
    let said = prose(&tester);
    assert!(said.contains("Crust is a fast, portable UI framework"), "{said}");
    assert!(said.contains("One codebase. Six platforms. Its own renderer."), "{said}");
}

#[test]
fn the_first_screen_shows_how_to_start() {
    // Somebody convinced by the headline should not have to hunt for the
    // command. It is in the hero, above the fold, with the buttons.
    let tester = desktop();
    assert!(prose(&tester).contains("crust create my_app"), "{:?}", tester.texts());
    assert!(tester.has_text("Get started"));
}

#[test]
fn the_nav_goes_to_real_places() {
    let tester = desktop();
    for item in ["Docs", "Packages", "GitHub"] {
        assert!(tester.has_text(item), "{item} is missing: {:?}", tester.texts());
    }
}

#[test]
fn every_platform_the_framework_claims_is_listed() {
    let palette = Palette::dark();
    let tester = section(app::sections::platforms(&palette, 1280.0), 1280.0);
    for platform in ["Windows", "macOS", "Linux", "Android", "iOS", "Web"] {
        assert!(tester.has_text(platform), "{platform} is missing: {:?}", tester.texts());
    }
}

#[test]
fn the_install_steps_are_the_ones_that_work() {
    // These are what someone will paste. They have to match what the SDK
    // actually asks for, which is a clone and a PATH — there is no installer.
    let palette = Palette::dark();
    let tester = section(app::sections::get_started(&palette, 1280.0), 1280.0);
    let said = prose(&tester);
    assert!(said.contains("git clone https://github.com/MSatyam-Mishra/crust.git"), "{said}");
    assert!(said.contains("crust doctor"), "{said}");
}

#[test]
fn a_narrow_window_folds_to_one_column() {
    // A phone gets the cards stacked, not three squeezed side by side.
    let palette = Palette::dark();
    let wide = section(app::sections::pillars(&palette, 1280.0), 1280.0);
    let narrow = section(app::sections::pillars(&palette, 420.0), 420.0);

    let first = wide.find_text("Desktop apps").expect("the first card");
    let second = wide.find_text("Mobile apps").expect("the second card");
    assert!(second.left > first.left + 100.0, "side by side on a desktop");

    let first = narrow.find_text("Desktop apps").expect("the first card");
    let second = narrow.find_text("Mobile apps").expect("the second card");
    assert!((second.left - first.left).abs() < 2.0, "stacked on a phone");
    assert!(second.top > first.top, "and in order");
}

// ---------------------------------------------------------------------------
// The syntax highlighter
// ---------------------------------------------------------------------------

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
        let rebuilt: String = code::tokenize(line).into_iter().map(|(text, _)| text).collect();
        assert_eq!(rebuilt, line, "the tokens must put the line back together exactly");
    }
}

#[test]
fn the_pieces_of_a_line_are_coloured_as_what_they_are() {
    let tokens = code::tokenize("    let count: i32 = 1; // start");
    let kind_of = |needle: &str| tokens.iter().find(|(t, _)| t == needle).map(|(_, k)| *k);
    assert_eq!(kind_of("let"), Some(Kind::Keyword));
    assert_eq!(kind_of("count"), Some(Kind::Plain));
    assert_eq!(kind_of("1"), Some(Kind::Number));
    assert_eq!(kind_of("// start"), Some(Kind::Comment));
}

#[test]
fn a_macro_keeps_its_bang_and_a_type_is_told_from_a_name() {
    let tokens = code::tokenize("Column::new(children![Text::new(\"hi\")])");
    let seen: Vec<(&str, Kind)> = tokens.iter().map(|(t, k)| (t.as_str(), *k)).collect();
    assert!(seen.contains(&("Column", Kind::Type)), "{seen:?}");
    assert!(seen.contains(&("children!", Kind::Macro)), "the bang belongs to it: {seen:?}");
    assert!(seen.contains(&("new", Kind::Plain)), "{seen:?}");
    assert!(seen.iter().any(|(t, k)| *k == Kind::Str && t.contains("hi")), "{seen:?}");
}

#[test]
fn a_comment_swallows_what_looks_like_code_after_it() {
    let tokens = code::tokenize("let a = 1; // let b = \"2\";");
    let comments: Vec<_> = tokens.iter().filter(|(_, k)| *k == Kind::Comment).collect();
    assert_eq!(comments.len(), 1, "one comment, not a comment and some code: {tokens:?}");
    assert_eq!(comments[0].0, "// let b = \"2\";");
}

#[test]
fn an_unterminated_string_does_not_run_off_the_end() {
    // A line can be cut off mid-sample. It must still come back whole.
    let line = "let s = \"never closed";
    let rebuilt: String = code::tokenize(line).into_iter().map(|(t, _)| t).collect();
    assert_eq!(rebuilt, line);
}

// ---------------------------------------------------------------------------
// The palette
// ---------------------------------------------------------------------------

#[test]
fn the_wash_starts_and_ends_where_it_says() {
    let top = Color(0xFF000000);
    let bottom = Color(0xFFFFFFFF);
    assert_eq!(app::sections::mix(top, bottom, 0.0), top);
    assert_eq!(app::sections::mix(top, bottom, 1.0), bottom);
    // And the middle is the middle, not one end.
    let middle = app::sections::mix(top, bottom, 0.5);
    assert!((((middle.0 >> 16) & 0xFF) as i32 - 128).abs() <= 1, "{middle:?}");
}

#[test]
fn both_themes_keep_text_apart_from_the_page() {
    // A palette whose text matches its background is a blank page. Cheap to
    // check, and the kind of thing a late colour tweak causes.
    for palette in [Palette::light(), Palette::dark()] {
        let name = if palette.dark { "dark" } else { "light" };
        for (what, colour) in [("text", palette.text), ("muted", palette.muted), ("accent", palette.accent)] {
            let difference: i32 = channels(colour)
                .iter()
                .zip(channels(palette.background))
                .map(|(a, b)| (*a as i32 - b as i32).abs())
                .sum();
            assert!(difference > 90, "{what} is too close to the background in {name} mode");
        }
    }
}

fn channels(colour: Color) -> [u8; 3] {
    [((colour.0 >> 16) & 0xFF) as u8, ((colour.0 >> 8) & 0xFF) as u8, (colour.0 & 0xFF) as u8]
}

#[test]
fn a_space_between_two_tokens_survives_being_drawn() {
    // A line is one widget per token, and the gaps between tokens are tokens
    // too. The engine used to trim the whitespace off every line it laid out,
    // so a widget holding a single space drew nothing and the samples read
    // `fnmain()`. Fixed in `push_line` in crust/src/text.rs; this is the check
    // from the side that noticed.
    app::theme::load_fonts();
    let palette = Palette::dark();
    let mut tester = WidgetTester::with_size(
        ColoredBox::new(palette.background, code::block("fn main() {", &palette)),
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

#[test]
fn nothing_runs_off_the_side_of_a_phone() {
    // The whole app at phone width, not a section handed a width — the
    // difference matters, because the app has to work out its own width and
    // there is no MaterialApp here to tell it.
    app::theme::load_fonts();
    let mut tester = WidgetTester::with_size(app::Site, Size::new(420.0, 900.0));
    tester.pump();

    // Every piece of text that reached the screen, not a chosen few: an
    // overflow shows up wherever it shows up.
    let mut over: Vec<(String, f32)> = Vec::new();
    for text in tester.texts() {
        if let Some(rect) = tester.find_text(&text) {
            if rect.right() > 420.5 {
                over.push((text, rect.right()));
            }
        }
    }
    assert!(over.is_empty(), "these run past the right edge of a 420-wide screen: {over:?}");
}
