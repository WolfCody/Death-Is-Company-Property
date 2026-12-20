#version 300 es
// PT-6 "Half Pay". Lit steel, glass, phosphor instruments and a distant sky.
precision highp float;
in vec3 v_position;
flat in vec3 v_normal;
flat in vec4 v_color;
in float v_depth;
uniform vec3 u_eye;
uniform int u_links;
out vec4 frag_color;

float hash(vec2 v) {
    vec3 a=fract(v.xyx*vec3(.1031,.103,.0973));
    a+=dot(a,a.yzx+33.33);
    return fract((a.x+a.y)*a.z);
}
float bands(float y) {
    return sin(y*4.7)*.32+sin(y*1.7)*.41+sin(y*12.3)*.16+sin(y*31.)*.11;
}

// Infinite sky, independent of head position. The front half of the ring
// crosses the planet, the far half disappears behind its limb.
vec3 orbit(vec3 ray) {
    vec2 uv=ray.xz/max(ray.y,.01);
    vec2 cells=uv*238.;
    float star=hash(floor(cells));
    vec3 sky=vec3(.012,.023,.05)+vec3(.07,.087,.12)*exp(-abs(uv.y-uv.x*.23+.08)*7.);
    sky+=step(.974,star)*(.4+.6*star)*(1.-smoothstep(.0,.34,length(fract(cells)-.5)));
    vec2 p=(uv-vec2(-.137,.072))/.169;
    p=mat2(.974,-.226,.226,.974)*p;
    float r=length(p);
    float belt=length(vec2(p.x,p.y*5.7));
    float edge=smoothstep(1.19,1.28,belt)*(1.-smoothstep(2.12,2.25,belt));
    vec3 ring=vec3(.87,.68,.47)*(.68+.22*bands(belt*18.)+.07*sin(belt*333.));
    ring*=.26+.74*smoothstep(.006,.036,abs(belt-1.74));
    sky+=vec3(.26,.41,.56)*exp(-abs(r-1.)*22.);
    if (r<1.) {
        vec3 n=vec3(p,sqrt(max(0.,1.-r*r)));
        float sun=max(0.,dot(n,normalize(vec3(-.98,.64,.28))));
        float row=p.y+.012*sin(p.x*12.+p.y*6.);
        float storm=bands(row*9.)+.19*bands(row*28.);
        vec3 albedo=mix(vec3(.29,.42,.54),vec3(.93,.71,.50),smoothstep(-.62,.87,storm));
        sky=vec3(.039,.061,.095)+albedo*(sun+.05);
        sky+=vec3(.33,.58,.73)*pow(1.-n.z,3.);
    }
    if (r>1. || p.y<0.) sky=mix(sky,ring,edge*.88);
    return sky;
}

vec3 screen(vec2 q, vec3 color) {
    vec2 uv=q*vec2(2.7,4.9);
    float lines=1.-smoothstep(.02,.12,abs(fract(uv.y*4.)-.5));
    float grid=max(step(.958,fract(uv.x*5.)),step(.957,fract(uv.y*4.)));
    float trace=.48+.20*sin(uv.x*9.)+.09*sin(uv.x*18.)+.045*sin(uv.x*33.);
    float glow=exp(-abs(fract(uv.y)-trace)*32.);
    float dash=step(.63,hash(floor(uv*vec2(13.,10.))))*step(.8,fract(uv.y*10.));
    return color*(.11+.12*grid+.033*lines+.82*glow+.41*dash);
}

void main() {
    vec3 p=v_position;
    vec3 ray=normalize(p-u_eye);
    vec3 n=gl_FrontFacing?v_normal:-v_normal;
    vec3 c=v_color.rgb;
    int mat=int(v_color.a+.5);
    bool horizontal=abs(n.z)>.7;
    vec2 q=horizontal?p.xy:vec2(abs(n.x)>.7?p.y:p.x,p.z);
    if (mat==4) {
        c=orbit(ray);
    } else if (mat==1 || mat>=10) {
        if(mat>=10 && (u_links & (1<<(mat-10)))==0) c=vec3(.089,.135,.147);
        else c*=1.13;
    } else if (mat==6) {
        float wave=sin(p.x*19.+sin(p.y*10.))+sin(p.y*27.+sin(p.x*13.));
        c=c*(.19+.25*pow(.5+.25*wave,4.)+.42*pow(1.-abs(ray.z),3.));
    } else if (mat==3) {
        c=screen(q,c);
    } else {
        if(mat==2) c*=mix(.14,1.,step(.49,fract((q.y-q.x)*3.1)));
        vec2 tile=fract(q*vec2(1.33,.67));
        vec2 seam=min(tile,1.-tile);
        float d=min(seam.x,seam.y);
        if(mat==5){
            c*=.43+.38*smoothstep(.002,.011,d);
            c*=1.+.094*step(.47,fract((q.x+q.y)*28.));
            c*=.53+.47*smoothstep(.77,1.22,abs(q.x));
            if(length(seam-vec2(.046,.025))<.009)c*=.26;
        }else if(mat==0){
            c*=.80+.20*smoothstep(0.,.006,d);
        }
        vec3 a=vec3(abs(p.x)-.96,mod(p.y,3.)-1.5,p.z-3.);
        float pool=1./(1.+.53*a.x*a.x+1.4*a.y*a.y+.23*a.z*a.z);
        vec3 light=mix(vec3(1.,.82,.61),vec3(.37,.98,1.),smoothstep(5.2,7.6,p.y)*(1.-smoothstep(10.,13.,p.y)));
        vec3 steel=vec3(.30,.37,.44)+light*(.39+.82*pool)*(.78+.32*n.z);
        steel+=vec3(.4,.67,.87)*smoothstep(14.,18.,p.y)*(.68+.31*n.y);
        steel+=vec3(.66,.27,.068)*exp(-abs(p.y-1.)*1.34);
        float fade=smoothstep(0.,.43,p.z)*smoothstep(0.,.46,3.8-abs(p.x));
        float rim=pow(1.-abs(dot(n,ray)),4.);
        c=c*steel*(.56+.44*fade)+(.044+.086*pool)*rim;
        c*=.88+.22*hash(floor(q*196.));
        if(horizontal && n.z>.6) c+=.085*light*pool;
        c=mix(c,vec3(.067,.093,.12),min(.32,v_depth*.018));
    }
    vec2 xy=gl_FragCoord.xy/vec2(1280.,576.)-.5;
    c*=1.-.74*dot(xy,xy);
    c+=.021*(hash(gl_FragCoord.xy)-.5);
    frag_color=vec4(c,1.);
}
