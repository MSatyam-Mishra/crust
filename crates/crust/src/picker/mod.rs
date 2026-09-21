//! Picking images and files from the device, like the `image_picker` and
//! `file_picker` packages.
//!
//! ```ignore
//! let picked = ImagePicker::new().pick_image().source(ImageSource::Gallery).await?;
//! if let Some(image) = picked {
//!     state.set_state(move |s| s.photo = Some(image.path.clone()));
//! }
//! ```
//!
//! In `flutter!` syntax:
//!
//! ```ignore
//! onPressed: () async {
//!     final image = await picker.pickImage(source: ImageSource.gallery);
//!     if let Some(image) = image {
//!         setState(() { self.photo = Some(image.path); });
//!     }
//! }
//! ```
//!
//! Dialogs open on the platform's own UI: file dialogs on Windows, macOS and
//! Linux, the photo picker / document picker / camera on Android.

#[cfg_attr(target_os = "android", path = "android.rs")]
#[cfg_attr(any(target_family = "wasm", target_os = "ios"), path = "web.rs")]
#[cfg_attr(not(any(target_os = "android", target_family = "wasm", target_os = "ios")), path = "desktop.rs")]
mod platform;

use std::fmt;
use std::future::{Future, IntoFuture};
use std::path::{Path, PathBuf};
use std::pin::Pin;

use crate::http::mime_for_extension;
use crate::runtime::compute;

/// An error from a platform picker, like Flutter's `PlatformException`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlatformException {
    pub code: String,
    pub message: String,
    pub details: Option<String>,
}

impl PlatformException {
    pub fn new(code: impl Into<String>, message: impl Into<String>) -> Self {
        PlatformException { code: code.into(), message: message.into(), details: None }
    }
}

impl fmt::Display for PlatformException {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "PlatformException({}, {})", self.code, self.message)?;
        match &self.details {
            Some(d) => write!(f, ": {d}"),
            None => Ok(()),
        }
    }
}

impl std::error::Error for PlatformException {}

type PickResult<T> = Result<T, PlatformException>;

/// A file chosen by the user, like `XFile` in `image_picker`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct XFile {
    /// Path on disk. On Android, files picked from other apps are copied into
    /// the app's cache first, so this is always readable.
    pub path: String,
    pub name: String,
    pub mime_type: Option<String>,
}

impl XFile {
    pub fn new(path: impl Into<String>) -> XFile {
        let path = path.into();
        let name = Path::new(&path).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let mime = Path::new(&path).extension().map(|e| mime_for_extension(&e.to_string_lossy()).to_string());
        XFile { path, name, mime_type: mime }
    }

    /// Reads the file on a background thread (Dart's `readAsBytes`).
    pub async fn read_as_bytes(&self) -> PickResult<Vec<u8>> {
        let path = self.path.clone();
        compute(move || std::fs::read(&path).map_err(|e| PlatformException::new("read_failed", format!("{path}: {e}")))).await
    }

    /// Reads the file as UTF-8 text.
    pub async fn read_as_string(&self) -> PickResult<String> {
        let bytes = self.read_as_bytes().await?;
        String::from_utf8(bytes).map_err(|e| PlatformException::new("read_failed", e.to_string()))
    }

    /// The file's size in bytes.
    pub async fn length(&self) -> PickResult<u64> {
        let path = self.path.clone();
        compute(move || {
            std::fs::metadata(&path).map(|m| m.len()).map_err(|e| PlatformException::new("read_failed", format!("{path}: {e}")))
        })
        .await
    }
}

/// Where an image or video comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImageSource {
    /// The photo library / gallery.
    Gallery,
    /// The device camera.
    Camera,
}

impl ImageSource {
    pub const GALLERY: ImageSource = ImageSource::Gallery;
    pub const CAMERA: ImageSource = ImageSource::Camera;
}

/// Which camera to open (`preferredCameraDevice`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CameraDevice {
    #[default]
    Rear,
    Front,
}

impl CameraDevice {
    pub const REAR: CameraDevice = CameraDevice::Rear;
    pub const FRONT: CameraDevice = CameraDevice::Front;
}

/// What kinds of files the file picker offers.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FileType {
    #[default]
    Any,
    Image,
    Video,
    Audio,
    /// Images and videos.
    Media,
    /// Only the extensions given with `allowed_extensions`.
    Custom,
}

impl FileType {
    pub const ANY: FileType = FileType::Any;
    pub const IMAGE: FileType = FileType::Image;
    pub const VIDEO: FileType = FileType::Video;
    pub const AUDIO: FileType = FileType::Audio;
    pub const MEDIA: FileType = FileType::Media;
    pub const CUSTOM: FileType = FileType::Custom;

    fn extensions(self, custom: &[String]) -> Vec<String> {
        let list: &[&str] = match self {
            FileType::Any => &[],
            FileType::Image => &["jpg", "jpeg", "png", "gif", "webp", "bmp", "heic"],
            FileType::Video => &["mp4", "mov", "avi", "mkv", "webm", "m4v"],
            FileType::Audio => &["mp3", "wav", "ogg", "m4a", "aac", "flac"],
            FileType::Media => &["jpg", "jpeg", "png", "gif", "webp", "bmp", "heic", "mp4", "mov", "webm"],
            FileType::Custom => return custom.to_vec(),
        };
        list.iter().map(|s| s.to_string()).collect()
    }

    fn label(self) -> &'static str {
        match self {
            FileType::Any => "All files",
            FileType::Image => "Images",
            FileType::Video => "Videos",
            FileType::Audio => "Audio",
            FileType::Media => "Media",
            FileType::Custom => "Files",
        }
    }
}

/// What the platform layer is asked to do.
#[cfg_attr(target_os = "android", allow(dead_code))]
pub(crate) struct PickRequest {
    pub title: Option<String>,
    pub extensions: Vec<String>,
    pub type_label: &'static str,
    pub multiple: bool,
    pub kind: PickKind,
}

#[cfg_attr(not(target_os = "android"), allow(dead_code))]
pub(crate) enum PickKind {
    Files,
    Directory,
    /// Take a photo or record a video.
    Capture { video: bool, camera: CameraDevice },
    /// Ask where to write `bytes` (or just for a path when `None`).
    Save { file_name: String, bytes: Option<Vec<u8>> },
}

// ---------------------------------------------------------------------------
// ImagePicker
// ---------------------------------------------------------------------------

/// Picks images and videos, like the `image_picker` package.
#[derive(Clone, Copy, Debug, Default)]
pub struct ImagePicker;

impl ImagePicker {
    pub fn new() -> ImagePicker {
        ImagePicker
    }

    /// One image: `picker.pick_image().source(ImageSource::Camera).await`.
    pub fn pick_image(&self) -> PickImage {
        PickImage { source: ImageSource::Gallery, multiple: false, video: false, options: ImageOptions::default() }
    }

    /// Several images at once (`pickMultiImage`).
    pub fn pick_multi_image(&self) -> PickImage {
        PickImage { source: ImageSource::Gallery, multiple: true, video: false, options: ImageOptions::default() }
    }

    /// A video from the gallery or the camera.
    pub fn pick_video(&self) -> PickImage {
        PickImage { source: ImageSource::Gallery, multiple: false, video: true, options: ImageOptions::default() }
    }

    /// Images or videos (`pickMedia`).
    pub fn pick_media(&self) -> PickImage {
        PickImage { source: ImageSource::Gallery, multiple: false, video: true, options: ImageOptions { media: true, ..ImageOptions::default() } }
    }
}

#[derive(Clone, Copy, Debug, Default)]
struct ImageOptions {
    max_width: Option<f32>,
    max_height: Option<f32>,
    image_quality: Option<u8>,
    camera: CameraDevice,
    media: bool,
}

/// A pending image pick. Configure it, then `.await` it.
#[must_use = "the picker opens only when the request is awaited"]
pub struct PickImage {
    source: ImageSource,
    multiple: bool,
    video: bool,
    options: ImageOptions,
}

impl PickImage {
    pub fn source(mut self, source: ImageSource) -> Self {
        self.source = source;
        self
    }

    /// Scales the image down so it is at most this wide.
    pub fn max_width(mut self, width: f32) -> Self {
        self.options.max_width = Some(width);
        self
    }

    pub fn max_height(mut self, height: f32) -> Self {
        self.options.max_height = Some(height);
        self
    }

    /// 0–100 JPEG quality; re-encodes the picked image.
    pub fn image_quality(mut self, quality: u8) -> Self {
        self.options.image_quality = Some(quality.min(100));
        self
    }

    pub fn preferred_camera_device(mut self, camera: CameraDevice) -> Self {
        self.options.camera = camera;
        self
    }

    fn request(&self) -> PickRequest {
        let file_type = if self.options.media {
            FileType::Media
        } else if self.video {
            FileType::Video
        } else {
            FileType::Image
        };
        PickRequest {
            title: None,
            extensions: file_type.extensions(&[]),
            type_label: file_type.label(),
            multiple: self.multiple,
            kind: match self.source {
                ImageSource::Gallery => PickKind::Files,
                ImageSource::Camera => PickKind::Capture { video: self.video, camera: self.options.camera },
            },
        }
    }

    /// Every picked file (use this after `pick_multi_image`).
    pub async fn all(self) -> PickResult<Vec<XFile>> {
        let files = platform::pick(self.request()).await?;
        let mut out = Vec::new();
        for file in files {
            out.push(process_image(file, self.options).await?);
        }
        Ok(out)
    }
}

impl IntoFuture for PickImage {
    /// `None` when the user cancelled.
    type Output = PickResult<Option<XFile>>;
    type IntoFuture = Pin<Box<dyn Future<Output = Self::Output>>>;

    fn into_future(self) -> Self::IntoFuture {
        Box::pin(async move { Ok(self.all().await?.into_iter().next()) })
    }
}

/// Applies `max_width` / `max_height` / `image_quality` by re-encoding the image.
async fn process_image(file: XFile, options: ImageOptions) -> PickResult<XFile> {
    let resize = options.max_width.is_some() || options.max_height.is_some() || options.image_quality.is_some();
    let is_image = file.mime_type.as_deref().is_some_and(|m| m.starts_with("image/"));
    if !resize || !is_image {
        return Ok(file);
    }
    let path = file.path.clone();
    let name = file.name.clone();
    compute(move || {
        let bytes = std::fs::read(&path).map_err(|e| PlatformException::new("read_failed", format!("{path}: {e}")))?;
        let image = crate::canvas::ImageData::decode_image(
            &bytes,
            options.max_width.map(|w| w as u32),
            options.max_height.map(|h| h as u32),
        )
        .map_err(|e| PlatformException::new("decode_failed", e))?;
        let quality = options.image_quality.unwrap_or(90).clamp(1, 100);
        let mut jpeg = Vec::new();
        image
            .write_with_encoder(image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, quality))
            .map_err(|e| PlatformException::new("encode_failed", e.to_string()))?;
        let stem = Path::new(&name).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "image".into());
        let out = cache_dir().join(format!("{stem}_scaled.jpg"));
        std::fs::create_dir_all(cache_dir()).ok();
        std::fs::write(&out, &jpeg).map_err(|e| PlatformException::new("write_failed", format!("{}: {e}", out.display())))?;
        Ok(XFile::new(out.to_string_lossy().into_owned()))
    })
    .await
}

/// Where picked and processed files are kept.
pub(crate) fn cache_dir() -> PathBuf {
    #[cfg(target_os = "android")]
    {
        platform::app_cache_dir()
    }
    #[cfg(not(target_os = "android"))]
    {
        std::env::temp_dir().join("crust_picker")
    }
}

// ---------------------------------------------------------------------------
// FilePicker
// ---------------------------------------------------------------------------

/// One file returned by [`FilePicker`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlatformFile {
    pub name: String,
    pub path: Option<String>,
    pub size: u64,
    pub extension: Option<String>,
    /// Filled in when the pick asked for `with_data`.
    pub bytes: Option<Vec<u8>>,
}

impl PlatformFile {
    fn from_file(file: &XFile) -> PlatformFile {
        let path = PathBuf::from(&file.path);
        PlatformFile {
            name: file.name.clone(),
            size: std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0),
            extension: path.extension().map(|e| e.to_string_lossy().into_owned()),
            path: Some(file.path.clone()),
            bytes: None,
        }
    }

    /// The file as an [`XFile`], for `Image::file(...)` and friends.
    pub fn as_xfile(&self) -> Option<XFile> {
        self.path.as_ref().map(XFile::new)
    }
}

/// What a file pick returned.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FilePickerResult {
    pub files: Vec<PlatformFile>,
}

impl FilePickerResult {
    /// The first file (Dart's `result.files.single`).
    pub fn single(&self) -> Option<&PlatformFile> {
        self.files.first()
    }

    /// Paths of every picked file.
    pub fn paths(&self) -> Vec<String> {
        self.files.iter().filter_map(|f| f.path.clone()).collect()
    }

    pub fn is_empty(&self) -> bool {
        self.files.is_empty()
    }
}

/// Picks documents, like the `file_picker` package: `FilePicker::platform().pick_files()`.
#[derive(Clone, Copy, Debug, Default)]
pub struct FilePicker;

impl FilePicker {
    /// `FilePicker.platform` in Dart.
    pub const PLATFORM: FilePicker = FilePicker;

    pub fn platform() -> FilePicker {
        FilePicker
    }

    pub fn pick_files(&self) -> PickFiles {
        PickFiles {
            file_type: FileType::Any,
            allowed_extensions: Vec::new(),
            allow_multiple: false,
            with_data: false,
            dialog_title: None,
        }
    }

    /// Asks where to save `bytes` and writes them there (`saveFile`).
    pub fn save_file(&self, file_name: impl Into<String>) -> SaveFile {
        SaveFile { file_name: file_name.into(), bytes: None, dialog_title: None, allowed_extensions: Vec::new() }
    }

    /// Asks for a folder (`getDirectoryPath`).
    pub fn get_directory_path(&self) -> PickDirectory {
        PickDirectory { dialog_title: None }
    }

    /// Deletes files this app copied into its cache while picking.
    pub fn clear_temporary_files(&self) -> bool {
        std::fs::remove_dir_all(cache_dir()).is_ok()
    }
}

/// A pending file pick.
#[must_use = "the picker opens only when the request is awaited"]
pub struct PickFiles {
    file_type: FileType,
    allowed_extensions: Vec<String>,
    allow_multiple: bool,
    with_data: bool,
    dialog_title: Option<String>,
}

impl PickFiles {
    /// `type:` in Dart (`type` is a Rust keyword, so the method is `r#type`).
    pub fn r#type(mut self, file_type: FileType) -> Self {
        self.file_type = file_type;
        self
    }

    /// Same as [`PickFiles::r#type`], for plain Rust code.
    pub fn file_type(self, file_type: FileType) -> Self {
        self.r#type(file_type)
    }

    /// Extensions for `FileType::Custom`, e.g. `["pdf", "docx"]`.
    pub fn allowed_extensions(mut self, extensions: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.allowed_extensions = extensions.into_iter().map(Into::into).collect();
        self.file_type = FileType::Custom;
        self
    }

    pub fn allow_multiple(mut self, multiple: bool) -> Self {
        self.allow_multiple = multiple;
        self
    }

    /// Also read each file's bytes.
    pub fn with_data(mut self, with_data: bool) -> Self {
        self.with_data = with_data;
        self
    }

    pub fn dialog_title(mut self, title: impl Into<String>) -> Self {
        self.dialog_title = Some(title.into());
        self
    }
}

impl IntoFuture for PickFiles {
    /// `None` when the user cancelled.
    type Output = PickResult<Option<FilePickerResult>>;
    type IntoFuture = Pin<Box<dyn Future<Output = Self::Output>>>;

    fn into_future(self) -> Self::IntoFuture {
        Box::pin(async move {
            let request = PickRequest {
                title: self.dialog_title.clone(),
                extensions: self.file_type.extensions(&self.allowed_extensions),
                type_label: self.file_type.label(),
                multiple: self.allow_multiple,
                kind: PickKind::Files,
            };
            let picked = platform::pick(request).await?;
            if picked.is_empty() {
                return Ok(None);
            }
            let mut files: Vec<PlatformFile> = picked.iter().map(PlatformFile::from_file).collect();
            if self.with_data {
                for (file, picked) in files.iter_mut().zip(&picked) {
                    file.bytes = Some(picked.read_as_bytes().await?);
                }
            }
            Ok(Some(FilePickerResult { files }))
        })
    }
}

/// A pending "save as" dialog.
#[must_use = "the dialog opens only when the request is awaited"]
pub struct SaveFile {
    file_name: String,
    bytes: Option<Vec<u8>>,
    dialog_title: Option<String>,
    allowed_extensions: Vec<String>,
}

impl SaveFile {
    /// The contents to write once a location is chosen.
    pub fn bytes(mut self, bytes: impl Into<Vec<u8>>) -> Self {
        self.bytes = Some(bytes.into());
        self
    }

    pub fn dialog_title(mut self, title: impl Into<String>) -> Self {
        self.dialog_title = Some(title.into());
        self
    }

    pub fn allowed_extensions(mut self, extensions: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.allowed_extensions = extensions.into_iter().map(Into::into).collect();
        self
    }
}

impl IntoFuture for SaveFile {
    /// The path written to, or `None` if the user cancelled.
    type Output = PickResult<Option<String>>;
    type IntoFuture = Pin<Box<dyn Future<Output = Self::Output>>>;

    fn into_future(self) -> Self::IntoFuture {
        Box::pin(async move {
            let extensions = if self.allowed_extensions.is_empty() {
                Path::new(&self.file_name).extension().map(|e| vec![e.to_string_lossy().into_owned()]).unwrap_or_default()
            } else {
                self.allowed_extensions.clone()
            };
            let request = PickRequest {
                title: self.dialog_title.clone(),
                extensions,
                type_label: "Files",
                multiple: false,
                kind: PickKind::Save { file_name: self.file_name.clone(), bytes: self.bytes.clone() },
            };
            Ok(platform::pick(request).await?.into_iter().next().map(|f| f.path))
        })
    }
}

/// A pending folder pick.
#[must_use = "the dialog opens only when the request is awaited"]
pub struct PickDirectory {
    dialog_title: Option<String>,
}

impl PickDirectory {
    pub fn dialog_title(mut self, title: impl Into<String>) -> Self {
        self.dialog_title = Some(title.into());
        self
    }
}

impl IntoFuture for PickDirectory {
    type Output = PickResult<Option<String>>;
    type IntoFuture = Pin<Box<dyn Future<Output = Self::Output>>>;

    fn into_future(self) -> Self::IntoFuture {
        Box::pin(async move {
            let request = PickRequest {
                title: self.dialog_title.clone(),
                extensions: Vec::new(),
                type_label: "Folders",
                multiple: false,
                kind: PickKind::Directory,
            };
            Ok(platform::pick(request).await?.into_iter().next().map(|f| f.path))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_types_map_to_extensions() {
        assert!(FileType::Image.extensions(&[]).contains(&"png".to_string()));
        assert_eq!(FileType::Any.extensions(&[]), Vec::<String>::new());
        assert_eq!(FileType::Custom.extensions(&["pdf".into()]), vec!["pdf".to_string()]);
    }

    #[test]
    fn xfile_derives_name_and_mime() {
        let file = XFile::new("/tmp/photo.JPG");
        assert_eq!(file.name, "photo.JPG");
        assert_eq!(file.mime_type.as_deref(), Some("image/jpeg"));
    }

    #[test]
    fn platform_file_reports_missing_paths() {
        let file = PlatformFile { name: "a.txt".into(), path: None, size: 0, extension: None, bytes: None };
        assert!(file.as_xfile().is_none());
    }
}
