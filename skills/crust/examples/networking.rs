//! Fetching over HTTP, and showing the three states a request has.
//!
//! `Http` is the HTTP client — the same shape as Dart's. `FutureBuilder` takes
//! a task and rebuilds as it goes from pending, to a value, to an error, so
//! the screen never has to track that by hand.

use crust::material::*;

#[crust::main]
fn main() {
    run_app(App);
}

struct App;

impl StatelessWidget for App {
    fn build(&self, _context: &mut BuildContext) -> Widget {
        MaterialApp::new().title("Users").home(UsersPage).into_widget()
    }
}

struct UsersPage;

struct UsersPageState {
    /// The request in flight. Replaced to ask again.
    users: Task<Result<Json, String>>,
}

impl StatefulWidget for UsersPage {
    type State = UsersPageState;

    fn create_state(&self) -> UsersPageState {
        UsersPageState { users: fetch_users() }
    }
}

/// One request, as a task the widget tree can watch. `Task::new` starts it
/// immediately and schedules a rebuild when it finishes.
fn fetch_users() -> Task<Result<Json, String>> {
    Task::new(async {
        let response = Http::new()
            .get("https://jsonplaceholder.typicode.com/users")
            .await
            .map_err(|e: HttpException| e.to_string())?;
        Ok(response.data)
    })
}

impl State for UsersPageState {
    type Widget = UsersPage;

    fn build(&self, context: &mut StateContext<Self>) -> Widget {
        Scaffold::new()
            .app_bar(AppBar::new().title(Text::new("Users")))
            .body(FutureBuilder::new(self.users.clone(), |_context, snapshot| {
                if snapshot.connection_state == ConnectionState::Waiting {
                    return Center::new(CircularProgressIndicator::new()).into_widget();
                }
                match &snapshot.data {
                    Some(Err(problem)) => Center::new(Text::new(format!("Could not load: {problem}"))).into_widget(),
                    Some(Ok(users)) => {
                        let rows = users.as_array().cloned().unwrap_or_default();
                        ListView::builder(rows.len(), move |_context, index| {
                            let user = &rows[index];
                            ListTile::new()
                                .leading(CircleAvatar::new().child(Text::new(
                                    user["name"].as_str().unwrap_or("?").chars().next().unwrap_or('?').to_string(),
                                )))
                                .title(Text::new(user["name"].as_str().unwrap_or("").to_string()))
                                .subtitle(Text::new(user["email"].as_str().unwrap_or("").to_string()))
                        })
                        .into_widget()
                    }
                    None => SizedBox::new().into_widget(),
                }
            }))
            .floating_action_button(
                FloatingActionButton::new(Icon::new(Icons::REFRESH))
                    .tooltip("Reload")
                    .on_pressed(context.set_state(|state| state.users = fetch_users())),
            )
            .into_widget()
    }
}
