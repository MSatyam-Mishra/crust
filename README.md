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

## Fonts and text styles

Declare fonts in `pubspec.yaml`, just like Flutter. `#[crust::main]` compiles
them into the app, so they work the same on desktop and Android:

```yaml
crust:
  assets:
    - assets/
  fonts:
    - family: Inter
      fonts:
        - asset: assets/fonts/Inter-Regular.ttf
        - asset: assets/fonts/Inter-Bold.ttf
          weight: 700
        - asset: assets/fonts/Inter-Italic.ttf
          style: italic
```

```rust
flutter! {
    Text("Hello", style: TextStyle(
        fontFamily: "Inter",
        fontSize: 24,
        fontWeight: FontWeight.w700,
        fontStyle: FontStyle.italic,
        decoration: TextDecoration.underline,
        decorationColor: Colors.red,
        letterSpacing: 1.5,
        wordSpacing: 4,
        backgroundColor: Colors.yellow,
        height: 1.4,
    ))
}
// App-wide: ThemeData(fontFamily: "Inter")
// Overflow: Text(longText, maxLines: 1, overflow: TextOverflow.ellipsis)
// SwiftUI: Text("Hi").font(.custom("Inter", size: 24)).italic().underline().kerning(2)
// Runtime:  FontLoader::new("Inter").add_font(bytes).load();
```

Every style type supports `copyWith`, as in Flutter: `TextStyle`, `ThemeData`,
`ColorScheme`, `TextTheme` (plus `apply(...)` and `merge`), `IconThemeData`,
`ButtonStyle` (plus `merge`), `BoxDecoration`, `Border`, `BorderSide`,
`BoxShadow`, `EdgeInsets`, `BorderRadius`, `BoxConstraints`, `MediaQueryData`,
`InputDecoration`, and SwiftUI's `Font` and `Frame`:

```rust
// Flutter syntax
theme: base.copyWith(
    colorScheme: base.colorScheme.copyWith(primary: Colors.red),
    textTheme: base.textTheme.apply(bodyColor: Colors.teal),
),
style: theme.textTheme.bodyLarge.copyWith(color: Colors.blue.withValues(alpha: 0.5)),
padding: EdgeInsets.all(24).copyWith(top: 48),

// Plain Rust: copy_with() then one builder per field
let title = theme.text_theme.title_large.copy_with().font_size(28.0).color(Colors::RED);
```

Weights pick the closest face in the family. If a family has no bold or
italic face, Crust synthesizes one, as Flutter does.

## Assets

Files listed under `crust: assets:` are bundled: next to the executable on
desktop (`crust build`), and inside the APK on Android. Load them with
`Image.asset("assets/logo.png")` or `RootBundle::load_string("assets/data.json")`.

## Safe areas

`MediaQuery.of(context).padding` reports the space taken by the status bar,
gesture bar and notches. `Scaffold`, `AppBar`, `NavigationStack` and
`WindowGroup` handle it automatically. Wrap custom layouts in `SafeArea(child: ...)`.

## Android

Crust apps run on Android with the same code. Crust renders into a
`NativeActivity`, so no Java or Kotlin is involved.

```sh
crust run -d android                  # build, install and launch on a phone/emulator
crust run -d android --split          # install split APKs from an App Bundle, like Google Play

crust build apk                       # one "fat" APK: arm64 + arm + x86_64
crust build apk --split-per-abi       # one APK per architecture
crust build appbundle                 # .aab for Google Play
crust build apks                      # split APK set (.apks): base + per-ABI/density/language splits
crust build apks --universal          # .apks containing one universal APK
crust build apk --arch arm64          # pick architectures (arm64, arm, x86_64)
```

| Output | File | Install with |
|---|---|---|
| Fat APK | `build/android/<name>.apk` | `adb install`, sideloading, other stores |
| Per-ABI APKs | `build/android/<name>-<abi>-release.apk` | `adb install` (pick the device's ABI) |
| App Bundle | `build/android/<name>.aab` | upload to Google Play |
| Split APK set | `build/android/<name>.apks` | `bundletool install-apks`, or `crust run -d android --split` |

Bundles and split APKs use Google's
[bundletool](https://github.com/google/bundletool), which `crust` downloads
once to `~/.crust/tools` (or set `CRUST_BUNDLETOOL` to a local jar).

### Release signing

Builds are signed with the debug key (`~/.android/debug.keystore`) unless you
configure a release key. Google Play requires your own upload key:

```yaml
crust:
  android:
    signing:
      keystore: android/upload-keystore.jks   # relative to the project
      alias: upload
```

Passwords are read only from the environment: `CRUST_KEYSTORE_PASSWORD` and
`CRUST_KEY_PASSWORD` (defaults to the keystore password). Alternatively, set
`CRUST_KEYSTORE` and `CRUST_KEY_ALIAS` too, for CI. Create a key with:

```sh
keytool -genkey -v -keystore android/upload-keystore.jks -keyalg RSA -keysize 2048 -validity 10000 -alias upload
```

Requirements: the Android SDK with an NDK (Android Studio → SDK Manager →
NDK), and a JDK for signing. `crust doctor` checks them. APKs are built
directly with the NDK and SDK build tools (no Gradle), signed with your debug
keystore, and support 16 KB page-size devices.

The entry point must be marked `#[crust::main]` (new projects already are):

```rust
#[crust::main]
fn main() {
    run_app(MyApp);
}
```

Optional `pubspec.yaml` settings:

```yaml
crust:
  android:
    package: com.example.my_app   # default: com.crust.<name>
    label: My App                 # launcher name, default: <name>
```

Supported on Android: touch (tap and drag-to-scroll), the soft keyboard for
text fields, the Back button (pops the `Navigator`, exits at the root),
pause/resume, and high-DPI scaling.

The status and navigation bars are transparent, with dark icons by default.
For dark apps, set `crust: android: system_bar_icons: light`.

Not yet: IME composition for non-Latin input.

## Platform folders

Like Flutter, `crust create` generates a folder per platform with native
configuration you own and can edit:

```
my_app/
├── android/app/src/main/
│   ├── AndroidManifest.xml     # package id, permissions, orientation, label, SDK levels
│   └── res/                    # launcher icons (incl. adaptive), theme, colors
├── windows/runner/
│   ├── Runner.rc               # company, product, copyright, file version -> .exe properties
│   └── resources/app_icon.ico  # .exe, window and taskbar icon
├── linux/
│   ├── my_app.desktop          # launcher entry
│   └── icon.png                # window icon
└── macos/Runner/
    ├── Info.plist              # bundle id, display name, minimum macOS
    └── AppIcon.icns
```

* `version:` in `pubspec.yaml` is injected into every platform at build time
  (Android `versionCode`/`versionName`, the Windows file version, macOS
  `CFBundleShortVersionString`/`CFBundleVersion`).
* `crust create my_app --org com.acme --platforms android,windows` picks the
  organization and the platforms. `crust create .` adds missing platform
  folders to an existing project without touching existing ones.
* `crust icons my_logo.png` regenerates every platform's icons from one square
  PNG (1024px recommended).
* `crust build macos` produces `build/macos/<name>.app`. `crust build linux`
  adds the `.desktop` file and icon next to the binary.
* Projects without an `android/` folder still build; the pubspec settings
  `crust: android: package/label/system_bar_icons` apply only then.
* iOS and web folders will come with those targets.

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
| `flutter create app`       | `crust create app [--syntax] [--platforms] [--org]` | New project (flutter / swift / rust syntax) |
| `flutter create .`         | `crust create . --platforms android` | Add missing platform folders               |
| `flutter run`              | `crust run [--release]`      | Build and run                                      |
| `flutter run -d <device>`  | `crust run -d emulator-5554` | Install and launch on a device or emulator         |
| `flutter build windows`    | `crust build [windows\|macos\|linux]` | Bundle the app into `build/<platform>/`   |
| `flutter build apk`        | `crust build apk [--split-per-abi]` | Signed APK(s) in `build/android/`           |
| `flutter build appbundle`  | `crust build appbundle`      | Signed `.aab` for Google Play                      |
| `flutter install`          | `crust install`              | Install the release APK on a device                |
| `flutter devices`          | `crust devices [--machine]`  | List desktop and Android devices                   |
| `flutter emulators`        | `crust emulators [--launch id]` | List or start Android emulators                 |
| `flutter logs`             | `crust logs`                 | Stream the app's log from a device                 |
| `flutter screenshot`       | `crust screenshot`           | Save a device screenshot                           |
| `flutter pub get`          | `crust pub get`              | Regenerate `Cargo.toml`, fetch dependencies        |
| `flutter pub add http`     | `crust pub add reqwest [--dev]` | Add a crate (latest version) to `pubspec.yaml`  |
| `flutter pub remove http`  | `crust pub remove reqwest`   | Remove a dependency                                |
| `flutter pub upgrade`      | `crust pub upgrade [--major-versions]` | Update locked versions (or constraints)  |
| `flutter pub outdated`     | `crust pub outdated`         | Show newer versions of dependencies                |
| `flutter pub deps`         | `crust pub deps`             | Dependency tree                                    |
| `flutter test`             | `crust test`                 | Run `test/*.rs` widget tests and unit tests        |
| `flutter analyze`          | `crust analyze [--machine]`  | pubspec, platform folder and clippy checks         |
| `dart format`              | `crust format [--check]`     | Format `lib/` and `test/`                          |
| `flutter clean`            | `crust clean`                | Remove build outputs                               |
| `flutter doctor`           | `crust doctor`               | Check the toolchain, Android SDK, VS Code          |
| `flutter config --android-sdk` | `crust config --android-sdk <dir>` | Remember tool locations              |
| `flutter upgrade`          | `crust upgrade`              | Update and reinstall the CLI                       |
|                            | `crust icons image.png`      | Generate every platform's app icons                |
|                            | `crust completion <shell>`   | Shell completions                                  |

## VS Code extension

[extension/](extension/) is the Crust extension for VS Code, similar to the
Flutter and Dart extensions:

- **Crust: New Project**: choose a template, check target platforms (all
  checked by default), then choose a folder, name and organization.
- A **device selector** in the status bar (desktop, Android devices, emulators),
  and **Run / Run (release)** CodeLens above `#[crust::main]`.
- **Lints**: `crust analyze` runs on save and fills the Problems panel.
- **Highlighting** inside `flutter! { }` and `swift! { }`, snippets (`stless`,
  `stful`, `swiftview`, ...), and a pubspec.yaml schema.
- Commands for everything above: pub get/upgrade/outdated/add/remove, build,
  test, format, icons, clean, doctor.

```sh
cd extension
npm install
npm test               # unit, grammar and New Project wizard tests
npm run package        # crust-0.1.0.vsix
code --install-extension crust-0.1.0.vsix
```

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
│   ├── animation.rs    AnimationController, curves, tweens
│   ├── render.rs       RenderObject, hit testing
│   ├── pipeline.rs     build → layout → paint, input dispatch
│   ├── canvas.rs       the painting engine (paths, text, layers)
│   ├── services.rs     the system clipboard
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

## Animations

`AnimationController` drives a value over time. Keep one in your `State`; the
engine ticks every live controller and schedules the next frame for you, so
there is no `vsync` or `TickerProvider` to thread through.

```rust
struct FaderState { controller: AnimationController }

impl State for FaderState {
    type Widget = Fader;

    fn init_state(&mut self, _widget: &Fader) {
        self.controller = AnimationController::new(Duration::from_millis(400));
        self.controller.forward();           // also: reverse, repeat, repeat_reverse, toggle
    }

    fn dispose(&mut self) { self.controller.dispose(); }

    fn build(&self, _context: &mut StateContext<Self>) -> Widget {
        let fade = self.controller.curved(Curve::EaseInOut);
        FadeTransition::new(fade, Text::new("Hello")).into_widget()
    }
}
```

* **Curves**: `Curve::EaseInOut`, `FastOutSlowIn`, `BounceOut`, `ElasticOut`,
  `Cubic(..)`, `Interval(start, end, &curve)`, and the rest of Flutter's set.
* **Tweens**: `controller.drive(Tween::new(begin, end))` interpolates anything
  that implements `Lerp` — `f32`, `Color`, `Offset`, `Size`, `EdgeInsets`,
  `Alignment`, `BorderRadius`, `BoxDecoration`, `Option<T>`.
* **Transitions**: `FadeTransition`, `SlideTransition`, `ScaleTransition`,
  `RotationTransition`, `SizeTransition`, `AlignTransition`, `AnimatedBuilder`,
  and the general `Transform` widget.
* **Implicit animations** own their controller — give them a new value and they
  animate to it: `AnimatedContainer`, `AnimatedOpacity`, `AnimatedPadding`,
  `AnimatedAlign`, `AnimatedSwitcher`, `TweenAnimationBuilder`.
* **Page transitions**: `MaterialApp::new().page_transition(PageTransition::SlideRight)`,
  or per route with `MaterialPageRoute::new(..).transition(..)`. Choose
  `SlideRight`, `SlideUp`, `Fade`, `FadeScale` or `None`.

`Transform`, and so scale and rotation, paints through an offscreen layer, so
text and images transform correctly along with shapes.

In tests, animation time is virtual: `tester.pump_for(Duration::from_millis(150))`
advances it in 16 ms frames and `tester.pump_and_settle()` runs until nothing is
animating, so a slow machine can never change a result.

## Long lists

`ListView::builder` is virtualized: only the items inside the viewport (plus a
250 px cache either side) are ever built, laid out or painted, so the item count
can be arbitrarily large.

```rust
ListView::builder(1_000_000, |_context, index| ListTile::new().title(Text::new(format!("Row {index}"))))
```

Item extents are learned during layout; items not yet seen are assumed to be the
average of the ones already measured, so the scroll extent converges as you
scroll. When every row is the same height, say so and the maths is exact from
the first frame with no measuring at all:

```rust
ListView::builder(n, build_row).item_extent(56.0)
```

`ListView::separated(n, row, separator)` and `.shrink_wrap(true)` (for short
lists that should size to their content) are there too.

## Text selection and the clipboard

`TextField` supports the selection gestures people expect: drag to select,
double press for a word, triple press for everything, shift with the arrow keys
or Home/End to extend, and Ctrl (Cmd on macOS) + A/C/X/V.

```rust
let controller = TextEditingController::with_text("hello world");
controller.set_selection(TextSelection::new(0, 5));
controller.copy();                       // also cut(), paste(), select_all()
Clipboard::set_data("anything");         // the system clipboard, like Flutter's Clipboard
```

The clipboard is the real system one on desktop and on Android (through
`ClipboardManager`). Under `WidgetTester` it is kept inside the process, so
running tests never reads or overwrites the clipboard of whoever runs them.

## Status and roadmap

Crust is an early prototype. Works today: **Windows, macOS and Linux desktop,
and Android**.

The unchecked items below are the honest list of what is missing; each is a
substantial piece of work rather than a loose end.

Next steps, roughly in order:

- [x] Animations (`AnimationController`, curves, tweens, implicit animations,
      transitions, page transitions)
- [x] Virtualized `ListView.builder` (only visible items are built)
- [x] Text selection and clipboard (drag, double/triple press, shift+arrows,
      Ctrl/Cmd + A/C/X/V)
- [x] Android (NativeActivity, touch, soft keyboard, back button)
- [x] Android assets, custom fonts, safe-area insets
- [x] Android App Bundles, split APKs, release signing
- [ ] GPU renderer backend (wgpu + Vello) for large, animated UIs
- [ ] Hot reload
- [ ] Web target (render into a `<canvas>` via WebAssembly; still no DOM widgets)
- [ ] iOS target
- [ ] Android IME composition
- [ ] Full text shaping (complex scripts, emoji, font fallback) and `fonts:` in pubspec
- [ ] Incremental rebuilds and relayout (only dirty subtrees)
- [ ] Accessibility

[tiny-skia]: https://github.com/RazrFalcon/tiny-skia
[fontdue]: https://github.com/mooman219/fontdue
[winit]: https://github.com/rust-windowing/winit
[softbuffer]: https://github.com/rust-windowing/softbuffer
