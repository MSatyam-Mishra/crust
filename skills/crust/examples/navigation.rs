//! Moving between screens.
//!
//! `Navigator::of(context)` is the stack of pages `MaterialApp` keeps.
//! `push` puts a page on it, `pop` takes it off, and the system back button
//! (or a swipe on Android) pops too.

use crust::material::*;

#[crust::main]
fn main() {
    run_app(App);
}

struct App;

impl StatelessWidget for App {
    fn build(&self, _context: &mut BuildContext) -> Widget {
        MaterialApp::new().title("Notes").home(NotesPage).into_widget()
    }
}

struct NotesPage;

impl StatelessWidget for NotesPage {
    fn build(&self, context: &mut BuildContext) -> Widget {
        // The navigator is taken here, in `build`, and moved into the callback:
        // a callback runs later, when `context` is long gone.
        let navigator = Navigator::of(context);
        let titles = ["Shopping", "Ideas", "Reading list"];

        Scaffold::new()
            .app_bar(AppBar::new().title(Text::new("Notes")))
            .body(ListView::builder(titles.len(), move |_context, index| {
                let navigator = navigator.clone();
                let title = titles[index].to_string();
                ListTile::new()
                    .title(Text::new(title.clone()))
                    .trailing(Icon::new(Icons::CHEVRON_RIGHT))
                    .on_tap(move || {
                        let title = title.clone();
                        navigator.push(MaterialPageRoute::new(move |_context| NotePage {
                            title: title.clone(),
                        }));
                    })
            }))
            .into_widget()
    }
}

struct NotePage {
    title: String,
}

impl StatelessWidget for NotePage {
    fn build(&self, context: &mut BuildContext) -> Widget {
        let navigator = Navigator::of(context);

        Scaffold::new()
            // The app bar grows its own back button when there is something to
            // go back to.
            .app_bar(AppBar::new().title(Text::new(self.title.clone())))
            .body(Center::new(
                Column::new(children![
                    Text::new(format!("Everything about {}", self.title)),
                    SizedBox::new().height(16.0),
                    FilledButton::new(Text::new("Back")).on_pressed(move || {
                        navigator.pop();
                    }),
                ])
                .main_axis_alignment(MainAxisAlignment::Center),
            ))
            .into_widget()
    }
}
