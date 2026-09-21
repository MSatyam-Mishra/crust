//! The iOS target: building an `.app`, and running it on a simulator or a
//! device.
//!
//! iOS apps can only be built on a Mac: the linker, the SDK, the simulator and
//! the signing tools are all part of Xcode, and Apple ships none of them for
//! other systems. Everything here therefore runs Apple's own tools —
//! `xcrun`, `simctl`, `devicectl` — rather than reimplementing them, and says
//! plainly what is missing when one of them is not there.

use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{bail, Context, Result};

use crate::pubspec::Pubspec;

/// The Rust targets for a phone and for the simulator on Apple silicon.
pub const DEVICE_TARGET: &str = "aarch64-apple-ios";
pub const SIMULATOR_TARGET: &str = "aarch64-apple-ios-sim";
/// The simulator on an Intel Mac.
pub const SIMULATOR_TARGET_X86: &str = "x86_64-apple-ios";

/// Where an iOS app is built to.
pub fn build_dir(root: &Path, spec: &Pubspec) -> PathBuf {
    root.join("build").join("ios").join(format!("{}.app", spec.name))
}

/// Builds `build/ios/<name>.app`.
///
/// `simulator` builds for the simulator on this Mac rather than for a phone;
/// a simulator build is not signed and cannot be installed on a device.
pub fn build(root: &Path, spec: &Pubspec, release: bool, simulator: bool) -> Result<PathBuf> {
    ensure_macos()?;
    ensure_xcode()?;
    let target = if simulator { simulator_target() } else { DEVICE_TARGET };
    ensure_target(target)?;

    let mut args = vec!["build", "--target", target];
    if release {
        args.push("--release");
    }
    crate::cargo(root, &args)?;

    let profile = if release { "release" } else { "debug" };
    let binary = root.join("target").join(target).join(profile).join(&spec.name);
    if !binary.is_file() {
        bail!("cargo did not produce {}", binary.display());
    }

    // The bundle: the executable, what the system needs to know about it, and
    // everything the app reads at runtime.
    let app = build_dir(root, spec);
    if app.exists() {
        std::fs::remove_dir_all(&app)?;
    }
    std::fs::create_dir_all(&app)?;
    crate::copy_recursive(&binary, &app.join(&spec.name))?;
    std::fs::write(app.join("Info.plist"), info_plist(root, spec)?)?;
    crate::copy_assets(root, spec, &app)?;
    for name in ["AppIcon60x60@2x.png", "AppIcon76x76@2x~ipad.png"] {
        let icon = root.join("ios").join("Runner").join(name);
        if icon.is_file() {
            crate::copy_recursive(&icon, &app.join(name))?;
        }
    }

    // A device build has to be signed; the simulator does not care.
    if !simulator {
        sign(&app)?;
    }
    Ok(app)
}

/// The app's `Info.plist`: the project's own if it has one, with the version
/// filled in, or a plain one.
fn info_plist(root: &Path, spec: &Pubspec) -> Result<String> {
    let (version, build_number) = crate::split_version(spec.version.as_deref().unwrap_or("0.1.0"));
    let own = root.join("ios").join("Runner").join("Info.plist");
    if own.is_file() {
        let text = std::fs::read_to_string(&own)?;
        return Ok(text.replace("@VERSION_NAME@", &version).replace("@BUILD_NUMBER@", &build_number));
    }
    let bundle_id = bundle_id(root, spec);
    Ok(crate::platforms::IOS_INFO_PLIST
        .replace("{{name}}", &spec.name)
        .replace("{{bundle_id}}", &bundle_id)
        .replace("@VERSION_NAME@", &version)
        .replace("@BUILD_NUMBER@", &build_number))
}

/// The app's bundle identifier: `crust: ios: bundle_id:` if it is set, else the
/// one in `ios/Runner/Info.plist`, else `com.example.<name>`.
pub fn bundle_id(root: &Path, spec: &Pubspec) -> String {
    if let Some(id) = spec.crust.as_ref().and_then(|c| c.ios.as_ref()).and_then(|i| i.bundle_id.clone()) {
        return id;
    }
    let plist = root.join("ios").join("Runner").join("Info.plist");
    if let Ok(text) = std::fs::read_to_string(plist) {
        if let Some(id) = value_after(&text, "CFBundleIdentifier") {
            if !id.contains("$(") {
                return id;
            }
        }
    }
    format!("com.example.{}", spec.name)
}

/// The string value that follows a key in a plist.
fn value_after(plist: &str, key: &str) -> Option<String> {
    let after = plist.split(&format!("<key>{key}</key>")).nth(1)?;
    let value = after.split("<string>").nth(1)?.split("</string>").next()?;
    Some(value.trim().to_string())
}

/// Signs the bundle so a device will run it.
///
/// Without a signing identity a build still finishes — it just cannot leave
/// this Mac — so a missing identity is a warning, not a failure.
fn sign(app: &Path) -> Result<()> {
    let identity = std::env::var("CRUST_IOS_IDENTITY").unwrap_or_else(|_| "-".to_string());
    let status = Command::new("codesign")
        .args(["--force", "--sign", &identity])
        .arg(app)
        .status()
        .context("failed to run codesign")?;
    if !status.success() {
        println!(
            "! Could not sign {}. Set CRUST_IOS_IDENTITY to a signing identity\n  \
             (`security find-identity -v -p codesigning` lists them) to install on a device.",
            app.display()
        );
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Running
// ---------------------------------------------------------------------------

/// A simulator or a phone, as `xcrun` sees it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IosDevice {
    pub udid: String,
    pub name: String,
    pub simulator: bool,
    pub booted: bool,
}

/// Every simulator that is running, and every device that is plugged in.
pub fn devices() -> Vec<IosDevice> {
    if !cfg!(target_os = "macos") {
        return Vec::new();
    }
    let mut out = simulators();
    out.extend(physical_devices());
    out
}

fn simulators() -> Vec<IosDevice> {
    let Ok(output) = Command::new("xcrun").args(["simctl", "list", "devices", "booted", "--json"]).output() else {
        return Vec::new();
    };
    let Ok(json) = serde_json::from_slice::<serde_json::Value>(&output.stdout) else {
        return Vec::new();
    };
    parse_simulators(&json)
}

/// Pulled out of [`simulators`] so it can be tested without a Mac.
pub fn parse_simulators(json: &serde_json::Value) -> Vec<IosDevice> {
    let mut out = Vec::new();
    let Some(runtimes) = json["devices"].as_object() else { return out };
    for devices in runtimes.values() {
        for device in devices.as_array().into_iter().flatten() {
            let state = device["state"].as_str().unwrap_or_default();
            let (Some(udid), Some(name)) = (device["udid"].as_str(), device["name"].as_str()) else {
                continue;
            };
            out.push(IosDevice {
                udid: udid.to_string(),
                name: name.to_string(),
                simulator: true,
                booted: state.eq_ignore_ascii_case("Booted"),
            });
        }
    }
    out
}

fn physical_devices() -> Vec<IosDevice> {
    let Ok(output) = Command::new("xcrun")
        .args(["devicectl", "list", "devices", "--json-output", "-"])
        .output()
    else {
        return Vec::new();
    };
    let Ok(json) = serde_json::from_slice::<serde_json::Value>(&output.stdout) else {
        return Vec::new();
    };
    parse_physical_devices(&json)
}

/// Pulled out of [`physical_devices`] so it can be tested without a Mac.
pub fn parse_physical_devices(json: &serde_json::Value) -> Vec<IosDevice> {
    let mut out = Vec::new();
    for device in json["result"]["devices"].as_array().into_iter().flatten() {
        let udid = device["identifier"].as_str().unwrap_or_default();
        let name = device["deviceProperties"]["name"].as_str().unwrap_or(udid);
        let platform = device["hardwareProperties"]["platform"].as_str().unwrap_or_default();
        if udid.is_empty() || !platform.eq_ignore_ascii_case("iOS") {
            continue;
        }
        out.push(IosDevice {
            udid: udid.to_string(),
            name: name.to_string(),
            simulator: false,
            booted: true,
        });
    }
    out
}

/// Builds, installs and launches the app on `device`.
pub fn run(root: &Path, spec: &Pubspec, release: bool, device: &IosDevice) -> Result<()> {
    let app = build(root, spec, release, device.simulator)?;
    let bundle = bundle_id(root, spec);
    if device.simulator {
        if !device.booted {
            run_tool(Command::new("xcrun").args(["simctl", "boot", &device.udid]), "xcrun simctl boot")?;
        }
        run_tool(
            Command::new("xcrun").args(["simctl", "install", &device.udid]).arg(&app),
            "xcrun simctl install",
        )?;
        run_tool(
            Command::new("xcrun").args(["simctl", "launch", "--console-pty", &device.udid, &bundle]),
            "xcrun simctl launch",
        )?;
        println!("✓ Launched {} on {}", spec.name, device.name);
        return Ok(());
    }
    run_tool(
        Command::new("xcrun")
            .args(["devicectl", "device", "install", "app", "--device", &device.udid])
            .arg(&app),
        "xcrun devicectl install",
    )?;
    run_tool(
        Command::new("xcrun").args([
            "devicectl",
            "device",
            "process",
            "launch",
            "--device",
            &device.udid,
            "--console",
            &bundle,
        ]),
        "xcrun devicectl launch",
    )?;
    println!("✓ Launched {} on {}", spec.name, device.name);
    Ok(())
}

fn run_tool(command: &mut Command, what: &str) -> Result<()> {
    let status = command.status().with_context(|| format!("failed to run {what}"))?;
    if !status.success() {
        bail!("{what} failed");
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// What has to be in place
// ---------------------------------------------------------------------------

fn ensure_macos() -> Result<()> {
    if cfg!(target_os = "macos") {
        return Ok(());
    }
    bail!(
        "iOS apps can only be built on a Mac: the SDK, the linker, the simulator and the\n       \
         signing tools are all part of Xcode, which Apple ships only for macOS."
    )
}

fn ensure_xcode() -> Result<()> {
    let found = Command::new("xcrun").args(["--find", "clang"]).output().map(|o| o.status.success()).unwrap_or(false);
    if found {
        return Ok(());
    }
    bail!(
        "Xcode's command line tools were not found. Install Xcode from the App Store, then:\n       \
         xcode-select --install"
    )
}

fn ensure_target(target: &str) -> Result<()> {
    let installed = Command::new("rustup")
        .args(["target", "list", "--installed"])
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).contains(target))
        .unwrap_or(false);
    if installed {
        return Ok(());
    }
    bail!("the {target} target is missing. Add it with:\n       rustup target add {target}")
}

/// The simulator target for the Mac this is running on.
fn simulator_target() -> &'static str {
    if cfg!(target_arch = "x86_64") {
        SIMULATOR_TARGET_X86
    } else {
        SIMULATOR_TARGET
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_simulators_xcrun_lists() {
        let json = serde_json::json!({
            "devices": {
                "com.apple.CoreSimulator.SimRuntime.iOS-17-5": [
                    { "udid": "ABC", "name": "iPhone 15", "state": "Booted" },
                    { "udid": "DEF", "name": "iPad Air", "state": "Shutdown" }
                ]
            }
        });
        let devices = parse_simulators(&json);
        assert_eq!(devices.len(), 2);
        assert_eq!(devices[0].name, "iPhone 15");
        assert!(devices[0].booted && devices[0].simulator);
        assert!(!devices[1].booted);
    }

    #[test]
    fn reads_the_phones_devicectl_lists() {
        let json = serde_json::json!({
            "result": {
                "devices": [
                    {
                        "identifier": "0001-ABC",
                        "deviceProperties": { "name": "Someone's iPhone" },
                        "hardwareProperties": { "platform": "iOS" }
                    },
                    {
                        "identifier": "watch",
                        "deviceProperties": { "name": "A watch" },
                        "hardwareProperties": { "platform": "watchOS" }
                    }
                ]
            }
        });
        let devices = parse_physical_devices(&json);
        assert_eq!(devices.len(), 1, "only iPhones and iPads");
        assert_eq!(devices[0].name, "Someone's iPhone");
        assert!(!devices[0].simulator);
    }

    #[test]
    fn a_bundle_id_comes_from_the_plist_when_there_is_one() {
        let plist = r#"<plist><dict>
            <key>CFBundleIdentifier</key>
            <string>com.acme.notes</string>
        </dict></plist>"#;
        assert_eq!(value_after(plist, "CFBundleIdentifier").as_deref(), Some("com.acme.notes"));
        assert_eq!(value_after(plist, "CFBundleName"), None);
    }

    #[test]
    fn building_says_what_is_missing_when_it_is_not_a_mac() {
        if cfg!(target_os = "macos") {
            return;
        }
        let message = ensure_macos().unwrap_err().to_string();
        assert!(message.contains("only be built on a Mac"), "{message}");
        assert!(message.contains("Xcode"), "{message}");
    }
}
