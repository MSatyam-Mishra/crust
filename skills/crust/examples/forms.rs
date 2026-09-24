//! Text fields, switches and checkboxes — the state behind a form.
//!
//! A `TextEditingController` holds what the person typed. Made in
//! `create_state`, read in callbacks, and dropped when the state goes.

use crust::material::*;

#[crust::main]
fn main() {
    run_app(App);
}

struct App;

impl StatelessWidget for App {
    fn build(&self, _context: &mut BuildContext) -> Widget {
        MaterialApp::new().title("Sign up").home(SignUpPage).into_widget()
    }
}

struct SignUpPage;

struct SignUpPageState {
    email: TextEditingController,
    password: TextEditingController,
    about: TextEditingController,
    newsletter: bool,
    dark: bool,
    /// What is wrong with the form, if anything, after a submit.
    problem: Option<String>,
}

impl StatefulWidget for SignUpPage {
    type State = SignUpPageState;

    fn create_state(&self) -> SignUpPageState {
        SignUpPageState {
            email: TextEditingController::new(),
            password: TextEditingController::new(),
            about: TextEditingController::new(),
            newsletter: true,
            dark: false,
            problem: None,
        }
    }
}

impl State for SignUpPageState {
    type Widget = SignUpPage;

    fn build(&self, context: &mut StateContext<Self>) -> Widget {
        let theme = Theme::of(context);
        let submit = context.set_state(|state| {
            let email = state.email.text();
            state.problem = if !email.contains('@') {
                Some("That does not look like an email address.".into())
            } else if state.password.text().len() < 8 {
                Some("Passwords are at least eight characters.".into())
            } else {
                None
            };
        });

        Scaffold::new()
            .app_bar(AppBar::new().title(Text::new("Sign up")))
            .body(
                Padding::new(
                    EdgeInsets::all(16.0),
                    Column::new(children![
                        TextField::new()
                            .controller(self.email.clone())
                            .decoration(InputDecoration::new().label_text("Email")),
                        SizedBox::new().height(12.0),
                        TextField::new()
                            .controller(self.password.clone())
                            .obscure_text(true)
                            .decoration(InputDecoration::new().label_text("Password")),
                        SizedBox::new().height(12.0),
                        // A text area: anything but `max_lines(Some(1))` and
                        // the field wraps, grows, and takes a new line from
                        // the Enter key instead of submitting.
                        TextField::new()
                            .controller(self.about.clone())
                            .max_lines(None)
                            .min_lines(3)
                            .decoration(InputDecoration::new().label_text("About you")),
                        SizedBox::new().height(12.0),
                        ListTile::new()
                            .title(Text::new("Send me the newsletter"))
                            .trailing(Switch::new(self.newsletter).on_changed(
                                context.set_state_with(|state: &mut SignUpPageState, on| state.newsletter = on),
                            )),
                        ListTile::new().title(Text::new("Dark mode")).trailing(
                            Checkbox::new(self.dark)
                                .on_changed(context.set_state_with(|state: &mut SignUpPageState, on| state.dark = on)),
                        ),
                        SizedBox::new().height(16.0),
                        FilledButton::new(Text::new("Create account")).on_pressed(submit),
                        SizedBox::new().height(8.0),
                        // Only shown once a submit found something wrong.
                        match &self.problem {
                            Some(problem) => Text::new(problem.clone())
                                .style(TextStyle::new().color(theme.color_scheme.error))
                                .into_widget(),
                            None => SizedBox::new().into_widget(),
                        },
                    ])
                    .cross_axis_alignment(CrossAxisAlignment::Stretch),
                ),
            )
            .into_widget()
    }
}
