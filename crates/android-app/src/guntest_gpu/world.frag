#version 300 es
precision highp float;
uniform vec3 u_eye, u_forward;
uniform float u_lamp, u_flash;
in vec3 v_position;
flat in vec3 v_normal;
flat in vec4 v_color;
in float v_depth;
out vec4 frag_color;
// GuNTest materials derived from Dungeon 7402c2765 FpsGpuRenderer.
float hash(vec2 p) {
    vec3 q = fract(vec3(p.xyx) * 0.1031);
    q += dot(q, q.yzx + 33.33);
    return fract((q.x+q.y)*q.z);
}
float noise(vec2 p) {
    vec2 i = floor(p), f = fract(p);
    f = f*f*(3.0-2.0*f);
    return mix(mix(hash(i), hash(i+vec2(1,0)),f.x),
               mix(hash(i+vec2(0,1)),hash(i+vec2(1,1)),f.x),f.y);
}
void main() {
    vec3 albedo = v_color.rgb;
    if (v_color.a < .25) {
        frag_color=vec4(albedo*v_color.a,v_color.a);
        return;
    }
    if (abs(v_color.a - .641) < .002) {
        frag_color = vec4(albedo * 1.3, 1.0);
        return;
    }
    vec3 p = v_position;
    vec3 n = normalize(v_normal);
    vec3 white = vec3(mod(p.x,9.)-4.5, mod(p.y,8.)-4., p.z-3.17);
    vec3 red = vec3(white.x, mod(p.y+4.,8.)-4., white.z);
    float overhead = (0.5+0.5*max(0.,-dot(n,normalize(white))))/(1.+dot(white,white)*.21);
    float alarm = (0.42+0.58*max(0.,-dot(n,normalize(red))))/(1.+dot(red,red)*.42);
    vec3 light = vec3(.157,.169,.174)+vec3(1.08,1.23,1.36)*overhead+vec3(1.86,.025,.022)*alarm;
    if (v_color.a < .638) {
        vec2 plane = abs(n.z) > .8 ? p.xy : vec2(p.x+p.y,p.z);
        float grit = hash(floor(plane*121.));
        float stain = noise(plane*3.)*.32 + noise(plane*19.)*.22;
        vec2 joint = abs(fract(plane*vec2(.8,1.25)+.5)-.5);
        float seam = mix(.53,1.,smoothstep(.002,.012,min(joint.x,joint.y)));
        albedo *= (.43+stain+.43*grit)*seam;
        if (n.z > .85) {
            vec3 r = reflect(normalize(p-u_eye),n);
            vec2 at = p.xy + r.xy*(3.2/max(.18,r.z));
            float dx = mod(at.x,9.)-4.5;
            vec2 dy = vec2(mod(at.y,8.),mod(at.y+4.,8.))-4.;
            vec2 gloss = 1./(1.+dx*dx*1.8+dy*dy*4.);
            albedo += (.055+grit*.28)*(gloss.x+vec3(2.,.05,.03)*gloss.y);
        }
    } else {
        float hard_light = .38 + .7*max(dot(n,normalize(vec3(-.34,.46,.82))),0.);
        light += .46*hard_light + .31*pow(max(0.,1.-abs(dot(n,normalize(p-u_eye)))),3.);
    }
    vec3 lit = albedo*light;
    if (u_flash > 0. || u_lamp > 0.) {
        vec3 delta = u_eye + u_forward*.57 - p;
        float d = max(length(delta),.0001);
        vec3 l = delta/d;
        float ndl = max(dot(n,l),0.);
        if (u_flash > 0.) {
            float fade = 1.-smoothstep(2.09,3.8,d);
            lit += vec3(1.,.34,.12) * (u_flash*u_flash*3.2) * fade*ndl/(1.+.55*d+.18*d*d);
        }
        if (u_lamp > 0.) {
            float cone = dot(-l,u_forward);
            float spot = .35*smoothstep(.72,.88,cone) + .65*smoothstep(.88,.97,cone);
            float fade = 1.-smoothstep(12.,16.,d);
            lit += min(vec3(1.),vec3(.07)+albedo*1.25)*vec3(1.,.78,.58)
                * spot*fade*(.2+.8*ndl)*1.7/(1.+.09*d+.05*d*d);
        }
    }
    frag_color = vec4(mix(vec3(.008,.010,.014),lit,exp(-.075*v_depth)),1.);
}
