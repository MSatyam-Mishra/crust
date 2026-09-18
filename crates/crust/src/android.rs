//! Android support: the app handle passed to `android_main`, and logging to logcat.
//!
//! You normally don't use this directly — mark your `main` with `#[crust::main]`
//! and `crust build android` / `crust run -d android` take care of the rest.

use std::ffi::CString;
use std::os::raw::{c_char, c_int, c_void};
use std::sync::OnceLock;

pub use winit::platform::android::activity::AndroidApp;

static APP: OnceLock<AndroidApp> = OnceLock::new();

#[link(name = "log")]
extern "C" {
    fn __android_log_write(prio: c_int, tag: *const c_char, text: *const c_char) -> c_int;
}

extern "C" {
    fn pipe(fds: *mut c_int) -> c_int;
    fn dup2(old: c_int, new: c_int) -> c_int;
    fn read(fd: c_int, buf: *mut c_void, count: usize) -> isize;
}

const ANDROID_LOG_INFO: c_int = 4;
const ANDROID_LOG_ERROR: c_int = 6;

fn write_log(priority: c_int, message: &str) {
    let tag = CString::new("crust").unwrap();
    let text = CString::new(message.replace('\0', " ")).unwrap_or_default();
    unsafe {
        __android_log_write(priority, tag.as_ptr(), text.as_ptr());
    }
}

/// Writes an error line to logcat under the `crust` tag.
pub fn log(message: &str) {
    write_log(ANDROID_LOG_ERROR, message);
}

/// Sends the app's stdout and stderr (`println!`, Dart-style `print`) to logcat,
/// where `crust run` and `crust logs` show them.
fn redirect_stdio() {
    let mut fds = [0 as c_int; 2];
    unsafe {
        if pipe(fds.as_mut_ptr()) != 0 {
            return;
        }
        dup2(fds[1], 1);
        dup2(fds[1], 2);
    }
    let read_fd = fds[0];
    let _ = std::thread::Builder::new().name("crust-stdio".into()).spawn(move || {
        let mut pending: Vec<u8> = Vec::new();
        let mut buf = [0u8; 1024];
        loop {
            let n = unsafe { read(read_fd, buf.as_mut_ptr() as *mut c_void, buf.len()) };
            if n <= 0 {
                break;
            }
            pending.extend_from_slice(&buf[..n as usize]);
            while let Some(i) = pending.iter().position(|b| *b == b'\n') {
                let line: Vec<u8> = pending.drain(..=i).collect();
                write_log(ANDROID_LOG_INFO, String::from_utf8_lossy(&line[..line.len() - 1]).trim_end_matches('\r'));
            }
        }
    });
}

/// Called from the generated `android_main` before the app's `main` runs.
#[doc(hidden)]
pub fn set_app(app: AndroidApp) {
    let _ = APP.set(app);
    redirect_stdio();
    std::panic::set_hook(Box::new(|info| log(&format!("panic: {info}"))));
}

pub(crate) fn app() -> AndroidApp {
    APP.get().cloned().expect("crust: no AndroidApp; mark your `fn main` with #[crust::main]")
}
