//! Android pickers: the system photo picker, document picker, folder picker and
//! camera, driven through `dev.crust.CrustActivity` (see the CLI's
//! `templates/android/CrustActivity.java`).

use std::collections::HashMap;
use std::ffi::c_void;
use std::future::Future;
use std::path::PathBuf;
use std::pin::Pin;
use std::sync::atomic::{AtomicI32, Ordering};
use std::sync::{Mutex, OnceLock};
use std::task::{Context, Poll, Waker};

use jni::objects::{JByteArray, JClass, JObject, JObjectArray, JString, JValue};
use jni::sys::{jint, jobjectArray};
use jni::{JNIEnv, NativeMethod};

use super::{PickKind, PickRequest, PlatformException, XFile};
use crate::http::mime_for_extension;

/// Request kinds, matching the constants in `CrustActivity.java`.
const KIND_FILES: i32 = 0;
const KIND_IMAGE_CAPTURE: i32 = 1;
const KIND_VIDEO_CAPTURE: i32 = 2;
const KIND_SAVE: i32 = 3;
const KIND_DIRECTORY: i32 = 4;

#[derive(Default)]
struct Pending {
    /// `(path, name)` per picked file; set when the activity answers.
    result: Option<Vec<(String, String)>>,
    waker: Option<Waker>,
}

fn pending() -> &'static Mutex<HashMap<i32, Pending>> {
    static PENDING: OnceLock<Mutex<HashMap<i32, Pending>>> = OnceLock::new();
    PENDING.get_or_init(Default::default)
}

static NEXT_REQUEST: AtomicI32 = AtomicI32::new(1);

/// Called by `CrustActivity` when the user is done picking.
unsafe extern "C" fn on_pick_result(
    mut env: JNIEnv,
    _class: JClass,
    request_code: jint,
    paths: jobjectArray,
    names: jobjectArray,
) {
    let read = |array: jobjectArray, env: &mut JNIEnv| -> Vec<String> {
        let array = unsafe { JObjectArray::from_raw(array) };
        let len = env.get_array_length(&array).unwrap_or(0);
        (0..len)
            .filter_map(|i| {
                let item: JString = env.get_object_array_element(&array, i).ok()?.into();
                env.get_string(&item).ok().map(|s| s.into())
            })
            .collect()
    };
    let paths = read(paths, &mut env);
    let names = read(names, &mut env);
    let files: Vec<(String, String)> = paths
        .into_iter()
        .enumerate()
        .map(|(i, p)| {
            let name = names.get(i).cloned().unwrap_or_default();
            (p, name)
        })
        .collect();

    let waker = {
        let mut map = pending().lock().unwrap();
        let entry = map.entry(request_code).or_default();
        entry.result = Some(files);
        entry.waker.take()
    };
    if let Some(w) = waker {
        w.wake();
    }
}

/// Registers `nativeOnPickResult` the first time a picker is used.
fn register_natives(env: &mut JNIEnv, activity: &JObject) -> Result<(), jni::errors::Error> {
    static REGISTERED: OnceLock<bool> = OnceLock::new();
    if REGISTERED.get().is_some() {
        return Ok(());
    }
    let class = env.get_object_class(activity)?;
    env.register_native_methods(
        &class,
        &[NativeMethod {
            name: "nativeOnPickResult".into(),
            sig: "(I[Ljava/lang/String;[Ljava/lang/String;)V".into(),
            fn_ptr: on_pick_result as *mut c_void,
        }],
    )?;
    let _ = REGISTERED.set(true);
    Ok(())
}

fn jni_error(e: impl std::fmt::Display) -> PlatformException {
    PlatformException::new("jni_failed", format!("could not reach the Android picker: {e}"))
}

/// MIME types for the extensions a request asks for (`image/*` and friends).
fn mime_types(extensions: &[String]) -> Vec<String> {
    if extensions.is_empty() {
        return vec!["*/*".into()];
    }
    let mimes: Vec<String> = extensions.iter().map(|e| mime_for_extension(e).to_string()).collect();
    let group = |prefix: &str| mimes.iter().all(|m| m.starts_with(prefix));
    if group("image/") {
        return vec!["image/*".into()];
    }
    if group("video/") {
        return vec!["video/*".into()];
    }
    if group("audio/") {
        return vec!["audio/*".into()];
    }
    if mimes.iter().all(|m| m.starts_with("image/") || m.starts_with("video/")) {
        return vec!["image/*".into(), "video/*".into()];
    }
    let mut unique: Vec<String> = Vec::new();
    for m in mimes {
        if !unique.contains(&m) {
            unique.push(m);
        }
    }
    unique
}

/// Asks `CrustActivity` to open a picker; the answer arrives in `on_pick_result`.
fn start(request_code: i32, request: &PickRequest) -> Result<(), PlatformException> {
    let app = crate::android::app();
    let vm = unsafe { jni::JavaVM::from_raw(app.vm_as_ptr() as *mut jni::sys::JavaVM) }.map_err(jni_error)?;
    let mut env = vm.attach_current_thread().map_err(jni_error)?;
    let activity = unsafe { JObject::from_raw(app.activity_as_ptr() as jni::sys::jobject) };
    register_natives(&mut env, &activity).map_err(jni_error)?;

    let (kind, file_name, bytes, front_camera) = match &request.kind {
        PickKind::Files => (KIND_FILES, String::new(), None, false),
        PickKind::Directory => (KIND_DIRECTORY, String::new(), None, false),
        PickKind::Capture { video, camera } => (
            if *video { KIND_VIDEO_CAPTURE } else { KIND_IMAGE_CAPTURE },
            String::new(),
            None,
            *camera == super::CameraDevice::Front,
        ),
        PickKind::Save { file_name, bytes } => (KIND_SAVE, file_name.clone(), bytes.clone(), false),
    };

    // String[] mimeTypes
    let mimes = mime_types(&request.extensions);
    let string_class = env.find_class("java/lang/String").map_err(jni_error)?;
    let array: JObjectArray = env
        .new_object_array(mimes.len() as i32, &string_class, JObject::null())
        .map_err(jni_error)?;
    for (i, mime) in mimes.iter().enumerate() {
        let value = env.new_string(mime).map_err(jni_error)?;
        env.set_object_array_element(&array, i as i32, value).map_err(jni_error)?;
    }
    let name = env.new_string(&file_name).map_err(jni_error)?;
    let data: JByteArray = match &bytes {
        Some(b) => env.byte_array_from_slice(b).map_err(jni_error)?,
        None => JObject::null().into(),
    };

    env.call_method(
        &activity,
        "crustPick",
        "(I[Ljava/lang/String;ZILjava/lang/String;[BZ)V",
        &[
            JValue::Int(request_code),
            JValue::Object(&array),
            JValue::Bool(u8::from(request.multiple)),
            JValue::Int(kind),
            JValue::Object(&name),
            JValue::Object(&data),
            JValue::Bool(u8::from(front_camera)),
        ],
    )
    .map_err(|e| {
        PlatformException::new(
            "activity_not_supported",
            format!(
                "dev.crust.CrustActivity is required for pickers; set android:name in \
                 android/app/src/main/AndroidManifest.xml ({e})"
            ),
        )
    })?;
    Ok(())
}

/// Completes when the activity reports the picked files.
struct PickFuture {
    request_code: i32,
}

impl Future for PickFuture {
    type Output = Vec<(String, String)>;

    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
        let mut map = pending().lock().unwrap();
        let entry = map.entry(self.request_code).or_default();
        match entry.result.take() {
            Some(files) => {
                map.remove(&self.request_code);
                Poll::Ready(files)
            }
            None => {
                entry.waker = Some(cx.waker().clone());
                Poll::Pending
            }
        }
    }
}

pub(crate) async fn pick(request: PickRequest) -> Result<Vec<XFile>, PlatformException> {
    let request_code = NEXT_REQUEST.fetch_add(1, Ordering::Relaxed) & 0xFFFF;
    pending().lock().unwrap().insert(request_code, Pending::default());
    if let Err(e) = start(request_code, &request) {
        pending().lock().unwrap().remove(&request_code);
        return Err(e);
    }
    let files = PickFuture { request_code }.await;
    Ok(files
        .into_iter()
        .map(|(path, name)| {
            let mut file = XFile::new(path);
            if !name.is_empty() {
                file.mime_type = std::path::Path::new(&name)
                    .extension()
                    .map(|e| mime_for_extension(&e.to_string_lossy()).to_string())
                    .or(file.mime_type);
                file.name = name;
            }
            file
        })
        .collect())
}

/// Where processed (resized) images are written.
pub(crate) fn app_cache_dir() -> PathBuf {
    crate::android::app()
        .internal_data_path()
        .unwrap_or_else(|| PathBuf::from("/data/local/tmp"))
        .join("crust_picker")
}
