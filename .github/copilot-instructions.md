# Copilot instructions

This repository is Crust, a Flutter-style UI framework for Rust.

Read `skills/crust/SKILL.md` before writing Crust code — it carries the model,
a complete app and the rules that are easy to get wrong — and the reference
files beside it (`skills/crust/references/`) for widgets, state and async,
platforms, testing, the CLI, the `flutter!`/`swift!` macros, porting from
Flutter, and troubleshooting. Complete compiling programs are in
`skills/crust/examples/`.

Worth knowing in every suggestion:

- `crust.yaml` is the manifest; `Cargo.toml` is generated from it by
  `crust pkg get`. Never edit `Cargo.toml`.
- `use crust::material::*;` brings in everything; a `build` ends with
  `.into_widget()`; lists of children use `children![...]`.
- State changes go through `context.set_state(|state| ...)`, or a
  `context.state_handle()` taken inside `build`.
- `crust::time::Instant` and `crust::debug_print!` instead of the `std`
  equivalents, which do not work in a browser.

Verify with `crust analyze`, `crust test`, and `cargo test --workspace` for
framework changes.
