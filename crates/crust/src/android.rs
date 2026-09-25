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

/// `startActivity(new Intent(ACTION_VIEW, Uri.parse(url)))` — whatever the
/// phone has registered for the link opens it.
pub(crate) fn open_url(url: &str) -> bool {
    with_activity(|env, activity| {
        let text = env.new_string(url)?;
        let uri = env
            .call_static_method("android/net/Uri", "parse", "(Ljava/lang/String;)Landroid/net/Uri;", &[(&text).into()])?
            .l()?;
        let action = env.new_string("android.intent.action.VIEW")?;
        let intent = env.new_object(
            "android/content/Intent",
            "(Ljava/lang/String;Landroid/net/Uri;)V",
            &[(&action).into(), (&uri).into()],
        )?;
        // The activity is not the one starting the task, so the link needs a
        // task of its own.
        env.call_method(&intent, "addFlags", "(I)Landroid/content/Intent;", &[0x1000_0000i32.into()])?;
        env.call_method(activity, "startActivity", "(Landroid/content/Intent;)V", &[(&intent).into()])?;
        Ok(())
    })
    .is_some()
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

/// One locked window buffer, as `ANativeWindow_lock` fills it in.
#[repr(C)]
struct WindowBuffer {
    width: i32,
    height: i32,
    /// The row length in *pixels*, which can be larger than the width.
    stride: i32,
    format: i32,
    bits: *mut c_void,
    reserved: [u32; 6],
}

#[link(name = "android")]
extern "C" {
    fn ANativeWindow_setBuffersGeometry(window: *mut c_void, width: i32, height: i32, format: i32) -> c_int;
    fn ANativeWindow_lock(window: *mut c_void, buffer: *mut WindowBuffer, bounds: *mut c_void) -> c_int;
    fn ANativeWindow_unlockAndPost(window: *mut c_void) -> c_int;
}

/// `WINDOW_FORMAT_RGBX_8888`: red, green, blue, unused — one byte each, in that
/// order, which is exactly how a painted frame already sits in memory.
const FORMAT_RGBX_8888: i32 = 2;
/// `WINDOW_FORMAT_RGBA_8888`: the same layout, with the alpha byte honoured.
const FORMAT_RGBA_8888: i32 = 1;

thread_local! {
    /// The size the window's buffers were last asked for, so the geometry is
    /// only set when it actually changes.
    static GEOMETRY: std::cell::Cell<(i32, i32)> = const { std::cell::Cell::new((0, 0)) };
}

fn native_window(window: &winit::window::Window) -> Option<*mut c_void> {
    use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
    match window.window_handle().ok()?.as_raw() {
        RawWindowHandle::AndroidNdk(handle) => Some(handle.a_native_window.as_ptr()),
        _ => None,
    }
}

/// Puts a painted frame on the screen, and says whether it managed to.
///
/// The portable path copies the frame into a screen-sized buffer of its own,
/// converts every pixel into it, and then converts every pixel again on the way
/// to the window — three passes over ten megabytes, every frame. A frame is
/// already in the layout the window wants, so here each row is one copy.
pub(crate) fn present(window: &winit::window::Window, pixels: &[u8], width: u32, height: u32) -> bool {
    let Some(native) = native_window(window) else { return false };
    let (w, h) = (width as i32, height as i32);
    if w <= 0 || h <= 0 {
        return false;
    }
    unsafe {
        if GEOMETRY.with(|g| g.get()) != (w, h) {
            if ANativeWindow_setBuffersGeometry(native, w, h, FORMAT_RGBX_8888) != 0 {
                return false;
            }
            GEOMETRY.with(|g| g.set((w, h)));
        }
        let mut buffer = WindowBuffer {
            width: 0,
            height: 0,
            stride: 0,
            format: 0,
            bits: std::ptr::null_mut(),
            reserved: [0; 6],
        };
        // The window is not always ready — it is being resized, or the activity
        // is going away — and then the frame is simply dropped.
        if ANativeWindow_lock(native, &mut buffer, std::ptr::null_mut()) != 0 {
            return false;
        }
        let usable = matches!(buffer.format, FORMAT_RGBX_8888 | FORMAT_RGBA_8888)
            && !buffer.bits.is_null()
            && buffer.stride >= buffer.width;
        if !usable {
            ANativeWindow_unlockAndPost(native);
            // A window that hands back some other layout is left to the
            // portable path, which converts pixel by pixel.
            GEOMETRY.with(|g| g.set((0, 0)));
            return false;
        }
        let rows = buffer.height.min(h).max(0) as usize;
        let row_pixels = buffer.width.min(w).max(0) as usize;
        let src_row = width as usize * 4;
        let dst_row = buffer.stride as usize * 4;
        for y in 0..rows {
            let src = pixels.as_ptr().add(y * src_row);
            let dst = (buffer.bits as *mut u8).add(y * dst_row);
            std::ptr::copy_nonoverlapping(src, dst, row_pixels * 4);
        }
        ANativeWindow_unlockAndPost(native);
    }
    true
}
