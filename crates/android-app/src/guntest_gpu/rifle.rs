// SPDX-License-Identifier: GPL-3.0-or-later
//! WF516 with independent depth, rendered before the bodycam pass.
use super::{check, gl, normal, program, uniform, V3};
use company_ui::viewmodel::Pose;
use wolf_engine::{
    dzek_motion::Wf516Rig,
    wf516::{self, MeshPart},
};

#[derive(Default)]
pub(super) struct Rifle {
    program: gl::Id,
    vao: gl::Id,
    vbo: gl::Id,
    count: i32,
    uniforms: [i32; 12],
    socket: V3,
    pm: bool,
}
impl Rifle {
    pub fn new(pm: bool, breaker: bool) -> Result<Self, String> {
        let mesh = (if pm {
            wf516::pm::mesh()
        } else if breaker {
            wf516::breaker_mesh()
        } else {
            wf516::field_mesh()
        })
        .map_err(|e| format!("WF516 mesh: {e:?}"))?;
        let mut vertices = Vec::with_capacity(mesh.triangles().len() * 3);
        for t in mesh.triangles() {
            let group = match t.part {
                MeshPart::Magazine => 1.,
                MeshPart::SupportPaw => 2.,
                MeshPart::Bolt => 3.,
                _ => 0.,
            };
            let [r, g, b] = t.base_color;
            let [nx, ny, nz] = normal(t.points).unwrap_or([0., 1., 0.]);
            let uv = t.uv.unwrap_or_default();
            for ([x, y, z], [u, v]) in t.points.into_iter().zip(uv) {
                vertices.push([x, y, z, nx, ny, nz, r, g, b, u, v, group]);
            }
        }
        let program = program(include_str!("rifle.vert"), include_str!("rifle.frag"))?;
        let mut rifle = Self {
            program,
            pm,
            count: vertices.len() as i32,
            socket: mesh.muzzle_socket,
            uniforms: [
                c"u_origin",
                c"u_x",
                c"u_y",
                c"u_z",
                c"u_mag",
                c"u_paw",
                c"u_bolt",
                c"u_muzzle",
                c"u_sun",
                c"u_scale",
                c"u_flash",
                c"u_report",
            ]
            .map(|n| uniform(program, n)),
            ..Default::default()
        };
        // One packed 12-float record per vertex, installed once per context.
        unsafe {
            gl::glGenVertexArrays(1, &mut rifle.vao);
            gl::glGenBuffers(1, &mut rifle.vbo);
            gl::glBindVertexArray(rifle.vao);
            gl::glBindBuffer(gl::ARRAY, rifle.vbo);
            gl::glBufferData(
                gl::ARRAY,
                std::mem::size_of_val(vertices.as_slice()) as isize,
                vertices.as_ptr().cast(),
                gl::STATIC,
            );
            for (index, n, offset) in [(0, 3, 0), (1, 3, 12), (2, 3, 24), (3, 2, 36), (4, 1, 44)] {
                gl::glVertexAttribPointer(index, n, gl::FLOAT, 0, 48, offset as *const _);
                gl::glEnableVertexAttribArray(index);
            }
        }
        check("WF516 upload")?;
        Ok(rifle)
    }

    pub fn draw(&self, pose: Pose, view: [V3; 4], scale: [f32; 2]) {
        let rig = Wf516Rig::with_sight(pose.motion, pose.roll, pose.sight);
        let parts = if self.pm {
            wf516::pm::offsets(pose.reload, pose.bolt)
        } else {
            wf516::part_offsets(pose.reload, pose.bolt)
        };
        let sun = |[x, y, z]: V3| -0.34 * x + 0.46 * y + 0.82 * z;
        let light = [sun(view[1]), sun(view[2]), sun(view[3])];
        let vectors = rig
            .basis()
            .into_iter()
            .chain(parts)
            .chain([rig.point(self.socket), light]);
        let power = ((pose.bolt - 0.30) / 0.70).clamp(0., 1.) * (1. - 0.8 * pose.sight);
        // Same offscreen target as the world. Preserve color and reset only
        // depth, so the near weapon cannot intersect the arena walls.
        unsafe {
            gl::glClear(gl::DEPTH);
            gl::glUseProgram(self.program);
            gl::glBindVertexArray(self.vao);
            for (i, [x, y, z]) in vectors.enumerate() {
                gl::glUniform3f(self.uniforms[i], x, y, z);
            }
            gl::glUniform2f(self.uniforms[9], scale[0], scale[1]);
            gl::glUniform1f(self.uniforms[10], 0.);
            gl::glUniform1f(self.uniforms[11], power * power);
            gl::glDrawArrays(gl::TRI, 0, self.count);
            if power > 0. {
                gl::glDisable(gl::DEPTH_TEST);
                gl::glEnable(gl::BLEND);
                gl::glBlendFunc(gl::ONE, gl::ONE_MINUS_SRC_ALPHA);
                gl::glUniform1f(self.uniforms[10], power);
                gl::glDrawArrays(gl::TRI, 0, 6);
                gl::glDisable(gl::BLEND);
            }
        }
    }
}
impl Drop for Rifle {
    fn drop(&mut self) {
        // Owned and released with ArenaGpu while its context is current.
        unsafe {
            gl::glDeleteBuffers(1, &self.vbo);
            gl::glDeleteVertexArrays(1, &self.vao);
            if self.program != 0 {
                gl::glDeleteProgram(self.program);
            }
        }
    }
}
