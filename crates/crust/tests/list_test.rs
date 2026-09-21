//! The virtualized `ListView`: only visible items are built, scrolling reaches
//! the end of very long lists, and taps land on the right row.

use std::cell::RefCell;
use std::rc::Rc;

use crust::geometry::Offset;
use crust::material::*;
use crust::testing::WidgetTester;

/// Records which item indices the list asked for.
type Built = Rc<RefCell<Vec<usize>>>;

struct ListApp {
    count: usize,
    built: Built,
}

impl StatelessWidget for ListApp {
    fn build(&self, _context: &mut BuildContext) -> Widget {
        let built = self.built.clone();
        MaterialApp::new()
            .home(Scaffold::new().body(ListView::builder(self.count, move |_cx, i| {
                built.borrow_mut().push(i);
                SizedBox::new().height(50.0).width(200.0).child(Text::new(format!("item {i}")))
            })))
            .into_widget()
    }
}

#[test]
fn only_the_visible_window_of_a_huge_list_is_built() {
    let built: Built = Rc::new(RefCell::new(Vec::new()));
    let _tester = WidgetTester::new(ListApp { count: 1_000_000, built: built.clone() });

    let mut indices = built.borrow().clone();
    indices.sort_unstable();
    indices.dedup();

    // 760px of screen at 50px an item is ~16 rows, plus the 250px cache either
    // side. Nowhere near a million.
    assert!(!indices.is_empty(), "nothing was built");
    assert!(indices.len() < 60, "built {} distinct items for one screen", indices.len());
    assert!(indices.iter().all(|i| *i < 100), "built far-away items: {indices:?}");
}

#[test]
fn the_first_items_are_visible_and_the_rest_are_not() {
    let built: Built = Rc::new(RefCell::new(Vec::new()));
    let mut tester = WidgetTester::new(ListApp { count: 10_000, built });
    tester.pump();
    assert!(tester.has_text("item 0"));
    assert!(tester.has_text("item 3"));
    assert!(!tester.has_text("item 500"), "far-away items should not be painted");
}

#[test]
fn scrolling_moves_the_window_to_later_items() {
    let built: Built = Rc::new(RefCell::new(Vec::new()));
    let mut tester = WidgetTester::new(ListApp { count: 10_000, built: built.clone() });
    tester.pump();

    // 200 items down at 50px each.
    tester.scroll_at(Offset::new(100.0, 300.0), 200.0 * 50.0);
    assert!(tester.has_text("item 200"), "visible: {:?}", tester.texts());
    assert!(!tester.has_text("item 0"));

    built.borrow_mut().clear();
    tester.pump();
    let indices = built.borrow().clone();
    assert!(indices.iter().all(|i| (150..260).contains(i)), "window did not move: {indices:?}");
}

#[test]
fn scrolling_stops_at_the_end_of_the_list() {
    let built: Built = Rc::new(RefCell::new(Vec::new()));
    let mut tester = WidgetTester::new(ListApp { count: 40, built });
    tester.pump();
    // Far past the end of a 40 x 50px = 2000px list.
    tester.scroll_at(Offset::new(100.0, 300.0), 100_000.0);
    tester.pump();
    assert!(tester.has_text("item 39"), "the last item should be reachable: {:?}", tester.texts());
    assert!(!tester.has_text("item 0"), "scrolled past the start");
}

#[test]
fn a_fixed_item_extent_gives_an_exact_scroll_range() {
    struct FixedApp;
    impl StatelessWidget for FixedApp {
        fn build(&self, _context: &mut BuildContext) -> Widget {
            MaterialApp::new()
                .home(Scaffold::new().body(
                    ListView::builder(1_000_000, |_cx, i| {
                        SizedBox::new().height(40.0).child(Text::new(format!("row {i}")))
                    })
                    .item_extent(40.0),
                ))
                .into_widget()
        }
    }

    let mut tester = WidgetTester::new(FixedApp);
    tester.pump();
    assert!(tester.has_text("row 0"));
    // 40px items: jumping 400_000px lands exactly on row 10_000.
    tester.scroll_at(Offset::new(100.0, 300.0), 400_000.0);
    assert!(tester.has_text("row 10000"), "visible: {:?}", tester.texts());
}

#[test]
fn tapping_a_row_hits_the_row_that_was_tapped() {
    let tapped: Rc<RefCell<Option<usize>>> = Rc::new(RefCell::new(None));

    struct TapApp {
        tapped: Rc<RefCell<Option<usize>>>,
    }
    impl StatelessWidget for TapApp {
        fn build(&self, _context: &mut BuildContext) -> Widget {
            let tapped = self.tapped.clone();
            MaterialApp::new()
                .home(Scaffold::new().body(ListView::builder(1000, move |_cx, i| {
                    let tapped = tapped.clone();
                    GestureDetector::new(SizedBox::new().height(50.0).width(300.0).child(Text::new(format!("row {i}"))))
                        .on_tap(move || *tapped.borrow_mut() = Some(i))
                })))
                .into_widget()
        }
    }

    let mut tester = WidgetTester::new(TapApp { tapped: tapped.clone() });
    tester.pump();
    tester.tap_text("row 2");
    assert_eq!(*tapped.borrow(), Some(2));

    tester.scroll_at(Offset::new(100.0, 300.0), 100.0 * 50.0);
    tester.tap_text("row 103");
    assert_eq!(*tapped.borrow(), Some(103), "tapping after scrolling hit the wrong row");
}

#[test]
fn a_fixed_children_list_still_works() {
    struct FixedChildren;
    impl StatelessWidget for FixedChildren {
        fn build(&self, _context: &mut BuildContext) -> Widget {
            MaterialApp::new()
                .home(Scaffold::new().body(ListView::new(children![
                    Text::new("alpha"),
                    Text::new("beta"),
                    Text::new("gamma"),
                ])))
                .into_widget()
        }
    }

    let mut tester = WidgetTester::new(FixedChildren);
    tester.pump();
    assert!(tester.has_text("alpha"));
    assert!(tester.has_text("gamma"));
}

#[test]
fn an_empty_list_paints_nothing_and_does_not_panic() {
    struct EmptyApp;
    impl StatelessWidget for EmptyApp {
        fn build(&self, _context: &mut BuildContext) -> Widget {
            MaterialApp::new()
                .home(Scaffold::new().body(ListView::builder(0, |_cx, i: usize| Text::new(format!("{i}")))))
                .into_widget()
        }
    }

    let mut tester = WidgetTester::new(EmptyApp);
    tester.pump();
    tester.scroll_at(Offset::new(100.0, 300.0), 500.0);
    assert!(tester.texts().is_empty(), "an empty list painted {:?}", tester.texts());
}
