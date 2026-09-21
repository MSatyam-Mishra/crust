//! The HTTP transport: blocking [ureq] on a background thread per request.
//!
//! In a browser there is no thread to block and no socket to open — requests
//! there go through the page, which Crust does not do yet, so a request says so
//! rather than hanging.

use std::collections::HashMap;
#[cfg(not(any(target_family = "wasm", target_os = "ios")))]
use std::io::{Read, Write};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

#[cfg(not(any(target_family = "wasm", target_os = "ios")))]
use ureq::http;

use super::multipart::FormData;
use super::DioExceptionType;
use crate::runtime::ProgressSender;

pub(crate) enum WireBody {
    Empty,
    Bytes(Vec<u8>),
    /// Encoded on the worker thread because file parts are read from disk.
    Multipart(FormData),
}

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
    pub kind: DioExceptionType,
    pub message: String,
}

pub(crate) enum WireProgress {
    Sent(i64, i64),
    Received(i64, i64),
}

pub(crate) type WireResult = Result<WireResponse, WireError>;

fn err(kind: DioExceptionType, message: impl Into<String>) -> WireError {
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
        use DioExceptionType as T;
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
                Some(form.encode().map_err(|e| err(DioExceptionType::Unknown, format!("reading a form file: {e}")))?)
            }
        };

        let mut builder = http::Request::builder().method(req.method.as_str()).uri(req.url.as_str());
        for (k, v) in &req.headers {
            builder = builder.header(k.as_str(), v.as_str());
        }
        let response = match body {
            None => {
                let request = builder.body(()).map_err(|e| err(DioExceptionType::Unknown, e.to_string()))?;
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
                    .map_err(|e| err(DioExceptionType::Unknown, e.to_string()))?;
                agent.run(request)
            }
        };
        if cancelled.load(Ordering::Relaxed) {
            return Err(err(DioExceptionType::Cancel, "cancelled"));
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
                Some(std::fs::File::create(path).map_err(|e| err(DioExceptionType::Unknown, format!("{}: {e}", path.display())))?)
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
                return Err(err(DioExceptionType::Cancel, "cancelled"));
            }
            let n = match reader.read(&mut buf) {
                Ok(0) => break,
                Ok(n) => n,
                Err(e) => {
                    let kind = if e.kind() == std::io::ErrorKind::TimedOut || e.to_string().to_lowercase().contains("timeout") {
                        DioExceptionType::ReceiveTimeout
                    } else {
                        DioExceptionType::ConnectionError
                    };
                    return Err(err(kind, e.to_string()));
                }
            };
            match file.as_mut() {
                Some(f) => f.write_all(&buf[..n]).map_err(|e| err(DioExceptionType::Unknown, e.to_string()))?,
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

/// What a request says in a browser.
#[cfg(any(target_family = "wasm", target_os = "ios"))]
const IN_A_BROWSER: &str = "HTTP requests are not supported on this platform yet";

/// The browser has its own way of fetching, and Crust does not speak it yet.
#[cfg(any(target_family = "wasm", target_os = "ios"))]
pub(crate) fn execute(_req: WireRequest, tx: ProgressSender<WireProgress, WireResult>, _cancelled: Arc<AtomicBool>) {
    tx.finish(Err(err(DioExceptionType::Unknown, IN_A_BROWSER)));
}

#[cfg(any(target_family = "wasm", target_os = "ios"))]
pub(crate) fn fetch_bytes(
    _url: &str,
    _headers: &[(String, String)],
    _progress: impl FnMut(i64, i64),
) -> Result<Vec<u8>, String> {
    Err(IN_A_BROWSER.to_string())
}
