// SPDX-License-Identifier: GPL-3.0-or-later
//! GLES 3 entry points used by the NativeActivity presentation thread.
#![allow(non_snake_case)]
use std::ffi::{c_char, c_void};
pub type Id = u32;
pub const ARRAY: u32 = 0x8892;
pub const STATIC: u32 = 0x88E4;
pub const STREAM: u32 = 0x88E0;
pub const FLOAT: u32 = 0x1406;
pub const RGBA: u32 = 0x1908;
pub const RGBA8: u32 = 0x8058;
pub const UBYTE: u32 = 0x1401;
pub const TEX: u32 = 0x0DE1;
pub const TEX0: u32 = 0x84C0;
pub const FBO: u32 = 0x8D40;
pub const RBO: u32 = 0x8D41;
pub const COLOR_ATTACH: u32 = 0x8CE0;
pub const DEPTH_ATTACH: u32 = 0x8D00;
pub const DEPTH24: u32 = 0x81A6;
pub const COMPLETE: u32 = 0x8CD5;
pub const TRI: u32 = 4;
pub const LINES: u32 = 1;
pub const COLOR: u32 = 0x4000;
pub const DEPTH: u32 = 0x0100;
pub const DEPTH_TEST: u32 = 0x0B71;
pub const BLEND: u32 = 0x0BE2;
pub const CULL: u32 = 0x0B44;
pub const SCISSOR: u32 = 0x0C11;
pub const ONE: u32 = 1;
pub const ONE_MINUS_SRC_ALPHA: u32 = 0x0303;
pub const LEQUAL: u32 = 0x0203;
pub const VERTEX: u32 = 0x8B31;
pub const FRAG: u32 = 0x8B30;
pub const COMPILED: u32 = 0x8B81;
pub const LINKED: u32 = 0x8B82;
pub const LOG_LENGTH: u32 = 0x8B84;
pub const MAX_TEX: u32 = 0x0D33;
pub const NEAREST: i32 = 0x2600;
pub const CLAMP: i32 = 0x812F;

#[cfg_attr(target_os = "android", link(name = "GLESv3"))]
#[cfg_attr(not(target_os = "android"), link(name = "GLESv2"))]
extern "C" {
    pub fn glCreateShader(kind: u32) -> Id;
    pub fn glShaderSource(
        shader: Id,
        count: i32,
        strings: *const *const c_char,
        length: *const i32,
    );
    pub fn glCompileShader(shader: Id);
    pub fn glGetShaderiv(shader: Id, pname: u32, params: *mut i32);
    pub fn glGetShaderInfoLog(shader: Id, max: i32, len: *mut i32, text: *mut c_char);
    pub fn glDeleteShader(shader: Id);
    pub fn glCreateProgram() -> Id;
    pub fn glAttachShader(program: Id, shader: Id);
    pub fn glLinkProgram(program: Id);
    pub fn glGetProgramiv(program: Id, pname: u32, params: *mut i32);
    pub fn glGetProgramInfoLog(program: Id, max: i32, len: *mut i32, text: *mut c_char);
    pub fn glDeleteProgram(program: Id);
    pub fn glUseProgram(program: Id);
    pub fn glGetUniformLocation(program: Id, name: *const c_char) -> i32;
    pub fn glUniform1i(location: i32, v: i32);
    pub fn glUniform1f(location: i32, v: f32);
    pub fn glUniform2f(location: i32, x: f32, y: f32);
    pub fn glUniform3f(location: i32, x: f32, y: f32, z: f32);
    pub fn glUniform4f(location: i32, x: f32, y: f32, z: f32, w: f32);
    pub fn glGenVertexArrays(n: i32, ids: *mut Id);
    pub fn glBindVertexArray(id: Id);
    pub fn glDeleteVertexArrays(n: i32, ids: *const Id);
    pub fn glGenBuffers(n: i32, ids: *mut Id);
    pub fn glBindBuffer(target: u32, id: Id);
    pub fn glBufferData(target: u32, len: isize, data: *const c_void, usage: u32);
    pub fn glDeleteBuffers(n: i32, ids: *const Id);
    pub fn glVertexAttribPointer(
        idx: u32,
        count: i32,
        kind: u32,
        normalized: u8,
        stride: i32,
        ptr: *const c_void,
    );
    pub fn glEnableVertexAttribArray(idx: u32);
    pub fn glDrawArrays(mode: u32, first: i32, count: i32);
    pub fn glGenTextures(n: i32, ids: *mut Id);
    pub fn glActiveTexture(texture: u32);
    pub fn glBindTexture(target: u32, id: Id);
    pub fn glTexParameteri(target: u32, pname: u32, param: i32);
    pub fn glTexImage2D(
        target: u32,
        level: i32,
        format: i32,
        w: i32,
        h: i32,
        border: i32,
        transfer: u32,
        kind: u32,
        data: *const c_void,
    );
    pub fn glTexSubImage2D(
        target: u32,
        level: i32,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        transfer: u32,
        kind: u32,
        data: *const c_void,
    );
    pub fn glDeleteTextures(n: i32, ids: *const Id);
    pub fn glGenFramebuffers(n: i32, ids: *mut Id);
    pub fn glBindFramebuffer(target: u32, id: Id);
    pub fn glFramebufferTexture2D(target: u32, attachment: u32, textarget: u32, id: Id, level: i32);
    pub fn glCheckFramebufferStatus(target: u32) -> u32;
    pub fn glDeleteFramebuffers(n: i32, ids: *const Id);
    pub fn glGenRenderbuffers(n: i32, ids: *mut Id);
    pub fn glBindRenderbuffer(target: u32, id: Id);
    pub fn glRenderbufferStorage(target: u32, format: u32, w: i32, h: i32);
    pub fn glFramebufferRenderbuffer(target: u32, attach: u32, rbtarget: u32, id: Id);
    pub fn glDeleteRenderbuffers(n: i32, ids: *const Id);
    pub fn glClearColor(r: f32, g: f32, b: f32, a: f32);
    pub fn glClear(mask: u32);
    pub fn glViewport(x: i32, y: i32, w: i32, h: i32);
    pub fn glEnable(cap: u32);
    pub fn glDisable(cap: u32);
    pub fn glDepthMask(mask: u8);
    pub fn glDepthFunc(mode: u32);
    pub fn glBlendFunc(src: u32, dst: u32);
    pub fn glGetError() -> u32;
    pub fn glGetIntegerv(pname: u32, value: *mut i32);
}
