//! Standard directories for app data, like the `path_provider` package.
//!
//! ```ignore
//! let target = crust::paths::temporary_directory().join("photo.jpg");
//! dio.download(url, &target).await?;
//! ```

use std::path::PathBuf;

/// A folder for files the system may delete when space runs low
/// (`getTemporaryDirectory`). On Android this is the app's cache directory.
pub fn temporary_directory() -> PathBuf {
    #[cfg(target_os = "android")]
    {
        if let Some(dir) = android_dir("cache") {
            return dir;
        }
    }
    std::env::temp_dir()
}

/// A folder for files only this app should read or write
/// (`getApplicationDocumentsDirectory`). It is backed up on some platforms.
pub fn application_documents_directory() -> PathBuf {
    #[cfg(target_os = "android")]
    {
        if let Some(dir) = crate::android::app().internal_data_path() {
            return dir;
        }
    }
    #[cfg(not(target_os = "android"))]
    {
        if let Some(dir) = platform_data_dir() {
            return dir;
        }
    }
    std::env::temp_dir()
}

/// Files the app can recreate, like caches of downloads
/// (`getApplicationSupportDirectory`).
pub fn application_support_directory() -> PathBuf {
    application_documents_directory()
}

/// The user's downloads folder, if there is one (`getDownloadsDirectory`).
pub fn downloads_directory() -> Option<PathBuf> {
    #[cfg(target_os = "android")]
    {
        // Apps cannot write to the shared Downloads folder without the media
        // store, so use external app storage instead.
        return crate::android::app().external_data_path();
    }
    #[cfg(not(target_os = "android"))]
    {
        let home = home_dir()?;
        let downloads = home.join("Downloads");
        downloads.is_dir().then_some(downloads)
    }
}

/// Makes sure a directory exists, returning it.
pub fn ensure_directory(dir: PathBuf) -> PathBuf {
    let _ = std::fs::create_dir_all(&dir);
    dir
}

#[cfg(target_os = "android")]
fn android_dir(kind: &str) -> Option<PathBuf> {
    // `internal_data_path` is <data>/files; the cache lives next to it.
    let files = crate::android::app().internal_data_path()?;
    let parent = files.parent()?;
    Some(parent.join(kind))
}

#[cfg(not(target_os = "android"))]
fn home_dir() -> Option<PathBuf> {
    std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")).map(PathBuf::from)
}

/// `%LOCALAPPDATA%`, `~/Library/Application Support` or `$XDG_DATA_HOME`.
#[cfg(not(target_os = "android"))]
fn platform_data_dir() -> Option<PathBuf> {
    let name = app_name();
    #[cfg(windows)]
    {
        return std::env::var_os("LOCALAPPDATA").map(|d| PathBuf::from(d).join(&name));
    }
    #[cfg(target_os = "macos")]
    {
        return home_dir().map(|h| h.join("Library").join("Application Support").join(&name));
    }
    #[cfg(all(not(windows), not(target_os = "macos")))]
    {
        let base = std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .or_else(|| home_dir().map(|h| h.join(".local").join("share")))?;
        Some(base.join(&name))
    }
}

/// The executable's name, used as the folder name on desktop.
#[cfg(not(target_os = "android"))]
fn app_name() -> String {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.file_stem().map(|s| s.to_string_lossy().into_owned()))
        .unwrap_or_else(|| "crust_app".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn directories_are_absolute() {
        assert!(temporary_directory().is_absolute());
        assert!(application_documents_directory().is_absolute());
        let dir = ensure_directory(temporary_directory().join("crust_paths_test"));
        assert!(dir.is_dir());
        let _ = std::fs::remove_dir(dir);
    }
}
