//! Rust NativeActivity entry point for the preflight terminal.
#[cfg(target_os = "android")]
mod egl_window;
#[cfg(target_os = "android")]
mod external_link;
#[cfg(target_os = "android")]
mod guntest_gpu;
#[cfg(any(target_os = "android", test))]
mod payroll_save;
#[cfg(target_os = "android")]
mod photo;
#[cfg(any(target_os = "android", test))]
mod preferences;
#[cfg(any(target_os = "android", test))]
mod storage;
#[cfg(any(target_os = "android", test))]
mod terminal;

#[cfg(target_os = "android")]
#[allow(unsafe_code)] // NativeActivity resolves this exact entry symbol; the body is safe Rust.
#[no_mangle]
fn android_main(app: android_activity::AndroidApp) {
    terminal::run(app);
}
