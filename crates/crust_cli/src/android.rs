//! Android builds: cross-compile the app with the NDK and package a signed APK
//! using the SDK build tools (aapt, zipalign, apksigner) — no Gradle required.

use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{bail, Context, Result};

use crate::platforms;
use crate::pubspec::{self, Pubspec};

const MIN_SDK: u32 = 26;
const TARGET_SDK: u32 = 34;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Abi {
    Arm64,
    Arm32,
    X86_64,
}

impl Abi {
    pub fn triple(self) -> &'static str {
        match self {
            Abi::Arm64 => "aarch64-linux-android",
            Abi::Arm32 => "armv7-linux-androideabi",
            Abi::X86_64 => "x86_64-linux-android",
        }
    }

    /// The NDK's clang wrapper prefix (differs from the Rust triple for 32-bit ARM).
    fn clang_prefix(self) -> &'static str {
        match self {
            Abi::Arm32 => "armv7a-linux-androideabi",
            other => other.triple(),
        }
    }

    /// The directory name inside the APK's `lib/`.
    pub fn dir(self) -> &'static str {
        match self {
            Abi::Arm64 => "arm64-v8a",
            Abi::Arm32 => "armeabi-v7a",
            Abi::X86_64 => "x86_64",
        }
    }

    pub fn from_device(abi: &str) -> Option<Abi> {
        match abi.trim() {
            "arm64-v8a" => Some(Abi::Arm64),
            "armeabi-v7a" => Some(Abi::Arm32),
            "x86_64" => Some(Abi::X86_64),
            _ => None,
        }
    }
}

/// Locations of the Android SDK pieces we need.
pub struct Sdk {
    pub root: PathBuf,
    pub ndk: PathBuf,
    pub build_tools: PathBuf,
    pub platform_jar: PathBuf,
}

fn exe(name: &str) -> String {
    if cfg!(windows) {
        format!("{name}.exe")
    } else {
        name.to_string()
    }
}

fn script(name: &str) -> String {
    if cfg!(windows) {
        format!("{name}.bat")
    } else {
        name.to_string()
    }
}

/// Sub-directories of `dir`, sorted by their numeric version (highest last).
fn versions(dir: &Path) -> Vec<PathBuf> {
    let mut v: Vec<(Vec<u32>, PathBuf)> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path().is_dir())
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().to_string();
            let digits = name.trim_start_matches("android-");
            let parts: Option<Vec<u32>> = digits.split('.').map(|p| p.parse().ok()).collect();
            parts.map(|p| (p, e.path()))
        })
        .collect();
    v.sort();
    v.into_iter().map(|(_, p)| p).collect()
}

impl Sdk {
    pub fn find() -> Result<Sdk> {
        let home = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")).map(PathBuf::from);
        let candidates = [
            crate::tools::load_config().android_sdk.map(PathBuf::from),
            std::env::var_os("ANDROID_HOME").map(PathBuf::from),
            std::env::var_os("ANDROID_SDK_ROOT").map(PathBuf::from),
            std::env::var_os("LOCALAPPDATA").map(|p| PathBuf::from(p).join("Android").join("Sdk")),
            home.as_ref().map(|h| h.join("Library").join("Android").join("sdk")),
            home.as_ref().map(|h| h.join("Android").join("Sdk")),
        ];
        let root = candidates
            .into_iter()
            .flatten()
            .find(|p| p.join("platform-tools").is_dir())
            .context("Android SDK not found. Install Android Studio or set ANDROID_HOME")?;

        let ndk = match std::env::var_os("ANDROID_NDK_HOME") {
            Some(p) => PathBuf::from(p),
            None => versions(&root.join("ndk"))
                .pop()
                .context("Android NDK not found. Install it from Android Studio's SDK Manager (SDK Tools → NDK)")?,
        };
        let build_tools = versions(&root.join("build-tools"))
            .into_iter()
            .rev()
            .find(|p| p.join(exe("aapt")).exists())
            .context("Android build-tools not found. Install them from the SDK Manager")?;
        let platform_jar = versions(&root.join("platforms"))
            .into_iter()
            .rev()
            .map(|p| p.join("android.jar"))
            .find(|p| p.exists())
            .context("No Android platform found. Install one from the SDK Manager")?;
        Ok(Sdk { root, ndk, build_tools, platform_jar })
    }

    pub fn adb(&self) -> PathBuf {
        self.root.join("platform-tools").join(exe("adb"))
    }

    fn ndk_bin(&self) -> PathBuf {
        let host = if cfg!(windows) {
            "windows-x86_64"
        } else if cfg!(target_os = "macos") {
            "darwin-x86_64"
        } else {
            "linux-x86_64"
        };
        self.ndk.join("toolchains").join("llvm").join("prebuilt").join(host).join("bin")
    }

    fn clang(&self, abi: Abi) -> PathBuf {
        let name = format!("{}{MIN_SDK}-clang", abi.clang_prefix());
        self.ndk_bin().join(if cfg!(windows) { format!("{name}.cmd") } else { name })
    }
}

fn run_tool(cmd: &mut Command, what: &str) -> Result<()> {
    let out = cmd.output().with_context(|| format!("failed to run {what}"))?;
    if !out.status.success() {
        bail!(
            "{what} failed:\n{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
    }
    Ok(())
}

fn ensure_rust_target(triple: &str) -> Result<()> {
    let out = Command::new("rustup").args(["target", "list", "--installed"]).output();
    let installed = out.map(|o| String::from_utf8_lossy(&o.stdout).lines().any(|l| l.trim() == triple)).unwrap_or(false);
    if !installed {
        println!("Installing Rust target {triple}...");
        run_tool(Command::new("rustup").args(["target", "add", triple]), "rustup target add")?;
    }
    Ok(())
}

/// The application id: `package="..."` in android/app/src/main/AndroidManifest.xml,
/// or (projects without an `android/` folder) pubspec settings / `com.crust.<name>`.
pub fn package_id(root: &Path, spec: &Pubspec) -> String {
    if let Some(pkg) = platforms::android_manifest(root).and_then(|m| platforms::manifest_package(&m)) {
        return pkg;
    }
    spec.android()
        .and_then(|a| a.package.clone())
        .unwrap_or_else(|| format!("com.crust.{}", spec.name))
}

/// `version: 1.2.3+4` → ("4", "1.2.3").
fn version_code_name(spec: &Pubspec) -> (String, String) {
    let version = spec.version.clone().unwrap_or_else(|| "0.1.0".into());
    match version.split_once('+') {
        Some((name, code)) => (code.to_string(), name.to_string()),
        None => ("1".to_string(), version),
    }
}

fn manifest_xml(spec: &Pubspec, debug: bool) -> String {
    let version = spec.version.clone().unwrap_or_else(|| "0.1.0".into());
    let (name, code) = match version.split_once('+') {
        Some((n, c)) => (n.to_string(), c.parse::<u32>().unwrap_or(1)),
        None => (version.clone(), 1),
    };
    let label = spec.android().and_then(|a| a.label.clone()).unwrap_or_else(|| spec.name.clone());
    let esc = |s: &str| s.replace('&', "&amp;").replace('"', "&quot;").replace('<', "&lt;");
    format!(
        r#"<?xml version="1.0" encoding="utf-8"?>
<manifest xmlns:android="http://schemas.android.com/apk/res/android"
    package="{package}"
    android:versionCode="{code}"
    android:versionName="{name}">
    <uses-sdk android:minSdkVersion="{MIN_SDK}" android:targetSdkVersion="{TARGET_SDK}" />
    <uses-permission android:name="android.permission.INTERNET" />
    <application
        android:label="{label}"
        android:hasCode="true"
        android:extractNativeLibs="true"
        android:debuggable="{debug}">
        <activity
            android:name="dev.crust.CrustActivity"
            android:exported="true"
            android:theme="@style/CrustTheme"
            android:configChanges="orientation|screenSize|screenLayout|keyboardHidden|keyboard|uiMode|density">
            <meta-data android:name="android.app.lib_name" android:value="{lib}" />
            <intent-filter>
                <action android:name="android.intent.action.MAIN" />
                <category android:name="android.intent.category.LAUNCHER" />
            </intent-filter>
        </activity>
    </application>
</manifest>
"#,
        package = spec.android().and_then(|a| a.package.clone()).unwrap_or_else(|| format!("com.crust.{}", spec.name)),
        name = esc(&name),
        label = esc(&label),
        lib = spec.name,
    )
}

/// The activity theme: transparent system bars with icons readable on the app.
fn styles_xml(spec: &Pubspec) -> String {
    let light_icons = spec.android().and_then(|a| a.system_bar_icons.as_deref()) == Some("light");
    let dark_icons = !light_icons;
    format!(
        r#"<?xml version="1.0" encoding="utf-8"?>
<resources>
    <style name="CrustTheme" parent="@android:style/Theme.Material.Light.NoActionBar">
        <item name="android:statusBarColor">@android:color/transparent</item>
        <item name="android:navigationBarColor">@android:color/transparent</item>
        <item name="android:windowLightStatusBar">{dark_icons}</item>
        <item name="android:windowLightNavigationBar">{dark_icons}</item>
    </style>
</resources>
"#
    )
}

// ---------------------------------------------------------------------------
// Signing
// ---------------------------------------------------------------------------

/// The key used to sign APKs and bundles.
pub struct Signing {
    pub keystore: PathBuf,
    pub store_pass: String,
    pub alias: String,
    pub key_pass: String,
    pub is_debug: bool,
}

impl Signing {
    /// A release key from `crust: android: signing:` in pubspec.yaml or the
    /// `CRUST_KEYSTORE*` environment variables; otherwise the debug key.
    /// Passwords are only read from the environment, never from pubspec.yaml.
    pub fn resolve(root: &Path, spec: &Pubspec) -> Result<Signing> {
        let from_pubspec = spec.android().and_then(|a| a.signing.as_ref());
        let keystore = std::env::var_os("CRUST_KEYSTORE")
            .map(PathBuf::from)
            .or_else(|| from_pubspec.map(|s| root.join(&s.keystore)));
        let Some(keystore) = keystore else { return Self::debug() };
        if !keystore.is_file() {
            bail!("keystore not found: {}", keystore.display());
        }
        let alias = std::env::var("CRUST_KEY_ALIAS")
            .ok()
            .or_else(|| from_pubspec.map(|s| s.alias.clone()))
            .context("set the key alias with CRUST_KEY_ALIAS or `crust: android: signing: alias:`")?;
        let store_pass = std::env::var("CRUST_KEYSTORE_PASSWORD")
            .context("set CRUST_KEYSTORE_PASSWORD to the keystore password")?;
        let key_pass = std::env::var("CRUST_KEY_PASSWORD").unwrap_or_else(|_| store_pass.clone());
        Ok(Signing { keystore, store_pass, alias, key_pass, is_debug: false })
    }

    fn debug() -> Result<Signing> {
        let home = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")).context("no home directory")?;
        let path = PathBuf::from(home).join(".android").join("debug.keystore");
        if !path.exists() {
            std::fs::create_dir_all(path.parent().unwrap())?;
            run_tool(
                Command::new(java_tool("keytool")).args([
                    "-genkeypair", "-keystore", &path.to_string_lossy(), "-storepass", "android", "-alias",
                    "androiddebugkey", "-keypass", "android", "-keyalg", "RSA", "-keysize", "2048", "-validity",
                    "10000", "-dname", "CN=Android Debug,O=Android,C=US",
                ]),
                "keytool (is a JDK installed?)",
            )?;
        }
        Ok(Signing {
            keystore: path,
            store_pass: "android".into(),
            alias: "androiddebugkey".into(),
            key_pass: "android".into(),
            is_debug: true,
        })
    }

    /// `--ks ... --ks-pass ...` arguments shared by apksigner and bundletool.
    fn apksigner_args(&self) -> Vec<String> {
        vec![
            "--ks".into(),
            self.keystore.to_string_lossy().into(),
            "--ks-pass".into(),
            format!("pass:{}", self.store_pass),
            "--ks-key-alias".into(),
            self.alias.clone(),
            "--key-pass".into(),
            format!("pass:{}", self.key_pass),
        ]
    }
}

/// A JDK tool (`keytool`, `jarsigner`, `java`), from `JAVA_HOME`, the running
/// `java`'s home, or `PATH`.
fn java_tool(name: &str) -> PathBuf {
    let file = exe(name);
    if let Some(home) = std::env::var_os("JAVA_HOME") {
        let p = PathBuf::from(home).join("bin").join(&file);
        if p.exists() {
            return p;
        }
    }
    if let Ok(out) = Command::new("java").args(["-XshowSettings:properties", "-version"]).output() {
        let text = String::from_utf8_lossy(&out.stderr);
        if let Some(home) = text.lines().find_map(|l| l.trim().strip_prefix("java.home = ")) {
            let p = PathBuf::from(home.trim()).join("bin").join(&file);
            if p.exists() {
                return p;
            }
        }
    }
    PathBuf::from(name)
}

// ---------------------------------------------------------------------------
// bundletool
// ---------------------------------------------------------------------------

const BUNDLETOOL_VERSION: &str = "1.18.3";

/// Google's bundletool jar: `CRUST_BUNDLETOOL`, or downloaded once to `~/.crust/tools`.
fn bundletool() -> Result<PathBuf> {
    if let Some(p) = std::env::var_os("CRUST_BUNDLETOOL") {
        return Ok(PathBuf::from(p));
    }
    let home = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")).context("no home directory")?;
    let dir = PathBuf::from(home).join(".crust").join("tools");
    let jar = dir.join(format!("bundletool-all-{BUNDLETOOL_VERSION}.jar"));
    if !jar.exists() {
        std::fs::create_dir_all(&dir)?;
        let url = format!(
            "https://github.com/google/bundletool/releases/download/{BUNDLETOOL_VERSION}/bundletool-all-{BUNDLETOOL_VERSION}.jar"
        );
        println!("Downloading bundletool {BUNDLETOOL_VERSION} (one time)...");
        let partial = dir.join("bundletool.download");
        run_tool(
            Command::new("curl").args(["-sSfL", "-o"]).arg(&partial).arg(&url),
            "curl (download bundletool, or set CRUST_BUNDLETOOL to a local jar)",
        )?;
        std::fs::rename(&partial, &jar)?;
    }
    Ok(jar)
}

fn run_bundletool(args: &[String], what: &str) -> Result<()> {
    let jar = bundletool()?;
    run_tool(Command::new(java_tool("java")).arg("-jar").arg(&jar).args(args), what)
}

// ---------------------------------------------------------------------------
// Staging
// ---------------------------------------------------------------------------

fn copy_tree(from: &Path, to: &Path) -> Result<()> {
    if from.is_dir() {
        std::fs::create_dir_all(to)?;
        for entry in std::fs::read_dir(from)? {
            let entry = entry?;
            let name = entry.file_name();
            if name.to_string_lossy().starts_with('.') {
                continue; // .gitkeep and friends
            }
            copy_tree(&entry.path(), &to.join(name))?;
        }
    } else {
        if let Some(parent) = to.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::copy(from, to).with_context(|| format!("copying {}", from.display()))?;
    }
    Ok(())
}

/// The compiled `dev.crust.CrustActivity`, added to apps whose manifest uses it.
const CRUST_ACTIVITY_DEX: &[u8] = include_bytes!("templates/android/classes.dex");

/// Everything packaging needs: compiled libraries plus manifest, theme and assets.
struct Staged {
    dir: PathBuf,
    manifest: PathBuf,
    res: PathBuf,
    assets: Option<PathBuf>,
    /// aapt flags that inject pubspec's version (and debuggable) into a user-provided manifest.
    manifest_flags: Vec<String>,
    /// `lib/<abi>/lib<name>.so` for each ABI, relative to `dir`.
    libs: Vec<(Abi, String)>,
    /// Whether `classes.dex` (the Crust activity) is part of this build.
    has_dex: bool,
}

/// Cross-compiles the app for each ABI and stages the files to package.
fn stage(root: &Path, spec: &Pubspec, sdk: &Sdk, abis: &[Abi], release: bool, name: &str) -> Result<Staged> {
    let profile = if release { "release" } else { "debug" };

    // A cdylib manifest for the app, separate from the desktop Cargo.toml.
    let crate_dir = root.join(".crust").join("android");
    std::fs::create_dir_all(&crate_dir)?;
    let manifest = pubspec::generate_manifest(spec, pubspec::Target::Android { root })?;
    std::fs::write(crate_dir.join("Cargo.toml"), manifest)?;

    let dir = root.join("build").join("android").join("intermediates").join(name);
    if dir.exists() {
        std::fs::remove_dir_all(&dir)?;
    }
    std::fs::create_dir_all(&dir)?;

    let mut libs = Vec::new();
    for &abi in abis {
        ensure_rust_target(abi.triple())?;
        println!("Compiling {} for {} ({profile})...", spec.name, abi.dir());
        let env_triple = abi.triple().to_uppercase().replace('-', "_");
        let cc_triple = abi.triple().replace('-', "_");
        let mut cmd = Command::new("cargo");
        cmd.arg("build")
            .arg("--manifest-path")
            .arg(crate_dir.join("Cargo.toml"))
            .args(["--target", abi.triple()])
            .env("CARGO_TARGET_DIR", root.join("target"))
            .env(format!("CARGO_TARGET_{env_triple}_LINKER"), sdk.clang(abi))
            // 16 KB page alignment, required by newer Android devices.
            .env(format!("CARGO_TARGET_{env_triple}_RUSTFLAGS"), "-C link-arg=-Wl,-z,max-page-size=16384")
            .env(format!("CC_{cc_triple}"), sdk.clang(abi))
            .env(format!("AR_{cc_triple}"), sdk.ndk_bin().join(exe("llvm-ar")));
        if release {
            cmd.arg("--release");
        }
        let status = cmd.status().context("failed to run cargo")?;
        if !status.success() {
            bail!("compiling for {} failed", abi.dir());
        }
        let so = format!("lib{}.so", spec.name);
        let built = root.join("target").join(abi.triple()).join(profile).join(&so);
        let rel = format!("lib/{}/{so}", abi.dir());
        let dest = dir.join(&rel);
        std::fs::create_dir_all(dest.parent().unwrap())?;
        std::fs::copy(&built, &dest).with_context(|| format!("missing {}", built.display()))?;
        libs.push((abi, rel));
    }

    let manifest = dir.join("AndroidManifest.xml");
    let res = dir.join("res");
    let mut manifest_flags = Vec::new();
    match platforms::android_manifest(root) {
        // The project's android/ folder: its manifest and resources, with the
        // version from pubspec.yaml injected (like Flutter).
        Some(user_manifest) => {
            std::fs::copy(&user_manifest, &manifest)?;
            match platforms::android_res(root) {
                Some(user_res) => copy_tree(&user_res, &res)?,
                None => std::fs::create_dir_all(&res)?,
            }
            let (code, name) = version_code_name(spec);
            manifest_flags.extend(["--version-code".into(), code, "--version-name".into(), name, "--replace-version".into()]);
            if !release {
                manifest_flags.push("--debug-mode".into());
            }
        }
        // No android/ folder (older projects): generate everything.
        None => {
            std::fs::write(&manifest, manifest_xml(spec, !release))?;
            std::fs::create_dir_all(res.join("values"))?;
            std::fs::write(res.join("values").join("styles.xml"), styles_xml(spec))?;
        }
    }

    let declared = spec.assets();
    let assets = if declared.is_empty() {
        None
    } else {
        let assets_dir = dir.join("assets_root");
        for asset in declared {
            let src = root.join(&asset);
            if !src.exists() {
                bail!("asset '{asset}' listed in pubspec.yaml does not exist");
            }
            copy_tree(&src, &assets_dir.join(asset.trim_end_matches('/')))?;
        }
        Some(assets_dir)
    };
    // Apps whose manifest uses dev.crust.CrustActivity get its compiled code,
    // which is what makes the image, file and camera pickers work.
    let manifest_text = std::fs::read_to_string(&manifest).unwrap_or_default();
    let has_dex = manifest_text.contains("dev.crust.CrustActivity");
    if has_dex {
        std::fs::write(dir.join("classes.dex"), CRUST_ACTIVITY_DEX)?;
    } else if manifest_text.contains("android.app.NativeActivity") {
        println!(
            "  note: android/app/src/main/AndroidManifest.xml runs android.app.NativeActivity.\n        \
             Change android:name to \"dev.crust.CrustActivity\" (and android:hasCode to \"true\") to use the image and file pickers."
        );
    }
    Ok(Staged { dir, manifest, res, assets, manifest_flags, libs, has_dex })
}

// ---------------------------------------------------------------------------
// APK
// ---------------------------------------------------------------------------

/// Packages, aligns and signs one APK containing `libs`.
fn package_apk(sdk: &Sdk, staged: &Staged, libs: &[&(Abi, String)], signing: &Signing, out: &Path) -> Result<()> {
    let tag = libs.iter().map(|(a, _)| a.dir()).collect::<Vec<_>>().join("_");
    let unaligned = staged.dir.join(format!("{tag}-unaligned.apk"));
    let aligned = staged.dir.join(format!("{tag}-aligned.apk"));
    let aapt = sdk.build_tools.join(exe("aapt"));
    let mut package = Command::new(&aapt);
    package
        .args(["package", "-f", "-M"])
        .arg(&staged.manifest)
        .arg("-S")
        .arg(&staged.res)
        .arg("-I")
        .arg(&sdk.platform_jar)
        .args(&staged.manifest_flags)
        .arg("-F")
        .arg(&unaligned);
    if let Some(assets) = &staged.assets {
        package.arg("-A").arg(assets);
    }
    run_tool(&mut package, "aapt package")?;
    for (_, rel) in libs {
        run_tool(Command::new(&aapt).current_dir(&staged.dir).arg("add").arg(&unaligned).arg(rel), "aapt add")?;
    }
    if staged.has_dex {
        run_tool(
            Command::new(&aapt).current_dir(&staged.dir).arg("add").arg(&unaligned).arg("classes.dex"),
            "aapt add classes.dex",
        )?;
    }
    run_tool(
        Command::new(sdk.build_tools.join(exe("zipalign"))).args(["-f", "-p", "4"]).arg(&unaligned).arg(&aligned),
        "zipalign",
    )?;
    let mut sign = Command::new(sdk.build_tools.join(script("apksigner")));
    sign.arg("sign").args(signing.apksigner_args()).arg("--out").arg(out).arg(&aligned);
    run_tool(&mut sign, "apksigner")
}

fn out_dir(root: &Path) -> PathBuf {
    root.join("build").join("android")
}

/// Builds `build/android/<name>.apk` containing native code for all `abis` (a "fat" APK).
pub fn build_apk(root: &Path, spec: &Pubspec, abis: &[Abi], release: bool) -> Result<PathBuf> {
    let sdk = Sdk::find()?;
    let signing = Signing::resolve(root, spec)?;
    let staged = stage(root, spec, &sdk, abis, release, "apk")?;
    println!("Packaging APK...");
    let apk = out_dir(root).join(format!("{}.apk", spec.name));
    package_apk(&sdk, &staged, &staged.libs.iter().collect::<Vec<_>>(), &signing, &apk)?;
    Ok(apk)
}

/// Builds one standalone APK per ABI (`<name>-arm64-v8a-release.apk`, ...), like
/// `flutter build apk --split-per-abi`.
pub fn build_apk_per_abi(root: &Path, spec: &Pubspec, abis: &[Abi], release: bool) -> Result<Vec<PathBuf>> {
    let sdk = Sdk::find()?;
    let signing = Signing::resolve(root, spec)?;
    let staged = stage(root, spec, &sdk, abis, release, "apk-per-abi")?;
    let profile = if release { "release" } else { "debug" };
    let mut outputs = Vec::new();
    for lib in &staged.libs {
        println!("Packaging APK for {}...", lib.0.dir());
        let apk = out_dir(root).join(format!("{}-{}-{profile}.apk", spec.name, lib.0.dir()));
        package_apk(&sdk, &staged, &[lib], &signing, &apk)?;
        outputs.push(apk);
    }
    Ok(outputs)
}

// ---------------------------------------------------------------------------
// App Bundle (.aab) and split APKs (.apks)
// ---------------------------------------------------------------------------

/// Builds a signed `build/android/<name>.aab` for Google Play.
pub fn build_app_bundle(root: &Path, spec: &Pubspec, abis: &[Abi], release: bool) -> Result<PathBuf> {
    let sdk = Sdk::find()?;
    let signing = Signing::resolve(root, spec)?;
    let staged = stage(root, spec, &sdk, abis, release, "bundle")?;
    println!("Packaging App Bundle...");

    // 1. Compile resources and link the manifest in protobuf format (what bundles contain).
    let aapt2 = sdk.build_tools.join(exe("aapt2"));
    let compiled = staged.dir.join("compiled-res.zip");
    run_tool(
        Command::new(&aapt2).args(["compile", "--dir"]).arg(&staged.res).arg("-o").arg(&compiled),
        "aapt2 compile",
    )?;
    let proto = staged.dir.join("base-proto.zip");
    let mut link = Command::new(&aapt2);
    link.args(["link", "--proto-format", "--auto-add-overlay", "-o"])
        .arg(&proto)
        .arg("-I")
        .arg(&sdk.platform_jar)
        .arg("--manifest")
        .arg(&staged.manifest)
        .args(&staged.manifest_flags);
    if let Some(assets) = &staged.assets {
        link.arg("-A").arg(assets);
    }
    link.arg(&compiled);
    run_tool(&mut link, "aapt2 link")?;

    // 2. Rearrange into a bundle module: manifest/, res/, assets/, lib/, resources.pb.
    let module = staged.dir.join("base.zip");
    write_module(&proto, &staged, &module)?;

    // 3. Build and sign the bundle.
    let aab = out_dir(root).join(format!("{}.aab", spec.name));
    run_bundletool(
        &[
            "build-bundle".into(),
            format!("--modules={}", module.display()),
            format!("--output={}", aab.display()),
            "--overwrite".into(),
        ],
        "bundletool build-bundle",
    )?;
    run_tool(
        Command::new(java_tool("jarsigner"))
            .args(["-keystore"])
            .arg(&signing.keystore)
            .args(["-storepass", &signing.store_pass, "-keypass", &signing.key_pass])
            .args(["-sigalg", "SHA256withRSA", "-digestalg", "SHA-256"])
            .arg(&aab)
            .arg(&signing.alias),
        "jarsigner",
    )?;
    if signing.is_debug {
        println!("  note: signed with the debug key. Configure a release key before uploading to Google Play.");
    }
    Ok(aab)
}

/// Converts aapt2's proto APK plus native libraries into a bundle module zip.
fn write_module(proto: &Path, staged: &Staged, out: &Path) -> Result<()> {
    use std::io::{Read, Write};
    let mut input = zip::ZipArchive::new(std::fs::File::open(proto)?)?;
    let mut writer = zip::ZipWriter::new(std::fs::File::create(out)?);
    let options = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    for i in 0..input.len() {
        let mut file = input.by_index(i)?;
        if file.is_dir() {
            continue;
        }
        // aapt2 on Windows writes `\` separators; zip paths must use `/`.
        let name = file.name().replace('\\', "/");
        let target = match name.as_str() {
            "AndroidManifest.xml" => "manifest/AndroidManifest.xml".to_string(),
            "resources.pb" => name.clone(),
            n if n.starts_with("res/") || n.starts_with("assets/") => name.clone(),
            _ => continue,
        };
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes)?;
        writer.start_file(target, options)?;
        writer.write_all(&bytes)?;
    }
    for (_, rel) in &staged.libs {
        writer.start_file(rel.as_str(), options)?;
        writer.write_all(&std::fs::read(staged.dir.join(rel))?)?;
    }
    if staged.has_dex {
        writer.start_file("dex/classes.dex", options)?;
        writer.write_all(CRUST_ACTIVITY_DEX)?;
    }
    writer.finish()?;
    Ok(())
}

/// Generates split APKs from a bundle: `build/android/<name>.apks`, a set with a
/// base APK plus configuration splits per ABI, screen density and language.
/// With `universal`, the set contains one APK with everything instead.
pub fn build_apk_set(root: &Path, spec: &Pubspec, abis: &[Abi], release: bool, universal: bool) -> Result<PathBuf> {
    let aab = build_app_bundle(root, spec, abis, release)?;
    let signing = Signing::resolve(root, spec)?;
    let apks = out_dir(root).join(format!("{}.apks", spec.name));
    let mut args = vec![
        "build-apks".to_string(),
        format!("--bundle={}", aab.display()),
        format!("--output={}", apks.display()),
        "--overwrite".into(),
    ];
    if universal {
        args.push("--mode=universal".into());
    }
    args.extend(signing.apksigner_args().chunks(2).map(|kv| format!("{}={}", kv[0], kv[1])));
    println!("Generating split APKs...");
    run_bundletool(&args, "bundletool build-apks")?;
    Ok(apks)
}

// ---------------------------------------------------------------------------
// Devices
// ---------------------------------------------------------------------------

fn device_abi(sdk: &Sdk, serial: &str) -> Result<Abi> {
    let out = Command::new(sdk.adb()).args(["-s", serial, "shell", "getprop", "ro.product.cpu.abi"]).output()?;
    let abi = String::from_utf8_lossy(&out.stdout).to_string();
    Abi::from_device(&abi).with_context(|| format!("unsupported device ABI '{}'", abi.trim()))
}

/// The launcher activity's class name from the project's manifest
/// (`android.app.NativeActivity` or `dev.crust.CrustActivity`).
fn activity_name(root: &Path) -> String {
    let manifest = platforms::android_manifest(root).and_then(|p| std::fs::read_to_string(p).ok());
    manifest
        .as_deref()
        .and_then(|m| {
            let at = m.find("<activity")?;
            let rest = &m[at..];
            let name = rest.find("android:name=\"")? + "android:name=\"".len();
            let end = rest[name..].find('"')?;
            Some(rest[name..name + end].to_string())
        })
        .unwrap_or_else(|| "android.app.NativeActivity".to_string())
}

/// Force-stops the app on the device (`crust stop`).
pub fn stop(root: &Path, spec: &Pubspec, serial: &str) -> Result<()> {
    let sdk = Sdk::find()?;
    let package = package_id(root, spec);
    run_tool(Command::new(sdk.adb()).args(["-s", serial, "shell", "am", "force-stop", &package]), "adb shell am force-stop")?;
    println!("Stopped {package} on {serial}.");
    Ok(())
}

/// The app's process id on the device, if it is running.
fn app_pid(sdk: &Sdk, serial: &str, package: &str) -> Option<String> {
    let out = Command::new(sdk.adb()).args(["-s", serial, "shell", "pidof", package]).output().ok()?;
    let pid = String::from_utf8_lossy(&out.stdout).trim().to_string();
    (!pid.is_empty()).then_some(pid)
}

/// Streams the app's log output and stays attached, so the keys `crust run`
/// prints drive the app on the device — the same session as on desktop.
#[allow(clippy::too_many_arguments)]
fn attach_session(
    sdk: &Sdk,
    serial: &str,
    package: &str,
    watch: bool,
    root: &Path,
    keys: &std::sync::mpsc::Receiver<char>,
    pending_keys: &mut Vec<char>,
) -> Result<crate::devtools::Action> {
    use std::sync::atomic::AtomicBool;
    use std::sync::{Arc, Mutex};

    let Some(pid) = app_pid(sdk, serial, package) else {
        println!("The app is not running.");
        return Ok(crate::devtools::Action::Quit);
    };
    println!("Streaming logs from {package} (pid {pid}).");
    let mut logcat = Command::new(sdk.adb())
        .args(["-s", serial, "logcat", "--pid", &pid, "-v", "brief", "-s", "crust:*", "AndroidRuntime:E", "DEBUG:*"])
        .stdout(std::process::Stdio::piped())
        .spawn()
        .context("failed to start adb logcat")?;

    // The app prints its control port; forward it off the device so tools can
    // reach it like a local one.
    let device_port = Arc::new(Mutex::new(None));
    let finished = Arc::new(AtomicBool::new(false));
    if let Some(stdout) = logcat.stdout.take() {
        crate::devtools::forward_output(stdout, device_port.clone(), finished.clone());
    }

    let mut watcher = crate::devtools::Watcher::new(root);
    let mut session = None;
    let mut forwarded: Option<u16> = None;
    let mut action = crate::devtools::Action::Quit;
    let mut keys_closed = false;
    loop {
        if session.is_none() {
            if let Some(remote) = *device_port.lock().unwrap() {
                match forward_port(sdk, serial, remote) {
                    Ok(local) => {
                        forwarded = Some(local);
                        session = crate::devtools::Session::connect(local).ok();
                        if session.is_some() {
                            println!("\n✓ Running on {serial}. Type h for the list of keys.");
                            crate::devtools::print_help();
                        }
                    }
                    Err(e) => {
                        println!("crust: could not reach the app's devtools ({e})");
                        *device_port.lock().unwrap() = None;
                    }
                }
            }
        }
        if let Some(open) = session.as_mut() {
            // Keys are taken one at a time: whatever follows an `r` belongs to
            // the app that comes after the rebuild.
            let mut next = crate::devtools::Action::Continue;
            while !pending_keys.is_empty() {
                next = crate::devtools::handle_key(pending_keys.remove(0), open);
                if next != crate::devtools::Action::Continue {
                    break;
                }
            }
            if next != crate::devtools::Action::Continue {
                action = next;
                break;
            }
        }
        if app_pid(sdk, serial, package).as_deref() != Some(pid.as_str()) {
            println!("Application finished.");
            break;
        }
        if watch && watcher.changed() {
            println!("\nSource changed; rebuilding...");
            action = crate::devtools::Action::Rebuild;
            break;
        }
        if keys_closed {
            std::thread::sleep(std::time::Duration::from_millis(200));
            continue;
        }
        match keys.recv_timeout(std::time::Duration::from_millis(200)) {
            // Keys typed before the app is up wait for it.
            Ok(key) => pending_keys.push(key),
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => continue,
            // Standard input closed: an editor or a script has finished typing.
            // Keep the session going — the keys it sent may still be waiting for
            // the app to come up — until the app exits or a key ends it.
            Err(_) => keys_closed = true,
        }
    }
    let _ = logcat.kill();
    if let Some(local) = forwarded {
        let _ = Command::new(sdk.adb()).args(["-s", serial, "forward", "--remove", &format!("tcp:{local}")]).status();
    }
    if action == crate::devtools::Action::Quit {
        let _ = Command::new(sdk.adb()).args(["-s", serial, "shell", "am", "force-stop", package]).status();
    }
    Ok(action)
}

/// Maps a port on the device to one on this computer, and returns the local one.
fn forward_port(sdk: &Sdk, serial: &str, device_port: u16) -> Result<u16> {
    let out = Command::new(sdk.adb())
        .args(["-s", serial, "forward", "tcp:0", &format!("tcp:{device_port}")])
        .output()
        .context("adb forward failed")?;
    let text = String::from_utf8_lossy(&out.stdout);
    text.trim().parse::<u16>().with_context(|| format!("adb forward said: {}", text.trim()))
}

/// Builds for the connected device, installs and launches the app. With `split`,
/// installs split APKs generated from an App Bundle, the way Google Play does.
/// Unless `detach`, stays attached: logs stream and the keys drive the app.
#[allow(clippy::too_many_arguments)]
pub fn run(
    root: &Path,
    spec: &Pubspec,
    release: bool,
    split: bool,
    serial: &str,
    detach: bool,
    watch: bool,
    keys: &std::sync::mpsc::Receiver<char>,
    pending_keys: &mut Vec<char>,
) -> Result<crate::devtools::Action> {
    let sdk = Sdk::find()?;
    let serial = serial.to_string();
    let abi = device_abi(&sdk, &serial)?;

    if split {
        let aab = build_app_bundle(root, spec, &[abi], release)?;
        let signing = Signing::resolve(root, spec)?;
        let apks = out_dir(root).join(format!("{}-device.apks", spec.name));
        let mut args = vec![
            "build-apks".to_string(),
            format!("--bundle={}", aab.display()),
            format!("--output={}", apks.display()),
            "--overwrite".into(),
            "--connected-device".into(),
            format!("--device-id={serial}"),
            format!("--adb={}", sdk.adb().display()),
        ];
        args.extend(signing.apksigner_args().chunks(2).map(|kv| format!("{}={}", kv[0], kv[1])));
        println!("Generating split APKs for {serial}...");
        run_bundletool(&args, "bundletool build-apks")?;
        println!("Installing split APKs on {serial}...");
        run_bundletool(
            &[
                "install-apks".into(),
                format!("--apks={}", apks.display()),
                format!("--device-id={serial}"),
                format!("--adb={}", sdk.adb().display()),
            ],
            "bundletool install-apks",
        )?;
    } else {
        let apk = build_apk(root, spec, &[abi], release)?;
        println!("Installing on {serial}...");
        run_tool(Command::new(sdk.adb()).args(["-s", &serial, "install", "-r"]).arg(&apk), "adb install")?;
    }
    let package = package_id(root, spec);
    let component = format!("{package}/{}", activity_name(root));
    // Restart cleanly if an older instance is still running.
    let _ = Command::new(sdk.adb()).args(["-s", &serial, "shell", "am", "force-stop", &package]).status();
    // The app opens its devtools port when this is set.
    run_tool(
        Command::new(sdk.adb()).args([
            "-s",
            &serial,
            "shell",
            "am",
            "start",
            "-W",
            "--es",
            "crust_devtools",
            "1",
            "-n",
            &component,
        ]),
        "adb shell am start",
    )?;
    println!("✓ Launched {} on {serial}.", spec.name);
    if detach {
        println!("  Logs: crust logs -d {serial}");
        return Ok(crate::devtools::Action::Quit);
    }
    attach_session(&sdk, &serial, &package, watch, root, keys, pending_keys)
}
