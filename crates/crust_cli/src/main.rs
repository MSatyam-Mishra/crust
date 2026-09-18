//! `crust` — the command-line tool for Crust apps (the equivalent of the `flutter` tool).

mod android;
mod icons;
mod platforms;
mod pubspec;
mod tools;

use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{bail, Context, Result};
use clap::{Parser, Subcommand, ValueEnum};

use pubspec::Pubspec;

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
        /// Project description written to pubspec.yaml.
        #[arg(long, default_value = "A new Crust project.")]
        description: String,
        /// UI syntax for the starter code (all three can be mixed in one app).
        #[arg(long, value_enum, default_value_t = Syntax::Flutter)]
        syntax: Syntax,
        /// Reverse-domain organization, used for the Android package and macOS
        /// bundle id (`<org>.<name>`).
        #[arg(long, default_value = "com.example")]
        org: String,
        /// Platform folders to create (comma separated).
        #[arg(long, default_value = "android,windows,linux,macos")]
        platforms: String,
    },
    /// Regenerate every platform's app icons from one square PNG (1024px recommended).
    Icons {
        /// The image; omit to restore the default Crust icon.
        image: Option<PathBuf>,
    },
    /// Manage dependencies declared in pubspec.yaml.
    Pub {
        #[command(subcommand)]
        command: PubCmd,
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
        #[arg(long)]
        detach: bool,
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
    /// Analyze the project's code (rustc + clippy lints and pubspec checks).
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
enum PubCmd {
    /// Resolve pubspec.yaml into Cargo.toml and fetch dependencies.
    Get,
    /// Add a dependency: `crust pub add rand` or `crust pub add rand:^0.8.5`.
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
    /// Update dependencies to the newest versions pubspec.yaml allows (Cargo.lock).
    Upgrade {
        /// Also raise constraints in pubspec.yaml to the latest major versions.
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
        Cmd::Create { name, description, syntax, org, platforms } => {
            platforms::parse_list(&platforms).and_then(|p| create(&name, &description, syntax, &org, &p))
        }
        Cmd::Icons { image } => update_icons(image.as_deref()),
        Cmd::Pub { command } => match command {
            PubCmd::Get => project_root().and_then(|root| pub_get(&root, true)),
            PubCmd::Add { package, dev, path, git } => pub_add(&package, dev, path, git),
            PubCmd::Remove { package, dev } => pub_remove(&package, dev),
            PubCmd::Upgrade { major_versions } => project_root().and_then(|r| tools::pub_upgrade(&r, major_versions)),
            PubCmd::Outdated => project_root().and_then(|r| tools::pub_outdated(&r)),
            PubCmd::Deps { all } => project_root().and_then(|r| tools::pub_deps(&r, all)),
        },
        Cmd::Run { release, device, split, detach, args } => {
            if matches!(device.as_str(), "desktop" | "windows" | "macos" | "linux") {
                run(release, &args)
            } else {
                run_android(release, split, detach, &device)
            }
        }
        Cmd::Stop { device } => project_root().and_then(|root| {
            let spec = Pubspec::load(&root)?;
            let serial = tools::android_serial(&device)?;
            android::stop(&root, &spec, &serial)
        }),
        Cmd::Build { platform, debug, arch, split_per_abi, universal } => {
            build(platform.unwrap_or_else(Platform::host), !debug, &arch, split_per_abi, universal)
        }
        Cmd::Test { args } => project_root().and_then(|root| {
            pub_get(&root, false)?;
            let mut a = vec!["test".to_string()];
            if !args.is_empty() {
                a.push("--".into());
                a.extend(args);
            }
            cargo(&root, &a.iter().map(String::as_str).collect::<Vec<_>>())
        }),
        Cmd::Analyze { machine } => project_root().and_then(|root| {
            pub_get(&root, false)?;
            if tools::analyze(&root, machine)? || machine {
                Ok(())
            } else {
                std::process::exit(1)
            }
        }),
        Cmd::Format { check } => project_root().and_then(|root| {
            pub_get(&root, false)?;
            tools::format(&root, check)
        }),
        Cmd::Devices { machine } => tools::devices(machine),
        Cmd::Emulators { launch, machine } => tools::emulators(launch, machine),
        Cmd::Install { device } => project_root().and_then(|root| {
            let spec = Pubspec::load(&root)?;
            tools::install(&root, &spec, &device)
        }),
        Cmd::Logs { device } => tools::logs(&device),
        Cmd::Screenshot { device, out } => tools::screenshot(&device, out),
        Cmd::Clean => clean(),
        Cmd::Doctor => doctor(),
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

/// Finds the nearest directory containing pubspec.yaml.
fn project_root() -> Result<PathBuf> {
    let mut dir = std::env::current_dir()?;
    loop {
        if dir.join("pubspec.yaml").is_file() {
            return Ok(dir);
        }
        if !dir.pop() {
            bail!("no pubspec.yaml found in this directory or any parent. Create a project with `crust create <name>`");
        }
    }
}

fn cargo(root: &Path, args: &[&str]) -> Result<()> {
    let status = Command::new("cargo")
        .args(args)
        .current_dir(root)
        .status()
        .context("failed to run cargo — is Rust installed? (https://rustup.rs)")?;
    if !status.success() {
        bail!("cargo {} failed", args.join(" "));
    }
    Ok(())
}

/// Regenerates Cargo.toml from pubspec.yaml. With `fetch`, also downloads dependencies.
fn pub_get(root: &Path, fetch: bool) -> Result<()> {
    let spec = Pubspec::load(root)?;
    // windows/runner/Runner.rc (icon, version info) is compiled in by a build script.
    let windows_resources = platforms::windows_rc(root).is_some();
    if windows_resources {
        let build_rs = root.join(".crust").join("build.rs");
        std::fs::create_dir_all(build_rs.parent().unwrap())?;
        if std::fs::read_to_string(&build_rs).ok().as_deref() != Some(platforms::WINDOWS_BUILD_RS) {
            std::fs::write(&build_rs, platforms::WINDOWS_BUILD_RS)?;
        }
    }
    let manifest = pubspec::generate_manifest(&spec, pubspec::Target::Desktop { windows_resources, root: Some(root) })?;
    let path = root.join("Cargo.toml");
    let existing = std::fs::read_to_string(&path).unwrap_or_default();
    if !existing.is_empty() && !existing.starts_with("# GENERATED FILE") {
        bail!("{} exists and was not generated by crust; move it away first", path.display());
    }
    if existing != manifest {
        std::fs::write(&path, manifest)?;
    }
    if fetch {
        println!("Resolving dependencies for {}...", spec.name);
        cargo(root, &["fetch"])?;
        println!("Got dependencies!");
    }
    Ok(())
}

fn latest_version(name: &str) -> Option<String> {
    let out = Command::new("cargo").args(["search", name, "--limit", "1"]).output().ok()?;
    let text = String::from_utf8_lossy(&out.stdout);
    let line = text.lines().next()?;
    let (found, rest) = line.split_once(" = ")?;
    if found.trim() != name {
        return None;
    }
    Some(rest.split('"').nth(1)?.to_string())
}

fn pub_add(package: &str, dev: bool, path: Option<String>, git: Option<String>) -> Result<()> {
    let root = project_root()?;
    let (name, version) = match package.split_once(':') {
        Some((n, v)) => (n.to_string(), Some(v.to_string())),
        None => (package.to_string(), None),
    };
    let entry = if let Some(p) = path {
        format!("\n    path: {p}")
    } else if let Some(g) = git {
        format!("\n    git: {g}")
    } else if name == "crust" {
        "\n    sdk: crust".to_string()
    } else {
        match version.or_else(|| latest_version(&name).map(|v| format!("^{v}"))) {
            Some(v) => v,
            None => bail!("could not find package '{name}' on crates.io; pass a version, e.g. {name}:^1.0.0"),
        }
    };
    let section = if dev { "dev_dependencies" } else { "dependencies" };
    let file = root.join("pubspec.yaml");
    let yaml = std::fs::read_to_string(&file)?;
    std::fs::write(&file, pubspec::add_dependency(&yaml, section, &name, &entry))?;
    println!("Added {name}{} to {section}.", if entry.starts_with('\n') { String::new() } else { format!(": {entry}") });
    pub_get(&root, true)
}

fn pub_remove(package: &str, dev: bool) -> Result<()> {
    let root = project_root()?;
    let section = if dev { "dev_dependencies" } else { "dependencies" };
    let file = root.join("pubspec.yaml");
    let yaml = std::fs::read_to_string(&file)?;
    let (text, removed) = pubspec::remove_dependency(&yaml, section, package);
    if !removed {
        bail!("'{package}' is not listed under {section}");
    }
    std::fs::write(&file, text)?;
    println!("Removed {package} from {section}.");
    pub_get(&root, false)
}

fn run(release: bool, args: &[String]) -> Result<()> {
    let root = project_root()?;
    pub_get(&root, false)?;
    let mut cargo_args = vec!["run"];
    if release {
        cargo_args.push("--release");
    }
    if !args.is_empty() {
        cargo_args.push("--");
        cargo_args.extend(args.iter().map(String::as_str));
    }
    cargo(&root, &cargo_args)
}

fn copy_recursive(from: &Path, to: &Path) -> Result<()> {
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

fn run_android(release: bool, split: bool, detach: bool, device: &str) -> Result<()> {
    let root = project_root()?;
    let spec = Pubspec::load(&root)?;
    let serial = tools::android_serial(device)?;
    android::run(&root, &spec, release, split, &serial, detach)
}

fn build_android(platform: Platform, release: bool, arch: &[Arch], split_per_abi: bool, universal: bool) -> Result<()> {
    let root = project_root()?;
    let spec = Pubspec::load(&root)?;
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
    let host = Platform::host();
    if platform != host {
        match platform {
            Platform::Ios | Platform::Web => {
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
    let root = project_root()?;
    let spec = Pubspec::load(&root)?;
    pub_get(&root, false)?;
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

fn copy_assets(root: &Path, spec: &Pubspec, dest: &Path) -> Result<()> {
    for asset in spec.assets() {
        let src = root.join(&asset);
        if !src.exists() {
            bail!("asset '{asset}' listed in pubspec.yaml does not exist");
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

fn tool_version(cmd: &str) -> Option<String> {
    let out = Command::new(cmd).arg("--version").output().ok()?;
    let text = String::from_utf8_lossy(&out.stdout).trim().to_string();
    (out.status.success() && !text.is_empty()).then_some(text)
}

fn cargo_tool_version(tool: &str) -> Option<String> {
    let out = Command::new("cargo").args([tool, "--version"]).output().ok()?;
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
        details: match pubspec::sdk_path() {
            Some(p) => vec![format!("Crust SDK at {}", p.display())],
            None => vec!["✗ Crust SDK not found (set CRUST_SDK)".into()],
        },
    });

    // Rust toolchain.
    let rustc = tool_version("rustc");
    let cargo = tool_version("cargo");
    let clippy = cargo_tool_version("clippy");
    let rustfmt = tool_version("rustfmt");
    let mut details = vec![
        rustc.clone().unwrap_or_else(|| "✗ rustc not found — install Rust from https://rustup.rs".into()),
        cargo.clone().unwrap_or_else(|| "✗ cargo not found".into()),
    ];
    details.push(clippy.clone().map(|v| format!("{v} (crust analyze)")).unwrap_or_else(|| "✗ clippy missing: rustup component add clippy".into()));
    details.push(rustfmt.clone().map(|v| format!("{v} (crust format)")).unwrap_or_else(|| "✗ rustfmt missing: rustup component add rustfmt".into()));
    checks.push(Check {
        ok: Some(rustc.is_some() && cargo.is_some() && clippy.is_some() && rustfmt.is_some()),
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
            let installed = Command::new("rustup").args(["target", "list", "--installed"]).output().ok()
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
    checks.push(Check { ok: None, title: "iOS and web targets".into(), details: vec!["On the roadmap".into()] });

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

const PUBSPEC_TEMPLATE: &str = include_str!("templates/pubspec.yaml.tmpl");
const MAIN_FLUTTER_TEMPLATE: &str = include_str!("templates/main_flutter.rs.tmpl");
const MAIN_SWIFT_TEMPLATE: &str = include_str!("templates/main_swift.rs.tmpl");
const MAIN_RUST_TEMPLATE: &str = include_str!("templates/main_rust.rs.tmpl");
const GITIGNORE_TEMPLATE: &str = include_str!("templates/gitignore.tmpl");
const README_TEMPLATE: &str = include_str!("templates/README.md.tmpl");
const TEST_FLUTTER_TEMPLATE: &str = include_str!("templates/widget_test_flutter.rs.tmpl");
const TEST_SWIFT_TEMPLATE: &str = include_str!("templates/widget_test_swift.rs.tmpl");

fn create(name: &str, description: &str, syntax: Syntax, org: &str, platform_list: &[String]) -> Result<()> {
    // `crust create .` in an existing project: add missing platform folders.
    if name == "." {
        let root = project_root()?;
        let spec = Pubspec::load(&root)?;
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
        return pub_get(&root, false);
    }
    if !pubspec::is_valid_package_name(name) {
        bail!("'{name}' is not a valid project name: use lowercase_with_underscores, starting with a letter");
    }
    let root = std::env::current_dir()?.join(name);
    if root.exists() && std::fs::read_dir(&root)?.next().is_some() {
        bail!("directory '{}' already exists and is not empty", root.display());
    }
    let fill = |t: &str| t.replace("{{name}}", name).replace("{{description}}", description);
    std::fs::create_dir_all(root.join("lib"))?;
    std::fs::create_dir_all(root.join("assets"))?;
    std::fs::write(root.join("pubspec.yaml"), fill(PUBSPEC_TEMPLATE))?;
    let main_template = match syntax {
        Syntax::Flutter => MAIN_FLUTTER_TEMPLATE,
        Syntax::Swift => MAIN_SWIFT_TEMPLATE,
        Syntax::Rust => MAIN_RUST_TEMPLATE,
    };
    std::fs::write(root.join("lib").join("main.rs"), fill(main_template))?;
    std::fs::write(root.join(".gitignore"), fill(GITIGNORE_TEMPLATE))?;
    std::fs::write(root.join("README.md"), fill(README_TEMPLATE))?;
    std::fs::write(root.join("assets").join(".gitkeep"), "")?;
    std::fs::create_dir_all(root.join("test"))?;
    let test_template = if matches!(syntax, Syntax::Swift) { TEST_SWIFT_TEMPLATE } else { TEST_FLUTTER_TEMPLATE };
    std::fs::write(root.join("test").join("widget_test.rs"), test_template)?;
    let created = platforms::create(&root, platform_list, &platforms::Names { name, description, org })?;
    pub_get(&root, false)?;

    println!("Creating project {name}...");
    println!("  {name}/pubspec.yaml");
    println!("  {name}/lib/main.rs");
    println!("  {name}/assets/");
    println!("  {name}/test/widget_test.rs");
    for dir in created {
        println!("  {name}/{}/", dir.file_name().unwrap().to_string_lossy());
    }
    println!();
    println!("All done! In order to run your application, type:");
    println!();
    println!("  $ cd {name}");
    println!("  $ crust run");
    Ok(())
}
