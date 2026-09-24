//! The shape every Crust app has: a root `StatelessWidget`, a page with state,
//! and `set_state` to change it.
//!
//! Run it: copy into `lib/main.rs` of a new project and `crust run`.

use crust::material::*;

#[crust::main]
fn main() {
    run_app(MyApp);
}

struct MyApp;

impl StatelessWidget for MyApp {
    fn build(&self, _context: &mut BuildContext) -> Widget {
        MaterialApp::new()
            .title("Counter")
            .theme(ThemeData::new().color_scheme(ColorScheme::from_seed(Colors::DEEP_PURPLE)))
            .home(HomePage { title: "Counter".into() })
            .into_widget()
    }
}

/// A widget is immutable configuration. Anything that changes lives in `State`.
struct HomePage {
    title: String,
}

impl StatefulWidget for HomePage {
    type State = HomePageState;

    fn create_state(&self) -> HomePageState {
        HomePageState { count: 0 }
    }
}

struct HomePageState {
    count: i32,
}

impl State for HomePageState {
    type Widget = HomePage;

    fn build(&self, context: &mut StateContext<Self>) -> Widget {
        let theme = Theme::of(context);

        Scaffold::new()
            .app_bar(AppBar::new().title(Text::new(&context.widget().title)))
            .body(Center::new(
                Column::new(children![
                    Text::new("You have pushed the button this many times:"),
                    Text::new(self.count.to_string()).style(theme.text_theme.headline_medium),
                    TextButton::new(Text::new("Reset"))
                        .on_pressed(context.set_state(|state| state.count = 0)),
                ])
                .main_axis_alignment(MainAxisAlignment::Center),
            ))
            .floating_action_button(
                FloatingActionButton::new(Icon::new(Icons::ADD))
                    .tooltip("Increment")
                    .on_pressed(context.set_state(|state| state.count += 1)),
            )
            .into_widget()
    }
}
