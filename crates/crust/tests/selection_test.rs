//! Text selection and the clipboard, driven through the real input pipeline.
//!
//! The tester keeps the clipboard inside the process, so running these never
//! touches the clipboard of whoever runs them.

use crust::geometry::{Offset, Rect};
use crust::material::*;
use crust::testing::WidgetTester;
use crust::widgets::TextSelection;

struct FieldApp {
    controller: TextEditingController,
}

impl StatelessWidget for FieldApp {
    fn build(&self, _context: &mut BuildContext) -> Widget {
        MaterialApp::new()
            .home(Scaffold::new().body(Padding::new(
                EdgeInsets::all(20.0),
                TextField::new().controller(self.controller.clone()),
            )))
            .into_widget()
    }
}

/// A tester showing `text` in a field, plus the bounds of the painted glyphs.
/// Pointer positions are taken from those bounds: the field stretches to fill
/// the body, so the text is nowhere near the top of it.
fn field(text: &str) -> (WidgetTester, TextEditingController, Rect) {
    let controller = TextEditingController::with_text(text);
    let mut tester = WidgetTester::new(FieldApp { controller: controller.clone() });
    tester.pump();
    let rect = tester.find_text(text).unwrap_or_else(|| {
        // An empty field paints no text, so fall back to the hint's line.
        Rect::from_ltwh(36.0, 373.0, 200.0, 16.0)
    });
    (tester, controller, rect)
}

/// A point `fraction` of the way across the painted text.
fn across(rect: Rect, fraction: f32) -> Offset {
    Offset::new(rect.left + rect.width * fraction, rect.center().dy)
}

// --- Keyboard selection ---------------------------------------------------

#[test]
fn shift_arrow_extends_the_selection() {
    let (mut tester, controller, rect) = field("hello world");
    tester.tap_at(across(rect, 0.5));
    controller.set_selection(TextSelection::collapsed(0));

    tester.send_key_with_shift(LogicalKey::ArrowRight);
    tester.send_key_with_shift(LogicalKey::ArrowRight);
    tester.send_key_with_shift(LogicalKey::ArrowRight);
    assert_eq!(controller.selected_text(), "hel");
    assert_eq!(controller.selection(), TextSelection::new(0, 3));
}

#[test]
fn a_plain_arrow_collapses_a_selection_instead_of_moving_one_step() {
    let (mut tester, controller, rect) = field("hello");
    tester.tap_at(across(rect, 0.5));
    controller.set_selection(TextSelection::new(1, 4));

    tester.send_key(LogicalKey::ArrowLeft);
    assert_eq!(controller.selection(), TextSelection::collapsed(1), "left goes to the start of the selection");

    controller.set_selection(TextSelection::new(1, 4));
    tester.send_key(LogicalKey::ArrowRight);
    assert_eq!(controller.selection(), TextSelection::collapsed(4), "right goes to the end");
}

#[test]
fn shift_end_selects_to_the_end_of_the_line() {
    let (mut tester, controller, rect) = field("abcdef");
    tester.tap_at(across(rect, 0.5));
    controller.set_selection(TextSelection::collapsed(2));
    tester.send_key_with_shift(LogicalKey::End);
    assert_eq!(controller.selected_text(), "cdef");
}

#[test]
fn typing_replaces_the_selection() {
    let (mut tester, controller, rect) = field("hello world");
    tester.tap_at(across(rect, 0.5));
    controller.set_selection(TextSelection::new(0, 5));
    tester.enter_text("bye");
    assert_eq!(controller.text(), "bye world");
    assert_eq!(controller.selection(), TextSelection::collapsed(3));
}

#[test]
fn backspace_deletes_a_whole_selection_at_once() {
    let (mut tester, controller, rect) = field("hello world");
    tester.tap_at(across(rect, 0.5));
    controller.set_selection(TextSelection::new(5, 11));
    tester.send_key(LogicalKey::Backspace);
    assert_eq!(controller.text(), "hello");
}

// --- Clipboard ------------------------------------------------------------

#[test]
fn ctrl_a_selects_everything() {
    let (mut tester, controller, rect) = field("pick me all");
    tester.tap_at(across(rect, 0.5));
    tester.send_shortcut("a");
    assert_eq!(controller.selected_text(), "pick me all");
}

#[test]
fn copy_and_paste_round_trip_through_the_clipboard() {
    let (mut tester, controller, rect) = field("hello world");
    tester.tap_at(across(rect, 0.5));
    controller.set_selection(TextSelection::new(0, 5));
    tester.send_shortcut("c");
    assert_eq!(Clipboard::get_data().as_deref(), Some("hello"));

    // Paste over the rest of the text.
    controller.set_selection(TextSelection::new(6, 11));
    tester.send_shortcut("v");
    assert_eq!(controller.text(), "hello hello");
}

#[test]
fn cut_copies_and_removes() {
    let (mut tester, controller, rect) = field("cut this out");
    tester.tap_at(across(rect, 0.5));
    controller.set_selection(TextSelection::new(4, 9));
    tester.send_shortcut("x");
    assert_eq!(Clipboard::get_data().as_deref(), Some("this "));
    assert_eq!(controller.text(), "cut out");
}

#[test]
fn copying_nothing_leaves_the_clipboard_alone() {
    let (mut tester, controller, rect) = field("abc");
    Clipboard::set_data("untouched");
    tester.tap_at(across(rect, 0.5));
    controller.set_selection(TextSelection::collapsed(1));
    tester.send_shortcut("c");
    assert_eq!(Clipboard::get_data().as_deref(), Some("untouched"));
}

#[test]
fn pasting_strips_control_characters() {
    let (mut tester, controller, rect) = field("");
    Clipboard::set_data("one\ntwo");
    tester.tap_at(across(rect, 0.5));
    tester.send_shortcut("v");
    assert_eq!(controller.text(), "onetwo", "a newline must not break a single-line field");
}

// --- Pointer selection ----------------------------------------------------

#[test]
fn pressing_puts_the_caret_where_it_was_pressed() {
    let (mut tester, controller, rect) = field("hello world");
    tester.tap_at(across(rect, 0.1));
    let near_start = controller.selection().extent;
    tester.tap_at(across(rect, 0.8));
    let further_along = controller.selection().extent;
    assert!(
        further_along > near_start,
        "pressing further right should put the caret later: {near_start} then {further_along}"
    );
}

#[test]
fn dragging_across_text_selects_it() {
    let (mut tester, controller, rect) = field("hello world");
    tester.press_at(across(rect, 0.0));
    assert!(controller.selected_text().is_empty(), "a press alone selects nothing");
    tester.drag_to(across(rect, 0.5));
    tester.release_at(across(rect, 0.5));
    assert!(!controller.selected_text().is_empty(), "the drag should have selected something");
    assert!(
        "hello world".starts_with(&controller.selected_text()),
        "selected {:?}, which is not a prefix",
        controller.selected_text()
    );
}

#[test]
fn double_pressing_selects_a_word() {
    let (mut tester, controller, rect) = field("hello brave world");
    // Press inside "hello", the first of three words.
    tester.double_tap_at(across(rect, 0.08));
    assert_eq!(controller.selected_text(), "hello");
}

#[test]
fn triple_pressing_selects_everything() {
    let (mut tester, controller, rect) = field("hello brave world");
    tester.triple_tap_at(across(rect, 0.08));
    assert_eq!(controller.selected_text(), "hello brave world");
}

#[test]
fn selection_api_clamps_to_the_text() {
    let (_tester, controller, _rect) = field("abc");
    controller.set_selection(TextSelection::new(0, 99));
    assert_eq!(controller.selected_text(), "abc");
    controller.set_text("z");
    assert_eq!(controller.selection(), TextSelection::collapsed(1));
}

// --- Read-only text -------------------------------------------------------
//
// An app that draws its own pixels has nothing in the page for a browser or a
// window manager to select, so selection has to be the framework's job. These
// cover the half of it a reader uses: drag, select all, copy — and nothing
// that would change the text.

struct ReadingApp {
    controller: TextEditingController,
}

impl StatelessWidget for ReadingApp {
    fn build(&self, _context: &mut BuildContext) -> Widget {
        MaterialApp::new()
            .home(Scaffold::new().body(Padding::new(
                EdgeInsets::all(20.0),
                SelectableText::new("copy me please").controller(self.controller.clone()),
            )))
            .into_widget()
    }
}

fn reading() -> (WidgetTester, TextEditingController, Rect) {
    let controller = TextEditingController::with_text("copy me please");
    let mut tester = WidgetTester::new(ReadingApp { controller: controller.clone() });
    tester.pump();
    let rect = tester.find_text("copy me please").expect("the text is on screen");
    (tester, controller, rect)
}

#[test]
fn dragging_across_read_only_text_selects_it() {
    let (mut tester, controller, rect) = reading();
    tester.press_at(across(rect, 0.05));
    tester.drag_to(across(rect, 0.95));
    tester.release_at(across(rect, 0.95));

    let selected = controller.selected_text();
    assert!(!selected.is_empty(), "dragging selected nothing");
    assert!(
        "copy me please".contains(&selected),
        "{selected:?} is not part of what is on screen"
    );
}

#[test]
fn read_only_text_can_be_selected_and_copied() {
    let (mut tester, controller, rect) = reading();
    tester.tap_at(across(rect, 0.5));
    tester.send_shortcut("a");
    assert_eq!(controller.selected_text(), "copy me please");

    tester.send_shortcut("c");
    assert_eq!(Clipboard::get_data().as_deref(), Some("copy me please"));
}

#[test]
fn read_only_text_refuses_every_way_of_changing_it() {
    let (mut tester, controller, rect) = reading();
    tester.tap_at(across(rect, 0.5));
    tester.send_shortcut("a");

    // Typing over a selection, which in a field would replace it.
    tester.enter_text("x");
    assert_eq!(controller.text(), "copy me please", "typing changed it");

    // Deleting it.
    tester.send_key(LogicalKey::Backspace);
    tester.send_key(LogicalKey::Delete);
    assert_eq!(controller.text(), "copy me please", "a delete key changed it");

    // Cutting it, which must also leave the clipboard alone.
    Clipboard::set_data("untouched");
    tester.send_shortcut("x");
    assert_eq!(controller.text(), "copy me please", "cut changed it");
    assert_eq!(Clipboard::get_data().as_deref(), Some("untouched"), "cut wrote to the clipboard");

    // Pasting into it.
    Clipboard::set_data("nope");
    tester.send_shortcut("v");
    assert_eq!(controller.text(), "copy me please", "paste changed it");
}

#[test]
fn read_only_text_still_moves_with_the_arrow_keys() {
    // Shift + arrow is how a keyboard user selects, so it has to keep working
    // even though the caret itself is never drawn.
    let (mut tester, controller, rect) = reading();
    tester.tap_at(across(rect, 0.0));
    controller.set_selection(TextSelection::collapsed(0));

    tester.send_key_with_shift(LogicalKey::ArrowRight);
    tester.send_key_with_shift(LogicalKey::ArrowRight);
    tester.send_key_with_shift(LogicalKey::ArrowRight);
    tester.send_key_with_shift(LogicalKey::ArrowRight);
    assert_eq!(controller.selected_text(), "copy");
}
