# Shipping to each platform

One codebase, six targets. The engine draws every pixel itself, so a screen
looks the same on all of them.

| Target | Run it | Build it |
|---|---|---|
| Windows, macOS, Linux | `crust run` | `crust build windows\|macos\|linux` |
| Android | `crust run -d <serial>` | `crust build apk` or `crust build appbundle` |
| iOS | `crust run -d ios` (on a Mac) | `crust build ios` |
| The browser | `crust run -d chrome` | `crust build web` |

`crust devices` lists what is plugged in, `crust emulators --launch <id>`
starts an Android emulator, `crust logs` streams a device's log.

Platform folders (`android/`, `ios/`, `web/`, …) are created by
`crust create`; `crust create . --platforms android,web` adds missing ones to
an existing project. Rust targets and tools install themselves on the first
build that needs them.

## Assets and fonts

Declare them in `crust.yaml`; they are compiled into the binary, so there is
nothing to copy at install time:

```yaml
crust:
  assets:
    - assets/
  fonts:
    - family: Pacifico
      fonts:
        - asset: assets/fonts/Pacifico-Regular.ttf
        - asset: assets/fonts/Pacifico-Bold.ttf
          weight: 700
```

Then `Image::asset("assets/logo.png")`, `RootBundle::load_string("assets/data.json")`,
and `TextStyle::new().font_family("Pacifico")`.

A browser lends an app no fonts at all, so **a web build needs a font declared
this way** — `crust build web` says so if there is none.

## Screen edges

```rust
SafeArea::new(child)        // inside the notch, status bar and home indicator
MediaQuery::of(context)     // size, device_pixel_ratio, padding, refresh_rate
```

## Android

`crust.yaml` holds what used to live in Gradle:

```yaml
crust:
  android:
    application_id: dev.example.my_app
    min_sdk: 26
    permissions:
      - android.permission.INTERNET
    signing:
      keystore: keys/release.jks
      alias: upload
```

`crust build apk --split-per-abi` makes one APK per architecture.
`crust run -d <serial>` installs and launches; `crust install` puts the release
build on a device. The on-screen keyboard, composition and the back button all
work through the normal widgets.

## iOS

Builds on a Mac with Xcode: `crust build ios` produces an `.app`, and
`crust run -d ios` runs it on a simulator or a device. Signing settings live
under `crust: ios:` in `crust.yaml`.

## The browser

```sh
crust run -d chrome      # build, serve on localhost, open a browser
crust build web          # build/web/, to put on any server
```

`crust build web` installs what it needs: the `wasm32-unknown-unknown` target,
and the wasm-bindgen matching the version in the project's `Cargo.lock` — the
command and the crate have to agree exactly or wasm-bindgen refuses the module.
With [`bin/crust`](../../../bin/crust), which brings its own Rust, a machine
with `curl` and a shell needs nothing installed first.

WebAssembly drawing into a `<canvas>` — the same engine, not HTML widgets. Two
habits from desktop break there, and Crust has replacements that work
everywhere:

* `std::time::Instant::now()` **panics** in a page. Use `crust::time::Instant`
  (it is in the prelude, so plain `Instant::now()` is the one you want).
* `println!` goes nowhere. Use `crust::debug_print!`, which reaches a terminal
  on desktop, logcat on Android and the console in a browser.

HTTP works in a browser: a request becomes the page's `fetch()`, so `Http` and
`FutureBuilder` are the same code there as anywhere. `Http::download` to a file
is the exception — a page has no filesystem.

### Shipping other files with the build

Anything in the project's `web/` folder is copied into `build/web/` beside the
WebAssembly:

```
web/
├── index.html        optional — replaces the generated page if it is there
├── favicon.ico
├── robots.txt
├── vercel.json       or netlify.toml, or whatever the host reads
├── index.json        data the app fetches from beside itself
└── api/hello.mjs     a serverless function, for hosts that pick those up
```

So `crust build web` produces a folder that can be deployed as it is, with no
script around it to copy things in afterwards. `index.html` is the only name
with a meaning: write one and it is used as it is, leave it out and the
generated page is written instead — either way the rest of `web/` comes along.

[crustpack.store](../../../crustpack.store) is built this way: its package
index, its hosting config and its one serverless function all live in
`app/web/`, and deploying it is `crust build web` and uploading the folder.

Not in a browser yet: file and image pickers, the clipboard, extra windows,
the accessibility bridge.

## Desktop

`crust build windows` bundles an `.exe` with its assets; the same for macOS and
Linux. Several windows are ordinary:

```rust
let editor = WindowController::create(
    WindowOptions::new().title("Editor").size(900.0, 600.0).center(true),
    EditorPage { document: document.clone() },
);
editor.show();
```

They share one thread and one event loop, so opening a window is cheap and
windows share data directly.

## The GPU renderer

The CPU renderer is the default and works everywhere. `renderer: gpu` in
`crust.yaml` switches to wgpu and Vello — much faster rasterizing, at the cost
of a bigger binary and more memory, so it is opt-in.
