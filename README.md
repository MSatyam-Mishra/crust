# Crust 🦀

**A Flutter-style UI framework for Rust.** Widgets, `StatefulWidget`/`setState`,
`MaterialApp`, `Scaffold`, `crust.yaml`, `crust run`: if you know Flutter,
you already know Crust. You can also write UI in **SwiftUI** syntax or in plain Rust.

Crust has **its own rendering engine**. It does not use a webview, HTML or
native OS widgets: like Flutter, it lays out and paints every pixel itself, so
apps look identical on every platform.

## Write UI in the syntax you like

Crust is Rust, so the first way to write a screen is plain Rust: builders,
`impl State`, no macros. On top of that sit two macros, `flutter!` and
`swift!`, which expand at compile time to exactly these calls — so pick
whichever reads best, and mix them freely, even within one file.

**Plain Rust** (builders, no macros):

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
            .title("Crust Demo")
            .theme(ThemeData::new().color_scheme(ColorScheme::from_seed(Colors::DEEP_PURPLE)))
            .home(MyHomePage { title: "Crust Demo Home Page".into() })
            .into_widget()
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

    // Runs again every time `set_state` is called.
    fn build(&self, context: &mut StateContext<Self>) -> Widget {
        let theme = Theme::of(context);

        Scaffold::new()
            .app_bar(
                AppBar::new()
                    .background_color(theme.color_scheme.inverse_primary)
                    .title(Text::new(&context.widget().title)),
            )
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

The same `build` body, in the other two syntaxes — everything around it stays
exactly as above.

**Flutter syntax** (`flutter!`), what `crust create` writes by default:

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

The macros run at compile time and expand to the plain-Rust calls above, so
every style is fully type-checked and has zero runtime cost. Pick a syntax per
project with `crust create my_app --syntax rust|flutter|swift`.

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
| `onPressed: () async { ... }`                   | the body runs as a task; errors are reported like Dart   |
| `await dio.get("/users")`                       | `.await`, with a failed `Result` thrown to `catch`       |
| `try { } on DioException catch (e) { } finally { }` | error handling inside `async` callbacks              |
| `{"page": 1, "tags": ["a"]}`                    | a JSON value (`serde_json`), for query parameters and bodies |
| `snapshot.data!`                                | `…clone().unwrap()`                                      |
| `response.data[0]["name"]`                      | JSON indexing; interpolation prints it unquoted          |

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

Crust comes with the compiler it builds with, the way Flutter comes with Dart.
Unpack it, put its `bin` folder on your `PATH`, and that is the install —
nothing is copied anywhere else on the machine.

**Download** the archive for your system from
[Releases](https://github.com/MSatyam-Mishra/crust/releases):

| System | Archive | Unpack with |
|---|---|---|
| Windows | `crust_windows_<version>.zip` | Explorer, or `Expand-Archive crust_windows_<version>.zip -DestinationPath C:\dev` |
| macOS | `crust_macos_<version>.zip` | `unzip crust_macos_<version>.zip -d ~/dev` |
| Linux | `crust_linux_<version>.tar.xz` | `tar -xJf crust_linux_<version>.tar.xz -C ~/dev` |

Each one unpacks to a single `crust/` folder, about 3 MB, with the `crust`
command already built inside it.

**Or clone it**, which works the same way — the first command builds the tool:

```sh
git clone https://github.com/MSatyam-Mishra/crust.git
```

**The folder to add to `PATH` is the SDK's `bin`** — the one holding `crust`
and `crust.bat`:

| System              | Add this                                                 |
|---------------------|----------------------------------------------------------|
| Windows             | `C:\path\to\crust\bin`                                   |
| macOS, Linux        | `/path/to/crust/bin`                                     |

```sh
# macOS, Linux (put it in ~/.zshrc or ~/.bashrc to keep it)
export PATH="$PATH:/path/to/crust/bin"
```

```powershell
# Windows PowerShell, for this account, permanently
[Environment]::SetEnvironmentVariable(
    "Path", $env:Path + ";C:\path\to\crust\bin", "User")
```

Then open a new terminal, so it picks the change up. On fish:
`fish_add_path /path/to/crust/bin`. On macOS and Linux, if the launcher is not
executable after unpacking: `chmod +x /path/to/crust/bin/crust`.

Then:

```sh
crust doctor                   # says what is there and what is missing
crust create my_app            # asks what kind of project to make
cd my_app
crust run
```

The first `crust` command builds the tool itself, and installs Rust if the
machine has none — into `bin/cache/rust` inside the SDK, touching nothing else
on the system. A Rust that is already installed is used as it is.

```sh
crust rust                     # which Rust is being used, and where it is
crust rust install             # put Crust's own Rust in the SDK and use that
crust rust update              # bring it up to the version this Crust pins
crust cargo <args>             # run cargo from it (Flutter's `flutter dart`)
```

`cargo install --path crates/crust_cli` still works if you would rather have
`crust` on your `PATH` the Rust way; the SDK's `bin` folder is what makes it
work without one.

### Project types

`crust create` asks what kind of project you want, the way `flutter create
--template` chooses one. Pass `--template` (`-t`) to skip the question:

| Template   | What you get                                                    |
|------------|-----------------------------------------------------------------|
| `app`      | The counter app: one screen, a button and state (the default)   |
| `empty`    | One screen that says hello, and nothing else                    |
| `skeleton` | A list, a details page, settings and a shared theme             |
| `game`     | A game loop, a canvas and one-tap controls                      |
| `package`  | A library for other Crust apps: `lib/lib.rs`, no platform folders |
| `plugin`   | A package with a different implementation on each platform      |
| `wear`     | A Wear OS watch app: round-screen layout, large tap targets      |
| `tv`       | An Android TV app: rows of cards, overscan margins              |

```sh
crust create my_app -t skeleton
crust create my_game -t game
crust create my_widgets -t package        # no android/, windows/, ... folders
crust create my_watch -t wear             # android/ only, watch manifest
```

`app` and `empty` come in all three syntaxes (`--syntax flutter|swift|rust`);
the others are written in the `flutter!` syntax, and since all three mix in one
app you can rewrite any part of them. Each type picks sensible platforms
(`--platforms` overrides): everything for an application, `android` for a watch
or TV app, none for a package.

A package or plugin has no `lib/main.rs`, so there is nothing to run: `crust
test` checks it, and apps depend on it by path:

```yaml
dependencies:
  my_widgets:
    path: ../my_widgets
```

## Fonts and text styles

Declare fonts in `crust.yaml`, just like Flutter. `#[crust::main]` compiles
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

### Shaping, scripts and emoji

Text is shaped, not measured letter by letter: Crust asks the font how to draw
the string, using [rustybuzz] (a Rust port of HarfBuzz). That is what every
writing system needs, and it is what makes ordinary Latin text look right too:

* **Kerning and ligatures** — `AV` closes up, `ff` and `fi` join.
* **Scripts that join or reorder** — Arabic letters take their initial, medial
  and final shapes; Indic syllables reorder; marks sit where the font says.
* **Right-to-left and mixed text** — Hebrew and Arabic run the other way, and a
  line that mixes them with English is ordered by the Unicode bidi algorithm.
* **Languages with no spaces** — Chinese, Japanese and Thai wrap at the places
  the Unicode line breaking algorithm allows, never inside a word and never
  before a closing bracket or a full stop.
* **Font fallback** — anything the app's own font cannot draw (emoji, Chinese,
  Arabic) is looked up in the system's other fonts, once, and kept.
* **Colour emoji** — fonts that store emoji as pictures (Android, macOS, most
  Linux systems) draw them in colour; fonts that store them as coloured
  outlines (Windows) do too. What neither can be read from is drawn as an
  ordinary outline rather than as nothing.

Shaping costs more than adding up widths, so shaped runs and laid-out
paragraphs are both kept: see [What a frame costs](#what-a-frame-costs).

```rust
use crust::text::{shape, measure_text};

let run = shape("Hello 🙂", &TextStyle::new().font_size(20.0));
for glyph in &run.glyphs {
    // which font, which glyph in it, where it goes, and the byte it came from
    println!("{} {} at {:.1} (byte {})", glyph.face, glyph.id, glyph.x, glyph.cluster);
}
let width = measure_text("Hello", &TextStyle::new());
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

Optional `crust.yaml` settings:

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

* `version:` in `crust.yaml` is injected into every platform at build time
  (Android `versionCode`/`versionName`, the Windows file version, macOS
  `CFBundleShortVersionString`/`CFBundleVersion`).
* `crust create my_app --org com.acme --platforms android,windows` picks the
  organization and the platforms. `crust create .` adds missing platform
  folders to an existing project without touching existing ones.
* `crust icons my_logo.png` regenerates every platform's icons from one square
  PNG (1024px recommended).
* `crust build macos` produces `build/macos/<name>.app`. `crust build linux`
  adds the `.desktop` file and icon next to the binary.
* Projects without an `android/` folder still build; the crust.yaml settings
  `crust: android: package/label/system_bar_icons` apply only then.
* iOS and web folders will come with those targets.

## A Crust project

```
my_app/
├── crust.yaml      # name, version, dependencies, assets  ← the source of truth
├── lib/
│   └── main.rs       # your app (like lib/main.dart)
├── assets/           # files bundled with the app
└── Cargo.toml        # GENERATED from crust.yaml — never edit
```

`crust.yaml` works like Flutter's. Dependencies are Rust crates, written with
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
| `flutter create app`       | `crust create app [-t template] [--syntax] [--platforms] [--org]` | New project; asks the type when `-t` is left out |
| `flutter create .`         | `crust create . --platforms android` | Add missing platform folders               |
| `flutter run`              | `crust run [--release]`      | Build and run                                      |
| `flutter run -d <device>`  | `crust run -d emulator-5554` | Install and launch on a device or emulator         |
| `flutter build windows`    | `crust build [windows\|macos\|linux]` | Bundle the app into `build/<platform>/`   |
| `flutter build web`        | `crust build web`            | WebAssembly + a page in `build/web/`               |
| `flutter build ios`        | `crust build ios`            | An `.app` in `build/ios/` (on a Mac)               |
| `flutter run -d chrome`    | `crust run -d chrome`        | Build, serve on localhost and open a browser       |
| `flutter build apk`        | `crust build apk [--split-per-abi]` | Signed APK(s) in `build/android/`           |
| `flutter build appbundle`  | `crust build appbundle`      | Signed `.aab` for Google Play                      |
| `flutter install`          | `crust install`              | Install the release APK on a device                |
| `flutter devices`          | `crust devices [--machine]`  | List desktop and Android devices                   |
| `flutter emulators`        | `crust emulators [--launch id]` | List or start Android emulators                 |
| `flutter logs`             | `crust logs`                 | Stream the app's log from a device                 |
| `flutter screenshot`       | `crust screenshot`           | Save a device screenshot                           |
| `flutter pub get`          | `crust pkg get`              | Regenerate `Cargo.toml`, fetch dependencies        |
| `flutter pub add http`     | `crust pkg add reqwest [--dev]` | Add a crate (latest version) to `crust.yaml`  |
| `flutter pub remove http`  | `crust pkg remove reqwest`   | Remove a dependency                                |
| `flutter pub upgrade`      | `crust pkg upgrade [--major-versions]` | Update locked versions (or constraints)  |
| `flutter pub outdated`     | `crust pkg outdated`         | Show newer versions of dependencies                |
| `flutter pub deps`         | `crust pkg deps`             | Dependency tree                                    |
| `flutter test`             | `crust test`                 | Run `test/*.rs` widget tests and unit tests        |
| `flutter analyze`          | `crust analyze [--machine]`  | crust.yaml, platform folder and clippy checks         |
| `dart format`              | `crust format [--check]`     | Format `lib/` and `test/`                          |
| `flutter clean`            | `crust clean`                | Remove build outputs                               |
| `flutter doctor`           | `crust doctor`               | Check the toolchain, Android SDK, VS Code          |
| `flutter config --android-sdk` | `crust config --android-sdk <dir>` | Remember tool locations              |
| `flutter upgrade`          | `crust upgrade`              | Update and reinstall the CLI                       |
| `flutter dart`             | `crust cargo <args>`         | Run cargo from the toolchain Crust builds with     |
|                            | `crust rust`                 | Which Rust is being used, and where it is          |
|                            | `crust rust install\|update` | Put Crust's own Rust in the SDK, or update it      |
|                            | `crust icons image.png`      | Generate every platform's app icons                |
|                            | `crust completion <shell>`   | Shell completions                                  |

## Cutting a release

```sh
python tools/package-sdk.py          # the archive for this platform, into dist/
```

It builds the `crust` command, lays the SDK out as it will be unpacked —
`bin/`, `crates/`, `skills/`, `examples/`, the licences, `INSTALL.md` — and
writes `crust_<system>_<version>.zip` (or `.tar.xz` on Linux) with the command
already built inside, so the first thing a downloader runs is instant. About
3 MB.

The binary in each archive is built on the platform it is for, so all three
come from [.github/workflows/release.yml](.github/workflows/release.yml):
push a tag and Windows, macOS and Linux runners each test, check the
documented examples, package, and attach their archive with a checksum to the
GitHub release.

```sh
git tag v0.1.0 && git push origin v0.1.0
```

## For AI agents

[skills/](skills/) is what an agent needs in order to write Crust that
compiles: [`skills/crust/SKILL.md`](skills/crust/SKILL.md) carries the model, a
complete app and the rules that are easy to get wrong, with reference files
beside it for widgets, state and async, the platforms, testing, the CLI, the
`flutter!` and `swift!` macros, porting from Flutter, and troubleshooting.

It is plain Markdown in the [Agent Skills](https://code.claude.com/docs/en/skills)
format, so anything that reads files can use it. Claude Code, Codex, Cursor and
Copilot each find it through a file of their own — `CLAUDE.md`, `AGENTS.md`,
`.cursor/rules/crust.mdc`, `.github/copilot-instructions.md` — all of which say
the same thing: read the skill.

Every program the skill shows is compiled against this framework, so what an
agent copies is what the compiler accepts:

```sh
python tools/check-skill-examples.py
```

## VS Code extension

[extension/](extension/) is the Crust extension for VS Code, similar to the
Flutter and Dart extensions:

- **Crust: New Project**: choose a template, check target platforms (all
  checked by default), then choose a folder, name and organization.
- A **device selector** in the status bar (desktop, Android devices, emulators),
  and **Run / Run (release)** CodeLens above `#[crust::main]`.
- **Lints**: `crust analyze` runs on save and fills the Problems panel.
- **Highlighting** inside `flutter! { }` and `swift! { }`, snippets (`stless`,
  `stful`, `swiftview`, ...), and a crust.yaml schema.
- Commands for everything above: pub get/upgrade/outdated/add/remove, build,
  test, format, icons, clean, doctor.
- **Crust Dracula**, a colour theme, and **Crust Icons**, a file icon theme,
  in [extension-themes/](extension-themes/) — an extension of their own, so the
  colours can be installed without the tooling.
  [Sweet Dracula](https://github.com/PROxZIMA/sweet-dracula) (MIT) with the
  orange from Crust's own icon in place of its purple, over surfaces a quarter
  darker. Keywords, declarations, constants and macros
  walk one orange ramp, and nested brackets, Markdown headings, the terminal
  and the window's own surfaces walk it too — VS Code paints every colour flat,
  so a stepped ramp is as close to a gradient as a theme can get. Tuned for
  Rust, Dart, Swift, Kotlin, JavaScript, TypeScript, HTML, CSS, YAML and TOML,
  including rust-analyzer's semantic tokens.

```sh
cd extension
npm install
npm test               # unit, grammar and New Project wizard tests
npm run package        # crust-0.3.0.vsix
code --install-extension crust-0.3.0.vsix

cd ../extension-themes
npm install
npm test               # the palette, the ramps, and every icon mapping
npm run package        # crust-themes-0.1.0.vsix
code --install-extension crust-themes-0.1.0.vsix
```

Then `Ctrl+K Ctrl+T` → **Crust Dracula**, and *File Icon Theme* → **Crust Icons**.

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

## Networking

`crust::http` is a [Dio](https://pub.dev/packages/dio)-style client: base
options, interceptors, cancellation, upload and download progress, multipart
form data and JSON responses. Requests run on background threads, so `await`
never blocks the UI.

```rust
let dio = Dio::with_options(
    BaseOptions::new()
        .base_url("https://api.example.com")
        .connect_timeout(Duration::from_secs(5))
        .header("authorization", "Bearer …"),
);
dio.interceptors().add(LogInterceptor::new());

let response = dio.get("/users").query_parameters(json!({"page": 1})).await?;
let users: Vec<User> = response.data_as()?;          // serde
println!("{}", response.data[0]["name"]);            // or dynamic JSON
```

In the Flutter syntax it reads like Dart:

```rust
onPressed: () async {
    try {
        final response = await dio.post("/posts", data: {"title": "Hi"});
        setState(() { self.id = response.data["id"].clone(); });
    } on DioException catch (e) {
        setState(() { self.error = "${e}"; });
    }
}
```

| Dio (Dart)                                   | Crust                                                     |
|----------------------------------------------|-----------------------------------------------------------|
| `Dio(BaseOptions(baseUrl: ...))`             | `Dio::with_options(BaseOptions::new().base_url(...))`     |
| `dio.get(path, queryParameters: {...})`      | `dio.get(path).query_parameters(json!({...}))`            |
| `dio.post(path, data: {...})`                | `dio.post(path).data(json!({...}))` (or `.json(&value)`)  |
| `dio.download(url, path, onReceiveProgress:)`| `dio.download(url, path).on_receive_progress(...)`        |
| `FormData.fromMap({...})`, `MultipartFile`   | the same, with `.field(...)` / `.file(...)` builders      |
| `CancelToken()` / `token.cancel()`           | `CancelToken::new()` / `token.cancel()`                   |
| `InterceptorsWrapper(onRequest: ...)`        | `InterceptorsWrapper::new().on_request(...)`              |
| `e.type == DioExceptionType.badResponse`     | `e.kind() == DioExceptionType::BadResponse`               |

`response.data` is a `serde_json::Value`, so `response.data["a"][0]` works;
`response.data_as::<T>()` deserializes into your own types, and
`response.bytes()` gives the raw body.

## Images

```rust
Image::network("https://example.com/cat.jpg").fit(BoxFit::Cover).width(200.0)
Image::asset("assets/logo.png")
Image::file(picked.path)            // e.g. from the image picker
Image::memory(bytes)
```

PNG, JPEG, GIF, WebP and BMP decode on a background thread, honouring the EXIF
orientation of camera photos. Network and file images rebuild the widget when
they arrive; `loading_builder` and `error_builder` cover the states in between,
exactly like Flutter. Decoded images are cached (100 MB by default,
`ImageCache::clear()` empties it), and `cache_width` keeps large photos small in
memory. `AssetImage`, `NetworkImage`, `FileImage` and `MemoryImage` are the
providers behind them.

## Picking images and files

`crust::picker` covers the `image_picker` and `file_picker` packages:

```rust
let picker = ImagePicker::new();
if let Some(photo) = picker.pick_image().source(ImageSource::Camera).max_width(1200.0).await? {
    state.set_state(move |s| s.photo = Some(photo.path.clone()));
}

let result = FilePicker::platform().pick_files().r#type(FileType::Custom)
    .allowed_extensions(["pdf", "docx"]).allow_multiple(true).await?;
```

Desktop opens the system file dialog; Android opens the photo picker, document
picker or camera. Files chosen on Android are copied into the app's cache, so
`XFile::path` is always a real, readable path. `FilePicker::save_file` and
`get_directory_path` are there too. `crust::paths` provides the directories
(`temporary_directory`, `application_documents_directory`, …), like
`path_provider`.

Android pickers need `dev.crust.CrustActivity` in
`android/app/src/main/AndroidManifest.xml` (new projects get it; `crust build`
warns if an older project still uses `android.app.NativeActivity`).

## Async

Crust runs futures on the UI thread, like Dart's event loop:

```rust
crust::spawn(async move {                       // an unawaited Future
    let data = crust::compute(|| expensive()).await;   // a background thread
    crust::delayed(Duration::from_millis(300)).await;  // Future.delayed
    handle.set_state(move |s| s.data = Some(data));
});
```

`Task<T>` is a shared handle to a running future; `FutureBuilder` builds UI from
its `AsyncSnapshot` (`has_data`, `data`, `error`), just like Flutter. In tests,
`tester.settle_async(timeout)` runs futures to completion and
`tester.wait_for(timeout, |t| ...)` waits for a condition.

## Tables

`Table` is the layout primitive (`FixedColumnWidth`, `FlexColumnWidth`,
`IntrinsicColumnWidth`, `FractionColumnWidth`, `TableBorder`, row decorations),
and `DataTable` is the Material table on top of it: sortable headings,
selection checkboxes, numeric columns and per-cell taps. `PaginatedDataTable`
adds paging over a `DataTableSource`.

```rust
DataTable::new(
    vec![
        DataColumn::new(Text::new("Name")).on_sort(|column, ascending| { /* … */ }),
        DataColumn::new(Text::new("Age")).numeric(true),
    ],
    people.iter().map(|p| DataRow::new(vec![
        DataCell::new(Text::new(&p.name)),
        DataCell::new(Text::new(p.age.to_string())),
    ])).collect::<Vec<_>>(),
)
.sort_column_index(0)
```

Wrap a wide table in `SingleChildScrollView::new(table).scroll_direction(Axis::Horizontal)`;
scrolling works with the wheel, shift+wheel and sideways swipes.

## Widgets

**Layout:** `Container`, `Padding`, `Center`, `Align`, `SizedBox`,
`ConstrainedBox`, `Row`, `Column`, `Flex`, `Expanded`, `Flexible`, `Spacer`,
`Stack`, `Positioned`, `IndexedStack`, `SingleChildScrollView`, `ListView`
(`::new` and `::builder`)

**Painting:** `Text`, `DefaultTextStyle`, `Icon` (vector icons, no font
needed), `Image` (`asset`, `network`, `file`, `memory`), `RawImage`,
`DecoratedBox`, `ColoredBox`, `Opacity`, `ClipRect`, `ClipRRect`, `CustomPaint`

**Tables:** `Table`, `TableRow`, `TableCell`, `TableBorder`, column widths

**Interaction:** `GestureDetector`, `MouseRegion`, `IgnorePointer`, `EditableText`

**SwiftUI (`crust::swiftui`):** `VStack`, `HStack`, `ZStack`, `List`, `Section`,
`NavigationStack`, `NavigationLink`, `Button`, `Toggle`, `TextField`, `Image(systemName:)`,
`Label`, shapes, `WindowGroup`, and the `View` modifiers (`.padding()`, `.font()`,
`.frame()`, `.foregroundColor()`, `.background()`, `.cornerRadius()`, `.tint()`, …)

**Material 3:** `MaterialApp`, `Scaffold`, `AppBar`, `ElevatedButton`,
`FilledButton`, `OutlinedButton`, `TextButton`, `IconButton`,
`FloatingActionButton`, `InkWell`, `Material`, `Card`, `ListTile`, `Divider`,
`CircleAvatar`, `Checkbox`, `Switch`, `TextField`, `Tooltip`,
`CircularProgressIndicator`, `LinearProgressIndicator`, `DataTable`,
`PaginatedDataTable`, `Theme`/`ThemeData`/`ColorScheme::from_seed`,
`Navigator` (push, pop, named routes)

**State and data:** `StatefulWidget`, `Provider<T>` (inherited data),
`Builder`, `FutureBuilder`, `MediaQuery`, `TextEditingController`,
`RootBundle` (assets)

## Packages: crustpack.store

**The index is itself a Crust app.** [crustpack.store](crustpack.store) — the
site, not just the folder — is compiled to WebAssembly and draws into a canvas
with the same widgets any Crust app uses, built with `shadcn_ui`. It fetches
the index and each package's README through the browser and renders the
Markdown as widgets rather than as HTML.


[crustpack.store](crustpack.store) is the package index — what pub.dev is to
Flutter. It holds no code: a package lives in its author's own Git repository,
and the index says where. `crust pkg add` turns a name into a Git dependency
and puts it in your `crust.yaml`.

```sh
crust pkg search charts        # what is there
crust pkg info crust_charts    # what it is, and how to add it
crust pkg add crust_charts     # writes the entry and fetches it
```

That last one adds:

```yaml
dependencies:
  crust_charts:
    git: https://github.com/someone/crust_charts.git
    tag: v0.2.1
```

and from then on the index is out of the picture: `crust pkg get` and every
build after it go straight to Git, so a registry that is down can stop you
finding a new package but never stop a project building.

`crust pkg add <name>` looks in three places, in order: the packages this SDK
ships, then crustpack.store, then crates.io. It says which one it used.

**Publishing** is a tag in your own repository and a pull request adding one
small YAML file. `crust pkg publish` checks what the index will check, writes
the portable `Cargo.toml` a Git dependency needs, and prints the entry to
submit — see [crustpack.store/PUBLISHING.md](crustpack.store/PUBLISHING.md).

Point the command at a different index — a fork, or a company's own — with
`CRUSTPACK_REGISTRY`:

```sh
export CRUSTPACK_REGISTRY=file:///srv/our-packages/index.json
```

## Design systems

Material comes with the framework. The other design systems are packages the
SDK ships, under [packages/ui](packages/ui) — depend on one by name and import
it instead of `crust::material`:

```yaml
dependencies:
  crust:
    sdk: crust
  shadcn_ui:
    sdk: crust
```

`crust pkg add shadcn_ui` writes that for you. `sdk: crust` means "a package
this SDK carries": the command looks for it under the SDK's `packages/`
folder, the way `sdk: flutter` finds `flutter_test`.

### shadcn_ui

[shadcn/ui](https://ui.shadcn.com) — its tokens, its sizes and its components,
drawn by Crust's own renderer. No web view, no CSS, no React: a button is 36
logical pixels tall with 16 either side and an 8-pixel radius because that is
what `h-9 px-4 rounded-md` compiles to.

![shadcn_ui](packages/ui/shadcn/doc/gallery-light.png)

```rust
use shadcn_ui::*;

Shadcn::light(Center::new(
    Card::new(children![
        CardHeader::new().title("Login").description("Enter your email to sign in."),
        CardContent::new(children![
            Input::new().label("Email").placeholder("m@example.com"),
            Input::new().label("Password").password(),
        ]),
        CardFooter::new(children![Button::new("Sign in").block().on_pressed(sign_in)]).stretch(),
    ])
    .width(360.0),
))
```

`Button`, `Input` (also exported as `TextField`), `Textarea`, `Label`,
`Table`, `DataTable` (checkbox column, sortable headings, row actions),
`Card`, `Badge`, `Alert`, `Separator`, `Checkbox`, `Switch`, `Tabs`,
`Avatar`, `Progress` and `Skeleton`, in a light and a dark theme with shadcn's
palette converted from oklch. The package re-exports the core widget set too, so
`use shadcn_ui::*;` is the only import a file needs. See
[packages/ui/shadcn](packages/ui/shadcn), and run the gallery with:

```sh
cd packages/ui/shadcn/example && crust run
```

[packages/ui/cupertino](packages/ui/cupertino) is planned and empty; its
README says what it needs.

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

## Text areas

A field is one line by default. `max_lines` is the whole difference between a
text field and a text area:

```rust
TextField::new().controller(notes.clone())           // one line; Enter submits
TextField::new().controller(notes.clone()).max_lines(None)          // grows
TextField::new().controller(notes.clone()).max_lines(Some(6))       // to six
TextField::new().controller(notes.clone()).min_lines(3)             // starts at three
```

Anything but `Some(1)` and the field wraps at its own width instead of
scrolling sideways, Enter puts in a new line rather than submitting, the up and
down arrows move the caret between lines keeping the column it was aiming for,
Home and End go to the ends of the line the caret is on (Ctrl with them to the
ends of the text), and pasting keeps the line breaks it was given. Selection,
dragging and copying work across lines.

`max_lines(None)` grows for as long as the text does; `max_lines(Some(n))`
stops at `n` and scrolls inside to follow the caret.

In the SwiftUI syntax it is the axis, as it is in SwiftUI:

```rust
TextField::new("Notes", notes.clone()).axis(Axis::Vertical).line_limit(6)
TextEditor::new(notes.clone()).min_lines(3)
```

An obscured field is a password, so it stays one line whatever was asked for.

## Typing, and input methods

A `TextField` takes keys on a desktop and brings up the keyboard on a phone.
Keyboards do more than send keys, though: they *compose*. A phone keyboard
shows the word it thinks you are typing, a Chinese or Japanese keyboard turns
letters into characters, a handwriting panel proposes what it read — and none
of that is settled until it is committed.

Crust follows that conversation on every platform: Windows, macOS and Linux
through the system input method, Android through an `InputConnection`. Text
being composed is shown underlined, replaced as the keyboard changes its mind,
and settled when it commits.

`TextEditingController` exposes the same steps, which is also how a test can
act like a keyboard:

```rust
controller.set_composing_text("にほん", 1);   // underlined, not settled
assert_eq!(controller.composing(), Some(TextRange::new(0, 3)));
controller.commit_text("日本");               // settled
controller.delete_surrounding_text(1, 0);     // the keyboard's backspace
controller.end_composing();                   // it gave up on the word
```

## Accessibility

An app describes itself to whatever the platform uses to read screens —
Narrator on Windows, VoiceOver on macOS, Orca on Linux — through
[AccessKit]. Most of it is automatic: text is read as it is written, a button
knows it is a button and takes its name from its label, a checkbox reports
whether it is checked, a text field reports its label and its contents (and a
password field reports bullets, not the password).

Describe a widget by hand when what it draws does not say what it is:

```rust
// An icon button's tooltip is its name already, but anything can be labelled.
Semantics::new(Container::new().width(40.0).height(40.0).color(swatch))
    .label("Selected colour")
    .role(SemanticsRole::Image)

// Decoration nothing should read out:
Semantics::hidden(divider)

// A row read as one sentence rather than as its pieces:
Semantics::new(row).label("Inbox, 3 new messages").merge()
```

`Semantics` also carries `value`, `hint`, `checked`, `selected`, `enabled`,
`range` (for sliders), and the actions `on_tap`, `on_increase` and
`on_decrease`, which is how a screen reader presses a button or changes a
value without a pointer.

Nothing is described until something asks: the engine starts building the
description when the platform says an assistive technology is listening, and
stops when it goes away.

**In tests**, the same description is what `tester.semantics()` returns, so what
a screen reader would say is something you can assert on:

```rust
let tree = tester.semantics();
assert_eq!(tree.by_role(SemanticsRole::Button)[0].spoken_label(), "Continue");
assert_eq!(tree.by_role(SemanticsRole::CheckBox)[0].properties.checked, Some(true));
```

Android is not covered yet: it needs Android's own accessibility bridge rather
than AccessKit, so an Android app still builds its description but nothing
reads it.

## What a frame costs

A change costs what it changed, not what is on the screen. `set_state` rebuilds
the widget that called it and lays out the path from the root down to it;
everything else keeps the render objects and the sizes it already had. A frame
in which nothing changed is not drawn at all.

Measured on a 120-row list of icons and two-line text
([performance_test.rs](crates/crust/tests/performance_test.rs)):

| Frame                                     | Cost      |
|-------------------------------------------|-----------|
| Rebuild the whole screen                  | 0.11 ms   |
| Paint it                                  | 0.24 ms   |
| `set_state` in one row                    | 0.007 ms  |
| Rebuild the same screen with no text in it| 0.09 ms   |

### The same app, in Flutter and in Crust

One app — a 500-row list of icons and two-line text, with an animation running
and a counter changing every frame — written twice, once with Flutter 3.44 and
once with Crust, and then run on each platform in turn: Windows against
Windows, Android against Android, Chrome against Chrome. Both apps walk through
the same phases (idle, animating, scrolling a 500-row list, then quiet) and
report their own build and raster times; CPU and memory come from the operating
system. CPU is a percentage of one core.

**Windows** — release builds, same machine. Startup is timed from the process
starting to its window being on the screen.

|                                 | Crust       | Flutter  |
|---------------------------------|-------------|----------|
| App on disk                     | **4.5 MB**  | 27.0 MB  |
| Launch to a window with content | **65 ms**   | 277 ms   |
| Memory, idle                    | **26 MB**   | 82 MB    |
| Memory, peak while scrolling    | **28 MB**   | 153 MB   |
| Threads                         | **8**       | 89       |
| CPU, animating                  | **9.4 %**   | 15.9 %   |
| CPU, scrolling                  | **9.0 %**   | 41.1 %   |
| CPU, on the screen doing nothing| **0.0 %**   | 0.6 %    |
| Frames per second, animating    | 60          | 60       |
| Frames per second, scrolling    | **60**      | 52       |
| Build per frame, animating      | **0.14 ms** | 1.45 ms  |
| Build per frame, scrolling      | **0.16 ms** | 4.33 ms  |
| Raster per frame                | 0.58 ms     | **0.48 ms** |
| Raster per frame (GPU backend)  | **0.03 ms** | 0.48 ms  |
| A code change reaching the screen | 2.8 s     | **0.4 s** |

**Android** — the same emulator (x86-64, Android 17), release builds, started
the way the launcher starts them. Memory is what the kernel reports as
resident; the line below it is what the system's own `meminfo` totals up.

|                                  | Crust        | Flutter   |
|----------------------------------|--------------|-----------|
| APK                              | **2.3 MB**   | 16.3 MB   |
| APK for a phone (arm64)          | **2.0 MB**   | 14.9 MB   |
| Launch (`am start -W`)           | **369 ms**   | 1583 ms   |
| Memory, idle                     | **24 MB**    | 28 MB     |
| Memory, peak while scrolling     | **24 MB**    | 46 MB     |
| Memory, as the system counts it  | **37 MB**    | 88 MB     |
| Threads                          | **23**       | 34        |
| CPU, animating                   | 71.1 %       | **71.0 %** |
| CPU, scrolling                   | 71.3 %       | **70.5 %** |
| CPU, on the screen doing nothing | **0.0 %**    | **0.0 %** |
| Frames per second                | 31           | 31        |
| Build per frame, animating       | **0.78 ms**  | 7.38 ms   |
| Build per frame, scrolling       | **0.77 ms**  | 13.13 ms  |
| Raster per frame                 | **9.7 ms**   | 21.3 ms   |

The emulator draws its screen in software, so neither app gets past about 30
frames a second there and both spend the same to do it: what differs is what
each one spends per frame getting there.

**Chrome** — the same browser, release web builds, served from the same local
server with nothing coming from a CDN. Memory is the working set of the
renderer and GPU processes, most of which is the browser itself.

|                                  | Crust       | Flutter   |
|----------------------------------|-------------|-----------|
| What the browser downloads       | **3.5 MB**  | 7.5 MB    |
| Page load to the first frame     | **409 ms**  | 796 ms    |
| Frames per second, animating     | 60          | **65**    |
| Frames per second, scrolling     | **60**      | 45        |
| CPU, animating                   | **34 %**    | 70 %      |
| CPU, scrolling                   | **34 %**    | 97 %      |
| Build per frame, animating       | **0.28 ms** | 5.15 ms   |
| Build per frame, scrolling       | **0.27 ms** | 13.61 ms  |
| Raster per frame                 | 1.5 ms      | **0.49 ms** |
| Memory, peak                     | 728 MB      | **644 MB** |

Where Flutter wins: **the inner loop** — Dart's VM patches running code in
under half a second, where Crust builds and restarts the app; it keeps its
state and the old version stays on the screen while the new one builds, but a
change still takes a couple of seconds to arrive. And **raster**, which is the
price of drawing on the processor rather than the graphics card: level on
Windows, a millisecond behind in a browser, and ahead only where the machine
has no real graphics card to use. Crust's GPU backend (`renderer: gpu`) draws
the Windows frame in 0.03 ms, at the cost of a bigger binary (12 MB) and more
memory (150 MB), so it is opt-in.

Everything else — size, startup, memory, and the CPU an app spends while it is
running — is where a compiled framework with no engine to start shows. Building
a frame is the clearest of them: the same screen costs Crust a sixth of a
millisecond where Flutter spends four, and that is most of the difference in
what the two spend to scroll the same list.

### What the comparison changed

Measuring the same app against Flutter on three platforms found eight things
wrong with Crust, all of them now fixed:

* **A phone's and a page's frames went the long way round.** Every frame was
  copied into a screen-sized buffer, converted pixel by pixel, and converted
  again on the way to the window — three passes over ten megabytes, sixty times
  a second. A frame is already laid out the way the window and the canvas want
  it, so it now goes straight in: on Android 17 frames a second became 30, and
  peak memory fell from 44 MB to 24 MB.
* **A page was paced by the wrong clock.** Crust asked to be woken one frame
  after the last one, which in a browser is a timer that lands between the
  frames the browser actually draws: 38 frames a second where 60 were there for
  the taking. In a browser the page now keeps the clock.
* **An app that had stopped animating went on asking for frames.** The flag
  saying something was moving was only cleared by a frame that drew something,
  so an app whose last animation had ended woke sixty times a second forever to
  decide there was nothing to do. An idle app now costs nothing at all.
* **Frames drifted.** Each one was scheduled a frame's length after the last
  one *started*, so a frame that ran long pushed the next one back and sixty
  frames a second came out as fifty-nine. They are now due on a fixed grid.
* **Drawing text spent more time looking up glyphs than drawing them.** Every
  glyph took a lock on the font system, asked twice whether it was an emoji,
  and blended its pixels in floating point. Fonts are now asked once per run of
  text, a font that has no colour in it is never asked about colour, and
  blending is integer arithmetic over whole rows.
* **Every clip drew itself out.** Pushing or popping a clip built a
  screen-sized mask, even for a plain rectangle that nothing overflowed. A clip
  is now drawn only when something actually crosses its edge, which on a screen
  of text is never. Together with the blending, a frame of the benchmark's
  screen went from 1.11 ms to 0.40 ms.
* **A rebuild took the app off the screen.** `crust run` stopped the app, built,
  and started it again, so a code change meant two seconds of nothing. It now
  builds while the old version is still running and swaps at the end — and if
  the build fails, the app that is running stays up instead of disappearing
  with the error.
* **An app could not speak in a tab, or ask the time in one.** `println!` has
  nowhere to go in WebAssembly, and `std::time::Instant::now()` panics there, so
  an app that timed anything died on its first frame in a browser.
  `crust::debug_print!` prints where the platform shows it,
  `crust::time::Instant` is a clock that works in a page, and the panic a
  browser causes by itself now says which one to use.

Three things make that work:

* **Elements keep what they built.** A `StatefulWidget` is an identity in the
  tree that owns its subtree, so it can be rebuilt on its own and spliced back
  in without its parents noticing. Widgets with no state of their own are built
  as part of whoever owns them, and cost nothing to keep.
* **Layout is remembered.** An element asked for the same size it was asked for
  last time, with nothing changed below it, answers from what it worked out
  before instead of laying out its subtree again.
* **Frames are paced by the display, and only drawn when they differ.** An
  animation that is running rebuilds the widgets that read it and nobody else;
  if that is nobody, the frame is skipped altogether, which is why an idle app
  uses no measurable processor time.

Text is the expensive part of layout — every word has to be measured — so
paragraphs are laid out once and shared by everything that draws the same text,
in the same style, in the same width. Adding a font clears that, since the same
text may now measure differently.

The debug tools report all of this while an app runs: `f` in `crust run` prints
frames per second with the build and paint time of recent frames.

## Hot reload and the debug tools

`crust run` stays attached to the app, the way `flutter run` does, and single
keys drive it:

```
$ crust run
✓ Running. Type h for the list of keys.

  r  Hot reload: rebuild the changed code, keeping the app's state
  R  Hot restart: reset widget state instantly (no rebuild)
  p  Debug paint (outline every widget)      P  Performance overlay
  i  Widget inspector (tap to select)        b  Repaint rainbow
  S  Slow animations                         t  Dump the widget tree
  f  Frame statistics                        l  Show the selected widget
  W  List windows                            h  This help
  q  Quit
```

Crust is compiled, so `r` rebuilds the changed code (usually a second or two)
and starts the app again; `R` throws away every `State` and rebuilds the tree
in place, without recompiling. `crust run --watch` does the `r` for you
whenever a source file changes.

The app you are looking at stays on the screen while the new one builds, and
only makes way once there is something to replace it with — about half a
second, against the two seconds of nothing that stopping first would cost. A
build that fails changes nothing at all: the errors are printed and the app
that is running, the last one that built, stays up.

### Keeping state across a reload

A reload is a new program, so nothing survives by itself the way it does in a
language with a running VM. What a widget says is worth keeping does survive:

```rust
impl State for CounterState {
    // Asked for just before the app is rebuilt.
    fn save(&self) -> Option<serde_json::Value> {
        Some(serde_json::json!({ "count": self.count }))
    }

    // Handed back once, as this widget is built in the new program.
    fn restore(&mut self, saved: serde_json::Value) {
        self.count = saved["count"].as_i64().unwrap_or(0) as i32;
    }

    fn build(&self, context: &mut StateContext<Self>) -> Widget { /* ... */ }
}
```

`crust run` asks every widget before it rebuilds and hands the answers to the
new run, so you stay on the page you were on, with the text you had typed. A
widget that says nothing (the default) starts fresh, and so does one whose
place in the tree has changed.

The same keys work when the app runs on a phone (`crust run -d <device>`):
the CLI forwards the app's control port off the device with `adb forward`.

**In VS Code** the debug toolbar carries the same tools: Hot Reload
(`Ctrl+F5`), Hot Restart (`Ctrl+Shift+F5`), the widget inspector, the
performance overlay, and a **Debug Tools...** button with the rest. Output —
tree dumps, frame statistics — appears in the Debug Console.

**From code**, the flags are ordinary functions, so tests and apps can turn
them on too:

```rust
use crust::devtools;

devtools::set_flag("debug_paint", true);
devtools::hot_restart();                  // reset all state
let stats = devtools::frame_stats();      // fps, build and paint times
println!("{}", devtools::dump_tree());    // the widget tree, indented
```

The inspector paints a label over the selected widget and swallows the tap that
selected it, so tapping a button inspects it instead of pressing it.

### The control port

With `CRUST_DEVTOOLS=1` the app opens a TCP port on localhost and prints it:

```
crust: devtools listening on 127.0.0.1:52344
```

The protocol is one JSON object per line, so any editor or script can drive a
running app:

```
{"id": 1, "command": "toggle", "flag": "performance_overlay"}
{"ok": true, "result": {"flag": "performance_overlay", "value": true}}
```

The commands are `ping`, `flags`, `toggle`, `set`, `hot_restart`, `dump_tree`,
`widgets`, `inspect`, `selection`, `frame_stats`, `windows` and `quit`.
Commands run on the UI thread as part of a frame, so an idle app draws one to
answer.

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

* **Widgets** are immutable and cheap (`Rc`). `set_state` rebuilds the widget
  that called it, and only that widget: elements keep the render objects they
  built, so the new subtree is spliced into the tree the rest of the screen is
  still using. `State` objects survive because each element is identified by
  its position (or `Key`) and type; states whose element leaves the tree are
  disposed.
* **Render objects** follow Flutter's box protocol: constraints go down, sizes
  come up, parents position children.
* **The engine** rasterizes with [tiny-skia] (anti-aliased vector paths) and
  its own glyph blending over outlines from [ttf-parser], shaped by
  [rustybuzz]. Windows come from [winit]; pixels reach the screen through
  [softbuffer] on the desktop, and straight into the window's own buffer on
  Android and in a browser. All drawing goes through `Canvas`, so a GPU
  backend (wgpu/Vello) can be swapped in without touching widgets.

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

## iOS

An iOS app is built from the same code as every other target, into an `.app`
that Apple's own tools install and launch:

```sh
rustup target add aarch64-apple-ios aarch64-apple-ios-sim

crust devices            # simulators that are running, and devices plugged in
crust run -d "iPhone 15" # build, install and launch on a simulator
crust run -d <udid>      # or on a phone
crust build ios          # build/ios/<name>.app
```

`crust create . --platforms ios` adds an `ios/Runner/Info.plist` to change the
bundle identifier, the display name, the orientations and the minimum version;
`crust: ios: bundle_id:` in crust.yaml sets the identifier on its own. A
device build is signed with `CRUST_IOS_IDENTITY` when it is set (see
`security find-identity -v -p codesigning`).

Two things to know:

* **It has to be a Mac.** The SDK, the linker, the simulator and the signing
  tools are all Xcode, which Apple ships only for macOS. Everywhere else
  `crust build ios` says so rather than pretending.
* **An iOS app brings its own font**, because an app may not read the system's
  font files. Declare one under `crust: fonts:` in crust.yaml, as a web app
  does.

Not there yet on iOS: HTTP requests, file and image pickers, the clipboard, and
the accessibility bridge. The framework itself — layout, text, animation,
input, state — is the same code as everywhere else.

> The iOS tooling is written against Apple's documented commands
> (`xcrun simctl`, `xcrun devicectl`, `codesign`) but has not been run on a
> Mac; the framework is checked for `aarch64-apple-ios` on every build.

## The web

A Crust app runs in a browser as WebAssembly, drawing with the same engine it
uses everywhere else — into a `<canvas>`, not into HTML elements. What you see
is what you see on a desktop, pixel for pixel.

```sh
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli

crust run -d chrome     # build, serve on localhost, open a browser
crust build web         # build/web/: a folder to put on any web server
```

A browser will not lend an app the fonts it draws with, so a web app has to
bring its own — declare one under `crust: fonts:` in crust.yaml (see
[Fonts and text styles](#fonts-and-text-styles)) and the build uses it. `crust
build web` says so if it is missing.

`crust create . --platforms web` adds a `web/` folder with the page the app is
loaded by, to change the title, the background, or anything else around the
canvas. Without one, the build writes a plain page of its own.

Two things a page does not give WebAssembly are a standard output and a clock,
so two habits from a desktop app end badly there: `println!` goes nowhere, and
`std::time::Instant::now()` panics. Crust has one of each that works on every
platform, including a browser:

```rust
use crust::time::Instant;              // also in the prelude

let started = Instant::now();
crust::debug_print!("drew in {:?}", started.elapsed());
```

`debug_print!` reaches the terminal on a desktop, logcat on a phone and the
console in a browser. If an app does call `std::time::Instant` in a page, the
panic says which one to use instead.

HTTP works there: a request becomes the page's own `fetch()` and comes back
through the same channel a threaded one does, so `Dio` is the same code on
every platform. Downloading straight to a file is the exception — a page has
no filesystem to save into.

What is not there yet in a browser: file and image pickers, the clipboard,
extra windows, the debug tools' control port, and the accessibility
bridge. Everything else — layout, text, animation, input, state — is the same
code as on every other platform.

## Multiple windows

Desktop apps can open as many windows as they like. Each window has its own
widget tree, its own state and its own renderer, but they all share one thread
and one event loop, so opening a window is cheap and windows can share data
directly — no second engine, no isolates, no serialization.

```rust
// Open a window with its own widget tree.
let editor = WindowController::create(
    WindowOptions::new().title("Editor").size(900.0, 600.0).center(true),
    EditorPage { document: document.clone() },   // ordinary shared state
);

editor.set_always_on_top(true);
editor.show();

// Everything that is open, and the one this code is running in.
for window in WindowController::all() { println!("{}", window.id()); }
let me = WindowController::current();

// Ask before a window closes, like window_manager's setPreventClose.
me.on_close_requested(|| document.is_saved());
```

`WindowController` covers `show`, `hide`, `close`, `focus`, `center`,
`set_title`, `set_size`, `set_position`, `set_minimum_size`, `set_resizable`,
`set_always_on_top`, `set_fullscreen`, `set_maximized`, `set_minimized`,
`restore`, `set_decorations`, plus `size`, `position`, `is_visible`,
`is_focused`, `refresh_rate` and `arguments`.

Windows usually share state through ordinary Rust values, but there is also a
channel for code that prefers messages, mirroring `desktop_multi_window`'s
`WindowMethodChannel`:

```rust
// In the window that answers:
WindowChannel::new("notes").set_handler(|method, arguments| match method {
    "add" => { /* … */ Ok(Json::Null) }
    other => Err(format!("unknown method: {other}")),
});

// In another window:
WindowChannel::new("notes").invoke(WindowController::main(), "add", json!("Hello"))?;
```

| desktop_multi_window (Dart)                  | Crust                                                |
|----------------------------------------------|------------------------------------------------------|
| `WindowController.create(WindowConfiguration(...))` | `WindowController::create(WindowOptions::new()…, widget)` |
| `WindowController.fromCurrentEngine()`       | `WindowController::current()`                        |
| `WindowController.getAll()`                  | `WindowController::all()`                            |
| `controller.show()` / `close()` / `center()` | the same methods                                     |
| `WindowMethodChannel('x').invokeMethod(...)` | `WindowChannel::new("x").invoke(target, ...)`        |
| `onWindowsChanged.listen(...)`               | `WindowController::on_windows_changed(...)`          |
| registering plugins per engine               | not needed: one engine, one thread                   |

Android and iOS always have one window; `WindowController::create` says so
instead of opening one.

## Frame rate

Crust paints at the refresh rate of the screen each window is on: 120 frames a
second on a 120 Hz display, 144 on a 144 Hz one, 60 on a 60 Hz one. Nothing to
configure — the rate is read from the monitor when a window opens and whenever
it moves between screens, and animation frames are scheduled from it.

Apps can read it too:

```rust
MediaQuery::refresh_rate_of(context)     // 120.0
WindowController::current().refresh_rate()
```

Frames are only produced when something actually changes (a rebuild, an
animation, a video, an incoming network response); an idle window costs nothing.

## Rendering backends

Crust paints every pixel itself, through one of two backends.

**CPU (default).** A software rasterizer ([tiny-skia], plus Crust's own glyph
blending) drawing into a pixel buffer that goes to the window through
[softbuffer]. It needs no drivers and works everywhere, including virtual
machines and old hardware.

**GPU (opt-in).** The same painting calls are recorded into a display list and
replayed into a [Vello](https://github.com/linebender/vello) scene, so shapes,
images and glyphs are rasterized by compute shaders through [wgpu]. Turn it on
in `crust.yaml`:

```yaml
crust:
  renderer: gpu      # cpu (default) or gpu
```

Widgets and `Canvas` code do not change; only the backend does. If the machine
has no usable adapter, or the driver rejects the surface, Crust prints one line
and continues on the CPU renderer, so an app never fails to start because of
graphics drivers. `CRUST_RENDERER=cpu` (or `gpu`) overrides the choice at run
time, which is handy when comparing the two.

Status: verified on Windows desktop. Android falls back to the CPU renderer on
the emulator (it has no Vulkan device, and Vello cannot configure its GLES
surface); real Android devices with Vulkan have not been tested yet. The GPU
backend adds wgpu and Vello to the build, so compile times and binary size grow
noticeably — that is why it is opt-in.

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

Both kinds of scrolling view draw a scrollbar, and the scrollbar is something
you can take hold of: drag the thumb and the content follows it, press the
track and the thumb comes to where you pressed. The strip it can be caught by
is wider than the thumb drawn in it, so it can be hit with a mouse. A press on
the bar belongs to the bar — the row behind it is not pressed as well.

A [`ScrollController`](crates/crust/src/widgets/scroll_controller.rs) drives
the same list from code: `jump_to`, `animate_to`, `scroll_to_end`, and a
listener for where it is now.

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

## Built with

Crust has no framework underneath it — it draws and lays out everything itself
— but it stands on a short list of libraries that each do one thing well.

### The engine ([crates/crust](crates/crust))

| Package | What it does here |
|---|---|
| [winit](https://crates.io/crates/winit) | windows, events, keyboard, pointers and touch, on every platform |
| [softbuffer](https://crates.io/crates/softbuffer) | handing a finished frame to a desktop window |
| [tiny-skia](https://crates.io/crates/tiny-skia) | the software rasterizer: anti-aliased paths, fills, strokes, clips |
| [rustybuzz](https://crates.io/crates/rustybuzz) | text shaping — kerning, ligatures, joining, reordering (HarfBuzz, in Rust) |
| [ttf-parser](https://crates.io/crates/ttf-parser) | reading fonts: metrics, outlines, and the colour tables emoji come in |
| [unicode-bidi](https://crates.io/crates/unicode-bidi) | putting right-to-left and mixed text in visual order |
| [unicode-linebreak](https://crates.io/crates/unicode-linebreak) | where a line is allowed to break |
| [image](https://crates.io/crates/image) | decoding PNG, JPEG, GIF, WebP and BMP |
| [accesskit](https://crates.io/crates/accesskit) · [accesskit_winit](https://crates.io/crates/accesskit_winit) | the semantics tree, and handing it to each platform's screen reader |
| [web-time](https://crates.io/crates/web-time) | a clock that also works in a browser, behind `crust::time` |
| [serde](https://crates.io/crates/serde) · [serde_json](https://crates.io/crates/serde_json) | JSON, and the state that survives a hot reload |
| [percent-encoding](https://crates.io/crates/percent-encoding) | query strings and form bodies |
| [ureq](https://crates.io/crates/ureq) | the HTTP that `Dio` is built on (desktop and Android) |
| [rfd](https://crates.io/crates/rfd) | the platform's own file and folder pickers |
| [arboard](https://crates.io/crates/arboard) | the system clipboard |

**The optional GPU backend** (`renderer: gpu`):
[vello](https://crates.io/crates/vello) for compute-shader rasterizing,
[wgpu](https://crates.io/crates/wgpu) for the graphics API underneath it, and
[pollster](https://crates.io/crates/pollster) to wait for its setup.

**Per platform:** [wasm-bindgen](https://crates.io/crates/wasm-bindgen),
[web-sys](https://crates.io/crates/web-sys),
[console_error_panic_hook](https://crates.io/crates/console_error_panic_hook)
and [getrandom](https://crates.io/crates/getrandom) in a browser;
[jni](https://crates.io/crates/jni) for talking to Android's Java side;
[windows-sys](https://crates.io/crates/windows-sys) for UI Automation on
Windows.

### The macros ([crates/crust_macros](crates/crust_macros))

| Package | What it does here |
|---|---|
| [syn](https://crates.io/crates/syn) · [proc-macro2](https://crates.io/crates/proc-macro2) | reading the tokens inside `flutter! { }` and `swift! { }` |
| [serde_yaml](https://crates.io/crates/serde_yaml) | reading `crust.yaml` at compile time, to compile the fonts in |

### The command ([crates/crust_cli](crates/crust_cli))

| Package | What it does here |
|---|---|
| [clap](https://crates.io/crates/clap) · [clap_complete](https://crates.io/crates/clap_complete) | the commands, their flags, and shell completions |
| [anyhow](https://crates.io/crates/anyhow) | errors with the context that makes them readable |
| [serde_yaml](https://crates.io/crates/serde_yaml) · [serde](https://crates.io/crates/serde) · [serde_json](https://crates.io/crates/serde_json) | `crust.yaml`, and `--machine` output for tooling |
| [zip](https://crates.io/crates/zip) | building the `.apks` set for Google Play |
| [tiny-skia](https://crates.io/crates/tiny-skia) | resizing one PNG into every platform's app icons |

### The VS Code extension ([extension](extension), [extension-themes](extension-themes))

| Package | What it does here |
|---|---|
| [typescript](https://www.npmjs.com/package/typescript) · [@types/vscode](https://www.npmjs.com/package/@types/vscode) · [@types/node](https://www.npmjs.com/package/@types/node) | the extension itself |
| [vscode-textmate](https://www.npmjs.com/package/vscode-textmate) · [vscode-oniguruma](https://www.npmjs.com/package/vscode-oniguruma) | tokenizing Crust code in the grammar tests, with VS Code's own engine |
| [@vscode/vsce](https://www.npmjs.com/package/@vscode/vsce) | packaging and publishing to the Marketplace |
| [ovsx](https://www.npmjs.com/package/ovsx) | publishing to [Open VSX](https://open-vsx.org) |
| [rust-analyzer](https://marketplace.visualstudio.com/items?itemName=rust-lang.rust-analyzer) | installed alongside it, for everything Rust |

The colour theme is derived from
[Sweet Dracula](https://github.com/PROxZIMA/sweet-dracula) by PROxZIMA, itself
a fork of [Dracula](https://draculatheme.com) — both MIT, both credited in
[extension-themes/README.md](extension-themes/README.md).

### Underneath all of it

[Rust](https://www.rust-lang.org) and [Cargo](https://doc.rust-lang.org/cargo/),
with [rustup](https://rustup.rs) fetching the toolchain the SDK carries. The
ideas — widgets, `setState`, the element tree, `pubspec`-style manifests — come
from [Flutter](https://flutter.dev) and [SwiftUI](https://developer.apple.com/xcode/swiftui/);
none of their code does.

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
- [x] GPU renderer backend (wgpu + Vello), opt-in with `renderer: gpu`
      (desktop; Android still falls back to the CPU renderer)
- [x] Multiple desktop windows, each with its own widget tree
- [x] Frames paced by the display (120 Hz and higher)
- [x] Hot reload (`r` rebuilds), hot restart, and the debug tools over a
      control port, in the CLI and the VS Code toolbar
- [x] Hot reload that keeps state: widgets say what is worth keeping, and
      `crust run` hands it to the rebuilt app
- [x] Web target: WebAssembly drawing into a `<canvas>`, with HTTP through the
      page's own `fetch` (no pickers or clipboard there yet)
- [x] iOS target: builds an `.app` and runs it through Xcode's own tools
      (written against Apple's commands, not yet run on a Mac)
- [x] Input method composition: Android through an `InputConnection`, desktop
      through the system input method
- [x] Full text shaping with HarfBuzz: complex scripts, bidi, Unicode line
      breaking, font fallback, colour emoji, and `fonts:` in crust.yaml
- [x] Incremental rebuilds and relayout (only dirty subtrees), and cached
      paragraph layout
- [x] Accessibility: a semantics tree, `Semantics`, and screen readers on
      Windows, macOS and Linux through AccessKit (Android not yet)

[tiny-skia]: https://github.com/RazrFalcon/tiny-skia
[ttf-parser]: https://github.com/harfbuzz/ttf-parser
[winit]: https://github.com/rust-windowing/winit
[softbuffer]: https://github.com/rust-windowing/softbuffer
[rustybuzz]: https://github.com/harfbuzz/rustybuzz
[AccessKit]: https://accesskit.dev
[wgpu]: https://wgpu.rs
