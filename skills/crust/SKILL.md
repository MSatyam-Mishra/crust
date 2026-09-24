---
name: crust
description: Write, run, test and debug apps with Crust, the Flutter-style UI framework for Rust (crust.yaml, `crust run`, StatelessWidget/StatefulWidget/State, the flutter! and swift! macros). Use for any work in a Crust project, when asked to build a cross-platform Rust UI, or when porting a Flutter or SwiftUI app to Rust.
---

# Building apps with Crust

Crust is a UI framework for Rust with Flutter's shape: a tree of widgets, a
`State` object per stateful widget, `set_state` to change it, and one codebase
for Windows, macOS, Linux, Android, iOS and the browser. It draws every pixel
itself with its own engine — no webview, no DOM, no native controls — so a
screen looks the same everywhere.

If you know Flutter, you already know the shape of this. The differences that
matter are in [Rules that are easy to get wrong](#rules-that-are-easy-to-get-wrong).

## Getting oriented in a project

```
my_app/
├── crust.yaml         name, dependencies, assets, fonts — the source of truth
├── lib/main.rs        the app
├── test/              widget tests
├── assets/            images, fonts
├── android/ ios/ web/ windows/ macos/ linux/
├── Cargo.toml         GENERATED from crust.yaml — never edit it
└── build/             output of `crust build`
```

`crust.yaml` is the manifest; `Cargo.toml` is generated from it by
`crust pkg get`. Edit the yaml, never the toml. A folder is a Crust project if
it has a `crust.yaml` (older projects may still have `pubspec.yaml`, which is
read with a warning).

## The commands

```sh
crust create my_app             # new project (--template, --syntax, --platforms)
crust run                       # build and run on this machine
crust run -d <device>           # an Android device, an emulator, or `chrome`
crust run --watch               # rebuild and restart when a file changes
crust test                      # widget tests in test/
crust analyze                   # clippy plus Crust's own checks
crust format                    # rustfmt over lib/ and test/
crust build windows|macos|linux|apk|appbundle|ios|web
crust pkg add rand              # edit crust.yaml and fetch (also: get, remove, upgrade, outdated, deps)
crust doctor                    # what is installed and what is missing
```

Run these instead of `cargo` directly: they regenerate `Cargo.toml` from
`crust.yaml` first. `crust cargo <args>` reaches cargo when you really need it.

## A whole app

This is the complete contents of `lib/main.rs` for a counter — every Crust app
has this shape. It is checked by the compiler; see `examples/counter.rs`.

```rust
use crust::material::*;

#[crust::main]
fn main() {
    run_app(MyApp);
}

struct MyApp;

impl StatelessWidget for MyApp {
    fn build(&self, _context: &mut BuildContext) -> Widget {
        MaterialApp::new()
            .title("Counter")
            .theme(ThemeData::new().color_scheme(ColorScheme::from_seed(Colors::DEEP_PURPLE)))
            .home(HomePage { title: "Counter".into() })
            .into_widget()
    }
}

struct HomePage {
    title: String,
}

impl StatefulWidget for HomePage {
    type State = HomePageState;

    fn create_state(&self) -> HomePageState {
        HomePageState { count: 0 }
    }
}

struct HomePageState {
    count: i32,
}

impl State for HomePageState {
    type Widget = HomePage;

    fn build(&self, context: &mut StateContext<Self>) -> Widget {
        let theme = Theme::of(context);

        Scaffold::new()
            .app_bar(AppBar::new().title(Text::new(&context.widget().title)))
            .body(Center::new(
                Column::new(children![
                    Text::new("You have pushed the button this many times:"),
                    Text::new(self.count.to_string()).style(theme.text_theme.headline_medium),
                ])
                .main_axis_alignment(MainAxisAlignment::Center),
            ))
            .floating_action_button(
                FloatingActionButton::new(Icon::new(Icons::ADD))
                    .on_pressed(context.set_state(|state| state.count += 1)),
            )
            .into_widget()
    }
}
```

Three types do the work:

* **`StatelessWidget`** — `build(&self, context: &mut BuildContext) -> Widget`.
  Everything it shows comes from its own fields.
* **`StatefulWidget`** — declares `type State` and `create_state()`. The widget
  itself is immutable configuration; the state outlives rebuilds.
* **`State`** — `build(&self, context: &mut StateContext<Self>) -> Widget`, plus
  optional `init_state(&mut self, widget: &W)`, `dispose(&mut self)`, and
  `save`/`restore` for [hot reload](references/testing.md#keeping-state-across-a-reload).

## Changing state

`context.set_state(|s| ...)` returns a callback to hand to a button:

```rust
FloatingActionButton::new(Icon::new(Icons::ADD))
    .on_pressed(context.set_state(|state| state.count += 1))
```

To change state from somewhere that is not a callback argument — a timer, an
animation listener, a finished request — take a handle first:

```rust
let handle = context.state_handle();
spawn(async move {
    let users = fetch_users().await;
    handle.set_state(move |state| state.users = users);
});
```

Only the widget that called `set_state` is rebuilt, so a change deep in a
screen costs what it changed, not what is on the screen.

## Three syntaxes, one engine

Plain Rust builders are the base. `flutter! { }` and `swift! { }` are macros
that expand at compile time into exactly those builder calls, so they are
type-checked and cost nothing at runtime. Mix them freely, even in one file:

```rust
fn build(&self, context: &mut StateContext<Self>) -> Widget {
    flutter! {
        return Scaffold(
            appBar: AppBar(title: Text("Counter")),
            body: Center(child: Text("${self.count}")),
        );
    }
}
```

**Write plain Rust unless asked otherwise.** Reach for `flutter!` when porting
Dart, or when the person asks for it. See
[references/flutter-and-swiftui-syntax.md](references/flutter-and-swiftui-syntax.md).

## Rules that are easy to get wrong

1. **`use crust::material::*;`** brings in everything — widgets, layout,
   colours, `run_app`, async, http. One glob is the normal import.
2. **End a build with `.into_widget()`.** Builders return concrete types;
   `Widget` is what `build` returns.
3. **`children![a, b, c]`** for lists of children, not `vec![]` — it converts
   each item to a `Widget`.
4. **`#[crust::main]`** on `fn main`, always. It generates the Android entry
   point and compiles in the fonts declared in `crust.yaml`.
5. **`crust::time::Instant`, never `std::time::Instant`** — the std one panics
   in a browser. It is in the prelude, so plain `Instant::now()` is right.
6. **`crust::debug_print!` instead of `println!`** when the line should also
   appear in a browser's console (`println!` reaches a terminal and logcat).
7. **Never edit `Cargo.toml`** — add dependencies with `crust pkg add`, which
   edits `crust.yaml` and regenerates it.
8. **Dispose what you create.** An `AnimationController` made in `init_state`
   is disposed in `dispose`.
9. **`Theme::of(context)`** inside `build` for colours and text styles; do not
   hard-code hex values in widgets.
10. **Long work goes to `spawn`, `compute` or `delayed`**, never
    `std::thread::sleep` on the UI thread.

## Where to look next

| Question | File |
|---|---|
| Which widget, and what can it do? | [references/widgets.md](references/widgets.md) |
| shadcn/ui, Material, Cupertino — which to import, and the shadcn API | [references/design-systems.md](references/design-systems.md) |
| Animation, futures, HTTP, timers, navigation | [references/state-and-async.md](references/state-and-async.md) |
| Android, iOS, web, desktop, assets, fonts, permissions | [references/platforms.md](references/platforms.md) |
| Widget tests, pixels, debug tools, performance | [references/testing.md](references/testing.md) |
| Every CLI command and flag | [references/cli.md](references/cli.md) |
| `flutter!` and `swift!` in detail | [references/flutter-and-swiftui-syntax.md](references/flutter-and-swiftui-syntax.md) |
| Porting a Flutter app | [references/flutter-to-crust.md](references/flutter-to-crust.md) |
| It does not compile, or it looks wrong | [references/troubleshooting.md](references/troubleshooting.md) |

Complete, compiling programs live in [examples/](examples/): `counter.rs`,
`list_and_scroll.rs`, `forms.rs`, `networking.rs`, `navigation.rs`,
`animation.rs`, `shadcn.rs`. They are compiled by the repository's own checks,
so they are current.

## Finishing a change

Before saying a change is done:

```sh
crust analyze     # clippy and the project checks
crust test        # the widget tests
crust run         # it starts, and the screen is what was asked for
```
