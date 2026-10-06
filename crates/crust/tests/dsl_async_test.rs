//! The `flutter!` syntax for async work: `async` callbacks, `await`, try/catch,
//! map literals and `FutureBuilder`, driven against a local HTTP server.

use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::time::Duration;

use crust::material::*;
use crust::testing::WidgetTester;

/// A tiny server: `/users` returns two users, everything else 404s.
fn server() -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let mut line = String::new();
            let _ = BufReader::new(stream.try_clone().unwrap()).read_line(&mut line);
            let body = if line.contains("/users") {
                r#"[{"name":"Ada","age":36},{"name":"Linus","age":54}]"#
            } else {
                r#"{"error":"not found"}"#
            };
            let status = if line.contains("/users") { "200 OK" } else { "404 Not Found" };
            let mut stream = stream;
            let _ = write!(
                stream,
                "HTTP/1.1 {status}\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
                body.len()
            );
        }
    });
    base
}

struct UsersPage {
    base_url: String,
    path: String,
}

struct UsersPageState {
    name: String,
    status: String,
    error: String,
    loading: bool,
}

impl StatefulWidget for UsersPage {
    type State = UsersPageState;
    fn create_state(&self) -> UsersPageState {
        UsersPageState { name: String::new(), status: String::new(), error: String::new(), loading: false }
    }
}

impl State for UsersPageState {
    type Widget = UsersPage;

    fn build(&self, context: &mut StateContext<'_, Self>) -> Widget {
        flutter! {
            Scaffold(
                body: Column(
                    children: <Widget>[
                        if (self.loading) const CircularProgressIndicator(),
                        if (self.name.isNotEmpty) Text("Hello, ${self.name}"),
                        if (self.status.isNotEmpty) Text("Status ${self.status}"),
                        if (self.error.isNotEmpty) Text("Error: ${self.error}"),
                        ElevatedButton(
                            onPressed: () async {
                                setState(() { self.loading = true; });
                                final http = Http(BaseOptions(baseUrl: widget.baseUrl));
                                try {
                                    await Future.delayed(Duration(milliseconds: 10));
                                    final response = await http.get(widget.path, queryParameters: {"page": 1});
                                    final name = response.data[0]["name"];
                                    setState(() {
                                        self.name = "${name}";
                                        self.status = "${response.statusCode}";
                                        self.loading = false;
                                    });
                                } catch (e) {
                                    setState(() {
                                        self.error = "${e}";
                                        self.loading = false;
                                    });
                                }
                            },
                            child: const Text("Load"),
                        ),
                    ],
                ),
            )
        }
    }
}

#[test]
fn async_callback_loads_data_from_the_network() {
    let base = server();
    let mut tester = WidgetTester::new(MaterialApp::new().home(UsersPage { base_url: base, path: "/users".into() }));
    assert!(!tester.has_text("Hello, Ada"));

    tester.tap_text("Load");
    tester.settle_async(Duration::from_secs(10));

    assert!(tester.has_text("Hello, Ada"), "texts: {:?}", tester.texts());
    assert!(tester.has_text("Status 200"), "texts: {:?}", tester.texts());
    assert!(!tester.texts().iter().any(|t| t.starts_with("Error")));
}

#[test]
fn errors_are_caught_by_the_dart_style_catch_block() {
    let base = server();
    let mut tester = WidgetTester::new(MaterialApp::new().home(UsersPage { base_url: base, path: "/missing".into() }));

    tester.tap_text("Load");
    tester.settle_async(Duration::from_secs(10));

    // The message wraps over several lines, so check the whole screen.
    let texts = tester.texts().join(" ");
    assert!(texts.contains("Error: HttpException") && texts.contains("404"), "texts: {texts:?}");
    assert!(!tester.has_text("Hello, Ada"));
}

// ---------------------------------------------------------------------------
// FutureBuilder
// ---------------------------------------------------------------------------

struct Greeter;

struct GreeterState {
    greeting: Option<Task<String>>,
}

impl StatefulWidget for Greeter {
    type State = GreeterState;
    fn create_state(&self) -> GreeterState {
        GreeterState { greeting: None }
    }
}

impl State for GreeterState {
    type Widget = Greeter;

    fn init_state(&mut self, _widget: &Greeter) {
        self.greeting = Some(Task::new(async {
            crust::delayed(Duration::from_millis(20)).await;
            "Hello from the future".to_string()
        }));
    }

    fn build(&self, context: &mut StateContext<'_, Self>) -> Widget {
        flutter! {
            FutureBuilder(
                future: self.greeting,
                builder: (context, snapshot) {
                    if (snapshot.hasData) {
                        return Text(snapshot.data!);
                    }
                    if (snapshot.hasError) {
                        return Text("failed");
                    }
                    return const CircularProgressIndicator();
                },
            )
        }
    }
}

#[test]
fn future_builder_shows_the_value_when_it_arrives() {
    let mut tester = WidgetTester::new(MaterialApp::new().home(Greeter));
    assert!(!tester.has_text("Hello from the future"));
    tester.settle_async(Duration::from_secs(5));
    assert!(tester.has_text("Hello from the future"), "texts: {:?}", tester.texts());
}
