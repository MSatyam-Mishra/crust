# When it does not compile, or does not look right

## The compiler

**`expected Widget, found X`** — a builder returns its own type. End the chain
with `.into_widget()`.

**`the trait IntoWidget is not implemented`** — usually a `vec![]` where
`children![]` belongs, or a raw `String` where a `Text` belongs.

**`cannot borrow self as mutable` inside build** — `build` takes `&self`. Do
not change state there; hand a closure to `context.set_state(...)`, which runs
later.

**`closure may outlive the current function`** — the closure uses something
borrowed. Clone it above the closure and `move` the clone in:

```rust
let navigator = Navigator::of(context);
let title = self.title.clone();
move || navigator.push(MaterialPageRoute::new(move |_context| Page { title: title.clone() }))
```

**`StateContext` not found, or `set_state` missing** — the method is on the
`context` parameter of `build`, not on `self`. Outside `build`, use
`context.state_handle()` taken while you had one.

**`cannot find Instant`** — it is `crust::time::Instant`, which the prelude
already brings in. Do not `use std::time::Instant`: it panics in a browser.

**`no method named …` on a builder** — check
[widgets.md](widgets.md), then the real signature:
`grep -rn "pub fn <name>" crates/crust/src`.

**Cargo.toml keeps reverting** — because it is generated. Put the dependency
in `crust.yaml` (`crust pkg add <crate>`).

## At runtime

**Nothing on the screen** — the root needs `MaterialApp::new().home(...)`, and
`main` needs `#[crust::main]` with `run_app(...)`.

**A tap does nothing** — something above it is swallowing the press: check for
an `IgnorePointer`, a `Stack` child drawn over it, or a missing
`.behavior(HitTestBehavior::Opaque)` on a `GestureDetector` around empty space.

**The screen does not change** — the field changed without `set_state`, so
nothing was rebuilt. Change it *inside* the closure:
`context.set_state(|state| state.count += 1)`.

**An animation never moves** — the controller was made but not started
(`forward()`, `repeat()`, `repeat_reverse()`), or its value is never read
inside `build`, which is what ties a widget to it.

**It panics in the browser but works on the desktop** — `std::time::Instant`,
a thread, a blocking read, or HTTP. See
[platforms.md](platforms.md#the-browser).

**Nothing is printed in the browser** — `println!` has nowhere to go in
WebAssembly. Use `crust::debug_print!`.

**Text is missing in a web build** — a page lends an app no fonts. Declare one
under `crust: fonts:` in `crust.yaml`.

## Making it faster

Measure first: press `f` while `crust run` is attached, or call
`crust::devtools::frame_stats()`.

* **A rebuild is slow** — `set_state` as deep in the tree as possible. Only the
  widget that called it is rebuilt.
* **A long list is slow** — use `ListView::builder`, and `.item_extent(h)`
  when every row is the same height.
* **An idle app uses CPU** — something is animating that nobody looks at, or a
  timer is running. An app with nothing to draw should draw nothing.
* **Painting is slow** — the CPU renderer draws everything itself;
  `renderer: gpu` in `crust.yaml` moves it to the graphics card.

## Asking the code

The framework is in this repository and is meant to be read:

```sh
grep -rn "pub fn <name>" crates/crust/src        # a signature
ls crates/crust/tests/                           # a test that uses it
ls examples/                                     # four complete apps
```

The tests are the most reliable documentation there is: they compile, they run,
and they say what the API is supposed to do.
