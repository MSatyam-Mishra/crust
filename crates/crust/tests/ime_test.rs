//! Input methods: the keyboards that compose text before it is settled — the
//! underlined letters a Japanese keyboard turns into a word, a phone keyboard's
//! autocorrect, an emoji picked from a suggestion strip.

use crust::material::*;
use crust::geometry::Offset;
use crust::testing::WidgetTester;
use crust::widgets::TextRange;

#[test]
fn composing_text_is_replaced_until_it_is_committed() {
    let controller = TextEditingController::new();

    // A Japanese keyboard, typing "nihon" one letter at a time: each step
    // replaces what was composed before, and the text is not settled yet.
    controller.set_composing_text("n", 1);
    assert_eq!(controller.text(), "n");
    controller.set_composing_text("ni", 1);
    assert_eq!(controller.text(), "ni");
    controller.set_composing_text("にほん", 1);
    assert_eq!(controller.text(), "にほん");
    assert_eq!(controller.composing(), Some(TextRange::new(0, 3)));
    assert_eq!(controller.selection().start(), 3, "the caret follows the composition");

    // Choosing the word settles it.
    controller.commit_text("日本");
    assert_eq!(controller.text(), "日本");
    assert_eq!(controller.composing(), None);
    assert_eq!(controller.selection().start(), 2);

    // What comes next is inserted after it, not over it.
    controller.commit_text("語");
    assert_eq!(controller.text(), "日本語");
}

#[test]
fn composing_starts_from_the_caret_and_keeps_the_rest() {
    let controller = TextEditingController::with_text("hello world");
    controller.set_selection(TextSelection::collapsed(5));

    controller.set_composing_text(" there", 1);
    assert_eq!(controller.text(), "hello there world");
    assert_eq!(controller.composing(), Some(TextRange::new(5, 11)));

    // A second composing update replaces only what it composed.
    controller.set_composing_text(" THERE", 1);
    assert_eq!(controller.text(), "hello THERE world");
    controller.commit_text(" there");
    assert_eq!(controller.text(), "hello there world");
    assert_eq!(controller.selection().start(), 11);
}

#[test]
fn composing_replaces_the_selection() {
    let controller = TextEditingController::with_text("hello world");
    controller.set_selection(TextSelection::new(6, 11));
    controller.set_composing_text("there", 1);
    assert_eq!(controller.text(), "hello there");
    controller.commit_text("everyone");
    assert_eq!(controller.text(), "hello everyone");
}

#[test]
fn a_keyboard_can_delete_around_the_caret() {
    let controller = TextEditingController::with_text("hello world");
    controller.set_selection(TextSelection::collapsed(5));
    // Two characters before the caret ("lo") and one after it (the space).
    controller.delete_surrounding_text(2, 1);
    assert_eq!(controller.text(), "helworld");
    assert_eq!(controller.selection().start(), 3);

    // It never reads past the ends of the text.
    controller.delete_surrounding_text(99, 99);
    assert_eq!(controller.text(), "");
}

#[test]
fn giving_up_on_a_word_leaves_the_letters() {
    let controller = TextEditingController::new();
    controller.set_composing_text("wor", 1);
    controller.end_composing();
    assert_eq!(controller.text(), "wor");
    assert_eq!(controller.composing(), None);
    // What follows is added, not substituted.
    controller.commit_text("d");
    assert_eq!(controller.text(), "word");
}

#[test]
fn typing_a_key_settles_what_was_being_composed() {
    let controller = TextEditingController::new();
    let mut tester = WidgetTester::new(
        MaterialApp::new().home(TextField::new().controller(controller.clone())),
    );
    let middle = Offset::new(tester.size().width / 2.0, tester.size().height / 2.0);
    tester.tap_at(middle);

    controller.set_composing_text("hola", 1);
    tester.pump();
    assert!(controller.composing().is_some());

    tester.enter_text("!");
    assert_eq!(controller.text(), "hola!");
    assert_eq!(controller.composing(), None, "a key press ends the composition");
}

#[test]
fn composed_text_is_shown_while_it_is_being_composed() {
    let controller = TextEditingController::new();
    let mut tester = WidgetTester::new(
        MaterialApp::new().home(TextField::new().controller(controller.clone())),
    );
    controller.set_composing_text("こんにちは", 1);
    tester.pump();
    assert!(tester.has_text("こんにちは"), "{:?}", tester.texts());

    controller.commit_text("今日は");
    tester.pump();
    assert!(tester.has_text("今日は"));
    // And a screen reader is told what is in the field, composing or not.
    let field = tester.semantics().by_role(crust::semantics::Role::TextField)[0].clone();
    assert_eq!(field.properties.value.as_deref(), Some("今日は"));
}
