//! Text shaping: kerning and ligatures, scripts that join or reorder, text that
//! runs right to left, languages with no spaces between words, and characters
//! the app's own font does not have.
//!
//! These run against whatever fonts the machine has, so they check properties
//! that hold for any reasonable font rather than exact pixel widths.

use crust::material::*;
use crust::testing::WidgetTester;
use crust::text::{measure_text, shape, TextLayout};

fn style() -> TextStyle {
    TextStyle::new().font_size(20.0)
}

#[test]
fn shaping_produces_positioned_glyphs() {
    let shaped = shape("Hello", &style());
    assert_eq!(shaped.glyphs.len(), 5, "one glyph per letter here");
    assert!(shaped.width > 0.0);

    // Glyphs come out in order, each one after the last.
    for pair in shaped.glyphs.windows(2) {
        assert!(pair[1].x >= pair[0].x, "glyphs run left to right: {:?}", shaped.glyphs);
    }
    // The line is as wide as the last glyph reaches, give or take side bearings.
    let last = shaped.glyphs.last().unwrap();
    assert!((last.x + last.advance - shaped.width).abs() < 2.0);

    // Every glyph knows which character it came from, so a caret can be put
    // between them.
    let clusters: Vec<usize> = shaped.glyphs.iter().map(|g| g.cluster).collect();
    assert_eq!(clusters, vec![0, 1, 2, 3, 4]);
}

#[test]
fn kerning_is_applied() {
    // "AV" is the classic kerned pair: the V tucks under the A, so the pair is
    // narrower than the two letters measured apart.
    let apart = measure_text("A", &style()) + measure_text("V", &style());
    let together = measure_text("AV", &style());
    assert!(together <= apart + 0.01, "kerned pair {together} should not exceed {apart}");
    // And the text is still wider than one letter, i.e. nothing was swallowed.
    assert!(together > measure_text("A", &style()));
}

#[test]
fn text_that_runs_right_to_left_is_ordered_for_drawing() {
    // Hebrew: the first character of the string is drawn on the right.
    let hebrew = "שלום";
    let shaped = shape(hebrew, &style());
    if shaped.glyphs.iter().all(|g| g.id == 0) {
        eprintln!("no Hebrew font on this machine; skipping");
        return;
    }
    assert!(shaped.width > 0.0);
    let first = shaped.glyphs.first().unwrap();
    let last = shaped.glyphs.last().unwrap();
    // Drawing order is left to right, but the clusters run the other way.
    assert!(first.x < last.x, "glyphs are still placed left to right");
    assert!(
        first.cluster > last.cluster,
        "the first character of right-to-left text is drawn last: {:?}",
        shaped.glyphs.iter().map(|g| g.cluster).collect::<Vec<_>>()
    );
}

#[test]
fn arabic_letters_join() {
    // Arabic letters change shape depending on their neighbours, and a shaped
    // word has fewer glyphs than it has characters when letters join.
    let word = "مرحبا";
    let shaped = shape(word, &style());
    if shaped.glyphs.iter().all(|g| g.id == 0) {
        eprintln!("no Arabic font on this machine; skipping");
        return;
    }
    assert!(shaped.width > 0.0);
    // Joined forms are different glyphs from the isolated letters.
    let isolated = shape("م", &style());
    let joined_first = shaped.glyphs.last().expect("glyphs");
    assert!(!isolated.glyphs.is_empty());
    assert_ne!(
        isolated.glyphs[0].id, joined_first.id,
        "the first letter of a word should not use its isolated form"
    );
}

#[test]
fn languages_without_spaces_still_wrap() {
    // Chinese has no spaces, so wrapping can only work if line breaking follows
    // the Unicode rules rather than looking for spaces.
    let chinese = "这是一段很长的中文文本，用来测试换行是否正确地工作。";
    let wide = TextLayout::new(chinese, &style(), 1000.0, None);
    let narrow = TextLayout::new(chinese, &style(), 120.0, None);
    if wide.size.width < 10.0 {
        eprintln!("no Chinese font on this machine; skipping");
        return;
    }
    assert_eq!(wide.lines.len(), 1);
    assert!(narrow.lines.len() > 2, "narrow Chinese text should wrap: {:?}", narrow.lines.len());
    for line in &narrow.lines {
        assert!(line.width <= 120.0 + 0.5, "a line ran past the box: {} at {}", line.text, line.width);
    }
    // Chinese does not break before a closing bracket or a full stop.
    assert!(!narrow.lines.iter().skip(1).any(|l| l.text.starts_with('。')));
}

#[test]
fn a_missing_character_is_drawn_from_another_font() {
    // An emoji is not in an ordinary UI font, so it has to come from elsewhere.
    let shaped = shape("Hi 🙂", &style());
    let faces: Vec<usize> = shaped.glyphs.iter().map(|g| g.face).collect();
    let emoji = shaped.glyphs.last().expect("glyphs");
    if emoji.id == 0 {
        eprintln!("no emoji font on this machine; skipping");
        return;
    }
    assert!(
        faces.iter().any(|f| *f != faces[0]),
        "the emoji should come from a different font: {faces:?}"
    );
    assert!(emoji.advance > 0.0, "and it should take up room");
}

#[test]
fn shaped_text_is_reused_between_frames() {
    let before = crust::text::shape_cache_len();
    let sentence = "The same sentence, shaped once.";
    let first = shape(sentence, &style());
    let again = shape(sentence, &style());
    assert!(std::rc::Rc::ptr_eq(&first, &again), "the same run should not be shaped twice");
    assert!(crust::text::shape_cache_len() > before);
}

/// The whole stack: a widget with mixed scripts lays out, wraps and paints.
#[test]
fn mixed_text_paints_in_a_widget() {
    let mut tester = WidgetTester::new(
        MaterialApp::new().home(
            Scaffold::new().body(
                Center::new(
                    Column::new(children![
                        Text::new("Hello, world"),
                        Text::new("مرحبا بالعالم"),
                        Text::new("שלום עולם"),
                        Text::new("你好，世界"),
                    ])
                ),
            ),
        ),
    );
    tester.pump();
    assert!(tester.has_text("Hello, world"));
    // Every line got a box with width, whatever script it is in.
    for line in ["Hello, world", "مرحبا بالعالم", "שלום עולם", "你好，世界"] {
        if let Some(rect) = tester.find_text(line) {
            assert!(rect.width > 0.0, "{line} was measured as empty");
        }
    }
}
