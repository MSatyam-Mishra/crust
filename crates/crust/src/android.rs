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

// ---------------------------------------------------------------------------
// Clipboard (android.content.ClipboardManager, over JNI)
// ---------------------------------------------------------------------------

use jni::objects::{JObject, JString};
use jni::JNIEnv;

/// Runs `f` with a JNI environment attached and the activity as a `Context`.
/// Returns `None` if the VM is unavailable or Java threw.
fn with_activity<T>(f: impl FnOnce(&mut JNIEnv, &JObject) -> jni::errors::Result<T>) -> Option<T> {
    let app = APP.get()?;
    let vm = unsafe { jni::JavaVM::from_raw(app.vm_as_ptr().cast()) }.ok()?;
    let mut env = vm.attach_current_thread().ok()?;
    let activity = unsafe { JObject::from_raw(app.activity_as_ptr().cast()) };
    let result = f(&mut env, &activity);
    if result.is_err() {
        // Leave the thread clean for the next call.
        let _ = env.exception_clear();
    }
    result.ok()
}

/// `context.getSystemService("clipboard")`.
fn clipboard_manager<'a>(env: &mut JNIEnv<'a>, activity: &JObject) -> jni::errors::Result<JObject<'a>> {
    let name = env.new_string("clipboard")?;
    env.call_method(activity, "getSystemService", "(Ljava/lang/String;)Ljava/lang/Object;", &[(&name).into()])?.l()
}

pub(crate) fn set_clipboard(text: &str) {
    with_activity(|env, activity| {
        let manager = clipboard_manager(env, activity)?;
        let label = env.new_string("crust")?;
        let value = env.new_string(text)?;
        let clip = env
            .call_static_method(
                "android/content/ClipData",
                "newPlainText",
                "(Ljava/lang/CharSequence;Ljava/lang/CharSequence;)Landroid/content/ClipData;",
                &[(&label).into(), (&value).into()],
            )?
            .l()?;
        env.call_method(&manager, "setPrimaryClip", "(Landroid/content/ClipData;)V", &[(&clip).into()])?;
        Ok(())
    });
}

pub(crate) fn get_clipboard() -> Option<String> {
    with_activity(|env, activity| {
        let manager = clipboard_manager(env, activity)?;
        let clip = env.call_method(&manager, "getPrimaryClip", "()Landroid/content/ClipData;", &[])?.l()?;
        if clip.is_null() {
            return Ok(None);
        }
        if env.call_method(&clip, "getItemCount", "()I", &[])?.i()? < 1 {
            return Ok(None);
        }
        let item = env
            .call_method(&clip, "getItemAt", "(I)Landroid/content/ClipData$Item;", &[0i32.into()])?
            .l()?;
        // coerceToText turns URIs and intents into something displayable too.
        let text = env
            .call_method(
                &item,
                "coerceToText",
                "(Landroid/content/Context;)Ljava/lang/CharSequence;",
                &[activity.into()],
            )?
            .l()?;
        if text.is_null() {
            return Ok(None);
        }
        let string = env.call_method(&text, "toString", "()Ljava/lang/String;", &[])?.l()?;
        Ok(Some(env.get_string(&JString::from(string))?.into()))
    })
    .flatten()
}

/// Shows or hides the on-screen keyboard, and starts the conversation with
/// whatever input method is in use (see `ime_android`).
pub(crate) fn set_input_method(shown: bool) {
    crate::ime_android::set_shown(shown);
}

/// What the keyboard has done since the last frame.
pub(crate) fn take_ime_events() -> Vec<crate::input::ImeEvent> {
    crate::ime_android::take_events()
}
