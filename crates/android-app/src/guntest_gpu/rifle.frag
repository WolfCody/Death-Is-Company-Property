#version 300 es
// SPDX-License-Identifier: GPL-3.0-or-later
// Dungeon 7402c2765, FpsGpuRenderer foreground selectors in view space.
precision highp float;
uniform vec3 u_sun, u_muzzle;
uniform float u_flash, u_report;
in vec3 v_eye;
in vec2 v_uv;
flat in vec3 v_normal, v_rgb;
out vec4 frag_color;
float hash(vec2 p) {
    vec3 q = fract(vec3(p.xyx)*.1031);
    q += dot(q, q.yzx+33.33);
    return fract((q.x+q.y)*q.z);
}
void main() {
    if (u_flash > 0.) {
        vec2 d = abs(v_uv);
        float glow = max(0.,1.-length(d));
        float ray = max(0.,1.-.68*max(d.x,d.y)-3.*min(d.x,d.y));
        float alpha = u_flash*(.42*glow+.5*ray);
        frag_color = vec4(mix(vec3(1.,.49,.20),vec3(1.,.93,.88),glow*glow)*alpha,alpha);
        return;
    }
    // The lens triangles constrain the reticle. Its position comes from
    // the camera ray, never interpolated texture coordinates on the glass.
    if (abs(v_uv.x-20.) < .001) {
        float r = length(v_eye.xy)/max(.001,v_eye.z);
        float aa = max(fwidth(r),.0005);
        if (r > max(.005,aa*.96) && abs(r-.020) > max(.0017,aa*.54)) discard;
        float core = 1.-smoothstep(.001,.004+aa,r);
        frag_color = vec4(1.,.035+.32*core,.025,1.);
        return;
    }
    vec3 c = v_rgb;
    if (v_uv.x > 7. && v_uv.x < 14.) {
        vec2 p = v_uv*382.;
        float grain = hash(floor(p));
        if (c.r > c.g*2.) {
            frag_color = vec4(c*(3.25+.45*grain),1.);
            return;
        }
        float cut = hash(floor(vec2(p.x*.085, p.y+p.x*.25)));
        float scuff = smoothstep(.93,1.,cut)*smoothstep(.35,1.,grain);
        float edge = 1.-abs(dot(v_normal,normalize(v_eye)));
        c *= .78+.32*grain;
        c += vec3(.095,.089,.084)*scuff+vec3(.022)*edge*edge;
    }
    c *= .62+.35*max(dot(v_normal,normalize(u_sun)),0.);
    if (u_report > 0.) {
        vec3 d = u_muzzle-v_eye;
        float r = length(d);
        c += vec3(1.,.34,.12)*u_report*max(dot(v_normal,d/max(.001,r)),0.)
             *(1.-smoothstep(2.09,3.8,r))/(1.+.55*r+.18*r*r);
    }
    frag_color = vec4(c*3.2+.025,1.);
}
