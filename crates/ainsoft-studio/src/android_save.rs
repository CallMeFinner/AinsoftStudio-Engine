//! Android's Java APIs for exporting: picking the game icon, and saving
//! the APK where the creator can reach it. Android 10+ uses the public
//! Downloads folder (no permission needed); Android 9 uses the app's
//! external folder.

use std::sync::atomic::{AtomicUsize, Ordering};

use jni::objects::{JObject, JString, JValue};
use jni::{jni_sig, jni_str, Env, JavaVM};

static VM: AtomicUsize = AtomicUsize::new(0);
static ACTIVITY: AtomicUsize = AtomicUsize::new(0);

pub(crate) fn init(vm: usize, activity: usize) {
    VM.store(vm, Ordering::SeqCst);
    ACTIVITY.store(activity, Ordering::SeqCst);
}

/// Attach this thread and run `work` with the activity.
pub(crate) fn with_activity<T>(
    work: impl FnOnce(&mut Env, &JObject) -> jni::errors::Result<T>,
) -> Result<T, String> {
    let (vm, activity) = (VM.load(Ordering::SeqCst), ACTIVITY.load(Ordering::SeqCst));
    if vm == 0 || activity == 0 {
        return Err("Android is not ready".into());
    }
    // SAFETY: both pointers come from android-activity and live as
    // long as the running activity.
    let vm = unsafe { JavaVM::from_raw(vm as *mut _) };
    vm.attach_current_thread(|env| -> jni::errors::Result<T> {
        let activity = unsafe { JObject::from_raw(env, activity as _) };
        let result = work(env, &activity);
        if result.is_err() {
            env.exception_clear();
        }
        result
    })
    .map_err(|e| format!("Android: {e}"))
}

/// Writes a file to Downloads and returns a description of where it is.
pub(crate) fn save_file(name: &str, mime: &str, data: &[u8]) -> Result<String, String> {
    with_activity(|env, activity| {
        let sdk = env
            .get_static_field(
                jni_str!("android/os/Build$VERSION"),
                jni_str!("SDK_INT"),
                jni_sig!("I"),
            )?
            .i()?;
        if sdk < 29 {
            return save_private(env, activity, name, data);
        }
        let values = env.new_object(
            jni_str!("android/content/ContentValues"),
            jni_sig!("()V"),
            &[],
        )?;
        for (key, value) in [
            ("_display_name", name),
            ("mime_type", mime),
            ("relative_path", "Download/Ainsoft"),
        ] {
            let key = env.new_string(key)?;
            let value = env.new_string(value)?;
            env.call_method(
                &values,
                jni_str!("put"),
                jni_sig!("(Ljava/lang/String;Ljava/lang/String;)V"),
                &[JValue::Object(&key), JValue::Object(&value)],
            )?;
        }
        let resolver = env
            .call_method(
                activity,
                jni_str!("getContentResolver"),
                jni_sig!("()Landroid/content/ContentResolver;"),
                &[],
            )?
            .l()?;
        let folder = env
            .get_static_field(
                jni_str!("android/provider/MediaStore$Downloads"),
                jni_str!("EXTERNAL_CONTENT_URI"),
                jni_sig!("Landroid/net/Uri;"),
            )?
            .l()?;
        let uri = env
            .call_method(
                &resolver,
                jni_str!("insert"),
                jni_sig!("(Landroid/net/Uri;Landroid/content/ContentValues;)Landroid/net/Uri;"),
                &[JValue::Object(&folder), JValue::Object(&values)],
            )?
            .l()?;
        if uri.is_null() {
            return Err(jni::errors::Error::NullPtr("Downloads entry"));
        }
        let stream = env
            .call_method(
                &resolver,
                jni_str!("openOutputStream"),
                jni_sig!("(Landroid/net/Uri;)Ljava/io/OutputStream;"),
                &[JValue::Object(&uri)],
            )?
            .l()?;
        if let Err(error) = write_and_close(env, &stream, data) {
            // Do not leave a half-written file in Downloads.
            env.exception_clear();
            env.call_method(
                &resolver,
                jni_str!("delete"),
                jni_sig!("(Landroid/net/Uri;Ljava/lang/String;[Ljava/lang/String;)I"),
                &[
                    JValue::Object(&uri),
                    JValue::Object(&JObject::null()),
                    JValue::Object(&JObject::null()),
                ],
            )?;
            return Err(error);
        }
        Ok(format!("Downloads/Ainsoft/{name}"))
    })
}

fn write_and_close(env: &mut Env, stream: &JObject, bytes: &[u8]) -> jni::errors::Result<()> {
    let array = env.byte_array_from_slice(bytes)?;
    env.call_method(
        stream,
        jni_str!("write"),
        jni_sig!("([B)V"),
        &[JValue::Object(array.as_ref())],
    )?;
    env.call_method(stream, jni_str!("close"), jni_sig!("()V"), &[])?;
    Ok(())
}

/// Android 9: Downloads needs a storage permission, so use
/// `Android/data/<package>/files` instead.
fn save_private(
    env: &mut Env,
    activity: &JObject,
    name: &str,
    apk: &[u8],
) -> jni::errors::Result<String> {
    let dir = env
        .call_method(
            activity,
            jni_str!("getExternalFilesDir"),
            jni_sig!("(Ljava/lang/String;)Ljava/io/File;"),
            &[JValue::Object(&JObject::null())],
        )?
        .l()?;
    let path = env
        .call_method(
            &dir,
            jni_str!("getAbsolutePath"),
            jni_sig!("()Ljava/lang/String;"),
            &[],
        )?
        .l()?;
    let path = env.cast_local::<JString>(path)?.try_to_string(env)?;
    let path = std::path::Path::new(&path).join(name);
    std::fs::write(&path, apk).map_err(|_| jni::errors::Error::NullPtr("app folder"))?;
    Ok(path.display().to_string())
}

/// Open the image picker (`PickIconActivity.java`).
pub(crate) fn pick_icon() -> Result<(), String> {
    start_screen("com.ainsoft.studio.PickIconActivity")
}

/// Open the key backup picker (`PickKeyActivity.java`).
pub(crate) fn pick_key() -> Result<(), String> {
    start_screen("com.ainsoft.studio.PickKeyActivity")
}

fn start_screen(name: &str) -> Result<(), String> {
    with_activity(|env, activity| {
        let intent = env.new_object(jni_str!("android/content/Intent"), jni_sig!("()V"), &[])?;
        let class = env.new_string(name)?;
        env.call_method(
            &intent,
            jni_str!("setClassName"),
            jni_sig!("(Landroid/content/Context;Ljava/lang/String;)Landroid/content/Intent;"),
            &[JValue::Object(activity), JValue::Object(&class)],
        )?;
        env.call_method(
            activity,
            jni_str!("startActivity"),
            jni_sig!("(Landroid/content/Intent;)V"),
            &[JValue::Object(&intent)],
        )?;
        Ok(())
    })
}

/// Show the system Downloads screen.
pub(crate) fn open_downloads() -> Result<(), String> {
    with_activity(|env, activity| {
        let action = env.new_string("android.intent.action.VIEW_DOWNLOADS")?;
        let intent = env.new_object(
            jni_str!("android/content/Intent"),
            jni_sig!("(Ljava/lang/String;)V"),
            &[JValue::Object(&action)],
        )?;
        env.call_method(
            activity,
            jni_str!("startActivity"),
            jni_sig!("(Landroid/content/Intent;)V"),
            &[JValue::Object(&intent)],
        )?;
        Ok(())
    })
}
