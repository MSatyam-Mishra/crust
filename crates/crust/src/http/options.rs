//! Request configuration: `BaseOptions`, `Options`, `RequestOptions`, headers and
//! request data, mirroring Http's API.

use std::collections::{BTreeMap, HashMap};
use std::fmt;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Duration;

use serde_json::{Map, Value};

use super::multipart::FormData;
use super::CancelToken;

/// Decides whether a status code counts as success (`validateStatus`).
pub type ValidateStatus = Rc<dyn Fn(u16) -> bool>;
/// `(count, total)` progress callback; `total` is -1 when unknown.
pub type ProgressCallback = Rc<dyn Fn(i64, i64)>;

fn default_validate_status() -> ValidateStatus {
    Rc::new(|status| (200..300).contains(&status))
}

/// How the response body is turned into `Response::data`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ResponseType {
    /// Parse JSON bodies into `serde_json::Value`; other bodies become a string.
    #[default]
    Json,
    /// The body as a string.
    Plain,
    /// Raw bytes only: read them with `response.bytes()`.
    Bytes,
    /// Same as `Bytes` (bodies are always read fully).
    Stream,
}

impl ResponseType {
    pub const JSON: ResponseType = ResponseType::Json;
    pub const PLAIN: ResponseType = ResponseType::Plain;
    pub const BYTES: ResponseType = ResponseType::Bytes;
    pub const STREAM: ResponseType = ResponseType::Stream;
}

// ---------------------------------------------------------------------------
// Key/value pairs
// ---------------------------------------------------------------------------

/// Anything usable as query parameters or headers: a JSON object (a Dart map
/// literal in `flutter!` code), a `Vec`/array of pairs, or a map.
pub trait IntoPairs {
    fn into_pairs(self) -> Vec<(String, String)>;
}

/// Converts a JSON value to the text sent on the wire (strings without quotes).
pub(crate) fn json_to_string(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Null => String::new(),
        other => other.to_string(),
    }
}

impl IntoPairs for Value {
    fn into_pairs(self) -> Vec<(String, String)> {
        let Value::Object(map) = self else { return Vec::new() };
        let mut out = Vec::new();
        for (k, v) in map {
            match v {
                // Lists repeat the key: `ids=1&ids=2` (Http's `ListFormat.multi`).
                Value::Array(items) => out.extend(items.iter().map(|i| (k.clone(), json_to_string(i)))),
                other => out.push((k, json_to_string(&other))),
            }
        }
        out
    }
}

impl<K: Into<String>, V: ToString> IntoPairs for Vec<(K, V)> {
    fn into_pairs(self) -> Vec<(String, String)> {
        self.into_iter().map(|(k, v)| (k.into(), v.to_string())).collect()
    }
}

impl<K: Into<String>, V: ToString, const N: usize> IntoPairs for [(K, V); N] {
    fn into_pairs(self) -> Vec<(String, String)> {
        self.into_iter().map(|(k, v)| (k.into(), v.to_string())).collect()
    }
}

impl<K: Into<String>, V: ToString> IntoPairs for HashMap<K, V> {
    fn into_pairs(self) -> Vec<(String, String)> {
        self.into_iter().map(|(k, v)| (k.into(), v.to_string())).collect()
    }
}

impl<K: Into<String>, V: ToString> IntoPairs for BTreeMap<K, V> {
    fn into_pairs(self) -> Vec<(String, String)> {
        self.into_iter().map(|(k, v)| (k.into(), v.to_string())).collect()
    }
}

impl IntoPairs for Headers {
    fn into_pairs(self) -> Vec<(String, String)> {
        self.entries
    }
}

// ---------------------------------------------------------------------------
// Headers
// ---------------------------------------------------------------------------

/// HTTP headers with case-insensitive lookup, like Http's `Headers`.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct Headers {
    entries: Vec<(String, String)>,
}

impl Headers {
    pub const ACCEPT_HEADER: &'static str = "accept";
    pub const CONTENT_LENGTH_HEADER: &'static str = "content-length";
    pub const CONTENT_TYPE_HEADER: &'static str = "content-type";
    pub const WWW_AUTHENTICATE_HEADER: &'static str = "www-authenticate";
    pub const JSON_CONTENT_TYPE: &'static str = "application/json";
    pub const FORM_URL_ENCODED_CONTENT_TYPE: &'static str = "application/x-www-form-urlencoded";
    pub const MULTIPART_FORM_DATA_CONTENT_TYPE: &'static str = "multipart/form-data";
    pub const TEXT_PLAIN_CONTENT_TYPE: &'static str = "text/plain";

    pub fn new() -> Self {
        Self::default()
    }

    pub fn from_pairs(pairs: impl IntoPairs) -> Self {
        Headers { entries: pairs.into_pairs() }
    }

    /// All values of `name`.
    pub fn get(&self, name: &str) -> Vec<String> {
        self.entries.iter().filter(|(k, _)| k.eq_ignore_ascii_case(name)).map(|(_, v)| v.clone()).collect()
    }

    /// The value of `name` (several values are joined with `, `).
    pub fn value(&self, name: &str) -> Option<String> {
        let values = self.get(name);
        (!values.is_empty()).then(|| values.join(", "))
    }

    pub fn contains(&self, name: &str) -> bool {
        self.entries.iter().any(|(k, _)| k.eq_ignore_ascii_case(name))
    }

    /// Replaces every value of `name`.
    pub fn set(&mut self, name: impl Into<String>, value: impl ToString) {
        let name = name.into();
        self.remove(&name);
        self.entries.push((name, value.to_string()));
    }

    /// Adds a value, keeping existing ones.
    pub fn add(&mut self, name: impl Into<String>, value: impl ToString) {
        self.entries.push((name.into(), value.to_string()));
    }

    pub fn remove(&mut self, name: &str) {
        self.entries.retain(|(k, _)| !k.eq_ignore_ascii_case(name));
    }

    /// Sets every pair from `other`, replacing existing values of the same names.
    pub fn merge(&mut self, other: impl IntoPairs) {
        for (k, v) in other.into_pairs() {
            self.set(k, v);
        }
    }

    pub fn iter(&self) -> impl Iterator<Item = (&str, &str)> {
        self.entries.iter().map(|(k, v)| (k.as_str(), v.as_str()))
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Lower-case names to their values (Http's `headers.map`).
    pub fn map(&self) -> BTreeMap<String, Vec<String>> {
        let mut m: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for (k, v) in &self.entries {
            m.entry(k.to_ascii_lowercase()).or_default().push(v.clone());
        }
        m
    }
}

impl fmt::Debug for Headers {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_map().entries(self.entries.iter().map(|(k, v)| (k, v))).finish()
    }
}

impl fmt::Display for Headers {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (k, v) in &self.entries {
            writeln!(f, "{k}: {v}")?;
        }
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// Request data
// ---------------------------------------------------------------------------

/// A request body: JSON (the default for maps), text, bytes or form data.
#[derive(Clone, Debug, Default)]
pub enum RequestData {
    #[default]
    None,
    Json(Value),
    Text(String),
    Bytes(Vec<u8>),
    Form(FormData),
}

impl From<Value> for RequestData {
    fn from(v: Value) -> Self {
        RequestData::Json(v)
    }
}

impl From<String> for RequestData {
    fn from(v: String) -> Self {
        RequestData::Text(v)
    }
}

impl From<&str> for RequestData {
    fn from(v: &str) -> Self {
        RequestData::Text(v.to_string())
    }
}

impl From<Vec<u8>> for RequestData {
    fn from(v: Vec<u8>) -> Self {
        RequestData::Bytes(v)
    }
}

impl From<&[u8]> for RequestData {
    fn from(v: &[u8]) -> Self {
        RequestData::Bytes(v.to_vec())
    }
}

impl From<FormData> for RequestData {
    fn from(v: FormData) -> Self {
        RequestData::Form(v)
    }
}

impl From<()> for RequestData {
    fn from(_: ()) -> Self {
        RequestData::None
    }
}

impl RequestData {
    pub fn is_none(&self) -> bool {
        matches!(self, RequestData::None)
    }
}

// ---------------------------------------------------------------------------
// BaseOptions
// ---------------------------------------------------------------------------

/// Defaults for every request made by a [`Http`](super::Http) instance.
#[derive(Clone)]
pub struct BaseOptions {
    pub method: String,
    /// Prefix for relative request paths, e.g. `https://api.example.com/v1/`.
    pub base_url: String,
    pub connect_timeout: Option<Duration>,
    pub send_timeout: Option<Duration>,
    pub receive_timeout: Option<Duration>,
    pub headers: Headers,
    pub query_parameters: Vec<(String, String)>,
    pub response_type: ResponseType,
    pub content_type: Option<String>,
    pub validate_status: ValidateStatus,
    pub follow_redirects: bool,
    pub max_redirects: u32,
    /// Whether error responses (e.g. 404) still include `data`.
    pub receive_data_when_status_error: bool,
    pub extra: Map<String, Value>,
}

impl Default for BaseOptions {
    fn default() -> Self {
        BaseOptions {
            method: "GET".into(),
            base_url: String::new(),
            connect_timeout: None,
            send_timeout: None,
            receive_timeout: None,
            headers: Headers::new(),
            query_parameters: Vec::new(),
            response_type: ResponseType::Json,
            content_type: None,
            validate_status: default_validate_status(),
            follow_redirects: true,
            max_redirects: 5,
            receive_data_when_status_error: true,
            extra: Map::new(),
        }
    }
}

impl fmt::Debug for BaseOptions {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("BaseOptions")
            .field("method", &self.method)
            .field("base_url", &self.base_url)
            .field("connect_timeout", &self.connect_timeout)
            .field("send_timeout", &self.send_timeout)
            .field("receive_timeout", &self.receive_timeout)
            .field("headers", &self.headers)
            .field("response_type", &self.response_type)
            .finish_non_exhaustive()
    }
}

macro_rules! setters {
    ($($name:ident: $ty:ty => $conv:expr;)*) => {
        $(
            pub fn $name(mut self, value: $ty) -> Self {
                self.$name = $conv(value);
                self
            }
        )*
    };
}

impl BaseOptions {
    pub fn new() -> Self {
        Self::default()
    }

    setters! {
        base_url: impl Into<String> => Into::into;
        connect_timeout: Duration => Some;
        send_timeout: Duration => Some;
        receive_timeout: Duration => Some;
        response_type: ResponseType => std::convert::identity;
        follow_redirects: bool => std::convert::identity;
        max_redirects: u32 => std::convert::identity;
        receive_data_when_status_error: bool => std::convert::identity;
    }

    pub fn method(mut self, method: impl Into<String>) -> Self {
        self.method = method.into().to_uppercase();
        self
    }

    pub fn headers(mut self, headers: impl IntoPairs) -> Self {
        self.headers.merge(headers);
        self
    }

    pub fn header(mut self, name: impl Into<String>, value: impl ToString) -> Self {
        self.headers.set(name, value);
        self
    }

    pub fn query_parameters(mut self, query: impl IntoPairs) -> Self {
        self.query_parameters.extend(query.into_pairs());
        self
    }

    pub fn content_type(mut self, content_type: impl Into<String>) -> Self {
        self.content_type = Some(content_type.into());
        self
    }

    pub fn validate_status(mut self, f: impl Fn(u16) -> bool + 'static) -> Self {
        self.validate_status = Rc::new(f);
        self
    }

    pub fn extra(mut self, extra: Value) -> Self {
        if let Value::Object(m) = extra {
            self.extra.extend(m);
        }
        self
    }
}

// ---------------------------------------------------------------------------
// Options (per request)
// ---------------------------------------------------------------------------

/// Per-request overrides of [`BaseOptions`], like Http's `Options`.
#[derive(Clone, Default)]
pub struct Options {
    pub method: Option<String>,
    pub headers: Headers,
    pub response_type: Option<ResponseType>,
    pub content_type: Option<String>,
    pub send_timeout: Option<Duration>,
    pub receive_timeout: Option<Duration>,
    pub validate_status: Option<ValidateStatus>,
    pub follow_redirects: Option<bool>,
    pub max_redirects: Option<u32>,
    pub receive_data_when_status_error: Option<bool>,
    pub extra: Map<String, Value>,
}

impl fmt::Debug for Options {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Options")
            .field("method", &self.method)
            .field("headers", &self.headers)
            .field("response_type", &self.response_type)
            .field("content_type", &self.content_type)
            .finish_non_exhaustive()
    }
}

impl Options {
    pub fn new() -> Self {
        Self::default()
    }

    setters! {
        response_type: ResponseType => Some;
        send_timeout: Duration => Some;
        receive_timeout: Duration => Some;
        follow_redirects: bool => Some;
        max_redirects: u32 => Some;
        receive_data_when_status_error: bool => Some;
    }

    pub fn method(mut self, method: impl Into<String>) -> Self {
        self.method = Some(method.into().to_uppercase());
        self
    }

    pub fn headers(mut self, headers: impl IntoPairs) -> Self {
        self.headers.merge(headers);
        self
    }

    pub fn header(mut self, name: impl Into<String>, value: impl ToString) -> Self {
        self.headers.set(name, value);
        self
    }

    pub fn content_type(mut self, content_type: impl Into<String>) -> Self {
        self.content_type = Some(content_type.into());
        self
    }

    pub fn validate_status(mut self, f: impl Fn(u16) -> bool + 'static) -> Self {
        self.validate_status = Some(Rc::new(f));
        self
    }

    pub fn extra(mut self, extra: Value) -> Self {
        if let Value::Object(m) = extra {
            self.extra.extend(m);
        }
        self
    }
}

// ---------------------------------------------------------------------------
// RequestOptions (fully resolved)
// ---------------------------------------------------------------------------

/// Everything about one request after merging `BaseOptions` and `Options`.
/// Interceptors can change it in `on_request` (e.g. add an auth header).
#[derive(Clone)]
pub struct RequestOptions {
    pub method: String,
    pub base_url: String,
    pub path: String,
    pub query_parameters: Vec<(String, String)>,
    pub headers: Headers,
    pub data: RequestData,
    pub response_type: ResponseType,
    pub content_type: Option<String>,
    pub connect_timeout: Option<Duration>,
    pub send_timeout: Option<Duration>,
    pub receive_timeout: Option<Duration>,
    pub validate_status: ValidateStatus,
    pub follow_redirects: bool,
    pub max_redirects: u32,
    pub receive_data_when_status_error: bool,
    pub extra: Map<String, Value>,
    pub cancel_token: Option<CancelToken>,
    pub on_send_progress: Option<ProgressCallback>,
    pub on_receive_progress: Option<ProgressCallback>,
    /// Set by `http.download(...)`: the body is written to this file.
    pub save_path: Option<PathBuf>,
}

impl fmt::Debug for RequestOptions {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RequestOptions")
            .field("method", &self.method)
            .field("uri", &self.uri())
            .field("headers", &self.headers)
            .field("data", &self.data)
            .finish_non_exhaustive()
    }
}

const QUERY: &percent_encoding::AsciiSet = &percent_encoding::NON_ALPHANUMERIC.remove(b'-').remove(b'.').remove(b'_').remove(b'~');

/// `application/x-www-form-urlencoded` / query-string encoding.
pub(crate) fn encode_pairs(pairs: &[(String, String)]) -> String {
    pairs
        .iter()
        .map(|(k, v)| {
            format!("{}={}", percent_encoding::utf8_percent_encode(k, QUERY), percent_encoding::utf8_percent_encode(v, QUERY))
        })
        .collect::<Vec<_>>()
        .join("&")
}

impl RequestOptions {
    pub(crate) fn compose(base: &BaseOptions, method: &str, path: &str, options: Options) -> RequestOptions {
        let mut headers = base.headers.clone();
        headers.merge(options.headers.clone());
        let mut extra = base.extra.clone();
        extra.extend(options.extra);
        RequestOptions {
            method: options.method.unwrap_or_else(|| method.to_string()),
            base_url: base.base_url.clone(),
            path: path.to_string(),
            query_parameters: base.query_parameters.clone(),
            headers,
            data: RequestData::None,
            response_type: options.response_type.unwrap_or(base.response_type),
            content_type: options.content_type.or_else(|| base.content_type.clone()),
            connect_timeout: base.connect_timeout,
            send_timeout: options.send_timeout.or(base.send_timeout),
            receive_timeout: options.receive_timeout.or(base.receive_timeout),
            validate_status: options.validate_status.unwrap_or_else(|| base.validate_status.clone()),
            follow_redirects: options.follow_redirects.unwrap_or(base.follow_redirects),
            max_redirects: options.max_redirects.unwrap_or(base.max_redirects),
            receive_data_when_status_error: options
                .receive_data_when_status_error
                .unwrap_or(base.receive_data_when_status_error),
            extra,
            cancel_token: None,
            on_send_progress: None,
            on_receive_progress: None,
            save_path: None,
        }
    }

    /// The full URL: `base_url` + `path` (unless `path` is absolute) + query.
    pub fn uri(&self) -> String {
        let mut url = if self.path.starts_with("http://") || self.path.starts_with("https://") || self.base_url.is_empty() {
            self.path.clone()
        } else {
            match (self.base_url.ends_with('/'), self.path.starts_with('/')) {
                (true, true) => format!("{}{}", self.base_url, &self.path[1..]),
                (false, false) if !self.path.is_empty() => format!("{}/{}", self.base_url, self.path),
                _ => format!("{}{}", self.base_url, self.path),
            }
        };
        if !self.query_parameters.is_empty() {
            url.push(if url.contains('?') { '&' } else { '?' });
            url.push_str(&encode_pairs(&self.query_parameters));
        }
        url
    }

    /// The `content-type` that will be sent: explicit, from headers, or implied by `data`.
    pub fn resolved_content_type(&self) -> Option<String> {
        if let Some(ct) = self.headers.value(Headers::CONTENT_TYPE_HEADER) {
            return Some(ct);
        }
        if let Some(ct) = &self.content_type {
            return Some(ct.clone());
        }
        match &self.data {
            RequestData::None => None,
            RequestData::Json(_) => Some(Headers::JSON_CONTENT_TYPE.into()),
            RequestData::Text(_) => Some(format!("{}; charset=utf-8", Headers::TEXT_PLAIN_CONTENT_TYPE)),
            RequestData::Bytes(_) => Some("application/octet-stream".into()),
            RequestData::Form(f) => Some(format!("{}; boundary={}", Headers::MULTIPART_FORM_DATA_CONTENT_TYPE, f.boundary())),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn opts(base: &str, path: &str) -> RequestOptions {
        RequestOptions::compose(&BaseOptions::new().base_url(base), "GET", path, Options::new())
    }

    #[test]
    fn uri_joins_base_path_and_query() {
        assert_eq!(opts("https://a.com/v1", "users").uri(), "https://a.com/v1/users");
        assert_eq!(opts("https://a.com/v1/", "/users").uri(), "https://a.com/v1/users");
        assert_eq!(opts("https://a.com", "https://b.com/x").uri(), "https://b.com/x");
        let mut o = opts("", "https://a.com/s?x=1");
        o.query_parameters = serde_json::json!({"q": "a b&c", "ids": [1, 2]}).into_pairs();
        assert_eq!(o.uri(), "https://a.com/s?x=1&ids=1&ids=2&q=a%20b%26c");
    }

    #[test]
    fn headers_are_case_insensitive() {
        let mut h = Headers::from_pairs([("Content-Type", "text/plain")]);
        assert_eq!(h.value("content-type").as_deref(), Some("text/plain"));
        h.set("CONTENT-TYPE", "application/json");
        assert_eq!(h.len(), 1);
        h.add("x-a", 1);
        h.add("X-A", 2);
        assert_eq!(h.value("x-a").as_deref(), Some("1, 2"));
        assert_eq!(h.map()["x-a"], vec!["1", "2"]);
    }

    #[test]
    fn options_override_base() {
        let base = BaseOptions::new().header("a", "1").receive_timeout(Duration::from_secs(9)).response_type(ResponseType::Plain);
        let o = RequestOptions::compose(&base, "POST", "/x", Options::new().header("b", "2").response_type(ResponseType::Json));
        assert_eq!(o.method, "POST");
        assert_eq!(o.headers.len(), 2);
        assert_eq!(o.response_type, ResponseType::Json);
        assert_eq!(o.receive_timeout, Some(Duration::from_secs(9)));
        assert!((o.validate_status)(204));
        assert!(!(o.validate_status)(404));
    }
}
