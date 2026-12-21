#version 300 es
// PT-6 "Half Pay". Lit steel, glass, phosphor instruments and a distant sky.
precision highp float;
in vec3 v_position;
flat in vec3 v_normal;
flat in vec4 v_color;
in float v_depth;
uniform vec3 u_eye;
uniform int u_links;
uniform int u_dock;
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
    // Project the distant planet into a separate direction above the mooring.
    vec3 sight=u_dock!=0?normalize(vec3(-.54,1.,.46)):vec3(0.,1.,0.);
    if(u_dock==4)sight=normalize(vec3(-1.22,1.,.65));
    vec3 right=normalize(cross(sight,vec3(0.,0.,1.)));
    vec2 uv=vec2(dot(ray,right),dot(ray,cross(right,sight)))/max(dot(ray,sight),.05);
    vec2 field=vec2(atan(ray.x,ray.y),asin(clamp(ray.z,-1.,1.)));
    vec2 cells=field*325.;
    float star=hash(floor(cells));
    vec3 sky=vec3(.012,.023,.05)+vec3(.07,.087,.12)*exp(-abs(uv.y-uv.x*.23+.08)*7.);
    sky+=step(.974,star)*(.4+.6*star)*(1.-smoothstep(.0,.34,length(fract(cells)-.5)));
    float band=field.y-.23-.135*sin(field.x*3.)-.035*sin(field.x*8.);
    float plume=1./(1.+band*band*180.);
    sky+=plume*vec3(.045,.136,.174)*(.73+.27*sin(field.x*29.+field.y*7.));
    if(u_dock!=0){
        float dust=exp(-abs(field.y-.21*sin(field.x*3.)-.35)*7.);
        sky+=dust*(.52+.45*hash(floor(field*131.)))*vec3(.105,.086,.19);
        if(dot(ray,sight)<.64)return sky;
    }
    vec2 p=u_dock!=0?uv/(u_dock==4?.455:(u_dock==2?.31:.227)):(uv-vec2(-.137,.072))/.169;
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
    float raster=.91+.09*sin(q.y*463.);
    float marker=1.-smoothstep(.015,.038,abs(fract(uv.x)-.67));
    float pip=marker*(1.-smoothstep(.025,.056,abs(fract(uv.y)-trace)));
    return raster*(color*(.081+.135*grid+.033*lines+1.06*glow+.42*dash+.21*marker)
                  +vec3(.75,.92,1.)*(pip+.17*glow*glow));
}

void main() {
    vec3 p=v_position;
    vec3 ray=normalize(p-u_eye);
    vec3 n=gl_FrontFacing?v_normal:-v_normal;
    vec3 c=v_color.rgb;
    int mat=int(v_color.a+.5);
    bool horizontal=abs(n.z)>.7;
    vec2 q=horizontal?p.xy:vec2(abs(n.x)>.7?p.y:p.x,p.z);
    if (u_dock==3) {
        if (mat>=30 && (u_links & (1<<(mat-30)))!=0) discard;
        if (mat==1) {
            c*=1.24;
        } else {
            float cold=smoothstep(6.5,8.2,p.y);
            vec3 lamp=mix(vec3(1.,.42,.16),vec3(.14,.69,1.),cold);
            vec3 head=normalize(u_eye-p);
            float light=max(0.,dot(n,head));
            float nearLamp=1./(1.+distance(p,u_eye)*.32);
            float glare=1./(1.+pow(abs(mod(p.y+.38,2.)-1.)*3.,2.)+abs(p.z-3.2));
            float wear=.9+.12*hash(floor(q*149.));
            vec2 edges=abs(fract(q*vec2(1.,2.))-.5);
            if (mat==5 || mat==0) wear*=1.-.45*step(.491,max(edges.x,edges.y));
            c*=wear*(vec3(.13,.19,.27)+lamp*(.32+.93*glare)+vec3(.74,.87,1.)*nearLamp*(.32+light));
            if(mat==5) c+=lamp*glare*.6/(1.+abs(abs(p.x)-.84)*2.);
            if(mat>=30)c+=v_color.rgb*.32;
            c+=vec3(.12,.13,.16)*pow(light,24.);
            c=mix(c,lamp*.16,smoothstep(3.,20.,v_depth)*.67);
        }
    } else if (mat==4) {
        c=orbit(ray);
    } else if (u_dock==4) {
        vec3 sun=normalize(vec3(-.6,-.43,.72));
        float key=max(dot(n,sun),0.);
        float fill=max(dot(n,normalize(vec3(.78,-.15,-.64))),0.);
        float rim=pow(1.-clamp(abs(dot(ray,n)),0.,1.),3.);
        // High bits mark salvaged cassettes. Keep their empty frames.
        if(mat>=50){
            if((u_links & (64 << ((mat-50)&1)))!=0) discard;
            mat=mat>=52?1:0;
        }
        if(mat>=40){
            int state=(u_links >> (2*(mat-40)))&3;
            c=state==0?vec3(1.,.56,.094):state==1?vec3(.19,1.,.73):vec3(1.,.09,.04);
        }else if(mat==1)c*=1.23;
        else{
            vec2 f=abs(fract(q*vec2(.65,1.25))-.5);
            float joint=max(f.x,f.y);
            float seam=.61+.39*(1.-smoothstep(.478,.495,joint));
            float damage=hash(floor(q*67.));
            float fleck=hash(floor(q*4.));
            float spec=pow(max(0.,dot(reflect(ray,n),sun)),23.);
            float torch=max(0.,dot(-ray,n))/(1.+dot(p-u_eye,p-u_eye)*.16);
            vec3 alloy=vec3(.16,.19,.26)+vec3(1.33,1.09,.86)*key+vec3(.23,.49,.78)*fill+torch;
            if(mat==8) c*=alloy*(.35+.44*damage+.55*fleck);
            else {
                c*=alloy*seam*(.86+.2*damage+.07*fleck);
                c+=vec3(.16,.22,.32)*rim+vec3(.67,.67,.65)*spec;
                c+=vec3(.14,.23,.29)*(1.-smoothstep(.005,.013,abs(joint-.47)))*damage;
            }
        }
        c=mix(c,vec3(.064,.091,.149),.31*smoothstep(16.,46.,v_depth));
    } else if (u_dock==2 && mat!=1) {
        vec3 sun=normalize(vec3(-.68,-.38,.75));
        float d=max(0.,dot(n,sun));
        float rim=pow(max(0.,1.-abs(dot(ray,n))),3.);
        float grit=hash(floor(q*135.)+floor(p.z*23.));
        float rock=hash(floor(q*21.)+floor(p.z*6.));
        vec3 ice=vec3(.33,.65,1.);
        vec3 light=vec3(.21,.25,.38)+vec3(1.28,1.04,.74)*d;
        light+=ice*.48*max(0.,dot(n,normalize(vec3(.82,.41,.24))));
        if(mat>=20 && (u_links & (1<<(mat-20)))==0) {
            c*=.87+.42*d+grit*.16;
            c+=vec3(.67,.81,1.)*(.33*rim+.29*pow(d,8.));
        } else {
            if(mat>=20)c=vec3(.20,.17,.18);
            c*=light*(.66+.31*grit+.23*rock);
            c+=ice*.24*rim;
            if(mat==9)c+=vec3(.58,.52,.41)*pow(max(0.,dot(reflect(ray,n),sun)),17.);
            c=mix(c,vec3(.093,.079,.149),smoothstep(5.,24.,v_depth)*.65);
        }
    } else if (mat==1 || mat>=10) {
        if(mat>=10 && (u_links & (1<<(mat-10)))==0) c=vec3(.089,.135,.147);
        else c*=1.13;
    } else if (mat==7) {
        vec3 r=reflect(ray,n);
        c=vec3(.022,.061,.085)+vec3(.30,.53,.68)*smoothstep(.3,.97,r.z);
        c+=vec3(.88,.55,.28)*exp(-abs(r.z-.19)*38.);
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
        if(u_dock!=0) {
            vec3 l=normalize(vec3(-.48,-.65,.87));
            float shine=pow(max(dot(reflect(ray,n),l),0.),22.);
            float illumination=.35+.64*max(dot(n,l),0.);
            vec3 cold=vec3(.45,.59,.83)*max(0.,dot(n,vec3(.86,.25,.49)));
            vec3 base=v_color.rgb;
            if(mat==5){
                float contact=length(vec2(abs(p.x)-2.15,p.y-2.55));
                float second=length(vec2(abs(p.x)-4.25,p.y-5.72));
                float shade=smoothstep(.61,1.63,min(contact,second));
                vec3 refl=p.x<0.?vec3(.48,.25,.068):vec3(.56,.043,.055);
                c=(c*.41+base*.21)*(.44+.56*shade);
                c+=refl*exp(-abs(abs(p.x)-2.15)*2.4-abs(p.y-1.3)*.82)*.68;
                c+=vec3(.11,.18,.25)*exp(-abs(abs(p.x)-4.4)*1.75);
                c+=vec3(.16,.082,.02)*exp(-abs(abs(p.x)-.86)*13.);
                if(abs(p.x)<.74)c*=.72;
                if(p.y>8.)c*=.54+.27*step(.48,fract(p.y*6.));
            }else{
                c=mix(c,base*(vec3(1.,.87,.79)*illumination+cold)+vec3(.36,.44,.58)*shine,.78);
                c*=.81+.19*smoothstep(0.,.01,d);
                c+=vec3(.074,.128,.17)*rim;
                c*=.61+.39*smoothstep(0.,1.1,abs(p.z));
            }
        }
    }
    if (mat==0 || mat==5) {
        float rim=1.-abs(dot(ray,n));
        vec2 line=abs(fract(q*vec2(1.,1.75))-.5);
        float trim=smoothstep(.481,.495,max(line.x,line.y));
        float rivet=1.-smoothstep(.01,.023,length(line-.452));
        c+=vec3(.082,.113,.145)*(.46*trim+rim*rim+.78*rivet);
        c*=.78+.22*smoothstep(.012,.29,abs(p.z)+.31*abs(n.z));
    }
    vec2 xy=gl_FragCoord.xy/vec2(1280.,576.)-.5;
    c*=1.-.74*dot(xy,xy);
    c+=.021*(hash(gl_FragCoord.xy)-.5);
    frag_color=vec4(c,1.);
}
