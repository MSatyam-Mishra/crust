//! What an app spends when it is doing nothing much.
//!
//! An animation that is running does not, by itself, mean the screen changes.
//! These check that only the widgets that read an animation are rebuilt, and
//! that a frame with nothing in it to do is not drawn at all.

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use crust::animation::AnimationController;
use crust::material::*;
use crust::testing::WidgetTester;

/// Counts how many times it builds, and reads the animation only if asked to.
struct Watcher {
    reads_animation: bool,
    builds: Rc<Cell<usize>>,
}

struct WatcherState {
    controller: AnimationController,
}

impl StatefulWidget for Watcher {
    type State = WatcherState;
    fn create_state(&self) -> WatcherState {
        WatcherState { controller: AnimationController::default() }
    }
}

impl State for WatcherState {
    type Widget = Watcher;

    fn init_state(&mut self, _widget: &Watcher) {
        self.controller = AnimationController::new(Duration::from_secs(1));
        self.controller.repeat();
    }

    fn dispose(&mut self) {
        self.controller.dispose();
    }

    fn build(&self, context: &mut StateContext<'_, Self>) -> Widget {
        let widget = context.widget();
        widget.builds.set(widget.builds.get() + 1);
        let label = if widget.reads_animation {
            // Reading it is what makes this widget depend on it.
            format!("{:.2}", self.controller.value())
        } else {
            "still".to_string()
        };
        Center::new(Text::new(label)).into_widget()
    }
}

#[test]
fn an_animation_nobody_watches_costs_nothing() {
    let builds = Rc::new(Cell::new(0));
    let mut tester = WidgetTester::new(
        MaterialApp::new().home(Watcher { reads_animation: false, builds: builds.clone() }),
    );
    let after_first_frame = builds.get();

    // A second of animation, with nothing reading it.
    tester.pump_for(Duration::from_millis(500));
    assert_eq!(builds.get(), after_first_frame, "nothing read the animation, so nothing was rebuilt");

    // And the engine agrees there is nothing to draw.
    assert!(!tester.rebuild(), "a frame with nothing to do is not built");
}

#[test]
fn a_widget_that_reads_an_animation_follows_it() {
    let builds = Rc::new(Cell::new(0));
    let mut tester = WidgetTester::new(
        MaterialApp::new().home(Watcher { reads_animation: true, builds: builds.clone() }),
    );
    let after_first_frame = builds.get();

    tester.pump_for(Duration::from_millis(200));
    let built = builds.get() - after_first_frame;
    assert!(built >= 5, "it should have been rebuilt for each frame of the animation, was {built}");
    // And it is showing the animation's current value, not its first.
    assert!(!tester.has_text("0.00"), "the value moved on: {:?}", tester.texts());
}
