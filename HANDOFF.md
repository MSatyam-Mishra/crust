# Handoff

Where this project is, what was built recently, and what to pick up next.
Written for whoever opens this repository on another machine — including me.

For how the code is laid out and what to run before calling a change done, see
[AGENTS.md](AGENTS.md). For writing Crust code, read
[skills/crust/SKILL.md](skills/crust/SKILL.md) first. This file is the
*current state*, not the reference.

---

## What this is

**Crust** is a Flutter-shaped UI framework for Rust with its own rendering
engine — no webview, no DOM, no native controls. One codebase for Windows,
macOS, Linux, Android, iOS and the browser.

Three things live in this repository:

| | Where | What |
|---|---|---|
| The framework | [`crates/crust`](crates/crust) | engine, widgets, Material, SwiftUI syntax |
| The command | [`crates/crust_cli`](crates/crust_cli) | `crust create/run/build/test/pkg` |
| The macros | [`crates/crust_macros`](crates/crust_macros) | `#[crust::main]`, `flutter! {}`, `swift! {}` |

And two things built on top:

| | Where | What |
|---|---|---|
| shadcn/ui | [`packages/ui/shadcn`](packages/ui/shadcn) | a design system the SDK ships |
| crustpack.store | [`crustpack.store`](crustpack.store) | the package index, and its site |

---

## Getting set up on a new machine

```sh
git clone <this repo> && cd crust
cargo build --release -p crust_cli          # the `crust` command
export PATH="$PWD/bin:$PATH"                # or bin\crust.bat on Windows
crust doctor                                # says what is missing
```

The SDK brings its own Rust if the machine has none — `bin/crust` bootstraps
it into `bin/cache/rust`. Nothing else on the system is touched.

**For the web target** you also need the wasm toolchain:

```sh
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli
```

**For Python tooling** (the store's index validator): `pip install pyyaml`.

---

## Running everything

```sh
# The framework
cargo test --workspace                      # 29 test binaries
cargo clippy --workspace --all-targets      # 2 known `type_complexity` warnings in animated.rs
cargo check -p crust --target wasm32-unknown-unknown

# The documented examples actually compile
python tools/check-skill-examples.py

# shadcn_ui and its gallery
cd packages/ui/shadcn && crust test          # 49 + 17 doc-tests
cd packages/ui/shadcn/example && crust run   # the gallery, in a window

# crustpack.store
python crustpack.store/tools/build_index.py --check
python crustpack.store/tools/test_build_index.py       # 26
cd crustpack.store/app && crust test                   # 28
python crustpack.store/tools/build_site.py             # builds + serves on :8000
```

`crust test` and `cargo test` are not interchangeable inside a Crust project:
`crust` regenerates `Cargo.toml` from `crust.yaml` first. Use `crust`.

---

## What was built recently, in order

Each of these is finished and tested unless it says otherwise.

1. **Per-platform benchmarks against Flutter**, and the eight framework fixes
   they exposed — Android direct `ANativeWindow` present, browser-driven
   redraw, idle CPU down to 0%, glyph-cache fast path.
2. **Draggable scrollbars**, Rust bundled into the SDK, the VS Code colour and
   icon themes (published to Open VSX as `crust-dev.crust-themes`).
3. **`pubspec.yaml` → `crust.yaml`**, `crust pub` → `crust pkg`.
4. **Agent skills** in [`skills/crust`](skills/crust) — every example compiles
   in CI.
5. **[`packages/ui/shadcn`](packages/ui/shadcn)** — shadcn/ui rebuilt on
   Crust's renderer. Tokens converted from oklch once; every Tailwind class
   resolved to the number it compiles to.
6. **Multi-line text editing** — `TextField::max_lines`, and `Textarea` in
   shadcn. This was real framework work: `TextLine` gained a `start` offset,
   and the wrap information lives on the controller because a render object is
   rebuilt on every keystroke.
7. **`DataTable`** — checkbox column, sortable headings, row actions,
   pagination.
8. **[`crustpack.store`](crustpack.store)** — the package index, the CLI that
   reads it (`crust pkg search/info/add/publish`), and the site.
9. **The site as a Crust app**, which needed two framework additions:
   **HTTP in the browser** (`fetch`) and the **`Wrap` layout**.
10. **`launch_url`**, and the site's **Publish page**.
11. **The overlay layer** — `Overlay`/`OverlayEntry` in the framework,
    `WidgetTester::press_back`, and shadcn's `Dialog` and `AlertDialog` on top
    of it. See *uncommitted* below.

---

## Uncommitted right now

```
 M crates/crust/src/material/app.rs      the overlay above the navigator
 M crates/crust/src/testing.rs           WidgetTester::press_back
 M crates/crust/src/widgets/mod.rs
 M packages/ui/shadcn/lib/button.rs      Clone, and on_pressed_before
 M packages/ui/shadcn/lib/lib.rs
 M packages/ui/shadcn/lib/theme.rs       Shadcn provides an overlay
?? crates/crust/src/widgets/overlay.rs   Overlay, OverlayEntry, OverlayState
?? crates/crust/tests/overlay_test.rs    10 tests
?? packages/ui/shadcn/lib/dialog.rs      Dialog, AlertDialog
```

Plus the documentation that goes with them. All of it passes: 31 workspace
test binaries, 58 shadcn.

The one thing **not verified** is `android::open_url` from the session before
this one — building for Android needs the NDK, which was not installed on the
machine this was written on, so that function has never been compiled. It
mirrors the clipboard code beside it exactly, but check it before trusting it.

## The things that catch people out

**A published package commits its `Cargo.toml`.** Normally that file is
generated from `crust.yaml` and git-ignored, because it holds an absolute path
to the SDK on your machine. Cargo cannot build a git dependency without a
manifest, so `crust pkg publish` writes a portable one that names the
framework by git tag. This is the single most surprising thing about
publishing.

**`#[crust::main]` is what registers bundled fonts.** A widget test never runs
`main`, so tests see system fonts unless they register them by hand — see
`markdown::load_fonts()` in the store app. A web build has no system fonts at
all, so a web app must bundle one.

**`Container::alignment` makes a container fill its parent.** It wraps the
child in an `Align`, which expands. A button that should hug its label must
not set it. This cost an afternoon once already.

**`set_state` during `build` is dropped.** The store's README fetch hung
because it was started from inside a builder closure. Start work from an event
handler instead.

**`WidgetTester::new` is a 420×760 phone.** Anything wide — a data table, the
publish page — needs `with_size`, or taps land outside the surface and miss.

**A one-pixel line lands between two rows as often as on one.** Pixel tests
should scan a couple of rows for the darkest, not pin an exact one.

**The bash heredoc in this environment mangles `\n` inside Python strings.**
Several files were damaged this way. Use the Edit/Write tools for anything
with escapes in it, and never run a blanket regex over a source file.

---

## Known gaps, roughly by value

**Framework**

- **No anchored positioning.** The overlay exists now (`Overlay`,
  `OverlayEntry`), and `Dialog`/`AlertDialog` are built on it. What is still
  missing is a way to ask where a widget ended up on screen, which popovers,
  dropdown menus and tooltips all need to hang off the thing that opened them.
  Flutter does this with a `LayerLink` the target writes its global offset
  into during paint; the same shape would work here.
- **No rich text.** A paragraph with mixed styling is built out of one `Text`
  per word inside a `Wrap`. It works and it wraps, but a real `TextSpan` tree
  would be better.
- **No text-area scrollbar.** A capped `Textarea` follows the caret but does
  not take the wheel, because nothing persists a scroll offset across the
  rebuild that every keystroke causes.
- **`crust build web` does not run `wasm-opt`.** The store's WebAssembly is
  4.6 MB raw, 1.1 MB brotli. Running it would help every Crust web app.
- **No browser history or deep links.** A web app cannot read or set the
  page's URL, so the store's package pages cannot be linked to.
- **iOS has no HTTP, pickers or clipboard.**

**shadcn_ui** — no `Textarea` scrollbar (above); `Dialog` and `AlertDialog`
are done, `Sheet` and the command palette are short jobs on the same overlay,
and popover/dropdown/tooltip wait on anchored positioning; `Form` is
react-hook-form glue whose pieces already exist.

**crustpack.store**

- The repository is **not public yet** — `github.com/MSatyam-Mishra/crust`
  returns 404. Until it is pushed, the default registry URL and the seeded
  `shadcn_ui` README both 404. `build_index.py --online` reports this
  correctly.
- The index holds **one package**, `shadcn_ui`.
- Not hosted yet. See *Deploying* below.

**Elsewhere** — neither extension is on the Microsoft Marketplace (needs an
Azure DevOps PAT and a registered `crust-dev` publisher); `crust-themes` 0.1.1
awaits a re-publish to Open VSX; nothing is on crates.io; no `v0.1.0` tag has
been cut, so the release workflow has never run.

---

## Deploying the store

The site is a Crust app compiled to WebAssembly, so **no hosting provider can
build it** — none of their build images have Rust, the wasm target and
wasm-bindgen. The split is: build in CI, deploy the folder.

[`.github/workflows/crustpack-deploy.yml`](.github/workflows/crustpack-deploy.yml)
does that. It needs three repository secrets — `VERCEL_TOKEN`,
`VERCEL_ORG_ID`, `VERCEL_PROJECT_ID` — and skips the deploy without them, so a
fork does not fail.

Once `crustpack.store` resolves, change one line in
[`crates/crust_cli/src/registry.rs`](crates/crust_cli/src/registry.rs):

```rust
pub const DEFAULT_REGISTRY: &str = "https://crustpack.store/index.json";
```

Full detail in [crustpack.store/README.md](crustpack.store/README.md).

---

## If you only do one thing next

**Push the repository publicly.** Several things are waiting on it and look
broken until then: the registry's default URL, every README link on the store,
and the `--online` index check. It is a five-minute job that unblocks the rest.

After that, **anchored positioning** is the highest-value framework work: the
overlay is in, so popover, dropdown menu and tooltip are only waiting on a way
to ask where a widget is on screen.
