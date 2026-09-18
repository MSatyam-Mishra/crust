//! Access to assets declared under `crust: assets:` in `pubspec.yaml`.

use std::io;
use std::path::PathBuf;

/// Flutter's `rootBundle`: `RootBundle::load_string("assets/data.json")`.
pub struct RootBundle;

impl RootBundle {
    /// Locations searched for an asset key, in order.
    fn candidates(key: &str) -> Vec<PathBuf> {
        let mut dirs = Vec::new();
        if let Ok(dir) = std::env::var("CRUST_ASSET_DIR") {
            dirs.push(PathBuf::from(dir));
        }
        // Next to the executable (release bundles produced by `crust build`),
        // or in Contents/Resources of a macOS .app bundle.
        if let Some(dir) = std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.to_path_buf())) {
            dirs.push(dir.join("..").join("Resources"));
            dirs.push(dir);
        }
        // The project root (`crust run` / `cargo run`).
        if let Ok(dir) = std::env::current_dir() {
            dirs.push(dir);
        }
        dirs.into_iter().map(|d| d.join(key)).collect()
    }

    /// Reads an asset's bytes. On Android, assets are read from the APK.
    pub fn load(key: &str) -> io::Result<Vec<u8>> {
        #[cfg(target_os = "android")]
        {
            use std::io::Read;
            let name = std::ffi::CString::new(key.trim_start_matches('/'))
                .map_err(|e| io::Error::new(io::ErrorKind::InvalidInput, e))?;
            if let Some(mut asset) = crate::android::app().asset_manager().open(&name) {
                let mut bytes = Vec::new();
                asset.read_to_end(&mut bytes)?;
                return Ok(bytes);
            }
        }
        for path in Self::candidates(key) {
            if path.is_file() {
                return std::fs::read(path);
            }
        }
        Err(io::Error::new(io::ErrorKind::NotFound, format!("asset not found: {key}")))
    }

    pub fn load_string(key: &str) -> io::Result<String> {
        let bytes = Self::load(key)?;
        String::from_utf8(bytes).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))
    }
}
