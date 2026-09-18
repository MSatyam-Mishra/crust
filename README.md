# Crust 🦀

**A Flutter-style UI framework for Rust.** Widgets, `StatefulWidget`/`set_state`,
`MaterialApp`, `Scaffold`, `pubspec.yaml`, `crust run` — if you know Flutter,
you already know Crust.

Crust has **its own rendering engine**. It does not use a webview, HTML or
native OS widgets: like Flutter, it lays out and paints every pixel itself, so
apps look identical on every platform.

```rust
use crust::material::*;

fn main() {
    run_app(MyApp);
}

struct MyApp;

impl StatelessWidget for MyApp {
    fn build(&self, _context: &mut BuildContext) -> Widget {
        MaterialApp::new()
            .title("Crust Demo")
            .theme(ThemeData::new().color_scheme(ColorScheme::from_seed(Colors::DEEP_PURPLE)))
            .home(MyHomePage { title: "Crust Demo Home Page".into() })
            .into_widget()
    }
}

struct MyHomePage { title: String }

impl StatefulWidget for MyHomePage {
    type State = MyHomePageState;
    fn create_state(&self) -> MyHomePageState { MyHomePageState { counter: 0 } }
}

struct MyHomePageState { counter: i32 }

impl State for MyHomePageState {
    type Widget = MyHomePage;

    fn build(&self, context: &mut StateContext<Self>) -> Widget {
        let theme = Theme::of(context);
        Scaffold::new()
            .app_bar(AppBar::new()
                .background_color(theme.color_scheme.inverse_primary)
                .title(Text::new(&context.widget().title)))
            .body(Center::new(
                Column::new(children![
                    Text::new("You have pushed the button this many times:"),
                    Text::new(self.counter.to_string()).style(theme.text_theme.headline_medium),
                ])
                .main_axis_alignment(MainAxisAlignment::Center),
            ))
            .floating_action_button(
                FloatingActionButton::new(Icon::new(Icons::ADD))
                    .on_pressed(context.set_state(|state| state.counter += 1)),
            )
            .into_widget()
    }
}
```

## Getting started

```sh
# 1. Install the CLI (from this repository)
cargo install --path crates/crust_cli

# 2. Check your setup
crust doctor

# 3. Create and run an app
crust create my_app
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
| `flutter create app`       | `crust create app`           | New project from the counter template              |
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
`Opacity`, `ClipRect`, `CustomPaint`

**Interaction:** `GestureDetector`, `MouseRegion`, `EditableText`

**Material 3:** `MaterialApp`, `Scaffold`, `AppBar`, `ElevatedButton`,
`FilledButton`, `OutlinedButton`, `TextButton`, `IconButton`,
`FloatingActionButton`, `InkWell`, `Material`, `Card`, `ListTile`, `Divider`,
`CircleAvatar`, `Checkbox`, `Switch`, `TextField`, `Theme`/`ThemeData`/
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
│   └── testing.rs      WidgetTester
└── crust_cli/      the `crust` tool (flutter tool)
examples/
├── counter/        the classic Flutter counter, ported line by line
└── todo/           TextField, ListView, Checkbox, Switch, dark mode, named routes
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
