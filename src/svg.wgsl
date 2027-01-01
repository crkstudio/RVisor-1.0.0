struct Params {
    op: vec4f,
    color: vec4f,
}
@group(0) @binding(0) var first: texture_2d<f32>;
@group(0) @binding(1) var second: texture_2d<f32>;
@group(0) @binding(2) var output_tex: texture_storage_2d<rgba8unorm, write>;
@group(0) @binding(3) var<uniform> params: Params;

fn read_pixel(p: vec2i) -> vec4f {
    if any(p < vec2i(0)) || any(p >= vec2i(textureDimensions(first))) {
        return vec4f(0.);
    }
    return textureLoad(first, p, 0);
}

// Los 64 píxeles del grupo comparten los mismos pesos de la gaussiana.
var<workgroup> weights: array<f32, 64>;
fn gaussian(p: vec2i, axis: vec2i, radius: i32) -> vec4f {
    var sum = read_pixel(p);
    var total = 1.0;
    for (var i = 1; i <= radius; i++) {
        let w = weights[i-1];
        sum += w * (read_pixel(p + axis*i) + read_pixel(p - axis*i));
        total += 2.0 * w;
    }
    return sum / total;
}

@compute @workgroup_size(8, 8)
fn main(@builtin(global_invocation_id) tid: vec3u, @builtin(local_invocation_index) lane: u32) {
    let op = u32(params.op.x);
    let p = vec2i(tid.xy);
    if op == 1u || op == 2u {
        let sigma = params.op.y;
        let radius = min(64, i32(ceil(3.5 * sigma)));
        if i32(lane) < radius {
            let d = f32(lane + 1u) / sigma;
            weights[lane] = exp(-0.5 * d * d);
        }
        workgroupBarrier();
        if all(tid.xy < textureDimensions(output_tex)) {
            let axis = select(vec2i(0,1), vec2i(1,0), op == 1u);
            textureStore(output_tex, p, gaussian(p, axis, radius));
        }
        return;
    }
    if any(tid.xy >= textureDimensions(output_tex)) { return; }
    let a = textureLoad(first, p, 0);
    let b = textureLoad(second, p, 0);
    var result = a;
    switch op {
        case 0u: { result = vec4f(0., 0., 0., a.a); }
        case 3u: {
            let pos = vec2f(p) - params.op.yz;
            let lo = vec2i(floor(pos));
            let f = fract(pos);
            let top = mix(read_pixel(lo), read_pixel(lo + vec2i(1,0)), f.x);
            let bottom = mix(read_pixel(lo + vec2i(0,1)), read_pixel(lo + vec2i(1,1)), f.x);
            result = mix(top, bottom, f.y);
        }
        case 4u: { result = params.color; }
        case 5u: { result = a + b * (1.0 - a.a); }
        case 6u: { result = a * b.a; }
        case 7u: { result = a * (1.0 - b.a); }
        case 8u: { result = a * b.a + b * (1.0 - a.a); }
        case 9u: { result = a * (1.0 - b.a) + b * (1.0 - a.a); }
        case 10u: { result = params.color * a.a; }
        case 11u: {
            let k = params.color;
            let c = clamp(k.x*a*b + k.y*a + k.z*b + vec4f(k.w), vec4f(0.), vec4f(1.));
            result = min(c, vec4f(c.a));
        }
        default: {}
    }
    textureStore(output_tex, p, result);
}
