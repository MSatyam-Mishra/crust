//! Images: assets, files, memory and the network, with a shared decoded cache.
//!
//! ```ignore
//! Image::network("https://example.com/cat.png").width(120.0).fit(BoxFit::Cover)
//! Image::asset("assets/logo.png")
//! Image::file(picked.path)
//! ```
//!
//! Network and file images load on a background thread; the widget rebuilds when
//! the image arrives. Use `.loading_builder(...)` and `.error_builder(...)` to
//! show a spinner or a fallback, exactly like Flutter's `Image`.

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, VecDeque};
use std::path::PathBuf;
use std::rc::Rc;

use crate::assets::RootBundle;
use crate::canvas::{Canvas, ImageData};
use crate::framework::{mark_needs_build, BuildContext, IntoWidget, RenderObjectWidget, StatelessWidget, Widget};
use crate::geometry::{Alignment, BoxConstraints, Offset, Rect, Size};
use crate::render::{HitTestResult, RenderObject};
use crate::runtime::{progress_channel, ProgressEvent};
use crate::widgets::basic::SizedBox;

/// How an image is inscribed into its box, like Flutter's `BoxFit`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BoxFit {
    /// Stretch to fill the box, ignoring the aspect ratio.
    Fill,
    /// As large as possible while fitting inside the box.
    #[default]
    Contain,
    /// As small as possible while covering the box (cropped).
    Cover,
    /// Match the box's width; the height may overflow.
    FitWidth,
    /// Match the box's height; the width may overflow.
    FitHeight,
    /// Draw at its natural size.
    None,
    /// Like `None`, but scaled down if it doesn't fit.
    ScaleDown,
}

/// The rectangle an image of `natural` size occupies inside `bounds`.
pub fn fit_rect(fit: BoxFit, alignment: Alignment, natural: Size, bounds: Rect) -> Rect {
    if natural.width <= 0.0 || natural.height <= 0.0 {
        return bounds;
    }
    let sx = bounds.width / natural.width;
    let sy = bounds.height / natural.height;
    let size = match fit {
        BoxFit::Fill => Size::new(bounds.width, bounds.height),
        BoxFit::Contain => scaled(natural, sx.min(sy)),
        BoxFit::Cover => scaled(natural, sx.max(sy)),
        BoxFit::FitWidth => scaled(natural, sx),
        BoxFit::FitHeight => scaled(natural, sy),
        BoxFit::None => natural,
        BoxFit::ScaleDown => scaled(natural, sx.min(sy).min(1.0)),
    };
    Rect::from_offset_size(bounds.top_left() + alignment.inscribe(Size::new(bounds.width, bounds.height), size), size)
}

fn scaled(size: Size, scale: f32) -> Size {
    Size::new(size.width * scale, size.height * scale)
}

// ---------------------------------------------------------------------------
// Image providers
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
enum Source {
    Asset(String),
    File(PathBuf),
    Network { url: String, headers: Vec<(String, String)> },
    Memory(Rc<Vec<u8>>, u64),
}

/// Where an image comes from, like Flutter's `ImageProvider`. Build one with
/// [`AssetImage`], [`NetworkImage`], [`FileImage`] or [`MemoryImage`].
#[derive(Clone, Debug)]
pub struct ImageProvider {
    source: Source,
    cache_width: Option<u32>,
    cache_height: Option<u32>,
}

impl PartialEq for ImageProvider {
    fn eq(&self, other: &Self) -> bool {
        self.key() == other.key()
    }
}

impl ImageProvider {
    fn new(source: Source) -> ImageProvider {
        ImageProvider { source, cache_width: None, cache_height: None }
    }

    /// Extra HTTP headers (network images only).
    pub fn headers(mut self, headers: impl crate::http::IntoPairs) -> Self {
        if let Source::Network { headers: h, .. } = &mut self.source {
            *h = headers.into_pairs();
        }
        self
    }

    /// Decode the image at most this wide, to save memory (Flutter's `cacheWidth`).
    pub fn cache_width(mut self, width: u32) -> Self {
        self.cache_width = Some(width);
        self
    }

    pub fn cache_height(mut self, height: u32) -> Self {
        self.cache_height = Some(height);
        self
    }

    /// The cache key: the source plus the decode size.
    pub fn key(&self) -> String {
        let source = match &self.source {
            Source::Asset(p) => format!("asset:{p}"),
            Source::File(p) => format!("file:{}", p.display()),
            Source::Network { url, .. } => format!("network:{url}"),
            Source::Memory(_, hash) => format!("memory:{hash:x}"),
        };
        match (self.cache_width, self.cache_height) {
            (None, None) => source,
            (w, h) => format!("{source}@{}x{}", w.unwrap_or(0), h.unwrap_or(0)),
        }
    }

    /// Starts loading if needed and reports what is available now.
    pub fn resolve(&self) -> ImageStatus {
        let key = self.key();
        if let Some(status) = cache_status(&key) {
            return status;
        }
        let (max_w, max_h) = (self.cache_width, self.cache_height);
        match self.source.clone() {
            // Assets and memory decode straight away: they are already local and cached.
            Source::Asset(path) => {
                let result = RootBundle::load(&path)
                    .map_err(|e| format!("{path}: {e}"))
                    .and_then(|bytes| ImageData::decode_sized(&bytes, max_w, max_h).map_err(|e| format!("{path}: {e}")));
                store(&key, result)
            }
            Source::Memory(bytes, _) => store(&key, ImageData::decode_sized(&bytes, max_w, max_h)),
            Source::File(path) => {
                load_in_background(key, move |_| {
                    std::fs::read(&path)
                        .map_err(|e| format!("{}: {e}", path.display()))
                        .and_then(|bytes| ImageData::decode_sized(&bytes, max_w, max_h).map_err(|e| format!("{}: {e}", path.display())))
                })
            }
            Source::Network { url, headers } => load_in_background(key, move |progress| {
                crate::http::transport::fetch_bytes(&url, &headers, progress)
                    .and_then(|bytes| ImageData::decode_sized(&bytes, max_w, max_h))
                    .map_err(|e| format!("{url}: {e}"))
            }),
        }
    }

    /// Removes this image from the cache, so it is loaded again next time.
    pub fn evict(&self) {
        let key = self.key();
        CACHE.with(|c| c.borrow_mut().remove(&key));
    }
}

/// `AssetImage("assets/logo.png")`: an image declared under `crust: assets:`.
#[allow(non_snake_case)]
pub fn AssetImage(path: impl Into<String>) -> ImageProvider {
    ImageProvider::new(Source::Asset(path.into()))
}

/// `NetworkImage("https://.../a.png")`: downloaded once, then cached.
#[allow(non_snake_case)]
pub fn NetworkImage(url: impl Into<String>) -> ImageProvider {
    ImageProvider::new(Source::Network { url: url.into(), headers: Vec::new() })
}

/// `FileImage("/path/to/photo.jpg")`: a file on the device.
#[allow(non_snake_case)]
pub fn FileImage(path: impl Into<PathBuf>) -> ImageProvider {
    ImageProvider::new(Source::File(path.into()))
}

/// `MemoryImage(bytes)`: encoded image bytes you already have.
#[allow(non_snake_case)]
pub fn MemoryImage(bytes: impl Into<Vec<u8>>) -> ImageProvider {
    let bytes = bytes.into();
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    for b in bytes.iter().take(4096).chain(bytes.len().to_le_bytes().iter()) {
        hash = (hash ^ *b as u64).wrapping_mul(0x100_0000_01b3);
    }
    ImageProvider::new(Source::Memory(Rc::new(bytes), hash))
}

/// Progress of a loading image, like Flutter's `ImageChunkEvent`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ImageChunkEvent {
    pub cumulative_bytes_loaded: i64,
    /// `None` when the server didn't send a content length.
    pub expected_total_bytes: Option<i64>,
}

impl ImageChunkEvent {
    /// 0.0..=1.0 when the total size is known.
    pub fn progress(&self) -> Option<f32> {
        let total = self.expected_total_bytes?;
        (total > 0).then(|| (self.cumulative_bytes_loaded as f32 / total as f32).clamp(0.0, 1.0))
    }
}

/// What [`ImageProvider::resolve`] found.
#[derive(Clone, Debug)]
pub enum ImageStatus {
    Loading(ImageChunkEvent),
    Ready(Rc<ImageData>),
    Failed(Rc<str>),
}

// ---------------------------------------------------------------------------
// Decoded image cache
// ---------------------------------------------------------------------------

enum Entry {
    Loading(Rc<Cell<ImageChunkEvent>>),
    Ready(Rc<ImageData>, usize),
    Failed(Rc<str>),
}

#[derive(Default)]
struct CacheState {
    entries: HashMap<String, Entry>,
    order: VecDeque<String>,
    bytes: usize,
}

impl CacheState {
    fn remove(&mut self, key: &str) {
        if let Some(Entry::Ready(_, size)) = self.entries.remove(key) {
            self.bytes -= size;
        }
        self.order.retain(|k| k != key);
    }

    fn insert(&mut self, key: &str, entry: Entry) {
        self.remove(key);
        if let Entry::Ready(_, size) = &entry {
            self.bytes += size;
        }
        self.entries.insert(key.to_string(), entry);
        self.order.push_back(key.to_string());
        while self.bytes > MAX_CACHE_BYTES || self.order.len() > MAX_CACHE_ENTRIES {
            let Some(oldest) = self.order.front().cloned() else { break };
            // Never evict an image that is still loading.
            if matches!(self.entries.get(&oldest), Some(Entry::Loading(_))) {
                break;
            }
            self.remove(&oldest);
        }
    }
}

/// Roughly 100 MB of decoded pixels, like Flutter's default image cache.
const MAX_CACHE_BYTES: usize = 100 << 20;
const MAX_CACHE_ENTRIES: usize = 1000;

thread_local! {
    static CACHE: RefCell<CacheState> = RefCell::new(CacheState::default());
}

fn cache_status(key: &str) -> Option<ImageStatus> {
    CACHE.with(|c| {
        c.borrow().entries.get(key).map(|e| match e {
            Entry::Loading(p) => ImageStatus::Loading(p.get()),
            Entry::Ready(img, _) => ImageStatus::Ready(img.clone()),
            Entry::Failed(e) => ImageStatus::Failed(e.clone()),
        })
    })
}

fn store(key: &str, result: Result<ImageData, String>) -> ImageStatus {
    let (entry, status) = match result {
        Ok(image) => {
            let (w, h) = image.dimensions();
            let image = Rc::new(image);
            (Entry::Ready(image.clone(), w as usize * h as usize * 4), ImageStatus::Ready(image))
        }
        Err(e) => {
            let e: Rc<str> = Rc::from(e.as_str());
            (Entry::Failed(e.clone()), ImageStatus::Failed(e))
        }
    };
    CACHE.with(|c| c.borrow_mut().insert(key, entry));
    status
}

/// Loads and decodes on a worker thread; rebuilds the UI as progress arrives.
fn load_in_background(
    key: String,
    work: impl FnOnce(&mut dyn FnMut(i64, i64)) -> Result<ImageData, String> + Send + 'static,
) -> ImageStatus {
    let progress = Rc::new(Cell::new(ImageChunkEvent::default()));
    CACHE.with(|c| c.borrow_mut().insert(&key, Entry::Loading(progress.clone())));

    let (tx, mut rx) = progress_channel::<(i64, i64), Result<ImageData, String>>();
    std::thread::Builder::new()
        .name("crust-image".into())
        .spawn(move || {
            let mut report = |loaded: i64, total: i64| tx.progress((loaded, total));
            let result = work(&mut report);
            tx.finish(result);
        })
        .expect("crust: failed to start the image loading thread");

    crate::runtime::spawn(async move {
        let mut last_rebuild = std::time::Instant::now();
        loop {
            match rx.next().await {
                ProgressEvent::Progress(events) => {
                    if let Some(&(loaded, total)) = events.last() {
                        progress.set(ImageChunkEvent {
                            cumulative_bytes_loaded: loaded,
                            expected_total_bytes: (total >= 0).then_some(total),
                        });
                        // Rebuild at most ~10 times a second while downloading.
                        if last_rebuild.elapsed() > std::time::Duration::from_millis(100) {
                            last_rebuild = std::time::Instant::now();
                            mark_needs_build();
                        }
                    }
                }
                ProgressEvent::Done(result) => {
                    let result = result.unwrap_or_else(|| Err("the image loading thread stopped".to_string()));
                    if let Err(e) = &result {
                        eprintln!("crust: {e}");
                    }
                    store(&key, result);
                    mark_needs_build();
                    return;
                }
            }
        }
    });
    ImageStatus::Loading(ImageChunkEvent::default())
}

/// The decoded-image cache (Flutter's `PaintingBinding.instance.imageCache`).
pub struct ImageCache;

impl ImageCache {
    /// Drops every cached image.
    pub fn clear() {
        CACHE.with(|c| *c.borrow_mut() = CacheState::default());
    }

    /// Bytes of decoded images currently held.
    pub fn current_size_bytes() -> usize {
        CACHE.with(|c| c.borrow().bytes)
    }

    pub fn live_image_count() -> usize {
        CACHE.with(|c| c.borrow().entries.len())
    }
}

// ---------------------------------------------------------------------------
// Image widget
// ---------------------------------------------------------------------------

type LoadingBuilder = Rc<dyn Fn(&mut BuildContext, Widget, Option<ImageChunkEvent>) -> Widget>;
type ErrorBuilder = Rc<dyn Fn(&mut BuildContext, String, Option<String>) -> Widget>;

/// Displays an image from an asset, a file, memory or the network.
pub struct Image {
    provider: ImageProvider,
    width: Option<f32>,
    height: Option<f32>,
    fit: BoxFit,
    alignment: Alignment,
    loading_builder: Option<LoadingBuilder>,
    error_builder: Option<ErrorBuilder>,
}

impl Image {
    pub fn new(provider: ImageProvider) -> Self {
        Image {
            provider,
            width: None,
            height: None,
            fit: BoxFit::Contain,
            alignment: Alignment::CENTER,
            loading_builder: None,
            error_builder: None,
        }
    }

    /// An image declared under `crust: assets:` in pubspec.yaml.
    pub fn asset(path: impl Into<String>) -> Self {
        Self::new(AssetImage(path))
    }

    /// Downloads and caches an image (`Image.network` in Flutter).
    pub fn network(url: impl Into<String>) -> Self {
        Self::new(NetworkImage(url))
    }

    /// An image file on the device, e.g. one returned by the image picker.
    pub fn file(path: impl Into<PathBuf>) -> Self {
        Self::new(FileImage(path))
    }

    /// Encoded image bytes (PNG, JPEG, GIF, WebP, BMP).
    pub fn memory(bytes: impl Into<Vec<u8>>) -> Self {
        Self::new(MemoryImage(bytes))
    }

    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }

    pub fn height(mut self, height: f32) -> Self {
        self.height = Some(height);
        self
    }

    pub fn fit(mut self, fit: BoxFit) -> Self {
        self.fit = fit;
        self
    }

    pub fn alignment(mut self, alignment: Alignment) -> Self {
        self.alignment = alignment;
        self
    }

    /// Extra HTTP headers for network images.
    pub fn headers(mut self, headers: impl crate::http::IntoPairs) -> Self {
        self.provider = self.provider.headers(headers);
        self
    }

    /// Decode at most this wide (saves memory for large photos).
    pub fn cache_width(mut self, width: u32) -> Self {
        self.provider = self.provider.cache_width(width);
        self
    }

    pub fn cache_height(mut self, height: u32) -> Self {
        self.provider = self.provider.cache_height(height);
        self
    }

    /// Shown while loading; called with the image widget and the progress so far
    /// (`None` once loaded), like Flutter's `loadingBuilder`.
    pub fn loading_builder<F, W, M>(mut self, builder: F) -> Self
    where
        F: Fn(&mut BuildContext, Widget, Option<ImageChunkEvent>) -> W + 'static,
        W: IntoWidget<M>,
    {
        self.loading_builder = Some(Rc::new(move |cx, child, progress| builder(cx, child, progress).into_widget()));
        self
    }

    /// Shown when loading fails, like Flutter's `errorBuilder`.
    pub fn error_builder<F, W, M>(mut self, builder: F) -> Self
    where
        F: Fn(&mut BuildContext, String, Option<String>) -> W + 'static,
        W: IntoWidget<M>,
    {
        self.error_builder = Some(Rc::new(move |cx, error, stack| builder(cx, error, stack).into_widget()));
        self
    }

    fn placeholder(&self) -> Widget {
        SizedBox::new().width(self.width.unwrap_or(0.0)).height(self.height.unwrap_or(0.0)).into_widget()
    }
}

impl StatelessWidget for Image {
    fn build(&self, context: &mut BuildContext) -> Widget {
        match self.provider.resolve() {
            ImageStatus::Ready(image) => {
                let child = RawImage {
                    image: Some(image),
                    width: self.width,
                    height: self.height,
                    fit: self.fit,
                    alignment: self.alignment,
                }
                .into_widget();
                match &self.loading_builder {
                    Some(b) => b(context, child, None),
                    None => child,
                }
            }
            ImageStatus::Loading(progress) => match &self.loading_builder {
                Some(b) => b(context, self.placeholder(), Some(progress)),
                None => self.placeholder(),
            },
            ImageStatus::Failed(error) => match &self.error_builder {
                Some(b) => b(context, error.to_string(), None),
                None => self.placeholder(),
            },
        }
    }
}

/// Paints an already-decoded image (Flutter's `RawImage`).
pub struct RawImage {
    pub image: Option<Rc<ImageData>>,
    pub width: Option<f32>,
    pub height: Option<f32>,
    pub fit: BoxFit,
    pub alignment: Alignment,
}

impl RawImage {
    pub fn new(image: Rc<ImageData>) -> Self {
        RawImage { image: Some(image), width: None, height: None, fit: BoxFit::Contain, alignment: Alignment::CENTER }
    }

    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }

    pub fn height(mut self, height: f32) -> Self {
        self.height = Some(height);
        self
    }

    pub fn fit(mut self, fit: BoxFit) -> Self {
        self.fit = fit;
        self
    }
}

impl RenderObjectWidget for RawImage {
    fn create_render_object(&self, _cx: &mut BuildContext) -> Box<dyn RenderObject> {
        Box::new(RenderImage {
            image: self.image.clone(),
            width: self.width,
            height: self.height,
            fit: self.fit,
            alignment: self.alignment,
            size: Size::ZERO,
        })
    }
}

struct RenderImage {
    image: Option<Rc<ImageData>>,
    width: Option<f32>,
    height: Option<f32>,
    fit: BoxFit,
    alignment: Alignment,
    size: Size,
}

impl RenderObject for RenderImage {
    fn layout(&mut self, c: BoxConstraints) -> Size {
        let c = c.tighten(self.width, self.height);
        let natural = self.image.as_ref().map(|i| i.size()).unwrap_or(Size::ZERO);
        if natural.width == 0.0 || natural.height == 0.0 {
            self.size = c.smallest();
            return self.size;
        }
        // Scale down to fit the constraints, preserving the aspect ratio.
        let scale = (c.max_width / natural.width).min(c.max_height / natural.height).min(1.0);
        self.size = c.constrain(scaled(natural, scale));
        self.size
    }

    fn size(&self) -> Size {
        self.size
    }

    fn paint(&self, canvas: &mut Canvas, offset: Offset) {
        let Some(image) = &self.image else { return };
        let bounds = Rect::from_offset_size(offset, self.size);
        canvas.push_clip(bounds);
        canvas.draw_image(image, fit_rect(self.fit, self.alignment, image.size(), bounds));
        canvas.pop_clip();
    }

    fn hit_test(&self, position: Offset, _result: &mut HitTestResult) -> bool {
        self.size.contains(position)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fit_rect_matches_flutter() {
        let bounds = Rect::from_ltwh(0.0, 0.0, 100.0, 50.0);
        let natural = Size::new(200.0, 200.0);
        let contain = fit_rect(BoxFit::Contain, Alignment::CENTER, natural, bounds);
        assert_eq!((contain.width, contain.height), (50.0, 50.0));
        assert_eq!(contain.left, 25.0);
        let cover = fit_rect(BoxFit::Cover, Alignment::CENTER, natural, bounds);
        assert_eq!((cover.width, cover.height), (100.0, 100.0));
        assert_eq!(fit_rect(BoxFit::Fill, Alignment::CENTER, natural, bounds).height, 50.0);
        assert_eq!(fit_rect(BoxFit::FitWidth, Alignment::CENTER, natural, bounds).height, 100.0);
        assert_eq!(fit_rect(BoxFit::FitHeight, Alignment::CENTER, natural, bounds).width, 50.0);
        assert_eq!(fit_rect(BoxFit::None, Alignment::CENTER, natural, bounds).width, 200.0);
        assert_eq!(fit_rect(BoxFit::ScaleDown, Alignment::CENTER, Size::new(20.0, 20.0), bounds).width, 20.0);
    }

    #[test]
    fn providers_have_distinct_keys() {
        assert_eq!(AssetImage("a.png").key(), "asset:a.png");
        assert_ne!(NetworkImage("http://a/1.png").key(), NetworkImage("http://a/2.png").key());
        assert_eq!(NetworkImage("http://a/1.png").cache_width(100).key(), "network:http://a/1.png@100x0");
        assert_ne!(MemoryImage(vec![1, 2, 3]).key(), MemoryImage(vec![3, 2, 1]).key());
        assert_eq!(MemoryImage(vec![1, 2, 3]), MemoryImage(vec![1, 2, 3]));
    }

    #[test]
    fn memory_images_decode_and_cache() {
        ImageCache::clear();
        let png = {
            let mut pixmap = tiny_skia::Pixmap::new(4, 4).unwrap();
            pixmap.fill(tiny_skia::Color::from_rgba8(255, 0, 0, 255));
            pixmap.encode_png().unwrap()
        };
        let provider = MemoryImage(png);
        let ImageStatus::Ready(image) = provider.resolve() else { panic!("not decoded") };
        assert_eq!(image.dimensions(), (4, 4));
        assert_eq!(ImageCache::live_image_count(), 1);
        assert_eq!(ImageCache::current_size_bytes(), 4 * 4 * 4);
        // The second resolve comes from the cache.
        let ImageStatus::Ready(again) = provider.resolve() else { panic!() };
        assert!(Rc::ptr_eq(&image, &again));
        provider.evict();
        assert_eq!(ImageCache::live_image_count(), 0);
    }

    #[test]
    fn missing_assets_fail_with_a_message() {
        ImageCache::clear();
        let ImageStatus::Failed(e) = AssetImage("nope/missing.png").resolve() else { panic!("expected failure") };
        assert!(e.contains("missing.png"), "{e}");
    }
}
