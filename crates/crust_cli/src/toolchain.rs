//! The Rust toolchain Crust builds with.
//!
//! Flutter ships Dart inside the SDK, so nobody installing Flutter installs
//! Dart. Crust does the same with Rust: the toolchain lives in the SDK, under
//! `bin/cache/rust`, and every build, test and analysis goes through it. A
//! Rust already on the machine is used as it is, so people who have one are
//! not made to download another.
//!
//! What gets used, in order:
//!
//! 1. `CRUST_CARGO` / `CRUST_RUSTUP`, when they are set.
//! 2. The toolchain in the SDK, if it has been installed.
//! 3. Whatever is on `PATH`.

use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{bail, Context, Result};

/// The toolchain `crust rust install` brings in. Pinned, so that every machine
/// building the same app builds it with the same compiler.
pub const PINNED: &str = "1.98.1";

/// Which Rust a command is going to use.
#[derive(Debug, Clone, PartialEq)]
pub enum Source {
    /// The one in the SDK, installed by `crust rust install`.
    Bundled(PathBuf),
    /// One that was already on the machine.
    System(PathBuf),
    /// Named by `CRUST_CARGO` or `CRUST_RUSTUP`.
    Named(PathBuf),
    /// Nothing to build with.
    Missing,
}

impl Source {
    pub fn path(&self) -> Option<&Path> {
        match self {
            Source::Bundled(p) | Source::System(p) | Source::Named(p) => Some(p),
            Source::Missing => None,
        }
    }
}

fn exe(name: &str) -> String {
    format!("{name}{}", std::env::consts::EXE_SUFFIX)
}

/// The SDK's own folder: where `crates/`, `bin/` and the toolchain cache live.
pub fn sdk_root() -> Option<PathBuf> {
    // `sdk_path()` is the framework crate, `<sdk>/crates/crust`.
    let framework = crate::manifest::sdk_path()?;
    framework.parent()?.parent().map(Path::to_path_buf)
}

/// Where a toolchain installed by `crust rust install` lives.
pub fn cache() -> Option<PathBuf> {
    Some(sdk_root()?.join("bin").join("cache").join("rust"))
}

fn bundled(tool: &str) -> Option<PathBuf> {
    let path = cache()?.join("cargo").join("bin").join(exe(tool));
    path.is_file().then_some(path)
}

fn on_path(tool: &str) -> Option<PathBuf> {
    let out = Command::new(tool).arg("--version").output().ok()?;
    out.status.success().then(|| PathBuf::from(tool))
}

/// The tools already looked for. Looking for one means running it, and a build
/// asks several times.
fn found() -> &'static std::sync::Mutex<std::collections::HashMap<String, Source>> {
    static FOUND: std::sync::OnceLock<std::sync::Mutex<std::collections::HashMap<String, Source>>> =
        std::sync::OnceLock::new();
    FOUND.get_or_init(Default::default)
}

/// Where a tool of the toolchain comes from.
pub fn find(tool: &str) -> Source {
    if let Some(known) = found().lock().unwrap().get(tool) {
        return known.clone();
    }
    let source = look_for(tool);
    found().lock().unwrap().insert(tool.to_string(), source.clone());
    source
}

/// Looks again, after something has been installed.
fn forget() {
    found().lock().unwrap().clear();
}

fn look_for(tool: &str) -> Source {
    let named = match tool {
        "cargo" => std::env::var_os("CRUST_CARGO"),
        "rustup" => std::env::var_os("CRUST_RUSTUP"),
        _ => None,
    };
    if let Some(path) = named {
        return Source::Named(PathBuf::from(path));
    }
    if let Some(path) = bundled(tool) {
        return Source::Bundled(path);
    }
    match on_path(tool) {
        Some(path) => Source::System(path),
        None => Source::Missing,
    }
}

/// Points a command at the toolchain in the SDK, so that anything it installs
/// (a target, a component) lands there rather than in the home directory.
fn with_home(mut command: Command, source: &Source) -> Command {
    if matches!(source, Source::Bundled(_)) {
        if let Some(cache) = cache() {
            command.env("RUSTUP_HOME", cache.join("rustup"));
            command.env("CARGO_HOME", cache.join("cargo"));
        }
    }
    command
}

/// `cargo`, ready to run. Falls back to the name alone, so that the error a
/// missing toolchain produces comes from running it.
pub fn cargo() -> Command {
    let source = find("cargo");
    let program = source.path().map(Path::to_path_buf).unwrap_or_else(|| PathBuf::from("cargo"));
    with_home(Command::new(program), &source)
}

/// `rustup`, ready to run, if there is one at all. Rust can be installed
/// without it (a distribution's package, say), and then targets and components
/// are the system's business, not ours.
pub fn rustup() -> Option<Command> {
    let source = find("rustup");
    let program = source.path()?.to_path_buf();
    Some(with_home(Command::new(program), &source))
}

/// `rustup`, or the bare name when there is none, so that a caller which only
/// wants to ask it something gets the failure from running it.
pub fn rustup_or_name() -> Command {
    rustup().unwrap_or_else(|| Command::new("rustup"))
}

/// Where a tool this command downloaded itself should go, so [`tool`] finds it.
///
/// The SDK's own cargo bin directory when there is one, because that is the
/// first place [`tool`] looks and it travels with the SDK rather than leaking
/// into the machine.
pub(crate) fn tool_dir() -> Option<PathBuf> {
    let dir = cache()?.join("cargo").join("bin");
    std::fs::create_dir_all(&dir).ok()?;
    Some(dir)
}

/// The host triple as the wasm-bindgen releases name it. They are built
/// against musl on Linux, so a glibc triple would not match an asset.
pub(crate) fn release_triple() -> &'static str {
    match (std::env::consts::OS, std::env::consts::ARCH) {
        ("windows", _) => "x86_64-pc-windows-msvc",
        ("macos", "aarch64") => "aarch64-apple-darwin",
        ("macos", _) => "x86_64-apple-darwin",
        ("linux", "aarch64") => "aarch64-unknown-linux-musl",
        _ => "x86_64-unknown-linux-musl",
    }
}

pub(crate) fn exe_name(name: &str) -> String {
    exe(name)
}

/// A tool `cargo install` put somewhere: in the SDK when the toolchain is the
/// SDK's, otherwise wherever the machine keeps them.
pub fn tool(name: &str) -> Command {
    if let Some(cache) = cache() {
        let path = cache.join("cargo").join("bin").join(exe(name));
        if path.is_file() {
            return Command::new(path);
        }
    }
    Command::new(name)
}

/// Whether a target (`wasm32-unknown-unknown`, an Android one) is installed,
/// and installing it if not. Targets belong to a toolchain, so this adds them
/// to whichever one Crust is building with.
pub fn ensure_target(target: &str) -> Result<()> {
    let installed = rustup_or_name().args(["target", "list", "--installed"]).output();
    let have = installed.as_ref().map(|o| String::from_utf8_lossy(&o.stdout).contains(target)).unwrap_or(false);
    if have {
        return Ok(());
    }
    if rustup().is_none() && find("rustup") == Source::Missing {
        bail!("the {target} target is missing, and there is no rustup to add it with.
                      `crust rust install` sets up a toolchain Crust can manage itself.");
    }
    println!("Adding the {target} target...");
    let status = rustup_or_name().args(["target", "add", target]).status().context("failed to run rustup")?;
    if !status.success() {
        bail!("could not add the {target} target");
    }
    Ok(())
}

/// One line about the toolchain, for `crust doctor`.
pub fn describe() -> String {
    let source = find("cargo");
    let version = version_of(&source).unwrap_or_else(|| "unknown version".to_string());
    match &source {
        Source::Bundled(_) => format!("{version} (in the Crust SDK)"),
        Source::System(_) => format!("{version} (already on this machine)"),
        Source::Named(path) => format!("{version} (CRUST_CARGO={})", path.display()),
        Source::Missing => "✗ no Rust found — install one with `crust rust install`".to_string(),
    }
}

fn version_of(source: &Source) -> Option<String> {
    let program = source.path()?;
    let out = with_home(Command::new(program), source).arg("--version").output().ok()?;
    let text = String::from_utf8_lossy(&out.stdout).trim().to_string();
    (!text.is_empty()).then_some(text)
}

/// Makes sure there is something to build with, installing the SDK's own
/// toolchain if the machine has none. Returns what will be used.
pub fn ensure() -> Result<Source> {
    match find("cargo") {
        Source::Missing => {
            println!("No Rust found on this machine. Installing the one Crust builds with...");
            install()?;
            forget();
            Ok(find("cargo"))
        }
        found => Ok(found),
    }
}

/// Downloads and installs the toolchain into the SDK.
pub fn install() -> Result<()> {
    let cache = cache().context("could not work out where the Crust SDK is")?;
    let rustup_home = cache.join("rustup");
    let cargo_home = cache.join("cargo");
    std::fs::create_dir_all(&cache).with_context(|| format!("creating {}", cache.display()))?;

    // An installer already in the SDK can install the toolchain by itself.
    let installer = cache.join(exe("rustup-init"));
    if !installer.is_file() {
        let url = format!("https://static.rust-lang.org/rustup/dist/{}/{}", host_triple(), exe("rustup-init"));
        println!("Downloading {url}");
        download(&url, &installer)?;
    }

    println!("Installing Rust {PINNED} into {}", cache.display());
    let status = Command::new(&installer)
        .args(["-y", "--no-modify-path", "--profile", "minimal", "--default-toolchain", PINNED])
        .args(["--component", "clippy", "--component", "rustfmt"])
        .env("RUSTUP_HOME", &rustup_home)
        .env("CARGO_HOME", &cargo_home)
        .status()
        .with_context(|| format!("failed to run {}", installer.display()))?;
    if !status.success() {
        bail!("installing Rust failed");
    }
    println!("✓ Rust {PINNED} is in the SDK. Crust will build with it.");
    Ok(())
}

/// Updates the toolchain in the SDK to the version this Crust pins.
pub fn update() -> Result<()> {
    if bundled("rustup").is_none() {
        // Nothing of ours to update: install it the first time instead.
        return install();
    }
    let mut command = rustup().context("the SDK's rustup has gone missing")?;
    let status = command.args(["toolchain", "install", PINNED]).status().context("failed to run rustup")?;
    if !status.success() {
        bail!("updating Rust failed");
    }
    let mut command = rustup().context("the SDK's rustup has gone missing")?;
    let status = command.args(["default", PINNED]).status().context("failed to run rustup")?;
    if !status.success() {
        bail!("switching to Rust {PINNED} failed");
    }
    // `crust analyze` and `crust format` are these two.
    for component in ["clippy", "rustfmt"] {
        let mut command = rustup().context("the SDK's rustup has gone missing")?;
        let _ = command.args(["component", "add", component]).status();
    }
    println!("✓ The SDK's Rust is {PINNED}.");
    Ok(())
}

/// The platform rustup names this machine by.
fn host_triple() -> &'static str {
    match (std::env::consts::OS, std::env::consts::ARCH) {
        ("windows", "x86_64") => "x86_64-pc-windows-msvc",
        ("windows", "aarch64") => "aarch64-pc-windows-msvc",
        ("macos", "aarch64") => "aarch64-apple-darwin",
        ("macos", _) => "x86_64-apple-darwin",
        ("linux", "aarch64") => "aarch64-unknown-linux-gnu",
        _ => "x86_64-unknown-linux-gnu",
    }
}

/// Fetches a file, using whatever the machine already has to fetch with.
pub(crate) fn download(url: &str, to: &Path) -> Result<()> {
    let temporary = to.with_extension("part");
    let _ = std::fs::remove_file(&temporary);
    let curl = Command::new("curl").args(["-fsSL", url, "-o"]).arg(&temporary).status();
    let fetched = matches!(curl, Ok(status) if status.success());
    if !fetched && cfg!(windows) {
        // Windows has PowerShell even when it has no curl.
        let script = format!(
            "$ProgressPreference='SilentlyContinue'; Invoke-WebRequest -Uri '{url}' -OutFile '{}'",
            temporary.display()
        );
        let status = Command::new("powershell").args(["-NoProfile", "-Command", &script]).status();
        if !matches!(status, Ok(status) if status.success()) {
            bail!("could not download {url}");
        }
    } else if !fetched {
        bail!("could not download {url} (is curl installed?)");
    }
    std::fs::rename(&temporary, to).with_context(|| format!("saving {}", to.display()))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(to, std::fs::Permissions::from_mode(0o755));
    }
    Ok(())
}

/// `crust rust` with no arguments: what Crust builds with, and where it is.
pub fn show() -> Result<()> {
    let cargo = find("cargo");
    println!("Rust:   {}", describe());
    if let Some(path) = cargo.path() {
        println!("cargo:  {}", path.display());
    }
    match find("rustup") {
        Source::Missing => println!("rustup: not found (targets for Android, iOS and the web need one)"),
        source => println!("rustup: {}", source.path().map(|p| p.display().to_string()).unwrap_or_default()),
    }
    if let Some(cache) = cache() {
        println!("SDK toolchain folder: {}", cache.display());
    }
    if matches!(cargo, Source::System(_)) {
        println!("\nCrust is using the Rust already on this machine.");
        println!("`crust rust install` puts Rust {PINNED} in the SDK and uses that instead.");
    }
    Ok(())
}
