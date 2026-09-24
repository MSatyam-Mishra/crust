# Working in this repository

Crust is a Flutter-style UI framework for Rust: widgets, `setState`,
`crust.yaml`, `crust run`, and one codebase for Windows, macOS, Linux,
Android, iOS and the browser. It draws every pixel with its own engine.

**Read [`skills/crust/SKILL.md`](skills/crust/SKILL.md) before writing Crust
code.** It has the model, a complete app, and the rules that are easy to get
wrong. The reference files beside it cover widgets, state and async,
platforms, testing, the CLI, the `flutter!`/`swift!` macros, porting from
Flutter, and what to do when something will not compile.

## The shape of the repository

```
crates/crust/         the framework: widgets, engine, layout, text, platforms
crates/crust_cli/     the `crust` command
crates/crust_macros/  the flutter! and swift! macros
examples/             four complete apps
extension/            the VS Code extension
extension-themes/     the colour theme and file icons
skills/               what an agent needs in order to write Crust
tools/                checks that keep the documentation honest
```

## Before saying a change is done

```sh
cargo test --workspace                       # the framework's own tests
cargo clippy --workspace --all-targets       # two pre-existing warnings in widgets/animated.rs
python tools/check-skill-examples.py         # the documented examples still compile
cd extension && npm test                     # the VS Code extension
```

For a change inside an app rather than the framework: `crust analyze`,
`crust test`, then `crust run` and look at it.

## House rules

* `crust.yaml` is the manifest. **`Cargo.toml` is generated from it** — never
  edit it by hand; use `crust pkg add <crate>`.
* Run `crust <command>` rather than `cargo <command>` in a project, so the
  manifest is regenerated first.
* `crust::time::Instant`, never `std::time::Instant` — the std one panics in a
  browser.
* `crust::debug_print!` when a line should also appear in a browser console.
* Tests are the documentation that cannot lie: `crates/crust/tests/` shows how
  each part is meant to be used.
