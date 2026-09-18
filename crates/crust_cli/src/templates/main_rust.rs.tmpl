// Hide the console window on Windows in release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use crust::material::*;

fn main() {
    run_app(MyApp);
}

struct MyApp;

impl StatelessWidget for MyApp {
    // This widget is the root of your application.
    fn build(&self, _context: &mut BuildContext) -> Widget {
        MaterialApp::new()
            .title("Crust Demo")
            .theme(ThemeData::new().color_scheme(ColorScheme::from_seed(Colors::DEEP_PURPLE)))
            .home(MyHomePage { title: "Crust Demo Home Page".into() })
            .into_widget()
    }
}

// This widget is the home page of your application. It is stateful, meaning
// that it has a State object (defined below) that contains fields that affect
// how it looks.
struct MyHomePage {
    title: String,
}

impl StatefulWidget for MyHomePage {
    type State = MyHomePageState;

    fn create_state(&self) -> MyHomePageState {
        MyHomePageState { counter: 0 }
    }
}

struct MyHomePageState {
    counter: i32,
}

impl State for MyHomePageState {
    type Widget = MyHomePage;

    fn build(&self, context: &mut StateContext<Self>) -> Widget {
        // This method is rerun every time set_state is called.
        let theme = Theme::of(context);

        Scaffold::new()
            .app_bar(
                AppBar::new()
                    .background_color(theme.color_scheme.inverse_primary)
                    .title(Text::new(&context.widget().title)),
            )
            .body(Center::new(
                Column::new(children![
                    Text::new("You have pushed the button this many times:"),
                    Text::new(self.counter.to_string()).style(theme.text_theme.headline_medium),
                ])
                .main_axis_alignment(MainAxisAlignment::Center),
            ))
            .floating_action_button(
                FloatingActionButton::new(Icon::new(Icons::ADD))
                    // set_state tells the framework that something changed in
                    // this State, which causes build to run again.
                    .on_pressed(context.set_state(|state| state.counter += 1)),
            )
            .into_widget()
    }
}
