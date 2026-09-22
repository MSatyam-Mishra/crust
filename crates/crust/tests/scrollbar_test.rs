//! Driving a list by its scrollbar.

use crust::material::*;
use crust::testing::WidgetTester;

const WIDTH: f32 = 300.0;
const HEIGHT: f32 = 400.0;

fn list() -> WidgetTester {
    let mut tester = WidgetTester::with_size(
        MaterialApp::new()
            .home(ListView::builder(200, |_context, index| {
                SizedBox::new().height(40.0).child(Text::new(format!("Row {index}")))
            }))
            .into_widget(),
        Size::new(WIDTH, HEIGHT),
    );
    tester.pump();
    tester
}

/// A point on the scrollbar, which runs down the right-hand edge.
fn on_the_bar(y: f32) -> Offset {
    Offset::new(WIDTH - 4.0, y)
}

#[test]
fn dragging_the_thumb_scrolls_the_list() {
    let mut tester = list();
    assert!(tester.has_text("Row 0"));

    // Take hold of the thumb, which starts at the top, and pull it halfway
    // down the bar.
    tester.press_at(on_the_bar(10.0));
    tester.drag_to(on_the_bar(HEIGHT / 2.0));
    tester.release_at(on_the_bar(HEIGHT / 2.0));
    tester.pump();

    assert!(!tester.has_text("Row 0"), "the list scrolled away from the top: {:?}", tester.texts());
    let middle: Vec<String> = tester.texts();

    // And back up again.
    tester.press_at(on_the_bar(HEIGHT / 2.0));
    tester.drag_to(on_the_bar(0.0));
    tester.release_at(on_the_bar(0.0));
    tester.pump();
    assert!(tester.has_text("Row 0"), "dragging back reaches the top again: {:?}", tester.texts());
    assert_ne!(middle, tester.texts());
}

#[test]
fn dragging_to_the_end_reaches_the_last_row() {
    let mut tester = list();
    tester.press_at(on_the_bar(10.0));
    // Well past the end of the bar: the thumb stops, and so does the list.
    tester.drag_to(on_the_bar(HEIGHT * 4.0));
    tester.release_at(on_the_bar(HEIGHT * 4.0));
    tester.pump();
    assert!(tester.has_text("Row 199"), "the last row is on the screen: {:?}", tester.texts());
}

#[test]
fn pressing_the_track_brings_the_thumb_over() {
    let mut tester = list();
    // Nowhere near the thumb, which is at the top.
    tester.press_at(on_the_bar(HEIGHT - 20.0));
    tester.release_at(on_the_bar(HEIGHT - 20.0));
    tester.pump();
    assert!(!tester.has_text("Row 0"), "pressing near the end scrolls there: {:?}", tester.texts());
}

#[test]
fn pressing_the_bar_does_not_press_what_is_behind_it() {
    let taps = std::rc::Rc::new(std::cell::Cell::new(0));
    let counted = taps.clone();
    let mut tester = WidgetTester::with_size(
        MaterialApp::new()
            .home(ListView::builder(200, move |_context, index| {
                let counted = counted.clone();
                GestureDetector::new(SizedBox::new().height(40.0).child(Text::new(format!("Row {index}"))))
                    .on_tap(move || counted.set(counted.get() + 1))
            }))
            .into_widget(),
        Size::new(WIDTH, HEIGHT),
    );
    tester.pump();

    tester.press_at(on_the_bar(10.0));
    tester.release_at(on_the_bar(10.0));
    tester.pump();
    assert_eq!(taps.get(), 0, "the row behind the bar was not tapped");

    // A press anywhere else still reaches the row.
    tester.press_at(Offset::new(40.0, 20.0));
    tester.release_at(Offset::new(40.0, 20.0));
    tester.pump();
    assert_eq!(taps.get(), 1);
}

#[test]
fn a_list_that_fits_has_no_bar_to_press() {
    let taps = std::rc::Rc::new(std::cell::Cell::new(0));
    let counted = taps.clone();
    let mut tester = WidgetTester::with_size(
        MaterialApp::new()
            .home(ListView::builder(2, move |_context, index| {
                let counted = counted.clone();
                GestureDetector::new(SizedBox::new().height(40.0).child(Text::new(format!("Row {index}"))))
                    .on_tap(move || counted.set(counted.get() + 1))
            }))
            .into_widget(),
        Size::new(WIDTH, HEIGHT),
    );
    tester.pump();

    // With nothing to scroll there is no thumb, so the row underneath takes
    // the press as it always did.
    tester.press_at(on_the_bar(10.0));
    tester.release_at(on_the_bar(10.0));
    tester.pump();
    assert_eq!(taps.get(), 1);
}
