//! shadcn/ui in Crust, with the `shadcn_ui` package.
//!
//! Add it beside the framework in `crust.yaml`:
//!
//! ```yaml
//! dependencies:
//!   crust:
//!     sdk: crust
//!   shadcn_ui:
//!     sdk: crust
//! ```
//!
//! Then import `shadcn_ui` *instead of* `crust::material`. It re-exports the
//! core widget set, so `Column`, `Row` and `Text` come with it, and `Button`,
//! `Input`, `Table` and `Card` are shadcn's. Do not glob-import both packages
//! in one file: they both define `Theme`, `Card`, `Checkbox` and `Switch`.

use shadcn_ui::*;

fn main() {
    run_app(App);
}

struct App;

/// Everything the screen needs to draw itself. The theme lives here too, so
/// one switch repaints the whole app.
#[derive(Default)]
struct AppState {
    dark: bool,
    email: TextEditingController,
    message: TextEditingController,
    remember: bool,
    /// None until the form has been submitted.
    signed_in: Option<String>,
    selected: Option<usize>,
}

impl StatefulWidget for App {
    type State = AppState;
    fn create_state(&self) -> AppState {
        AppState::default()
    }
}

impl State for AppState {
    type Widget = App;

    fn build(&self, context: &mut StateContext<'_, Self>) -> Widget {
        // One `Shadcn` at the root carries the theme. Every component below
        // reads it, so there is nothing to thread through by hand.
        Shadcn::new(
            if self.dark { Theme::dark() } else { Theme::light() },
            SafeArea::new(Padding::new(
                EdgeInsets::all(32.0),
                Column::new(children![
                    self.header(context),
                    SizedBox::new().height(24.0),
                    Separator::new(),
                    SizedBox::new().height(24.0),
                    self.login_card(context),
                    SizedBox::new().height(24.0),
                    self.invoices(context),
                ])
                .cross_axis_alignment(CrossAxisAlignment::Start)
                .main_axis_size(MainAxisSize::Min),
            )),
        )
        .into_widget()
    }
}

impl AppState {
    fn header(&self, context: &mut StateContext<'_, Self>) -> Widget {
        Row::new(children![
            Expanded::new(
                Column::new(children![
                    CardTitle::new("Invoices"),
                    SizedBox::new().height(6.0),
                    CardDescription::new("Everything billed this month."),
                ])
                .cross_axis_alignment(CrossAxisAlignment::Start)
                .main_axis_size(MainAxisSize::Min),
            ),
            // `on_changed` is handed what the switch would become.
            Switch::new(self.dark).label("Dark").on_changed(context.set_state_with(|s, on: bool| s.dark = on)),
        ])
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .into_widget()
    }

    fn login_card(&self, context: &mut StateContext<'_, Self>) -> Widget {
        // A handler that reads the field has to capture the controller, not
        // `self` — the state is borrowed while `build` runs.
        let email = self.email.clone();
        let sign_in = context.set_state_with(move |s, _: ()| s.signed_in = Some(email.text()));

        let card = Card::new(children![
            CardHeader::new().title("Login").description("Enter your email below to sign in."),
            CardContent::new(children![
                Input::new().label("Email").controller(self.email.clone()).placeholder("m@example.com"),
                Input::new().label("Password").password(),
                Checkbox::new(self.remember)
                    .label("Remember me")
                    .on_changed(context.set_state_with(|s, on: bool| s.remember = on)),
            ])
            .gap(16.0),
            // `.block()` fills the width; `.stretch()` on the footer is what
            // gives it a width to fill.
            CardFooter::new(children![Button::new("Sign in").block().on_pressed(move || sign_in(()))]).stretch(),
        ])
        .width(340.0);

        // Every arm of a match has to be the same type, so each one ends in
        // `into_widget()` — a `Widget` is the type they have in common.
        let note = match &self.signed_in {
            Some(email) if email.is_empty() => {
                Alert::new().title("No email").description("Type one in and try again.").destructive().into_widget()
            }
            Some(email) => Alert::new()
                .title("Signed in")
                .description(format!("Welcome back, {email}."))
                .icon(Icons::CHECK)
                .into_widget(),
            None => Alert::new()
                .title("Nothing has happened yet")
                .description("Fill the form in and press Sign in.")
                .icon(Icons::INFO)
                .into_widget(),
        };

        let aside = Column::new(children![
            // A text area: `min-h-16` to start with, growing a line at a time.
            // Enter puts in a new line rather than submitting.
            Textarea::new()
                .label("Your message")
                .controller(self.message.clone())
                .placeholder("Type your message here."),
            SizedBox::new().height(20.0),
            note,
        ])
        .cross_axis_alignment(CrossAxisAlignment::Stretch)
        .main_axis_size(MainAxisSize::Min);

        Row::new(children![card, SizedBox::new().width(24.0), Expanded::new(aside)])
            .cross_axis_alignment(CrossAxisAlignment::Start)
            .into_widget()
    }

    fn invoices(&self, context: &mut StateContext<'_, Self>) -> Widget {
        let toggle = context.set_state_with(|s, index: usize| {
            s.selected = if s.selected == Some(index) { None } else { Some(index) };
        });

        let rows: Vec<TableRow> = INVOICES
            .iter()
            .enumerate()
            .map(|(index, (number, status, amount))| {
                let toggle = toggle.clone();
                let badge = match *status {
                    "Paid" => Badge::new("Paid").secondary(),
                    "Pending" => Badge::new("Pending").outline(),
                    other => Badge::new(other).destructive(),
                };
                TableRow::new(children![
                    // The pointer lands on a cell, so a row's tap handler goes
                    // on one of its cells.
                    TableCell::with(GestureDetector::new(Text::new(*number)).on_tap(move || toggle(index)))
                        .medium(),
                    TableCell::with(badge),
                    TableCell::new(*amount).right(),
                ])
                .selected(self.selected == Some(index))
            })
            .collect();

        Table::new()
            .caption("A list of your recent invoices.")
            .header(TableRow::new(children![
                TableHead::new("Invoice"),
                TableHead::new("Status"),
                TableHead::new("Amount").right(),
            ]))
            .rows(rows)
            .footer(TableRow::new(children![
                TableCell::new("Total").medium(),
                TableCell::new(""),
                TableCell::new("$750.00").right(),
            ]))
            .into_widget()
    }
}

const INVOICES: &[(&str, &str, &str)] = &[
    ("INV001", "Paid", "$250.00"),
    ("INV002", "Pending", "$150.00"),
    ("INV003", "Unpaid", "$350.00"),
];
