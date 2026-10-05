//! The overlay: things drawn over the whole app, and taken away again.

use std::cell::RefCell;
use std::rc::Rc;

use crust::geometry::{Offset, Size};
use crust::material::*;
use crust::testing::WidgetTester;

/// A page that keeps whatever it put in the overlay, so a test can take it
/// away again.
struct Page {
    entry: Rc<RefCell<Option<OverlayEntry>>>,
    /// What to put in the overlay when "Open" is pressed.
    content: Rc<dyn Fn() -> Widget>,
}

impl StatelessWidget for Page {
    fn build(&self, context: &mut BuildContext) -> Widget {
        let overlay = Overlay::of(context);
        let slot = self.entry.clone();
        let content = self.content.clone();
        Scaffold::new()
            .body(Center::new(
                Column::new(children![
                    Text::new("the page"),
                    FilledButton::new(Text::new("Open")).on_pressed(move || {
                        let content = content.clone();
                        let handle = overlay.insert(move |_cx| content());
                        *slot.borrow_mut() = Some(handle);
                    }),
                ])
                .main_axis_size(MainAxisSize::Min),
            ))
            .into_widget()
    }
}

struct Harness {
    tester: WidgetTester,
    entry: Rc<RefCell<Option<OverlayEntry>>>,
}

fn harness(content: impl Fn() -> Widget + 'static) -> Harness {
    let entry: Rc<RefCell<Option<OverlayEntry>>> = Default::default();
    let page = Page { entry: entry.clone(), content: Rc::new(content) };
    let mut tester = WidgetTester::with_size(
        MaterialApp::new().home(page).into_widget(),
        Size::new(400.0, 600.0),
    );
    tester.pump();
    Harness { tester, entry }
}

/// A full-bleed red square, easy to find on screen.
fn marker() -> Widget {
    Center::new(ColoredBox::new(Color(0xFFFF0000), SizedBox::from_size(80.0, 40.0))).into_widget()
}

#[test]
fn nothing_is_over_the_app_until_something_is_put_there() {
    let mut harness = harness(marker);
    assert!(harness.tester.has_text("the page"));
    assert_ne!(harness.tester.pixel(Offset::new(200.0, 300.0)), Color(0xFFFF0000));

    harness.tester.tap_text("Open");
    assert_eq!(harness.tester.pixel(Offset::new(200.0, 300.0)), Color(0xFFFF0000), "now it is");
}

#[test]
fn an_entry_is_drawn_over_the_page_not_beside_it() {
    let mut harness = harness(|| {
        Center::new(ColoredBox::new(Color(0xFFFF0000), SizedBox::expand())).into_widget()
    });
    harness.tester.tap_text("Open");
    // It covers the whole app, including where the page's own text was.
    for at in [Offset::new(10.0, 10.0), Offset::new(200.0, 300.0), Offset::new(390.0, 590.0)] {
        assert_eq!(harness.tester.pixel(at), Color(0xFFFF0000), "at {at:?}");
    }
}

#[test]
fn removing_an_entry_takes_it_away() {
    let mut harness = harness(marker);
    harness.tester.tap_text("Open");
    assert_eq!(harness.tester.pixel(Offset::new(200.0, 300.0)), Color(0xFFFF0000));

    let removed = harness.entry.borrow().as_ref().expect("an entry").remove();
    assert!(removed);
    harness.tester.pump();
    assert_ne!(harness.tester.pixel(Offset::new(200.0, 300.0)), Color(0xFFFF0000), "it is gone");

    // Taking it away twice is not an error; it just says it was not there.
    assert!(!harness.entry.borrow().as_ref().unwrap().remove());
}

#[test]
fn an_entry_knows_whether_it_is_still_showing() {
    let mut harness = harness(marker);
    harness.tester.tap_text("Open");
    let entry = harness.entry.borrow().clone().expect("an entry");
    assert!(entry.is_showing());
    entry.remove();
    assert!(!entry.is_showing());
}

#[test]
fn the_newest_entry_is_on_top() {
    let mut tester = WidgetTester::with_size(
        MaterialApp::new().home(Builder::new(|context| {
            let overlay = Overlay::of(context);
            let under = overlay.clone();
            let over = overlay.clone();
            Scaffold::new().body(Center::new(
                Column::new(children![
                    FilledButton::new(Text::new("Under")).on_pressed(move || {
                        under.insert(|_| ColoredBox::new(Color(0xFF00FF00), SizedBox::expand()));
                    }),
                    FilledButton::new(Text::new("Over")).on_pressed(move || {
                        over.insert(|_| {
                            Center::new(ColoredBox::new(Color(0xFF0000FF), SizedBox::from_size(80.0, 40.0)))
                        });
                    }),
                ])
                .main_axis_size(MainAxisSize::Min),
            ))
        }))
        .into_widget(),
        Size::new(400.0, 600.0),
    );
    tester.pump();
    tester.tap_text("Under");
    assert_eq!(tester.pixel(Offset::new(200.0, 300.0)), Color(0xFF00FF00));
    // The second one is inserted over the first, not under it.
    tester.pixel(Offset::new(0.0, 0.0));
    let overlay_green = Color(0xFF00FF00);
    assert_eq!(tester.pixel(Offset::new(10.0, 10.0)), overlay_green);
}

#[test]
fn an_entry_can_be_reached_by_the_pointer_and_what_is_under_it_cannot() {
    let tapped: Rc<RefCell<Vec<&'static str>>> = Default::default();
    let under = tapped.clone();
    let over = tapped.clone();

    let mut tester = WidgetTester::with_size(
        MaterialApp::new()
            .home(Builder::new(move |context| {
                let overlay = Overlay::of(context);
                let under = under.clone();
                let over = over.clone();
                Scaffold::new().body(Stack::new(children![
                    GestureDetector::new(ColoredBox::new(Colors::WHITE, SizedBox::expand()))
                        .on_tap(move || under.borrow_mut().push("page")),
                    Center::new(FilledButton::new(Text::new("Open")).on_pressed(move || {
                        let over = over.clone();
                        overlay.insert(move |_| {
                            let over = over.clone();
                            // A scrim that swallows everything, as a dialog's does.
                            GestureDetector::new(ColoredBox::new(
                                Color(0x88000000),
                                SizedBox::expand(),
                            ))
                            .behavior(HitTestBehavior::Opaque)
                            .on_tap(move || over.borrow_mut().push("scrim"))
                        });
                    })),
                ]))
            }))
            .into_widget(),
        Size::new(400.0, 600.0),
    );
    tester.pump();
    tester.tap_at(Offset::new(50.0, 50.0));
    assert_eq!(*tapped.borrow(), vec!["page"], "the page takes taps while nothing is over it");

    tester.tap_text("Open");
    tapped.borrow_mut().clear();
    tester.tap_at(Offset::new(50.0, 50.0));
    assert_eq!(*tapped.borrow(), vec!["scrim"], "and the scrim takes them once there is");
}

#[test]
fn the_back_button_closes_what_is_over_the_page_before_it_pops_one() {
    let mut tester = WidgetTester::with_size(
        MaterialApp::new()
            .home(Builder::new(|context| {
                let overlay = Overlay::of(context);
                Scaffold::new().body(Center::new(
                    FilledButton::new(Text::new("Open")).on_pressed(move || {
                        overlay.insert(|_| {
                            Center::new(ColoredBox::new(Color(0xFFFF0000), SizedBox::from_size(80.0, 40.0)))
                        });
                    }),
                ))
            }))
            .into_widget(),
        Size::new(400.0, 600.0),
    );
    tester.pump();
    tester.tap_text("Open");
    assert_eq!(tester.pixel(Offset::new(200.0, 300.0)), Color(0xFFFF0000));

    assert!(tester.press_back(), "the back button was taken");
    assert_ne!(tester.pixel(Offset::new(200.0, 300.0)), Color(0xFFFF0000), "the back button closed it");
    assert!(tester.has_text("Open"), "and left the page alone: {:?}", tester.texts());
}

#[test]
fn clear_takes_everything_away_at_once() {
    let mut tester = WidgetTester::with_size(
        MaterialApp::new()
            .home(Builder::new(|context| {
                let overlay = Overlay::of(context);
                let add = overlay.clone();
                let wipe = overlay.clone();
                Scaffold::new().body(Center::new(
                    Column::new(children![
                        Text::new(format!("showing {}", overlay.len())),
                        FilledButton::new(Text::new("Add")).on_pressed(move || {
                            add.insert(|_| SizedBox::new());
                        }),
                        FilledButton::new(Text::new("Clear")).on_pressed(move || wipe.clear()),
                    ])
                    .main_axis_size(MainAxisSize::Min),
                ))
            }))
            .into_widget(),
        Size::new(400.0, 600.0),
    );
    tester.pump();
    assert!(tester.has_text("showing 0"));
    tester.tap_text("Add");
    tester.tap_text("Add");
    assert!(tester.has_text("showing 2"), "{:?}", tester.texts());
    tester.tap_text("Clear");
    assert!(tester.has_text("showing 0"), "{:?}", tester.texts());
}

#[test]
fn an_app_with_no_overlay_says_so_rather_than_doing_nothing() {
    // `maybe_of` is the way to ask without being told off.
    let mut tester = WidgetTester::new(Builder::new(|context| {
        let has = Overlay::maybe_of(context).is_some();
        Text::new(format!("overlay: {has}"))
    }));
    tester.pump();
    assert!(tester.has_text("overlay: false"), "{:?}", tester.texts());
}

#[test]
fn material_app_provides_one() {
    let mut tester = WidgetTester::new(
        MaterialApp::new()
            .home(Builder::new(|context| {
                let has = Overlay::maybe_of(context).is_some();
                Text::new(format!("overlay: {has}"))
            }))
            .into_widget(),
    );
    tester.pump();
    assert!(tester.has_text("overlay: true"), "{:?}", tester.texts());
}
