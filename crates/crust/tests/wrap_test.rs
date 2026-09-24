//! `Wrap`: a line of children that starts a new line when the next one would
//! not fit.

use crust::geometry::{Offset, Size};
use crust::testing::WidgetTester;
use crust::widgets::*;

/// Coloured boxes are easy to find on screen and easy to size exactly.
fn block(width: f32, height: f32, color: Color) -> Widget {
    ColoredBox::new(color, SizedBox::from_size(width, height)).into_widget()
}

const RED: Color = Color(0xFFFF0000);
const GREEN: Color = Color(0xFF00FF00);
const BLUE: Color = Color(0xFF0000FF);

/// Renders `child` at the top left of a surface `width` across.
fn page(child: Widget, width: f32) -> WidgetTester {
    let mut tester = WidgetTester::with_size(
        ColoredBox::new(
            Colors::WHITE,
            Align::new(Alignment::TOP_LEFT, SizedBox::new().width(width).child(child)),
        ),
        Size::new(width.max(200.0), 400.0),
    );
    tester.pump();
    tester
}

#[test]
fn children_that_fit_stay_on_one_line() {
    let wrap = Wrap::new(children![block(40.0, 20.0, RED), block(40.0, 20.0, GREEN)]).into_widget();
    let tester = page(wrap, 200.0);
    assert_eq!(tester.pixel(Offset::new(10.0, 10.0)), RED);
    assert_eq!(tester.pixel(Offset::new(50.0, 10.0)), GREEN, "the second sits beside the first");
    assert_eq!(tester.pixel(Offset::new(10.0, 30.0)), Colors::WHITE, "and nothing is below them");
}

#[test]
fn a_child_that_does_not_fit_starts_the_next_line() {
    // Three 40-wide blocks in 100: two fit, the third goes below.
    let wrap = Wrap::new(children![
        block(40.0, 20.0, RED),
        block(40.0, 20.0, GREEN),
        block(40.0, 20.0, BLUE),
    ])
    .into_widget();
    let tester = page(wrap, 100.0);
    assert_eq!(tester.pixel(Offset::new(10.0, 10.0)), RED);
    assert_eq!(tester.pixel(Offset::new(50.0, 10.0)), GREEN);
    assert_eq!(tester.pixel(Offset::new(10.0, 30.0)), BLUE, "the third wrapped");
}

#[test]
fn spacing_goes_between_children_and_run_spacing_between_lines() {
    let wrap = Wrap::new(children![
        block(40.0, 20.0, RED),
        block(40.0, 20.0, GREEN),
        block(40.0, 20.0, BLUE),
    ])
    .spacing(10.0)
    .run_spacing(8.0)
    .into_widget();
    // 40 + 10 + 40 = 90 fits in 100; adding the third would need 140.
    let tester = page(wrap, 100.0);
    assert_eq!(tester.pixel(Offset::new(45.0, 10.0)), Colors::WHITE, "the gap between them");
    assert_eq!(tester.pixel(Offset::new(55.0, 10.0)), GREEN, "which is 10 wide");
    assert_eq!(tester.pixel(Offset::new(10.0, 24.0)), Colors::WHITE, "the gap between the lines");
    assert_eq!(tester.pixel(Offset::new(10.0, 32.0)), BLUE, "which is 8 tall");
}

#[test]
fn a_line_is_as_tall_as_its_tallest_child() {
    let wrap = Wrap::new(children![block(40.0, 40.0, RED), block(40.0, 20.0, GREEN)])
        .cross_axis_alignment(WrapCrossAlignment::Start)
        .into_widget();
    let tester = page(wrap, 200.0);
    assert_eq!(tester.pixel(Offset::new(10.0, 35.0)), RED, "the tall one reaches the bottom");
    assert_eq!(tester.pixel(Offset::new(50.0, 10.0)), GREEN, "the short one starts at the top");
    assert_eq!(tester.pixel(Offset::new(50.0, 35.0)), Colors::WHITE, "and ends before it");
}

#[test]
fn a_short_child_is_centred_in_its_line_by_default() {
    let wrap = Wrap::new(children![block(40.0, 40.0, RED), block(40.0, 20.0, GREEN)]).into_widget();
    let tester = page(wrap, 200.0);
    // 20 tall in a 40-tall line: 10 above and 10 below.
    assert_eq!(tester.pixel(Offset::new(50.0, 5.0)), Colors::WHITE);
    assert_eq!(tester.pixel(Offset::new(50.0, 20.0)), GREEN);
    assert_eq!(tester.pixel(Offset::new(50.0, 35.0)), Colors::WHITE);
}

#[test]
fn the_end_alignment_hangs_children_from_the_bottom_of_the_line() {
    let wrap = Wrap::new(children![block(40.0, 40.0, RED), block(40.0, 20.0, GREEN)])
        .cross_axis_alignment(WrapCrossAlignment::End)
        .into_widget();
    let tester = page(wrap, 200.0);
    assert_eq!(tester.pixel(Offset::new(50.0, 10.0)), Colors::WHITE);
    assert_eq!(tester.pixel(Offset::new(50.0, 35.0)), GREEN);
}

#[test]
fn a_child_wider_than_the_line_gets_one_to_itself() {
    // There is nowhere narrower to put it, so it overflows alone rather than
    // dragging its neighbour off the edge with it.
    let wrap = Wrap::new(children![block(150.0, 20.0, RED), block(40.0, 20.0, GREEN)]).into_widget();
    let tester = page(wrap, 100.0);
    assert_eq!(tester.pixel(Offset::new(10.0, 10.0)), RED);
    assert_eq!(tester.pixel(Offset::new(10.0, 30.0)), GREEN, "the next child is on its own line");
}

#[test]
fn wrapped_text_is_a_paragraph_of_separately_styled_words() {
    // What a README viewer needs: bold in the middle of a sentence, with the
    // line breaking wherever it has to.
    let bold = TextStyle::new().font_size(14.0).font_weight(FontWeight::BOLD).color(Colors::BLACK);
    let plain = TextStyle::new().font_size(14.0).color(Colors::BLACK);
    let words: Vec<Widget> = "the quick brown fox jumps over the lazy dog again and again"
        .split(' ')
        .enumerate()
        .map(|(i, word)| Text::new(word).style(if i == 2 { bold } else { plain }).into_widget())
        .collect();
    let tester = page(Wrap::new(words).spacing(4.0).run_spacing(2.0).into_widget(), 160.0);

    let first = tester.find_text("the").expect("the first word");
    let last = tester.find_text("again").expect("a word from the end");
    assert!(last.top > first.top, "the paragraph ran onto more than one line");
    assert!(tester.has_text("brown"), "including the bold one: {:?}", tester.texts());
}

#[test]
fn a_wrap_with_nothing_in_it_takes_no_height() {
    let tester = page(Wrap::new(Vec::new()).run_spacing(8.0).into_widget(), 100.0);
    assert_eq!(tester.pixel(Offset::new(10.0, 2.0)), Colors::WHITE);
}

#[test]
fn every_child_can_be_hit_where_it_was_drawn() {
    use std::cell::RefCell;
    use std::rc::Rc;
    let tapped: Rc<RefCell<Vec<usize>>> = Default::default();
    let children: Vec<Widget> = (0..3)
        .map(|i| {
            let tapped = tapped.clone();
            GestureDetector::new(block(40.0, 20.0, RED))
                .on_tap(move || tapped.borrow_mut().push(i))
                .into_widget()
        })
        .collect();
    let mut tester = page(Wrap::new(children).into_widget(), 100.0);
    // The third wrapped onto the second line; tapping it should still find it.
    tester.tap_at(Offset::new(10.0, 30.0));
    tester.tap_at(Offset::new(50.0, 10.0));
    assert_eq!(*tapped.borrow(), vec![2, 1]);
}
