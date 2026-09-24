//! Every component in the package, in both themes.
//!
//!     cd packages/ui/shadcn/example
//!     crust run
//!
//! The switch in the top right changes the theme, which is the whole point of
//! putting one `Shadcn` at the root: nothing below it knows which it is in.

use shadcn_ui::*;

#[crust::main]
fn main() {
    run_app(Gallery);
}

pub struct Gallery;

#[derive(Default)]
pub struct GalleryState {
    dark: bool,
    email: TextEditingController,
    password: TextEditingController,
    remember: bool,
    message: TextEditingController,
    notify: bool,
    tab: usize,
    /// Which invoices the data table has ticked.
    ticked: Vec<bool>,
    sort: Sort,
    signed_in: Option<String>,
}

impl StatefulWidget for Gallery {
    type State = GalleryState;
    fn create_state(&self) -> GalleryState {
        GalleryState { notify: true, ticked: vec![false; INVOICES.len()], ..GalleryState::default() }
    }
}

impl State for GalleryState {
    type Widget = Gallery;

    fn build(&self, context: &mut StateContext<'_, Self>) -> Widget {
        let theme = if self.dark { Theme::dark() } else { Theme::light() };
        Shadcn::new(
            theme,
            SafeArea::new(SingleChildScrollView::new(Padding::new(
                EdgeInsets::all(32.0),
                Column::new(children![
                    self.header(context),
                    SizedBox::new().height(28.0),
                    self.buttons(),
                    SizedBox::new().height(28.0),
                    Separator::new(),
                    SizedBox::new().height(28.0),
                    self.form_and_card(context),
                    SizedBox::new().height(28.0),
                    self.invoices(context),
                    SizedBox::new().height(28.0),
                    self.odds_and_ends(context),
                ])
                .cross_axis_alignment(CrossAxisAlignment::Start)
                .main_axis_size(MainAxisSize::Min),
            ))),
        )
        .into_widget()
    }
}

impl GalleryState {
    fn header(&self, context: &mut StateContext<'_, Self>) -> Widget {
        Row::new(children![
            Expanded::new(
                Column::new(children![
                    CardTitle::new("shadcn/ui, drawn by Crust"),
                    SizedBox::new().height(6.0),
                    CardDescription::new("The same tokens and the same numbers — no web view, no CSS."),
                ])
                .cross_axis_alignment(CrossAxisAlignment::Start)
                .main_axis_size(MainAxisSize::Min),
            ),
            Switch::new(self.dark).label("Dark").on_changed(context.set_state_with(|s, on: bool| s.dark = on)),
        ])
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .into_widget()
    }

    fn buttons(&self) -> Widget {
        let row = |children: Vec<Widget>| {
            Row::new(children).main_axis_size(MainAxisSize::Min).cross_axis_alignment(CrossAxisAlignment::Center)
        };
        let gap = || SizedBox::new().width(8.0).into_widget();
        Column::new(children![
            row(children![
                Button::new("Primary").on_pressed(|| ()),
                gap(),
                Button::new("Secondary").secondary().on_pressed(|| ()),
                gap(),
                Button::new("Outline").outline().on_pressed(|| ()),
                gap(),
                Button::new("Ghost").ghost().on_pressed(|| ()),
                gap(),
                Button::new("Link").link().on_pressed(|| ()),
                gap(),
                Button::new("Delete").destructive().on_pressed(|| ()),
            ]),
            SizedBox::new().height(12.0),
            row(children![
                Button::new("Small").small().on_pressed(|| ()),
                gap(),
                Button::new("Default").on_pressed(|| ()),
                gap(),
                Button::new("Large").large().on_pressed(|| ()),
                gap(),
                Button::icon(Icons::CHECK).outline().on_pressed(|| ()),
                gap(),
                Button::new("Disabled"),
                gap(),
                Button::new("With an icon").leading(Icon::new(Icons::CHECK)).secondary().on_pressed(|| ()),
            ]),
        ])
        .cross_axis_alignment(CrossAxisAlignment::Start)
        .main_axis_size(MainAxisSize::Min)
        .into_widget()
    }

    fn form_and_card(&self, context: &mut StateContext<'_, Self>) -> Widget {
        let email = self.email.clone();
        let sign_in = context.set_state_with(move |s, _: ()| s.signed_in = Some(email.text()));
        let card = Card::new(children![
            CardHeader::new().title("Login").description("Enter your email below to sign in."),
            CardContent::new(children![
                Input::new().label("Email").controller(self.email.clone()).placeholder("m@example.com"),
                Input::new().label("Password").controller(self.password.clone()).password(),
                Checkbox::new(self.remember)
                    .label("Remember me")
                    .on_changed(context.set_state_with(|s, on: bool| s.remember = on)),
            ])
            .gap(16.0),
            CardFooter::new(children![Button::new("Sign in").block().on_pressed(move || sign_in(()))]).stretch(),
        ])
        .width(340.0);

        let aside = Column::new(children![
            Textarea::new()
                .label("Your message")
                .controller(self.message.clone())
                .placeholder("Type your message here. Enter starts a new line."),
            SizedBox::new().height(20.0),
            match &self.signed_in {
                Some(email) if email.is_empty() => Alert::new()
                    .title("No email")
                    .description("Type one in and try again.")
                    .icon(Icons::ERROR_OUTLINE)
                    .destructive()
                    .into_widget(),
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
            },
            SizedBox::new().height(20.0),
            Row::new(children![
                Badge::new("Default"),
                SizedBox::new().width(6.0),
                Badge::new("Secondary").secondary(),
                SizedBox::new().width(6.0),
                Badge::new("Outline").outline(),
                SizedBox::new().width(6.0),
                Badge::new("Destructive").destructive(),
            ])
            .main_axis_size(MainAxisSize::Min),
            SizedBox::new().height(20.0),
            Row::new(children![
                Avatar::new("AM"),
                SizedBox::new().width(12.0),
                Avatar::new("SM").size(44.0),
                SizedBox::new().width(20.0),
                Expanded::new(
                    Column::new(children![
                        Skeleton::new().height(14.0),
                        SizedBox::new().height(8.0),
                        Skeleton::new().height(14.0),
                    ])
                    .main_axis_size(MainAxisSize::Min),
                ),
            ])
            .cross_axis_alignment(CrossAxisAlignment::Center),
        ])
        .cross_axis_alignment(CrossAxisAlignment::Stretch)
        .main_axis_size(MainAxisSize::Min);

        Row::new(children![card, SizedBox::new().width(32.0), Expanded::new(aside)])
            .cross_axis_alignment(CrossAxisAlignment::Start)
            .into_widget()
    }

    fn invoices(&self, context: &mut StateContext<'_, Self>) -> Widget {
        let tick = context.set_state_with(|s, (row, now): (usize, bool)| {
            if let Some(slot) = s.ticked.get_mut(row) {
                *slot = now;
            }
        });
        let tick_all = context.set_state_with(|s, now: bool| s.ticked.iter_mut().for_each(|t| *t = now));
        let sort = context.set_state_with(|s, _column: usize| s.sort = s.sort.next());

        // The table shows the rows it is given, so sorting them is this
        // page's job — which is also how TanStack works behind shadcn's.
        let mut invoices: Vec<(usize, &Invoice)> = INVOICES.iter().enumerate().collect();
        match self.sort {
            Sort::None => {}
            Sort::Ascending => invoices.sort_by_key(|(_, row)| row.3),
            Sort::Descending => invoices.sort_by(|a, b| b.1 .3.cmp(a.1 .3)),
        }

        let rows: Vec<DataRow> = invoices
            .iter()
            .map(|(_, (number, status, method, amount))| {
                let badge = match *status {
                    "Paid" => Badge::new("Paid").secondary(),
                    "Pending" => Badge::new("Pending").outline(),
                    other => Badge::new(other).destructive(),
                };
                DataRow::new(children![
                    Text::new(*number).style(TextStyle::new().font_weight(FontWeight::W500)),
                    badge,
                    Text::new(*method),
                    Text::new(*amount),
                ])
            })
            .collect();
        // The ticks follow the rows when they are reordered.
        let ticked: Vec<bool> = invoices.iter().map(|(original, _)| self.ticked[*original]).collect();

        DataTable::new()
            .column(DataColumn::new("Invoice"))
            .column(DataColumn::new("Status"))
            .column(DataColumn::new("Method"))
            .column(DataColumn::new("Amount").right().sortable(self.sort))
            .selectable(ticked)
            .on_select(move |row, now| tick((row, now)))
            .on_select_all(tick_all)
            .on_sort(sort)
            .on_action(|_row| ())
            .rows(rows)
            .caption("A list of your recent invoices.")
            .pagination()
            .into_widget()
    }

    fn odds_and_ends(&self, context: &mut StateContext<'_, Self>) -> Widget {
        Row::new(children![
            Tabs::new(self.tab)
                .tab(Tab::new("Account").content(Padding::new(
                    EdgeInsets::only().top(8.0),
                    Text::new("Make changes to your account here."),
                )))
                .tab(Tab::new("Password").content(Padding::new(
                    EdgeInsets::only().top(8.0),
                    Text::new("Change your password here."),
                )))
                .on_changed(context.set_state_with(|s, index: usize| s.tab = index)),
            SizedBox::new().width(32.0),
            Expanded::new(
                Column::new(children![
                    Label::new("Storage"),
                    SizedBox::new().height(8.0),
                    Progress::new(0.62),
                    SizedBox::new().height(8.0),
                    CardDescription::new("62% of 10 GB used"),
                ])
                .cross_axis_alignment(CrossAxisAlignment::Start)
                .main_axis_size(MainAxisSize::Min),
            ),
            SizedBox::new().width(32.0),
            Switch::new(self.notify)
                .label("Email notifications")
                .on_changed(context.set_state_with(|s, on: bool| s.notify = on)),
        ])
        .cross_axis_alignment(CrossAxisAlignment::Start)
        .into_widget()
    }
}

/// Number, status, method, amount.
type Invoice = (&'static str, &'static str, &'static str, &'static str);

const INVOICES: &[Invoice] = &[
    ("INV001", "Paid", "Credit Card", "$250.00"),
    ("INV002", "Pending", "PayPal", "$150.00"),
    ("INV003", "Unpaid", "Bank Transfer", "$350.00"),
    ("INV004", "Paid", "Credit Card", "$450.00"),
    ("INV005", "Paid", "PayPal", "$130.00"),
];
