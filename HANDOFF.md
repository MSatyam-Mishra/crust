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
| crust.dev | [`website`](website) | the framework's own site |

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
    of it.
12. **Signing in, and submitting a package in one command.** `crust pkg login`
    signs in through GitHub's device flow; `crust pkg publish --submit` forks
    the index, commits the entry on a branch and opens the pull request. The
    site's publish page does the same behind "Sign in with GitHub".
13. **[`website/`](website) — crust.dev**, the framework's own site, built with
    Crust and shaped like [swift.org](https://www.swift.org). The palette was
    taken off swift.org's stylesheet rather than guessed. Building it turned up
    two framework gaps and one real bug — see below. All of this is
    *uncommitted*.

---

## Since v0.2.0 was tagged

**`SelectableText`, and `EditableText::read_only`.** An app that draws its own
pixels has nothing in the page for a browser or a window manager to select, so
selection is the framework's job. Drag, double-click for a word, Ctrl/Cmd + A,
Ctrl/Cmd + C — and every edit refused. Four tests in
[`selection_test.rs`](crates/crust/tests/selection_test.rs).

**This is a breaking change.** `EditableText` has public fields, so a struct
literal that does not name `read_only` no longer compiles — shadcn's
`input.rs` was one. Anything constructing it needs the field or
`..Default::default()`.

**Movement on the website**, in [`website/lib/motion.rs`](website/lib/motion.rs),
with one rule worth carrying elsewhere: **an entrance never starts at zero
opacity.** The engine clamps a frame to 50 ms, so a throttled tab or a tool
that takes one frame and photographs it sees an animation barely begun. At
zero that is a blank page — headless Chrome produced exactly that, and
anything that reads pages mechanically behaves the same way. The fade runs
from 0.4 instead, so the worst case is dim rather than broken.

## Uncommitted right now

```
 M crates/crust/src/text.rs               a Text keeps the spaces at its ends
 M crates/crust/tests/text_style_test.rs  three tests for that
 M HANDOFF.md
?? website/                               crust.dev, built with Crust (15 tests)
```

Everything before it — the GitHub sign-in, the submission, the crustpack.store
restructure, `web/` shipping with a build, the wasm-bindgen version pin — is in
`560b850`, `19e36c6` and `15cbf49`.

All of it passes: 31 workspace test binaries, 15 in the website, 39 in the
store app, 19 shadcn doc tests, 26 index-validator tests, 10 for the
serverless function. Clippy is clean apart from two known `type_complexity`
warnings in `animated.rs`.

**None of the signing in works until an OAuth app exists**, and creating one is
an account-level thing nobody else can do for you:

1. [github.com/settings/applications/new](https://github.com/settings/applications/new),
   tick **Enable Device Flow** — it is off by default and the sign-in 404s
   without it.
2. `GITHUB_CLIENT_ID` in the Vercel project, for the site.
3. `DEFAULT_CLIENT_ID` in `crates/crust_cli/src/github.rs`, for the command —
   or `CRUSTPACK_GITHUB_CLIENT_ID` in the environment. A client id is public;
   there is no secret anywhere in this, because the device flow has none.

Until then both say so plainly and point at the by-hand route, which still
works and always will.

The other thing **not verified** is `android::open_url` from an earlier
session — building for Android needs the NDK, which was not installed on the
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
Several files were damaged this way — a `\r\n` written through one came out as
a literal CR followed by a CRLF, which rustc rejects as a bare CR. Use the
Edit/Write tools for anything with escapes in it, and never run a blanket regex
over a source file.

**Tests that set environment variables cannot run beside each other.** Rust
runs a crate's tests in threads of one process, so `CRUSTPACK_GITHUB_API` set
by one test is seen by the next. The sign-in tests take a mutex first — see
`exclusive()` in [`crates/crust_cli/src/github.rs`](crates/crust_cli/src/github.rs).
They passed one at a time and failed together, which is the confusing way
round.

**A `Text` used to lose the whitespace at its ends**, including on a line that
never wrapped — so `Text::new(" ")` drew nothing. Trimming is right at a wrap
point (the space the break ate should not be drawn) and wrong everywhere else.
Fixed in `push_line` in `crates/crust/src/text.rs`. It surfaced building the
site's code blocks, where a line is one widget per token and the gaps between
tokens are tokens too: `fn main()` came out as `fnmain()`.

**The framework has no gradients and no one-sided borders.** `BoxDecoration`
takes a colour, not a shader, and `Border::all` is the only constructor. The
site works around both — see its [README](website/README.md). Adding a real
`LinearGradient` means teaching the canvas's record/replay path and the Vello
backend about it, which is why it has not been done yet.

**Headless Chrome will not make a window narrower than 500px on Windows.**
`--window-size=420` gives a 500px viewport and then crops the screenshot to
420, which looks exactly like a layout overflowing. Check `window.innerWidth`
on a plain page before believing a narrow screenshot; a `WidgetTester` at the
real width is the honest test.

**Headless Chrome gives an animation about five frames.** Asked for five
seconds of virtual time with `--virtual-time-budget` it delivered five
`requestAnimationFrame` callbacks, not three hundred — so an animated page
screenshots mid-entrance, and a page whose content starts invisible
screenshots blank. It also will not make a window narrower than 500px: ask for
420 and you get a 500px viewport cropped to 420, which looks exactly like a
layout overflowing. Check `window.innerWidth` on a plain page before believing
either.

**`color-scheme: light dark` draws a border around a canvas app.** There is
always a one-pixel sliver at the edge of the canvas that the app has not
painted. Without a `color-scheme` the browser leaves it near-black and nobody
sees it; declare one and it is painted in the light default, which reads as a
glaring white frame around the whole page. A canvas app has no form controls
or scrollbars to theme, so it should not declare one. This was a regression
introduced and then found by pixel-sampling the edge of a screenshot and
bisecting the page CSS.

**Animating while scrolling is what makes a page unusable**, not animating.
Measured on the website in release: 2.1 ms a frame idle, 9.6 ms while an
entrance runs, 20.8 ms scrolling *while* sections animate. An entrance on
every section triggered by scroll puts the last two together continuously —
which is where "two frames a second" came from. One entrance on the first
screen is half a second of heavier frames and then nothing. See
[`website/lib/motion.rs`](website/lib/motion.rs), which carries the numbers.

**`crust::set_max_pixel_ratio(2.0)`** is the cheapest win on a phone. A device
pixel ratio of 3 is nine times the rasterising of 1, all of it on the CPU, for
the whole surface, every frame.

**`Shadcn` paints a background, so it is wrong for a preview.** It wraps its
child in `ColoredBox(theme.colors.background)` so a page looks right. Put it
round a component sitting on a lighter card and you get a dark rectangle the
size of that component. A preview wants the theme without the chrome:
`Provider::new(theme, DefaultTextStyle::new(theme.body(), child))`.

**Icons are vectors, not a font.** `IconData::custom` hands you a canvas and a
24x24 grid and you draw — so an icon scales, takes the colour it is given,
costs nothing to download, and cannot go missing from a deploy. The website's
platform marks are in [`website/lib/marks.rs`](website/lib/marks.rs) and a test
renders each one and counts lit pixels, because an icon that draws nothing is
an empty square that nothing in the code complains about.

**A full-screen painted effect is not affordable on the CPU renderer.**
Measured at 1280x900, per frame: a vertical wash 0.22 ms (one flat rectangle a
row — free), a dot grid 2.6 ms, a radial pool of light 4.5 ms. In the real page
those became 22 ms a frame against 2 ms for everything else on it. The wash is
fine anywhere; dots are fine confined to a panel; a radial glow is concentric
filled circles and writes millions of pixels however small its box, so it is
for the GPU backend only. `backdrop::glow` is kept, documented and unused.

**`CachedPaint` does not help inside a `ListView`.** It paints a subtree once
into a bitmap and blits it afterwards — but a `ListView` rebuilds its children
as they scroll, so a fresh render object is created each frame and the cache
never survives. Measured: a cached wash in the page cost 26.8 ms a frame where
the uncached one cost 4.4. Use it for something static that is *not* inside a
virtualising list.

**Icons can come from a published set now.** `IconData::svg` reads the `d`
attribute of an SVG `<path>` — the form Simple Icons, Lucide and Material
Symbols all ship — so a logo is the real outline rather than a drawing of one.
The parser is [`crates/crust/src/svg_path.rs`](crates/crust/src/svg_path.rs)
and handles every command including elliptical arcs; malformed data yields
whatever was understood rather than panicking mid-frame, which is the right
trade for decoration. The website's logos are generated by
[`tools/logos.py`](tools/logos.py) into `website/lib/logos.rs`.

**A web app cannot read its own URL.** This is why signing in from the site
uses the device flow rather than a "Sign in with GitHub" redirect: a redirect
comes back with `?code=` in the URL, and there would be nothing to read it out
of. Worth revisiting if deep links ever land.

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
  `shadcn_ui` README both 404, and nothing can be submitted at all: a
  submission forks the index, and there is nothing there to fork.
  `build_index.py --online` reports this correctly, and
  `crust pkg publish --submit` says so in as many words.
- **No OAuth app exists yet**, so neither sign-in has anything to sign in to.
  See *Uncommitted* above for the three places a client id goes.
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

**Push the repository publicly, then create the OAuth app.** More is waiting
on the first than before: the registry's default URL, every README link on the
store, the `--online` index check, and now the whole submission path, which
cannot fork a repository that is not there. The second is three minutes at
[github.com/settings/applications/new](https://github.com/settings/applications/new)
— tick **Enable Device Flow**, then put the client id in the two places listed
under *Uncommitted*. Together they turn `crust pkg login` and the site's
"Sign in with GitHub" from code that has never run into the normal way to
publish.

After that, **anchored positioning** is the highest-value framework work: the
overlay is in, so popover, dropdown menu and tooltip are only waiting on a way
to ask where a widget is on screen.
