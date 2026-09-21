//! Platform folders (`android/`, `windows/`, `linux/`, `macos/`), like Flutter's:
//! native configuration you can edit, used by `crust build` and `crust run`.

use std::path::{Path, PathBuf};

use anyhow::{bail, Result};

use crate::icons;

/// Platforms that get a folder. (iOS and web aren't buildable yet.)
pub const SUPPORTED: &[&str] = &["android", "windows", "linux", "macos", "web", "ios"];

const MANIFEST: &str = include_str!("templates/platforms/AndroidManifest.xml.tmpl");
const STYLES: &str = include_str!("templates/platforms/styles.xml");
const COLORS: &str = include_str!("templates/platforms/colors.xml");
const ADAPTIVE_ICON: &str = include_str!("templates/platforms/ic_launcher.xml");
const RUNNER_RC: &str = include_str!("templates/platforms/Runner.rc.tmpl");
const DESKTOP: &str = include_str!("templates/platforms/app.desktop.tmpl");
const INFO_PLIST: &str = include_str!("templates/platforms/Info.plist.tmpl");
/// What an iOS app tells the system about itself.
pub const IOS_INFO_PLIST: &str = include_str!("templates/platforms/ios_info.plist.tmpl");

/// The page a web build uses, when the project has a `web/` folder.
pub const WEB_INDEX: &str = include_str!("templates/platforms/index.html.tmpl");

/// The build script that compiles `windows/runner/Runner.rc` into the exe.
pub const WINDOWS_BUILD_RS: &str = include_str!("templates/platforms/windows_build.rs.tmpl");

pub struct Names<'a> {
    pub name: &'a str,
    pub description: &'a str,
    pub org: &'a str,
}

fn current_year() -> u64 {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    1970 + secs / 31_556_952
}

fn fill(template: &str, n: &Names) -> String {
    template
        .replace("{{name}}", n.name)
        .replace("{{description}}", n.description)
        .replace("{{org}}", n.org)
        .replace("{{year}}", &current_year().to_string())
}

fn write(path: &Path, text: &str) -> Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(path, text)?;
    Ok(())
}

pub fn parse_list(list: &str) -> Result<Vec<String>> {
    let mut out = Vec::new();
    for p in list.split(',').map(|p| p.trim().to_lowercase()).filter(|p| !p.is_empty()) {
        if !SUPPORTED.contains(&p.as_str()) {
            bail!("unknown platform '{p}' (supported: {})", SUPPORTED.join(", "));
        }
        out.push(p);
    }
    Ok(out)
}

/// Creates the folders of `platforms` that don't exist yet. Existing folders
/// are never touched. Returns the paths created.
pub fn create(root: &Path, platforms: &[String], n: &Names) -> Result<Vec<PathBuf>> {
    let mut created = Vec::new();
    for platform in platforms {
        let dir = root.join(platform);
        if dir.exists() {
            continue;
        }
        match platform.as_str() {
            "android" => {
                let main = dir.join("app").join("src").join("main");
                write(&main.join("AndroidManifest.xml"), &fill(MANIFEST, n))?;
                let res = main.join("res");
                write(&res.join("values").join("styles.xml"), STYLES)?;
                write(&res.join("values").join("colors.xml"), COLORS)?;
                write(&res.join("mipmap-anydpi-v26").join("ic_launcher.xml"), ADAPTIVE_ICON)?;
            }
            "windows" => {
                write(&dir.join("runner").join("Runner.rc"), &fill(RUNNER_RC, n))?;
            }
            "linux" => {
                write(&dir.join(format!("{}.desktop", n.name)), &fill(DESKTOP, n))?;
            }
            "macos" => {
                write(&dir.join("Runner").join("Info.plist"), &fill(INFO_PLIST, n))?;
            }
            "web" => {
                write(&dir.join("index.html"), &fill(WEB_INDEX, n))?;
            }
            "ios" => {
                let plist = fill(IOS_INFO_PLIST, n).replace("{{bundle_id}}", &format!("{}.{}", n.org, n.name));
                write(&dir.join("Runner").join("Info.plist"), &plist)?;
            }
            _ => continue,
        }
        created.push(dir);
    }
    if !created.is_empty() {
        // Icons for the new folders only; existing folders keep theirs.
        let names: Vec<&str> = created.iter().filter_map(|d| d.file_name().and_then(|f| f.to_str())).collect();
        icons::write_all(root, &icons::load(None)?, &names)?;
    }
    Ok(created)
}

/// The user's Android manifest, if the project has an `android/` folder.
pub fn android_manifest(root: &Path) -> Option<PathBuf> {
    let p = root.join("android").join("app").join("src").join("main").join("AndroidManifest.xml");
    p.is_file().then_some(p)
}

pub fn android_res(root: &Path) -> Option<PathBuf> {
    let p = root.join("android").join("app").join("src").join("main").join("res");
    p.is_dir().then_some(p)
}

/// The `package="..."` of an Android manifest.
pub fn manifest_package(manifest: &Path) -> Option<String> {
    let text = std::fs::read_to_string(manifest).ok()?;
    let start = text.find("package=\"")? + "package=\"".len();
    let end = text[start..].find('"')? + start;
    Some(text[start..end].to_string())
}

pub fn windows_rc(root: &Path) -> Option<PathBuf> {
    let p = root.join("windows").join("runner").join("Runner.rc");
    p.is_file().then_some(p)
}
