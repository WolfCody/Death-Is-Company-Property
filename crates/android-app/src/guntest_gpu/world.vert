#version 300 es
precision highp float;
layout(location=0) in vec3 a_position;
layout(location=1) in vec3 a_normal;
layout(location=2) in vec4 a_color;
uniform vec3 u_eye, u_right, u_up, u_forward;
uniform vec2 u_scale;
out vec3 v_position;
flat out vec3 v_normal;
flat out vec4 v_color;
out float v_depth;
void main() {
    vec3 d = a_position - u_eye;
    float z = dot(d,u_forward);
    // Perspective, near=.05 and far=128, +Y forward at zero yaw.
    const float n = .05, f = 128.0;
    gl_Position = vec4(dot(d,u_right)*u_scale.x, dot(d,u_up)*u_scale.y,
        ((f+n)/(f-n))*z - 2.0*f*n/(f-n), z);
    v_position = a_position;
    v_normal = a_normal;
    v_color = a_color;
    v_depth = z;
}
