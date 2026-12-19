// SPDX-License-Identifier: GPL-3.0-or-later
//! Android window presentation. EGL and window pointers stay on the activity loop thread.
#![allow(unsafe_code)]

use android_activity::ndk::{
    hardware_buffer_format::HardwareBufferFormat, native_window::NativeWindow,
};
use std::{
    ffi::{c_char, c_int, c_void},
    ptr,
};

type Handle = *mut c_void;
type Attr = i32;
const NONE: Attr = 0x3038;
const SURFACE_TYPE: Attr = 0x3033;
const WINDOW_BIT: Attr = 0x0004;
const RENDERABLE_TYPE: Attr = 0x3040;
const GLES3_BIT: Attr = 0x0040;
const OPENGL_ES_API: u32 = 0x30a0;
const CONTEXT_CLIENT_VERSION: Attr = 0x3098;
const NATIVE_VISUAL_ID: Attr = 0x302e;
const RGBA_R: Attr = 0x3024;
const RGBA_G: Attr = 0x3023;
const RGBA_B: Attr = 0x3022;
const RGBA_A: Attr = 0x3021;
const EGL_WIDTH: Attr = 0x3057;
const EGL_HEIGHT: Attr = 0x3056;

#[link(name = "EGL")]
extern "C" {
    fn eglGetDisplay(display: Handle) -> Handle;
    fn eglInitialize(display: Handle, major: *mut Attr, minor: *mut Attr) -> u32;
    fn eglChooseConfig(
        display: Handle,
        attrs: *const Attr,
        configs: *mut Handle,
        count: Attr,
        chosen: *mut Attr,
    ) -> u32;
    fn eglBindAPI(api: u32) -> u32;
    fn eglGetConfigAttrib(display: Handle, config: Handle, attr: Attr, value: *mut Attr) -> u32;
    fn eglCreateContext(
        display: Handle,
        config: Handle,
        share: Handle,
        attrs: *const Attr,
    ) -> Handle;
    fn eglCreateWindowSurface(
        display: Handle,
        config: Handle,
        window: Handle,
        attrs: *const Attr,
    ) -> Handle;
    fn eglMakeCurrent(display: Handle, draw: Handle, read: Handle, context: Handle) -> u32;
    fn eglSwapInterval(display: Handle, interval: Attr) -> u32;
    fn eglSwapBuffers(display: Handle, surface: Handle) -> u32;
    fn eglQuerySurface(display: Handle, surface: Handle, attr: Attr, value: *mut Attr) -> u32;
    fn eglGetError() -> Attr;
    fn eglDestroyContext(display: Handle, context: Handle) -> u32;
    fn eglDestroySurface(display: Handle, surface: Handle) -> u32;
    fn eglTerminate(display: Handle) -> u32;
}

#[link(name = "dl")]
extern "C" {
    fn dlopen(name: *const c_char, flags: c_int) -> Handle;
    fn dlsym(handle: Handle, name: *const c_char) -> Handle;
    fn dlclose(handle: Handle) -> c_int;
}

pub(crate) struct EglWindow {
    display: Handle,
    surface: Handle,
    context: Handle,
    window: NativeWindow,
    requested_hz: u32,
}

fn error(op: &str) -> String {
    // SAFETY: eglGetError reads only this thread's latest EGL error.
    format!("{op}: EGL 0x{:04x}", unsafe { eglGetError() })
}

impl EglWindow {
    pub(crate) fn new(window: &NativeWindow) -> Result<Self, String> {
        let null = ptr::null_mut();
        // SAFETY: default EGL display; local arrays remain live and NONE-terminated.
        unsafe {
            let display = eglGetDisplay(null);
            if display.is_null() || eglInitialize(display, ptr::null_mut(), ptr::null_mut()) == 0 {
                return Err(error("eglInitialize"));
            }
            let mut result = Self {
                display,
                surface: null,
                context: null,
                window: window.clone(),
                requested_hz: 0,
            };
            if eglBindAPI(OPENGL_ES_API) == 0 {
                return Err(error("eglBindAPI"));
            }
            let mut config = null;
            let mut found = 0;
            let attrs = [
                SURFACE_TYPE,
                WINDOW_BIT,
                RENDERABLE_TYPE,
                GLES3_BIT,
                RGBA_R,
                8,
                RGBA_G,
                8,
                RGBA_B,
                8,
                RGBA_A,
                8,
                NONE,
            ];
            if eglChooseConfig(display, attrs.as_ptr(), &mut config, 1, &mut found) == 0
                || found == 0
            {
                return Err(error("eglChooseConfig (GLES 3)"));
            }
            let mut format = 0;
            if eglGetConfigAttrib(display, config, NATIVE_VISUAL_ID, &mut format) == 0 {
                return Err(error("eglGetConfigAttrib"));
            }
            let format = match format {
                1 => HardwareBufferFormat::R8G8B8A8_UNORM,
                2 => HardwareBufferFormat::R8G8B8X8_UNORM,
                n => return Err(format!("unsupported RGBA window format {n}")),
            };
            window
                .set_buffers_geometry(0, 0, Some(format))
                .map_err(|e| format!("NativeWindow format: {e}"))?;
            result.context = eglCreateContext(
                display,
                config,
                null,
                [CONTEXT_CLIENT_VERSION, 3, NONE].as_ptr(),
            );
            if result.context.is_null() {
                return Err(error("eglCreateContext"));
            }
            result.surface = eglCreateWindowSurface(
                display,
                config,
                window.ptr().as_ptr().cast(),
                [NONE].as_ptr(),
            );
            if result.surface.is_null()
                || eglMakeCurrent(display, result.surface, result.surface, result.context) == 0
            {
                return Err(error("eglMakeCurrent"));
            }
            let _ = eglSwapInterval(display, 1);
            Ok(result)
        }
    }

    pub(crate) fn size(&self) -> [i32; 2] {
        let mut w = 0;
        let mut h = 0;
        // SAFETY: live EGL surface, writable local results.
        unsafe {
            eglQuerySurface(self.display, self.surface, EGL_WIDTH, &mut w);
            eglQuerySurface(self.display, self.surface, EGL_HEIGHT, &mut h);
        }
        [w, h]
    }

    pub(crate) fn swap(&self) -> Result<(), String> {
        // SAFETY: live context and surface, invoked on EGL thread.
        if unsafe { eglSwapBuffers(self.display, self.surface) } != 0 {
            Ok(())
        } else {
            Err(error("eglSwapBuffers"))
        }
    }

    pub(crate) fn set_rate(&mut self, hz: u32) {
        if hz == self.requested_hz {
            return;
        }
        self.requested_hz = hz;
        // SAFETY: API 30/31 symbols are looked up dynamically for API 26–29.
        // Do not change the system refresh preference; this is an app Surface hint.
        unsafe {
            let lib = dlopen(c"libandroid.so".as_ptr(), 2);
            if lib.is_null() {
                return;
            }
            let ptr = dlsym(lib, c"ANativeWindow_setFrameRate".as_ptr());
            if !ptr.is_null() {
                let set: unsafe extern "C" fn(Handle, f32, i8) -> i32 = std::mem::transmute(ptr);
                let _ = set(self.window.ptr().as_ptr().cast(), hz as f32, 0);
            }
            dlclose(lib);
        }
    }
}

impl Drop for EglWindow {
    fn drop(&mut self) {
        self.set_rate(0);
        // SAFETY: release EGL handles created by new, including partial initialization.
        unsafe {
            let n = ptr::null_mut();
            eglMakeCurrent(self.display, n, n, n);
            if !self.surface.is_null() {
                eglDestroySurface(self.display, self.surface);
            }
            if !self.context.is_null() {
                eglDestroyContext(self.display, self.context);
            }
            eglTerminate(self.display);
        }
    }
}
