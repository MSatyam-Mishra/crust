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

use crate::manifest::Manifest;

/// The Rust target a browser runs.
pub const TARGET: &str = "wasm32-unknown-unknown";

/// Builds `build/web/`: the WebAssembly module, its JavaScript, a page that
/// loads them, and the app's assets.
pub fn build(root: &Path, spec: &Manifest, release: bool) -> Result<PathBuf> {
    crate::toolchain::ensure_target(TARGET)?;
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

    ensure_wasm_bindgen(root)?;

    // wasm-bindgen writes the module and the JavaScript that starts it.
    let status = crate::toolchain::tool("wasm-bindgen")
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

    stage_page_and_extras(root, &out_dir, spec)?;
    crate::copy_assets(root, spec, &out_dir)?;
    Ok(out_dir)
}

/// Writes the page and copies everything else the build ships with.
///
/// A project can own its page: `crust create . --platforms web` writes one
/// into `web/`, and anything there is used as it is.
///
/// Everything else in `web/` ships beside the app whether or not the page is a
/// custom one — a serverless function, a hosting config, robots.txt, a
/// favicon. Requiring an `index.html` before any of that would copy meant
/// owning a page you only wanted the generated one of, and watching it go
/// stale, so projects reached for a script instead. `web/` is simply "what
/// else goes in the build".
fn stage_page_and_extras(root: &Path, out_dir: &Path, spec: &Manifest) -> Result<()> {
    let web = root.join("web");
    let custom = web.join("index.html");
    if custom.is_file() {
        std::fs::copy(&custom, out_dir.join("index.html"))?;
    } else {
        std::fs::write(out_dir.join("index.html"), page(spec))?;
    }

    for entry in std::fs::read_dir(&web).into_iter().flatten().flatten() {
        let name = entry.file_name();
        if name == "index.html" {
            continue;
        }
        crate::copy_recursive(&entry.path(), &out_dir.join(name))?;
    }
    Ok(())
}

/// The page that loads the app.
///
/// What happens before WebAssembly arrives is the first thing anybody sees, so
/// this page is built around three rules.
///
/// **No white flash.** A browser paints the page before the app exists, and a
/// dark app that starts as a white rectangle looks broken. The backdrop
/// follows the browser's colour scheme, and `crust: web: background:` in
/// crust.yaml sets it exactly.
///
/// **Nothing to read.** A page that says "Loading…" is a page apologising for
/// itself. There is a mark, and it only appears if the wait is long enough to
/// notice — a load that finishes in half a second shows nothing at all, which
/// is the point.
///
/// **It leaves properly.** The mark fades rather than vanishing, so the app
/// appearing reads as one movement.
fn page(spec: &Manifest) -> String {
    let web = spec.crust.as_ref().and_then(|c| c.web.as_ref());
    let title = web
        .and_then(|w| w.title.clone())
        .or_else(|| spec.description.clone())
        .unwrap_or_else(|| spec.name.clone());
    // Neutral enough to sit under anything, and close enough to a typical dark
    // app that the hand-off is not a jolt.
    let light = web.and_then(|w| w.background.clone()).unwrap_or_else(|| "#ffffff".into());
    let dark = web
        .and_then(|w| w.background_dark.clone())
        .or_else(|| web.and_then(|w| w.background.clone()))
        .unwrap_or_else(|| "#0b0f14".into());

    format!(
        r#"<!doctype html>
<html lang="en">
  <head>
    <meta charset="utf-8" />
    <meta name="viewport" content="width=device-width, initial-scale=1, viewport-fit=cover" />
    <meta name="theme-color" content="{light}" media="(prefers-color-scheme: light)" />
    <meta name="theme-color" content="{dark}" media="(prefers-color-scheme: dark)" />
    <title>{title}</title>
    <style>
      /* No `color-scheme` here. A canvas app has no form controls or scrollbars
         to theme, and declaring one makes the browser paint the sliver at the
         edge of the canvas in its light default — a glaring one-pixel border
         around the whole page. */
      html, body {{ margin: 0; height: 100%; background: {light}; overflow: hidden; }}
      @media (prefers-color-scheme: dark) {{
        html, body {{ background: {dark}; }}
      }}
      /* No width or height here. winit sizes the canvas itself, in CSS pixels,
         to match the backing store it renders into. Forcing 100vw/100vh on top
         of that stretches the canvas a fraction off its own pixels, and the
         interpolation shows as a one-pixel fringe around the whole page. */
      canvas {{ display: block; touch-action: none; }}

      /* Held back, so a quick load never shows it. */
      #loading {{
        position: fixed; inset: 0; display: grid; place-items: center;
        opacity: 0; pointer-events: none;
        animation: crust-in .4s ease .5s forwards;
      }}
      #loading span {{
        width: 26px; height: 26px; border-radius: 50%;
        border: 2px solid currentColor; border-right-color: transparent;
        color: #80868f; animation: crust-spin .8s linear infinite;
      }}
      #loading.ready {{ animation: none; opacity: 0; transition: opacity .3s ease; }}
      @keyframes crust-in {{ to {{ opacity: 1; }} }}
      @keyframes crust-spin {{ to {{ transform: rotate(1turn); }} }}
      @media (prefers-reduced-motion: reduce) {{
        #loading span {{ animation: none; border-right-color: currentColor; opacity: .35; }}
      }}
    </style>
  </head>
  <body>
    <div id="loading"><span></span></div>
    <script type="module">
      import init from './app.js';
      init().then(() => {{
        const mark = document.getElementById('loading');
        if (!mark) return;
        mark.classList.add('ready');
        mark.addEventListener('transitionend', () => mark.remove(), {{ once: true }});
        // The transition never fires if the mark was still invisible.
        setTimeout(() => mark.remove(), 400);
      }});
    </script>
  </body>
</html>
"#,
        title = html_escape(&title),
        light = html_escape(&light),
        dark = html_escape(&dark),
    )
}

fn html_escape(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

/// The wasm-bindgen the app was compiled against, read from its lockfile.
///
/// The command and the crate have to be the exact same version: wasm-bindgen
/// refuses to process a module built by a different one, and says so in a wall
/// of text about schema versions. The lockfile is the only place that knows
/// which one was compiled in, which is why this is checked after the build
/// rather than before it.
pub fn required_wasm_bindgen(lockfile: &str) -> Option<String> {
    let mut lines = lockfile.lines();
    while let Some(line) = lines.next() {
        if line.trim() != r#"name = "wasm-bindgen""# {
            continue;
        }
        for line in lines.by_ref() {
            let line = line.trim();
            if let Some(version) = line.strip_prefix("version = ") {
                return Some(version.trim_matches('"').to_string());
            }
            // Past the end of this entry without a version: give up rather
            // than report the next package's.
            if line.starts_with("[[package]]") {
                break;
            }
        }
        break;
    }
    None
}

/// The version `wasm-bindgen --version` reports, if it is installed at all.
fn installed_wasm_bindgen() -> Option<String> {
    let output = crate::toolchain::tool("wasm-bindgen").arg("--version").output().ok()?;
    if !output.status.success() {
        return None;
    }
    // "wasm-bindgen 0.2.128"
    String::from_utf8_lossy(&output.stdout).split_whitespace().nth(1).map(str::to_string)
}

/// Installs the wasm-bindgen command this app needs, if it is not already the
/// one installed.
fn ensure_wasm_bindgen(root: &Path) -> Result<()> {
    let required = std::fs::read_to_string(root.join("Cargo.lock"))
        .ok()
        .as_deref()
        .and_then(required_wasm_bindgen);
    let installed = installed_wasm_bindgen();

    match (&required, &installed) {
        (Some(required), Some(installed)) if required == installed => return Ok(()),
        // Nothing in the lockfile to check against — anything installed will
        // have to do, and failing here would be worse than letting it try.
        (None, Some(_)) => return Ok(()),
        (Some(required), Some(installed)) => println!(
            "This app was built with wasm-bindgen {required}, and {installed} is installed. 
             Installing {required}, because the two have to match."
        ),
        _ => println!("Installing wasm-bindgen, which turns the build into something a page can load..."),
    }

    // The project publishes a built binary for every platform it supports, and
    // taking it turns this from a five-minute compile into a download. That
    // matters most where it hurts most: a hosting provider's build, which pays
    // the cost on every deploy and may give up before `cargo install` finishes.
    if let Some(required) = &required {
        match fetch_wasm_bindgen(required) {
            Ok(()) => return Ok(()),
            Err(error) => println!("  could not fetch a built one ({error}); compiling it instead"),
        }
    }

    let mut cargo = crate::toolchain::cargo();
    cargo.args(["install", "wasm-bindgen-cli", "--locked"]);
    if let Some(required) = &required {
        cargo.args(["--version", required]);
    }
    let status = cargo.status().context("failed to run cargo install")?;
    if !status.success() {
        bail!(
            "installing wasm-bindgen-cli{} failed",
            required.map(|v| format!(" {v}")).unwrap_or_default()
        );
    }
    Ok(())
}

/// Downloads the published `wasm-bindgen` for this platform and puts it where
/// [`crate::toolchain::tool`] will find it.
fn fetch_wasm_bindgen(version: &str) -> Result<()> {
    let triple = crate::toolchain::release_triple();
    let stem = format!("wasm-bindgen-{version}-{triple}");
    let url = format!("https://github.com/wasm-bindgen/wasm-bindgen/releases/download/{version}/{stem}.tar.gz");
    let into = crate::toolchain::tool_dir().context("nowhere to put it: this SDK has no toolchain cache")?;

    let work = into.join(".wasm-bindgen-download");
    let _ = std::fs::remove_dir_all(&work);
    std::fs::create_dir_all(&work)?;
    let archive = work.join("wasm-bindgen.tar.gz");
    crate::toolchain::download(&url, &archive)?;

    // `tar` is on Windows 10 and later as well as every Unix, and unpacking a
    // .tar.gz in process would mean another dependency for one file.
    let status = Command::new("tar")
        .arg("xzf")
        .arg(&archive)
        .arg("-C")
        .arg(&work)
        .status()
        .context("failed to run tar")?;
    if !status.success() {
        bail!("tar could not unpack {}", archive.display());
    }

    let name = crate::toolchain::exe_name("wasm-bindgen");
    let from = work.join(&stem).join(&name);
    let from = if from.is_file() { from } else { work.join(&name) };
    if !from.is_file() {
        bail!("the archive did not contain {name}");
    }
    std::fs::copy(&from, into.join(&name)).with_context(|| format!("installing {name}"))?;
    let _ = std::fs::remove_dir_all(&work);
    Ok(())
}

/// A browser has no fonts to lend an app that draws its own text, so a web
/// build needs one of its own.
fn ensure_font(root: &Path, spec: &Manifest) -> Result<()> {
    if spec.has_fonts() {
        return Ok(());
    }
    let _ = root;
    bail!(
        "a web app has to bring its own font, because a browser will not lend it one.\n       \
         Add one to crust.yaml:\n\n         \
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

    fn scratch(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("crust-web-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// A crust.yaml on disk, since that is the only way to make a Manifest.
    fn manifest_in(root: &std::path::Path) -> Manifest {
        std::fs::write(root.join("crust.yaml"), "name: demo
description: A demo app.
version: 1.0.0
").unwrap();
        Manifest::load(root).expect("a manifest")
    }

    #[test]
    fn the_wasm_bindgen_version_comes_from_the_lockfile() {
        // The command and the crate must be the same version or wasm-bindgen
        // refuses the module. The lockfile is the only thing that knows which
        // one was compiled in.
        let lock = "[[package]]
name = \"wasm-bindgen\"
version = \"0.2.128\"
source = \"registry+https://github.com/rust-lang/crates.io-index\"
";
        assert_eq!(required_wasm_bindgen(lock).as_deref(), Some("0.2.128"));
    }

    #[test]
    fn the_near_misses_in_a_lockfile_are_not_mistaken_for_it() {
        // `wasm-bindgen-futures` and `wasm-bindgen-backend` sit right beside
        // it and carry their own versions; taking one of those would install a
        // command that cannot read the module.
        let lock = "[[package]]
name = \"wasm-bindgen-futures\"
version = \"0.4.51\"

[[package]]
name = \"wasm-bindgen\"
version = \"0.2.128\"

[[package]]
name = \"wasm-bindgen-backend\"
version = \"0.2.128\"
";
        assert_eq!(required_wasm_bindgen(lock).as_deref(), Some("0.2.128"));

        // And an entry with no version at all does not borrow the next one's.
        let lock = "[[package]]
name = \"wasm-bindgen\"

[[package]]
name = \"zzz\"
version = \"9.9.9\"
";
        assert_eq!(required_wasm_bindgen(lock), None);
    }

    #[test]
    fn a_lockfile_without_wasm_bindgen_asks_for_nothing() {
        // A project that does not build for the web has no opinion, and
        // guessing one would install something for no reason.
        assert_eq!(required_wasm_bindgen("[[package]]
name = \"serde\"
version = \"1.0.0\"
"), None);
        assert_eq!(required_wasm_bindgen(""), None);
    }

    #[test]
    fn the_real_lockfile_agrees_with_what_is_installed_here() {
        // This repository's own lockfile, so the parser is read against the
        // thing it actually parses rather than a handwritten sample.
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..");
        let lock = std::fs::read_to_string(root.join("Cargo.lock")).expect("the workspace lockfile");
        let version = required_wasm_bindgen(&lock).expect("crust depends on wasm-bindgen");
        assert!(version.starts_with("0.2."), "{version}");
    }

    #[test]
    fn a_project_with_nothing_in_web_still_gets_a_page() {
        let root = scratch("plain");
        let out = root.join("out");
        std::fs::create_dir_all(&out).unwrap();
        let spec = manifest_in(&root);
        stage_page_and_extras(&root, &out, &spec).unwrap();
        let page = std::fs::read_to_string(out.join("index.html")).unwrap();
        assert!(page.contains("app.js"), "the generated page loads the app: {page}");
    }

    #[test]
    fn web_ships_what_is_in_it_without_taking_over_the_page() {
        // The gap this closes: shipping one extra file used to mean owning an
        // index.html as well, and a hand-copied page goes stale the moment the
        // generated one improves. Projects reached for a build script instead.
        let root = scratch("extras");
        let web = root.join("web");
        std::fs::create_dir_all(web.join("api")).unwrap();
        std::fs::write(web.join("api").join("hello.mjs"), "export default () => {}").unwrap();
        std::fs::write(web.join("robots.txt"), "User-agent: *").unwrap();
        let out = root.join("out");
        std::fs::create_dir_all(&out).unwrap();

        let spec = manifest_in(&root);
        stage_page_and_extras(&root, &out, &spec).unwrap();

        // The page is still the generated one.
        let page = std::fs::read_to_string(out.join("index.html")).unwrap();
        assert!(page.contains("app.js"), "{page}");
        // And the extras came too, nested folders included.
        assert_eq!(
            std::fs::read_to_string(out.join("api").join("hello.mjs")).unwrap(),
            "export default () => {}"
        );
        assert_eq!(std::fs::read_to_string(out.join("robots.txt")).unwrap(), "User-agent: *");
    }

    #[test]
    fn a_custom_page_is_used_as_it_is_and_still_brings_its_neighbours() {
        let root = scratch("custom");
        let web = root.join("web");
        std::fs::create_dir_all(&web).unwrap();
        std::fs::write(web.join("index.html"), "<!doctype html><title>mine</title>").unwrap();
        std::fs::write(web.join("vercel.json"), "{}").unwrap();
        let out = root.join("out");
        std::fs::create_dir_all(&out).unwrap();

        let spec = manifest_in(&root);
        stage_page_and_extras(&root, &out, &spec).unwrap();

        assert_eq!(
            std::fs::read_to_string(out.join("index.html")).unwrap(),
            "<!doctype html><title>mine</title>",
            "a custom page is used as it is"
        );
        assert_eq!(std::fs::read_to_string(out.join("vercel.json")).unwrap(), "{}");
    }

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
