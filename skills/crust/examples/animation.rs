//! Two ways to move something.
//!
//! An implicit animation (`AnimatedContainer`) takes new values and finds its
//! own way there. An explicit one (`AnimationController`) is driven: you start
//! it, read it while it runs, and dispose it when the state goes.

use crust::material::*;
use crust::time::Duration;

#[crust::main]
fn main() {
    run_app(App);
}

struct App;

impl StatelessWidget for App {
    fn build(&self, _context: &mut BuildContext) -> Widget {
        MaterialApp::new().title("Motion").home(MotionPage).into_widget()
    }
}

struct MotionPage;

struct MotionPageState {
    big: bool,
    /// Made in `init_state`, disposed in `dispose`.
    pulse: AnimationController,
}

impl StatefulWidget for MotionPage {
    type State = MotionPageState;

    fn create_state(&self) -> MotionPageState {
        MotionPageState { big: false, pulse: AnimationController::default() }
    }
}

impl State for MotionPageState {
    type Widget = MotionPage;

    fn init_state(&mut self, _widget: &MotionPage) {
        self.pulse = AnimationController::new(Duration::from_millis(900));
        // Back and forth, for as long as this page is on the screen.
        self.pulse.repeat_reverse();
    }

    fn dispose(&mut self) {
        self.pulse.dispose();
    }

    fn build(&self, context: &mut StateContext<Self>) -> Widget {
        let theme = Theme::of(context);
        // Reading the value inside `build` is what ties this widget to the
        // animation: it rebuilds as the value moves, and nothing else does.
        let opacity = 0.35 + 0.65 * self.pulse.value();
        let size = if self.big { 220.0 } else { 120.0 };

        Scaffold::new()
            .app_bar(AppBar::new().title(Text::new("Motion")))
            .body(Center::new(
                Column::new(children![
                    // Implicit: give it a new size and it animates there.
                    AnimatedContainer::new()
                        .duration(Duration::from_millis(300))
                        .curve(Curves::EASE_IN_OUT)
                        .width(size)
                        .height(size)
                        .color(theme.color_scheme.primary),
                    SizedBox::new().height(24.0),
                    // Explicit: this opacity comes from the controller above.
                    Opacity::new(opacity, Text::new("Breathing").style(theme.text_theme.headline_small)),
                    SizedBox::new().height(24.0),
                    FilledButton::new(Text::new(if self.big { "Smaller" } else { "Bigger" }))
                        .on_pressed(context.set_state(|state| state.big = !state.big)),
                ])
                .main_axis_alignment(MainAxisAlignment::Center),
            ))
            .into_widget()
    }
}
