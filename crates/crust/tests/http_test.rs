//! The HTTP client, against a local test server.

use std::cell::{Cell, RefCell};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::rc::Rc;
use std::time::Duration;

use crust::block_on;
use crust::http::*;

struct Req {
    method: String,
    path: String,
    headers: Vec<(String, String)>,
    body: Vec<u8>,
}

fn read_request(stream: &TcpStream) -> Option<Req> {
    let mut reader = BufReader::new(stream.try_clone().ok()?);
    let mut line = String::new();
    reader.read_line(&mut line).ok()?;
    let mut parts = line.split_whitespace();
    let method = parts.next()?.to_string();
    let path = parts.next()?.to_string();
    let mut headers = Vec::new();
    loop {
        let mut h = String::new();
        reader.read_line(&mut h).ok()?;
        let h = h.trim_end();
        if h.is_empty() {
            break;
        }
        let (k, v) = h.split_once(':')?;
        headers.push((k.trim().to_ascii_lowercase(), v.trim().to_string()));
    }
    let len: usize = headers.iter().find(|(k, _)| k == "content-length").and_then(|(_, v)| v.parse().ok()).unwrap_or(0);
    let mut body = vec![0; len];
    reader.read_exact(&mut body).ok()?;
    Some(Req { method, path, headers, body })
}

fn respond(mut stream: TcpStream, status: &str, headers: &[(&str, String)], body: &[u8]) {
    let mut out = format!("HTTP/1.1 {status}\r\ncontent-length: {}\r\nconnection: close\r\n", body.len());
    for (k, v) in headers {
        out.push_str(&format!("{k}: {v}\r\n"));
    }
    out.push_str("\r\n");
    let _ = stream.write_all(out.as_bytes());
    let _ = stream.write_all(body);
}

fn json_body(v: serde_json::Value) -> (Vec<(&'static str, String)>, Vec<u8>) {
    (vec![("content-type", "application/json; charset=utf-8".into())], v.to_string().into_bytes())
}

/// Starts the test server and returns its base URL.
fn server() -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            std::thread::spawn(move || {
                let Some(req) = read_request(&stream) else { return };
                let (path, query) = req.path.split_once('?').unwrap_or((&req.path, ""));
                let header = |name: &str| req.headers.iter().find(|(k, _)| k == name).map(|(_, v)| v.clone());
                match path {
                    "/users" => {
                        let (h, b) = json_body(serde_json::json!([{"id": 1, "name": "Ada"}, {"id": 2, "name": "Linus"}, {"query": query}]));
                        respond(stream, "200 OK", &h, &b);
                    }
                    "/echo" => {
                        let (h, b) = json_body(serde_json::json!({
                            "method": req.method,
                            "body": String::from_utf8_lossy(&req.body),
                            "content_type": header("content-type"),
                            "token": header("authorization"),
                            "app": header("x-app"),
                        }));
                        respond(stream, "200 OK", &h, &b);
                    }
                    "/missing" => {
                        let (h, b) = json_body(serde_json::json!({"error": "not found"}));
                        respond(stream, "404 Not Found", &h, &b);
                    }
                    "/slow" => {
                        std::thread::sleep(Duration::from_millis(1500));
                        respond(stream, "200 OK", &[], b"late");
                    }
                    "/text" => respond(stream, "200 OK", &[("content-type", "text/plain".into())], b"hello"),
                    "/big" => respond(stream, "200 OK", &[], &vec![b'x'; 300_000]),
                    "/redirect" => respond(stream, "302 Found", &[("location", "/users".into())], b""),
                    _ => respond(stream, "500 Internal Server Error", &[], b"boom"),
                }
            });
        }
    });
    base
}

#[test]
fn get_json_with_query_parameters() {
    let base = server();
    block_on(async move {
        let http = Http::with_options(BaseOptions::new().base_url(&base));
        let r = http.get("/users").query_parameters(json!({"page": 2, "q": "a b"})).await.unwrap();
        assert_eq!(r.status_code, 200);
        assert_eq!(r.data[0]["name"], "Ada");
        assert_eq!(r.data[2]["query"], "page=2&q=a%20b");
        assert_eq!(r.headers.value("Content-Type").unwrap(), "application/json; charset=utf-8");
        assert!(!r.is_redirect);
    });
}

#[test]
fn post_json_and_base_headers() {
    let base = server();
    block_on(async move {
        let http = Http::with_options(BaseOptions::new().base_url(&base).headers(json!({"x-app": "crust"})));
        let r = http.post("/echo").data(json!({"name": "Ada"})).await.unwrap();
        assert_eq!(r.data["method"], "POST");
        assert_eq!(r.data["body"], r#"{"name":"Ada"}"#);
        assert_eq!(r.data["content_type"], "application/json");
        assert_eq!(r.data["app"], "crust");
    });
}

#[test]
fn url_encoded_and_text_bodies() {
    let base = server();
    block_on(async move {
        let http = Http::new();
        let r = http
            .put(format!("{base}/echo"))
            .data(json!({"a": 1, "b": "x y"}))
            .options(Options::new().content_type(Headers::FORM_URL_ENCODED_CONTENT_TYPE))
            .await
            .unwrap();
        assert_eq!(r.data["body"], "a=1&b=x%20y");
        let r = http.patch(format!("{base}/echo")).data("plain").await.unwrap();
        assert_eq!(r.data["content_type"], "text/plain; charset=utf-8");
        assert_eq!(r.data["method"], "PATCH");
    });
}

#[test]
fn bad_status_is_a_dio_exception_with_the_response() {
    let base = server();
    block_on(async move {
        let e = Http::new().get(format!("{base}/missing")).await.unwrap_err();
        assert_eq!(e.kind(), HttpExceptionType::BadResponse);
        let response = e.response.as_ref().unwrap();
        assert_eq!(response.status_code, 404);
        assert_eq!(response.data["error"], "not found");
        assert!(e.to_string().starts_with("HttpException [bad response]"));
        // validate_status can accept it.
        let r = Http::new()
            .get(format!("{base}/missing"))
            .options(Options::new().validate_status(|s| s < 500))
            .await
            .unwrap();
        assert_eq!(r.status_code, 404);
    });
}

#[test]
fn receive_timeout() {
    let base = server();
    block_on(async move {
        let http = Http::with_options(BaseOptions::new().receive_timeout(Duration::from_millis(200)));
        let e = http.get(format!("{base}/slow")).await.unwrap_err();
        assert_eq!(e.kind(), HttpExceptionType::ReceiveTimeout, "{e}");
    });
}

#[test]
fn cancel_token_cancels() {
    let base = server();
    block_on(async move {
        let token = CancelToken::new();
        let t = token.clone();
        crust::spawn(async move {
            crust::delayed(Duration::from_millis(100)).await;
            t.cancel();
        });
        let started = std::time::Instant::now();
        let e = Http::new().get(format!("{base}/slow")).cancel_token(token.clone()).await.unwrap_err();
        assert_eq!(e.kind(), HttpExceptionType::Cancel);
        assert!(started.elapsed() < Duration::from_millis(1200), "cancel should not wait for the server");
        // A cancelled token fails new requests immediately.
        let e = Http::new().get(format!("{base}/users")).cancel_token(token).await.unwrap_err();
        assert_eq!(e.kind(), HttpExceptionType::Cancel);
    });
}

#[test]
fn connection_error() {
    // Bind and drop a listener to get a port nobody listens on.
    let port = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    block_on(async move {
        let e = Http::new().get(format!("http://127.0.0.1:{port}/")).await.unwrap_err();
        assert_eq!(e.kind(), HttpExceptionType::ConnectionError, "{e}");
    });
}

#[test]
fn interceptors_modify_requests_and_recover_errors() {
    let base = server();
    block_on(async move {
        let http = Http::with_options(BaseOptions::new().base_url(&base));
        let seen = Rc::new(Cell::new(0));
        let s = seen.clone();
        http.interceptors().add(
            InterceptorsWrapper::new()
                .on_request(|mut options, handler| {
                    options.headers.set("authorization", "Bearer 123");
                    handler.next(options);
                })
                .on_response(move |response, handler| {
                    s.set(s.get() + 1);
                    handler.next(response);
                })
                .on_error(|error, handler| {
                    if error.response.as_ref().map(|r| r.status_code) == Some(404) {
                        handler.resolve(Response::new(error.request_options, 200, json!({"cached": true})));
                    } else {
                        handler.next(error);
                    }
                }),
        );
        let logs = Rc::new(RefCell::new(Vec::new()));
        let l = logs.clone();
        http.interceptors().add(LogInterceptor::new().log_print(move |s| l.borrow_mut().push(s.to_string())));

        let r = http.get("/echo").await.unwrap();
        assert_eq!(r.data["token"], "Bearer 123");
        assert_eq!(seen.get(), 1);
        let r = http.get("/missing").await.unwrap();
        assert_eq!(r.data["cached"], true);
        assert!(logs.borrow().iter().any(|l| l.contains("*** Request ***") && l.contains("/echo")));
        assert!(logs.borrow().iter().any(|l| l.contains("statusCode: 200")));
    });
}

#[test]
fn request_interceptor_can_short_circuit() {
    block_on(async {
        let http = Http::new();
        http.interceptors().add(InterceptorsWrapper::new().on_request(|options, handler| {
            handler.resolve(Response::new(options, 200, json!("from cache")));
        }));
        // Never reaches the network (the host doesn't exist).
        let r = http.get("http://nonexistent.invalid/").await.unwrap();
        assert_eq!(r.data, "from cache");
    });
}

#[test]
fn download_with_progress() {
    let base = server();
    let dir = std::env::temp_dir().join(format!("crust-dl-{}", std::process::id()));
    let file = dir.join("big.bin");
    let f = file.clone();
    block_on(async move {
        let progress = Rc::new(RefCell::new(Vec::new()));
        let p = progress.clone();
        let r = Http::new()
            .download(format!("{base}/big"), &f)
            .on_receive_progress(move |count, total| p.borrow_mut().push((count, total)))
            .await
            .unwrap();
        assert_eq!(r.status_code, 200);
        let last = *progress.borrow().last().unwrap();
        assert_eq!(last, (300_000, 300_000));
    });
    assert_eq!(std::fs::metadata(&file).unwrap().len(), 300_000);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn multipart_upload_with_send_progress() {
    let base = server();
    block_on(async move {
        let form = FormData::from_map(json!({
            "user": "ada",
            "avatar": MultipartFile::from_bytes(vec![1, 2, 3]).filename("a.png"),
        }));
        let sent = Rc::new(Cell::new(0));
        let s = sent.clone();
        let r = Http::new().post(format!("{base}/echo")).data(form).on_send_progress(move |c, _| s.set(c)).await.unwrap();
        let ct = r.data["content_type"].as_str().unwrap();
        assert!(ct.starts_with("multipart/form-data; boundary="));
        let body = r.data["body"].as_str().unwrap();
        assert!(body.contains("name=\"user\"\r\n\r\nada"));
        assert!(body.contains("filename=\"a.png\"\r\ncontent-type: image/png"));
        assert!(sent.get() > 0);
    });
}

#[test]
fn redirects_plain_text_and_typed_data() {
    let base = server();
    block_on(async move {
        let http = Http::new();
        let r = http.get(format!("{base}/redirect")).await.unwrap();
        assert!(r.real_uri.ends_with("/users"), "{}", r.real_uri);
        assert!(r.is_redirect);

        let r = http.get(format!("{base}/redirect")).options(Options::new().follow_redirects(false).validate_status(|_| true)).await.unwrap();
        assert_eq!(r.status_code, 302);

        let r = http.get(format!("{base}/text")).await.unwrap();
        assert_eq!(r.data, "hello");
        assert_eq!(r.to_string(), "hello");

        #[derive(serde::Deserialize)]
        struct User {
            id: u32,
            name: String,
        }
        let r = http.get(format!("{base}/users")).await.unwrap();
        let first: User = serde_json::from_value(r.data[0].clone()).unwrap();
        assert_eq!((first.id, first.name.as_str()), (1, "Ada"));
        assert!(r.data_as::<Vec<User>>().is_err(), "the third item has no id");
    });
}

/// Real HTTPS (TLS + certificate roots). Needs internet: `cargo test -- --ignored`.
#[test]
#[ignore]
fn https_smoke() {
    block_on(async {
        let r = Http::new().get("https://jsonplaceholder.typicode.com/todos/1").await.unwrap();
        assert_eq!(r.status_code, 200);
        assert_eq!(r.data["id"], 1);
    });
}
