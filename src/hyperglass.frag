#version 330 core
// HyperGlass. Port of rustyfiles/crates/rf-glass/src/glass.hlsl (9f06a995).
// Copyright (c) 2026 Özer Güzel (gelenmedya) — MIT, licencias/RustyFiles.txt
// RVisor: OpenGL, viewer framebuffer instead of a captured desktop.
uniform sampler2D scene;
uniform vec2 screen;
uniform vec4 panel; // center + half size, logical units, y down
uniform vec4 style; // radius, pixel ratio, opacity, light
uniform vec2 light;
out vec4 color;
float sat(float x){ return clamp(x,0.,1.); }
float ShapeDist(vec2 p,vec2 h,float r,out vec2 n){
    vec2 q=abs(p)-(h-r);
    vec2 sg=mix(vec2(-1.),vec2(1.),step(vec2(0.),p));
    if(min(q.x,q.y)>0.){
        n=normalize(q)*sg;
        return length(q)-r;
    }
    n=q.x>q.y?vec2(sg.x,0.):vec2(0.,sg.y);
    return max(q.x,q.y)-r;
}
float HeightProfile(float t){
    float q=t*(4.-t*(6.-t*(4.-t)));
    return pow(max(q,0.),0.25);
}
float RimShift(float t,float B,float T){
    if(t>=1.) return 0.;
    float t0=max(t,0.001), t1=min(t0+0.001,1.);
    float slope=(HeightProfile(t1)-HeightProfile(t0))/0.001*T/B;
    float inc=atan(slope);
    float refr=asin(sin(inc)/1.5);
    return T*tan(inc-refr);
}
vec3 SampleAcrylicTent(vec2 uv,float lod){
    float level=max(lod-.35,0.);
    vec2 d=.55*exp2(level)/screen;
    return .25*(textureLod(scene,uv-d,level).rgb+textureLod(scene,uv+d,level).rgb+
                textureLod(scene,uv+d*vec2(-1.,1.),level).rgb+textureLod(scene,uv+d*vec2(1.,-1.),level).rgb);
}
vec3 ApplyGradeTint(vec3 c){
    float l=dot(c,vec3(.2126,.7152,.0722));
    c=clamp(mix(vec3(l),c,.86),0.,1.);
    return mix(c,vec3(30,31,35)/255.,mix(.68,.80,style.w));
}
void main(){
    float s=style.y;
    vec2 pos=vec2(gl_FragCoord.x,screen.y-gl_FragCoord.y)/s;
    vec2 p=pos-panel.xy,h=panel.zw,n;
    float D=-ShapeDist(p,h,min(style.x,min(h.x,h.y)),n);
    float B=max(4.,min(16.,min(h.x,h.y)*.42));
    float t=sat(D/B);
    vec2 v=-n*RimShift(t,B,B*.55)-p*(1.-1./1.009);
    vec2 off=v*vec2(s,-s)/screen, uv=gl_FragCoord.xy/screen+off;
    float major=max(length(dFdx(uv)*screen),length(dFdy(uv)*screen));
    float lod=min(8.,log2(max(1.,1.2*9.*s*mix(.075,1.,smoothstep(0.,1.,t)))));
    lod=max(lod,log2(clamp(major,1.,48.))-1.);
    if(D*s<-.5)discard;
    // La ventana ya tiene acrílico. Sólo refractar contenido opaco del visor.
    float media=smoothstep(.55,.99,textureLod(scene,gl_FragCoord.xy/screen,0.).a);
    vec3 base=vec3(39,41,46)/255.;
    float coverage=sat(D*s+.5)*style.z;
    if(media==0.){
        if(style.x==0.) discard;
        color=vec4(base*coverage,coverage);
        return;
    }
    vec3 c=SampleAcrylicTent(uv,lod);
    if(t<1.){
        c.r=SampleAcrylicTent(uv+.055*off,lod).r;
        c.b=SampleAcrylicTent(uv-.055*off,lod).b;
    }
    c=ApplyGradeTint(c);
    float facing=dot(n,light);
    float lit=pow(max(0.,facing),1.6),back=.55*pow(max(0.,-facing),2.2);
    float d=D*s,rw=max(.9*s,1.),aa=sat(d+1.);
    float ln=exp(-(d/rw)*(d/rw))*(.22+.78*(lit+back));
    float soft=exp(-d/(.55*B*s))*.22*(lit+.6*back);
    float dz=(d-1.6*rw)/(.9*rw);
    c=mix(c,vec3(1.),sat((ln+soft)*aa*.35));
    c=mix(c,vec3(0.),exp(-dz*dz)*.10*aa*(1.-lit));
    c=mix(base,c,media);
    color=vec4(c*coverage,coverage);
}
