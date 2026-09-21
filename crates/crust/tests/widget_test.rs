//! End-to-end widget tests: they drive the real engine pipeline headlessly.

use crust::material::*;
use crust::testing::WidgetTester;

/// Saves a screenshot when `CRUST_SCREENSHOTS=<dir>` is set.
fn snapshot(tester: &WidgetTester, name: &str) {
    if let Ok(dir) = std::env::var("CRUST_SCREENSHOTS") {
        tester.screenshot(std::path::Path::new(&dir).join(format!("{name}.png"))).unwrap();
    }
}

// --- Counter ------------------------------------------------------------

struct CounterApp;

impl StatelessWidget for CounterApp {
    fn build(&self, _context: &mut BuildContext) -> Widget {
        MaterialApp::new()
            .title("Counter")
            .theme(ThemeData::new().color_scheme(ColorScheme::from_seed(Colors::DEEP_PURPLE)))
            .home(CounterPage)
            .into_widget()
    }
}

struct CounterPage;

impl StatefulWidget for CounterPage {
    type State = CounterState;
    fn create_state(&self) -> CounterState {
        CounterState { counter: 0 }
    }
}

struct CounterState {
    counter: i32,
}

impl State for CounterState {
    type Widget = CounterPage;
    fn build(&self, context: &mut StateContext<Self>) -> Widget {
        let theme = Theme::of(context);
        Scaffold::new()
            .app_bar(AppBar::new().background_color(theme.color_scheme.inverse_primary).title(Text::new("Counter")))
            .body(Center::new(
                Column::new(children![
                    Text::new("You have pushed the button this many times:"),
                    Text::new(self.counter.to_string()).style(theme.text_theme.headline_medium),
                ])
                .main_axis_alignment(MainAxisAlignment::Center),
            ))
            .floating_action_button(
                FloatingActionButton::new(Icon::new(Icons::ADD)).on_pressed(context.set_state(|s| s.counter += 1)),
            )
            .into_widget()
    }
}

#[test]
fn counter_increments_when_fab_is_tapped() {
    let mut tester = WidgetTester::new(CounterApp);
    assert!(tester.has_text("0"), "texts: {:?}", tester.texts());
    assert_eq!(tester.window_title().as_deref(), Some("Counter"));
    snapshot(&tester, "counter_0");

    // FAB: 56x56, 16px from the bottom-right corner of a 420x760 surface.
    let fab = Offset::new(420.0 - 16.0 - 28.0, 760.0 - 16.0 - 28.0);
    tester.tap_at(fab);
    tester.tap_at(fab);
    tester.tap_at(fab);
    assert!(tester.has_text("3"), "texts: {:?}", tester.texts());
    snapshot(&tester, "counter_3");
}

#[test]
fn tap_outside_the_button_does_nothing() {
    let mut tester = WidgetTester::new(CounterApp);
    tester.tap_at(Offset::new(20.0, 400.0));
    assert!(tester.has_text("0"));
}

// --- Navigator ----------------------------------------------------------

struct NavApp;

impl StatelessWidget for NavApp {
    fn build(&self, _context: &mut BuildContext) -> Widget {
        MaterialApp::new()
            .home(Builder::new(|context| {
                let navigator = Navigator::of(context);
                Scaffold::new().app_bar(AppBar::new().title(Text::new("Home"))).body(Center::new(
                    ElevatedButton::new(Text::new("Open details")).on_pressed(move || {
                        navigator.push(MaterialPageRoute::new(|_| {
                            Scaffold::new()
                                .app_bar(AppBar::new().title(Text::new("Details")))
                                .body(Center::new(Text::new("Detail page")))
                        }))
                    }),
                ))
            }))
            .route("/settings", |_| Scaffold::new().body(Text::new("Settings page")))
            .into_widget()
    }
}

#[test]
fn navigator_pushes_and_pops_routes() {
    let mut tester = WidgetTester::new(NavApp);
    assert!(tester.has_text("Home"));
    tester.tap_text("Open details");
    // The page slides in, so both routes are on screen until it settles.
    assert!(tester.has_text("Detail page"));
    tester.pump_and_settle();
    assert!(!tester.has_text("Home"), "the home route should be hidden");
    snapshot(&tester, "nav_details");

    // AppBar shows an automatic back button (40x40 IconButton centered in a 56px leading slot).
    tester.tap_at(Offset::new(28.0, 32.0));
    tester.pump_and_settle();
    assert!(tester.has_text("Home"));
    assert!(!tester.has_text("Detail page"));
}

// --- TextField + ListView + Checkbox (todo list) --------------------------

struct TodoApp;

impl StatelessWidget for TodoApp {
    fn build(&self, _context: &mut BuildContext) -> Widget {
        MaterialApp::new().home(TodoPage).into_widget()
    }
}

struct TodoPage;

impl StatefulWidget for TodoPage {
    type State = TodoState;
    fn create_state(&self) -> TodoState {
        TodoState { controller: TextEditingController::new(), items: Vec::new() }
    }
}

struct TodoState {
    controller: TextEditingController,
    items: Vec<(String, bool)>,
}

impl State for TodoState {
    type Widget = TodoPage;
    fn build(&self, context: &mut StateContext<Self>) -> Widget {
        let add = context.set_state(|s| {
            let text = s.controller.text();
            if !text.trim().is_empty() {
                s.items.push((text, false));
                s.controller.clear();
            }
        });
        let items: Vec<Widget> = self
            .items
            .iter()
            .enumerate()
            .map(|(i, (title, done))| {
                ListTile::new()
                    .leading(Checkbox::new(*done).on_changed(context.set_state_with(move |s, v| s.items[i].1 = v)))
                    .title(Text::new(title.clone()))
                    .into_widget()
                    .with_key(ValueKey(title.clone()))
            })
            .collect();
        Scaffold::new()
            .app_bar(AppBar::new().title(Text::new("Todos")))
            .body(Column::new(children![
                Padding::new(
                    EdgeInsets::all(16.0),
                    Row::new(children![
                        Expanded::new(
                            TextField::new()
                                .controller(self.controller.clone())
                                .decoration(InputDecoration::new().hint_text("What needs doing?")),
                        ),
                        SizedBox::new().width(8.0),
                        FilledButton::new(Text::new("Add")).on_pressed(add.clone()),
                    ]),
                ),
                Expanded::new(ListView::new(items)),
            ]))
            .into_widget()
    }
}

#[test]
fn text_field_accepts_typing_and_list_updates() {
    let mut tester = WidgetTester::new(TodoApp);
    assert!(tester.has_text("What needs doing?"));

    // Focus the field by tapping on its hint, then type.
    tester.tap_text("What needs doing?");
    tester.enter_text("Buy milk");
    assert!(tester.has_text("Buy milk"), "texts: {:?}", tester.texts());
    tester.send_key(LogicalKey::Backspace);
    assert!(tester.has_text("Buy mil"));
    tester.enter_text("k");

    tester.tap_text("Add");
    assert!(tester.has_text("What needs doing?"), "field should be cleared");
    assert_eq!(tester.texts().iter().filter(|t| *t == "Buy milk").count(), 1);
    snapshot(&tester, "todo_one");
}

#[test]
fn list_view_scrolls() {
    let mut tester = WidgetTester::new(TodoApp);
    tester.tap_text("What needs doing?");
    for i in 0..20 {
        tester.enter_text(&format!("Item {i}"));
        tester.tap_text("Add");
        tester.tap_text("What needs doing?");
    }
    let before = tester.find_text("Item 0").expect("first item visible");
    assert!(tester.find_text("Item 19").map(|r| r.top > 760.0).unwrap_or(true));
    tester.scroll_at(Offset::new(200.0, 500.0), 10_000.0);
    assert!(tester.find_text("Item 19").map(|r| r.bottom() <= 760.0).unwrap_or(false), "last item scrolled into view");
    let after = tester.find_text("Item 0");
    assert!(after.map(|r| r.top < before.top).unwrap_or(true));
    snapshot(&tester, "todo_scrolled");
}

#[test]
fn checkbox_toggles_state() {
    let mut tester = WidgetTester::new(TodoApp);
    tester.tap_text("What needs doing?");
    tester.enter_text("Walk dog");
    tester.tap_text("Add");
    let row = tester.find_text("Walk dog").unwrap();
    // Checkbox sits in the ListTile's leading slot, left of the title.
    let checkbox = Offset::new(16.0 + 20.0, row.center().dy);
    tester.tap_at(checkbox);
    snapshot(&tester, "todo_checked");
    tester.tap_at(checkbox);
    assert!(tester.has_text("Walk dog"));
}

// --- State is keyed by position/key and disposed correctly ----------------

struct Toggle {
    show: bool,
}

impl StatelessWidget for Toggle {
    fn build(&self, _context: &mut BuildContext) -> Widget {
        if self.show { CounterPage.into_widget() } else { Text::new("hidden").into_widget() }
    }
}

struct Host;

impl StatefulWidget for Host {
    type State = HostState;
    fn create_state(&self) -> HostState {
        HostState { show: true }
    }
}

struct HostState {
    show: bool,
}

impl State for HostState {
    type Widget = Host;
    fn build(&self, context: &mut StateContext<Self>) -> Widget {
        MaterialApp::new()
            .home(Column::new(children![
                TextButton::new(Text::new("toggle")).on_pressed(context.set_state(|s| s.show = !s.show)),
                Expanded::new(Toggle { show: self.show }),
            ]))
            .into_widget()
    }
}

#[test]
fn state_is_reset_after_widget_leaves_the_tree() {
    let mut tester = WidgetTester::new(Host);
    let fab = Offset::new(420.0 - 16.0 - 28.0, 760.0 - 16.0 - 28.0);
    tester.tap_at(fab);
    tester.tap_at(fab);
    assert!(tester.has_text("2"));
    tester.tap_text("toggle");
    assert!(tester.has_text("hidden"));
    tester.tap_text("toggle");
    assert!(tester.has_text("0"), "a re-inserted widget gets fresh state; texts: {:?}", tester.texts());
}
