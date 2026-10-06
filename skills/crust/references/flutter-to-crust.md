# Porting a Flutter app

The tree, the widgets and the lifecycle are the same. What changes is the
language underneath: ownership instead of a garbage collector, `Result`
instead of exceptions, and closures that have to say what they capture.

## The vocabulary

| Flutter / Dart | Crust |
|---|---|
| `pubspec.yaml` | `crust.yaml` |
| `flutter pub get` | `crust pkg get` |
| `flutter run` | `crust run` |
| `flutter build apk` | `crust build apk` |
| `lib/main.dart` | `lib/main.rs` |
| `StatelessWidget` | `impl StatelessWidget for MyWidget` |
| `StatefulWidget` + `State<T>` | `impl StatefulWidget` (with `type State`) + `impl State` |
| `createState()` | `create_state()` |
| `initState`, `dispose`, `didUpdateWidget` | `init_state`, `dispose`, `did_update_widget` |
| `setState(() { count++; })` | `context.set_state(\|s\| s.count += 1)` |
| `widget.title` | `context.widget().title` |
| `Theme.of(context)` | `Theme::of(context)` |
| `Navigator.of(context).push(MaterialPageRoute(builder: ...))` | `Navigator::of(context).push(MaterialPageRoute::new(...))` |
| `Future<T>` | `Task<T>`, or any `async` block |
| `FutureBuilder` | `FutureBuilder::new(task, \|context, snapshot\| ...)` |
| `Http()` | `Http::new()` |
| `Timer`, `Future.delayed` | `delayed(Duration::from_millis(300)).await` |
| `compute()` | `compute(\|\| heavy())` |
| `debugPrint` | `crust::debug_print!` |
| `DateTime.now()` / `Stopwatch` | `crust::time::Instant::now()` |
| an `.arb` file | any Rust i18n crate, added with `crust pkg add` |

## What the compiler will make you decide

**Who owns this?** Dart passes references around freely. In Crust a closure
that outlives `build` must own what it uses:

```rust
let title = self.title.clone();
move || navigator.push(MaterialPageRoute::new(move |_context| DetailPage { title: title.clone() }))
```

Cloning a `String` or an `Rc` per callback is cheap; do it and move on.

**Where does this error go?** There are no exceptions. A call that can fail
returns `Result`, and `?` passes it up:

```rust
let response = Http::new().get(url).await.map_err(|e: HttpException| e.to_string())?;
```

**Is this shared?** State that two widgets change is `Rc<RefCell<T>>`, or —
better — lives in one state higher up and is changed through a callback passed
down, which is the Flutter answer too.

## An order that works

1. `crust create my_app` and get it running empty.
2. Port `main.dart` — the root widget and the theme.
3. Port one screen at a time, deepest first: a screen with no children ports
   without stubs.
4. Turn each `StatefulWidget` into the pair (widget struct, state struct),
   moving `initState` into `init_state` and every `setState` into
   `context.set_state`.
5. Replace `Future`s with `Task`, `http`/`http` calls with `Http`, and
   `SharedPreferences` with a file under `crust::paths`.
6. Port the tests: `WidgetTester` takes the same shape as Flutter's.
7. `crust analyze` and `crust test` after each screen, not at the end.

If a screen fights the borrow checker, write it with `flutter!` first — the
macro takes Dart's shape — and turn it into builders later.

## What is not there

HTTP, pickers and the clipboard are missing in the browser build. There are no
platform channels: a plugin is an ordinary Rust crate, and anything
platform-specific is `#[cfg(target_os = "...")]` inside it.
