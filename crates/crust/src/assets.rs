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
        // Next to the executable (release bundles produced by `crust build`).
        if let Some(dir) = std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.to_path_buf())) {
            dirs.push(dir);
        }
        // The project root (`crust run` / `cargo run`).
        if let Ok(dir) = std::env::current_dir() {
            dirs.push(dir);
        }
        dirs.into_iter().map(|d| d.join(key)).collect()
    }

    pub fn load(key: &str) -> io::Result<Vec<u8>> {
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
