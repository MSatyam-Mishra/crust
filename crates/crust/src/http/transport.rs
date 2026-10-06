//! The HTTP transport: blocking [ureq] on a background thread per request.
//!
//! In a browser there is no thread to block and no socket to open, so a
//! request there becomes the page's own `fetch()` and its answer comes back
//! through the same channel a threaded one would use. Everything above this
//! module — `Http`, `json`, `FormData` — is the same code on both.

#[cfg(not(any(target_family = "wasm", target_os = "ios")))]
use std::collections::HashMap;
#[cfg(not(any(target_family = "wasm", target_os = "ios")))]
use std::io::{Read, Write};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
#[cfg(not(any(target_family = "wasm", target_os = "ios")))]
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

#[cfg(not(any(target_family = "wasm", target_os = "ios")))]
use ureq::http;

use super::multipart::FormData;
use super::HttpExceptionType;
use crate::runtime::ProgressSender;

pub(crate) enum WireBody {
    Empty,
    Bytes(Vec<u8>),
    /// Encoded on the worker thread because file parts are read from disk.
    Multipart(FormData),
}

/// The timeouts are the caller's, and a page has no say over them: a browser
/// times a `fetch` out on its own terms, so they go unread there.
#[cfg_attr(any(target_family = "wasm", target_os = "ios"), allow(dead_code))]
pub(crate) struct WireRequest {
    pub method: String,
    pub url: String,
    pub headers: Vec<(String, String)>,
    pub body: WireBody,
    pub connect_timeout: Option<Duration>,
    pub send_timeout: Option<Duration>,
    pub receive_timeout: Option<Duration>,
    pub follow_redirects: bool,
    pub max_redirects: u32,
    pub save_path: Option<PathBuf>,
}

pub(crate) struct WireResponse {
    pub status: u16,
    pub reason: String,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
    pub final_url: String,
}

#[derive(Debug)]
pub(crate) struct WireError {
    pub kind: HttpExceptionType,
    pub message: String,
}

pub(crate) enum WireProgress {
    Sent(i64, i64),
    Received(i64, i64),
}

pub(crate) type WireResult = Result<WireResponse, WireError>;

fn err(kind: HttpExceptionType, message: impl Into<String>) -> WireError {
    WireError { kind, message: message.into() }
}

#[cfg(not(any(target_family = "wasm", target_os = "ios")))]
mod native {
    use super::*;

    #[derive(Clone, Copy, PartialEq, Eq, Hash)]
    struct AgentKey {
        connect: Option<Duration>,
        send: Option<Duration>,
        receive: Option<Duration>,
        max_redirects: u32,
    }

    /// Agents are cached per configuration so connections are reused.
    fn agent(key: AgentKey) -> ureq::Agent {
        static AGENTS: OnceLock<Mutex<HashMap<AgentKey, ureq::Agent>>> = OnceLock::new();
        let mut agents = AGENTS.get_or_init(Default::default).lock().unwrap();
        agents
            .entry(key)
            .or_insert_with(|| {
                ureq::Agent::config_builder()
                    .http_status_as_error(false)
                    .timeout_connect(key.connect)
                    .timeout_send_request(key.send)
                    .timeout_send_body(key.send)
                    .timeout_recv_response(key.receive)
                    .timeout_recv_body(key.receive)
                    .max_redirects(key.max_redirects)
                    .max_redirects_will_error(false)
                    .user_agent(concat!("crust/", env!("CARGO_PKG_VERSION")))
                    .build()
                    .new_agent()
            })
            .clone()
    }

    /// Counts bytes as the body is uploaded.
    struct ProgressReader<'a> {
        inner: std::io::Cursor<Vec<u8>>,
        total: i64,
        sent: i64,
        tx: &'a ProgressSender<WireProgress, WireResult>,
        cancelled: &'a AtomicBool,
    }

    impl Read for ProgressReader<'_> {
        fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
            if self.cancelled.load(Ordering::Relaxed) {
                return Err(std::io::Error::other("cancelled"));
            }
            let len = buf.len().min(64 * 1024);
            let n = self.inner.read(&mut buf[..len])?;
            if n > 0 {
                self.sent += n as i64;
                self.tx.progress(WireProgress::Sent(self.sent, self.total));
            }
            Ok(n)
        }
    }

    fn map_error(e: ureq::Error) -> WireError {
        use HttpExceptionType as T;
        match e {
            ureq::Error::Timeout(t) => {
                let kind = match t {
                    ureq::Timeout::Resolve | ureq::Timeout::Connect => T::ConnectionTimeout,
                    ureq::Timeout::SendRequest | ureq::Timeout::SendBody | ureq::Timeout::Await100 => T::SendTimeout,
                    _ => T::ReceiveTimeout,
                };
                err(kind, format!("timed out ({t})"))
            }
            ureq::Error::HostNotFound => err(T::ConnectionError, "host not found"),
            ureq::Error::ConnectionFailed => err(T::ConnectionError, "connection failed"),
            ureq::Error::Io(io) => {
                use std::io::ErrorKind as K;
                let kind = match io.kind() {
                    K::TimedOut | K::WouldBlock => T::ReceiveTimeout,
                    K::ConnectionRefused | K::ConnectionReset | K::ConnectionAborted | K::NotConnected | K::BrokenPipe
                    | K::AddrNotAvailable | K::NetworkUnreachable | K::HostUnreachable => T::ConnectionError,
                    _ => T::Unknown,
                };
                err(kind, io.to_string())
            }
            ureq::Error::BadUri(u) => err(T::Unknown, format!("invalid URL: {u}")),
            other => {
                let text = other.to_string();
                let lower = text.to_lowercase();
                if lower.contains("certificate") || lower.contains("tls") || lower.contains("handshake") {
                    err(T::BadCertificate, text)
                } else {
                    err(T::Unknown, text)
                }
            }
        }
    }

    /// Performs the request, sending progress and then the result through `tx`.
    pub(crate) fn execute(req: WireRequest, tx: ProgressSender<WireProgress, WireResult>, cancelled: Arc<AtomicBool>) {
        let result = perform(req, &tx, &cancelled);
        tx.finish(result);
    }

    fn perform(req: WireRequest, tx: &ProgressSender<WireProgress, WireResult>, cancelled: &AtomicBool) -> WireResult {
        let agent = agent(AgentKey {
            connect: req.connect_timeout,
            send: req.send_timeout,
            receive: req.receive_timeout,
            max_redirects: if req.follow_redirects { req.max_redirects } else { 0 },
        });
        let body = match req.body {
            WireBody::Empty => None,
            WireBody::Bytes(b) => Some(b),
            WireBody::Multipart(form) => {
                Some(form.encode().map_err(|e| err(HttpExceptionType::Unknown, format!("reading a form file: {e}")))?)
            }
        };

        let mut builder = http::Request::builder().method(req.method.as_str()).uri(req.url.as_str());
        for (k, v) in &req.headers {
            builder = builder.header(k.as_str(), v.as_str());
        }
        let response = match body {
            None => {
                let request = builder.body(()).map_err(|e| err(HttpExceptionType::Unknown, e.to_string()))?;
                agent.run(request)
            }
            Some(bytes) => {
                let total = bytes.len() as i64;
                let has_length = req.headers.iter().any(|(k, _)| k.eq_ignore_ascii_case("content-length"));
                if !has_length {
                    builder = builder.header("content-length", total.to_string());
                }
                let mut reader = ProgressReader { inner: std::io::Cursor::new(bytes), total, sent: 0, tx, cancelled };
                let request = builder
                    .body(ureq::SendBody::from_reader(&mut reader))
                    .map_err(|e| err(HttpExceptionType::Unknown, e.to_string()))?;
                agent.run(request)
            }
        };
        if cancelled.load(Ordering::Relaxed) {
            return Err(err(HttpExceptionType::Cancel, "cancelled"));
        }
        let response = response.map_err(map_error)?;

        let final_url = ureq::ResponseExt::get_uri(&response).to_string();
        let status = response.status();
        let headers: Vec<(String, String)> = response
            .headers()
            .iter()
            .map(|(k, v)| (k.as_str().to_string(), String::from_utf8_lossy(v.as_bytes()).into_owned()))
            .collect();
        let total: i64 = headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case("content-length"))
            .and_then(|(_, v)| v.trim().parse().ok())
            .unwrap_or(-1);

        let mut reader = response.into_body().into_with_config().limit(u64::MAX).reader();
        let mut file = match &req.save_path {
            Some(path) => {
                if let Some(dir) = path.parent() {
                    let _ = std::fs::create_dir_all(dir);
                }
                Some(std::fs::File::create(path).map_err(|e| err(HttpExceptionType::Unknown, format!("{}: {e}", path.display())))?)
            }
            None => None,
        };
        let mut body = Vec::new();
        let mut received: i64 = 0;
        let mut buf = vec![0u8; 64 * 1024];
        loop {
            if cancelled.load(Ordering::Relaxed) {
                if let Some(path) = &req.save_path {
                    drop(file.take());
                    let _ = std::fs::remove_file(path);
                }
                return Err(err(HttpExceptionType::Cancel, "cancelled"));
            }
            let n = match reader.read(&mut buf) {
                Ok(0) => break,
                Ok(n) => n,
                Err(e) => {
                    let kind = if e.kind() == std::io::ErrorKind::TimedOut || e.to_string().to_lowercase().contains("timeout") {
                        HttpExceptionType::ReceiveTimeout
                    } else {
                        HttpExceptionType::ConnectionError
                    };
                    return Err(err(kind, e.to_string()));
                }
            };
            match file.as_mut() {
                Some(f) => f.write_all(&buf[..n]).map_err(|e| err(HttpExceptionType::Unknown, e.to_string()))?,
                None => body.extend_from_slice(&buf[..n]),
            }
            received += n as i64;
            tx.progress(WireProgress::Received(received, total));
        }
        Ok(WireResponse {
            status: status.as_u16(),
            reason: status.canonical_reason().unwrap_or("").to_string(),
            headers,
            body,
            final_url,
        })
    }

    /// Downloads `url` fully (used by `Image.network`). Non-2xx statuses are errors.
    pub(crate) fn fetch_bytes(url: &str, headers: &[(String, String)], mut progress: impl FnMut(i64, i64)) -> Result<Vec<u8>, String> {
        let agent = agent(AgentKey {
            connect: Some(Duration::from_secs(30)),
            send: None,
            receive: Some(Duration::from_secs(60)),
            max_redirects: 5,
        });
        let mut builder = http::Request::builder().method("GET").uri(url);
        for (k, v) in headers {
            builder = builder.header(k.as_str(), v.as_str());
        }
        let request = builder.body(()).map_err(|e| e.to_string())?;
        let response = agent.run(request).map_err(|e| map_error(e).message)?;
        let status = response.status();
        if !status.is_success() {
            return Err(format!("HTTP {} for {url}", status.as_u16()));
        }
        let total: i64 = response
            .headers()
            .get("content-length")
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.parse().ok())
            .unwrap_or(-1);
        let mut reader = response.into_body().into_with_config().limit(u64::MAX).reader();
        let mut body = Vec::new();
        let mut buf = vec![0u8; 64 * 1024];
        loop {
            let n = reader.read(&mut buf).map_err(|e| e.to_string())?;
            if n == 0 {
                break;
            }
            body.extend_from_slice(&buf[..n]);
            progress(body.len() as i64, total);
        }
        Ok(body)
    }
}

#[cfg(not(any(target_family = "wasm", target_os = "ios")))]
pub(crate) use native::{execute, fetch_bytes};

/// What a request says where Crust has no way to make one.
#[cfg(any(target_family = "wasm", target_os = "ios"))]
const NOT_HERE: &str = "HTTP requests are not supported on this platform yet";

/// In a browser the page does the fetching: there is no socket to open and no
/// thread to block on one, so a request becomes `fetch()` and its answer comes
/// back through the same channel a threaded one would use.
#[cfg(target_family = "wasm")]
mod browser {
    use super::*;
    use wasm_bindgen::{JsCast, JsValue};
    use wasm_bindgen_futures::JsFuture;

    /// Whatever the browser threw, as a sentence.
    fn js_message(value: &JsValue) -> String {
        value
            .dyn_ref::<js_sys::Error>()
            .map(|e| String::from(e.message()))
            .or_else(|| value.as_string())
            .unwrap_or_else(|| format!("{value:?}"))
    }

    /// A rejected `fetch` is nearly always the network or CORS — the browser
    /// does not say which, on purpose.
    fn failed(value: JsValue) -> WireError {
        err(
            HttpExceptionType::ConnectionError,
            format!(
                "{} (in a browser this is usually the network, or the server not allowing the request \
                 from this page)",
                js_message(&value)
            ),
        )
    }

    /// Starts the request and hands the result back when the page has it.
    pub(crate) fn execute(
        req: WireRequest,
        tx: ProgressSender<WireProgress, WireResult>,
        cancelled: Arc<AtomicBool>,
    ) {
        wasm_bindgen_futures::spawn_local(async move {
            let result = perform(req, &tx).await;
            // A request cancelled while it was in flight answers the way one
            // cancelled anywhere else does.
            if cancelled.load(Ordering::Relaxed) {
                tx.finish(Err(err(HttpExceptionType::Cancel, "cancelled")));
            } else {
                tx.finish(result);
            }
        });
    }

    async fn perform(req: WireRequest, tx: &ProgressSender<WireProgress, WireResult>) -> WireResult {
        if req.save_path.is_some() {
            return Err(err(
                HttpExceptionType::Unknown,
                "saving a download to a file needs a filesystem, which a page does not have",
            ));
        }
        let window = web_sys::window().ok_or_else(|| err(HttpExceptionType::Unknown, "there is no window"))?;

        let init = web_sys::RequestInit::new();
        init.set_method(&req.method);
        // `Manual` would hand back an opaque response nothing can read, so a
        // request that says not to follow redirects is told about them instead.
        init.set_redirect(if req.follow_redirects {
            web_sys::RequestRedirect::Follow
        } else {
            web_sys::RequestRedirect::Error
        });

        let headers = web_sys::Headers::new().map_err(failed)?;
        for (name, value) in &req.headers {
            // Some headers are the browser's to set; it refuses the rest.
            let _ = headers.append(name, value);
        }
        init.set_headers(&headers);

        let body = match req.body {
            WireBody::Empty => None,
            WireBody::Bytes(bytes) => Some(bytes),
            WireBody::Multipart(form) => {
                Some(form.encode().map_err(|e| err(HttpExceptionType::Unknown, format!("building the form: {e}")))?)
            }
        };
        if let Some(bytes) = &body {
            let total = bytes.len() as i64;
            let array = js_sys::Uint8Array::new_with_length(bytes.len() as u32);
            array.copy_from(bytes);
            init.set_body(array.as_ref());
            // The page gives no word on how much of the body has gone out, so
            // it is reported as having gone in one piece.
            tx.progress(WireProgress::Sent(total, total));
        }

        let request = web_sys::Request::new_with_str_and_init(&req.url, &init).map_err(failed)?;
        let response = JsFuture::from(window.fetch_with_request(&request)).await.map_err(failed)?;
        let response: web_sys::Response =
            response.dyn_into().map_err(|_| err(HttpExceptionType::Unknown, "fetch did not answer with a response"))?;

        let status = response.status();
        let reason = response.status_text();
        let final_url = response.url();
        let headers = read_headers(&response.headers());

        let buffer = JsFuture::from(response.array_buffer().map_err(failed)?).await.map_err(failed)?;
        let bytes = js_sys::Uint8Array::new(&buffer).to_vec();
        let total = bytes.len() as i64;
        tx.progress(WireProgress::Received(total, total));

        Ok(WireResponse { status, reason, headers, body: bytes, final_url })
    }

    fn read_headers(headers: &web_sys::Headers) -> Vec<(String, String)> {
        let mut out = Vec::new();
        // `Headers` iterates as [name, value] pairs.
        let Some(entries) = js_sys::try_iter(headers.as_ref()).ok().flatten() else { return out };
        for entry in entries.flatten() {
            let pair = js_sys::Array::from(&entry);
            if pair.length() == 2 {
                if let (Some(name), Some(value)) = (pair.get(0).as_string(), pair.get(1).as_string()) {
                    out.push((name, value));
                }
            }
        }
        out
    }
}

#[cfg(target_family = "wasm")]
pub(crate) use browser::execute;

#[cfg(target_os = "ios")]
pub(crate) fn execute(_req: WireRequest, tx: ProgressSender<WireProgress, WireResult>, _cancelled: Arc<AtomicBool>) {
    tx.finish(Err(err(HttpExceptionType::Unknown, NOT_HERE)));
}

/// Reading a whole body without a future to wait on. A page can only fetch
/// asynchronously, so this one stays unavailable there — [`crate::Http`] and
/// anything built on it work.
#[cfg(any(target_family = "wasm", target_os = "ios"))]
pub(crate) fn fetch_bytes(
    _url: &str,
    _headers: &[(String, String)],
    _progress: impl FnMut(i64, i64),
) -> Result<Vec<u8>, String> {
    Err(NOT_HERE.to_string())
}
