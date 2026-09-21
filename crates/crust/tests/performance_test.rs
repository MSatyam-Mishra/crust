//! What a frame costs, measured on a tree the size of a real screen.
//!
//! The numbers are printed by `cargo test --test performance_test -- --nocapture`;
//! the assertions are loose, so they catch a change of kind (a cache that stopped
//! working, layout running twice) rather than the speed of the machine.

use std::time::Instant;

use crust::material::*;
use crust::testing::WidgetTester;

/// A screen with as much on it as a busy app page: 120 rows, each with an icon,
/// two pieces of text and a trailing control.
struct BigList {
    rows: usize,
}

impl StatefulWidget for BigList {
    type State = BigListState;
    fn create_state(&self) -> BigListState {
        BigListState { rows: self.rows, counter: 0 }
    }
}

struct BigListState {
    rows: usize,
    counter: i32,
}

impl State for BigListState {
    type Widget = BigList;

    fn build(&self, _context: &mut StateContext<'_, Self>) -> Widget {
        let counter = self.counter;
        let items: Vec<Widget> = (0..self.rows)
            .map(|i| {
                ListTile::new()
                    .leading(Icon::new(Icons::HOME))
                    .title(Text::new(format!("Item number {i}")))
                    .subtitle(Text::new("A second line of text, long enough to be worth wrapping and measuring."))
                    .trailing(Text::new(format!("{}", counter + i as i32)))
                    .into_widget()
            })
            .collect();
        Scaffold::new()
            .app_bar(AppBar::new().title(Text::new("Performance")))
            .body(ListView::new(items))
            .into_widget()
    }
}

fn millis(f: impl FnMut()) -> f64 {
    let mut f = f;
    let started = Instant::now();
    f();
    started.elapsed().as_secs_f64() * 1000.0
}

#[test]
fn a_frame_of_a_busy_screen_is_quick() {
    let mut tester = WidgetTester::new(MaterialApp::new().home(BigList { rows: 120 }));
    // The first frame loads fonts and fills the caches; steady state is what matters.
    for _ in 0..3 {
        tester.pump();
    }

    let frames = 20;
    let rebuild = millis(|| {
        for _ in 0..frames {
            tester.mark_dirty();
            tester.rebuild();
        }
    }) / frames as f64;

    let paint = millis(|| {
        for _ in 0..frames {
            tester.repaint();
        }
    }) / frames as f64;

    println!("build+layout {rebuild:.2} ms/frame, paint {paint:.2} ms/frame");
    assert!(tester.has_text("Item number 0"));
    // 16 ms is one frame at 60 Hz: a screen this size must leave room for the
    // rest of the frame even on a slow machine.
    assert!(rebuild < 16.0, "build+layout took {rebuild:.2} ms a frame");
    assert!(paint < 50.0, "paint took {paint:.2} ms a frame");
}

/// The same amount of tree with no text in it, to show what text costs.
struct BoxList {
    rows: usize,
}

impl StatelessWidget for BoxList {
    fn build(&self, _context: &mut BuildContext) -> Widget {
        let items: Vec<Widget> = (0..self.rows)
            .map(|i| {
                Container::new()
                    .height(56.0)
                    .padding(EdgeInsets::all(8.0))
                    .child(
                        Row::new(children![
                            Icon::new(Icons::HOME),
                            SizedBox::new().width(8.0),
                            Expanded::new(Container::new().color(Colors::BLUE.shade(((i % 9) as u16 + 1) * 100))),
                        ])
                    )
                    .into_widget()
            })
            .collect();
        Scaffold::new().body(ListView::new(items)).into_widget()
    }
}

#[test]
fn text_layout_is_not_the_whole_frame() {
    let mut tester = WidgetTester::new(MaterialApp::new().home(BoxList { rows: 120 }));
    for _ in 0..3 {
        tester.pump();
    }
    let frames = 20;
    let rebuild = millis(|| {
        for _ in 0..frames {
            tester.mark_dirty();
            tester.rebuild();
        }
    }) / frames as f64;
    println!("boxes only: build+layout {rebuild:.2} ms/frame");
    assert!(rebuild < 16.0, "build+layout took {rebuild:.2} ms a frame");
}

// ---------------------------------------------------------------------------
// What a `set_state` costs
// ---------------------------------------------------------------------------

thread_local! {
    /// How many rows have been built, so a rebuild can be counted rather than
    /// timed: a clock measures the machine, a count measures the framework.
    static BUILDS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    /// The way to bump each row's own counter, filled in as the rows build.
    static BUMPERS: std::cell::RefCell<std::collections::HashMap<usize, std::rc::Rc<dyn Fn()>>> =
        std::cell::RefCell::new(std::collections::HashMap::new());
}

struct CounterRow {
    index: usize,
}

impl StatefulWidget for CounterRow {
    type State = CounterRowState;
    fn create_state(&self) -> CounterRowState {
        CounterRowState { count: 0 }
    }
}

struct CounterRowState {
    count: i32,
}

impl State for CounterRowState {
    type Widget = CounterRow;

    fn build(&self, context: &mut StateContext<'_, Self>) -> Widget {
        BUILDS.with(|b| b.set(b.get() + 1));
        let index = context.widget().index;
        let bump = context.set_state(|s| s.count += 1);
        BUMPERS.with(|b| b.borrow_mut().insert(index, std::rc::Rc::new(bump)));
        ListTile::new()
            .leading(Icon::new(Icons::HOME))
            .title(Text::new(format!("Row {index}")))
            .subtitle(Text::new("A second line of text, long enough to be worth wrapping and measuring."))
            .trailing(Text::new(format!("{}", self.count)))
            .into_widget()
    }
}

struct RowList {
    rows: usize,
}

impl StatelessWidget for RowList {
    fn build(&self, _context: &mut BuildContext) -> Widget {
        let items: Vec<Widget> = (0..self.rows).map(|index| CounterRow { index }.into_widget()).collect();
        Scaffold::new().body(ListView::new(items)).into_widget()
    }
}

/// A widget that changes should cost a rebuild of itself, not of the screen.
#[test]
fn set_state_rebuilds_one_widget_not_the_screen() {
    let mut tester = WidgetTester::new(MaterialApp::new().home(RowList { rows: 120 }));
    for _ in 0..3 {
        tester.pump();
    }

    let frames = 20;
    BUILDS.with(|b| b.set(0));
    let whole_screen = millis(|| {
        for _ in 0..frames {
            tester.mark_dirty();
            tester.rebuild();
        }
    }) / frames as f64;
    let rows_on_screen = BUILDS.with(|b| b.get()) / frames;
    assert!(rows_on_screen > 5, "the list should show several rows, saw {rows_on_screen}");

    // A list only builds the rows you can see, so pick one that is on screen.
    let bump = BUMPERS.with(|b| b.borrow().get(&3).cloned()).expect("row 3 built");
    BUILDS.with(|b| b.set(0));
    let one_row = millis(|| {
        for _ in 0..frames {
            bump();
            tester.rebuild();
        }
    }) / frames as f64;
    let rebuilt = BUILDS.with(|b| b.get());

    println!(
        "whole screen {whole_screen:.3} ms/frame ({rows_on_screen} rows),          one row {one_row:.3} ms/frame ({rebuilt} rows over {frames} frames)"
    );
    // The point of the element tree: one `set_state` builds one widget.
    assert_eq!(rebuilt, frames, "only the row that changed should be built again");
    tester.pump();
    assert!(tester.has_text("Row 3"));
    assert!(tester.has_text("20"), "row 3 counted its taps: {:?}", tester.texts());
    // And it costs accordingly. The bound is loose because a clock on a busy
    // machine is not a precise instrument; the count above is the real check.
    assert!(
        one_row * 2.0 < whole_screen,
        "one row cost {one_row:.3} ms against {whole_screen:.3} ms for the screen"
    );
}
