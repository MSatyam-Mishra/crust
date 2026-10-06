//! `multipart/form-data` bodies: `FormData` and `MultipartFile`, like Http's.

use std::cell::RefCell;
use std::collections::HashMap;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use serde_json::Value;

use super::options::json_to_string;

/// The contents of a [`MultipartFile`].
#[derive(Clone, Debug)]
pub(crate) enum FileSource {
    Path(PathBuf),
    Bytes(Vec<u8>),
}

/// A file field in [`FormData`]: `MultipartFile::from_file("a.png").filename("a.png")`.
#[derive(Clone, Debug)]
pub struct MultipartFile {
    pub(crate) source: FileSource,
    pub filename: Option<String>,
    pub content_type: Option<String>,
}

impl MultipartFile {
    /// A file read from disk when the request is sent.
    pub fn from_file(path: impl AsRef<Path>) -> Self {
        let path = path.as_ref().to_path_buf();
        let filename = path.file_name().map(|n| n.to_string_lossy().into_owned());
        MultipartFile { source: FileSource::Path(path), filename, content_type: None }
    }

    pub fn from_bytes(bytes: impl Into<Vec<u8>>) -> Self {
        MultipartFile { source: FileSource::Bytes(bytes.into()), filename: None, content_type: None }
    }

    pub fn from_string(text: impl Into<String>) -> Self {
        MultipartFile {
            source: FileSource::Bytes(text.into().into_bytes()),
            filename: None,
            content_type: Some("text/plain; charset=utf-8".into()),
        }
    }

    pub fn filename(mut self, name: impl Into<String>) -> Self {
        self.filename = Some(name.into());
        self
    }

    pub fn content_type(mut self, content_type: impl Into<String>) -> Self {
        self.content_type = Some(content_type.into());
        self
    }

    fn resolved_content_type(&self) -> String {
        if let Some(ct) = &self.content_type {
            return ct.clone();
        }
        self.filename
            .as_deref()
            .and_then(|n| Path::new(n).extension())
            .map(|e| mime_for_extension(&e.to_string_lossy()).to_string())
            .unwrap_or_else(|| "application/octet-stream".into())
    }

    pub(crate) fn read(&self) -> io::Result<Vec<u8>> {
        match &self.source {
            FileSource::Path(p) => std::fs::read(p),
            FileSource::Bytes(b) => Ok(b.clone()),
        }
    }
}

/// Dart's `await MultipartFile.fromFile(...)`: creating a file part is instant,
/// so awaiting it just yields the part.
impl std::future::IntoFuture for MultipartFile {
    type Output = MultipartFile;
    type IntoFuture = std::future::Ready<MultipartFile>;
    fn into_future(self) -> Self::IntoFuture {
        std::future::ready(self)
    }
}

// A `MultipartFile` placed inside a Dart map literal (`FormData.fromMap({"file": ...})`)
// is serialized as a placeholder string and swapped back in by `FormData::from_map`.
thread_local! {
    static PENDING_FILES: RefCell<HashMap<u64, MultipartFile>> = RefCell::new(HashMap::new());
}
static NEXT_FILE: AtomicU64 = AtomicU64::new(1);
const FILE_MARKER: &str = "\u{0}crust-multipart-file:";

impl serde::Serialize for MultipartFile {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let id = NEXT_FILE.fetch_add(1, Ordering::Relaxed);
        PENDING_FILES.with(|f| f.borrow_mut().insert(id, self.clone()));
        serializer.serialize_str(&format!("{FILE_MARKER}{id}"))
    }
}

fn take_marked_file(s: &str) -> Option<MultipartFile> {
    let id: u64 = s.strip_prefix(FILE_MARKER)?.parse().ok()?;
    PENDING_FILES.with(|f| f.borrow_mut().remove(&id))
}

/// A `multipart/form-data` body with text fields and files.
#[derive(Clone, Debug)]
pub struct FormData {
    pub fields: Vec<(String, String)>,
    pub files: Vec<(String, MultipartFile)>,
    boundary: String,
}

impl Default for FormData {
    fn default() -> Self {
        Self::new()
    }
}

impl FormData {
    pub fn new() -> Self {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or_default();
        let n = NEXT_FILE.fetch_add(1, Ordering::Relaxed);
        FormData { fields: Vec::new(), files: Vec::new(), boundary: format!("--crust-boundary-{nanos:x}{n:x}") }
    }

    /// Builds form data from a JSON object; lists repeat the key and
    /// `MultipartFile` values become file parts (Http's `FormData.fromMap`).
    pub fn from_map(map: Value) -> Self {
        let mut form = FormData::new();
        let Value::Object(entries) = map else { return form };
        for (key, value) in entries {
            let items = match value {
                Value::Array(items) => items,
                other => vec![other],
            };
            for item in items {
                match item.as_str().and_then(take_marked_file) {
                    Some(file) => form.files.push((key.clone(), file)),
                    None => form.fields.push((key.clone(), json_to_string(&item))),
                }
            }
        }
        form
    }

    pub fn field(mut self, name: impl Into<String>, value: impl ToString) -> Self {
        self.fields.push((name.into(), value.to_string()));
        self
    }

    pub fn file(mut self, name: impl Into<String>, file: MultipartFile) -> Self {
        self.files.push((name.into(), file));
        self
    }

    pub fn boundary(&self) -> &str {
        &self.boundary
    }

    /// Encodes the body (reads file parts from disk).
    pub(crate) fn encode(&self) -> io::Result<Vec<u8>> {
        let mut out = Vec::new();
        let quote = |s: &str| s.replace('"', "%22").replace(['\r', '\n'], " ");
        for (name, value) in &self.fields {
            out.extend(format!("--{}\r\ncontent-disposition: form-data; name=\"{}\"\r\n\r\n", self.boundary, quote(name)).bytes());
            out.extend(value.as_bytes());
            out.extend(b"\r\n");
        }
        for (name, file) in &self.files {
            let filename = file.filename.clone().unwrap_or_else(|| "file".into());
            out.extend(
                format!(
                    "--{}\r\ncontent-disposition: form-data; name=\"{}\"; filename=\"{}\"\r\ncontent-type: {}\r\n\r\n",
                    self.boundary,
                    quote(name),
                    quote(&filename),
                    file.resolved_content_type()
                )
                .bytes(),
            );
            out.extend(file.read()?);
            out.extend(b"\r\n");
        }
        out.extend(format!("--{}--\r\n", self.boundary).bytes());
        Ok(out)
    }
}

/// A MIME type for common file extensions.
pub fn mime_for_extension(ext: &str) -> &'static str {
    match ext.to_ascii_lowercase().as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "bmp" => "image/bmp",
        "heic" => "image/heic",
        "svg" => "image/svg+xml",
        "mp4" => "video/mp4",
        "mov" => "video/quicktime",
        "webm" => "video/webm",
        "mp3" => "audio/mpeg",
        "wav" => "audio/wav",
        "ogg" => "audio/ogg",
        "m4a" => "audio/mp4",
        "pdf" => "application/pdf",
        "json" => "application/json",
        "txt" => "text/plain",
        "csv" => "text/csv",
        "html" | "htm" => "text/html",
        "xml" => "application/xml",
        "zip" => "application/zip",
        "doc" => "application/msword",
        "docx" => "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
        "xls" => "application/vnd.ms-excel",
        "xlsx" => "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        _ => "application/octet-stream",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn from_map_extracts_files_and_lists() {
        let map = serde_json::json!({
            "name": "crust",
            "tags": ["a", 2],
            "avatar": MultipartFile::from_bytes(b"PNG".to_vec()).filename("a.png"),
        });
        let form = FormData::from_map(map);
        assert_eq!(form.fields, vec![("name".to_string(), "crust".to_string()), ("tags".into(), "a".into()), ("tags".into(), "2".into())]);
        assert_eq!(form.files.len(), 1);
        let body = String::from_utf8(form.encode().unwrap()).unwrap();
        assert!(body.contains("name=\"avatar\"; filename=\"a.png\"\r\ncontent-type: image/png\r\n\r\nPNG\r\n"));
        assert!(body.ends_with(&format!("--{}--\r\n", form.boundary())));
    }
}
