# Crust 🦀

**A Flutter-style UI framework for Rust.** Widgets, `StatefulWidget`/`setState`,
`MaterialApp`, `Scaffold`, `pubspec.yaml`, `crust run`: if you know Flutter,
you already know Crust. You can also write UI in **SwiftUI** syntax or in plain Rust.

Crust has **its own rendering engine**. It does not use a webview, HTML or
native OS widgets: like Flutter, it lays out and paints every pixel itself, so
apps look identical on every platform.

## Write UI in the syntax you like

The same engine and widgets can be written three ways, and you can mix them
freely, even within one file.

**Flutter syntax** (`flutter!`), the default:

```rust
use crust::material::*;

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
                            Text("${self.counter}", style: Theme.of(context).textTheme.headlineMedium),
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
```

**SwiftUI syntax** (`swift!`):

```rust
use crust::swiftui::*;

impl State for ContentViewState {
    type Widget = ContentView;

    fn build(&self, context: &mut StateContext<Self>) -> Widget {
        swift! {
            NavigationStack {
                List {
                    Section("Profile") {
                        TextField("Your name", text: $self.name)
                        Toggle("Notifications", isOn: $self.notify)
                    }
                    ForEach(self.items) { item in
                        NavigationLink(item) { Text("Details for {item}").font(.title2) }
                    }
                    Button("Add") { self.items.append("New".to_string()) }
                }
                .navigationTitle("Settings")
            }
        }
    }
}
```

**Plain Rust** (builders, no macros):

```rust
use crust::material::*;

Scaffold::new()
    .app_bar(AppBar::new().title(Text::new(&context.widget().title)))
    .body(Center::new(Column::new(children![
        Text::new("You have pushed the button this many times:"),
        Text::new(self.counter.to_string()).style(theme.text_theme.headline_medium),
    ])))
    .floating_action_button(
        FloatingActionButton::new(Icon::new(Icons::ADD))
            .on_pressed(context.set_state(|s| s.counter += 1)),
    )
    .into_widget()
```

The macros run at compile time and expand to the plain-Rust calls, so every
style is fully type-checked and has zero runtime cost. Pick a syntax per
project with `crust create my_app --syntax flutter|swift|rust`.

### Flutter syntax rules

| You write (Dart style)                          | Crust generates                                          |
|-------------------------------------------------|----------------------------------------------------------|
| `Center(child: Text("Hi"))`                     | `Center::new(Text::new("Hi"))`                           |
| `SizedBox(height: 16)`                          | `SizedBox::new().height(16.0)` (ints become `f32`)       |
| `Colors.deepPurple`, `MainAxisAlignment.center` | `Colors::DEEP_PURPLE`, `MainAxisAlignment::CENTER`       |
| `EdgeInsets.symmetric(horizontal: 8)`           | `EdgeInsets::symmetric(0.0, 8.0)`                        |
| `onPressed: null`                               | builder omitted, so the button is disabled               |
| `[a, if (x) b, for (t in items) c, ...more]`    | a `Vec<Widget>` (collection if/for, spread)              |
| `() { ... }`, `(context) => Page()`             | `move` closures                                          |
| `setState(() { self.count++; })`                | `state.set_state(\|s\| s.count += 1)`                    |
| `widget.title`                                  | the widget's field (cloned)                              |
| `"Hi $name, ${self.count} items"`               | `format!(...)`                                           |
| `cond ? a : b`                                  | `if cond { a } else { b }`                               |
| `ListView.builder(itemCount:, itemBuilder:)`    | an item list (the builder can use `self` and `context`)  |
| `Navigator.of(context).push(...)` in a callback | works: `context` is captured as a `ContextHandle`        |

State fields are `self.field` (Dart's `this.field`). The build method's
parameter must be named `context`. Anything that isn't Dart-style, such as a
Rust expression, `vec![]` or `format!`, passes through unchanged.

### SwiftUI syntax rules

* Views in a `{ }` block need no separators, just like a view builder.
* `.member` shorthand is resolved from context: `.font(.title)`,
  `.foregroundColor(.blue)`, `VStack(alignment: .leading)`, `.padding(.horizontal, 8)`,
  `.frame(maxWidth: .infinity)`, `.buttonStyle(.borderedProminent)`.
* `$self.field` is a two-way `Binding` to a state field (`TextField`, `Toggle`).
* Closures that touch `self` (button actions, `.onTapGesture`) update the state
  and rebuild, like `@State`.
* String interpolation uses `{expr}`, because Rust's tokenizer cannot read Swift's `\(expr)`.
* Views: `VStack` `HStack` `ZStack` `List` `Section` `Form` `ScrollView` `Group`
  `NavigationStack` `NavigationLink` `Text` `Button` `Toggle` `TextField`
  `SecureField` `Image(systemName:)` `Label` `Spacer` `Divider` `Circle`
  `Rectangle` `RoundedRectangle` `Capsule` `Ellipse` `Color.x` `ForEach` `WindowGroup`.

## Getting started

```sh
# 1. Install the CLI (from this repository)
cargo install --path crates/crust_cli

# 2. Check your setup
crust doctor

# 3. Create and run an app (Flutter syntax by default)
crust create my_app            # or: --syntax swift / --syntax rust
cd my_app
crust run
```

## A Crust project

```
my_app/
├── pubspec.yaml      # name, version, dependencies, assets  ← the source of truth
├── lib/
│   └── main.rs       # your app (like lib/main.dart)
├── assets/           # files bundled with the app
└── Cargo.toml        # GENERATED from pubspec.yaml — never edit
```

`pubspec.yaml` works like Flutter's. Dependencies are Rust crates, written with
Dart-style constraints:

```yaml
name: my_app
description: "A new Crust project."
publish_to: 'none'
version: 1.0.0+1

environment:
  rust: '>=1.80'

dependencies:
  crust:
    sdk: crust            # the framework itself, like `flutter: sdk: flutter`
  rand: ^0.8.5            # a crate from crates.io
  serde:
    version: ^1.0
    features: [derive]
  my_widgets:
    path: ../my_widgets   # a local package
  cool_lib:
    git:
      url: https://github.com/someone/cool_lib
      ref: main

dev_dependencies:

crust:
  assets:
    - assets/
```

## The `crust` CLI

| Flutter                    | Crust                        | What it does                                       |
|----------------------------|------------------------------|----------------------------------------------------|
| `flutter create app`       | `crust create app [--syntax]`| New project (flutter / swift / rust syntax)        |
| `flutter run`              | `crust run [--release]`      | Build and run                                      |
| `flutter build windows`    | `crust build [windows]`      | Bundle exe + assets into `build/<platform>/`       |
| `flutter pub get`          | `crust pub get`              | Regenerate `Cargo.toml`, fetch dependencies        |
| `flutter pub add http`     | `crust pub add reqwest`      | Add a crate (latest version) to `pubspec.yaml`     |
| `flutter pub remove http`  | `crust pub remove reqwest`   | Remove a dependency                                |
| `flutter test`             | `crust test`                 | Run tests                                          |
| `flutter clean`            | `crust clean`                | Remove build outputs                               |
| `flutter doctor`           | `crust doctor`               | Check the toolchain                                |

## Flutter → Crust cheat sheet

| Flutter (Dart)                                   | Crust (Rust)                                                   |
|--------------------------------------------------|----------------------------------------------------------------|
| `import 'package:flutter/material.dart';`        | `use crust::material::*;`                                      |
| `runApp(MyApp())`                                | `run_app(MyApp)`                                               |
| `class X extends StatelessWidget`                | `impl StatelessWidget for X`                                   |
| `class X extends StatefulWidget` + `State<X>`    | `impl StatefulWidget for X` + `impl State for XState`          |
| `setState(() => _counter++)`                     | `context.set_state(\|s\| s.counter += 1)`                      |
| `widget.title`                                   | `context.widget().title`                                       |
| `Text('Hi', style: TextStyle(fontSize: 20))`     | `Text::new("Hi").style(TextStyle::new().font_size(20.0))`      |
| `Column(children: [a, b])`                       | `Column::new(children![a, b])`                                 |
| `Padding(padding: EdgeInsets.all(8), child: c)`  | `Padding::new(EdgeInsets::all(8.0), c)`                        |
| `Colors.blue`, `Icons.add`                       | `Colors::BLUE`, `Icons::ADD`                                   |
| `Theme.of(context).textTheme.headlineMedium`     | `Theme::of(context).text_theme.headline_medium`                |
| `Navigator.of(context).push(MaterialPageRoute(builder: (c) => Page()))` | `Navigator::of(context).push(MaterialPageRoute::new(\|_\| Page))` |
| `onPressed: null` (disabled)                     | omit `.on_pressed(...)`                                        |
| `ValueKey(id)`                                   | `widget.into_widget().with_key(ValueKey(id))`                  |
| `flutter_test` / `WidgetTester`                  | `crust::testing::WidgetTester`                                 |

Named arguments become builder methods; required ones are constructor
arguments. Rust needs a concrete type for `build`'s return value, so finish
with `.into_widget()`; the `children![]` macro does it for lists.

## Widgets

**Layout:** `Container`, `Padding`, `Center`, `Align`, `SizedBox`,
`ConstrainedBox`, `Row`, `Column`, `Flex`, `Expanded`, `Flexible`, `Spacer`,
`Stack`, `Positioned`, `IndexedStack`, `SingleChildScrollView`, `ListView`
(`::new` and `::builder`)

**Painting:** `Text`, `DefaultTextStyle`, `Icon` (vector icons, no font
needed), `Image::asset` / `Image::memory` (PNG), `DecoratedBox`, `ColoredBox`,
`Opacity`, `ClipRect`, `ClipRRect`, `CustomPaint`

**Interaction:** `GestureDetector`, `MouseRegion`, `IgnorePointer`, `EditableText`

**SwiftUI (`crust::swiftui`):** `VStack`, `HStack`, `ZStack`, `List`, `Section`,
`NavigationStack`, `NavigationLink`, `Button`, `Toggle`, `TextField`, `Image(systemName:)`,
`Label`, shapes, `WindowGroup`, and the `View` modifiers (`.padding()`, `.font()`,
`.frame()`, `.foregroundColor()`, `.background()`, `.cornerRadius()`, `.tint()`, …)

**Material 3:** `MaterialApp`, `Scaffold`, `AppBar`, `ElevatedButton`,
`FilledButton`, `OutlinedButton`, `TextButton`, `IconButton`,
`FloatingActionButton`, `InkWell`, `Material`, `Card`, `ListTile`, `Divider`,
`CircleAvatar`, `Checkbox`, `Switch`, `TextField`, `Tooltip`, `Theme`/`ThemeData`/
`ColorScheme::from_seed`, `Navigator` (push, pop, named routes)

**State and data:** `StatefulWidget`, `Provider<T>` (inherited data),
`Builder`, `MediaQuery`, `TextEditingController`, `RootBundle` (assets)

## Testing

Widget tests drive the real engine (build, layout, paint, hit testing and
input) with no window:

```rust
use crust::testing::WidgetTester;

#[test]
fn counter_increments() {
    let mut tester = WidgetTester::new(MyApp);
    assert!(tester.has_text("0"));
    tester.tap_at(Offset::new(376.0, 716.0));   // the FAB
    assert!(tester.has_text("1"));
    tester.screenshot("counter.png").unwrap();   // golden image
}
```

The tester also supports `tap_text`, `enter_text`, `send_key`, `scroll_at`
and `hover`. See [crates/crust/tests/widget_test.rs](crates/crust/tests/widget_test.rs).

## Architecture

```
 Widget tree          Element identity + State        Render tree              Engine
 (immutable config)   (framework.rs)                  (render.rs, widgets/*)   (pipeline.rs, canvas.rs)
 ─────────────────    ─────────────────────────       ─────────────────────    ────────────────────────
 MaterialApp          state stored by                 RenderFlex               layout (BoxConstraints)
  └ Scaffold    ──►   (parent, slot | Key, type) ──►   └ RenderPadding    ──►  paint → Canvas → pixels
     └ Column         set_state → rebuild                 └ RenderParagraph      hit test → taps, hover,
                                                                                 scroll, keyboard focus
```

* **Widgets** are immutable and cheap (`Rc`). Every `set_state` rebuilds the
  widget tree from the root. `State` objects survive because each element is
  identified by its position (or `Key`) and type. States that leave the tree
  are disposed.
* **Render objects** follow Flutter's box protocol: constraints go down, sizes
  come up, parents position children.
* **The engine** rasterizes with [tiny-skia] (anti-aliased vector paths) and
  [fontdue] (glyphs). Windows come from [winit], and pixels reach the screen
  through [softbuffer]. All drawing goes through `Canvas`, so a GPU backend
  (wgpu/Vello) can be swapped in without touching widgets.

```
crates/
├── crust/          the framework  (package:flutter)
│   ├── framework.rs    widgets, State, BuildContext, keys
│   ├── render.rs       RenderObject, hit testing
│   ├── pipeline.rs     build → layout → paint, input dispatch
│   ├── canvas.rs       the painting engine
│   ├── widgets/        core widgets
│   ├── material/       Material 3 widgets and theming
│   ├── swiftui.rs      SwiftUI-style views and modifiers
│   └── testing.rs      WidgetTester
├── crust_macros/   the flutter! and swift! syntax front-ends (compile time)
└── crust_cli/      the `crust` tool (flutter tool)
examples/
├── counter/        the Flutter counter template, in flutter! syntax
├── todo/           plain-Rust syntax: TextField, ListView, Checkbox, dark mode, routes
└── settings/       swift! syntax: NavigationStack, List, Toggle, bindings
```

## Status and roadmap

Crust is an early prototype. Works today: **Windows, macOS and Linux desktop**.

Next steps, roughly in order:

- [ ] GPU renderer backend (wgpu + Vello) for large, animated UIs
- [ ] Animations (`AnimationController`, implicit animations, page transitions)
- [ ] Hot reload
- [ ] Web target (render into a `<canvas>` via WebAssembly; still no DOM widgets)
- [ ] Android and iOS targets
- [ ] Full text shaping (complex scripts, emoji, font fallback) and `fonts:` in pubspec
- [ ] Incremental rebuilds and relayout (only dirty subtrees)
- [ ] Virtualized `ListView.builder`, text selection and clipboard, accessibility

[tiny-skia]: https://github.com/RazrFalcon/tiny-skia
[fontdue]: https://github.com/mooman219/fontdue
[winit]: https://github.com/rust-windowing/winit
[softbuffer]: https://github.com/rust-windowing/softbuffer
