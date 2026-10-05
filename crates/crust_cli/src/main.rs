//! `crust` — the command-line tool for Crust apps (the equivalent of the `flutter` tool).

mod android;
mod devtools;
mod github;
mod icons;
mod ios;
mod web;
mod platforms;
mod manifest;
mod registry;
mod toolchain;
mod tools;

use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{bail, Context, Result};
use clap::{Parser, Subcommand, ValueEnum};

use manifest::Manifest;

#[derive(Parser)]
#[command(name = "crust", version, about = "Build beautiful cross-platform apps in Rust, Flutter-style.")]
struct Cli {
    #[command(subcommand)]
    command: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Create a new Crust project, or `crust create .` to add missing platform
    /// folders to an existing one.
    Create {
        /// Directory / package name (lowercase_with_underscores), or `.`.
        name: String,
        /// Project description written to crust.yaml.
        #[arg(long, default_value = "A new Crust project.")]
        description: String,
        /// UI syntax for the starter code (all three can be mixed in one app).
        #[arg(long, value_enum, default_value_t = Syntax::Flutter)]
        syntax: Syntax,
        /// Reverse-domain organization, used for the Android package and macOS
        /// bundle id (`<org>.<name>`).
        #[arg(long, default_value = "com.example")]
        org: String,
        /// Platform folders to create (comma separated). The default depends on
        /// the template: none for a package, `android` for a watch or TV app.
        #[arg(long)]
        platforms: Option<String>,
        /// What kind of project to make. Without it, `crust create` asks.
        #[arg(short = 't', long, value_enum)]
        template: Option<Template>,
    },
    /// Regenerate every platform's app icons from one square PNG (1024px recommended).
    Icons {
        /// The image; omit to restore the default Crust icon.
        image: Option<PathBuf>,
    },
    /// Manage dependencies declared in crust.yaml.
    #[command(alias = "pub")]
    Pkg {
        #[command(subcommand)]
        command: PkgCmd,
    },
    /// Run the app in debug mode (or --release).
    Run {
        #[arg(long)]
        release: bool,
        /// Device id from `crust devices`: `windows`/`macos`/`linux` (desktop, the
        /// default), `android` (first Android device), or an Android serial.
        #[arg(short = 'd', long, default_value = "desktop")]
        device: String,
        /// Android: install split APKs generated from an App Bundle, like Google Play.
        #[arg(long)]
        split: bool,
        /// Android: return after launching instead of streaming the app's logs.
        /// Web: leave the server running and return.
        #[arg(long)]
        detach: bool,
        /// Rebuild and restart automatically whenever a source file changes.
        #[arg(long)]
        watch: bool,
        /// Extra arguments passed to the app.
        #[arg(last = true)]
        args: Vec<String>,
    },
    /// Build a distributable app bundle into build/<platform>/.
    Build {
        /// Target platform (defaults to the host platform).
        platform: Option<Platform>,
        /// Build in debug mode instead of release.
        #[arg(long)]
        debug: bool,
        /// Android CPU architectures, e.g. `--arch arm64 --arch x86_64`
        /// (default: arm64, arm and x86_64, like Flutter).
        #[arg(long, value_enum)]
        arch: Vec<Arch>,
        /// `apk`: one standalone APK per architecture instead of a single fat APK.
        #[arg(long)]
        split_per_abi: bool,
        /// `apks`: one universal APK in the set instead of split APKs.
        #[arg(long)]
        universal: bool,
    },
    /// Run the project's tests (lib/ and test/).
    Test {
        /// Extra arguments for the test runner, e.g. a test name filter.
        #[arg(last = true)]
        args: Vec<String>,
    },
    /// Analyze the project's code (rustc + clippy lints and manifest checks).
    Analyze {
        /// Machine-readable JSON output (used by the VS Code extension).
        #[arg(long)]
        machine: bool,
    },
    /// Format the project's Rust code.
    Format {
        /// Only check formatting; fail if files would change.
        #[arg(long)]
        check: bool,
    },
    /// List all connected devices.
    Devices {
        #[arg(long)]
        machine: bool,
    },
    /// List and launch Android emulators.
    Emulators {
        /// Launch the emulator with this id.
        #[arg(long)]
        launch: Option<String>,
        #[arg(long)]
        machine: bool,
    },
    /// Install the built APK on an attached Android device.
    Install {
        #[arg(short = 'd', long, default_value = "android")]
        device: String,
    },
    /// Stop the app on an Android device.
    Stop {
        #[arg(short = 'd', long, default_value = "android")]
        device: String,
    },
    /// Show log output from the app on an Android device.
    Logs {
        #[arg(short = 'd', long, default_value = "android")]
        device: String,
    },
    /// Take a screenshot of an Android device.
    Screenshot {
        #[arg(short = 'd', long, default_value = "android")]
        device: String,
        /// Output file (default: crust_NN.png).
        #[arg(short = 'o', long)]
        out: Option<PathBuf>,
    },
    /// Delete build outputs.
    Clean,
    /// Show information about the installed tooling.
    Doctor,
    /// The Rust toolchain Crust builds with (Flutter's `flutter dart`).
    Rust {
        #[command(subcommand)]
        command: Option<RustCmd>,
    },
    /// Run cargo from the toolchain Crust builds with.
    Cargo {
        /// Arguments passed straight to cargo.
        #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
        args: Vec<String>,
    },
    /// Configure Crust settings (e.g. the Android SDK location).
    Config {
        #[arg(long)]
        android_sdk: Option<String>,
        /// Reset all settings.
        #[arg(long)]
        clear: bool,
    },
    /// Update the Crust SDK and reinstall this CLI.
    Upgrade,
    /// Print a shell completion script: `crust completion powershell | Out-String | Invoke-Expression`.
    Completion {
        shell: clap_complete::Shell,
    },
}

#[derive(Subcommand)]
enum RustCmd {
    /// Install the toolchain Crust pins, inside the SDK.
    Install,
    /// Bring the SDK's toolchain up to the version this Crust pins.
    Update,
}

#[derive(Subcommand)]
enum PkgCmd {
    /// Resolve crust.yaml into Cargo.toml and fetch dependencies.
    Get,
    /// Add a dependency: `crust pkg add rand` or `crust pkg add rand:^0.8.5`.
    Add {
        /// `name` or `name:version`.
        package: String,
        /// Add to dev_dependencies.
        #[arg(long)]
        dev: bool,
        /// Depend on a local path.
        #[arg(long)]
        path: Option<String>,
        /// Depend on a git repository.
        #[arg(long)]
        git: Option<String>,
    },
    /// Remove a dependency.
    Remove {
        package: String,
        #[arg(long)]
        dev: bool,
    },
    /// Search crustpack.store for a package.
    Search {
        /// A name, a tag, or a word from a description.
        query: String,
        /// Ask the index again rather than using the copy from this hour.
        #[arg(long)]
        refresh: bool,
    },
    /// What crustpack.store knows about one package.
    Info {
        package: String,
        #[arg(long)]
        refresh: bool,
    },
    /// Get a package ready to publish to crustpack.store.
    ///
    /// Writes the portable `Cargo.toml` a package needs to build from git,
    /// checks what the index will ask for, and prints the entry to submit.
    /// Nothing is uploaded: crustpack.store holds no code.
    Publish {
        /// Check and print, but write nothing.
        #[arg(long)]
        check: bool,
        /// Open the pull request that adds this to the index, rather than
        /// printing the entry to submit by hand. Needs `crust pkg login`.
        #[arg(long)]
        submit: bool,
    },
    /// Sign in to GitHub, so `crust pkg publish --submit` can open the pull
    /// request that lists a package.
    ///
    /// Opens a page, waits for a code to be approved, and keeps the token
    /// outside the project. Nothing is written into your repository.
    Login,
    /// Forget the GitHub sign-in.
    Logout,
    /// Which GitHub account `crust pkg` is signed in as.
    Whoami,
    /// Update dependencies to the newest versions crust.yaml allows (Cargo.lock).
    Upgrade {
        /// Also raise constraints in crust.yaml to the latest major versions.
        #[arg(long)]
        major_versions: bool,
    },
    /// Show which dependencies have newer versions.
    Outdated,
    /// Print the dependency tree.
    Deps {
        /// Include transitive dependencies.
        #[arg(long)]
        all: bool,
    },
}

#[derive(Clone, Copy, PartialEq, Eq, ValueEnum)]
enum Arch {
    /// 64-bit ARM: phones and tablets.
    Arm64,
    /// 32-bit ARM: older phones.
    Arm,
    /// 64-bit x86: the Android emulator on PCs.
    #[value(name = "x86_64")]
    X86_64,
}

/// What kind of project `crust create` makes, like `flutter create --template`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
enum Template {
    /// An application: the counter app, and a good place to start.
    App,
    /// An application with nothing in it but a "Hello" screen.
    Empty,
    /// An application with several screens: a list, a details page and settings.
    Skeleton,
    /// A game: a world stepped every frame and drawn on a canvas.
    Game,
    /// A package: a library of widgets and code other Crust apps depend on.
    Package,
    /// A plugin: a package with a different implementation on each platform.
    Plugin,
    /// A watch app for Wear OS: a small, round, dark screen.
    Wear,
    /// A big-screen app for Android TV: rows of cards, large type.
    Tv,
}

impl Template {
    /// The name shown in the menu.
    fn label(self) -> &'static str {
        match self {
            Template::App => "Application",
            Template::Empty => "Empty application",
            Template::Skeleton => "Application with several screens",
            Template::Game => "Game",
            Template::Package => "Package (a library for other apps)",
            Template::Plugin => "Plugin (a package with platform code)",
            Template::Wear => "Wearable app (Wear OS)",
            Template::Tv => "TV app (Android TV)",
        }
    }

    /// The line under the name in the menu.
    fn detail(self) -> &'static str {
        match self {
            Template::App => "The counter app: one screen, a button and state",
            Template::Empty => "One screen that says hello, and nothing else",
            Template::Skeleton => "A list, a details page, settings and a theme",
            Template::Game => "A game loop, a canvas and one-tap controls",
            Template::Package => "No app, no platform folders: lib/lib.rs and tests",
            Template::Plugin => "One Rust API, a different body per platform",
            Template::Wear => "A round-screen layout and large tap targets",
            Template::Tv => "Rows of cards, overscan margins, dark theme",
        }
    }

    /// The value for `--template`.
    fn id(self) -> &'static str {
        match self {
            Template::App => "app",
            Template::Empty => "empty",
            Template::Skeleton => "skeleton",
            Template::Game => "game",
            Template::Package => "package",
            Template::Plugin => "plugin",
            Template::Wear => "wear",
            Template::Tv => "tv",
        }
    }

    /// Packages and plugins are libraries: no `lib/main.rs`, no platform folders.
    fn is_library(self) -> bool {
        matches!(self, Template::Package | Template::Plugin)
    }

    /// Only `app` and `empty` come in all three syntaxes; the rest are written
    /// in the `flutter!` syntax, which they can be rewritten from.
    fn honours_syntax(self) -> bool {
        matches!(self, Template::App | Template::Empty)
    }

    /// The platforms this kind of project is for, when the user did not say.
    fn default_platforms(self) -> &'static str {
        match self {
            // A watch or a TV is an Android device.
            Template::Wear | Template::Tv => "android",
            Template::Package | Template::Plugin => "",
            _ => "android,windows,linux,macos",
        }
    }

    fn all() -> [Template; 8] {
        [
            Template::App,
            Template::Empty,
            Template::Skeleton,
            Template::Game,
            Template::Package,
            Template::Plugin,
            Template::Wear,
            Template::Tv,
        ]
    }
}

#[derive(Clone, Copy, PartialEq, Eq, ValueEnum)]
enum Syntax {
    /// `flutter! { Scaffold(appBar: AppBar(...), body: ...) }`
    Flutter,
    /// `swift! { VStack { Text("Hi").font(.title) } }`
    Swift,
    /// Plain Rust builders: `Scaffold::new().app_bar(...)`
    Rust,
}

#[derive(Clone, Copy, PartialEq, Eq, ValueEnum)]
enum Platform {
    Windows,
    Macos,
    Linux,
    /// Android APK (same as `apk`).
    Android,
    /// Android APK: one fat APK, or one per ABI with `--split-per-abi`.
    Apk,
    /// Android App Bundle (.aab) for Google Play.
    Appbundle,
    /// Android split APKs (.apks set: base + per-ABI/density/language splits).
    Apks,
    Ios,
    Web,
}

impl Platform {
    fn host() -> Platform {
        if cfg!(target_os = "windows") {
            Platform::Windows
        } else if cfg!(target_os = "macos") {
            Platform::Macos
        } else {
            Platform::Linux
        }
    }

    fn name(self) -> &'static str {
        match self {
            Platform::Windows => "windows",
            Platform::Macos => "macos",
            Platform::Linux => "linux",
            Platform::Android | Platform::Apk | Platform::Appbundle | Platform::Apks => "android",
            Platform::Ios => "ios",
            Platform::Web => "web",
        }
    }
}

fn main() {
    // Left behind by `crust upgrade` on Windows.
    if let Ok(exe) = std::env::current_exe() {
        let _ = std::fs::remove_file(exe.with_extension("exe.old"));
    }
    let cli = Cli::parse();
    let result = match cli.command {
        Cmd::Create { name, description, syntax, org, platforms, template } => {
            // `crust create .` only adds platform folders, so it needs no kind.
            let chosen = match (template, name.as_str()) {
                (Some(template), _) => Ok(template),
                (None, ".") => Ok(Template::App),
                (None, _) => ask_template(),
            };
            chosen.and_then(|template| {
                let list = platforms.unwrap_or_else(|| template.default_platforms().to_string());
                let list = platforms::parse_list(&list)?;
                create(&name, &description, syntax, &org, &list, template)
            })
        }
        Cmd::Icons { image } => update_icons(image.as_deref()),
        Cmd::Pkg { command } => match command {
            PkgCmd::Get => project_root().and_then(|root| pkg_get(&root, true)),
            PkgCmd::Add { package, dev, path, git } => pkg_add(&package, dev, path, git),
            PkgCmd::Remove { package, dev } => pkg_remove(&package, dev),
            PkgCmd::Search { query, refresh } => pkg_search(&query, refresh),
            PkgCmd::Info { package, refresh } => pkg_info(&package, refresh),
            PkgCmd::Publish { check, submit } => pkg_publish(check, submit),
            PkgCmd::Login => pkg_login(),
            PkgCmd::Logout => pkg_logout(),
            PkgCmd::Whoami => pkg_whoami(),
            PkgCmd::Upgrade { major_versions } => project_root().and_then(|r| tools::pkg_upgrade(&r, major_versions)),
            PkgCmd::Outdated => project_root().and_then(|r| tools::pkg_outdated(&r)),
            PkgCmd::Deps { all } => project_root().and_then(|r| tools::pkg_deps(&r, all)),
        },
        Cmd::Run { release, device, split, detach, watch, args } => {
            match device.as_str() {
                "desktop" | "windows" | "macos" | "linux" => run(release, watch, &args),
                "chrome" | "web" | "browser" | "edge" | "firefox" => run_web(release, detach),
                _ if is_ios_device(&device) => run_ios(release, &device),
                _ => run_android(release, split, detach, watch, &device),
            }
        }
        Cmd::Stop { device } => project_root().and_then(|root| {
            let spec = Manifest::load(&root)?;
            let serial = tools::android_serial(&device)?;
            android::stop(&root, &spec, &serial)
        }),
        Cmd::Build { platform, debug, arch, split_per_abi, universal } => {
            build(platform.unwrap_or_else(Platform::host), !debug, &arch, split_per_abi, universal)
        }
        Cmd::Test { args } => project_root().and_then(|root| {
            pkg_get(&root, false)?;
            let mut a = vec!["test".to_string()];
            if !args.is_empty() {
                a.push("--".into());
                a.extend(args);
            }
            cargo(&root, &a.iter().map(String::as_str).collect::<Vec<_>>())
        }),
        Cmd::Analyze { machine } => project_root().and_then(|root| {
            pkg_get(&root, false)?;
            if tools::analyze(&root, machine)? || machine {
                Ok(())
            } else {
                std::process::exit(1)
            }
        }),
        Cmd::Format { check } => project_root().and_then(|root| {
            pkg_get(&root, false)?;
            tools::format(&root, check)
        }),
        Cmd::Devices { machine } => tools::devices(machine),
        Cmd::Emulators { launch, machine } => tools::emulators(launch, machine),
        Cmd::Install { device } => project_root().and_then(|root| {
            let spec = Manifest::load(&root)?;
            tools::install(&root, &spec, &device)
        }),
        Cmd::Logs { device } => tools::logs(&device),
        Cmd::Screenshot { device, out } => tools::screenshot(&device, out),
        Cmd::Clean => clean(),
        Cmd::Doctor => doctor(),
        Cmd::Rust { command } => match command {
            None => toolchain::show(),
            Some(RustCmd::Install) => toolchain::install(),
            Some(RustCmd::Update) => toolchain::update(),
        },
        Cmd::Cargo { args } => run_cargo(&args),
        Cmd::Config { android_sdk, clear } => tools::config(android_sdk, clear),
        Cmd::Upgrade => tools::upgrade(),
        Cmd::Completion { shell } => {
            use clap::CommandFactory;
            clap_complete::generate(shell, &mut Cli::command(), "crust", &mut std::io::stdout());
            Ok(())
        }
    };
    if let Err(e) = result {
        eprintln!("error: {e:#}");
        std::process::exit(1);
    }
}

/// Finds the nearest directory containing crust.yaml.
fn project_root() -> Result<PathBuf> {
    let mut dir = std::env::current_dir()?;
    loop {
        if manifest::manifest_path(&dir).is_some() {
            return Ok(dir);
        }
        if !dir.pop() {
            bail!("no crust.yaml found in this directory or any parent. Create a project with `crust create <name>`");
        }
    }
}

/// The project to run or build. A package has no app in it, so saying so here
/// is friendlier than a cargo error about a missing binary.
fn app_root() -> Result<PathBuf> {
    let root = project_root()?;
    if !root.join("lib").join("main.rs").exists() {
        let name = Manifest::load(&root).map(|s| s.name).unwrap_or_else(|_| "this project".to_string());
        bail!(
            "{name} is a package, not an application: it has no lib/main.rs.\n       \
             Run `crust test` here, or `crust run` in an app that depends on it."
        );
    }
    Ok(root)
}

pub(crate) fn cargo(root: &Path, args: &[&str]) -> Result<()> {
    let status = crate::toolchain::cargo()
        .args(args)
        .current_dir(root)
        .status()
        .context("failed to run cargo — is Rust installed? (https://rustup.rs)")?;
    if !status.success() {
        bail!("cargo {} failed", args.join(" "));
    }
    Ok(())
}

/// Regenerates Cargo.toml from crust.yaml. With `fetch`, also downloads dependencies.
fn pkg_get(root: &Path, fetch: bool) -> Result<()> {
    // Nothing can be built without a Rust; if the machine has none, the SDK
    // brings its own, the way Flutter brings Dart.
    toolchain::ensure()?;
    let spec = Manifest::load(root)?;
    // windows/runner/Runner.rc (icon, version info) is compiled in by a build script.
    let windows_resources = platforms::windows_rc(root).is_some();
    if windows_resources {
        let build_rs = root.join(".crust").join("build.rs");
        std::fs::create_dir_all(build_rs.parent().unwrap())?;
        if std::fs::read_to_string(&build_rs).ok().as_deref() != Some(platforms::WINDOWS_BUILD_RS) {
            std::fs::write(&build_rs, platforms::WINDOWS_BUILD_RS)?;
        }
    }
    let manifest = manifest::generate_manifest(&spec, manifest::Target::Desktop { windows_resources, root: Some(root) })?;
    let path = root.join("Cargo.toml");
    let existing = std::fs::read_to_string(&path).unwrap_or_default();
    if !existing.is_empty() && !existing.starts_with("# GENERATED FILE") {
        bail!("{} exists and was not generated by crust; move it away first", path.display());
    }
    if existing != manifest {
        std::fs::write(&path, manifest)?;
    }
    // A dependency on a package the SDK ships is a path dependency, and cargo
    // needs that package's own Cargo.toml — which is generated from its
    // crust.yaml the same way this one was, and is not in a fresh SDK.
    resolve_sdk_packages(&spec)?;
    if fetch {
        println!("Resolving dependencies for {}...", spec.name);
        cargo(root, &["fetch"])?;
        println!("Got dependencies!");
    }
    Ok(())
}

/// Generates the Cargo manifest of every SDK package this project depends on.
///
/// They ship as sources and a `crust.yaml`, because a generated manifest holds
/// absolute paths to wherever the SDK was when it was built. This writes them
/// where they are used, from the SDK this command belongs to.
fn resolve_sdk_packages(spec: &Manifest) -> Result<()> {
    let Some(dependencies) = &spec.dependencies else { return Ok(()) };
    for (name, value) in dependencies {
        if name == "crust" || value.get("sdk").and_then(|s| s.as_str()) != Some("crust") {
            continue;
        }
        let Some(dir) = manifest::sdk_package_path(name) else { continue };
        let package = Manifest::load(&dir).with_context(|| format!("reading the manifest of '{name}'"))?;
        let generated = manifest::generate_manifest(
            &package,
            manifest::Target::Desktop { windows_resources: false, root: Some(&dir) },
        )?;
        let path = dir.join("Cargo.toml");
        let existing = std::fs::read_to_string(&path).unwrap_or_default();
        if !existing.is_empty() && !existing.starts_with("# GENERATED FILE") {
            bail!("{} exists and was not generated by crust; move it away first", path.display());
        }
        if existing != generated {
            std::fs::write(&path, generated)
                .with_context(|| format!("writing {} — is the SDK folder writable?", path.display()))?;
        }
    }
    Ok(())
}

fn latest_version(name: &str) -> Option<String> {
    let out = crate::toolchain::cargo().args(["search", name, "--limit", "1"]).output().ok()?;
    let text = String::from_utf8_lossy(&out.stdout);
    let line = text.lines().next()?;
    let (found, rest) = line.split_once(" = ")?;
    if found.trim() != name {
        return None;
    }
    Some(rest.split('"').nth(1)?.to_string())
}

fn pkg_add(package: &str, dev: bool, path: Option<String>, git: Option<String>) -> Result<()> {
    let root = project_root()?;
    let (name, version) = match package.split_once(':') {
        Some((n, v)) => (n.to_string(), Some(v.to_string())),
        None => (package.to_string(), None),
    };
    let entry = if let Some(p) = path {
        format!("\n    path: {p}")
    } else if let Some(g) = git {
        format!("\n    git: {g}")
    } else if version.is_none() && manifest::sdk_package_path(&name).is_some() {
        // A package the SDK carries — the framework itself, or a design
        // system under its packages/ folder. Asking for a version by name
        // still means crates.io, so there is a way past this.
        "\n    sdk: crust".to_string()
    } else if let Some(entry) = from_registry(&name, version.as_deref())? {
        entry
    } else {
        match version.or_else(|| latest_version(&name).map(|v| format!("^{v}"))) {
            Some(v) => v,
            None => bail!("could not find package '{name}' on crates.io; pass a version, e.g. {name}:^1.0.0"),
        }
    };
    let section = if dev { "dev_dependencies" } else { "dependencies" };
    let file = root.join("crust.yaml");
    let yaml = std::fs::read_to_string(&file)?;
    std::fs::write(&file, manifest::add_dependency(&yaml, section, &name, &entry))?;
    println!("Added {name}{} to {section}.", if entry.starts_with('\n') { String::new() } else { format!(": {entry}") });
    pkg_get(&root, true)
}

/// Looks a name up in crustpack.store and turns it into a manifest entry.
///
/// `Ok(None)` means the index was read and has no such package, so the caller
/// carries on to crates.io. A registry that cannot be reached is only worth a
/// word, not a failure: the name may well be a crate.
fn from_registry(name: &str, version: Option<&str>) -> Result<Option<String>> {
    let found = match registry::find(name) {
        Ok(found) => found,
        Err(error) => {
            println!("crustpack.store could not be reached ({error}); trying crates.io.");
            return Ok(None);
        }
    };
    let Some(package) = found else { return Ok(None) };
    let Some(release) = package.release(version) else {
        let published: Vec<&str> = package.versions.iter().map(|r| r.version.as_str()).collect();
        bail!(
            "crustpack.store has '{name}', but not version {}. It has: {}",
            version.unwrap_or("?"),
            published.join(", ")
        );
    };
    println!("Found {} on crustpack.store: {}", package.summary(), package.description);
    Ok(Some(package.manifest_entry(release)))
}

fn pkg_search(query: &str, refresh: bool) -> Result<()> {
    if refresh {
        registry::fetch(true)?;
    }
    let hits = registry::search(query)?;
    if hits.is_empty() {
        println!("Nothing on crustpack.store matches '{query}'.");
        println!("The index is at {}", registry::url());
        return Ok(());
    }
    println!("{} package{} matching '{query}':\n", hits.len(), if hits.len() == 1 { "" } else { "s" });
    for package in &hits {
        println!("  {}", package.summary());
        println!("    {}", package.description);
        if !package.tags.is_empty() {
            println!("    {}", package.tags.join(", "));
        }
        println!();
    }
    println!("Add one with `crust pkg add <name>`.");
    Ok(())
}

fn pkg_info(name: &str, refresh: bool) -> Result<()> {
    if refresh {
        registry::fetch(true)?;
    }
    let Some(package) = registry::find(name)? else {
        println!("crustpack.store has no package called '{name}'.");
        println!("Try `crust pkg search {name}`.");
        return Ok(());
    };
    println!("{}", package.summary());
    println!("  {}", package.description);
    println!("  repository  {}", package.repository);
    if let Some(homepage) = &package.homepage {
        println!("  homepage    {homepage}");
    }
    if let Some(license) = &package.license {
        println!("  licence     {license}");
    }
    if !package.tags.is_empty() {
        println!("  tags        {}", package.tags.join(", "));
    }
    let versions: Vec<&str> = package.versions.iter().map(|r| r.version.as_str()).collect();
    println!("  versions    {}", versions.join(", "));
    println!();
    println!("Add it with:\n  crust pkg add {}", package.name);
    Ok(())
}

/// Gets a package ready to go into the index: the checks the store will make,
/// the Cargo.toml the package has to commit, and the entry to submit.
fn pkg_publish(check: bool, submit: bool) -> Result<()> {
    let root = project_root()?;
    let spec = Manifest::load(&root)?;
    let mut problems: Vec<String> = Vec::new();

    if root.join("lib").join("main.rs").is_file() {
        bail!(
            "{} is an application, not a package: it has lib/main.rs. crustpack.store lists packages \
             other projects depend on.",
            spec.name
        );
    }
    if !root.join("lib").join("lib.rs").is_file() {
        problems.push("there is no lib/lib.rs, so there is nothing for a project to depend on".into());
    }
    if !manifest::is_valid_package_name(&spec.name) {
        problems.push(format!("`{}` is not a package name: lowercase letters, digits and underscores", spec.name));
    }
    match spec.description.as_deref().map(str::trim) {
        None | Some("") => problems.push("`description:` is missing; it is what shows in search results".into()),
        Some(d) if d.len() < 10 => problems.push(format!("`description:` is only {} characters", d.len())),
        Some(d) if d.len() > 200 => {
            problems.push(format!("`description:` is {} characters; the index allows 200", d.len()))
        }
        _ => {}
    }
    if spec.version.is_none() {
        problems.push("`version:` is missing".into());
    }
    if spec.repository.is_none() {
        problems.push("`repository:` is missing; the index needs to know where the code is".into());
    }
    if spec.license.is_none() {
        problems.push("`license:` is missing (SPDX, e.g. `MIT OR Apache-2.0`)".into());
    }
    if !root.join("README.md").is_file() {
        problems.push("there is no README.md; it is the whole of the package's page on the store".into());
    }
    if spec.publish_to.as_deref() == Some("none") {
        problems.push("`publish_to: 'none'` says not to publish this; remove it to publish".into());
    }

    // The one that is easy to miss: the generated manifest has to be portable
    // before it is any use to someone cloning the package.
    let portable = manifest::generate_manifest_from(
        &spec,
        manifest::Target::Desktop { windows_resources: false, root: Some(&root) },
        manifest::SdkSource::Published,
    );
    let portable = match portable {
        Ok(text) => Some(text),
        Err(error) => {
            problems.push(error.to_string());
            None
        }
    };

    if !problems.is_empty() {
        println!("{} is not ready to publish:", spec.name);
        for problem in &problems {
            println!("  - {problem}");
        }
        bail!("fix the above and run `crust pkg publish` again");
    }
    let portable = portable.expect("checked above");

    let version = spec.version.clone().unwrap_or_default();
    let repository = spec.repository.clone().unwrap_or_default();
    let tag = format!("v{}", version.split('+').next().unwrap_or(&version));

    let entry = index_entry(&spec, &version, &tag, &repository);

    if check {
        println!("{} {version} is ready to publish.
", spec.name);
        println!("{entry}");
        return Ok(());
    }

    std::fs::write(root.join("Cargo.toml"), &portable)?;
    println!("Wrote a portable Cargo.toml: it names the framework by git tag rather than by a path");
    println!("on this machine, so the package builds for whoever installs it. Commit it.");

    if !submit {
        println!("
Then:");
        println!("  git tag {tag} && git push --tags");
        println!("  open a pull request adding this to {}/{}.yaml:
", github::PACKAGES_DIR, spec.name);
        println!("{entry}");
        println!("Or let `crust pkg publish --submit` open that pull request for you.");
        println!("Nothing is uploaded either way: the store keeps the entry, your repository keeps the code.");
        return Ok(());
    }

    // --submit. The tag is the one thing that cannot be checked from here and
    // is the usual reason a submission is sent back, so say it plainly before
    // asking a reviewer to look.
    println!("
Make sure {tag} is pushed — the index checks out that tag, so an entry without one");
    println!("is an entry nobody can install:
  git tag {tag} && git push --tags
");

    let submission = github::submit(&spec.name, &version, &entry)?;
    println!(
        "Opened the pull request that {} {} {version} on crustpack.store:",
        if submission.update { "updates" } else { "adds" },
        spec.name
    );
    println!("  {}", submission.url);
    println!("
It is reviewed by hand, so it is listed once that is merged. Nothing was uploaded:");
    println!("the store keeps the entry, your repository keeps the code.");
    Ok(())
}

/// The index entry for a package: what a pull request adds to
/// `crustpack.store/packages/<name>.yaml`.
fn index_entry(spec: &Manifest, version: &str, tag: &str, repository: &str) -> String {
    let mut entry = String::new();
    entry.push_str(&format!("name: {}
", spec.name));
    entry.push_str(&format!("description: {:?}
", spec.description.as_deref().unwrap_or("").trim()));
    entry.push_str(&format!("repository: {}
", repository.trim_end_matches('/').trim_end_matches(".git")));
    entry.push_str(&format!("license: {}
", spec.license.as_deref().unwrap_or("")));
    if let Some(homepage) = &spec.homepage {
        entry.push_str(&format!("homepage: {homepage}
"));
    }
    if let Some(topics) = spec.topics.as_ref().filter(|t| !t.is_empty()) {
        entry.push_str(&format!("tags: [{}]
", topics.join(", ")));
    }
    entry.push_str("versions:
");
    entry.push_str(&format!("  - version: {version}
    tag: {tag}
"));
    entry
}

fn pkg_login() -> Result<()> {
    if let Some(who) = github::whoami()? {
        println!("Already signed in to GitHub as {who}.");
        println!("Run `crust pkg logout` first to sign in as someone else.");
        return Ok(());
    }
    println!("Signing in to GitHub, so a submission can open its own pull request.");
    println!("This asks for the `public_repo` scope — enough to fork the index and open a request,");
    println!("and nothing else. The token is kept outside this project.");
    let who = github::login()?;
    println!("
Signed in as {who}. `crust pkg publish --submit` will open pull requests as you.");
    Ok(())
}

fn pkg_logout() -> Result<()> {
    if github::logout()? {
        println!("Signed out. The token is still valid on GitHub until you revoke it at");
        println!("https://github.com/settings/applications — do that if it may have leaked.");
    } else {
        println!("Not signed in.");
    }
    Ok(())
}

fn pkg_whoami() -> Result<()> {
    match github::whoami() {
        Ok(Some(who)) => println!("{who}"),
        Ok(None) => println!("Not signed in. Run `crust pkg login`."),
        // Asking GitHub is the honest answer, because a token can be revoked
        // there. But being off the network is not the same as being signed
        // out, and saying so would send someone to sign in again for nothing.
        Err(error) => match github::signed_in_as() {
            Some(who) => println!("{who} (recorded here; could not reach github.com to confirm)"),
            None => return Err(error),
        },
    }
    Ok(())
}

fn pkg_remove(package: &str, dev: bool) -> Result<()> {
    let root = project_root()?;
    let section = if dev { "dev_dependencies" } else { "dependencies" };
    let file = root.join("crust.yaml");
    let yaml = std::fs::read_to_string(&file)?;
    let (text, removed) = manifest::remove_dependency(&yaml, section, package);
    if !removed {
        bail!("'{package}' is not listed under {section}");
    }
    std::fs::write(&file, text)?;
    println!("Removed {package} from {section}.");
    pkg_get(&root, false)
}

/// Builds, runs and stays attached to the app: output is forwarded, and the
/// keys `crust run` prints drive the running app (like `flutter run`).
fn run(release: bool, watch: bool, args: &[String]) -> Result<()> {
    let root = app_root()?;
    pkg_get(&root, false)?;
    // One reader for the whole session: a rebuild restarts the app, not the
    // terminal, and keys typed during a rebuild wait for the new app.
    let keys = devtools::key_reader();
    let mut pending = Vec::new();
    // What the running app asked to keep, handed to the next one.
    let mut saved_state: Option<PathBuf> = None;
    loop {
        match run_attached(&root, release, watch, args, &keys, &mut pending, &mut saved_state)? {
            devtools::Action::Rebuild => println!("\nStarting the new version..."),
            _ => return Ok(()),
        }
    }
}

/// One build-and-run cycle. Returns `Rebuild` when the app should be built again.
#[allow(clippy::too_many_arguments)]
fn run_attached(
    root: &Path,
    release: bool,
    watch: bool,
    args: &[String],
    keys: &std::sync::mpsc::Receiver<char>,
    pending_keys: &mut Vec<char>,
    saved_state: &mut Option<PathBuf>,
) -> Result<devtools::Action> {
    use std::sync::atomic::AtomicBool;
    use std::sync::{Arc, Mutex};

    if !cargo_build(root, release) {
        bail!("the app did not build");
    }
    // The app runs from a copy of what was built. That leaves the original
    // free for the next build to replace while this one is still on the
    // screen, which is what makes a reload feel like one.
    let binary = staged_binary(root, release)?;
    let mut command = Command::new(&binary);
    command.current_dir(root).env("CRUST_DEVTOOLS", "1");
    // Give the app back what the run before it kept.
    match saved_state.take() {
        Some(path) => {
            command.env("CRUST_RESTORE", &path);
        }
        None => {
            command.env_remove("CRUST_RESTORE");
        }
    }
    if !args.is_empty() {
        command.args(args);
    }
    command.stdout(std::process::Stdio::piped());
    let mut child = command.spawn().with_context(|| format!("failed to run {}", binary.display()))?;

    let port = Arc::new(Mutex::new(None));
    let finished = Arc::new(AtomicBool::new(false));
    if let Some(stdout) = child.stdout.take() {
        devtools::forward_output(stdout, port.clone(), finished.clone());
    }

    // The app prints its control port once it is up.
    let mut session = None;
    let mut watcher = devtools::Watcher::new(root);
    let action;
    let mut keys_closed = false;
    loop {
        if session.is_none() {
            // Take the port out of the shared slot, so the log forwarder is
            // never blocked while we connect.
            let found = port.lock().unwrap().take();
            if let Some(found) = found {
                match devtools::Session::connect(found) {
                    Ok(open) => {
                        session = Some(open);
                        println!("\n✓ Running. Type h for the list of keys.");
                        devtools::print_help();
                    }
                    Err(e) => println!("crust: the app's devtools port is unreachable ({e})"),
                }
            }
        }
        if let Some(open) = session.as_mut() {
            // Keys are taken one at a time: whatever follows an `r` belongs to
            // the app that comes after the rebuild.
            let mut next = devtools::Action::Continue;
            while !pending_keys.is_empty() {
                next = devtools::handle_key(pending_keys.remove(0), open);
                if next != devtools::Action::Continue {
                    break;
                }
            }
            if next != devtools::Action::Continue {
                if next == devtools::Action::Rebuild && !cargo_build(root, release) {
                    println!("Still running the last version that built.");
                    continue;
                }
                action = next;
                break;
            }
        }
        if let Ok(Some(status)) = child.try_wait() {
            if !status.success() {
                println!("The app exited with {status}.");
            }
            return Ok(devtools::Action::Quit);
        }
        if watch && watcher.changed() {
            println!("\nSource changed; rebuilding...");
            // The app stays on the screen while this runs — and stays there if
            // it fails, so a half-finished edit costs nothing.
            if !cargo_build(root, release) {
                println!("Still running the last version that built.");
                continue;
            }
            action = devtools::Action::Rebuild;
            break;
        }
        if keys_closed {
            std::thread::sleep(std::time::Duration::from_millis(120));
            continue;
        }
        match keys.recv_timeout(std::time::Duration::from_millis(120)) {
            Ok(key) => {
                // Keys typed before the app is up wait for it.
                pending_keys.push(key);
            }
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => continue,
            // Standard input closed: an editor or a script has finished typing.
            // Keep the session going — the keys it sent may still be waiting for
            // the app to come up — until the app exits or a key ends it.
            Err(_) => keys_closed = true,
        }
    }
    // Before the app goes, ask what it would like back.
    if action == devtools::Action::Rebuild {
        if let Some(open) = session.as_mut() {
            *saved_state = devtools::save_state(open, root);
            if saved_state.is_some() {
                println!("Keeping what the app asked to keep.");
            }
        }
    }
    stop_child(&mut child);
    let _ = finished;
    Ok(action)
}

/// Builds the app, showing whatever cargo has to say about it. Returns whether
/// it built.
fn cargo_build(root: &Path, release: bool) -> bool {
    let mut command = crate::toolchain::cargo();
    command.current_dir(root).arg("build");
    if release {
        command.arg("--release");
    }
    matches!(command.status(), Ok(status) if status.success())
}

/// Copies what cargo built to a file of its own and returns that copy.
///
/// A running program holds its own file open, and on Windows that stops the
/// next build from writing it at all. Running a copy leaves the build free,
/// and the copy sits beside the original, so anything the app looks for next
/// to itself is still there.
fn staged_binary(root: &Path, release: bool) -> Result<PathBuf> {
    let spec = Manifest::load(root)?;
    let profile = if release { "release" } else { "debug" };
    let built = root.join("target").join(profile).join(format!("{}{}", spec.name, std::env::consts::EXE_SUFFIX));
    if !built.is_file() {
        bail!("cargo did not leave {} where it was expected", built.display());
    }
    let staged = built.with_file_name(format!("{}-running{}", spec.name, std::env::consts::EXE_SUFFIX));
    if std::fs::copy(&built, &staged).is_ok() {
        return Ok(staged);
    }
    // That copy is itself still running — an app that was not shut down — so
    // the next one gets a name of its own.
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or_default();
    let fallback = built.with_file_name(format!("{}-running-{stamp}{}", spec.name, std::env::consts::EXE_SUFFIX));
    std::fs::copy(&built, &fallback).with_context(|| format!("copying {}", built.display()))?;
    Ok(fallback)
}

/// Runs cargo from the toolchain Crust builds with, in the project (Flutter's
/// `flutter dart`). Everything after `crust cargo` goes straight to it.
fn run_cargo(args: &[String]) -> Result<()> {
    let mut command = toolchain::cargo();
    if let Ok(root) = project_root() {
        command.current_dir(root);
    }
    let status = command.args(args).status().context("failed to run cargo")?;
    if !status.success() {
        std::process::exit(status.code().unwrap_or(1));
    }
    Ok(())
}

/// Ends the app and everything it started.
fn stop_child(child: &mut std::process::Child) {
    #[cfg(windows)]
    {
        let _ = Command::new("taskkill")
            .args(["/pid", &child.id().to_string(), "/T", "/F"])
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status();
    }
    let _ = child.kill();
    let _ = child.wait();
}

pub(crate) fn copy_recursive(from: &Path, to: &Path) -> Result<()> {
    if from.is_dir() {
        std::fs::create_dir_all(to)?;
        for entry in std::fs::read_dir(from)? {
            let entry = entry?;
            copy_recursive(&entry.path(), &to.join(entry.file_name()))?;
        }
    } else {
        if let Some(parent) = to.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::copy(from, to).with_context(|| format!("copying {}", from.display()))?;
    }
    Ok(())
}

/// Whether this is the name or id of an iPhone, an iPad or a simulator.
fn is_ios_device(device: &str) -> bool {
    if matches!(device, "ios" | "iphone" | "ipad" | "simulator") {
        return true;
    }
    ios::devices().iter().any(|d| d.udid == device || d.name.eq_ignore_ascii_case(device))
}

/// Builds the app for iOS, installs it and launches it.
fn run_ios(release: bool, device: &str) -> Result<()> {
    let root = app_root()?;
    let spec = Manifest::load(&root)?;
    pkg_get(&root, false)?;
    let devices = ios::devices();
    let chosen = devices
        .iter()
        .find(|d| d.udid == device || d.name.eq_ignore_ascii_case(device))
        // `-d ios` (or a simulator name that is not running) takes whatever is
        // there, preferring something already booted.
        .or_else(|| devices.iter().find(|d| d.booted))
        .or_else(|| devices.first());
    match chosen {
        Some(chosen) => ios::run(&root, &spec, release, chosen),
        None => bail!(
            "no iPhone, iPad or simulator found.\n       \
             Start one with `xcrun simctl boot \"iPhone 15\"`, or plug a device in and trust this Mac."
        ),
    }
}

/// Builds the app for the browser, serves it on localhost and opens it.
fn run_web(release: bool, detach: bool) -> Result<()> {
    let root = app_root()?;
    let spec = Manifest::load(&root)?;
    pkg_get(&root, false)?;
    let out = web::build(&root, &spec, release)?;
    let port = web::serve(out.clone(), 0)?;
    let url = format!("http://127.0.0.1:{port}/");
    println!("✓ Serving {} at {url}", out.display());
    // The server lives in this process, so the command stays put; `--detach`
    // only means "do not open a browser for me".
    if !detach {
        web::open_browser(&url);
    }
    println!("  Press Enter to stop serving.");
    let mut line = String::new();
    let _ = std::io::stdin().read_line(&mut line);
    Ok(())
}

fn run_android(release: bool, split: bool, detach: bool, watch: bool, device: &str) -> Result<()> {
    let root = app_root()?;
    let spec = Manifest::load(&root)?;
    let serial = tools::android_serial(device)?;
    // One reader for the whole session, so a rebuild does not leave an older
    // one competing for the keys.
    let keys = devtools::key_reader();
    let mut pending = Vec::new();
    loop {
        match android::run(&root, &spec, release, split, &serial, detach, watch, &keys, &mut pending)? {
            devtools::Action::Rebuild => println!("\nRebuilding..."),
            _ => return Ok(()),
        }
    }
}

fn build_android(platform: Platform, release: bool, arch: &[Arch], split_per_abi: bool, universal: bool) -> Result<()> {
    let root = project_root()?;
    let spec = Manifest::load(&root)?;
    let mut abis: Vec<android::Abi> = Vec::new();
    for a in arch {
        let abi = match a {
            Arch::Arm64 => android::Abi::Arm64,
            Arch::Arm => android::Abi::Arm32,
            Arch::X86_64 => android::Abi::X86_64,
        };
        if !abis.contains(&abi) {
            abis.push(abi);
        }
    }
    if abis.is_empty() {
        abis = vec![android::Abi::Arm64, android::Abi::Arm32, android::Abi::X86_64];
    }
    let outputs = match platform {
        Platform::Appbundle => vec![android::build_app_bundle(&root, &spec, &abis, release)?],
        Platform::Apks => vec![android::build_apk_set(&root, &spec, &abis, release, universal)?],
        _ if split_per_abi => android::build_apk_per_abi(&root, &spec, &abis, release)?,
        _ => vec![android::build_apk(&root, &spec, &abis, release)?],
    };
    for out in outputs {
        let size = std::fs::metadata(&out).map(|m| m.len() as f64 / 1_048_576.0).unwrap_or(0.0);
        println!("✓ Built {} ({size:.1} MB)", out.display());
    }
    Ok(())
}

fn build(platform: Platform, release: bool, arch: &[Arch], split_per_abi: bool, universal: bool) -> Result<()> {
    if matches!(platform, Platform::Android | Platform::Apk | Platform::Appbundle | Platform::Apks) {
        return build_android(platform, release, arch, split_per_abi, universal);
    }
    if platform == Platform::Ios {
        let root = app_root()?;
        let spec = Manifest::load(&root)?;
        pkg_get(&root, false)?;
        let app = ios::build(&root, &spec, release, false)?;
        println!("✓ Built {}", app.display());
        println!("  Install it with `crust run -d <device>`, or open it in Xcode to submit it.");
        return Ok(());
    }
    if platform == Platform::Web {
        let root = app_root()?;
        let spec = Manifest::load(&root)?;
        pkg_get(&root, false)?;
        let out = web::build(&root, &spec, release)?;
        println!("✓ Built {}", out.join("index.html").display());
        println!("  Serve it with `crust run -d chrome`, or put the folder on any web server.");
        return Ok(());
    }
    let host = Platform::host();
    if platform != host {
        match platform {
            Platform::Ios => {
                bail!("the {} target is on the roadmap but not implemented yet", platform.name())
            }
            _ => bail!(
                "building for {} from {} is not supported; build on a {} machine",
                platform.name(),
                host.name(),
                platform.name()
            ),
        }
    }
    let root = app_root()?;
    let spec = Manifest::load(&root)?;
    pkg_get(&root, false)?;
    let mut args = vec!["build"];
    if release {
        args.push("--release");
    }
    cargo(&root, &args)?;

    let profile = if release { "release" } else { "debug" };
    let exe = format!("{}{}", spec.name, std::env::consts::EXE_SUFFIX);
    let out_dir = root.join("build").join(platform.name());
    if out_dir.exists() {
        std::fs::remove_dir_all(&out_dir)?;
    }
    std::fs::create_dir_all(&out_dir)?;
    copy_recursive(&root.join("target").join(profile).join(&exe), &out_dir.join(&exe))?;
    let binary = root.join("target").join(profile).join(&exe);
    let (version_name, build_number) = split_version(spec.version.as_deref().unwrap_or("0.1.0"));

    // macOS: an .app bundle from macos/Runner (Info.plist, AppIcon.icns).
    if platform == Platform::Macos && root.join("macos").join("Runner").join("Info.plist").is_file() {
        let runner = root.join("macos").join("Runner");
        let app = out_dir.join(format!("{}.app", spec.name));
        let contents = app.join("Contents");
        copy_recursive(&binary, &contents.join("MacOS").join(&exe))?;
        let plist = std::fs::read_to_string(runner.join("Info.plist"))?
            .replace("@VERSION_NAME@", &version_name)
            .replace("@BUILD_NUMBER@", &build_number);
        std::fs::write(contents.join("Info.plist"), plist)?;
        if runner.join("AppIcon.icns").is_file() {
            copy_recursive(&runner.join("AppIcon.icns"), &contents.join("Resources").join("AppIcon.icns"))?;
        }
        copy_assets(&root, &spec, &contents.join("Resources"))?;
        println!("✓ Built {}", app.display());
        return Ok(());
    }

    copy_recursive(&binary, &out_dir.join(&exe))?;
    copy_assets(&root, &spec, &out_dir)?;
    // Linux: the launcher entry and icon from linux/.
    if platform == Platform::Linux {
        let desktop = root.join("linux").join(format!("{}.desktop", spec.name));
        if desktop.is_file() {
            copy_recursive(&desktop, &out_dir.join(format!("{}.desktop", spec.name)))?;
        }
        let icon = root.join("linux").join("icon.png");
        if icon.is_file() {
            copy_recursive(&icon, &out_dir.join(format!("{}.png", spec.name)))?;
        }
    }
    println!("✓ Built {}", out_dir.join(&exe).display());
    Ok(())
}

pub(crate) fn copy_assets(root: &Path, spec: &Manifest, dest: &Path) -> Result<()> {
    for asset in spec.assets() {
        let src = root.join(&asset);
        if !src.exists() {
            bail!("asset '{asset}' listed in crust.yaml does not exist");
        }
        copy_recursive(&src, &dest.join(asset.trim_end_matches('/')))?;
    }
    Ok(())
}

/// `1.2.3+4` → ("1.2.3", "4").
pub fn split_version(version: &str) -> (String, String) {
    match version.split_once('+') {
        Some((name, build)) => (name.to_string(), build.to_string()),
        None => (version.to_string(), "1".to_string()),
    }
}

fn update_icons(image: Option<&Path>) -> Result<()> {
    let root = project_root()?;
    let icon = icons::load(image)?;
    let updated = icons::write_all(&root, &icon, platforms::SUPPORTED)?;
    if updated.is_empty() {
        bail!("no platform folders found; add them with `crust create .`");
    }
    println!("✓ Updated app icons for: {}", updated.join(", "));
    Ok(())
}

fn clean() -> Result<()> {
    let root = project_root()?;
    let build_dir = root.join("build");
    if build_dir.exists() {
        std::fs::remove_dir_all(&build_dir)?;
    }
    if root.join("Cargo.toml").exists() {
        cargo(&root, &["clean"])?;
    }
    println!("Cleaned {}", root.display());
    Ok(())
}

fn cargo_tool_version(tool: &str) -> Option<String> {
    let out = crate::toolchain::cargo().args([tool, "--version"]).output().ok()?;
    let text = String::from_utf8_lossy(&out.stdout).trim().to_string();
    (out.status.success() && !text.is_empty()).then_some(text)
}

/// One `crust doctor` category: a headline plus detail lines.
struct Check {
    ok: Option<bool>, // None = informational
    title: String,
    details: Vec<String>,
}

fn doctor() -> Result<()> {
    let mut checks = Vec::new();

    checks.push(Check {
        ok: Some(true),
        title: format!("Crust CLI {} on {}", env!("CARGO_PKG_VERSION"), Platform::host().name()),
        details: match manifest::sdk_path() {
            Some(p) => vec![format!("Crust SDK at {}", p.display())],
            None => vec!["✗ Crust SDK not found (set CRUST_SDK)".into()],
        },
    });

    // Rust toolchain: the SDK's own, or the machine's.
    let cargo = toolchain::find("cargo");
    let have_cargo = cargo != toolchain::Source::Missing;
    let clippy = cargo_tool_version("clippy");
    let rustfmt = cargo_tool_version("fmt");
    let mut details = vec![toolchain::describe()];
    if let Some(path) = cargo.path() {
        details.push(format!("cargo at {}", path.display()));
    }
    details.push(
        clippy
            .clone()
            .map(|v| format!("{v} (crust analyze)"))
            .unwrap_or_else(|| "✗ clippy missing: crust rust install, or rustup component add clippy".into()),
    );
    details.push(
        rustfmt
            .clone()
            .map(|v| format!("{v} (crust format)"))
            .unwrap_or_else(|| "✗ rustfmt missing: crust rust install, or rustup component add rustfmt".into()),
    );
    if matches!(cargo, toolchain::Source::System(_)) {
        details.push(format!("`crust rust install` puts Rust {} in the SDK instead", toolchain::PINNED));
    }
    checks.push(Check {
        ok: Some(have_cargo && clippy.is_some() && rustfmt.is_some()),
        title: "Rust toolchain".into(),
        details,
    });

    // Desktop build tools.
    if cfg!(windows) {
        let vswhere = std::path::PathBuf::from(std::env::var("ProgramFiles(x86)").unwrap_or_default())
            .join("Microsoft Visual Studio")
            .join("Installer")
            .join("vswhere.exe");
        let vs = Command::new(vswhere)
            .args(["-products", "*", "-requires", "Microsoft.VisualStudio.Component.VC.Tools.x86.x64", "-property", "displayName"])
            .output()
            .ok()
            .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
            .filter(|s| !s.is_empty());
        checks.push(Check {
            ok: Some(vs.is_some()),
            title: "Windows desktop (Visual Studio C++ build tools)".into(),
            details: vec![vs.unwrap_or_else(|| "✗ Install Visual Studio Build Tools with the \"Desktop development with C++\" workload".into())],
        });
    }

    // Android.
    match android::Sdk::find() {
        Ok(sdk) => {
            let java = Command::new("java").arg("-version").output().ok().map(|o| {
                String::from_utf8_lossy(&o.stderr).lines().next().unwrap_or_default().to_string()
            });
            let installed = crate::toolchain::rustup_or_name().args(["target", "list", "--installed"]).output().ok()
                .map(|o| String::from_utf8_lossy(&o.stdout).to_string()).unwrap_or_default();
            let targets: Vec<&str> = ["aarch64-linux-android", "armv7-linux-androideabi", "x86_64-linux-android"]
                .into_iter().filter(|t| installed.contains(t)).collect();
            let mut details = vec![
                format!("Android SDK at {}", sdk.root.display()),
                format!("NDK at {}", sdk.ndk.display()),
                format!("Build tools at {}", sdk.build_tools.display()),
            ];
            details.push(match &java {
                Some(j) if !j.is_empty() => format!("Java: {j}"),
                _ => "✗ Java not found (needed for signing and App Bundles) — install a JDK".into(),
            });
            details.push(if targets.is_empty() {
                "Rust Android targets: none yet (installed automatically on first build)".into()
            } else {
                format!("Rust Android targets: {}", targets.join(", "))
            });
            checks.push(Check { ok: Some(java.is_some()), title: "Android toolchain".into(), details });
        }
        Err(e) => checks.push(Check {
            ok: Some(false),
            title: "Android toolchain".into(),
            details: vec![format!("✗ {e}"), "Or point Crust at it: crust config --android-sdk <path>".into()],
        }),
    }

    // VS Code.
    let code = if cfg!(windows) { "code.cmd" } else { "code" };
    if let Ok(out) = Command::new(code).arg("--list-extensions").output() {
        let has = String::from_utf8_lossy(&out.stdout).lines().any(|l| l.to_lowercase().ends_with(".crust"));
        checks.push(Check {
            ok: Some(has),
            title: "VS Code".into(),
            details: vec![if has {
                "Crust extension installed".into()
            } else {
                "✗ Crust extension not installed — build it from the repository's extension/ folder".into()
            }],
        });
    }

    // Devices.
    let devices = tools::list_devices();
    checks.push(Check {
        ok: None,
        title: format!("Connected device{} ({} available)", if devices.len() == 1 { "" } else { "s" }, devices.len()),
        details: devices.iter().map(|d| format!("{} • {}", d.name, d.id)).collect(),
    });
    // The web target needs two things a plain Rust install does not have.
    let has_wasm = crate::toolchain::rustup_or_name()
        .args(["target", "list", "--installed"])
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).contains(web::TARGET))
        .unwrap_or(false);
    let has_bindgen = Command::new("wasm-bindgen").arg("--version").output().is_ok();
    checks.push(Check {
        ok: Some(has_wasm && has_bindgen),
        title: "Web (Chrome)".into(),
        details: vec![if has_wasm && has_bindgen {
            "WebAssembly target and wasm-bindgen found".into()
        } else {
            format!(
                "run `rustup target add {}` and `cargo install wasm-bindgen-cli`",
                web::TARGET
            )
        }],
    });
    // iOS needs a Mac with Xcode; there is nothing to check for anywhere else.
    if cfg!(target_os = "macos") {
        let xcode = Command::new("xcrun").args(["--find", "clang"]).output().map(|o| o.status.success()).unwrap_or(false);
        let has_target = crate::toolchain::rustup_or_name()
            .args(["target", "list", "--installed"])
            .output()
            .map(|o| String::from_utf8_lossy(&o.stdout).contains(ios::DEVICE_TARGET))
            .unwrap_or(false);
        checks.push(Check {
            ok: Some(xcode && has_target),
            title: "iOS (Xcode)".into(),
            details: vec![if xcode && has_target {
                "Xcode tools and the iOS target found".into()
            } else if !xcode {
                "install Xcode, then run `xcode-select --install`".into()
            } else {
                format!("run `rustup target add {}`", ios::DEVICE_TARGET)
            }],
        });
    } else {
        checks.push(Check {
            ok: None,
            title: "iOS".into(),
            details: vec!["iOS apps can only be built on a Mac with Xcode".into()],
        });
    }

    println!("Doctor summary:");
    for c in &checks {
        let mark = match c.ok {
            Some(true) => "[✓]",
            Some(false) => "[✗]",
            None => "[•]",
        };
        println!("{mark} {}", c.title);
        for d in &c.details {
            println!("    • {d}");
        }
    }
    let failed = checks.iter().filter(|c| c.ok == Some(false)).count();
    println!();
    if failed == 0 {
        println!("• No issues found!");
    } else {
        println!("! Doctor found issues in {failed} categor{}.", if failed == 1 { "y" } else { "ies" });
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// crust create
// ---------------------------------------------------------------------------

const MANIFEST_TEMPLATE: &str = include_str!("templates/crust.yaml.tmpl");
const MAIN_FLUTTER_TEMPLATE: &str = include_str!("templates/main_flutter.rs.tmpl");
const MAIN_SWIFT_TEMPLATE: &str = include_str!("templates/main_swift.rs.tmpl");
const MAIN_RUST_TEMPLATE: &str = include_str!("templates/main_rust.rs.tmpl");
const GITIGNORE_TEMPLATE: &str = include_str!("templates/gitignore.tmpl");
const README_TEMPLATE: &str = include_str!("templates/README.md.tmpl");
const TEST_FLUTTER_TEMPLATE: &str = include_str!("templates/widget_test_flutter.rs.tmpl");
const TEST_SWIFT_TEMPLATE: &str = include_str!("templates/widget_test_swift.rs.tmpl");
const EMPTY_FLUTTER_TEMPLATE: &str = include_str!("templates/empty/main_flutter.rs.tmpl");
const EMPTY_SWIFT_TEMPLATE: &str = include_str!("templates/empty/main_swift.rs.tmpl");
const EMPTY_RUST_TEMPLATE: &str = include_str!("templates/empty/main_rust.rs.tmpl");
const SKELETON_MAIN_TEMPLATE: &str = include_str!("templates/skeleton/main.rs.tmpl");
const SKELETON_ITEMS_TEMPLATE: &str = include_str!("templates/skeleton/items.rs.tmpl");
const SKELETON_SETTINGS_TEMPLATE: &str = include_str!("templates/skeleton/settings.rs.tmpl");
const GAME_MAIN_TEMPLATE: &str = include_str!("templates/game/main.rs.tmpl");
const WEAR_MAIN_TEMPLATE: &str = include_str!("templates/wear/main.rs.tmpl");
const TV_MAIN_TEMPLATE: &str = include_str!("templates/tv/main.rs.tmpl");
const PACKAGE_MANIFEST_TEMPLATE: &str = include_str!("templates/package/crust.yaml.tmpl");
const PACKAGE_README_TEMPLATE: &str = include_str!("templates/package/README.md.tmpl");
const PACKAGE_LIB_TEMPLATE: &str = include_str!("templates/package/lib.rs.tmpl");
const PACKAGE_TEST_TEMPLATE: &str = include_str!("templates/package/test.rs.tmpl");
const PLUGIN_LIB_TEMPLATE: &str = include_str!("templates/plugin/lib.rs.tmpl");
const PLUGIN_PLATFORM_TEMPLATE: &str = include_str!("templates/plugin/platform.rs.tmpl");
const PLUGIN_TEST_TEMPLATE: &str = include_str!("templates/plugin/test.rs.tmpl");

/// One answer to the question below: a number, a name such as `game`, or
/// nothing at all, which takes the first (and most common) kind.
fn parse_template_choice(answer: &str) -> Option<Template> {
    let all = Template::all();
    let answer = answer.trim().to_lowercase();
    if answer.is_empty() {
        return Some(Template::App);
    }
    if let Ok(number) = answer.parse::<usize>() {
        return all.get(number.checked_sub(1)?).copied();
    }
    all.iter().find(|t| t.id() == answer).copied()
}

/// Asks which kind of project to make, the way `crust create` does when
/// `--template` was not given. Without a terminal (a script, an editor) the
/// answer is the application template.
fn ask_template() -> Result<Template> {
    use std::io::IsTerminal;
    if !std::io::stdin().is_terminal() {
        return Ok(Template::App);
    }
    println!("What kind of project do you want to create?");
    println!();
    let all = Template::all();
    for (i, template) in all.iter().enumerate() {
        println!("  {}) {:<36} {}", i + 1, template.label(), template.detail());
    }
    println!();
    loop {
        print!("Choose 1-{} [1]: ", all.len());
        use std::io::Write;
        let _ = std::io::stdout().flush();
        let mut line = String::new();
        if std::io::stdin().read_line(&mut line)? == 0 {
            // Standard input ended: take the default rather than loop forever.
            return Ok(Template::App);
        }
        if let Some(template) = parse_template_choice(&line) {
            return Ok(template);
        }
        println!("Please answer with a number from 1 to {}, or a name such as `game`.", all.len());
    }
}

fn create(
    name: &str,
    description: &str,
    syntax: Syntax,
    org: &str,
    platform_list: &[String],
    template: Template,
) -> Result<()> {
    // `crust create .` in an existing project: add missing platform folders.
    if name == "." {
        let root = project_root()?;
        let spec = Manifest::load(&root)?;
        let names = platforms::Names {
            name: &spec.name,
            description: spec.description.as_deref().unwrap_or(""),
            org,
        };
        let created = platforms::create(&root, platform_list, &names)?;
        if created.is_empty() {
            println!("All requested platform folders already exist.");
        }
        for dir in created {
            println!("  created {}/", dir.strip_prefix(&root).unwrap_or(&dir).display());
        }
        return pkg_get(&root, false);
    }
    if !manifest::is_valid_package_name(name) {
        bail!("'{name}' is not a valid project name: use lowercase_with_underscores, starting with a letter");
    }
    let root = std::env::current_dir()?.join(name);
    if root.exists() && std::fs::read_dir(&root)?.next().is_some() {
        bail!("directory '{}' already exists and is not empty", root.display());
    }
    if !template.honours_syntax() && syntax != Syntax::Flutter {
        println!("Note: the {} template is written in the `flutter!` syntax.", template.id());
        println!("      All three syntaxes work in one app, so you can rewrite any part of it.");
    }
    let fill = |t: &str| t.replace("{{name}}", name).replace("{{description}}", description);
    std::fs::create_dir_all(root.join("lib"))?;
    std::fs::create_dir_all(root.join("test"))?;
    std::fs::write(root.join(".gitignore"), fill(GITIGNORE_TEMPLATE))?;

    // Every template writes its own sources; the list is printed at the end.
    let mut files: Vec<String> = vec!["crust.yaml".into()];
    let write = |relative: &str, text: String| -> Result<()> {
        let path = root.join(relative);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(path, text)?;
        Ok(())
    };

    if template.is_library() {
        std::fs::write(root.join("crust.yaml"), fill(PACKAGE_MANIFEST_TEMPLATE))?;
        std::fs::write(root.join("README.md"), fill(PACKAGE_README_TEMPLATE))?;
        match template {
            Template::Plugin => {
                write("lib/lib.rs", fill(PLUGIN_LIB_TEMPLATE))?;
                write("lib/platform.rs", fill(PLUGIN_PLATFORM_TEMPLATE))?;
                write("test/plugin_test.rs", fill(PLUGIN_TEST_TEMPLATE))?;
                files.extend(["lib/lib.rs".into(), "lib/platform.rs".into(), "test/plugin_test.rs".into()]);
            }
            _ => {
                write("lib/lib.rs", fill(PACKAGE_LIB_TEMPLATE))?;
                write("test/package_test.rs", fill(PACKAGE_TEST_TEMPLATE))?;
                files.extend(["lib/lib.rs".into(), "test/package_test.rs".into()]);
            }
        }
    } else {
        std::fs::write(root.join("crust.yaml"), fill(MANIFEST_TEMPLATE))?;
        std::fs::write(root.join("README.md"), fill(README_TEMPLATE))?;
        std::fs::create_dir_all(root.join("assets"))?;
        std::fs::write(root.join("assets").join(".gitkeep"), "")?;
        let main_template = match (template, syntax) {
            (Template::App, Syntax::Flutter) => MAIN_FLUTTER_TEMPLATE,
            (Template::App, Syntax::Swift) => MAIN_SWIFT_TEMPLATE,
            (Template::App, Syntax::Rust) => MAIN_RUST_TEMPLATE,
            (Template::Empty, Syntax::Flutter) => EMPTY_FLUTTER_TEMPLATE,
            (Template::Empty, Syntax::Swift) => EMPTY_SWIFT_TEMPLATE,
            (Template::Empty, Syntax::Rust) => EMPTY_RUST_TEMPLATE,
            (Template::Skeleton, _) => SKELETON_MAIN_TEMPLATE,
            (Template::Game, _) => GAME_MAIN_TEMPLATE,
            (Template::Wear, _) => WEAR_MAIN_TEMPLATE,
            (Template::Tv, _) => TV_MAIN_TEMPLATE,
            // Libraries were handled above.
            (Template::Package | Template::Plugin, _) => unreachable!(),
        };
        write("lib/main.rs", fill(main_template))?;
        files.push("lib/main.rs".into());
        if template == Template::Skeleton {
            write("lib/items.rs", fill(SKELETON_ITEMS_TEMPLATE))?;
            write("lib/settings.rs", fill(SKELETON_SETTINGS_TEMPLATE))?;
            files.extend(["lib/items.rs".into(), "lib/settings.rs".into()]);
        }
        files.push("assets/".into());
        // Only the counter app has the button the stock test taps.
        if template == Template::App {
            let test_template =
                if matches!(syntax, Syntax::Swift) { TEST_SWIFT_TEMPLATE } else { TEST_FLUTTER_TEMPLATE };
            write("test/widget_test.rs", test_template.to_string())?;
            files.push("test/widget_test.rs".into());
        }
    }

    let created = platforms::create(&root, platform_list, &platforms::Names { name, description, org })?;
    tune_android_manifest(&root, template)?;
    pkg_get(&root, false)?;

    println!("Creating {} {name}...", template.label().to_lowercase());
    for file in &files {
        println!("  {name}/{file}");
    }
    for dir in created {
        println!("  {name}/{}/", dir.file_name().unwrap().to_string_lossy());
    }
    println!();
    if template.is_library() {
        println!("All done! To check that it works, type:");
        println!();
        println!("  $ cd {name}");
        println!("  $ crust test");
        println!();
        println!("Apps use it by adding it to their crust.yaml:");
        println!();
        println!("  dependencies:");
        println!("    {name}:");
        println!("      path: ../{name}");
    } else {
        println!("All done! In order to run your application, type:");
        println!();
        println!("  $ cd {name}");
        match template {
            Template::Wear | Template::Tv => {
                println!("  $ crust run -d <device>      # a watch, a TV, or an emulator");
                println!();
                println!("It also runs in a window on this computer with `crust run`.");
            }
            _ => println!("  $ crust run"),
        }
    }
    Ok(())
}

/// Watches and televisions are Android devices with their own manifest entries:
/// without them the launcher does not offer the app.
fn tune_android_manifest(root: &Path, template: Template) -> Result<()> {
    let extra = match template {
        Template::Wear => WEAR_MANIFEST_FEATURES,
        Template::Tv => TV_MANIFEST_FEATURES,
        _ => return Ok(()),
    };
    let Some(manifest) = platforms::android_manifest(root) else { return Ok(()) };
    let text = std::fs::read_to_string(&manifest)?;
    let anchor = "    <uses-sdk";
    if !text.contains(anchor) || text.contains("hardware.type.watch") || text.contains("software.leanback") {
        return Ok(());
    }
    let mut text = text.replacen(anchor, &format!("{extra}{anchor}"), 1);
    if template == Template::Tv {
        // A TV app is started from the leanback launcher, not the phone one.
        let launcher = "                <category android:name=\"android.intent.category.LAUNCHER\" />";
        let with_tv = format!(
            "{launcher}\n                <category android:name=\"android.intent.category.LEANBACK_LAUNCHER\" />"
        );
        text = text.replacen(launcher, &with_tv, 1);
    }
    std::fs::write(&manifest, text)?;
    Ok(())
}

/// Tells Android that this app is a watch face, not a phone app.
const WEAR_MANIFEST_FEATURES: &str = "    <!-- Wear OS: a watch app that stands on its own. -->\n    <uses-feature android:name=\"android.hardware.type.watch\" />\n\n";

/// Tells Android that this app belongs on a television.
const TV_MANIFEST_FEATURES: &str = "    <!-- Android TV: shown by the leanback launcher, and no touchscreen. -->\n    <uses-feature android:name=\"android.software.leanback\" android:required=\"true\" />\n    <uses-feature android:name=\"android.hardware.touchscreen\" android:required=\"false\" />\n\n";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_project_kind_can_be_a_number_or_a_name() {
        assert_eq!(parse_template_choice("1"), Some(Template::App));
        assert_eq!(parse_template_choice("4"), Some(Template::Game));
        assert_eq!(parse_template_choice("8\n"), Some(Template::Tv));
        // Enter alone takes the application, the way the prompt says.
        assert_eq!(parse_template_choice("  "), Some(Template::App));
        assert_eq!(parse_template_choice("Package"), Some(Template::Package));
        assert_eq!(parse_template_choice("wear"), Some(Template::Wear));
        // Out of range, or not a kind at all: ask again.
        assert_eq!(parse_template_choice("0"), None);
        assert_eq!(parse_template_choice("9"), None);
        assert_eq!(parse_template_choice("nope"), None);
    }

    #[test]
    fn each_kind_knows_the_platforms_it_is_for() {
        for template in Template::all() {
            let list = platforms::parse_list(template.default_platforms()).unwrap_or_else(|e| panic!("{}: {e}", template.id()));
            match template {
                Template::Package | Template::Plugin => assert!(list.is_empty(), "{}", template.id()),
                Template::Wear | Template::Tv => assert_eq!(list, ["android"], "{}", template.id()),
                _ => assert_eq!(list.len(), 4, "{}", template.id()),
            }
            // Libraries are the ones without an app in them.
            assert_eq!(template.is_library(), list.is_empty(), "{}", template.id());
        }
    }
}
