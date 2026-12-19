// SPDX-License-Identifier: GPL-3.0-or-later
//! Save an explicit GuNTest screenshot without claiming storage permissions.
use android_activity::AndroidApp;
use jni::{
    errors::{Error, Result as JniResult},
    jni_sig, jni_str,
    objects::{JObject, JValue},
    refs::Global,
    Env, JavaVM,
};
use std::{
    io::Write,
    path::PathBuf,
    time::{SystemTime, UNIX_EPOCH},
};

pub fn capture(
    app: &AndroidApp,
    pixels: &[[u8; 4]],
    width: usize,
    height: usize,
) -> Result<String, String> {
    let count = width.checked_mul(height).ok_or("Invalid screenshot size")?;
    let pixels = pixels.get(..count).ok_or("Incomplete screenshot frame")?;
    let mut bytes = Vec::new();
    {
        let mut enc = png::Encoder::new(
            &mut bytes,
            u32::try_from(width).map_err(|e| e.to_string())?,
            u32::try_from(height).map_err(|e| e.to_string())?,
        );
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        let mut writer = enc.write_header().map_err(|e| e.to_string())?;
        writer
            .write_image_data(pixels.as_flattened())
            .map_err(|e| e.to_string())?;
        writer.finish().map_err(|e| e.to_string())?;
    }
    let millis = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|e| e.to_string())?
        .as_millis();
    let name = format!("Company-GuNTest-{millis}.png");
    match media_store(app, &name, &bytes) {
        Ok(true) => return Ok(format!("Pictures/Company/{name}")),
        Ok(false) => {}
        Err(error) => log::warn!("Company MediaStore screenshot unavailable: {error}"),
    }
    let mut dir: PathBuf = app
        .external_data_path()
        .or_else(|| app.internal_data_path())
        .ok_or("No app screenshot directory")?;
    dir.push("Pictures");
    dir.push("Company");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let path = dir.join(name);
    let mut file = std::fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(&path)
        .map_err(|e| e.to_string())?;
    if let Err(error) = file.write_all(&bytes).and_then(|()| file.sync_all()) {
        drop(file);
        let _ = std::fs::remove_file(path);
        return Err(error.to_string());
    }
    Ok(path.display().to_string())
}

#[allow(unsafe_code)]
fn media_store(app: &AndroidApp, name: &str, bytes: &[u8]) -> JniResult<bool> {
    // SAFETY: both raw handles are owned by the borrowed, live AndroidApp.
    let vm = unsafe { JavaVM::from_raw(app.vm_as_ptr().cast()) };
    vm.attach_current_thread_for_scope(|env| {
        let result = (|| {
            let sdk = env.get_static_field(jni_str!("android/os/Build$VERSION"), jni_str!("SDK_INT"), jni_sig!("I"))?.i()?;
            if sdk < 29 { return Ok(false); }
            let raw = app.activity_as_ptr() as jni::sys::jobject;
            // Borrow the existing global, never delete the Activity reference.
            let activity = unsafe { env.as_cast_raw::<Global<JObject>>(&raw)? };
            let resolver = env.call_method(activity, jni_str!("getContentResolver"), jni_sig!("()Landroid/content/ContentResolver;"), &[])?.l()?;
            let volume = env.new_string("external_primary")?;
            let collection = env.call_static_method(jni_str!("android/provider/MediaStore$Images$Media"), jni_str!("getContentUri"), jni_sig!("(Ljava/lang/String;)Landroid/net/Uri;"), &[JValue::Object(volume.as_ref())])?.l()?;
            let values = env.new_object(jni_str!("android/content/ContentValues"), jni_sig!("()V"), &[])?;
            for (key, value) in [("_display_name", name), ("mime_type", "image/png"), ("relative_path", "Pictures/Company")] {
                let key = env.new_string(key)?;
                let value = env.new_string(value)?;
                env.call_method(&values, jni_str!("put"), jni_sig!("(Ljava/lang/String;Ljava/lang/String;)V"), &[JValue::Object(key.as_ref()), JValue::Object(value.as_ref())])?.v()?;
            }
            set_pending(env, &values, 1)?;
            let row = env.call_method(&resolver, jni_str!("insert"), jni_sig!("(Landroid/net/Uri;Landroid/content/ContentValues;)Landroid/net/Uri;"), &[JValue::Object(&collection), JValue::Object(&values)])?.l()?;
            if row.is_null() { return Ok(false); }
            let written = (|| {
                let stream = env.call_method(&resolver, jni_str!("openOutputStream"), jni_sig!("(Landroid/net/Uri;)Ljava/io/OutputStream;"), &[JValue::Object(&row)])?.l()?;
                if stream.is_null() { return Ok(false); }
                let write = (|| {
                    let data = env.byte_array_from_slice(bytes)?;
                    env.call_method(&stream, jni_str!("write"), jni_sig!("([B)V"), &[JValue::Object(data.as_ref())])?.v()
                })();
                if write.is_err() { clear_exception(env); }
                let close = env.call_method(&stream, jni_str!("close"), jni_sig!("()V"), &[]).and_then(|r| r.v());
                write?;
                close?;
                set_pending(env, &values, 0)?;
                let nil = JObject::null();
                Ok(env.call_method(&resolver, jni_str!("update"), jni_sig!("(Landroid/net/Uri;Landroid/content/ContentValues;Ljava/lang/String;[Ljava/lang/String;)I"), &[JValue::Object(&row), JValue::Object(&values), JValue::Object(&nil), JValue::Object(&nil)])?.i()? == 1)
            })();
            if !matches!(written, Ok(true)) {
                clear_exception(env);
                let nil = JObject::null();
                let _ = env.call_method(&resolver, jni_str!("delete"), jni_sig!("(Landroid/net/Uri;Ljava/lang/String;[Ljava/lang/String;)I"), &[JValue::Object(&row), JValue::Object(&nil), JValue::Object(&nil)]);
                clear_exception(env);
            }
            written
        })();
        if result.is_err() { clear_exception(env); }
        result
    })
}

fn clear_exception(env: &mut Env<'_>) {
    if env.exception_check() {
        env.exception_clear();
    }
}

fn set_pending(env: &mut Env<'_>, values: &JObject<'_>, pending: i32) -> Result<(), Error> {
    let key = env.new_string("is_pending")?;
    let value = env
        .call_static_method(
            jni_str!("java/lang/Integer"),
            jni_str!("valueOf"),
            jni_sig!("(I)Ljava/lang/Integer;"),
            &[JValue::Int(pending)],
        )?
        .l()?;
    env.call_method(
        values,
        jni_str!("put"),
        jni_sig!("(Ljava/lang/String;Ljava/lang/Integer;)V"),
        &[JValue::Object(key.as_ref()), JValue::Object(&value)],
    )?
    .v()
}
