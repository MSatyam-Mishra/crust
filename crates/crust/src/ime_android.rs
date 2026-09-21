//! The Android input method bridge.
//!
//! Android keyboards do not simply send keys: they compose. A keyboard shows
//! the letters it thinks you meant, underlined, replaces them as you go, and
//! commits a word when it (or you) decides. That conversation happens through
//! an `InputConnection` on the Java side; `dev.crust.CrustActivity` provides
//! one and hands every step to the functions here, which queue them for the UI
//! thread to apply to whichever text field has focus.

use std::ffi::c_void;
use std::sync::{Mutex, OnceLock};

use jni::objects::{JClass, JObject, JString};
use jni::sys::jint;
use jni::{JNIEnv, NativeMethod};

use crate::input::ImeEvent;

/// What the keyboard has done but the UI thread has not applied yet. The
/// keyboard talks to us on its own thread; the text can only change on ours.
fn queue() -> &'static Mutex<Vec<ImeEvent>> {
    static QUEUE: OnceLock<Mutex<Vec<ImeEvent>>> = OnceLock::new();
    QUEUE.get_or_init(Default::default)
}

fn push(event: ImeEvent) {
    queue().lock().unwrap_or_else(|e| e.into_inner()).push(event);
    // The app may be asleep between frames; it has work to do now.
    crate::runtime::wake_event_loop();
}

/// Everything the keyboard has done since the last frame.
pub(crate) fn take_events() -> Vec<ImeEvent> {
    let mut queue = queue().lock().unwrap_or_else(|e| e.into_inner());
    std::mem::take(&mut *queue)
}

fn read_string(env: &mut JNIEnv, text: &JString) -> String {
    env.get_string(text).map(|s| s.into()).unwrap_or_default()
}

/// `setComposingText`: the keyboard is still working on these characters.
unsafe extern "C" fn on_composing(mut env: JNIEnv, _class: JClass, text: JString, cursor: jint) {
    let text = read_string(&mut env, &text);
    push(ImeEvent::Compose { text, cursor });
}

/// `commitText`: the keyboard has settled on these characters.
unsafe extern "C" fn on_commit(mut env: JNIEnv, _class: JClass, text: JString) {
    let text = read_string(&mut env, &text);
    push(ImeEvent::Commit(text));
}

/// `deleteSurroundingText`: backspace, usually.
unsafe extern "C" fn on_delete_surrounding(_env: JNIEnv, _class: JClass, before: jint, after: jint) {
    push(ImeEvent::DeleteSurrounding { before: before.max(0) as usize, after: after.max(0) as usize });
}

/// `finishComposingText`: the keyboard has stopped composing.
unsafe extern "C" fn on_finish_composing(_env: JNIEnv, _class: JClass) {
    push(ImeEvent::Finish);
}

/// The editor action button (Done, Send, Go) was pressed.
unsafe extern "C" fn on_editor_action(_env: JNIEnv, _class: JClass, _action: jint) {
    push(ImeEvent::Commit("\n".to_string()));
}

/// Registers the functions `CrustActivity` calls, and tells it whether the
/// keyboard should be up. Everything here is a no-op on an APK built with an
/// older activity that has no input connection.
pub(crate) fn set_shown(shown: bool) {
    if let Err(e) = with_activity(|env, activity| {
        register(env, activity)?;
        env.call_method(activity, "crustShowKeyboard", "(Z)V", &[shown.into()])?;
        Ok(())
    }) {
        crate::android::log(&format!("crust: could not reach the keyboard ({e})"));
    }
}

fn register(env: &mut JNIEnv, activity: &JObject) -> Result<(), jni::errors::Error> {
    static REGISTERED: OnceLock<bool> = OnceLock::new();
    if REGISTERED.get().is_some() {
        return Ok(());
    }
    let class = env.get_object_class(activity)?;
    env.register_native_methods(
        &class,
        &[
            NativeMethod {
                name: "nativeOnComposing".into(),
                sig: "(Ljava/lang/String;I)V".into(),
                fn_ptr: on_composing as *mut c_void,
            },
            NativeMethod {
                name: "nativeOnCommit".into(),
                sig: "(Ljava/lang/String;)V".into(),
                fn_ptr: on_commit as *mut c_void,
            },
            NativeMethod {
                name: "nativeOnDeleteSurrounding".into(),
                sig: "(II)V".into(),
                fn_ptr: on_delete_surrounding as *mut c_void,
            },
            NativeMethod {
                name: "nativeOnFinishComposing".into(),
                sig: "()V".into(),
                fn_ptr: on_finish_composing as *mut c_void,
            },
            NativeMethod {
                name: "nativeOnEditorAction".into(),
                sig: "(I)V".into(),
                fn_ptr: on_editor_action as *mut c_void,
            },
        ],
    )?;
    let _ = REGISTERED.set(true);
    Ok(())
}

/// Runs `f` with the JNI environment and this app's activity.
fn with_activity<R>(
    f: impl FnOnce(&mut JNIEnv, &JObject) -> Result<R, jni::errors::Error>,
) -> Result<R, jni::errors::Error> {
    let app = crate::android::app();
    let vm = unsafe { jni::JavaVM::from_raw(app.vm_as_ptr() as *mut jni::sys::JavaVM) }?;
    let mut env = vm.attach_current_thread()?;
    let activity = unsafe { JObject::from_raw(app.activity_as_ptr() as jni::sys::jobject) };
    f(&mut env, &activity)
}
