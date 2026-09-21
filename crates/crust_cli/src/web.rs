//! The web target: builds an app into a page you can open, and serves it.
//!
//! A Crust app on the web is WebAssembly drawing into a canvas — the same
//! engine as everywhere else, not HTML widgets. `crust build web` produces
//! `build/web/`, and `crust run -d chrome` builds it, serves it and opens a
//! browser at it.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{bail, Context, Result};

use crate::pubspec::Pubspec;

/// The Rust target a browser runs.
pub const TARGET: &str = "wasm32-unknown-unknown";

/// Builds `build/web/`: the WebAssembly module, its JavaScript, a page that
/// loads them, and the app's assets.
pub fn build(root: &Path, spec: &Pubspec, release: bool) -> Result<PathBuf> {
    ensure_tools()?;
    ensure_font(root, spec)?;

    let mut args = vec!["build", "--target", TARGET];
    if release {
        args.push("--release");
    }
    crate::cargo(root, &args)?;

    let profile = if release { "release" } else { "debug" };
    let wasm = root.join("target").join(TARGET).join(profile).join(format!("{}.wasm", spec.name));
    if !wasm.is_file() {
        bail!("cargo did not produce {}", wasm.display());
    }

    let out_dir = root.join("build").join("web");
    if out_dir.exists() {
        std::fs::remove_dir_all(&out_dir)?;
    }
    std::fs::create_dir_all(&out_dir)?;

    // wasm-bindgen writes the module and the JavaScript that starts it.
    let status = Command::new("wasm-bindgen")
        .arg("--target")
        .arg("web")
        .arg("--no-typescript")
        .arg("--out-dir")
        .arg(&out_dir)
        .arg("--out-name")
        .arg("app")
        .arg(&wasm)
        .status()
        .context("failed to run wasm-bindgen")?;
    if !status.success() {
        bail!("wasm-bindgen failed");
    }

    // A project can own its page: `crust create . --platforms web` writes one
    // into web/, and anything there is used as it is.
    let custom = root.join("web").join("index.html");
    if custom.is_file() {
        std::fs::copy(&custom, out_dir.join("index.html"))?;
        for entry in std::fs::read_dir(root.join("web")).into_iter().flatten().flatten() {
            let name = entry.file_name();
            if name == "index.html" {
                continue;
            }
            crate::copy_recursive(&entry.path(), &out_dir.join(name))?;
        }
    } else {
        std::fs::write(out_dir.join("index.html"), page(spec))?;
    }
    crate::copy_assets(root, spec, &out_dir)?;
    Ok(out_dir)
}

/// The page that loads the app.
fn page(spec: &Pubspec) -> String {
    let title = spec.description.clone().unwrap_or_else(|| spec.name.clone());
    format!(
        r#"<!doctype html>
<html lang="en">
  <head>
    <meta charset="utf-8" />
    <meta name="viewport" content="width=device-width, initial-scale=1, viewport-fit=cover" />
    <title>{title}</title>
    <style>
      html, body {{ margin: 0; height: 100%; background: #fff; }}
      canvas {{ display: block; width: 100vw; height: 100vh; touch-action: none; }}
      /* Shown until the app has loaded and drawn its first frame. */
      #loading {{
        position: fixed; inset: 0; display: grid; place-items: center;
        font: 16px system-ui, sans-serif; color: #555;
      }}
    </style>
  </head>
  <body>
    <div id="loading">Loading {name}…</div>
    <script type="module">
      import init from './app.js';
      init().then(() => document.getElementById('loading')?.remove());
    </script>
  </body>
</html>
"#,
        title = html_escape(&title),
        name = html_escape(&spec.name),
    )
}

fn html_escape(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

/// The web target needs two things that are not part of a plain Rust install.
fn ensure_tools() -> Result<()> {
    let installed = Command::new("rustup").args(["target", "list", "--installed"]).output();
    let has_target = installed
        .as_ref()
        .map(|o| String::from_utf8_lossy(&o.stdout).contains(TARGET))
        .unwrap_or(false);
    if !has_target {
        bail!("the WebAssembly target is missing. Add it with:\n       rustup target add {TARGET}");
    }
    if Command::new("wasm-bindgen").arg("--version").output().is_err() {
        bail!(
            "wasm-bindgen is missing. Install it with:\n       cargo install wasm-bindgen-cli"
        );
    }
    Ok(())
}

/// A browser has no fonts to lend an app that draws its own text, so a web
/// build needs one of its own.
fn ensure_font(root: &Path, spec: &Pubspec) -> Result<()> {
    if spec.has_fonts() {
        return Ok(());
    }
    let _ = root;
    bail!(
        "a web app has to bring its own font, because a browser will not lend it one.\n       \
         Add one to pubspec.yaml:\n\n         \
         crust:\n           fonts:\n             - family: Inter\n               fonts:\n                 - asset: assets/fonts/Inter-Regular.ttf\n"
    )
}

// ---------------------------------------------------------------------------
// Serving
// ---------------------------------------------------------------------------

/// Serves `dir` on localhost until `stop` says otherwise. Returns the port.
pub fn serve(dir: PathBuf, port: u16) -> Result<u16> {
    let listener = TcpListener::bind(("127.0.0.1", port)).context("could not open a port to serve on")?;
    let port = listener.local_addr()?.port();
    std::thread::Builder::new().name("crust-web".into()).spawn(move || {
        for stream in listener.incoming().flatten() {
            let dir = dir.clone();
            // One request at a time is plenty for a development server.
            if let Err(e) = handle(stream, &dir) {
                eprintln!("crust: web request failed ({e})");
            }
        }
    })?;
    Ok(port)
}

fn handle(mut stream: TcpStream, dir: &Path) -> std::io::Result<()> {
    let mut reader = BufReader::new(stream.try_clone()?);
    let mut request = String::new();
    reader.read_line(&mut request)?;
    // Read past the headers.
    let mut line = String::new();
    while reader.read_line(&mut line)? > 2 {
        line.clear();
    }
    let path = request.split_whitespace().nth(1).unwrap_or("/");
    let path = path.split('?').next().unwrap_or("/");
    let relative = path.trim_start_matches('/');
    let relative = if relative.is_empty() { "index.html" } else { relative };

    match read_under(dir, relative) {
        Some(body) => {
            let mime = content_type(relative);
            let header = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: {mime}\r\nContent-Length: {}\r\nCache-Control: no-store\r\n\r\n",
                body.len()
            );
            stream.write_all(header.as_bytes())?;
            stream.write_all(&body)?;
        }
        None => {
            let body = b"not found";
            let header = format!(
                "HTTP/1.1 404 Not Found\r\nContent-Type: text/plain\r\nContent-Length: {}\r\n\r\n",
                body.len()
            );
            stream.write_all(header.as_bytes())?;
            stream.write_all(body)?;
        }
    }
    stream.flush()
}

/// Reads a file, refusing anything that tries to climb out of `dir`.
fn read_under(dir: &Path, relative: &str) -> Option<Vec<u8>> {
    if relative.contains("..") {
        return None;
    }
    let path = dir.join(relative.replace('/', std::path::MAIN_SEPARATOR_STR));
    let canonical = path.canonicalize().ok()?;
    let root = dir.canonicalize().ok()?;
    if !canonical.starts_with(&root) {
        return None;
    }
    let mut file = std::fs::File::open(canonical).ok()?;
    let mut body = Vec::new();
    file.read_to_end(&mut body).ok()?;
    Some(body)
}

fn content_type(path: &str) -> &'static str {
    match path.rsplit('.').next().unwrap_or("") {
        "html" => "text/html; charset=utf-8",
        "js" | "mjs" => "text/javascript; charset=utf-8",
        "wasm" => "application/wasm",
        "css" => "text/css; charset=utf-8",
        "json" => "application/json",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "svg" => "image/svg+xml",
        "ttf" => "font/ttf",
        "otf" => "font/otf",
        "woff2" => "font/woff2",
        _ => "application/octet-stream",
    }
}

/// Opens the default browser at `url`.
pub fn open_browser(url: &str) {
    #[cfg(windows)]
    let opened = Command::new("cmd").args(["/C", "start", "", url]).status();
    #[cfg(target_os = "macos")]
    let opened = Command::new("open").arg(url).status();
    #[cfg(all(unix, not(target_os = "macos")))]
    let opened = Command::new("xdg-open").arg(url).status();
    if opened.is_err() {
        println!("Open {url} in your browser.");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn serves_only_what_is_in_the_folder() {
        let dir = std::env::temp_dir().join(format!("crust-web-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("index.html"), "<h1>hi</h1>").unwrap();
        assert_eq!(read_under(&dir, "index.html").unwrap(), b"<h1>hi</h1>");
        assert!(read_under(&dir, "../secrets.txt").is_none(), "no climbing out");
        assert!(read_under(&dir, "missing.js").is_none());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn files_are_served_as_what_they_are() {
        // A browser refuses to start WebAssembly served as anything else.
        assert_eq!(content_type("app_bg.wasm"), "application/wasm");
        assert_eq!(content_type("app.js"), "text/javascript; charset=utf-8");
        assert_eq!(content_type("index.html"), "text/html; charset=utf-8");
        assert_eq!(content_type("assets/logo.png"), "image/png");
    }
}
