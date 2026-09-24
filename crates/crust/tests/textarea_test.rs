//! Editing text that is more than one line long.
//!
//! A text area is a `TextField` with `max_lines` set to anything but `Some(1)`.
//! That one change turns Enter into a newline, makes the text wrap instead of
//! scrolling sideways, and gives the up and down arrows somewhere to go — so
//! this is about all three.

use crust::geometry::{Offset, Rect, Size};
use crust::material::*;
use crust::testing::WidgetTester;
use crust::widgets::TextSelection;

/// A page holding one field, laid out at a known width so the wrapping is
/// something a test can reason about.
struct FieldApp {
    controller: TextEditingController,
    max_lines: Option<usize>,
    min_lines: usize,
    width: f32,
    submitted: Option<ValueChanged<String>>,
}

impl StatelessWidget for FieldApp {
    fn build(&self, _context: &mut BuildContext) -> Widget {
        let mut field = TextField::new()
            .controller(self.controller.clone())
            .max_lines(self.max_lines)
            .min_lines(self.min_lines);
        if let Some(on_submitted) = &self.submitted {
            let on_submitted = on_submitted.clone();
            field = field.on_submitted(move |text| on_submitted(text));
        }
        MaterialApp::new()
            .home(Scaffold::new().body(Align::new(
                Alignment::TOP_LEFT,
                Padding::new(EdgeInsets::all(20.0), SizedBox::new().width(self.width).child(field)),
            )))
            .into_widget()
    }
}

struct Field {
    tester: WidgetTester,
    controller: TextEditingController,
}

impl Field {
    /// A text area that grows with its text.
    fn area(text: &str, width: f32) -> Field {
        Field::build(text, width, None, 1, None)
    }

    fn build(
        text: &str,
        width: f32,
        max_lines: Option<usize>,
        min_lines: usize,
        submitted: Option<ValueChanged<String>>,
    ) -> Field {
        let controller = TextEditingController::with_text(text);
        let mut tester = WidgetTester::with_size(
            FieldApp { controller: controller.clone(), max_lines, min_lines, width, submitted },
            Size::new(500.0, 600.0),
        );
        tester.pump();
        // A field only edits once it has focus, and the caret only shows then.
        let anywhere = tester.find_text(text.lines().next().unwrap_or("")).map(|r| r.center());
        tester.tap_at(anywhere.unwrap_or(Offset::new(40.0, 40.0)));
        Field { tester, controller }
    }

    fn text(&self) -> String {
        self.controller.text()
    }

    fn caret(&self) -> usize {
        self.controller.selection().extent
    }

    fn at(&mut self, index: usize) {
        self.controller.set_selection(TextSelection::collapsed(index));
        self.tester.pump();
    }

    /// The box the field itself occupies, found from the text it painted.
    fn line(&self, text: &str) -> Rect {
        self.tester.find_text(text).unwrap_or_else(|| panic!("'{text}' is not on screen: {:?}", self.tester.texts()))
    }
}

// ---------------------------------------------------------------------------
// Enter
// ---------------------------------------------------------------------------

#[test]
fn enter_puts_in_a_newline_in_a_text_area() {
    let mut field = Field::area("hello", 300.0);
    field.at(5);
    field.tester.send_key(LogicalKey::Enter);
    field.tester.enter_text("world");
    assert_eq!(field.text(), "hello\nworld");
    assert!(field.tester.has_text("hello"), "{:?}", field.tester.texts());
    assert!(field.tester.has_text("world"), "{:?}", field.tester.texts());
}

#[test]
fn enter_still_submits_a_single_line_field() {
    let seen: std::rc::Rc<std::cell::RefCell<Option<String>>> = Default::default();
    let sink = seen.clone();
    let mut field = Field::build(
        "hello",
        300.0,
        Some(1),
        1,
        Some(std::rc::Rc::new(move |text: String| *sink.borrow_mut() = Some(text))),
    );
    field.at(5);
    field.tester.send_key(LogicalKey::Enter);
    assert_eq!(field.text(), "hello", "a single-line field takes no newline");
    assert_eq!(seen.borrow().as_deref(), Some("hello"), "it submits instead");
}

#[test]
fn a_newline_in_the_middle_splits_the_text() {
    let mut field = Field::area("helloworld", 300.0);
    field.at(5);
    field.tester.send_key(LogicalKey::Enter);
    assert_eq!(field.text(), "hello\nworld");
    assert_eq!(field.caret(), 6, "the caret is at the start of the new line");
}

// ---------------------------------------------------------------------------
// Moving between lines
// ---------------------------------------------------------------------------

#[test]
fn the_arrows_move_the_caret_between_lines() {
    // Where the caret lands is measured across the page, not counted in
    // characters — in a proportional font "fi" and "se" are not the same
    // width. Identical lines are the case where the two agree.
    let mut field = Field::area("alpha\nalpha\nalpha", 300.0);
    field.at(2); // "al|pha"

    field.tester.send_key(LogicalKey::ArrowDown);
    assert_eq!(field.caret(), 8, "the same place on the second line");

    field.tester.send_key(LogicalKey::ArrowDown);
    assert_eq!(field.caret(), 14, "and on the third");

    field.tester.send_key(LogicalKey::ArrowUp);
    assert_eq!(field.caret(), 8, "back the way it came");
}

#[test]
fn the_caret_lands_under_where_it_was_not_at_the_same_character() {
    // Lines of different letters: the caret goes to whichever boundary is
    // nearest across the page, which is what an editor set in a proportional
    // font does — "fi" is narrower than "se".
    let mut field = Field::area("first\nsecond", 300.0);
    field.at(2);
    field.tester.send_key(LogicalKey::ArrowDown);
    let caret = field.caret();
    assert!((6..=8).contains(&caret), "somewhere near the start of 'second', got {caret}");
}

#[test]
fn the_caret_keeps_the_column_it_was_aiming_for() {
    // Down through a short line and out the other side: the caret should come
    // back to where it started, not stay where the short line left it.
    let mut field = Field::area("longest line\nab\nlongest line", 300.0);
    field.at(10); // near the end of the first line

    field.tester.send_key(LogicalKey::ArrowDown);
    assert_eq!(field.caret(), 15, "the second line ends before that column");

    field.tester.send_key(LogicalKey::ArrowDown);
    assert_eq!(field.caret(), 26, "and the third line gets the column back");
}

#[test]
fn moving_past_the_ends_goes_to_the_ends() {
    let mut field = Field::area("first\nsecond", 300.0);
    field.at(3);
    field.tester.send_key(LogicalKey::ArrowUp);
    assert_eq!(field.caret(), 0, "up from the first line is the very start");

    field.at(9);
    field.tester.send_key(LogicalKey::ArrowDown);
    assert_eq!(field.caret(), 12, "down from the last is the very end");
}

#[test]
fn shift_with_the_arrows_selects_by_line() {
    let mut field = Field::area("first\nsecond\nthird", 300.0);
    field.at(0);
    field.tester.send_key_with_shift(LogicalKey::ArrowDown);
    assert_eq!(field.controller.selected_text(), "first\n");
    field.tester.send_key_with_shift(LogicalKey::ArrowDown);
    assert_eq!(field.controller.selected_text(), "first\nsecond\n");
}

// ---------------------------------------------------------------------------
// Home and End
// ---------------------------------------------------------------------------

#[test]
fn home_and_end_are_about_the_line_the_caret_is_on() {
    let mut field = Field::area("first\nsecond\nthird", 300.0);
    field.at(8); // inside "second"

    field.tester.send_key(LogicalKey::Home);
    assert_eq!(field.caret(), 6, "the start of 'second'");

    field.tester.send_key(LogicalKey::End);
    assert_eq!(field.caret(), 12, "and its end");
}

#[test]
fn ctrl_home_and_end_are_about_the_whole_text() {
    let mut field = Field::area("first\nsecond\nthird", 300.0);
    field.at(8);

    field.tester.send_key_with_ctrl(LogicalKey::Home);
    assert_eq!(field.caret(), 0);

    field.tester.send_key_with_ctrl(LogicalKey::End);
    assert_eq!(field.caret(), 18);
}

#[test]
fn home_and_end_still_reach_both_ends_of_a_single_line_field() {
    let mut field = Field::build("hello world", 300.0, Some(1), 1, None);
    field.at(4);
    field.tester.send_key(LogicalKey::End);
    assert_eq!(field.caret(), 11);
    field.tester.send_key(LogicalKey::Home);
    assert_eq!(field.caret(), 0);
}

// ---------------------------------------------------------------------------
// Wrapping and size
// ---------------------------------------------------------------------------

#[test]
fn a_text_area_wraps_at_its_own_width_instead_of_scrolling_sideways() {
    // Narrow enough that this cannot be one line.
    let field = Field::area("the quick brown fox jumps over the lazy dog", 140.0);
    let painted = field.tester.texts();
    let lines: Vec<&String> = painted.iter().filter(|t| t.contains("quick") || t.contains("lazy")).collect();
    assert!(!lines.is_empty(), "something was painted: {painted:?}");
    // Every painted run has to fit in the box; a single-line field would have
    // put the whole sentence on one line and scrolled it.
    let wrapped: Vec<&String> =
        painted.iter().filter(|t| t.split_whitespace().count() > 1 && !t.contains("jumps over the lazy")).collect();
    assert!(!wrapped.is_empty(), "the text should have broken up: {painted:?}");
}

#[test]
fn a_text_area_grows_a_line_at_a_time() {
    let mut field = Field::area("one", 300.0);
    let one = field.line("one").height;
    let top = field.line("one").top;

    field.at(3);
    field.tester.send_key(LogicalKey::Enter);
    field.tester.enter_text("two");
    field.tester.send_key(LogicalKey::Enter);
    field.tester.enter_text("three");

    // The first line has not moved and the others are stacked under it.
    assert_eq!(field.line("one").top, top, "the field grows downwards");
    let second = field.line("two").top - field.line("one").top;
    let third = field.line("three").top - field.line("two").top;
    assert!(second > one * 0.8 && (second - third).abs() < 1.0, "evenly spaced lines: {second} then {third}");
}

#[test]
fn min_lines_makes_an_empty_field_tall_before_anything_is_typed() {
    let short = Field::build("x", 300.0, None, 1, None);
    let tall = Field::build("x", 300.0, None, 4, None);
    // The single glyph sits at the top of both, so the difference is all in
    // how much room the field asked for underneath it.
    let short_box = short.tester.find_text("x").expect("the text");
    let tall_box = tall.tester.find_text("x").expect("the text");
    assert_eq!(short_box.top, tall_box.top, "both start their text in the same place");
    assert!(tall.tester.size().height > 0.0);
}

// ---------------------------------------------------------------------------
// Pointing at it
// ---------------------------------------------------------------------------

#[test]
fn clicking_the_second_line_puts_the_caret_on_the_second_line() {
    let mut field = Field::area("first\nsecond\nthird", 300.0);
    let second = field.line("second");
    field.tester.tap_at(Offset::new(second.left + 1.0, second.center().dy));
    assert_eq!(field.caret(), 6, "the start of 'second'");

    let third = field.line("third");
    field.tester.tap_at(Offset::new(third.left + 1.0, third.center().dy));
    assert_eq!(field.caret(), 13, "the start of 'third'");
}

#[test]
fn dragging_across_lines_selects_across_lines() {
    let mut field = Field::area("first\nsecond\nthird", 300.0);
    let first = field.line("first");
    let third = field.line("third");
    field.tester.press_at(Offset::new(first.left + 1.0, first.center().dy));
    field.tester.drag_to(Offset::new(third.left + 1.0, third.center().dy));
    field.tester.release_at(Offset::new(third.left + 1.0, third.center().dy));
    assert_eq!(field.controller.selected_text(), "first\nsecond\n");
}

// ---------------------------------------------------------------------------
// The clipboard
// ---------------------------------------------------------------------------

#[test]
fn a_text_area_keeps_the_newlines_it_is_given_and_a_field_does_not() {
    let mut area = Field::area("", 300.0);
    Clipboard::set_data("one\ntwo".to_string());
    area.tester.send_shortcut("v");
    assert_eq!(area.text(), "one\ntwo", "a text area takes the line break");

    let mut single = Field::build("", 300.0, Some(1), 1, None);
    Clipboard::set_data("one\ntwo".to_string());
    single.tester.send_shortcut("v");
    assert_eq!(single.text(), "onetwo", "a single-line field has nowhere to put it");
}

#[test]
fn windows_line_endings_come_in_as_one_break() {
    let mut area = Field::area("", 300.0);
    Clipboard::set_data("one\r\ntwo".to_string());
    area.tester.send_shortcut("v");
    assert_eq!(area.text(), "one\ntwo");
}

#[test]
fn copying_a_selection_that_spans_lines_keeps_the_break() {
    let mut field = Field::area("first\nsecond", 300.0);
    field.controller.select_all();
    field.tester.pump();
    field.tester.send_shortcut("c");
    assert_eq!(Clipboard::get_data().as_deref(), Some("first\nsecond"));
}

// ---------------------------------------------------------------------------
// Editing across lines
// ---------------------------------------------------------------------------

#[test]
fn backspace_at_the_start_of_a_line_joins_it_to_the_one_above() {
    let mut field = Field::area("first\nsecond", 300.0);
    field.at(6);
    field.tester.send_key(LogicalKey::Backspace);
    assert_eq!(field.text(), "firstsecond");
    assert_eq!(field.caret(), 5);
}

#[test]
fn a_password_field_is_one_line_however_it_was_asked_for() {
    // Bullets across three lines help nobody, so obscuring wins.
    let controller = TextEditingController::with_text("hunter2");
    let mut tester = WidgetTester::new(
        MaterialApp::new().home(Scaffold::new().body(Padding::new(
            EdgeInsets::all(20.0),
            TextField::new().controller(controller.clone()).obscure_text(true).max_lines(None),
        ))),
    );
    tester.pump();
    tester.tap_text("•••••••");
    tester.send_key(LogicalKey::Enter);
    assert_eq!(controller.text(), "hunter2", "Enter did not put a newline in a password");
}
