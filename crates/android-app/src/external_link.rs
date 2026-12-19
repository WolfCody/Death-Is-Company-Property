//! Direct Android browser/app intent for the two fixed creator links.
#![allow(unsafe_code)]
use android_activity::AndroidApp;
use company_ui::ExternalLink;
use jni::{
    jni_sig, jni_str,
    objects::{JObject, JValue},
    refs::Global,
    JavaVM,
};

pub fn open(app: &AndroidApp, link: ExternalLink) -> Result<(), String> {
    // SAFETY: AndroidApp keeps the VM and Activity global alive for this call.
    let vm = unsafe { JavaVM::from_raw(app.vm_as_ptr().cast()) };
    vm.attach_current_thread_for_scope(|env| {
        let result = (|| {
            let raw = app.activity_as_ptr() as jni::sys::jobject;
            let activity = unsafe { env.as_cast_raw::<Global<JObject>>(&raw)? };
            let url = env.new_string(link.url())?;
            let uri = env
                .call_static_method(
                    jni_str!("android/net/Uri"),
                    jni_str!("parse"),
                    jni_sig!("(Ljava/lang/String;)Landroid/net/Uri;"),
                    &[JValue::Object(url.as_ref())],
                )?
                .l()?;
            let action = env.new_string("android.intent.action.VIEW")?;
            let intent = env.new_object(
                jni_str!("android/content/Intent"),
                jni_sig!("(Ljava/lang/String;Landroid/net/Uri;)V"),
                &[JValue::Object(action.as_ref()), JValue::Object(&uri)],
            )?;
            env.call_method(
                activity,
                jni_str!("startActivity"),
                jni_sig!("(Landroid/content/Intent;)V"),
                &[JValue::Object(&intent)],
            )?
            .v()
        })();
        if result.is_err() && env.exception_check().unwrap_or(false) {
            let _ = env.exception_clear();
        }
        result
    })
    .map_err(|e| e.to_string())
}
