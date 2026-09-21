//! Driving a list from outside it: where it is, how far it goes, and moving it.

use std::time::Duration;

use crust::material::*;
use crust::testing::WidgetTester;

fn rows(n: usize) -> Vec<Widget> {
    (0..n)
        .map(|i| ListTile::new().title(Text::new(format!("Row {i}"))).into_widget())
        .collect()
}

struct Feed {
    controller: ScrollController,
}

impl StatelessWidget for Feed {
    fn build(&self, _context: &mut BuildContext) -> Widget {
        Scaffold::new().body(ListView::new(rows(200)).controller(self.controller.clone())).into_widget()
    }
}

#[test]
fn a_controller_says_where_the_list_is_and_how_far_it_goes() {
    let controller = ScrollController::new();
    assert!(!controller.has_clients(), "nothing is using it yet");

    let mut tester = WidgetTester::new(MaterialApp::new().home(Feed { controller: controller.clone() }));
    tester.pump();
    assert!(controller.has_clients());
    assert_eq!(controller.offset(), 0.0);
    assert!(controller.max_scroll_extent() > 0.0, "200 rows do not fit on a screen");
    assert!(controller.viewport_extent() > 0.0);
    assert!(tester.has_text("Row 0"));
}

#[test]
fn jumping_moves_the_list() {
    let controller = ScrollController::new();
    let mut tester = WidgetTester::new(MaterialApp::new().home(Feed { controller: controller.clone() }));
    tester.pump();

    controller.jump_to(1000.0);
    tester.pump();
    assert_eq!(controller.offset(), 1000.0);
    assert!(!tester.has_text("Row 0"), "the top has scrolled away: {:?}", tester.texts());
    assert!(tester.texts().iter().any(|t| t.starts_with("Row 1")), "{:?}", tester.texts());

    // It never goes past the ends.
    controller.jump_to(-100.0);
    tester.pump();
    assert_eq!(controller.offset(), 0.0);
    controller.jump_to(f32::MAX);
    tester.pump();
    assert_eq!(controller.offset(), controller.max_scroll_extent());
    assert!(tester.has_text("Row 199"), "the end of the list: {:?}", tester.texts());
}

#[test]
fn scrolling_by_hand_is_reported_to_the_controller() {
    let controller = ScrollController::new();
    let seen = std::rc::Rc::new(std::cell::Cell::new(0));
    let counter = seen.clone();
    controller.add_listener(move || counter.set(counter.get() + 1));

    let mut tester = WidgetTester::new(MaterialApp::new().home(Feed { controller: controller.clone() }));
    tester.pump();
    tester.scroll_at(Offset::new(210.0, 400.0), 300.0);
    tester.pump();

    assert!(controller.offset() > 0.0, "the wheel moved the list");
    assert!(seen.get() > 0, "and the controller heard about it");
}

#[test]
fn animating_to_a_position_takes_the_time_it_was_given() {
    let controller = ScrollController::new();
    let mut tester = WidgetTester::new(MaterialApp::new().home(Feed { controller: controller.clone() }));
    tester.pump();

    controller.animate_to(600.0, Duration::from_millis(300), Curve::Linear);
    tester.pump_for(Duration::from_millis(150));
    let halfway = controller.offset();
    assert!(halfway > 100.0 && halfway < 500.0, "halfway there, not jumped: {halfway}");

    tester.pump_for(Duration::from_millis(200));
    assert!((controller.offset() - 600.0).abs() < 1.0, "arrived: {}", controller.offset());
}
