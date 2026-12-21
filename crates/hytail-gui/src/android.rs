//! JNI link from the shared interface to the Android Java facade.
//!
//! The Java side owns the foreground service and the gomobile bridge; this
//! module only asks it to start, stop and report. `Bridge.command` takes one
//! JSON string, so the JNI surface stays at a handful of methods.
use std::sync::OnceLock;

use jni::{
    jni_sig, jni_str,
    objects::{JClass, JObject, JString, JValue},
    Env, JavaVM,
};

const FACADE: &str = "com.fptbb.hytail.Bridge";

static APP: OnceLock<cpui::AndroidApp> = OnceLock::new();

/// Keeps the activity handle for later calls. Called once from
/// `android_main`, before the first frame.
pub fn init(android: &cpui::AndroidApp) {
    let _ = APP.set(android.clone());
    // The old activity asked for notification permission at startup.
    let _ = with_activity(|env, activity| {
        let class = facade(env, activity)?;
        env.call_static_method(
            class,
            jni_str!("requestNotificationPermission"),
            jni_sig!("(Landroid/app/Activity;)V"),
            &[JValue::Object(activity)],
        )?;
        Ok(())
    });
}

/// Calls `f` with the Java environment and the activity, which is a
/// `Context`. Mirrors CPUI's own Android glue.
fn with_activity<T>(
    f: impl FnOnce(&mut Env<'_>, &JObject<'_>) -> jni::errors::Result<T>,
) -> Result<T, String> {
    let app = APP.get().ok_or("Android bridge is not initialized")?;
    // SAFETY: the VM pointer is valid for the life of the process.
    let vm = unsafe { JavaVM::from_raw(app.vm_as_ptr().cast()) };
    vm.attach_current_thread(|env| {
        env.with_local_frame(16, |env| {
            // SAFETY: a global reference held by android-activity; JObject keeps it.
            let activity = unsafe { JObject::from_raw(env, app.activity_as_ptr().cast()) };
            f(env, &activity)
        })
    })
    .map_err(|error| error.to_string())
}

/// Finds the app's facade class through the activity's class loader, as the
/// native thread's own loader cannot see the app's classes.
fn facade<'local>(
    env: &mut Env<'local>,
    activity: &JObject<'_>,
) -> jni::errors::Result<JClass<'local>> {
    let loader = env
        .call_method(
            activity,
            jni_str!("getClassLoader"),
            jni_sig!("()Ljava/lang/ClassLoader;"),
            &[],
        )?
        .l()?;
    let name = env.new_string(FACADE)?;
    let class = env.call_method(
        &loader,
        jni_str!("loadClass"),
        jni_sig!("(Ljava/lang/String;)Ljava/lang/Class;"),
        &[JValue::Object(&name)],
    )?;
    env.cast_local::<JClass>(class.l()?)
}

/// Runs `{"action": ...}` in the Java facade.
pub fn command(json: &str) -> Result<(), String> {
    with_activity(|env, activity| {
        let class = facade(env, activity)?;
        let json = env.new_string(json)?;
        env.call_static_method(
            class,
            jni_str!("command"),
            jni_sig!("(Landroid/content/Context;Ljava/lang/String;)V"),
            &[JValue::Object(activity), JValue::Object(&json)],
        )?;
        Ok(())
    })
}

/// The Java service's current status, as JSON.
pub fn snapshot() -> Result<String, String> {
    with_activity(|env, activity| {
        let class = facade(env, activity)?;
        let result = env.call_static_method(
            class,
            jni_str!("snapshot"),
            jni_sig!("()Ljava/lang/String;"),
            &[],
        )?;
        env.cast_local::<JString>(result.l()?)?.try_to_string(env)
    })
}

/// Opens `url` with the system browser.
pub fn open_url(url: &str) -> Result<(), String> {
    with_activity(|env, activity| {
        let class = facade(env, activity)?;
        let url = env.new_string(url)?;
        env.call_static_method(
            class,
            jni_str!("openUrl"),
            jni_sig!("(Landroid/content/Context;Ljava/lang/String;)V"),
            &[JValue::Object(activity), JValue::Object(&url)],
        )?;
        Ok(())
    })
}
