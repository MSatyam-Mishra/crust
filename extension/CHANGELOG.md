# Changelog

## 0.3.0

- **The extension offers to install Crust** when it cannot find it, rather than
  telling you to go and do it: clone the SDK into a folder of your choosing,
  build the command, set `crust.cliPath`, and hand over the line that puts it
  on your `PATH`. `Crust: Install SDK...` asks again at any time, and
  **Locate SDK** points at one you already have.

- **A project's manifest is now `crust.yaml`**, not `pubspec.yaml`, and the
  command that edits it is `crust pkg` (`get`, `add`, `remove`, `upgrade`,
  `outdated`, `deps`). `crust pub` still works as an alias, and a project that
  still has a `pubspec.yaml` is still read — with a line asking for the rename.

- The **Crust Dracula** colour theme and **Crust Icons** file icons, published
  as their own extension (`crust-dev.crust-themes`) so the colours can be
  installed without the tooling. Sweet Dracula (PROxZIMA, MIT — a fork of
  Dracula, MIT) with the extension icon's orange where the purple was, every
  surface a quarter darker, and the languages a Crust project holds coloured on
  top of it.

## 0.2.0

- Run and debug: a `crust` debug type, so F5 (or the Run button) launches the app
  with output in the Debug Console and Restart / Stop in the debug toolbar.
- Hot Restart command and an optional restart on save.
- rust-analyzer is now an extension dependency, and `crust pkg get` runs on
  activation so the generated `Cargo.toml` exists.
- Highlighting for `async`, `await`, `try`/`catch`/`finally` in `flutter!` code.
- New snippets: Dio requests, `FutureBuilder`, `DataTable`, image and file
  pickers, network images, async callbacks, multi-window.

## 0.1.0

- New Project wizard with template choice and platform checkboxes; Add Platforms command.
- Device selector, emulator launcher, Run / Run (release) CodeLens.
- `crust analyze` diagnostics on save.
- Highlighting for `flutter!` and `swift!` macros.
- crust.yaml schema, package commands (get, upgrade, outdated, add, remove).
- Snippets, build/test/format/icons/clean/doctor/upgrade commands.
