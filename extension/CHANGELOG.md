# Changelog

## 0.2.0

- Run and debug: a `crust` debug type, so F5 (or the Run button) launches the app
  with output in the Debug Console and Restart / Stop in the debug toolbar.
- Hot Restart command and an optional restart on save.
- rust-analyzer is now an extension dependency, and `crust pub get` runs on
  activation so the generated `Cargo.toml` exists.
- Highlighting for `async`, `await`, `try`/`catch`/`finally` in `flutter!` code.
- New snippets: Dio requests, `FutureBuilder`, `DataTable`, image and file
  pickers, network images, async callbacks, multi-window.

## 0.1.0

- New Project wizard with template choice and platform checkboxes; Add Platforms command.
- Device selector, emulator launcher, Run / Run (release) CodeLens.
- `crust analyze` diagnostics on save.
- Highlighting for `flutter!` and `swift!` macros.
- pubspec.yaml schema, package commands (get, upgrade, outdated, add, remove).
- Snippets, build/test/format/icons/clean/doctor/upgrade commands.
