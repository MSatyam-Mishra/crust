#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

use std::rc::Rc;

use crust::material::*;

#[crust::main]
fn main() {
    run_app(TodoApp);
}

// ---------------------------------------------------------------------------
// App: owns the theme mode so the whole app can switch to dark mode.
// ---------------------------------------------------------------------------

struct TodoApp;

impl StatefulWidget for TodoApp {
    type State = TodoAppState;
    fn create_state(&self) -> TodoAppState {
        TodoAppState { dark: false }
    }
}

struct TodoAppState {
    dark: bool,
}

impl State for TodoAppState {
    type Widget = TodoApp;

    fn build(&self, context: &mut StateContext<Self>) -> Widget {
        let scheme = if self.dark {
            ColorScheme::from_seed_dark(Colors::TEAL)
        } else {
            ColorScheme::from_seed(Colors::TEAL)
        };
        MaterialApp::new()
            .title("Crust Todos")
            .theme(ThemeData::new().color_scheme(scheme))
            .home(TodoPage {
                dark: self.dark,
                on_dark_changed: Rc::new(context.set_state_with(|s, dark| s.dark = dark)),
            })
            .route("/about", |_| AboutPage)
            .into_widget()
    }
}

// ---------------------------------------------------------------------------
// Todo list page
// ---------------------------------------------------------------------------

struct Todo {
    title: String,
    done: bool,
}

struct TodoPage {
    dark: bool,
    on_dark_changed: ValueChanged<bool>,
}

impl StatefulWidget for TodoPage {
    type State = TodoPageState;
    fn create_state(&self) -> TodoPageState {
        TodoPageState {
            controller: TextEditingController::new(),
            todos: vec![
                Todo { title: "Try Crust".into(), done: true },
                Todo { title: "Build a widget".into(), done: false },
            ],
        }
    }
}

struct TodoPageState {
    controller: TextEditingController,
    todos: Vec<Todo>,
}

impl TodoPageState {
    fn add(&mut self) {
        let title = self.controller.text().trim().to_string();
        if !title.is_empty() {
            self.todos.push(Todo { title, done: false });
            self.controller.clear();
        }
    }
}

impl State for TodoPageState {
    type Widget = TodoPage;

    fn build(&self, context: &mut StateContext<Self>) -> Widget {
        let theme = Theme::of(context);
        let navigator = Navigator::of(context);
        let widget = context.widget();
        let on_dark_changed = widget.on_dark_changed.clone();

        let done = self.todos.iter().filter(|t| t.done).count();
        let items: Vec<Widget> = self
            .todos
            .iter()
            .enumerate()
            .map(|(i, todo)| {
                let title_style = if todo.done {
                    TextStyle::new().color(theme.color_scheme.on_surface.with_opacity(0.5))
                } else {
                    TextStyle::new()
                };
                Card::new(
                    ListTile::new()
                        .leading(Checkbox::new(todo.done).on_changed(context.set_state_with(move |s, v| s.todos[i].done = v)))
                        .title(Text::new(todo.title.clone()).style(title_style))
                        .trailing(
                            IconButton::new(Icon::new(Icons::DELETE))
                                .on_pressed(context.set_state(move |s| {
                                    s.todos.remove(i);
                                })),
                        ),
                )
                .margin(EdgeInsets::symmetric(4.0, 16.0))
                .into_widget()
                .with_key(ValueKey((i, todo.title.clone())))
            })
            .collect();

        let body = Column::new(children![
            Padding::new(
                EdgeInsets::all(16.0),
                Row::new(children![
                    Expanded::new(
                        TextField::new()
                            .controller(self.controller.clone())
                            .decoration(InputDecoration::new().hint_text("What needs to be done?"))
                            .on_submitted(context.set_state_with(|s, _text: String| s.add())),
                    ),
                    SizedBox::new().width(12.0),
                    FilledButton::new(Text::new("Add")).on_pressed(context.set_state(|s| s.add())),
                ]),
            ),
            Padding::new(
                EdgeInsets::symmetric(0.0, 20.0),
                Align::new(
                    Alignment::CENTER_LEFT,
                    Text::new(format!("{done} of {} done", self.todos.len()))
                        .style(theme.text_theme.label_large.color(theme.color_scheme.on_surface_variant)),
                ),
            ),
            SizedBox::new().height(8.0),
            Expanded::new(ListView::new(items).padding(EdgeInsets::only().bottom(16.0))),
        ]);

        Scaffold::new()
            .app_bar(
                AppBar::new()
                    .title(Text::new("Crust Todos"))
                    .background_color(theme.color_scheme.primary_container)
                    .actions(children![
                        Switch::new(widget.dark).on_changed(move |v| on_dark_changed(v)),
                        IconButton::new(Icon::new(Icons::INFO)).on_pressed(move || navigator.push_named("/about")),
                    ]),
            )
            .body(body)
            .into_widget()
    }
}

// ---------------------------------------------------------------------------
// About page (a named route)
// ---------------------------------------------------------------------------

struct AboutPage;

impl StatelessWidget for AboutPage {
    fn build(&self, context: &mut BuildContext) -> Widget {
        let theme = Theme::of(context);
        Scaffold::new()
            .app_bar(AppBar::new().title(Text::new("About")))
            .body(Center::new(
                Column::new(children![
                    CircleAvatar::new().radius(36.0).child(Icon::new(Icons::CHECK).size(36.0)),
                    Text::new("Crust Todos").style(theme.text_theme.headline_small),
                    Text::new("Rendered by Crust's own engine — no webview.")
                        .style(theme.text_theme.body_medium.color(theme.color_scheme.on_surface_variant)),
                ])
                .main_axis_size(MainAxisSize::Min)
                .spacing(12.0),
            ))
            .into_widget()
    }
}
