//! Reads `crust: fonts:` from crust.yaml at compile time and embeds the font files.
//!
//! ```yaml
//! crust:
//!   fonts:
//!     - family: Pacifico
//!       fonts:
//!         - asset: assets/fonts/Pacifico-Regular.ttf
//!     - family: Inter
//!       fonts:
//!         - asset: assets/fonts/Inter-Regular.ttf
//!         - asset: assets/fonts/Inter-Bold.ttf
//!           weight: 700
//!         - asset: assets/fonts/Inter-Italic.ttf
//!           style: italic
//! ```

use std::path::{Path, PathBuf};

use proc_macro2::TokenStream;
use serde_yaml::Value;

use crate::common::{code, compile_error};

/// Finds crust.yaml for the crate being compiled (the project root, or two
/// levels up for the generated Android crate in `.crust/android`).
fn find_manifest() -> Option<PathBuf> {
    let mut dir = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").ok()?);
    for _ in 0..4 {
        // `pubspec.yaml` is what the manifest used to be called; a project
        // that still has one keeps working.
        let candidate = [dir.join("crust.yaml"), dir.join("pubspec.yaml")]
            .into_iter()
            .find(|path| path.is_file())
            .unwrap_or_else(|| dir.join("crust.yaml"));
        if candidate.is_file() {
            return Some(candidate);
        }
        if !dir.pop() {
            break;
        }
    }
    None
}

fn lit(s: &str) -> String {
    format!("{s:?}")
}

fn path_lit(p: &Path) -> String {
    lit(&p.to_string_lossy().replace('\\', "/"))
}

/// Statements that register every declared font (empty if there is no manifest).
pub fn registration() -> TokenStream {
    let Some(manifest) = find_manifest() else { return TokenStream::new() };
    let root = manifest.parent().unwrap().to_path_buf();
    let text = match std::fs::read_to_string(&manifest) {
        Ok(t) => t,
        Err(e) => return compile_error(&format!("cannot read {}: {e}", manifest.display())),
    };
    let yaml: Value = match serde_yaml::from_str(&text) {
        Ok(v) => v,
        Err(e) => return compile_error(&format!("invalid crust.yaml: {e}")),
    };
    // Rebuild when crust.yaml changes.
    let mut out = code(&format!("const _: &[u8] = ::core::include_bytes!({});", path_lit(&manifest)));

    // The Linux window icon from the platform folder.
    let linux_icon = root.join("linux").join("icon.png");
    if linux_icon.is_file() {
        out.extend(code(&format!(
            "#[cfg(target_os = \"linux\")] ::crust::__set_window_icon(::core::include_bytes!({}));",
            path_lit(&linux_icon)
        )));
    }

    let families = yaml.get("crust").and_then(|c| c.get("fonts")).and_then(|f| f.as_sequence());
    for family in families.into_iter().flatten() {
        let Some(name) = family.get("family").and_then(|f| f.as_str()) else {
            return compile_error("crust.yaml: every entry under `crust: fonts:` needs a `family:`");
        };
        for font in family.get("fonts").and_then(|f| f.as_sequence()).into_iter().flatten() {
            let Some(asset) = font.get("asset").and_then(|a| a.as_str()) else {
                return compile_error(&format!("crust.yaml: font in family '{name}' needs an `asset:`"));
            };
            let file = root.join(asset);
            if !file.is_file() {
                return compile_error(&format!("crust.yaml: font file not found: {}", file.display()));
            }
            let weight = font.get("weight").and_then(|w| w.as_u64()).unwrap_or(400);
            let italic = font.get("style").and_then(|s| s.as_str()) == Some("italic");
            out.extend(code(&format!(
                "::crust::text::register_font({}, ::core::include_bytes!({}), {weight}, {italic});",
                lit(name),
                path_lit(&file)
            )));
        }
    }
    out
}
