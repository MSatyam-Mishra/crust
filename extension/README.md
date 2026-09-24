# Crust for Visual Studio Code

Tooling for the Crust UI framework, in the spirit of the Flutter and Dart extensions.

## Features

- **New Project wizard** (`Crust: New Project`). Choose what kind of project to make — application, empty application, application with several screens, game, package, plugin, Wear OS watch app or Android TV app — then the syntax (Flutter, SwiftUI or Rust builders, for the two starter applications), the target platforms, a folder, a name and an organization. Each kind starts the platform step from the platforms it is for, and a package skips it altogether. The new project opens with its main source ready.
- **Add platforms later** (`Crust: Add Platforms to Project`) adds any missing platform folders.
- **Device selector** in the status bar. It lists the desktop, connected Android devices and startable emulators.
- **Run and debug.** F5, the ▷ button in the editor title bar, or the CodeLens above `#[crust::main]` starts the app through the `crust` debug type: output goes to the Debug Console, and the app stays attached (Android apps are stopped on the device too when you stop).
- **Hot reload and the debug tools** in the debug toolbar, like Flutter's:
  - **Hot Reload** (`Ctrl+F5`, `Cmd+F5`) saves everything and rebuilds the changed code into a fresh run. Crust is compiled Rust, so this is a quick rebuild, not a stateful reload; `crust.hotRestartOnSave` does it on every save.
  - **Hot Restart** (`Ctrl+Shift+F5`) throws away every widget's state and rebuilds the tree — instantly, without recompiling.
  - **Widget Inspector**, **Performance Overlay**, and a **Debug Tools...** button with debug paint, the repaint rainbow, slow animations, a widget-tree dump, frame statistics and the window list. Their output appears in the Debug Console.
- **Linting.** `crust analyze` runs when you save, and problems appear in the Problems panel. They include crust.yaml mistakes (missing assets or fonts), Android manifest mismatches and clippy lints. Rust compiler problems are hidden by default when rust-analyzer is installed, because it already reports them.
- **Syntax highlighting** inside `flutter! { ... }` and `swift! { ... }`. It covers widgets, named arguments, `Colors.blue`/`.orange` members, `${}`/`{}` string interpolation, `$self.x` bindings and SwiftUI modifiers.
- **crust.yaml** validation and completion (with the YAML extension installed). The package commands mirror Flutter:
  - Get Packages, which also runs automatically when crust.yaml is saved
  - Upgrade Packages, and Upgrade Packages (Major Versions)
  - List Outdated Packages
  - Add, Add Dev and Remove Dependency
- **Snippets:** `stless`, `stful`, `stlessrs`, `swiftview`, `crustmain`, `setstate`, `set_state`, `widgettest`, `scaffold`, `column`, `row`, `padding`, `dio`, `dioget`, `asyncpressed`, `futurebuilder`, `datatable`, `pickimage`, `pickfile`, `networkimage`, `spawn`, `newwindow`, `windowchannel`, `windowinvoke`.
- **A theme, and file icons.** `Crust Dracula` and `Crust Icons`, in an extension of their own — see below.
- **Other commands:** Build... (Windows/macOS/Linux, APK, split APKs, App Bundle), Run Tests, Format, Generate App Icons, Clean, Run Crust Doctor, Launch Emulator, Upgrade Crust SDK.

## The theme and the icons

The colours live in their own extension, **[Crust Dracula](https://marketplace.visualstudio.com/items?itemName=crust-dev.crust-themes)**,
so they can be had without this one: [Sweet Dracula](https://github.com/PROxZIMA/sweet-dracula)
(PROxZIMA, MIT) with the
orange from Crust's icon in place of its purple, every surface a quarter
darker, and a matching set of file icons. Install it, then `Ctrl+K Ctrl+T` →
**Crust Dracula**, and *File Icon Theme* → **Crust Icons**.

## Requirements

**The SDK.** If the extension cannot find `crust`, it offers to install it the
first time it wakes up — the same offer the Flutter extension makes — and
`Crust: Install SDK...` makes it again whenever you want:

* **Install Crust** clones the SDK into a folder you choose, lets its launcher
  build the `crust` command (installing Rust first if the machine has none),
  and points `crust.cliPath` at it. It then offers to copy the one line that
  puts `crust` on your `PATH` for terminals too.
* **Locate SDK** points at one you already have — any folder with `bin/` and
  `crates/crust` in it.
* **Download** opens the [releases](https://github.com/MSatyam-Mishra/crust/releases)
  page, for the archive rather than a clone.

Declining is remembered, so the offer is made once and not again.

However it gets there, the `crust` command has to be on your `PATH`, in
`~/.cargo/bin`, or named by `crust.cliPath`. By hand:

```sh
cargo install --path crates/crust_cli   # from the Crust repository
crust doctor
```

Rust support itself comes from
[rust-analyzer](https://marketplace.visualstudio.com/items?itemName=rust-lang.rust-analyzer),
which VS Code installs alongside this extension.

## Settings

| Setting | Default | |
|---|---|---|
| `crust.cliPath` | `""` | Path to `crust`; empty uses PATH or `~/.cargo/bin` |
| `crust.analyzeOnSave` | `true` | Run `crust analyze` on save |
| `crust.analyzer.rustDiagnostics` | `auto` | `auto` / `always` / `never` show rustc and clippy problems |
| `crust.runPubGetOnPubspecChanges` | `true` | Run `crust pkg get` when crust.yaml is saved |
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
