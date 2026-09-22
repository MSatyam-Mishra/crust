//! Tooling commands: analyze, format, devices, emulators, install, logs,
//! screenshot, config, upgrade and the `pub` extras (upgrade, outdated, deps).

use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};

use crate::android::{self, Sdk};
use crate::platforms;
use crate::pubspec::{self, Pubspec};

// ---------------------------------------------------------------------------
// Config (~/.crust/config.json)
// ---------------------------------------------------------------------------

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct Config {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub android_sdk: Option<String>,
}

fn config_path() -> Option<PathBuf> {
    let home = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE"))?;
    Some(PathBuf::from(home).join(".crust").join("config.json"))
}

pub fn load_config() -> Config {
    config_path()
        .and_then(|p| std::fs::read_to_string(p).ok())
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

pub fn config(android_sdk: Option<String>, clear: bool) -> Result<()> {
    let mut cfg = load_config();
    let path = config_path().context("no home directory")?;
    if clear {
        cfg = Config::default();
    }
    if let Some(sdk) = android_sdk {
        if !Path::new(&sdk).join("platform-tools").is_dir() {
            bail!("'{sdk}' doesn't look like an Android SDK (no platform-tools/)");
        }
        cfg.android_sdk = Some(sdk);
    }
    std::fs::create_dir_all(path.parent().unwrap())?;
    std::fs::write(&path, serde_json::to_string_pretty(&cfg)?)?;
    println!("Settings ({}):", path.display());
    println!("  android-sdk: {}", cfg.android_sdk.as_deref().unwrap_or("(auto-detect)"));
    Ok(())
}

// ---------------------------------------------------------------------------
// analyze
// ---------------------------------------------------------------------------

/// One problem, in the shape the VS Code extension consumes (`--machine`).
#[derive(Debug, Serialize)]
pub struct Diagnostic {
    pub severity: String,
    pub message: String,
    pub file: String,
    pub line: usize,
    pub column: usize,
    pub end_line: usize,
    pub end_column: usize,
    pub code: Option<String>,
    pub source: String,
}

fn line_of(text: &str, needle: &str) -> usize {
    text.lines().position(|l| l.contains(needle)).map(|i| i + 1).unwrap_or(1)
}

/// Project-level checks that the Rust compiler can't do (pubspec.yaml, platform folders).
fn check_project(root: &Path, out: &mut Vec<Diagnostic>) {
    let pubspec_file = root.join("pubspec.yaml");
    let text = std::fs::read_to_string(&pubspec_file).unwrap_or_default();
    let mut push = |severity: &str, message: String, file: &str, line: usize, code: &str| {
        out.push(Diagnostic {
            severity: severity.into(),
            message,
            file: file.into(),
            line,
            column: 1,
            end_line: line,
            end_column: 200,
            code: Some(code.into()),
            source: "crust".into(),
        });
    };
    let spec = match Pubspec::load(root) {
        Ok(s) => s,
        Err(e) => {
            push("error", format!("{e:#}"), "pubspec.yaml", 1, "invalid_pubspec");
            return;
        }
    };
    for asset in spec.assets() {
        if !root.join(&asset).exists() {
            push("error", format!("Asset '{asset}' doesn't exist."), "pubspec.yaml", line_of(&text, &asset), "asset_does_not_exist");
        }
    }
    if let Ok(yaml) = serde_yaml::from_str::<serde_yaml::Value>(&text) {
        let fonts = yaml.get("crust").and_then(|c| c.get("fonts")).and_then(|f| f.as_sequence());
        for family in fonts.into_iter().flatten() {
            for font in family.get("fonts").and_then(|f| f.as_sequence()).into_iter().flatten() {
                if let Some(asset) = font.get("asset").and_then(|a| a.as_str()) {
                    if !root.join(asset).is_file() {
                        push("error", format!("Font file '{asset}' doesn't exist."), "pubspec.yaml", line_of(&text, asset), "font_does_not_exist");
                    }
                }
            }
        }
    }
    if let Some(manifest) = platforms::android_manifest(root) {
        let m = std::fs::read_to_string(&manifest).unwrap_or_default();
        let expected = format!("android:value=\"{}\"", spec.name);
        if m.contains("android.app.lib_name") && !m.contains(&expected) {
            push(
                "error",
                format!("android.app.lib_name must be \"{}\" (the `name` in pubspec.yaml), or the app won't start.", spec.name),
                "android/app/src/main/AndroidManifest.xml",
                line_of(&m, "android.app.lib_name"),
                "android_lib_name_mismatch",
            );
        }
    }
    let main = root.join("lib").join("main.rs");
    if main.is_file() {
        let src = std::fs::read_to_string(&main).unwrap_or_default();
        if !src.contains("crust::main") && platforms::android_manifest(root).is_some() {
            push(
                "warning",
                "`fn main` should be marked #[crust::main] (needed for Android and for pubspec fonts).".into(),
                "lib/main.rs",
                line_of(&src, "fn main"),
                "missing_crust_main",
            );
        }
    }
}

/// Runs clippy (and project checks) and returns the diagnostics for project files.
pub fn collect_diagnostics(root: &Path) -> Result<Vec<Diagnostic>> {
    let mut out = Vec::new();
    check_project(root, &mut out);
    if out.iter().any(|d| d.code.as_deref() == Some("invalid_pubspec")) {
        return Ok(out);
    }
    let output = crate::toolchain::cargo()
        .args(["clippy", "--all-targets", "--message-format=json", "--quiet"])
        .current_dir(root)
        .output()
        .context("failed to run cargo clippy (install it with `rustup component add clippy`)")?;
    let canonical_root = root.canonicalize().unwrap_or_else(|_| root.to_path_buf());
    for line in String::from_utf8_lossy(&output.stdout).lines() {
        let Ok(msg) = serde_json::from_str::<serde_json::Value>(line) else { continue };
        if msg["reason"] != "compiler-message" {
            continue;
        }
        let m = &msg["message"];
        let level = m["level"].as_str().unwrap_or("warning");
        if !matches!(level, "error" | "warning") {
            continue;
        }
        let Some(span) = m["spans"].as_array().and_then(|s| s.iter().find(|s| s["is_primary"] == true)) else { continue };
        let file = span["file_name"].as_str().unwrap_or_default().replace('\\', "/");
        // Only report problems in the project, not in dependencies.
        let abs = if Path::new(&file).is_absolute() { PathBuf::from(&file) } else { root.join(&file) };
        let abs = abs.canonicalize().unwrap_or(abs);
        let Ok(rel) = abs.strip_prefix(&canonical_root) else { continue };
        let rel = rel.to_string_lossy().replace('\\', "/");
        if rel.starts_with("target/") || rel.starts_with(".crust/") {
            continue;
        }
        let num = |v: &serde_json::Value| v.as_u64().unwrap_or(1) as usize;
        out.push(Diagnostic {
            severity: level.into(),
            message: m["message"].as_str().unwrap_or_default().to_string(),
            file: rel,
            line: num(&span["line_start"]),
            column: num(&span["column_start"]),
            end_line: num(&span["line_end"]),
            end_column: num(&span["column_end"]),
            code: m["code"]["code"].as_str().map(str::to_string),
            source: if m["code"]["code"].as_str().map(|c| c.starts_with("clippy")).unwrap_or(false) {
                "clippy".into()
            } else {
                "rustc".into()
            },
        });
    }
    // lib/main.rs is compiled for the app and again for test/ — report each problem once.
    out.sort_by(|a, b| (&a.file, a.line, a.column, &a.message).cmp(&(&b.file, b.line, b.column, &b.message)));
    out.dedup_by(|a, b| a.file == b.file && a.line == b.line && a.column == b.column && a.message == b.message);
    Ok(out)
}

/// `crust analyze`: like `flutter analyze`. Returns false if there are errors.
pub fn analyze(root: &Path, machine: bool) -> Result<bool> {
    if !machine {
        println!("Analyzing {}...", root.file_name().map(|n| n.to_string_lossy()).unwrap_or_default());
    }
    let diagnostics = collect_diagnostics(root)?;
    if machine {
        println!("{}", serde_json::to_string(&diagnostics)?);
    } else {
        for d in &diagnostics {
            let code = d.code.as_deref().map(|c| format!(" • {c}")).unwrap_or_default();
            println!("  {:>7} • {} • {}:{}:{}{code}", d.severity, d.message, d.file, d.line, d.column);
        }
        match diagnostics.len() {
            0 => println!("No issues found!"),
            1 => println!("\n1 issue found."),
            n => println!("\n{n} issues found."),
        }
    }
    Ok(!diagnostics.iter().any(|d| d.severity == "error"))
}

// ---------------------------------------------------------------------------
// format
// ---------------------------------------------------------------------------

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.is_dir() {
            rust_files(&path, out);
        } else if path.extension().map(|e| e == "rs").unwrap_or(false) {
            out.push(path);
        }
    }
}

/// Formats the app's own code (lib/ and test/), like `dart format`.
pub fn format(root: &Path, check: bool) -> Result<()> {
    let mut files = Vec::new();
    rust_files(&root.join("lib"), &mut files);
    rust_files(&root.join("test"), &mut files);
    if files.is_empty() {
        println!("No Rust files in lib/ or test/.");
        return Ok(());
    }
    let mut cmd = Command::new("rustfmt");
    cmd.args(["--edition", "2021"]).current_dir(root);
    if check {
        cmd.arg("--check");
    }
    cmd.args(&files);
    let status = cmd.status().context("failed to run rustfmt (install it with `rustup component add rustfmt`)")?;
    if !status.success() {
        bail!(if check { "some files need formatting (run `crust format`)" } else { "formatting failed" });
    }
    println!("{} {} file{}.", if check { "Checked" } else { "Formatted" }, files.len(), if files.len() == 1 { "" } else { "s" });
    Ok(())
}

// ---------------------------------------------------------------------------
// devices / emulators
// ---------------------------------------------------------------------------

#[derive(Debug, Serialize, Clone)]
pub struct Device {
    pub id: String,
    pub name: String,
    pub platform: String,
    pub category: String,
    pub emulator: bool,
}

fn host_device() -> Device {
    let (id, name) = if cfg!(windows) {
        ("windows", "Windows")
    } else if cfg!(target_os = "macos") {
        ("macos", "macOS")
    } else {
        ("linux", "Linux")
    };
    Device { id: id.into(), name: format!("{name} (desktop)"), platform: id.into(), category: "desktop".into(), emulator: false }
}

fn adb_prop(sdk: &Sdk, serial: &str, prop: &str) -> String {
    Command::new(sdk.adb())
        .args(["-s", serial, "shell", "getprop", prop])
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_default()
}

/// A browser is a place to run too, as `flutter devices` lists Chrome.
fn browser_device() -> Device {
    Device {
        id: "chrome".into(),
        name: "Chrome (web)".into(),
        platform: "web-javascript".into(),
        category: "web".into(),
        emulator: false,
    }
}

pub fn list_devices() -> Vec<Device> {
    let mut devices = vec![host_device(), browser_device()];
    // iPhones, iPads and simulators, on a Mac.
    for device in crate::ios::devices() {
        devices.push(Device {
            id: device.udid.clone(),
            name: format!("{} ({})", device.name, if device.simulator { "simulator" } else { "iOS" }),
            platform: "ios".into(),
            category: "mobile".into(),
            emulator: device.simulator,
        });
    }
    if let Ok(sdk) = Sdk::find() {
        if let Ok(out) = Command::new(sdk.adb()).arg("devices").output() {
            for line in String::from_utf8_lossy(&out.stdout).lines().skip(1) {
                let Some((serial, state)) = line.split_once('\t') else { continue };
                if state.trim() != "device" {
                    continue;
                }
                let model = adb_prop(&sdk, serial, "ro.product.model");
                let release = adb_prop(&sdk, serial, "ro.build.version.release");
                let abi = adb_prop(&sdk, serial, "ro.product.cpu.abi");
                devices.push(Device {
                    id: serial.to_string(),
                    name: format!("{} (Android {release}, {abi})", if model.is_empty() { serial } else { &model }),
                    platform: "android".into(),
                    category: "mobile".into(),
                    emulator: serial.starts_with("emulator-"),
                });
            }
        }
    }
    devices
}

pub fn devices(machine: bool) -> Result<()> {
    let devices = list_devices();
    if machine {
        println!("{}", serde_json::to_string(&devices)?);
        return Ok(());
    }
    println!("Found {} connected device{}:", devices.len(), if devices.len() == 1 { "" } else { "s" });
    for d in &devices {
        println!("  {:<40} • {:<16} • {}{}", d.name, d.id, d.platform, if d.emulator { " (emulator)" } else { "" });
    }
    if devices.len() == 1 {
        println!("\nNo Android devices. Connect a phone with USB debugging, or run `crust emulators --launch <id>`.");
    }
    Ok(())
}

fn emulator_exe(sdk: &Sdk) -> PathBuf {
    sdk.root.join("emulator").join(if cfg!(windows) { "emulator.exe" } else { "emulator" })
}

pub fn list_emulators() -> Result<Vec<String>> {
    let sdk = Sdk::find()?;
    let out = Command::new(emulator_exe(&sdk)).arg("-list-avds").output().context("failed to run the Android emulator")?;
    Ok(String::from_utf8_lossy(&out.stdout)
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with("INFO"))
        .map(str::to_string)
        .collect())
}

pub fn emulators(launch: Option<String>, machine: bool) -> Result<()> {
    let sdk = Sdk::find()?;
    if let Some(id) = launch {
        Command::new(emulator_exe(&sdk))
            .args(["-avd", &id])
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .with_context(|| format!("failed to launch emulator '{id}'"))?;
        println!("Launching emulator '{id}'. It will appear in `crust devices` once booted.");
        return Ok(());
    }
    let avds = list_emulators()?;
    if machine {
        println!("{}", serde_json::to_string(&avds)?);
        return Ok(());
    }
    if avds.is_empty() {
        println!("No emulators available. Create one in Android Studio (Device Manager).");
    } else {
        println!("{} available emulator{}:", avds.len(), if avds.len() == 1 { "" } else { "s" });
        for a in &avds {
            println!("  {a}");
        }
        println!("\nTo run an emulator, run `crust emulators --launch <id>`.");
    }
    Ok(())
}

/// Resolves `-d`: a device id, or `android` for the first Android device.
pub fn android_serial(device: &str) -> Result<String> {
    let devices = list_devices();
    let found = devices
        .iter()
        .find(|d| d.platform == "android" && (device == "android" || d.id == device))
        .with_context(|| format!("no Android device '{device}' found; see `crust devices`"))?;
    Ok(found.id.clone())
}

// ---------------------------------------------------------------------------
// install / logs / screenshot
// ---------------------------------------------------------------------------

pub fn install(root: &Path, spec: &Pubspec, device: &str) -> Result<()> {
    let sdk = Sdk::find()?;
    let serial = android_serial(device)?;
    let apk = root.join("build").join("android").join(format!("{}.apk", spec.name));
    if !apk.is_file() {
        bail!("{} not found; build it first with `crust build apk`", apk.display());
    }
    println!("Installing {} on {serial}...", apk.display());
    let status = Command::new(sdk.adb()).args(["-s", &serial, "install", "-r"]).arg(&apk).status()?;
    if !status.success() {
        bail!("adb install failed");
    }
    println!("✓ Installed {}", android::package_id(root, spec));
    Ok(())
}

pub fn logs(device: &str) -> Result<()> {
    if !device.eq_ignore_ascii_case("android") && list_devices().iter().any(|d| d.id == device && d.category == "desktop") {
        bail!("desktop apps print their logs to the terminal they were started from");
    }
    let sdk = Sdk::find()?;
    let serial = android_serial(device)?;
    println!("Showing logs from {serial} (Ctrl+C to stop)...");
    Command::new(sdk.adb()).args(["-s", &serial, "logcat", "-s", "crust:*", "AndroidRuntime:E"]).status()?;
    Ok(())
}

pub fn screenshot(device: &str, out: Option<PathBuf>) -> Result<()> {
    let sdk = Sdk::find()?;
    let serial = android_serial(device)?;
    let path = match out {
        Some(p) => p,
        None => {
            let mut n = 1;
            loop {
                let p = PathBuf::from(format!("crust_{n:02}.png"));
                if !p.exists() {
                    break p;
                }
                n += 1;
            }
        }
    };
    let data = Command::new(sdk.adb()).args(["-s", &serial, "exec-out", "screencap", "-p"]).output()?;
    if !data.status.success() || data.stdout.len() < 8 {
        bail!("screenshot failed");
    }
    std::fs::write(&path, &data.stdout)?;
    println!("Screenshot written to {} ({} KB).", path.display(), data.stdout.len() / 1024);
    Ok(())
}

// ---------------------------------------------------------------------------
// pub upgrade / outdated / deps
// ---------------------------------------------------------------------------

/// Versions resolved in Cargo.lock.
fn locked_versions(root: &Path) -> std::collections::HashMap<String, String> {
    let mut out = std::collections::HashMap::new();
    let text = std::fs::read_to_string(root.join("Cargo.lock")).unwrap_or_default();
    let mut name = None;
    for line in text.lines() {
        if let Some(n) = line.strip_prefix("name = ") {
            name = Some(n.trim_matches('"').to_string());
        } else if let (Some(v), Some(n)) = (line.strip_prefix("version = "), name.take()) {
            out.entry(n).or_insert_with(|| v.trim_matches('"').to_string());
        }
    }
    out
}

/// Direct dependencies declared with a plain version constraint (`name: ^1.2`).
fn versioned_deps(spec: &Pubspec) -> Vec<(String, String, bool)> {
    let mut out = Vec::new();
    for (deps, dev) in [(&spec.dependencies, false), (&spec.dev_dependencies, true)] {
        for (name, value) in deps.iter().flatten() {
            let constraint = match value {
                serde_yaml::Value::String(s) => Some(s.clone()),
                serde_yaml::Value::Mapping(m) => m.get("version").and_then(|v| v.as_str()).map(str::to_string),
                _ => None,
            };
            if let Some(c) = constraint {
                out.push((name.clone(), c, dev));
            }
        }
    }
    out
}

fn semver_major_minor(v: &str) -> (u64, u64) {
    let mut parts = v.trim_start_matches(['^', '~', '=', '>', '<', ' ']).split('.').map(|p| p.parse::<u64>().unwrap_or(0));
    (parts.next().unwrap_or(0), parts.next().unwrap_or(0))
}

/// Whether `latest` is within the caret range of `constraint` (Cargo's default).
fn is_compatible(constraint: &str, latest: &str) -> bool {
    if constraint.trim() == "any" || constraint.trim() == "*" {
        return true;
    }
    let (cm, cn) = semver_major_minor(constraint);
    let (lm, ln) = semver_major_minor(latest);
    if cm == 0 { lm == 0 && ln == cn } else { lm == cm }
}

pub fn pub_outdated(root: &Path) -> Result<()> {
    let spec = Pubspec::load(root)?;
    let locked = locked_versions(root);
    let deps = versioned_deps(&spec);
    if deps.is_empty() {
        println!("No dependencies with version constraints (path/git/sdk dependencies aren't checked).");
        return Ok(());
    }
    println!("{:<24} {:<14} {:<12} {:<12}", "Package", "Constraint", "Resolved", "Latest");
    let mut upgradable = 0;
    for (name, constraint, dev) in deps {
        let latest = crate::latest_version(&name).unwrap_or_else(|| "?".into());
        let resolved = locked.get(&name).cloned().unwrap_or_else(|| "-".into());
        let marker = if latest != "?" && !is_compatible(&constraint, &latest) {
            upgradable += 1;
            "  *"
        } else {
            ""
        };
        let label = if dev { format!("{name} (dev)") } else { name };
        println!("{label:<24} {constraint:<14} {resolved:<12} {latest:<12}{marker}");
    }
    if upgradable > 0 {
        println!("\n{upgradable} dependenc{} can be upgraded past its constraint (*): run `crust pub upgrade --major-versions`.", if upgradable == 1 { "y" } else { "ies" });
    } else {
        println!("\nAll constraints allow the latest versions. `crust pub upgrade` updates Cargo.lock.");
    }
    Ok(())
}

pub fn pub_upgrade(root: &Path, major_versions: bool) -> Result<()> {
    if major_versions {
        let spec = Pubspec::load(root)?;
        let file = root.join("pubspec.yaml");
        let mut yaml = std::fs::read_to_string(&file)?;
        for (name, constraint, dev) in versioned_deps(&spec) {
            let Some(latest) = crate::latest_version(&name) else { continue };
            // Only plain `name: constraint` entries are rewritten (keeps features etc. intact).
            let is_plain = matches!(
                (if dev { &spec.dev_dependencies } else { &spec.dependencies }).as_ref().and_then(|d| d.get(&name)),
                Some(serde_yaml::Value::String(_))
            );
            if is_plain && !is_compatible(&constraint, &latest) {
                let section = if dev { "dev_dependencies" } else { "dependencies" };
                yaml = pubspec::add_dependency(&yaml, section, &name, &format!("^{latest}"));
                println!("  {name}: {constraint} -> ^{latest}");
            }
        }
        std::fs::write(&file, yaml)?;
    }
    crate::pub_get(root, false)?;
    let status = crate::toolchain::cargo().arg("update").current_dir(root).status().context("failed to run cargo update")?;
    if !status.success() {
        bail!("cargo update failed");
    }
    println!("Changed dependencies are recorded in Cargo.lock.");
    Ok(())
}

pub fn pub_deps(root: &Path, all: bool) -> Result<()> {
    crate::pub_get(root, false)?;
    let mut cmd = crate::toolchain::cargo();
    cmd.arg("tree").current_dir(root);
    if !all {
        cmd.args(["--depth", "1"]);
    }
    cmd.status().context("failed to run cargo tree")?;
    Ok(())
}

// ---------------------------------------------------------------------------
// upgrade (the Crust SDK itself)
// ---------------------------------------------------------------------------

pub fn upgrade() -> Result<()> {
    let sdk = pubspec::sdk_path().context("Crust SDK not found")?;
    // crates/crust -> repository root
    let repo = sdk.parent().and_then(|p| p.parent()).context("unexpected SDK layout")?.to_path_buf();
    let has_remote = Command::new("git")
        .args(["remote"])
        .current_dir(&repo)
        .output()
        .map(|o| !String::from_utf8_lossy(&o.stdout).trim().is_empty())
        .unwrap_or(false);
    if has_remote {
        println!("Updating the Crust SDK in {}...", repo.display());
        let status = Command::new("git").args(["pull", "--ff-only"]).current_dir(&repo).status()?;
        if !status.success() {
            bail!("git pull failed");
        }
    } else {
        println!("The Crust SDK at {} has no git remote; rebuilding the CLI from it.", repo.display());
    }
    // Windows can't overwrite a running executable, but it can rename it:
    // move this `crust.exe` aside so cargo can install the new one.
    let current = std::env::current_exe()?;
    let aside = current.with_extension("exe.old");
    let moved = cfg!(windows) && {
        let _ = std::fs::remove_file(&aside);
        std::fs::rename(&current, &aside).is_ok()
    };
    let status = crate::toolchain::cargo()
        .args(["install", "--path"])
        .arg(repo.join("crates").join("crust_cli"))
        .status()
        .context("failed to run cargo install")?;
    if !status.success() {
        if moved && !current.exists() {
            let _ = std::fs::rename(&aside, &current);
        }
        bail!("reinstalling the crust CLI failed");
    }
    println!("✓ Crust is up to date.");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn caret_compatibility() {
        assert!(is_compatible("^1.2.0", "1.9.3"));
        assert!(!is_compatible("^1.2.0", "2.0.0"));
        assert!(is_compatible("^0.8.5", "0.8.9"));
        assert!(!is_compatible("^0.8.5", "0.9.0"));
        assert!(is_compatible("any", "5.0.0"));
    }
}
