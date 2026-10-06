# crust.dev

The Crust framework's own site, built with Crust.

There is no HTML here beyond the page that starts the WebAssembly, and no CSS
or JavaScript at all. The nav bar, the cards and the syntax-highlighted code
samples are the same widgets an app on a phone would use, drawn by the same
engine. The site's argument is that one codebase covers six platforms, so it
would be a strange argument to make in React.

```sh
cd website
crust run              # in a window
crust run -d chrome    # in a browser
crust test             # 15 tests
crust build web        # build/web/, ready to deploy
```

## The look

It follows [swift.org](https://www.swift.org), which is what was asked for: a
very dark teal-black page rather than grey, navy surfaces stacked on it, one
warm accent, and Xcode's syntax colours in the code samples.

The numbers are the real ones — pulled from swift.org's own stylesheet rather
than guessed off a screenshot, which is how `#051416` and `#23344a` got here.
They live in [`lib/theme.rs`](lib/theme.rs) with a note saying where each came
from.

The accent is Crust's orange, not Swift's `#F05138`. Borrowing a layout is
fair; borrowing a brand colour is how you end up looking like a counterfeit of
the thing you admire. In dark mode it is lifted to `#FF8A3D`, because the
light-mode orange on a near-black page is too dim to read as a link.

## What is where

| | |
|---|---|
| [`lib/main.rs`](lib/main.rs) | the shell: nav bar, theme toggle, the page as a `ListView` |
| [`lib/sections.rs`](lib/sections.rs) | hero, cards, feature sections, platforms, footer |
| [`lib/code.rs`](lib/code.rs) | the Rust syntax highlighter |
| [`lib/theme.rs`](lib/theme.rs) | the palette and the type scale |

Every code sample on the page is real. The counter is
[`skills/crust/examples/counter.rs`](../skills/crust/examples/counter.rs),
which CI compiles on every push — a homepage sample that does not build is the
fastest way to lose somebody in their first five minutes.

## Two things the framework does not have

**Gradients.** `BoxDecoration` takes a colour, not a shader. The hero's wash is
painted as horizontal strips by a `CustomPaint` — see `wash` in
[`lib/sections.rs`](lib/sections.rs). Doing it as a `Column` of coloured boxes
first produced visible banding, because a strip starting at y = 10.4 is drawn
with a soft edge and sixty-four soft edges are a pattern. Painting directly
means each strip can be rounded to whole pixels and overlap the next by one.

A real `LinearGradient` in `BoxDecoration` would be better, and would also need
the canvas's record/replay path and the Vello backend to learn about it.

**One-sided borders.** `Border::all` is the only constructor, so a rule along a
single edge is a one-pixel `ColoredBox` — `rule()` in the same file.

## Deploying it

```sh
cd website && crust build web
```

`build/web/` is the site. Anything that needs to ship beside it — a hosting
config, a `robots.txt`, a serverless function — goes in `web/` and
`crust build web` copies it in; see
[the platform reference](../skills/crust/references/platforms.md#the-browser).

A host that builds from git needs Rust, the `wasm32-unknown-unknown` target and
wasm-bindgen, which no build image has. `bin/crust` installs all three itself,
so the install command can be empty and the build command is
`../../bin/crust build web` — but a cold build compiles a toolchain and the
whole framework, so building in CI and uploading the folder is faster. The
store's [deploy workflow](../.github/workflows/crustpack-deploy.yml) is the
pattern.
