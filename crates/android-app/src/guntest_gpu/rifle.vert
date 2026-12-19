#version 300 es
// SPDX-License-Identifier: GPL-3.0-or-later
precision highp float;
layout(location=0) in vec3 a_position;
layout(location=1) in vec3 a_normal;
layout(location=2) in vec3 a_rgb;
layout(location=3) in vec2 a_uv;
layout(location=4) in float a_group;
uniform vec3 u_origin, u_x, u_y, u_z;
uniform vec3 u_mag, u_paw, u_bolt, u_muzzle;
uniform vec2 u_scale;
uniform float u_flash;
out vec3 v_eye;
out vec2 v_uv;
flat out vec3 v_normal, v_rgb;
void main() {
    mat3 rig = mat3(u_x, u_y, u_z);
    vec3 shift = a_group == 1. ? u_mag : (a_group == 2. ? u_paw :
                 (a_group == 3. ? u_bolt : vec3(0.)));
    vec3 p = u_origin + rig*(a_position+shift);
    v_normal = normalize(rig*a_normal);
    v_rgb = a_rgb;
    v_uv = a_uv;
    if (u_flash > 0.) {
        // A small camera-facing quad at the same socket used by the tracer.
        vec2 corner = vec2((gl_VertexID==1 || gl_VertexID==2 || gl_VertexID==4) ? 1. : -1.,
                           (gl_VertexID==2 || gl_VertexID==4 || gl_VertexID==5) ? 1. : -1.);
        v_uv = corner;
        p = u_muzzle;
        p.xy += corner*(.06+.14*u_flash);
    }
    v_eye = p;
    const float n = .05, f = 12.;
    gl_Position = vec4(p.xy*u_scale, ((f+n)*p.z-2.*f*n)/(f-n), p.z);
}
