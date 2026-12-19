#version 300 es
precision highp float;
uniform sampler2D u_texture;
uniform vec2 u_resolution;
uniform float u_time;
uniform bool u_bodycam;
uniform vec2 u_motion; // movement strength, decaying shot impulse
in vec2 v_uv;
out vec4 frag_color;
float noise(vec2 p) {
    return fract(sin(dot(p,vec2(12.9898,78.233))+u_time*17.)*43758.5453);
}
// Base Dungeon bodycam preset, excluding unrelated campaign damage/gate cuts.
void main() {
    if (!u_bodycam) { frag_color = texture(u_texture, v_uv); return; }
    float aspect = u_resolution.x / max(u_resolution.y,1.);
    vec2 centre = (v_uv-.5)*vec2(aspect,1.);
    float radius2 = dot(centre,centre);
    float maxr2 = (aspect*aspect+1.)*.25;
    float impact = u_motion.y;
    float lens = min(.48,.4+.035*u_motion.x+.07*impact);
    vec2 warped = centre*(1.+lens*(radius2/maxr2-1.));
    vec2 uv = .5 + warped/vec2(aspect,1.);
    vec2 fringe = normalize(centre+vec2(.00001))*((.0084+.036*impact)*radius2)/vec2(aspect,1.);
    vec3 c = vec3(texture(u_texture,clamp(uv+fringe,0.,1.)).r,
                  texture(u_texture,clamp(uv,0.,1.)).g,
                  texture(u_texture,clamp(uv-fringe,0.,1.)).b);
    float vignette = 1.-min(.60,.56+.168*impact)*smoothstep(.2,1.5,radius2);
    float grain = (noise(gl_FragCoord.xy)-.5)*(.03825+.0119*u_motion.x+.05525*impact);
    float scan = 1.-(.021+.015*impact)*(.5+.5*sin(gl_FragCoord.y*3.14159265));
    float dither = (noise(floor(gl_FragCoord.xy*.25))-.5)*.018;
    c = max(c*vignette*scan+grain+dither,vec3(0.));
    c = (1.-exp(-c*1.8))/(1.-exp(-1.8));
    c = mix(vec3(dot(c,vec3(.299,.587,.114))),c,.85);
    frag_color = vec4(clamp(c,0.,1.),1.);
}
