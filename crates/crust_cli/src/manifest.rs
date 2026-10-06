//! Parsing `crust.yaml` and turning it into a Cargo manifest.
//!
//! `crust.yaml` is the single source of truth for a Crust project. The CLI
//! generates `Cargo.toml` from it (similar to how Flutter generates
//! `.dart_tool/package_config.json`), so you never edit Cargo.toml by hand.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// What a Crust project's manifest is called.
pub const MANIFEST: &str = "crust.yaml";

/// What it was called before, when Crust borrowed Flutter's word for it. Still
/// read, so a project written against an older Crust keeps working, with a
/// line asking for the rename.
pub const LEGACY_MANIFEST: &str = "pubspec.yaml";

/// The manifest of the project in `dir`, whichever of the two names it has.
pub fn manifest_path(dir: &Path) -> Option<PathBuf> {
    let current = dir.join(MANIFEST);
    if current.is_file() {
        return Some(current);
    }
    let legacy = dir.join(LEGACY_MANIFEST);
    legacy.is_file().then_some(legacy)
}

use anyhow::{bail, Context, Result};
use serde::Deserialize;
use serde_yaml::Value;

#[derive(Debug, Deserialize)]
pub struct Manifest {
    pub name: String,
    pub description: Option<String>,
    pub version: Option<String>,
    pub publish_to: Option<String>,
    /// Where the source lives. Needed to publish to crustpack.store, and
    /// written into the generated Cargo.toml when it is there.
    pub repository: Option<String>,
    pub homepage: Option<String>,
    /// SPDX, as the LICENSE file says: `MIT`, `MIT OR Apache-2.0`.
    pub license: Option<String>,
    /// Words people would search crustpack.store for.
    #[serde(default)]
    pub topics: Option<Vec<String>>,
    #[serde(default)]
    pub environment: Option<BTreeMap<String, String>>,
    #[serde(default)]
    pub dependencies: Option<BTreeMap<String, Value>>,
    #[serde(default)]
    pub dev_dependencies: Option<BTreeMap<String, Value>>,
    #[serde(default)]
    pub crust: Option<CrustSection>,
}

#[derive(Debug, Default, Deserialize)]
pub struct CrustSection {
    #[serde(default)]
    pub assets: Vec<String>,
    /// `cpu` (default) or `gpu` for the wgpu + Vello backend.
    pub renderer: Option<String>,
    /// Font families compiled into the app, as Flutter's `fonts:`.
    #[serde(default)]
    pub fonts: Vec<FontFamily>,
    #[serde(default)]
    pub android: Option<AndroidSection>,
    #[serde(default)]
    pub ios: Option<IosSection>,
    #[serde(default)]
    pub web: Option<WebSection>,
}

/// `crust: web:` settings in crust.yaml.
#[derive(Debug, Default, Deserialize)]
pub struct WebSection {
    /// What the page is painted before the app has drawn anything.
    ///
    /// A browser shows white until WebAssembly loads, so a dark app flashes.
    /// Setting this to the app's own background makes the load invisible
    /// rather than a white rectangle followed by a dark one.
    pub background: Option<String>,
    /// The same, for a browser in dark mode. Without it `background` is used
    /// for both.
    pub background_dark: Option<String>,
    /// The browser tab's title. Defaults to the app's `description`.
    pub title: Option<String>,
}

/// `crust: ios:` settings in crust.yaml.
#[derive(Debug, Default, Deserialize)]
pub struct IosSection {
    /// Bundle identifier, e.g. `com.example.my_app`.
    pub bundle_id: Option<String>,
}

/// One `crust: fonts:` entry: a family and the files that make it up.
#[derive(Debug, Default, Deserialize)]
pub struct FontFamily {
    /// The name apps use in `TextStyle(fontFamily: ...)`; read by the macro
    /// that compiles the fonts in, not by the CLI.
    #[allow(dead_code)]
    pub family: Option<String>,
    #[serde(default)]
    pub fonts: Vec<Value>,
}

/// `crust: android:` settings in crust.yaml.
#[derive(Debug, Default, Deserialize)]
pub struct AndroidSection {
    /// Application id, e.g. `com.example.my_app`.
    pub package: Option<String>,
    /// Name shown under the launcher icon.
    pub label: Option<String>,
    /// Color of the status/navigation bar icons: `dark` (default, for light
    /// app backgrounds) or `light` (for dark backgrounds).
    pub system_bar_icons: Option<String>,
    /// Release signing key. Passwords come from `CRUST_KEYSTORE_PASSWORD` /
    /// `CRUST_KEY_PASSWORD`, never from this file.
    pub signing: Option<SigningSection>,
}

#[derive(Debug, Deserialize)]
pub struct SigningSection {
    /// Path to the keystore, relative to the project.
    pub keystore: String,
    pub alias: String,
}

/// How a `sdk: crust` dependency is written into the generated Cargo.toml.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SdkSource {
    /// A path into the SDK beside this command. What every local build uses,
    /// and what makes the file unusable anywhere else — the path is absolute.
    Local,
    /// The framework's own repository at this version. A manifest written
    /// this way works on a machine that has never seen this SDK, which is
    /// what a package published to crustpack.store has to commit.
    Published,
}

/// Which kind of Cargo manifest to generate.
#[derive(Clone, Copy)]
pub enum Target<'a> {
    /// A desktop executable (`[[bin]]`), written to the project root. With
    /// `windows_resources`, `windows/runner/Runner.rc` is compiled into it.
    Desktop { windows_resources: bool, root: Option<&'a Path> },
    /// An Android shared library (`cdylib`), written under `.crust/android/`;
    /// relative paths are resolved against the project `root`.
    Android { root: &'a Path },
}

impl Manifest {
    /// Whether the app brings a font of its own, which a web build needs.
    pub fn has_fonts(&self) -> bool {
        self.crust.as_ref().is_some_and(|c| c.fonts.iter().any(|f| !f.fonts.is_empty()))
    }

    pub fn load(project: &Path) -> Result<Manifest> {
        let path = manifest_path(project).unwrap_or_else(|| project.join(MANIFEST));
        if path.file_name().is_some_and(|name| name == LEGACY_MANIFEST) {
            println!("This project still calls its manifest {LEGACY_MANIFEST}; rename it to {MANIFEST}.");
        }
        let text = std::fs::read_to_string(&path).with_context(|| format!("could not read {}", path.display()))?;
        let spec: Manifest =
            serde_yaml::from_str(&text).with_context(|| format!("{} is not a valid manifest", path.display()))?;
        if !is_valid_package_name(&spec.name) {
            bail!("invalid package name '{}': use lowercase letters, digits and underscores", spec.name);
        }
        Ok(spec)
    }

    pub fn assets(&self) -> Vec<String> {
        self.crust.as_ref().map(|c| c.assets.clone()).unwrap_or_default()
    }

    pub fn android(&self) -> Option<&AndroidSection> {
        self.crust.as_ref().and_then(|c| c.android.as_ref())
    }
}

pub fn is_valid_package_name(name: &str) -> bool {
    !name.is_empty()
        && name.chars().next().map(|c| c.is_ascii_lowercase()).unwrap_or(false)
        && name.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
}

/// Where a package the SDK ships lives, for `<name>: { sdk: crust }`.
///
/// The framework itself is `crates/crust`; everything else the SDK carries is
/// under `packages/`, the way Flutter keeps `flutter_test` beside `flutter`.
/// The folder does not have to be called what the package is — `shadcn_ui`
/// lives in `packages/ui/shadcn` — so the manifests are what is matched.
pub fn sdk_package_path(name: &str) -> Option<PathBuf> {
    let framework = sdk_path()?;
    if name == "crust" {
        return Some(framework);
    }
    // crates/crust -> crates -> the SDK root.
    let root = framework.parent()?.parent()?;
    find_sdk_package(&root.join("packages"), name, 3)
}

/// Looks for a package called `name` under `dir`, no deeper than `depth`.
fn find_sdk_package(dir: &Path, name: &str, depth: usize) -> Option<PathBuf> {
    if depth == 0 || !dir.is_dir() {
        return None;
    }
    let mut entries: Vec<PathBuf> = std::fs::read_dir(dir).ok()?.flatten().map(|e| e.path()).collect();
    entries.sort();
    for entry in &entries {
        if !entry.is_dir() {
            continue;
        }
        let manifest = entry.join(MANIFEST);
        if manifest.is_file() {
            let named = std::fs::read_to_string(&manifest)
                .ok()
                .and_then(|text| serde_yaml::from_str::<Manifest>(&text).ok())
                .map(|spec| spec.name == name)
                .unwrap_or(false);
            if named {
                return Some(strip_verbatim(entry.canonicalize().ok()?));
            }
        }
        if let Some(found) = find_sdk_package(entry, name, depth - 1) {
            return Some(found);
        }
    }
    None
}

/// Where the Crust framework itself lives, for `crust: { sdk: crust }` dependencies.
pub fn sdk_path() -> Option<PathBuf> {
    for candidate in sdk_candidates() {
        if let Ok(canonical) = candidate.canonicalize() {
            if canonical.join("Cargo.toml").is_file() {
                return Some(strip_verbatim(canonical));
            }
        }
    }
    None
}

/// Where the framework might be, best first.
fn sdk_candidates() -> Vec<PathBuf> {
    // Said outright, by the launcher or by hand.
    if let Ok(path) = std::env::var("CRUST_SDK") {
        return vec![PathBuf::from(path)];
    }
    let mut candidates = Vec::new();
    // Beside this executable: a downloaded SDK holds the command in
    // `bin/cache/`, and the framework in `crates/crust`, so the same folder
    // works wherever it was unpacked.
    if let Ok(exe) = std::env::current_exe() {
        let mut dir = exe.parent().map(Path::to_path_buf);
        for _ in 0..4 {
            let Some(here) = dir else { break };
            candidates.push(here.join("crates").join("crust"));
            dir = here.parent().map(Path::to_path_buf);
        }
    }
    // Where it was built, which is where a `cargo install`ed command finds it.
    candidates.push(Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("crust"));
    candidates
}

/// Windows `canonicalize` returns `\\?\C:\...`; Cargo prefers plain paths.
fn strip_verbatim(p: PathBuf) -> PathBuf {
    let s = p.to_string_lossy();
    match s.strip_prefix(r"\\?\") {
        Some(rest) => PathBuf::from(rest),
        None => p,
    }
}

fn toml_str(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""))
}

fn toml_path(p: &Path) -> String {
    toml_str(&p.to_string_lossy().replace('\\', "/"))
}

/// Converts a Dart-style version constraint to a Cargo one.
/// `^1.2.3` stays the same, `any` becomes `*`, `">=1.0.0 <2.0.0"` becomes `">=1.0.0, <2.0.0"`.
pub fn convert_version(v: &str) -> String {
    let v = v.trim();
    if v.is_empty() || v == "any" {
        return "*".to_string();
    }
    v.split_whitespace().collect::<Vec<_>>().join(", ")
}

fn scalar_to_string(v: &Value) -> Option<String> {
    match v {
        Value::String(s) => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        Value::Bool(b) => Some(b.to_string()),
        _ => None,
    }
}

fn dependency_to_toml(name: &str, value: &Value, base: Option<&Path>, source: SdkSource) -> Result<String> {
    let map = match value {
        Value::Null => return Ok("\"*\"".into()),
        Value::Mapping(m) => m,
        other => {
            let v = scalar_to_string(other).with_context(|| format!("dependency '{name}' has an invalid version"))?;
            return Ok(toml_str(&convert_version(&v)));
        }
    };

    let get = |k: &str| map.get(Value::String(k.to_string()));
    let mut fields: Vec<String> = Vec::new();

    if let Some(sdk) = get("sdk") {
        if sdk.as_str() != Some("crust") {
            bail!("dependency '{name}': unknown sdk '{}' (only `sdk: crust` is supported)", scalar_to_string(sdk).unwrap_or_default());
        }
        if source == SdkSource::Published {
            // A path to this machine is no use to anyone who clones the
            // package, so the framework comes from its own repository.
            if name != "crust" {
                bail!(
                    "dependency '{name}': a package published to crustpack.store cannot depend on another                      package that ships inside the SDK. Cargo can only reach the framework itself from a                      git URL, so '{name}' would not build for anyone who installed your package. Depend on                      it with `git:` instead, or fold what you need from it into your own package."
                );
            }
            fields.push(format!("git = {}", toml_str(&format!("{}.git", env!("CARGO_PKG_REPOSITORY").trim_end_matches(".git")))));
            fields.push(format!("tag = {}", toml_str(&format!("v{}", env!("CARGO_PKG_VERSION")))));
            return Ok(format!("{{ {} }}", fields.join(", ")));
        }
        match sdk_package_path(name) {
            Some(p) => fields.push(format!("path = {}", toml_path(&p))),
            // Without an SDK beside it, only the framework has a published
            // version to fall back on; a package that ships with the SDK has
            // to come from the SDK.
            None if name == "crust" => {
                fields.push(format!("version = {}", toml_str(concat!("^", env!("CARGO_PKG_VERSION")))))
            }
            None => bail!(
                "dependency '{name}': `sdk: crust` means a package the SDK ships, and no '{name}' was                  found under its packages/ folder. Check the spelling, or point at it with `path:`."
            ),
        }
    }
    if let Some(v) = get("version").and_then(scalar_to_string) {
        fields.push(format!("version = {}", toml_str(&convert_version(&v))));
    }
    if let Some(p) = get("path").and_then(scalar_to_string) {
        let path = match base {
            Some(root) => root.join(&p),
            None => PathBuf::from(&p),
        };
        fields.push(format!("path = {}", toml_path(&path)));
    }
    match get("git") {
        Some(Value::String(url)) => fields.push(format!("git = {}", toml_str(url))),
        Some(Value::Mapping(g)) => {
            let gget = |k: &str| g.get(Value::String(k.to_string())).and_then(scalar_to_string);
            let url = gget("url").with_context(|| format!("dependency '{name}': git needs a `url`"))?;
            fields.push(format!("git = {}", toml_str(&url)));
            if let Some(r) = gget("ref") {
                fields.push(format!("rev = {}", toml_str(&r)));
            }
        }
        _ => {}
    }
    for key in ["branch", "tag", "rev", "package"] {
        if let Some(v) = get(key).and_then(scalar_to_string) {
            fields.push(format!("{key} = {}", toml_str(&v)));
        }
    }
    if let Some(Value::Sequence(features)) = get("features") {
        let list: Vec<String> = features.iter().filter_map(scalar_to_string).map(|f| toml_str(&f)).collect();
        fields.push(format!("features = [{}]", list.join(", ")));
    }
    if let Some(Value::Bool(b)) = get("default_features").or_else(|| get("default-features")) {
        fields.push(format!("default-features = {b}"));
    }
    if let Some(Value::Bool(b)) = get("optional") {
        fields.push(format!("optional = {b}"));
    }
    if fields.is_empty() {
        bail!("dependency '{name}' has no version, path, git or sdk");
    }
    Ok(format!("{{ {} }}", fields.join(", ")))
}

fn dependency_section(
    title: &str,
    deps: &Option<BTreeMap<String, Value>>,
    base: Option<&Path>,
    features: &[&str],
    source: SdkSource,
) -> Result<String> {
    let mut out = format!("[{title}]\n");
    if let Some(deps) = deps {
        for (name, value) in deps {
            let mut entry = dependency_to_toml(name, value, base, source)?;
            // `crust: renderer: gpu` turns on the framework's GPU backend.
            if name == "crust" && !features.is_empty() {
                let list = features.iter().map(|f| toml_str(f)).collect::<Vec<_>>().join(", ");
                entry = format!("{}, features = [{list}] }}", entry.trim_end().trim_end_matches('}').trim_end());
            }
            out.push_str(&format!("{name} = {entry}\n"));
        }
    }
    Ok(out)
}

/// Produces the contents of the generated `Cargo.toml` for a local build.
pub fn generate_manifest(spec: &Manifest, target: Target) -> Result<String> {
    generate_manifest_from(spec, target, SdkSource::Local)
}

/// The same, saying where `sdk: crust` dependencies come from. A package
/// about to be published commits the [`SdkSource::Published`] version.
pub fn generate_manifest_from(spec: &Manifest, target: Target, source: SdkSource) -> Result<String> {
    let mut out = String::new();
    out.push_str("# GENERATED FILE - DO NOT EDIT.\n");
    out.push_str("# Produced by `crust pkg get` from crust.yaml. Edit crust.yaml instead.\n\n");
    out.push_str("[package]\n");
    out.push_str(&format!("name = {}\n", toml_str(&spec.name)));
    out.push_str(&format!("version = {}\n", toml_str(spec.version.as_deref().unwrap_or("0.1.0"))));
    out.push_str("edition = \"2021\"\n");
    if let Some(d) = &spec.description {
        out.push_str(&format!("description = {}\n", toml_str(d.trim())));
    }
    // Cargo understands these three, and crustpack.store asks for them, so
    // they are said once in crust.yaml and carried through.
    for (key, value) in [("repository", &spec.repository), ("homepage", &spec.homepage), ("license", &spec.license)] {
        if let Some(value) = value {
            out.push_str(&format!("{key} = {}\n", toml_str(value.trim())));
        }
    }
    if spec.publish_to.as_deref() == Some("none") {
        out.push_str("publish = false\n");
    }
    if let Some(rust) = spec.environment.as_ref().and_then(|e| e.get("rust")) {
        let min = rust.trim().trim_start_matches(">=").trim_start_matches('^').trim();
        if !min.is_empty() {
            out.push_str(&format!("rust-version = {}\n", toml_str(min)));
        }
    }
    if let Target::Desktop { windows_resources: true, .. } = target {
        out.push_str("build = \".crust/build.rs\"\n");
    }
    let base = match target {
        Target::Desktop { root, .. } => {
            // A project with no `lib/main.rs` is a package: a library other
            // projects depend on, with nothing to run.
            if root.is_some_and(|root| !root.join("lib").join("main.rs").exists()) {
                out.push_str("\n[lib]\n");
                out.push_str(&format!("name = {}\n", toml_str(&spec.name)));
                out.push_str("path = \"lib/lib.rs\"\n\n");
            } else {
                out.push_str("\n[[bin]]\n");
                out.push_str(&format!("name = {}\n", toml_str(&spec.name)));
                out.push_str("path = \"lib/main.rs\"\n\n");
            }
            // Flutter-style tests live in test/ (Cargo only looks in tests/ by itself).
            if let Some(root) = root {
                let mut tests: Vec<String> = std::fs::read_dir(root.join("test"))
                    .into_iter()
                    .flatten()
                    .flatten()
                    .filter_map(|e| e.file_name().into_string().ok())
                    .filter(|n| n.ends_with(".rs"))
                    .collect();
                tests.sort();
                for file in tests {
                    out.push_str("[[test]]\n");
                    out.push_str(&format!("name = {}\n", toml_str(file.trim_end_matches(".rs"))));
                    out.push_str(&format!("path = {}\n\n", toml_str(&format!("test/{file}"))));
                }
            }
            None
        }
        Target::Android { root } => {
            out.push_str("\n[lib]\n");
            out.push_str(&format!("name = {}\n", toml_str(&spec.name)));
            out.push_str(&format!("path = {}\n", toml_path(&root.join("lib").join("main.rs"))));
            out.push_str("crate-type = [\"cdylib\"]\n\n");
            Some(root)
        }
    };
    // The GPU backend is a cargo feature of the framework.
    let gpu = spec.crust.as_ref().and_then(|c| c.renderer.as_deref()) == Some("gpu");
    let features: &[&str] = if gpu { &["gpu"] } else { &[] };
    out.push_str(&dependency_section("dependencies", &spec.dependencies, base, features, source)?);
    out.push('\n');
    out.push_str(&dependency_section("dev-dependencies", &spec.dev_dependencies, base, &[], source)?);
    if let Target::Desktop { windows_resources: true, .. } = target {
        out.push_str("\n[build-dependencies]\nembed-resource = \"3\"\n");
    }
    // A reload is a build, and on a debug build most of that build is the
    // debug information being written out. Line tables keep backtraces
    // readable at a fraction of the size.
    out.push_str("\n# Built for reloading: line numbers in backtraces, without the rest of\n");
    out.push_str("# the debug information, which is most of what a debug build writes.\n");
    out.push_str("[profile.dev]\ndebug = \"line-tables-only\"\n");
    // A release build is what ships, and on the web it is what somebody waits
    // for. `strip` is the one that matters: debug information is most of an
    // untuned WebAssembly module and none of it runs. Optimisation stays at 3
    // rather than dropping to `z` — this is a renderer, and a smaller download
    // that draws more slowly is a bad trade on every frame after the first.
    out.push_str("\n# What ships. `strip` matters most on the web, where the download is\n");
    out.push_str("# something a person waits through.\n");
    out.push_str("[profile.release]\nopt-level = 3\nlto = true\ncodegen-units = 1\nstrip = true\n");
    out.push_str("\n# Each Crust app is its own workspace root.\n[workspace]\n");
    Ok(out)
}

/// Adds or replaces `name: constraint` under `dependencies:` (or `dev_dependencies:`)
/// while keeping the rest of the file, including comments, untouched.
pub fn add_dependency(yaml: &str, section: &str, name: &str, entry: &str) -> String {
    let without = remove_dependency(yaml, section, name).0;
    let mut lines: Vec<String> = without.lines().map(str::to_string).collect();
    let header = format!("{section}:");
    let new_line = format!("  {name}: {entry}");
    match lines.iter().position(|l| l.trim_end() == header) {
        Some(i) => lines.insert(i + 1, new_line),
        None => {
            if lines.last().map(|l| !l.trim().is_empty()).unwrap_or(false) {
                lines.push(String::new());
            }
            lines.push(header);
            lines.push(new_line);
        }
    }
    let mut out = lines.join("\n");
    out.push('\n');
    out
}

/// Removes `name` from `section`. Returns the new text and whether anything was removed.
pub fn remove_dependency(yaml: &str, section: &str, name: &str) -> (String, bool) {
    let header = format!("{section}:");
    let key = format!("{name}:");
    let mut out = Vec::new();
    let mut in_section = false;
    let mut skipping = false;
    let mut removed = false;
    for line in yaml.lines() {
        let indent = line.len() - line.trim_start().len();
        let trimmed = line.trim();
        if indent == 0 && !trimmed.is_empty() {
            in_section = line.trim_end() == header;
            skipping = false;
        } else if in_section && indent == 2 {
            skipping = trimmed.starts_with(&key) && !trimmed.starts_with('#');
            if skipping {
                removed = true;
            }
        }
        if skipping && (indent >= 2 || trimmed.is_empty()) {
            continue;
        }
        out.push(line);
    }
    let mut text = out.join("\n");
    text.push('\n');
    (text, removed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_versions() {
        assert_eq!(convert_version("^1.2.3"), "^1.2.3");
        assert_eq!(convert_version("any"), "*");
        assert_eq!(convert_version(">=1.0.0 <2.0.0"), ">=1.0.0, <2.0.0");
    }

    #[test]
    fn generates_manifest() {
        let spec: Manifest = serde_yaml::from_str(
            "name: demo\nversion: 1.0.0+1\nenvironment:\n  rust: '>=1.80'\ndependencies:\n  rand: ^0.8.5\n  serde:\n    version: ^1.0\n    features: [derive]\n  local:\n    path: ../local\ndev_dependencies:\n",
        )
        .unwrap();
        let m = generate_manifest(&spec, Target::Desktop { windows_resources: false, root: None }).unwrap();
        assert!(m.contains("name = \"demo\""));
        assert!(m.contains("version = \"1.0.0+1\""));
        assert!(m.contains("rust-version = \"1.80\""));
        assert!(m.contains("rand = \"^0.8.5\""));
        assert!(m.contains("serde = { version = \"^1.0\", features = [\"derive\"] }"));
        assert!(m.contains("local = { path = \"../local\" }"));
        assert!(m.contains("path = \"lib/main.rs\""));
    }

    #[test]
    fn sdk_packages_are_found_by_the_name_in_their_manifest() {
        // `packages/ui/shadcn` holds a package called `shadcn_ui`: the folder
        // is not what the package is called, so the manifests decide.
        let found = sdk_package_path("shadcn_ui").expect("shadcn_ui ships with this SDK");
        assert!(found.join(MANIFEST).is_file(), "{}", found.display());
        assert!(found.ends_with("shadcn"), "{}", found.display());

        // The framework itself is not under packages/.
        assert_eq!(sdk_package_path("crust"), sdk_path());

        // And a name nothing answers to is not silently turned into a version.
        assert!(sdk_package_path("no_such_package").is_none());
        let spec: Manifest = serde_yaml::from_str(
            "name: demo
version: 0.1.0
dependencies:
  no_such_package:
    sdk: crust
dev_dependencies:
",
        )
        .unwrap();
        let error = generate_manifest(&spec, Target::Desktop { windows_resources: false, root: None })
            .expect_err("an unknown SDK package is an error, not a guess");
        assert!(error.to_string().contains("no_such_package"), "{error}");
    }

    #[test]
    fn a_project_without_a_main_is_built_as_a_library() {
        let dir = std::env::temp_dir().join(format!("crust-lib-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("lib")).unwrap();
        std::fs::create_dir_all(dir.join("test")).unwrap();
        std::fs::write(dir.join("lib").join("lib.rs"), "// a package").unwrap();
        let spec: Manifest = serde_yaml::from_str("name: demo\nversion: 0.1.0\ndependencies:\ndev_dependencies:\n").unwrap();

        let m = generate_manifest(&spec, Target::Desktop { windows_resources: false, root: Some(&dir) }).unwrap();
        assert!(m.contains("[lib]"), "{m}");
        assert!(m.contains("path = \"lib/lib.rs\""), "{m}");
        assert!(!m.contains("[[bin]]"), "{m}");

        // The same project with an app in it is built as one.
        std::fs::write(dir.join("lib").join("main.rs"), "fn main() {}").unwrap();
        let m = generate_manifest(&spec, Target::Desktop { windows_resources: false, root: Some(&dir) }).unwrap();
        assert!(m.contains("[[bin]]"), "{m}");
        assert!(m.contains("path = \"lib/main.rs\""), "{m}");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn adds_and_removes_dependencies() {
        let yaml = "name: demo\n\n# deps\ndependencies:\n  crust:\n    sdk: crust\n  rand: ^0.8.0\n\ndev_dependencies:\n";
        let added = add_dependency(yaml, "dependencies", "rand", "^0.9.0");
        assert!(added.contains("  rand: ^0.9.0"));
        assert!(!added.contains("^0.8.0"));
        assert!(added.contains("# deps"));
        assert!(added.contains("    sdk: crust"));
        let (removed, ok) = remove_dependency(&added, "dependencies", "crust");
        assert!(ok);
        assert!(!removed.contains("sdk: crust"));
        assert!(removed.contains("  rand: ^0.9.0"));
    }
}
