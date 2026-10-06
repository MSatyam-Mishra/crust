# The `flutter!` and `swift!` macros

Both are compile-time macros that expand into the plain-Rust builder calls.
Nothing is interpreted at runtime, everything is type-checked, and the three
styles mix in one file. Write plain Rust by default; reach for these when
porting Dart or Swift, or when asked.

## `flutter!`

```rust
fn build(&self, context: &mut StateContext<Self>) -> Widget {
    flutter! {
        return Scaffold(
            appBar: AppBar(title: Text(widget.title)),
            body: Center(
                child: Column(
                    mainAxisAlignment: MainAxisAlignment.center,
                    children: <Widget>[
                        const Text("You have pushed the button this many times:"),
                        Text("${self.count}", style: Theme.of(context).textTheme.headlineMedium),
                    ],
                ),
            ),
            floatingActionButton: FloatingActionButton(
                onPressed: () { setState(() { self.count++; }); },
                tooltip: "Increment",
                child: const Icon(Icons.add),
            ),
        );
    }
}
```

| You write (Dart style) | What it becomes |
|---|---|
| `Center(child: Text("Hi"))` | `Center::new(Text::new("Hi"))` |
| `SizedBox(height: 16)` | `SizedBox::new().height(16.0)` — ints become `f32` |
| `Colors.deepPurple`, `MainAxisAlignment.center` | `Colors::DEEP_PURPLE`, `MainAxisAlignment::CENTER` |
| `EdgeInsets.symmetric(horizontal: 8)` | `EdgeInsets::symmetric(0.0, 8.0)` |
| `onPressed: null` | the builder is omitted, so the button is disabled |
| `[a, if (x) b, for (t in items) c, ...more]` | a `Vec<Widget>`, with collection-if, collection-for and spread |
| `() { ... }`, `(context) => Page()` | `move` closures |
| `setState(() { self.count++; })` | `state.set_state(\|s\| s.count += 1)` |
| `widget.title` | the widget's field, cloned |
| `"Hi $name, ${self.count} items"` | `format!(...)` |
| `cond ? a : b` | `if cond { a } else { b }` |
| `ListView.builder(itemCount:, itemBuilder:)` | a virtualized list; the builder can use `self` and `context` |
| `Navigator.of(context).push(...)` inside a callback | works — `context` is captured as a `ContextHandle` |
| `onPressed: () async { ... }` | the body runs as a task |
| `await http.get("/users")` | `.await`, a failed `Result` thrown to `catch` |
| `try { } on HttpException catch (e) { } finally { }` | error handling inside `async` callbacks |
| `{"page": 1, "tags": ["a"]}` | a JSON value, for query parameters and bodies |
| `snapshot.data!` | `…clone().unwrap()` |

State fields are `self.field`. The `build` parameter must be named `context`.
Anything that is not Dart-shaped — a Rust expression, `vec![]`, `format!` —
passes straight through.

## `swift!`

```rust
use crust::swiftui::*;

fn build(&self, context: &mut StateContext<Self>) -> Widget {
    swift! {
        VStack(spacing: 12) {
            Text("Tapped {self.count} times")
                .font(.headline)
            Button("Tap me") { self.count += 1 }
            Toggle("Dark mode", isOn: $self.dark)
        }
        .padding()
    }
}
```

* Views in a `{ }` block need no separators, like a view builder.
* `.member` shorthand resolves from context: `.font(.title)`,
  `.foregroundColor(.blue)`, `VStack(alignment: .leading)`,
  `.frame(maxWidth: .infinity)`, `.buttonStyle(.borderedProminent)`.
* `$self.field` is a two-way binding for `TextField` and `Toggle`.
* Closures that touch `self` update the state and rebuild, like `@State`.
* Interpolation is `{expr}`, not `\(expr)` — Rust's tokenizer cannot read the
  Swift form.
* Views: `VStack` `HStack` `ZStack` `List` `Section` `Form` `ScrollView`
  `Group` `NavigationStack` `NavigationLink` `Text` `Button` `Toggle`
  `TextField` `SecureField` `Image(systemName:)` `Label` `Spacer` `Divider`
  `Circle` `Rectangle` `RoundedRectangle` `Capsule` `Ellipse` `Color.x`
  `ForEach` `WindowGroup`.

## Choosing

Plain Rust is the base and the one to write by default: it is what the macros
become, and it is what compiler errors talk about. If a macro's expansion is
ever unclear, write that part in builders — the two can sit side by side in the
same `build`.
