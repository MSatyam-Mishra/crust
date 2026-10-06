//! HTTP, with the shape a Flutter app expects: a client you configure once,
//! requests built by chaining, and interceptors in between.
//!
//! ```ignore
//! use crust::http::*;
//!
//! let http = Http::with_options(
//!     BaseOptions::new()
//!         .base_url("https://jsonplaceholder.typicode.com")
//!         .connect_timeout(Duration::from_secs(5)),
//! );
//! crust::spawn(async move {
//!     match http.get("/users").query_parameters(json!({"_limit": 3})).await {
//!         Ok(response) => println!("{} users", response.data.as_array().map_or(0, |a| a.len())),
//!         Err(e) => println!("{e}"),
//!     }
//! });
//! ```
//!
//! In `flutter!` code it reads like Dart:
//!
//! ```ignore
//! onPressed: () async {
//!     final response = await http.get("/users", queryParameters: {"_limit": 3});
//!     setState(() { self.users = response.data; });
//! }
//! ```
//!
//! Requests run on background threads; `await` never blocks the UI. Responses
//! parse JSON into [`serde_json::Value`] (`response.data["name"]`), or into your
//! own types with [`Response::data_as`].

// A `HttpException` carries the failed `Response` (like Http does), so it is a
// large error type on purpose; boxing it would make `e.response` awkward.
#![allow(clippy::result_large_err)]

mod multipart;
mod options;
pub(crate) mod transport;

use std::cell::RefCell;
use std::fmt;
use std::future::{Future, IntoFuture};
use std::path::PathBuf;
use std::pin::Pin;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::task::{Poll, Waker};

pub use serde_json::{json, Map, Value};

pub use self::multipart::{mime_for_extension, FormData, MultipartFile};
pub use self::options::{
    BaseOptions, Headers, IntoPairs, Options, ProgressCallback, RequestData, RequestOptions, ResponseType,
    ValidateStatus,
};
use self::transport::{WireBody, WireProgress, WireRequest, WireResponse};
use crate::runtime::{progress_channel, ProgressEvent};

/// Dart's `dynamic` JSON: what `response.data` holds.
pub type Json = Value;

// ---------------------------------------------------------------------------
// Response
// ---------------------------------------------------------------------------

/// An HTTP response: `data` (parsed per `response_type`), `status_code`, `headers`.
#[derive(Clone)]
pub struct Response {
    pub data: Value,
    pub status_code: u16,
    pub status_message: String,
    pub headers: Headers,
    pub request_options: RequestOptions,
    /// The final URL after redirects.
    pub real_uri: String,
    pub is_redirect: bool,
    pub extra: Map<String, Value>,
    body: Rc<Vec<u8>>,
}

impl fmt::Debug for Response {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Response")
            .field("status_code", &self.status_code)
            .field("real_uri", &self.real_uri)
            .field("headers", &self.headers)
            .field("data", &self.data)
            .finish()
    }
}

impl fmt::Display for Response {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.data {
            Value::String(s) => f.write_str(s),
            Value::Null => write!(f, "{}", String::from_utf8_lossy(&self.body)),
            other => write!(f, "{other}"),
        }
    }
}

impl Response {
    /// A response built by hand, e.g. by an interceptor that serves a cache.
    pub fn new(request_options: RequestOptions, status_code: u16, data: Value) -> Response {
        Response {
            data,
            status_code,
            status_message: String::new(),
            headers: Headers::new(),
            real_uri: request_options.uri(),
            request_options,
            is_redirect: false,
            extra: Map::new(),
            body: Rc::new(Vec::new()),
        }
    }

    /// The raw body bytes.
    pub fn bytes(&self) -> &[u8] {
        &self.body
    }

    /// The body as text.
    pub fn text(&self) -> String {
        String::from_utf8_lossy(&self.body).into_owned()
    }

    /// Deserializes `data` into your own type:
    /// `let users: Vec<User> = response.data_as()?;`.
    pub fn data_as<T: serde::de::DeserializeOwned>(&self) -> Result<T, HttpException> {
        serde_json::from_value(self.data.clone()).map_err(|e| {
            HttpException::new(HttpExceptionType::Unknown, self.request_options.clone(), format!("unexpected response data: {e}"))
                .with_response(self.clone())
        })
    }

    fn from_wire(wire: WireResponse, options: RequestOptions) -> Response {
        let headers = Headers::from_pairs(wire.headers);
        let content_type = headers.value(Headers::CONTENT_TYPE_HEADER).unwrap_or_default().to_ascii_lowercase();
        let text = || String::from_utf8_lossy(&wire.body).into_owned();
        let data = match options.response_type {
            _ if options.save_path.is_some() => Value::Null,
            ResponseType::Bytes | ResponseType::Stream => Value::Null,
            ResponseType::Plain => Value::String(text()),
            ResponseType::Json if wire.body.is_empty() => Value::Null,
            ResponseType::Json => {
                let first = wire.body.iter().find(|b| !b.is_ascii_whitespace()).copied();
                let looks_json = content_type.contains("json") || matches!(first, Some(b'{' | b'['));
                match looks_json.then(|| serde_json::from_slice::<Value>(&wire.body).ok()).flatten() {
                    Some(v) => v,
                    None => Value::String(text()),
                }
            }
        };
        Response {
            data,
            status_code: wire.status,
            status_message: wire.reason,
            is_redirect: wire.final_url != options.uri(),
            real_uri: wire.final_url,
            headers,
            extra: options.extra.clone(),
            request_options: options,
            body: Rc::new(wire.body),
        }
    }
}

// ---------------------------------------------------------------------------
// Errors
// ---------------------------------------------------------------------------

/// Why a request failed, like Http's `HttpExceptionType`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HttpExceptionType {
    ConnectionTimeout,
    SendTimeout,
    ReceiveTimeout,
    BadCertificate,
    /// The server answered with a status `validate_status` rejected (e.g. 404, 500).
    BadResponse,
    Cancel,
    ConnectionError,
    Unknown,
}

impl HttpExceptionType {
    pub const CONNECTION_TIMEOUT: Self = Self::ConnectionTimeout;
    pub const SEND_TIMEOUT: Self = Self::SendTimeout;
    pub const RECEIVE_TIMEOUT: Self = Self::ReceiveTimeout;
    pub const BAD_CERTIFICATE: Self = Self::BadCertificate;
    pub const BAD_RESPONSE: Self = Self::BadResponse;
    pub const CANCEL: Self = Self::Cancel;
    pub const CONNECTION_ERROR: Self = Self::ConnectionError;
    pub const UNKNOWN: Self = Self::Unknown;

    fn describe(self) -> &'static str {
        match self {
            Self::ConnectionTimeout => "connection timeout",
            Self::SendTimeout => "send timeout",
            Self::ReceiveTimeout => "receive timeout",
            Self::BadCertificate => "bad certificate",
            Self::BadResponse => "bad response",
            Self::Cancel => "request cancelled",
            Self::ConnectionError => "connection error",
            Self::Unknown => "unknown",
        }
    }
}

/// A failed request, like Http's `HttpException`. `response` is set for bad
/// status codes, so `e.response` holds the server's error body.
#[derive(Clone)]
pub struct HttpException {
    /// Dart's `e.type` (`type` is a keyword in Rust; see also [`HttpException::kind`]).
    pub r#type: HttpExceptionType,
    pub message: Option<String>,
    /// The underlying error, as text.
    pub error: Option<String>,
    pub response: Option<Response>,
    pub request_options: RequestOptions,
}

impl HttpException {
    pub fn new(kind: HttpExceptionType, request_options: RequestOptions, message: impl Into<String>) -> HttpException {
        HttpException { r#type: kind, message: Some(message.into()), error: None, response: None, request_options }
    }

    pub fn with_response(mut self, response: Response) -> HttpException {
        self.response = Some(response);
        self
    }

    pub fn with_error(mut self, error: impl Into<String>) -> HttpException {
        self.error = Some(error.into());
        self
    }

    pub fn bad_response(request_options: RequestOptions, response: Response) -> HttpException {
        let message = format!(
            "This exception was thrown because the response has a status code of {} and RequestOptions.validateStatus was configured to throw for this status code.",
            response.status_code
        );
        HttpException::new(HttpExceptionType::BadResponse, request_options, message).with_response(response)
    }

    pub fn request_cancelled(request_options: RequestOptions, reason: Option<String>) -> HttpException {
        let mut e = HttpException::new(HttpExceptionType::Cancel, request_options, "The request was manually cancelled by the user.");
        e.error = reason;
        e
    }

    /// The error type (`e.type` in Dart).
    pub fn kind(&self) -> HttpExceptionType {
        self.r#type
    }
}

impl fmt::Display for HttpException {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "HttpException [{}]: ", self.r#type.describe())?;
        match (&self.message, &self.error) {
            (Some(m), Some(e)) => write!(f, "{m}\nError: {e}"),
            (Some(m), None) => write!(f, "{m}"),
            (None, Some(e)) => write!(f, "{e}"),
            (None, None) => write!(f, "{}", self.request_options.uri()),
        }
    }
}

impl fmt::Debug for HttpException {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, f)
    }
}

impl std::error::Error for HttpException {}

// ---------------------------------------------------------------------------
// CancelToken
// ---------------------------------------------------------------------------

struct CancelInner {
    reason: RefCell<Option<Option<String>>>,
    wakers: RefCell<Vec<Waker>>,
    /// Seen by the network thread, so uploads/downloads stop early.
    flags: RefCell<Vec<Arc<AtomicBool>>>,
}

/// Cancels one or more requests: pass it with `.cancel_token(token.clone())`,
/// then call `token.cancel()`.
#[derive(Clone)]
pub struct CancelToken {
    inner: Rc<CancelInner>,
}

impl Default for CancelToken {
    fn default() -> Self {
        Self::new()
    }
}

impl fmt::Debug for CancelToken {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "CancelToken(cancelled: {})", self.is_cancelled())
    }
}

impl CancelToken {
    pub fn new() -> Self {
        CancelToken {
            inner: Rc::new(CancelInner { reason: RefCell::new(None), wakers: RefCell::new(Vec::new()), flags: RefCell::new(Vec::new()) }),
        }
    }

    pub fn cancel(&self) {
        self.cancel_with_reason(None::<String>);
    }

    pub fn cancel_with_reason(&self, reason: impl Into<Option<String>>) {
        if self.is_cancelled() {
            return;
        }
        *self.inner.reason.borrow_mut() = Some(reason.into());
        for flag in self.inner.flags.borrow().iter() {
            flag.store(true, Ordering::Relaxed);
        }
        for w in self.inner.wakers.borrow_mut().drain(..) {
            w.wake();
        }
    }

    pub fn is_cancelled(&self) -> bool {
        self.inner.reason.borrow().is_some()
    }

    fn reason(&self) -> Option<Option<String>> {
        self.inner.reason.borrow().clone()
    }

    fn watch(&self, flag: Arc<AtomicBool>, waker: &Waker) {
        let mut flags = self.inner.flags.borrow_mut();
        if !flags.iter().any(|f| Arc::ptr_eq(f, &flag)) {
            flags.push(flag);
        }
        self.inner.wakers.borrow_mut().push(waker.clone());
    }
}

// ---------------------------------------------------------------------------
// Interceptors
// ---------------------------------------------------------------------------

// The variants differ in size (a `Response` is big), but decisions are short-lived.
#[allow(clippy::large_enum_variant)]
enum Decision<T> {
    Next(T),
    Resolve(Response),
    Reject(HttpException),
}

type Slot<T> = Rc<RefCell<(Option<Decision<T>>, Option<Waker>)>>;

fn decide<T>(slot: &Slot<T>, d: Decision<T>) {
    let waker = {
        let mut s = slot.borrow_mut();
        s.0 = Some(d);
        s.1.take()
    };
    if let Some(w) = waker {
        w.wake();
    }
}

async fn wait<T>(slot: Slot<T>) -> Decision<T> {
    std::future::poll_fn(|cx| {
        let mut s = slot.borrow_mut();
        match s.0.take() {
            Some(d) => Poll::Ready(d),
            None => {
                s.1 = Some(cx.waker().clone());
                Poll::Pending
            }
        }
    })
    .await
}

macro_rules! handler {
    ($(#[$doc:meta])* $name:ident, $t:ty) => {
        $(#[$doc])*
        pub struct $name {
            slot: Slot<$t>,
        }

        impl $name {
            /// Continues with the next interceptor.
            pub fn next(self, value: $t) {
                decide(&self.slot, Decision::Next(value));
            }
            /// Completes the request with this response, skipping the rest.
            pub fn resolve(self, response: Response) {
                decide(&self.slot, Decision::Resolve(response));
            }
            /// Fails the request with this error.
            pub fn reject(self, error: HttpException) {
                decide(&self.slot, Decision::Reject(error));
            }
        }
    };
}

handler!(
    /// Passed to [`Interceptor::on_request`]: call `next`, `resolve` or `reject` (now or later, e.g. after refreshing a token).
    RequestInterceptorHandler, RequestOptions
);
handler!(
    /// Passed to [`Interceptor::on_response`].
    ResponseInterceptorHandler, Response
);
handler!(
    /// Passed to [`Interceptor::on_error`]: `resolve` turns an error into a response (e.g. a cached one).
    ErrorInterceptorHandler, HttpException
);

/// Hooks into every request, response and error, like Http's `Interceptor`.
pub trait Interceptor {
    fn on_request(&self, options: RequestOptions, handler: RequestInterceptorHandler) {
        handler.next(options);
    }
    fn on_response(&self, response: Response, handler: ResponseInterceptorHandler) {
        handler.next(response);
    }
    fn on_error(&self, error: HttpException, handler: ErrorInterceptorHandler) {
        handler.next(error);
    }
}

type OnRequest = Rc<dyn Fn(RequestOptions, RequestInterceptorHandler)>;
type OnResponse = Rc<dyn Fn(Response, ResponseInterceptorHandler)>;
type OnError = Rc<dyn Fn(HttpException, ErrorInterceptorHandler)>;

/// An interceptor made of closures, like Http's `InterceptorsWrapper`.
#[derive(Default, Clone)]
pub struct InterceptorsWrapper {
    on_request: Option<OnRequest>,
    on_response: Option<OnResponse>,
    on_error: Option<OnError>,
}

impl InterceptorsWrapper {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn on_request(mut self, f: impl Fn(RequestOptions, RequestInterceptorHandler) + 'static) -> Self {
        self.on_request = Some(Rc::new(f));
        self
    }
    pub fn on_response(mut self, f: impl Fn(Response, ResponseInterceptorHandler) + 'static) -> Self {
        self.on_response = Some(Rc::new(f));
        self
    }
    pub fn on_error(mut self, f: impl Fn(HttpException, ErrorInterceptorHandler) + 'static) -> Self {
        self.on_error = Some(Rc::new(f));
        self
    }
}

impl Interceptor for InterceptorsWrapper {
    fn on_request(&self, options: RequestOptions, handler: RequestInterceptorHandler) {
        match &self.on_request {
            Some(f) => f(options, handler),
            None => handler.next(options),
        }
    }
    fn on_response(&self, response: Response, handler: ResponseInterceptorHandler) {
        match &self.on_response {
            Some(f) => f(response, handler),
            None => handler.next(response),
        }
    }
    fn on_error(&self, error: HttpException, handler: ErrorInterceptorHandler) {
        match &self.on_error {
            Some(f) => f(error, handler),
            None => handler.next(error),
        }
    }
}

/// Prints requests, responses and errors, like Http's `LogInterceptor`.
#[derive(Clone)]
pub struct LogInterceptor {
    pub request: bool,
    pub request_header: bool,
    pub request_body: bool,
    pub response_header: bool,
    pub response_body: bool,
    pub error: bool,
    log_print: Rc<dyn Fn(&str)>,
}

impl Default for LogInterceptor {
    fn default() -> Self {
        LogInterceptor {
            request: true,
            request_header: true,
            request_body: false,
            response_header: true,
            response_body: false,
            error: true,
            log_print: Rc::new(|s| println!("{s}")),
        }
    }
}

impl LogInterceptor {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn request(mut self, v: bool) -> Self {
        self.request = v;
        self
    }
    pub fn request_header(mut self, v: bool) -> Self {
        self.request_header = v;
        self
    }
    pub fn request_body(mut self, v: bool) -> Self {
        self.request_body = v;
        self
    }
    pub fn response_header(mut self, v: bool) -> Self {
        self.response_header = v;
        self
    }
    pub fn response_body(mut self, v: bool) -> Self {
        self.response_body = v;
        self
    }
    pub fn error(mut self, v: bool) -> Self {
        self.error = v;
        self
    }
    pub fn log_print(mut self, f: impl Fn(&str) + 'static) -> Self {
        self.log_print = Rc::new(f);
        self
    }
}

impl Interceptor for LogInterceptor {
    fn on_request(&self, options: RequestOptions, handler: RequestInterceptorHandler) {
        if self.request {
            let mut s = format!("*** Request ***\nuri: {}\nmethod: {}", options.uri(), options.method);
            if self.request_header && !options.headers.is_empty() {
                s.push_str(format!("\nheaders:\n{}", options.headers).trim_end());
            }
            if self.request_body && !options.data.is_none() {
                s.push_str(&format!("\ndata: {:?}", options.data));
            }
            (self.log_print)(&s);
        }
        handler.next(options);
    }
    fn on_response(&self, response: Response, handler: ResponseInterceptorHandler) {
        let mut s = format!("*** Response ***\nuri: {}\nstatusCode: {}", response.real_uri, response.status_code);
        if self.response_header {
            s.push_str(format!("\nheaders:\n{}", response.headers).trim_end());
        }
        if self.response_body {
            s.push_str(&format!("\nResponse Text:\n{response}"));
        }
        (self.log_print)(&s);
        handler.next(response);
    }
    fn on_error(&self, error: HttpException, handler: ErrorInterceptorHandler) {
        if self.error {
            (self.log_print)(&format!("*** HttpException ***:\nuri: {}\n{error}", error.request_options.uri()));
        }
        handler.next(error);
    }
}

/// The interceptors of a [`Http`] instance: `http.interceptors().add(LogInterceptor::new())`.
#[derive(Clone, Default)]
pub struct Interceptors(Rc<RefCell<Vec<Rc<dyn Interceptor>>>>);

impl Interceptors {
    pub fn add(&self, interceptor: impl Interceptor + 'static) {
        self.0.borrow_mut().push(Rc::new(interceptor));
    }
    pub fn insert(&self, index: usize, interceptor: impl Interceptor + 'static) {
        self.0.borrow_mut().insert(index, Rc::new(interceptor));
    }
    pub fn clear(&self) {
        self.0.borrow_mut().clear();
    }
    pub fn len(&self) -> usize {
        self.0.borrow().len()
    }
    pub fn is_empty(&self) -> bool {
        self.0.borrow().is_empty()
    }
    fn snapshot(&self) -> Vec<Rc<dyn Interceptor>> {
        self.0.borrow().clone()
    }
}

// ---------------------------------------------------------------------------
// Http
// ---------------------------------------------------------------------------

struct HttpInner {
    options: RefCell<BaseOptions>,
    interceptors: Interceptors,
}

/// An HTTP client, like Http: holds [`BaseOptions`] and [`Interceptors`].
/// Cloning is cheap and clones share configuration.
#[derive(Clone)]
pub struct Http {
    inner: Rc<HttpInner>,
}

impl Default for Http {
    fn default() -> Self {
        Self::new()
    }
}

impl fmt::Debug for Http {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Http({:?})", self.inner.options.borrow())
    }
}

impl Http {
    pub fn new() -> Http {
        Self::with_options(BaseOptions::new())
    }

    pub fn with_options(options: BaseOptions) -> Http {
        Http { inner: Rc::new(HttpInner { options: RefCell::new(options), interceptors: Interceptors::default() }) }
    }

    /// The base options; change them in place: `http.options().base_url = "...".into()`.
    pub fn options(&self) -> std::cell::RefMut<'_, BaseOptions> {
        self.inner.options.borrow_mut()
    }

    pub fn set_options(&self, options: BaseOptions) {
        *self.inner.options.borrow_mut() = options;
    }

    pub fn interceptors(&self) -> Interceptors {
        self.inner.interceptors.clone()
    }

    fn start(&self, method: &str, path: impl Into<String>) -> Request {
        Request {
            http: self.clone(),
            method: method.to_string(),
            path: path.into(),
            query: Vec::new(),
            data: RequestData::None,
            options: Options::new(),
            cancel_token: None,
            on_send_progress: None,
            on_receive_progress: None,
            save_path: None,
        }
    }

    pub fn get(&self, path: impl Into<String>) -> Request {
        self.start("GET", path)
    }
    pub fn post(&self, path: impl Into<String>) -> Request {
        self.start("POST", path)
    }
    pub fn put(&self, path: impl Into<String>) -> Request {
        self.start("PUT", path)
    }
    pub fn patch(&self, path: impl Into<String>) -> Request {
        self.start("PATCH", path)
    }
    pub fn delete(&self, path: impl Into<String>) -> Request {
        self.start("DELETE", path)
    }
    pub fn head(&self, path: impl Into<String>) -> Request {
        self.start("HEAD", path)
    }
    /// A request whose method comes from `options` (default: `BaseOptions::method`).
    pub fn request(&self, path: impl Into<String>) -> Request {
        let method = self.inner.options.borrow().method.clone();
        self.start(&method, path)
    }

    /// Downloads `url` into the file at `save_path`.
    pub fn download(&self, url: impl Into<String>, save_path: impl Into<PathBuf>) -> Request {
        let mut r = self.start("GET", url);
        r.save_path = Some(save_path.into());
        r.options.response_type = Some(ResponseType::Bytes);
        r
    }

    /// Sends a fully-built request through the interceptors (useful for retrying
    /// `error.request_options` after refreshing a token).
    pub async fn fetch(&self, options: RequestOptions) -> Result<Response, HttpException> {
        let interceptors = self.inner.interceptors.snapshot();
        let mut options = options;

        // 1. Request interceptors.
        let mut outcome: Option<Result<Response, HttpException>> = None;
        for i in &interceptors {
            let slot: Slot<RequestOptions> = Rc::new(RefCell::new((None, None)));
            i.on_request(options.clone(), RequestInterceptorHandler { slot: slot.clone() });
            match wait(slot).await {
                Decision::Next(o) => options = o,
                Decision::Resolve(r) => {
                    outcome = Some(Ok(r));
                    break;
                }
                Decision::Reject(e) => {
                    outcome = Some(Err(e));
                    break;
                }
            }
        }

        // 2. The network.
        let result = match outcome {
            Some(r) => r,
            None => dispatch(options).await,
        };

        // 3. Response or error interceptors.
        let mut error = match result {
            Ok(mut response) => {
                for i in &interceptors {
                    let slot: Slot<Response> = Rc::new(RefCell::new((None, None)));
                    i.on_response(response.clone(), ResponseInterceptorHandler { slot: slot.clone() });
                    match wait(slot).await {
                        Decision::Next(r) => response = r,
                        Decision::Resolve(r) => return Ok(r),
                        Decision::Reject(e) => return Err(e),
                    }
                }
                return Ok(response);
            }
            Err(e) => e,
        };
        for i in &interceptors {
            let slot: Slot<HttpException> = Rc::new(RefCell::new((None, None)));
            i.on_error(error.clone(), ErrorInterceptorHandler { slot: slot.clone() });
            match wait(slot).await {
                Decision::Next(e) => error = e,
                Decision::Resolve(r) => return Ok(r),
                Decision::Reject(e) => return Err(e),
            }
        }
        Err(error)
    }
}

/// Sends one request on a background thread and turns the result into a
/// `Response` or `HttpException`.
async fn dispatch(options: RequestOptions) -> Result<Response, HttpException> {
    if let Some(token) = &options.cancel_token {
        if let Some(reason) = token.reason() {
            return Err(HttpException::request_cancelled(options, reason));
        }
    }

    let mut headers = options.headers.clone();
    let content_type = options.resolved_content_type();
    if let Some(ct) = &content_type {
        headers.set(Headers::CONTENT_TYPE_HEADER, ct);
    }
    let url_encoded = content_type.as_deref().is_some_and(|c| c.starts_with(Headers::FORM_URL_ENCODED_CONTENT_TYPE));
    let body = match &options.data {
        RequestData::None => WireBody::Empty,
        RequestData::Json(v) if url_encoded => WireBody::Bytes(options::encode_pairs(&v.clone().into_pairs()).into_bytes()),
        RequestData::Json(v) => WireBody::Bytes(serde_json::to_vec(v).unwrap_or_default()),
        RequestData::Text(t) => WireBody::Bytes(t.clone().into_bytes()),
        RequestData::Bytes(b) => WireBody::Bytes(b.clone()),
        RequestData::Form(f) => WireBody::Multipart(f.clone()),
    };
    let wire = WireRequest {
        method: options.method.clone(),
        url: options.uri(),
        headers: headers.into_pairs(),
        body,
        connect_timeout: options.connect_timeout,
        send_timeout: options.send_timeout,
        receive_timeout: options.receive_timeout,
        follow_redirects: options.follow_redirects,
        max_redirects: options.max_redirects,
        save_path: options.save_path.clone(),
    };

    let cancelled = Arc::new(AtomicBool::new(false));
    let (tx, mut rx) = progress_channel();
    let flag = cancelled.clone();
    // A blocking transport needs a thread to block; the browser's does not,
    // and a page has no threads to give it anyway.
    #[cfg(target_family = "wasm")]
    transport::execute(wire, tx, flag);
    #[cfg(not(target_family = "wasm"))]
    std::thread::Builder::new()
        .name("crust-http".into())
        .spawn(move || transport::execute(wire, tx, flag))
        .map_err(|e| HttpException::new(HttpExceptionType::Unknown, options.clone(), e.to_string()))?;

    enum Step<P, T> {
        Cancelled(Option<String>),
        Event(ProgressEvent<P, T>),
    }
    loop {
        let step = {
            let token = options.cancel_token.clone();
            let flag = cancelled.clone();
            let mut next = std::pin::pin!(rx.next());
            std::future::poll_fn(move |cx| {
                if let Some(t) = &token {
                    if let Some(reason) = t.reason() {
                        return Poll::Ready(Step::Cancelled(reason));
                    }
                    t.watch(flag.clone(), cx.waker());
                }
                next.as_mut().poll(cx).map(Step::Event)
            })
            .await
        };
        match step {
            Step::Cancelled(reason) => {
                cancelled.store(true, Ordering::Relaxed);
                return Err(HttpException::request_cancelled(options, reason));
            }
            Step::Event(ProgressEvent::Progress(events)) => {
                // Only the latest event of each kind matters.
                let sent = events.iter().rev().find_map(|e| match e {
                    WireProgress::Sent(c, t) => Some((*c, *t)),
                    _ => None,
                });
                let received = events.iter().rev().find_map(|e| match e {
                    WireProgress::Received(c, t) => Some((*c, *t)),
                    _ => None,
                });
                if let (Some(cb), Some((c, t))) = (&options.on_send_progress, sent) {
                    cb(c, t);
                }
                if let (Some(cb), Some((c, t))) = (&options.on_receive_progress, received) {
                    cb(c, t);
                }
            }
            Step::Event(ProgressEvent::Done(None)) => {
                return Err(HttpException::new(HttpExceptionType::Unknown, options, "the network thread stopped unexpectedly"));
            }
            Step::Event(ProgressEvent::Done(Some(Err(e)))) => {
                if e.kind == HttpExceptionType::Cancel {
                    let reason = options.cancel_token.as_ref().and_then(|t| t.reason()).flatten();
                    return Err(HttpException::request_cancelled(options, reason));
                }
                let message = match e.kind {
                    HttpExceptionType::ConnectionTimeout => format!(
                        "The request connection took longer than {:?} and it was aborted.",
                        options.connect_timeout.unwrap_or_default()
                    ),
                    HttpExceptionType::ReceiveTimeout => format!(
                        "The request took longer than {:?} to receive data and it was aborted.",
                        options.receive_timeout.unwrap_or_default()
                    ),
                    HttpExceptionType::SendTimeout => format!(
                        "The request took longer than {:?} to send data and it was aborted.",
                        options.send_timeout.unwrap_or_default()
                    ),
                    HttpExceptionType::ConnectionError => "The connection errored.".to_string(),
                    HttpExceptionType::BadCertificate => "The certificate of the response is not approved.".to_string(),
                    _ => "An unknown error occurred.".to_string(),
                };
                return Err(HttpException::new(e.kind, options, message).with_error(e.message));
            }
            Step::Event(ProgressEvent::Done(Some(Ok(wire)))) => {
                let mut response = Response::from_wire(wire, options.clone());
                if (options.validate_status)(response.status_code) {
                    return Ok(response);
                }
                if !options.receive_data_when_status_error {
                    response.data = Value::Null;
                }
                return Err(HttpException::bad_response(options, response));
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Request builder
// ---------------------------------------------------------------------------

/// A request being configured. `.await` it (or call [`Request::send`]) to send it.
/// Builder methods mirror Http's named parameters:
/// `http.post("/users").data(json!({"name": "Ada"})).options(Options::new().header("x", "1"))`.
#[must_use = "a request does nothing until it is awaited"]
pub struct Request {
    http: Http,
    method: String,
    path: String,
    query: Vec<(String, String)>,
    data: RequestData,
    options: Options,
    cancel_token: Option<CancelToken>,
    on_send_progress: Option<ProgressCallback>,
    on_receive_progress: Option<ProgressCallback>,
    save_path: Option<PathBuf>,
}

impl Request {
    pub fn query_parameters(mut self, query: impl IntoPairs) -> Self {
        self.query.extend(query.into_pairs());
        self
    }

    pub fn query(mut self, name: impl Into<String>, value: impl ToString) -> Self {
        self.query.push((name.into(), value.to_string()));
        self
    }

    /// The body: a JSON value (Dart map literal), text, bytes or [`FormData`].
    pub fn data(mut self, data: impl Into<RequestData>) -> Self {
        self.data = data.into();
        self
    }

    /// Serializes any `serde` type as the JSON body.
    pub fn json<T: serde::Serialize + ?Sized>(mut self, value: &T) -> Self {
        self.data = RequestData::Json(serde_json::to_value(value).unwrap_or(Value::Null));
        self
    }

    pub fn options(mut self, options: Options) -> Self {
        let mut headers = std::mem::take(&mut self.options.headers);
        headers.merge(options.headers.clone());
        let mut extra = std::mem::take(&mut self.options.extra);
        extra.extend(options.extra.clone());
        self.options = Options { headers, extra, ..options };
        self
    }

    pub fn header(mut self, name: impl Into<String>, value: impl ToString) -> Self {
        self.options.headers.set(name, value);
        self
    }

    pub fn headers(mut self, headers: impl IntoPairs) -> Self {
        self.options.headers.merge(headers);
        self
    }

    pub fn response_type(mut self, response_type: ResponseType) -> Self {
        self.options.response_type = Some(response_type);
        self
    }

    pub fn cancel_token(mut self, token: CancelToken) -> Self {
        self.cancel_token = Some(token);
        self
    }

    /// `(sent, total)` while uploading the body.
    pub fn on_send_progress(mut self, f: impl Fn(i64, i64) + 'static) -> Self {
        self.on_send_progress = Some(Rc::new(f));
        self
    }

    /// `(received, total)` while downloading; `total` is -1 if unknown.
    pub fn on_receive_progress(mut self, f: impl Fn(i64, i64) + 'static) -> Self {
        self.on_receive_progress = Some(Rc::new(f));
        self
    }

    /// The resolved options this request will be sent with.
    pub fn request_options(&self) -> RequestOptions {
        let base = self.http.inner.options.borrow();
        let mut o = RequestOptions::compose(&base, &self.method, &self.path, self.options.clone());
        o.query_parameters.extend(self.query.iter().cloned());
        o.data = self.data.clone();
        o.cancel_token = self.cancel_token.clone();
        o.on_send_progress = self.on_send_progress.clone();
        o.on_receive_progress = self.on_receive_progress.clone();
        o.save_path = self.save_path.clone();
        o
    }

    pub async fn send(self) -> Result<Response, HttpException> {
        let options = self.request_options();
        self.http.fetch(options).await
    }
}

impl IntoFuture for Request {
    type Output = Result<Response, HttpException>;
    type IntoFuture = Pin<Box<dyn Future<Output = Self::Output>>>;

    fn into_future(self) -> Self::IntoFuture {
        Box::pin(self.send())
    }
}

/// `crust::http::get(url)`: a one-off GET with default options.
pub fn get(url: impl Into<String>) -> Request {
    Http::new().get(url)
}

/// `crust::http::post(url)`: a one-off POST with default options.
pub fn post(url: impl Into<String>) -> Request {
    Http::new().post(url)
}
