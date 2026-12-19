#version 300 es
precision mediump float;
uniform sampler2D u_texture;
in vec2 v_uv;
out vec4 frag_color;
void main() {
    // Native RGBA UI and held-item layers are stored in top-left row order.
    frag_color = texture(u_texture,vec2(v_uv.x,1.0-v_uv.y));
}
