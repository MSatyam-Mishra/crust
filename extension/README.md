# Crust for Visual Studio Code

Tooling for the Crust UI framework, in the spirit of the Flutter and Dart extensions.

## Features

- **New Project wizard** (`Crust: New Project`). Choose a template (Flutter syntax, SwiftUI syntax or Rust builders), check the target platforms (Android, Windows, Linux, macOS; all are checked by default), then choose a folder, a name and an organization. The new project opens with `lib/main.rs` ready.
- **Add platforms later** (`Crust: Add Platforms to Project`) adds any missing platform folders.
- **Device selector** in the status bar. It lists the desktop, connected Android devices and startable emulators.
- **Run and debug.** F5, the ▷ button in the editor title bar, or the CodeLens above `#[crust::main]` starts the app through the `crust` debug type: output goes to the Debug Console and the debug toolbar gets Restart and Stop (Android apps are stopped on the device too). "Crust: Hot Restart" saves everything and relaunches; `crust.hotRestartOnSave` does it on every save. Crust apps are compiled Rust, so a restart rebuilds incrementally — there is no stateful hot reload.
- **Linting.** `crust analyze` runs when you save, and problems appear in the Problems panel. They include pubspec.yaml mistakes (missing assets or fonts), Android manifest mismatches and clippy lints. Rust compiler problems are hidden by default when rust-analyzer is installed, because it already reports them.
- **Syntax highlighting** inside `flutter! { ... }` and `swift! { ... }`. It covers widgets, named arguments, `Colors.blue`/`.orange` members, `${}`/`{}` string interpolation, `$self.x` bindings and SwiftUI modifiers.
- **pubspec.yaml** validation and completion (with the YAML extension installed). The package commands mirror Flutter:
  - Get Packages, which also runs automatically when pubspec.yaml is saved
  - Upgrade Packages, and Upgrade Packages (Major Versions)
  - List Outdated Packages
  - Add, Add Dev and Remove Dependency
- **Snippets:** `stless`, `stful`, `stlessrs`, `swiftview`, `crustmain`, `setstate`, `set_state`, `widgettest`, `scaffold`, `column`, `row`, `padding`, `dio`, `dioget`, `asyncpressed`, `futurebuilder`, `datatable`, `pickimage`, `pickfile`, `networkimage`, `spawn`, `newwindow`, `windowchannel`, `windowinvoke`.
- **Other commands:** Build... (Windows/macOS/Linux, APK, split APKs, App Bundle), Run Tests, Format, Generate App Icons, Clean, Run Crust Doctor, Launch Emulator, Upgrade Crust SDK.

## Requirements

Rust support comes from [rust-analyzer](https://marketplace.visualstudio.com/items?itemName=rust-lang.rust-analyzer), which VS Code installs with this extension.

The `crust` CLI must be on your PATH, in `~/.cargo/bin`, or set with `crust.cliPath`:

```sh
cargo install --path crates/crust_cli   # from the Crust repository
crust doctor
```

## Settings

| Setting | Default | |
|---|---|---|
| `crust.cliPath` | `""` | Path to `crust`; empty uses PATH or `~/.cargo/bin` |
| `crust.analyzeOnSave` | `true` | Run `crust analyze` on save |
| `crust.analyzer.rustDiagnostics` | `auto` | `auto` / `always` / `never` show rustc and clippy problems |
| `crust.runPubGetOnPubspecChanges` | `true` | Run `crust pub get` when pubspec.yaml is saved |
| `crust.newProjectOrganization` | `com.example` | Default organization for new projects |
| `crust.openProjectInNewWindow` | `false` | Always open new projects in a new window |
| `crust.showRunCodeLens` | `true` | Show Run above `#[crust::main]` |

## Development

```sh
npm install
npm test            # compiles, then runs the unit, grammar and wizard tests
npm run package     # produces crust-<version>.vsix
code --install-extension crust-0.1.0.vsix
```

Press F5 in VS Code with this folder open to launch an Extension Development Host.
