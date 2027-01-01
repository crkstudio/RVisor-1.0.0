// HyperGlass. Port of rustyfiles/crates/rf-glass/src/glass.hlsl (9f06a995).
// Copyright (c) 2026 Özer Güzel (gelenmedya) — MIT, licencias/RustyFiles.txt
struct Params {
    panel: vec4f,
    style: vec4f,
    light_rotation: vec4f,
    frame: vec4f,
}
@group(0) @binding(0) var scene: texture_2d<f32>;
@group(0) @binding(1) var linear_sampler: sampler;
@group(0) @binding(2) var<uniform> params: Params;

@vertex fn vertex(@builtin(vertex_index) id: u32) -> @builtin(position) vec4f {
    let p = vec2f(f32((id << 1u) & 2u), f32(id & 2u));
    return vec4f(p * 2. - 1., 0., 1.);
}
fn height_profile(t: f32) -> f32 {
    return sqrt(sqrt(max(t*(4.-t*(6.-t*(4.-t))),0.)));
}
fn rim_shift(t: f32, bevel: f32) -> f32 {
    let x = max(t,0.001);
    let slope = (height_profile(min(x+0.001,1.))-height_profile(x))*550.;
    // Tangente de la diferencia con índice de refracción 1.5.
    let refracted = slope * inverseSqrt(2.25 + 1.25*slope*slope);
    return bevel*0.55*(slope-refracted)/(1.+slope*refracted);
}
fn sample_scene(pos: vec2f) -> vec4f {
    let d = pos-params.frame.xy;
    let cs = params.light_rotation.zw;
    let uv = vec2f(dot(d,cs),dot(d,vec2f(-cs.y,cs.x)))/params.frame.zw + 0.5;
    if any(abs(uv-0.5)>vec2f(0.5)) { return vec4f(0.); }
    return textureSampleLevel(scene,linear_sampler,uv,0.);
}
fn blur(pos: vec2f, spread: f32) -> vec3f {
    var sum = vec3f(0.);
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            sum += sample_scene(pos+vec2f(f32(x),f32(y))*(1.6*spread)).rgb;
        }
    }
    return sum/9.;
}
@fragment fn fragment(@builtin(position) pixel: vec4f) -> @location(0) vec4f {
    let style = params.style;
    let s = style.y;
    let pos = pixel.xy/s;
    let p = pos-params.panel.xy;
    let h = params.panel.zw;
    let radius = min(style.x,min(h.x,h.y));
    let q = abs(p)-(h-radius);
    let sg = step(vec2f(0.),p)*2.-1.;
    var n = select(vec2f(0.,sg.y),vec2f(sg.x,0.),q.x>q.y);
    if min(q.x,q.y)>0. { n=normalize(q)*sg; }
    let d = (radius-length(max(q,vec2f(0.)))-min(max(q.x,q.y),0.))*s;
    if d < -0.5 { discard; }
    let coverage = saturate(d+0.5)*style.z;
    let base = vec3f(39.,41.,46.)/255.;
    let media = smoothstep(0.55,0.99,sample_scene(pos).a);
    if media==0. {
        if style.x==0. { discard; }
        return vec4f(base*coverage,coverage);
    }
    let bevel = clamp(min(h.x,h.y)*0.42,4.,16.);
    let t = saturate(d/(s*bevel));
    let off = -n*rim_shift(t,bevel)-p*(1.-1./1.009);
    let spread = mix(0.4,3.,smoothstep(0.,1.,t));
    var c = blur(pos+off,spread);
    if t<1. {
        c.r=mix(c.r,sample_scene(pos+1.055*off).r,0.25);
        c.b=mix(c.b,sample_scene(pos+0.945*off).b,0.25);
    }
    let luma = dot(c,vec3f(0.2126,0.7152,0.0722));
    c=mix(mix(vec3f(luma),c,0.86),vec3f(30.,31.,35.)/255.,mix(0.68,0.80,style.w));
    let facing = dot(n,params.light_rotation.xy);
    let lit = pow(max(0.,facing),1.6);
    let back = 0.55*pow(max(0.,-facing),2.2);
    let rw = max(0.9*s,1.);
    let aa = saturate(d+1.);
    let ln = exp(-(d/rw)*(d/rw))*(0.22+0.78*(lit+back));
    let soft = exp(-d/(0.55*bevel*s))*0.22*(lit+0.6*back);
    let dz = (d-1.6*rw)/(0.9*rw);
    c=mix(c,vec3f(1.),saturate((ln+soft)*aa*0.35));
    c=mix(c,vec3f(0.),exp(-dz*dz)*0.10*aa*(1.-lit));
    return vec4f(mix(base,c,media)*coverage,coverage);
}
