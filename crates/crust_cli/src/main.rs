//! `crust` — the command-line tool for Crust apps (the equivalent of the `flutter` tool).

mod pubspec;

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
    /// Create a new Crust project.
    Create {
        /// Directory / package name (lowercase_with_underscores).
        name: String,
        /// Project description written to pubspec.yaml.
        #[arg(long, default_value = "A new Crust project.")]
        description: String,
        /// UI syntax for the starter code (all three can be mixed in one app).
        #[arg(long, value_enum, default_value_t = Syntax::Flutter)]
        syntax: Syntax,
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
    },
    /// Run the project's tests.
    Test,
    /// Delete build outputs.
    Clean,
    /// Show information about the installed tooling.
    Doctor,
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
    Android,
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
            Platform::Android => "android",
            Platform::Ios => "ios",
            Platform::Web => "web",
        }
    }
}

fn main() {
    let cli = Cli::parse();
    let result = match cli.command {
        Cmd::Create { name, description, syntax } => create(&name, &description, syntax),
        Cmd::Pub { command } => match command {
            PubCmd::Get => project_root().and_then(|root| pub_get(&root, true)),
            PubCmd::Add { package, dev, path, git } => pub_add(&package, dev, path, git),
            PubCmd::Remove { package, dev } => pub_remove(&package, dev),
        },
        Cmd::Run { release, args } => run(release, &args),
        Cmd::Build { platform, debug } => build(platform.unwrap_or_else(Platform::host), !debug),
        Cmd::Test => project_root().and_then(|root| {
            pub_get(&root, false)?;
            cargo(&root, &["test"])
        }),
        Cmd::Clean => clean(),
        Cmd::Doctor => doctor(),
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
    let manifest = pubspec::generate_manifest(&spec)?;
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

fn build(platform: Platform, release: bool) -> Result<()> {
    let host = Platform::host();
    if platform != host {
        match platform {
            Platform::Android | Platform::Ios | Platform::Web => {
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
    for asset in spec.assets() {
        let src = root.join(&asset);
        if !src.exists() {
            bail!("asset '{asset}' listed in pubspec.yaml does not exist");
        }
        copy_recursive(&src, &out_dir.join(asset.trim_end_matches('/')))?;
    }
    println!("✓ Built {}", out_dir.join(&exe).display());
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
    Some(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

fn doctor() -> Result<()> {
    println!("Doctor summary:");
    let mark = |ok: bool| if ok { "[✓]" } else { "[✗]" };
    println!("{} Crust CLI {}", mark(true), env!("CARGO_PKG_VERSION"));
    let sdk = pubspec::sdk_path();
    println!(
        "{} Crust SDK: {}",
        mark(sdk.is_some()),
        sdk.map(|p| p.display().to_string()).unwrap_or_else(|| "not found (set CRUST_SDK)".into())
    );
    let rustc = tool_version("rustc");
    println!("{} Rust: {}", mark(rustc.is_some()), rustc.unwrap_or_else(|| "not installed (https://rustup.rs)".into()));
    let cargo = tool_version("cargo");
    println!("{} Cargo: {}", mark(cargo.is_some()), cargo.unwrap_or_else(|| "not installed".into()));
    println!("{} Host platform: {}", mark(true), Platform::host().name());
    println!("[-] Mobile (android, ios) and web targets: on the roadmap");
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

fn create(name: &str, description: &str, syntax: Syntax) -> Result<()> {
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
    pub_get(&root, false)?;

    println!("Creating project {name}...");
    println!("  {name}/pubspec.yaml");
    println!("  {name}/lib/main.rs");
    println!("  {name}/assets/");
    println!();
    println!("All done! In order to run your application, type:");
    println!();
    println!("  $ cd {name}");
    println!("  $ crust run");
    Ok(())
}
