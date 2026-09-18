//! The `flutter!` syntax, driven end-to-end through the widget tester.

use crust::material::*;
use crust::testing::WidgetTester;

fn snapshot(tester: &WidgetTester, name: &str) {
    if let Ok(dir) = std::env::var("CRUST_SCREENSHOTS") {
        tester.screenshot(std::path::Path::new(&dir).join(format!("{name}.png"))).unwrap();
    }
}

// --- The Flutter counter template, in Flutter syntax ---------------------------

struct MyApp;

impl StatelessWidget for MyApp {
    fn build(&self, context: &mut BuildContext) -> Widget {
        flutter! {
            MaterialApp(
                title: "Flutter Demo",
                theme: ThemeData(
                    colorScheme: ColorScheme.fromSeed(seedColor: Colors.deepPurple),
                    useMaterial3: true,
                ),
                home: const MyHomePage(title: "Flutter Demo Home Page"),
            )
        }
    }
}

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
        flutter! {
            return Scaffold(
                appBar: AppBar(
                    backgroundColor: Theme.of(context).colorScheme.inversePrimary,
                    title: Text(widget.title),
                ),
                body: Center(
                    child: Column(
                        mainAxisAlignment: MainAxisAlignment.center,
                        children: <Widget>[
                            const Text("You have pushed the button this many times:"),
                            Text(
                                "${self.counter}",
                                style: Theme.of(context).textTheme.headlineMedium,
                            ),
                        ],
                    ),
                ),
                floatingActionButton: FloatingActionButton(
                    onPressed: () {
                        setState(() {
                            self.counter++;
                        });
                    },
                    tooltip: "Increment",
                    child: const Icon(Icons.add),
                ),
            );
        }
    }
}

#[test]
fn flutter_counter_template() {
    let mut tester = WidgetTester::new(MyApp);
    assert!(tester.has_text("Flutter Demo Home Page"), "texts: {:?}", tester.texts());
    assert!(tester.has_text("0"));
    assert_eq!(tester.window_title().as_deref(), Some("Flutter Demo"));
    let fab = Offset::new(420.0 - 16.0 - 28.0, 760.0 - 16.0 - 28.0);
    tester.tap_at(fab);
    tester.tap_at(fab);
    assert!(tester.has_text("2"), "texts: {:?}", tester.texts());
    tester.hover(fab);
    assert!(tester.has_text("Increment"), "tooltip shows on hover");
    snapshot(&tester, "flutter_counter");
}

// --- Navigation, lists, collection-if/for, text fields ----------------------------

struct TodoApp;

impl StatelessWidget for TodoApp {
    fn build(&self, context: &mut BuildContext) -> Widget {
        flutter! {
            MaterialApp(
                home: TodoPage(),
                routes: {
                    "/about": (context) => AboutPage(),
                },
            )
        }
    }
}

struct AboutPage;

impl StatelessWidget for AboutPage {
    fn build(&self, context: &mut BuildContext) -> Widget {
        flutter! {
            Scaffold(
                appBar: AppBar(title: Text("About")),
                body: Center(child: Text("Made with Crust")),
            )
        }
    }
}

struct TodoPage;

impl StatefulWidget for TodoPage {
    type State = TodoState;
    fn create_state(&self) -> TodoState {
        TodoState { controller: TextEditingController::new(), todos: vec![], show_done: true }
    }
}

#[derive(Clone)]
struct Todo {
    title: String,
    done: bool,
}

struct TodoState {
    controller: TextEditingController,
    todos: Vec<Todo>,
    show_done: bool,
}

impl TodoState {
    fn add(&mut self) {
        let title = self.controller.text();
        if !title.is_empty() {
            self.todos.push(Todo { title, done: false });
            self.controller.clear();
        }
    }
}

impl State for TodoState {
    type Widget = TodoPage;

    fn build(&self, context: &mut StateContext<Self>) -> Widget {
        flutter! {
            final remaining = self.todos.iter().filter(|t| !t.done).count();
            return Scaffold(
                appBar: AppBar(
                    title: Text("Todos ($remaining left)"),
                    actions: [
                        IconButton(
                            icon: Icon(Icons.info),
                            onPressed: () => Navigator.of(context).pushNamed("/about"),
                        ),
                    ],
                ),
                body: Column(
                    crossAxisAlignment: CrossAxisAlignment.stretch,
                    children: [
                        Padding(
                            padding: EdgeInsets.all(16),
                            child: Row(children: [
                                Expanded(
                                    child: TextField(
                                        controller: self.controller,
                                        decoration: InputDecoration(hintText: "New todo"),
                                    ),
                                ),
                                SizedBox(width: 8),
                                FilledButton(
                                    onPressed: () => setState(() => self.add()),
                                    child: Text("Add"),
                                ),
                            ]),
                        ),
                        if (self.todos.isEmpty) Padding(
                            padding: EdgeInsets.symmetric(horizontal: 16),
                            child: Text("Nothing to do!"),
                        ),
                        for (final todo in self.todos) if (self.show_done || !todo.done) Text(todo.title),
                        TextButton(
                            onPressed: () => setState(() { self.show_done = !self.show_done; }),
                            child: Text(self.show_done ? "Hide done" : "Show done"),
                        ),
                        Expanded(
                            child: ListView.builder(
                                itemCount: self.todos.length,
                                itemBuilder: (context, index) {
                                    final todo = &self.todos[index];
                                    return ListTile(
                                        leading: Checkbox(
                                            value: todo.done,
                                            onChanged: (value) => setState(() {
                                                self.todos[index].done = value;
                                            }),
                                        ),
                                        title: Text("#${index + 1}: ${todo.title}"),
                                    );
                                },
                            ),
                        ),
                    ],
                ),
            );
        }
    }
}

#[test]
fn flutter_todo_app() {
    let mut tester = WidgetTester::new(TodoApp);
    assert!(tester.has_text("Todos (0 left)"), "texts: {:?}", tester.texts());
    assert!(tester.has_text("Nothing to do!"));

    tester.tap_text("New todo");
    tester.enter_text("Write docs");
    tester.tap_text("Add");
    assert!(tester.has_text("Todos (1 left)"), "texts: {:?}", tester.texts());
    assert!(tester.has_text("Write docs"), "collection-for item");
    assert!(tester.has_text("#1: Write docs"), "ListView.builder item");
    assert!(!tester.has_text("Nothing to do!"), "collection-if hides the placeholder");

    // Tick the checkbox in the ListView.builder row.
    let row = tester.find_text("#1: Write docs").unwrap();
    tester.tap_at(Offset::new(36.0, row.center().dy));
    assert!(tester.has_text("Todos (0 left)"), "texts: {:?}", tester.texts());

    tester.tap_text("Hide done");
    assert!(!tester.has_text("Write docs"), "texts: {:?}", tester.texts());
    assert!(tester.has_text("Show done"));
    snapshot(&tester, "flutter_todo");

    // Named route via Navigator.of(context) captured in a closure.
    tester.tap_at(Offset::new(420.0 - 4.0 - 20.0, 32.0));
    assert!(tester.has_text("Made with Crust"), "texts: {:?}", tester.texts());
}
