// SPDX-License-Identifier: GPL-3.0-or-later
//! GLES 3 arena renderer. All methods (including Drop) run with the
//! owning EGL context current on the NativeActivity presentation thread.
#![allow(unsafe_code)] // Narrow Android GLES FFI boundary.
mod gl;
mod rifle;
use company_ui::test_scene::{fighter_triangles, ArenaLighting, Camera, EnemyPose, Trace};
use std::{ffi::CStr, marker::PhantomData, ptr, rc::Rc};
use wolf_engine::bodycam::BodycamOptics;
use wolf_engine::guntest_map;

const WORLD_VERT: &str = include_str!("world.vert");
const WORLD_FRAG: &str = include_str!("world.frag");
const SCREEN_VERT: &str = include_str!("screen.vert");
const POST_FRAG: &str = include_str!("post.frag");
const RGBA_FRAG: &str = include_str!("rgba.frag");
type V3 = [f32; 3];
type Vertex = [f32; 10];

/// Premultiplied RGBA8 with top-left origin.
#[derive(Clone, Copy)]
pub struct RgbaLayer<'a> {
    pub size: [i32; 2],
    pub pixels: &'a [[u8; 4]],
}

pub struct ArenaFrame<'a> {
    /// EGL window rectangle in bottom-left coordinates.
    pub viewport: [i32; 4],
    pub station: Option<(wolf_engine::noon::Site, u8)>,
    pub pistol: bool,
    pub breaker: bool,
    pub internal: [i32; 2],
    pub camera: Camera,
    pub lighting: ArenaLighting,
    pub fighters: &'a [EnemyPose],
    pub traces: &'a [Trace],
    pub smoke: &'a [company_game::drill::Smoke],
    pub time: f32,
    pub leak: f32,
    pub bodycam: bool,
    pub foreground: company_ui::viewmodel::Pose,
    pub optics: BodycamOptics,
    pub hud: Option<RgbaLayer<'a>>,
}

#[derive(Default)]
pub struct ArenaGpu {
    rifle: rifle::Rifle,
    pistol: rifle::Rifle,
    breaker: rifle::Rifle,
    station: Option<wolf_engine::noon::Site>,
    programs: [gl::Id; 3],
    ship_program: gl::Id,
    ship_uniforms: [i32; 7],
    ship_count: [i32; 5],
    exterior: Option<company_ui::ship::Scene>,
    vao: [gl::Id; 8],
    vbo: [gl::Id; 7],
    textures: [gl::Id; 3],
    frame: gl::Id,
    depth: gl::Id,
    scene_size: [i32; 2],
    overlay_size: [[i32; 2]; 2],
    static_vertices: i32,
    dynamic: Vec<Vertex>,
    smoke: Vec<Vertex>,
    world_uniforms: [i32; 9],
    post_uniforms: [i32; 5],
    max_size: i32,
    thread_local: PhantomData<Rc<()>>,
}

fn normal([a, b, c]: [V3; 3]) -> Option<V3> {
    let [x, y, z] = std::array::from_fn(|i| b[i] - a[i]);
    let [u, v, w] = std::array::from_fn(|i| c[i] - a[i]);
    let n = [y * w - z * v, z * u - x * w, x * v - y * u];
    let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
    (len > 1e-8 && len.is_finite()).then(|| n.map(|c| c / len))
}

fn push(buffer: &mut Vec<Vertex>, points: [V3; 3], color: [f32; 4]) {
    if let Some([nx, ny, nz]) = normal(points) {
        buffer.extend(
            points.map(|[x, y, z]| [x, y, z, nx, ny, nz, color[0], color[1], color[2], color[3]]),
        );
    }
}

fn fixed_vertices(station: Option<wolf_engine::noon::Site>) -> Vec<Vertex> {
    let faces = station.map_or_else(guntest_map::faces, |site| site.faces());
    let mut buffer = Vec::with_capacity(faces.len() * 6);
    for face in faces {
        let [a, b, c, d] = face.corners;
        push(&mut buffer, [a, b, c], face.color);
        push(&mut buffer, [a, c, d], face.color);
    }
    buffer
}

fn dynamic_vertices(
    out: &mut Vec<Vertex>,
    station: Option<wolf_engine::noon::Site>,
    fighters: &[EnemyPose],
    traces: &[Trace],
    view: [V3; 4],
    scale: [f32; 2],
) {
    out.clear();
    for (id, pose) in fighters
        .iter()
        .take(wolf_engine::guntest_weapon::MAX_GUARDS)
        .copied()
        .enumerate()
    {
        // Cull before expanding the articulated rig and 1,704 rifle faces.
        // A conservative sphere covers lean, stride, rifle and knockdown.
        let delta = [
            pose.pos[0] - view[0][0],
            pose.pos[1] - view[0][1],
            0.8 - view[0][2],
        ];
        let plane = |v: V3| delta[0] * v[0] + delta[1] * v[1] + delta[2] * v[2];
        let z = plane(view[3]);
        if z < -2.
            || (0..2).any(|i| {
                plane(view[i + 1]).abs() * scale[i] > z + 2. * (1. + scale[i] * scale[i]).sqrt()
            })
        {
            continue;
        }
        if station.is_some_and(|site| site.hides_guard([view[0][0], view[0][1]], pose.pos)) {
            continue;
        }
        fighter_triangles(id, pose, |p, c| {
            let [r, g, b, _] = c.map(|v| v as f32 / 255.);
            let a = if c == [251, 72, 40, 255]
                || c == [255, 191, 102, 255]
                || c == [145, 195, 255, 255]
            {
                0.641
            } else {
                0.646
            };
            push(out, p, [r, g, b, a]);
        });
    }
    for trace in traces {
        trace.visual_triangles(|p, c| {
            let [r, g, b, _] = c.map(|v| v as f32 / 255.);
            push(out, p, [r, g, b, 0.641]);
        });
    }
}

fn basis(c: Camera) -> [V3; 4] {
    let (sy, cy) = c.yaw.sin_cos();
    let (sp, cp) = c.pitch.sin_cos();
    let (sr, cr) = c.roll.sin_cos();
    let r = [cy, -sy, 0.];
    let u = [-sp * sy, -sp * cy, cp];
    [
        [c.x, c.y, c.z],
        std::array::from_fn(|i| r[i] * cr - u[i] * sr),
        std::array::from_fn(|i| u[i] * cr + r[i] * sr),
        [cp * sy, cp * cy, sp],
    ]
}

fn check(stage: &str) -> Result<(), String> {
    // GLES errors are only consumed, no GL pointer passed. Calls require
    // the owning context current, as documented on this module.
    let err = unsafe { gl::glGetError() };
    if err == 0 {
        Ok(())
    } else {
        Err(format!("GuNTest GLES {stage}: {err:#06x}"))
    }
}

fn shader(kind: u32, source: &str) -> Result<gl::Id, String> {
    // Include_str bytes are held for glShaderSource; explicit length means
    // these buffers do not need trailing NUL. GLES copies before returning.
    unsafe {
        let id = gl::glCreateShader(kind);
        if id == 0 {
            return Err("GuNTest GLES: no shader (GLES3 required)".into());
        }
        gl::glShaderSource(id, 1, &source.as_ptr().cast(), &(source.len() as i32));
        gl::glCompileShader(id);
        let mut ok = 0;
        gl::glGetShaderiv(id, gl::COMPILED, &mut ok);
        if ok == 0 {
            let log = info_log(id, true);
            gl::glDeleteShader(id);
            return Err(format!("GuNTest GLES shader: {log}"));
        }
        Ok(id)
    }
}

fn info_log(id: gl::Id, is_shader: bool) -> String {
    // GLES reports log length including its trailing NUL; cap driver output.
    unsafe {
        let mut len = 0;
        if is_shader {
            gl::glGetShaderiv(id, gl::LOG_LENGTH, &mut len);
        } else {
            gl::glGetProgramiv(id, gl::LOG_LENGTH, &mut len);
        }
        let mut buf = vec![0; len.clamp(1, 32768) as usize];
        if is_shader {
            gl::glGetShaderInfoLog(
                id,
                buf.len() as i32,
                ptr::null_mut(),
                buf.as_mut_ptr().cast(),
            );
        } else {
            gl::glGetProgramInfoLog(
                id,
                buf.len() as i32,
                ptr::null_mut(),
                buf.as_mut_ptr().cast(),
            );
        }
        String::from_utf8_lossy(&buf[..buf.iter().position(|&b| b == 0).unwrap_or(buf.len())])
            .into_owned()
    }
}

fn program(vertex: &str, fragment: &str) -> Result<gl::Id, String> {
    let vs = shader(gl::VERTEX, vertex)?;
    let fs = match shader(gl::FRAG, fragment) {
        Ok(value) => value,
        Err(error) => {
            // Release the already-compiled shader on partial failure.
            unsafe {
                gl::glDeleteShader(vs);
            }
            return Err(error);
        }
    };
    // GLES takes references to the attached objects until program deletion.
    unsafe {
        let id = gl::glCreateProgram();
        if id == 0 {
            gl::glDeleteShader(vs);
            gl::glDeleteShader(fs);
            return Err("GuNTest GLES: cannot allocate shader program".into());
        }
        gl::glAttachShader(id, vs);
        gl::glAttachShader(id, fs);
        gl::glLinkProgram(id);
        gl::glDeleteShader(vs);
        gl::glDeleteShader(fs);
        let mut ok = 0;
        gl::glGetProgramiv(id, gl::LINKED, &mut ok);
        if ok == 0 {
            let log = info_log(id, false);
            gl::glDeleteProgram(id);
            return Err(format!("GuNTest GLES program: {log}"));
        }
        Ok(id)
    }
}

fn uniform(id: gl::Id, name: &CStr) -> i32 {
    // Safe C string storage for the duration of the GLES call.
    unsafe { gl::glGetUniformLocation(id, name.as_ptr()) }
}

fn upload(data: &[Vertex], usage: u32) {
    // ARRAY_BUFFER is bound by caller. Packed float-only, no padding.
    unsafe {
        gl::glBufferData(
            gl::ARRAY,
            std::mem::size_of_val(data) as isize,
            data.as_ptr().cast(),
            usage,
        );
    }
}

fn bind_attributes(vao: gl::Id, vbo: gl::Id) {
    // In GLES, pointer parameter is a byte offset when ARRAY_BUFFER is bound.
    unsafe {
        gl::glBindVertexArray(vao);
        gl::glBindBuffer(gl::ARRAY, vbo);
        for (id, count, offset) in [(0, 3, 0), (1, 3, 12), (2, 4, 24)] {
            gl::glVertexAttribPointer(id, count, gl::FLOAT, 0, 40, offset as *const _);
            gl::glEnableVertexAttribArray(id);
        }
    }
}

fn bind_texture(id: gl::Id) {
    // All three programs use sampler unit zero.
    unsafe {
        gl::glActiveTexture(gl::TEX0);
        gl::glBindTexture(gl::TEX, id);
    }
}

fn config_texture(id: gl::Id) {
    bind_texture(id);
    // Texture pixels are world/post/LCD nearest as in the donor retro preset.
    unsafe {
        gl::glTexParameteri(gl::TEX, 0x2800, gl::NEAREST);
        gl::glTexParameteri(gl::TEX, 0x2801, gl::NEAREST);
        gl::glTexParameteri(gl::TEX, 0x2802, gl::CLAMP);
        gl::glTexParameteri(gl::TEX, 0x2803, gl::CLAMP);
    }
}

impl ArenaGpu {
    pub fn new() -> Result<Self, String> {
        let mut this = Self::default();
        this.rifle = rifle::Rifle::new(false, false)?;
        this.pistol = rifle::Rifle::new(true, false)?;
        this.breaker = rifle::Rifle::new(false, true)?;
        this.programs[0] = program(WORLD_VERT, WORLD_FRAG)?;
        this.programs[1] = program(SCREEN_VERT, POST_FRAG)?;
        this.programs[2] = program(SCREEN_VERT, RGBA_FRAG)?;
        this.world_uniforms = [
            c"u_eye",
            c"u_right",
            c"u_up",
            c"u_forward",
            c"u_scale",
            c"u_lamp",
            c"u_flash",
            c"u_mine",
            c"u_alert",
        ]
        .map(|name| uniform(this.programs[0], name));
        this.post_uniforms = [
            c"u_resolution",
            c"u_time",
            c"u_bodycam",
            c"u_optics",
            c"u_response",
        ]
        .map(|name| uniform(this.programs[1], name));
        // Each gen call writes exactly the sized array or one Id below.
        unsafe {
            gl::glGetIntegerv(gl::MAX_TEX, &mut this.max_size);
            gl::glGenVertexArrays(8, this.vao.as_mut_ptr());
            gl::glGenBuffers(7, this.vbo.as_mut_ptr());
            gl::glGenTextures(3, this.textures.as_mut_ptr());
            gl::glGenFramebuffers(1, &mut this.frame);
            gl::glGenRenderbuffers(1, &mut this.depth);
            for p in &this.programs[1..] {
                gl::glUseProgram(*p);
                gl::glUniform1i(uniform(*p, c"u_texture"), 0);
            }
        }
        if this.max_size <= 0
            || this.vao.contains(&0)
            || this.vbo.contains(&0)
            || this.textures.contains(&0)
            || this.frame == 0
            || this.depth == 0
        {
            return Err("GuNTest GLES: resource allocation failed".into());
        }
        for texture in this.textures {
            config_texture(texture);
        }
        let fixed = fixed_vertices(None);
        this.static_vertices = fixed.len() as i32;
        bind_attributes(this.vao[0], this.vbo[0]);
        upload(&fixed, gl::STATIC);
        bind_attributes(this.vao[1], this.vbo[1]);
        this.dynamic.reserve(33000);
        check("initialization")?;
        Ok(this)
    }

    fn valid_size(&self, [w, h]: [i32; 2]) -> bool {
        w > 0 && h > 0 && w <= self.max_size && h <= self.max_size
    }

    fn target(&mut self, [w, h]: [i32; 2]) -> Result<(), String> {
        if !self.valid_size([w, h]) {
            return Err("GuNTest GLES: unsupported resolution".into());
        }
        // Reallocate textures and attached DEPTH_COMPONENT24 only after a resize.
        unsafe {
            gl::glBindFramebuffer(gl::FBO, self.frame);
            if self.scene_size != [w, h] {
                // A failed allocation invalidates the previous storage too.
                self.scene_size = [0, 0];
                bind_texture(self.textures[0]);
                gl::glTexImage2D(
                    gl::TEX,
                    0,
                    gl::RGBA8 as i32,
                    w,
                    h,
                    0,
                    gl::RGBA,
                    gl::UBYTE,
                    ptr::null(),
                );
                gl::glFramebufferTexture2D(gl::FBO, gl::COLOR_ATTACH, gl::TEX, self.textures[0], 0);
                gl::glBindRenderbuffer(gl::RBO, self.depth);
                gl::glRenderbufferStorage(gl::RBO, gl::DEPTH24, w, h);
                gl::glFramebufferRenderbuffer(gl::FBO, gl::DEPTH_ATTACH, gl::RBO, self.depth);
                if gl::glCheckFramebufferStatus(gl::FBO) != gl::COMPLETE {
                    gl::glBindFramebuffer(gl::FBO, 0);
                    return Err("GuNTest GLES: offscreen framebuffer incomplete".into());
                }
                self.scene_size = [w, h];
            }
            gl::glViewport(0, 0, w, h);
        }
        Ok(())
    }

    fn clear_window(&self, [x, y, w, h]: [i32; 4]) {
        // The entire window, including any letterbox, is cleared; only draw uses viewport.
        unsafe {
            gl::glBindFramebuffer(gl::FBO, 0);
            gl::glDisable(gl::SCISSOR);
            gl::glDisable(gl::DEPTH_TEST);
            gl::glDisable(gl::CULL);
            gl::glDisable(gl::BLEND);
            gl::glClearColor(0.008, 0.010, 0.014, 1.);
            gl::glClear(gl::COLOR);
            gl::glViewport(x, y, w, h);
        }
    }

    fn layer(&mut self, index: usize, layer: RgbaLayer<'_>, blend: bool) -> Result<(), String> {
        let [w, h] = layer.size;
        if !self.valid_size([w, h])
            || (w as usize).checked_mul(h as usize) != Some(layer.pixels.len())
        {
            return Err("GuNTest GLES: invalid RGBA overlay dimensions".into());
        }
        bind_texture(self.textures[1 + index]);
        // The checked pixel count is exact; RGBA8 row bytes are always 4-aligned.
        unsafe {
            if self.overlay_size[index] != [w, h] {
                gl::glTexImage2D(
                    gl::TEX,
                    0,
                    gl::RGBA8 as i32,
                    w,
                    h,
                    0,
                    gl::RGBA,
                    gl::UBYTE,
                    layer.pixels.as_ptr().cast(),
                );
                self.overlay_size[index] = [w, h];
            } else {
                gl::glTexSubImage2D(
                    gl::TEX,
                    0,
                    0,
                    0,
                    w,
                    h,
                    gl::RGBA,
                    gl::UBYTE,
                    layer.pixels.as_ptr().cast(),
                );
            }
            gl::glDisable(gl::DEPTH_TEST);
            gl::glDisable(gl::CULL);
            if blend {
                gl::glEnable(gl::BLEND);
                gl::glBlendFunc(gl::ONE, gl::ONE_MINUS_SRC_ALPHA);
            } else {
                gl::glDisable(gl::BLEND);
            }
            gl::glBindVertexArray(self.vao[2]);
            gl::glUseProgram(self.programs[2]);
            gl::glDrawArrays(gl::TRI, 0, 3);
            gl::glDisable(gl::BLEND);
        }
        Ok(())
    }

    /// Present an already rasterized frame without disconnecting EGL from the window.
    pub fn present_rgba(&mut self, viewport: [i32; 4], rgba: RgbaLayer<'_>) -> Result<(), String> {
        self.clear_window(viewport);
        self.layer(0, rgba, false)?;
        check("RGBA presentation")
    }

    /// Render to the window back buffer. No readback and no swap here.
    pub fn render(&mut self, frame: ArenaFrame<'_>) -> Result<(), String> {
        let ArenaFrame {
            viewport,
            station,
            pistol,
            breaker,
            internal: [w, h],
            camera,
            lighting,
            fighters,
            traces,
            smoke,
            time,
            leak,
            bodycam,
            optics,
            foreground,
            hud,
        } = frame;
        if self.station != station.map(|(site, _)| site) {
            self.station = station.map(|(site, _)| site);
            let fixed = fixed_vertices(self.station);
            self.static_vertices = fixed.len() as i32;
            bind_attributes(self.vao[0], self.vbo[0]);
            upload(&fixed, gl::STATIC);
        }
        self.target([w, h])?;
        let view = basis(camera);
        let fy = 1.376_381_9;
        let scale = [fy * h as f32 / w as f32, fy];
        dynamic_vertices(
            &mut self.dynamic,
            self.station,
            fighters,
            traces,
            view,
            scale,
        );
        if let Some((site, missing)) = station {
            for f in site.loot_faces(missing) {
                let [a, b, c, d] = f.corners;
                push(&mut self.dynamic, [a, b, c], f.color);
                push(&mut self.dynamic, [a, c, d], f.color);
            }
        }
        // Programs, attachments and vertex buffers created and validated above;
        // no foreign pointer is retained and counts refer to current uploads.
        unsafe {
            gl::glDisable(gl::SCISSOR);
            gl::glDisable(gl::BLEND);
            gl::glDisable(gl::CULL);
            gl::glEnable(gl::DEPTH_TEST);
            gl::glDepthMask(1);
            gl::glDepthFunc(gl::LEQUAL);
            gl::glClearColor(0.008, 0.010, 0.014, 1.0);
            gl::glClear(gl::COLOR | gl::DEPTH);
            gl::glUseProgram(self.programs[0]);
            for (idx, [x, y, z]) in view.into_iter().enumerate() {
                gl::glUniform3f(self.world_uniforms[idx], x, y, z);
            }
            gl::glUniform2f(self.world_uniforms[4], scale[0], scale[1]);
            gl::glUniform1f(
                self.world_uniforms[8],
                leak * (0.6 + 0.4 * (time * 3.3).sin()),
            );
            gl::glUniform1f(self.world_uniforms[5], lighting.flashlight as u8 as f32);
            use wolf_engine::noon::Site;
            gl::glUniform1f(
                self.world_uniforms[7],
                match self.station {
                    Some(Site::Mine) => 1.,
                    Some(Site::Pit) => 2.,
                    _ => 0.,
                },
            );
            gl::glUniform1f(self.world_uniforms[6], lighting.muzzle_flash.clamp(0., 1.));
            // The donor's opaque static quads are authored CCW; cull their
            // backfaces to avoid running the cement shader on hidden faces.
            if self.station.is_none() {
                gl::glEnable(gl::CULL);
            }
            gl::glBindVertexArray(self.vao[0]);
            gl::glDrawArrays(gl::TRI, 0, self.static_vertices);
            gl::glDisable(gl::CULL);
            if !self.dynamic.is_empty() {
                gl::glBindVertexArray(self.vao[1]);
                gl::glBindBuffer(gl::ARRAY, self.vbo[1]);
                upload(&self.dynamic, gl::STREAM);
                gl::glDrawArrays(gl::TRI, 0, self.dynamic.len() as i32);
            }
        }
        if !smoke.is_empty() {
            self.smoke.clear();
            for &puff in smoke {
                company_ui::test_scene::smoke_triangles(puff, camera, |p, c| {
                    let [r, g, b, a] = c.map(|x| f32::from(x) / 255.);
                    push(&mut self.smoke, p, [r, g, b, a]);
                });
            }
            unsafe {
                gl::glDepthMask(0);
                gl::glEnable(gl::BLEND);
                gl::glBlendFunc(gl::ONE, gl::ONE_MINUS_SRC_ALPHA);
                gl::glBindVertexArray(self.vao[1]);
                gl::glBindBuffer(gl::ARRAY, self.vbo[1]);
                upload(&self.smoke, gl::STREAM);
                gl::glDrawArrays(gl::TRI, 0, self.smoke.len() as i32);
                gl::glDisable(gl::BLEND);
                gl::glDepthMask(1);
            }
        }
        if breaker {
            self.breaker.draw(foreground, view, scale);
        } else if pistol {
            self.pistol.draw(foreground, view, scale);
        } else {
            self.rifle.draw(foreground, view, scale);
        }
        self.finish(viewport, time, bodycam, optics, hud)
    }

    pub fn ship(
        &mut self,
        viewport: [i32; 4],
        camera: Camera,
        scene: company_ui::ship::Scene,
        links: u8,
        hud: RgbaLayer<'_>,
    ) -> Result<(), String> {
        if self.ship_program == 0 {
            self.ship_program = program(WORLD_VERT, include_str!("ship.frag"))?;
            self.ship_uniforms = [
                c"u_eye",
                c"u_right",
                c"u_up",
                c"u_forward",
                c"u_scale",
                c"u_links",
                c"u_dock",
            ]
            .map(|name| uniform(self.ship_program, name));
        }
        let idx = scene.index();
        // Reuse one VBO across all exterior plans.
        if matches!(scene, company_ui::ship::Scene::Exterior(..)) && self.exterior != Some(scene) {
            self.exterior = Some(scene);
            self.ship_count[idx] = 0;
        }
        if self.ship_count[idx] == 0 {
            let hull = scene.hull();
            let mut vertices = Vec::with_capacity(hull.faces.len() * 6);
            for q in hull.faces {
                let [a, b, c, d] = q.corners;
                let [r, g, b0] = q.color.map(|v| f32::from(v) / 255.);
                let color = [r, g, b0, f32::from(q.material)];
                push(&mut vertices, [a, b, c], color);
                push(&mut vertices, [a, c, d], color);
            }
            bind_attributes(self.vao[3 + idx], self.vbo[2 + idx]);
            upload(&vertices, gl::STATIC);
            self.ship_count[idx] = vertices.len() as i32;
        }
        let size = [1280, 576];
        self.target(size)?;
        // Both sides of stencils, pressure frames and viewport glass are visible.
        unsafe {
            gl::glDisable(gl::SCISSOR);
            gl::glDisable(gl::BLEND);
            gl::glDisable(gl::CULL);
            gl::glEnable(gl::DEPTH_TEST);
            gl::glDepthMask(1);
            gl::glDepthFunc(gl::LEQUAL);
            gl::glClearColor(0.008, 0.010, 0.014, 1.);
            gl::glClear(gl::COLOR | gl::DEPTH);
            gl::glUseProgram(self.ship_program);
            for (i, [x, y, z]) in basis(camera).into_iter().enumerate() {
                gl::glUniform3f(self.ship_uniforms[i], x, y, z);
            }
            let fy = 1.376_381_9;
            gl::glUniform2f(
                self.ship_uniforms[4],
                fy * size[1] as f32 / size[0] as f32,
                fy,
            );
            gl::glUniform1i(self.ship_uniforms[5], i32::from(links));
            gl::glUniform1i(self.ship_uniforms[6], idx as i32);
            gl::glBindVertexArray(self.vao[3 + idx]);
            gl::glDrawArrays(gl::TRI, 0, self.ship_count[idx]);
        }
        self.finish(viewport, 0., false, BodycamOptics::default(), Some(hud))
    }

    fn finish(
        &mut self,
        viewport: [i32; 4],
        time: f32,
        bodycam: bool,
        optics: BodycamOptics,
        hud: Option<RgbaLayer<'_>>,
    ) -> Result<(), String> {
        self.clear_window(viewport);
        bind_texture(self.textures[0]);
        // Fullscreen triangle samples the offscreen texture; all 3D has happened.
        unsafe {
            gl::glBindVertexArray(self.vao[2]);
            gl::glUseProgram(self.programs[1]);
            gl::glUniform2f(
                self.post_uniforms[0],
                viewport[2] as f32,
                viewport[3] as f32,
            );
            gl::glUniform1f(self.post_uniforms[1], time);
            gl::glUniform1i(self.post_uniforms[2], i32::from(bodycam));
            gl::glUniform4f(
                self.post_uniforms[3],
                optics.lens,
                optics.chroma,
                optics.vignette,
                optics.grain,
            );
            gl::glUniform2f(self.post_uniforms[4], optics.scanlines, optics.critical);
            gl::glDrawArrays(gl::TRI, 0, 3);
        }
        if let Some(hud) = hud {
            self.layer(1, hud, true)?;
        }
        check("arena frame")
    }
}

impl Drop for ArenaGpu {
    fn drop(&mut self) {
        // NativeActivity owner drops this value before making EGL non-current.
        // GLES permits deletion of zero names for partially allocated objects.
        unsafe {
            gl::glDeleteVertexArrays(8, self.vao.as_ptr());
            gl::glDeleteBuffers(7, self.vbo.as_ptr());
            gl::glDeleteTextures(3, self.textures.as_ptr());
            gl::glDeleteRenderbuffers(1, &self.depth);
            gl::glDeleteFramebuffers(1, &self.frame);
            for p in self.programs.into_iter().chain([self.ship_program]) {
                if p != 0 {
                    gl::glDeleteProgram(p);
                }
            }
        }
    }
}
