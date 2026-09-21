//! The attached development session: `crust run` stays connected to the app and
//! forwards single-key commands to it, like `flutter run`.
//!
//! The app opens a control port (see `crust::devtools`) and prints it; this
//! module connects, prints the key help, and turns keystrokes — or lines piped
//! in by an editor — into commands.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};

use anyhow::{Context, Result};
use serde_json::{json, Value};

/// A connection to a running app's control port.
pub struct Session {
    stream: TcpStream,
    reader: BufReader<TcpStream>,
    next_id: u64,
}

impl Session {
    pub fn connect(port: u16) -> Result<Session> {
        let stream = TcpStream::connect(("127.0.0.1", port))
            .with_context(|| format!("could not reach the app on port {port}"))?;
        stream.set_read_timeout(Some(Duration::from_secs(10)))?;
        let reader = BufReader::new(stream.try_clone()?);
        Ok(Session { stream, reader, next_id: 0 })
    }

    /// Sends one command and waits for the answer.
    pub fn call(&mut self, command: &str, extra: Value) -> Result<Value> {
        self.next_id += 1;
        let mut request = json!({"id": self.next_id, "command": command});
        if let (Some(request), Some(extra)) = (request.as_object_mut(), extra.as_object()) {
            for (key, value) in extra {
                request.insert(key.clone(), value.clone());
            }
        }
        writeln!(self.stream, "{request}")?;
        let mut line = String::new();
        self.reader.read_line(&mut line).context("the app closed the connection")?;
        let response: Value = serde_json::from_str(line.trim()).context("the app sent something unexpected")?;
        if response["ok"] == Value::Bool(false) {
            anyhow::bail!("{}", response["error"].as_str().unwrap_or("the command failed"));
        }
        Ok(response["result"].clone())
    }
}

/// What the key loop decided to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    /// Keep going.
    Continue,
    /// Rebuild the app and start it again (`r`).
    Rebuild,
    /// Stop the session (`q`).
    Quit,
}

/// Asks the app what it would like to keep, and writes it where the next run
/// will find it. Returns the file, or `None` when there was nothing to keep.
///
/// Crust apps are compiled, so a reload is a new program: state survives by
/// being saved and handed back, not by staying in memory. Widgets choose what
/// is worth keeping by implementing `State::save`.
pub fn save_state(session: &mut Session, root: &Path) -> Option<PathBuf> {
    // The first ask turns the collecting on; the answer comes with the frame
    // after that.
    let first = session.call("save_state", json!({})).ok()?;
    let saved = if first["ready"] == Value::Bool(true) {
        first["state"].clone()
    } else {
        std::thread::sleep(Duration::from_millis(120));
        session.call("save_state", json!({})).ok()?["state"].clone()
    };
    let map = saved.as_object()?;
    if map.is_empty() {
        return None;
    }
    let path = root.join(".crust").join("reload_state.json");
    std::fs::create_dir_all(path.parent()?).ok()?;
    std::fs::write(&path, serde_json::to_string(&saved).ok()?).ok()?;
    Some(path)
}

/// Handles one key press. Returns what the caller should do next.
pub fn handle_key(key: char, session: &mut Session) -> Action {
    let result = match key {
        'r' => return Action::Rebuild,
        'R' => session.call("hot_restart", json!({})).map(|_| "Restarted: widget state was reset.".to_string()),
        'p' => toggle(session, "debug_paint", "Debug paint"),
        'P' => toggle(session, "performance_overlay", "Performance overlay"),
        'I' | 'i' => toggle(session, "inspector", "Widget inspector"),
        'b' => toggle(session, "repaint_rainbow", "Repaint rainbow"),
        'S' => toggle(session, "slow_animations", "Slow animations"),
        't' | 'w' => session.call("dump_tree", json!({})).map(|v| v["tree"].as_str().unwrap_or_default().to_string()),
        'f' => session.call("frame_stats", json!({})).map(|v| {
            let fps = v["fps"].as_f64().unwrap_or(0.0);
            let line = format!(
                "{fps:.0} fps · build {:.1} ms · paint {:.1} ms · {} slow frames of the last 120",
                v["build_ms"].as_f64().unwrap_or(0.0),
                v["paint_ms"].as_f64().unwrap_or(0.0),
                v["slow_frames"].as_u64().unwrap_or(0),
            );
            // A low rate is usually an app with nothing to do, not a slow one.
            if fps < 10.0 {
                format!("{line}
  (frames are only drawn when something changes)")
            } else {
                line
            }
        }),
        'l' => session.call("selection", json!({})).map(|v| v["selection"].as_str().unwrap_or_default().to_string()),
        'W' => session.call("windows", json!({})).map(|v| {
            let windows = v["windows"].as_array().cloned().unwrap_or_default();
            let lines: Vec<String> = windows
                .iter()
                .map(|w| format!("  window {} · {:.0} Hz {}", w["id"], w["refresh_rate"].as_f64().unwrap_or(0.0), w["arguments"]))
                .collect();
            format!("{} window(s):\n{}", windows.len(), lines.join("\n"))
        }),
        'h' | '?' => {
            print_help();
            return Action::Continue;
        }
        'q' => {
            let _ = session.call("quit", json!({}));
            return Action::Quit;
        }
        _ => return Action::Continue,
    };
    match result {
        Ok(message) if !message.is_empty() => println!("{message}"),
        Ok(_) => {}
        Err(e) => println!("crust: {e}"),
    }
    Action::Continue
}

fn toggle(session: &mut Session, flag: &str, label: &str) -> Result<String> {
    let result = session.call("toggle", json!({"flag": flag}))?;
    let on = result["value"].as_bool().unwrap_or(false);
    Ok(format!("{label}: {}", if on { "on" } else { "off" }))
}

pub fn print_help() {
    println!(
        "\nKeys:\n  \
         r  Hot reload: rebuild the changed code, keeping the app's state\n  \
         R  Hot restart: reset widget state instantly (no rebuild)\n  \
         p  Debug paint (outline every widget)      P  Performance overlay\n  \
         i  Widget inspector (tap to select)        b  Repaint rainbow\n  \
         S  Slow animations                         t  Dump the widget tree\n  \
         f  Frame statistics                        l  Show the selected widget\n  \
         W  List windows                            h  This help\n  \
         q  Quit\n"
    );
}

/// The port an app printed, if this line announces one.
pub fn parse_port(line: &str) -> Option<u16> {
    let rest = line.split("devtools listening on 127.0.0.1:").nth(1)?;
    let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
    digits.parse().ok()
}

/// Reads key presses (or piped bytes, when an editor drives the session).
pub fn key_reader() -> Receiver<char> {
    let (sender, receiver) = mpsc::channel();
    std::thread::spawn(move || {
        let mut stdin = std::io::stdin();
        let mut buffer = [0u8; 1];
        while let Ok(1) = stdin.read(&mut buffer) {
            let key = buffer[0] as char;
            if key != '\n' && key != '\r' && sender.send(key).is_err() {
                return;
            }
        }
    });
    receiver
}

/// Watches the project's Rust sources and reports when one changes.
pub struct Watcher {
    root: PathBuf,
    seen: Vec<(PathBuf, SystemTime)>,
    last_check: Instant,
}

impl Watcher {
    pub fn new(root: &Path) -> Watcher {
        let mut watcher = Watcher { root: root.to_path_buf(), seen: Vec::new(), last_check: Instant::now() };
        watcher.seen = watcher.scan();
        watcher
    }

    fn scan(&self) -> Vec<(PathBuf, SystemTime)> {
        let mut out = Vec::new();
        for folder in ["lib", "test"] {
            collect_sources(&self.root.join(folder), &mut out);
        }
        out
    }

    /// Whether any source changed since the last call. Checked often: the wait
    /// between saving a file and seeing the change is part of the reload.
    pub fn changed(&mut self) -> bool {
        if self.last_check.elapsed() < Duration::from_millis(120) {
            return false;
        }
        self.last_check = Instant::now();
        let current = self.scan();
        let changed = current != self.seen;
        self.seen = current;
        changed
    }
}

fn collect_sources(dir: &Path, out: &mut Vec<(PathBuf, SystemTime)>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_sources(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            if let Ok(modified) = entry.metadata().and_then(|m| m.modified()) {
                out.push((path, modified));
            }
        }
    }
    out.sort();
}

/// Forwards a child process's output to our own, and tells us the control port
/// as soon as the app prints it.
pub fn forward_output(
    reader: impl Read + Send + 'static,
    port: Arc<std::sync::Mutex<Option<u16>>>,
    finished: Arc<AtomicBool>,
) {
    std::thread::spawn(move || {
        let reader = BufReader::new(reader);
        for line in reader.lines().map_while(Result::ok) {
            if let Some(found) = parse_port(&line) {
                *port.lock().unwrap() = Some(found);
                continue;
            }
            println!("{line}");
        }
        finished.store(true, Ordering::Relaxed);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_port_the_app_printed() {
        assert_eq!(parse_port("crust: devtools listening on 127.0.0.1:52344"), Some(52344));
        assert_eq!(parse_port("I/crust: crust: devtools listening on 127.0.0.1:1234 "), Some(1234));
        assert_eq!(parse_port("nothing here"), None);
        assert_eq!(parse_port("devtools listening on 127.0.0.1:not-a-port"), None);
    }

    /// A stand-in for a running app: answers every command the way the real
    /// control port does, and remembers what it was asked.
    fn fake_app() -> (u16, std::sync::mpsc::Receiver<String>) {
        let listener = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let port = listener.local_addr().unwrap().port();
        let (sender, received) = mpsc::channel();
        std::thread::spawn(move || {
            let (stream, _) = listener.accept().unwrap();
            let reader = BufReader::new(stream.try_clone().unwrap());
            let mut writer = stream;
            for line in reader.lines().map_while(Result::ok) {
                let request: Value = serde_json::from_str(&line).unwrap();
                let command = request["command"].as_str().unwrap_or_default().to_string();
                if sender.send(command.clone()).is_err() {
                    return;
                }
                let result = match command.as_str() {
                    "toggle" => json!({"flag": request["flag"], "value": true}),
                    "dump_tree" => json!({"tree": "App\n  Text"}),
                    "frame_stats" => json!({"fps": 120.0, "build_ms": 1.5, "paint_ms": 0.5, "slow_frames": 2}),
                    "windows" => json!({"windows": [{"id": 1, "refresh_rate": 120.0, "arguments": ""}]}),
                    _ => json!({}),
                };
                writeln!(writer, "{}", json!({"ok": true, "result": result})).unwrap();
            }
        });
        (port, received)
    }

    #[test]
    fn keys_drive_the_running_app() {
        let (port, asked) = fake_app();
        let mut session = Session::connect(port).unwrap();

        assert_eq!(handle_key('p', &mut session), Action::Continue);
        assert_eq!(asked.recv().unwrap(), "toggle");
        assert_eq!(handle_key('R', &mut session), Action::Continue);
        assert_eq!(asked.recv().unwrap(), "hot_restart");
        assert_eq!(handle_key('t', &mut session), Action::Continue);
        assert_eq!(asked.recv().unwrap(), "dump_tree");
        assert_eq!(handle_key('f', &mut session), Action::Continue);
        assert_eq!(asked.recv().unwrap(), "frame_stats");
        assert_eq!(handle_key('W', &mut session), Action::Continue);
        assert_eq!(asked.recv().unwrap(), "windows");

        // Help and unknown keys are handled here, without troubling the app.
        assert_eq!(handle_key('h', &mut session), Action::Continue);
        assert_eq!(handle_key('z', &mut session), Action::Continue);
        // `r` rebuilds, so it never reaches the app that is about to be replaced.
        assert_eq!(handle_key('r', &mut session), Action::Rebuild);
        assert_eq!(handle_key('q', &mut session), Action::Quit);
        assert_eq!(asked.recv().unwrap(), "quit");
    }

    #[test]
    fn watches_only_rust_sources() {
        let dir = std::env::temp_dir().join(format!("crust-watch-{}", std::process::id()));
        let lib = dir.join("lib");
        std::fs::create_dir_all(&lib).unwrap();
        std::fs::write(lib.join("main.rs"), "fn main() {}").unwrap();
        std::fs::write(lib.join("notes.txt"), "ignored").unwrap();

        let mut watcher = Watcher::new(&dir);
        watcher.last_check = Instant::now() - Duration::from_secs(1);
        assert!(!watcher.changed(), "nothing has changed yet");

        std::thread::sleep(Duration::from_millis(20));
        std::fs::write(lib.join("main.rs"), "fn main() { /* edited */ }").unwrap();
        watcher.last_check = Instant::now() - Duration::from_secs(1);
        assert!(watcher.changed(), "the edit should be noticed");

        std::fs::write(lib.join("notes.txt"), "still ignored").unwrap();
        watcher.last_check = Instant::now() - Duration::from_secs(1);
        assert!(!watcher.changed(), "only Rust sources matter");
        let _ = std::fs::remove_dir_all(dir);
    }
}
