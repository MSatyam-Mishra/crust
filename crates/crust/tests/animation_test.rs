//! Animations driven through the real engine pipeline: controllers tick,
//! implicit animations retarget, and route transitions run to completion.

use std::time::Duration;

use crust::material::*;
use crust::testing::WidgetTester;

// --- An explicit controller drives a FadeTransition -----------------------

struct FadeApp;

impl StatelessWidget for FadeApp {
    fn build(&self, _context: &mut BuildContext) -> Widget {
        MaterialApp::new().home(Scaffold::new().body(Fader)).into_widget()
    }
}

struct Fader;

struct FaderState {
    controller: AnimationController,
}

impl StatefulWidget for Fader {
    type State = FaderState;
    fn create_state(&self) -> FaderState {
        FaderState { controller: AnimationController::new(Duration::from_millis(300)) }
    }
}

impl State for FaderState {
    type Widget = Fader;

    fn init_state(&mut self, _widget: &Fader) {
        self.controller.forward();
    }

    fn dispose(&mut self) {
        self.controller.dispose();
    }

    fn build(&self, _context: &mut StateContext<'_, Self>) -> Widget {
        let fade = self.controller.curved(Curve::EaseInOut);
        Column::new(children![
            Text::new(format!("{:.2}", fade.value())),
            FadeTransition::new(fade, Text::new("fading in")),
        ])
        .into_widget()
    }
}

#[test]
fn a_controller_started_in_init_state_runs_to_completion() {
    let mut tester = WidgetTester::new(FadeApp);
    // init_state started it, but no virtual time has passed yet.
    assert!(tester.has_text("0.00"), "expected 0.00, got {:?}", tester.texts());
    tester.pump_for(Duration::from_millis(150));
    let halfway: f32 = tester.texts()[0].parse().unwrap();
    assert!(halfway > 0.3 && halfway < 0.7, "halfway value was {halfway}");
    tester.pump_and_settle();
    assert!(tester.has_text("1.00"), "expected 1.00, got {:?}", tester.texts());
}

// --- An implicit animation retargets when its property changes ------------

struct ImplicitApp;

impl StatelessWidget for ImplicitApp {
    fn build(&self, _context: &mut BuildContext) -> Widget {
        MaterialApp::new().home(Scaffold::new().body(Box_)).into_widget()
    }
}

struct Box_;

struct BoxState {
    wide: bool,
}

impl StatefulWidget for Box_ {
    type State = BoxState;
    fn create_state(&self) -> BoxState {
        BoxState { wide: false }
    }
}

impl State for BoxState {
    type Widget = Box_;

    fn build(&self, context: &mut StateContext<'_, Self>) -> Widget {
        let width = if self.wide { 300.0 } else { 100.0 };
        Column::new(children![
            TextButton::new(Text::new("toggle")).on_pressed(context.set_state(|s| s.wide = !s.wide)),
            AnimatedContainer::new()
                .width(width)
                .height(20.0)
                .color(Colors::BLUE)
                .duration(Duration::from_millis(200))
                .child(SizedBox::new()),
        ])
        .into_widget()
    }
}

#[test]
fn animated_container_eases_to_its_new_size() {
    let mut tester = WidgetTester::new(ImplicitApp);
    tester.pump_and_settle();
    tester.tap_text("toggle");
    // Mid-flight the container is somewhere between the two widths; the test
    // only needs to know the animation did not finish instantly.
    tester.pump_for(Duration::from_millis(50));
    assert!(tester.is_animating(), "AnimatedContainer should still be animating");
    tester.pump_and_settle();
    assert!(!tester.is_animating(), "it should have settled");
}

// --- Route transitions ----------------------------------------------------

struct NavApp;

impl StatelessWidget for NavApp {
    fn build(&self, _context: &mut BuildContext) -> Widget {
        MaterialApp::new().page_transition(PageTransition::SlideRight).home(FirstPage).into_widget()
    }
}

struct FirstPage;

impl StatelessWidget for FirstPage {
    fn build(&self, context: &mut BuildContext) -> Widget {
        let handle = context.handle();
        Scaffold::new()
            .body(Center::new(
                TextButton::new(Text::new("go")).on_pressed(move || {
                    Navigator::push(&handle, MaterialPageRoute::new(|_cx| SecondPage));
                }),
            ))
            .into_widget()
    }
}

struct SecondPage;

impl StatelessWidget for SecondPage {
    fn build(&self, _context: &mut BuildContext) -> Widget {
        Scaffold::new().app_bar(AppBar::new().title(Text::new("second"))).body(Text::new("page two")).into_widget()
    }
}

#[test]
fn pushing_a_route_animates_and_then_hides_the_page_below() {
    let mut tester = WidgetTester::new(NavApp);
    assert!(tester.has_text("go"));

    tester.tap_text("go");
    // While the new page slides in, both pages are painted.
    assert!(tester.has_text("page two"));
    assert!(tester.has_text("go"), "the page below should still show during the transition");

    tester.pump_and_settle();
    assert!(tester.has_text("page two"));
    assert!(!tester.has_text("go"), "once settled, only the top page is painted");
}

#[test]
fn popping_a_route_keeps_the_leaving_page_until_it_finishes() {
    let mut tester = WidgetTester::new(NavApp);
    tester.tap_text("go");
    tester.pump_and_settle();

    // The AppBar's automatic back button.
    tester.tap_at(crust::geometry::Offset::new(28.0, 32.0));
    assert!(tester.has_text("page two"), "the leaving page stays until its exit animation ends");
    assert!(tester.has_text("go"), "the revealed page is already painted underneath");

    tester.pump_and_settle();
    assert!(tester.has_text("go"));
    assert!(!tester.has_text("page two"), "the popped page is gone once it settles");
}

#[test]
fn a_route_with_no_transition_switches_instantly() {
    struct InstantApp;
    impl StatelessWidget for InstantApp {
        fn build(&self, _context: &mut BuildContext) -> Widget {
            MaterialApp::new().page_transition(PageTransition::None).home(FirstPage).into_widget()
        }
    }

    let mut tester = WidgetTester::new(InstantApp);
    tester.tap_text("go");
    assert!(tester.has_text("page two"));
    assert!(!tester.has_text("go"), "with no transition the page below is hidden at once");
}
