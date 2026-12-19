// The picture: Y'CbCr planes to R'G'B' (coding rulebook §19). The numbers come from
// colour.rs (`Conversion`); this shader only applies them, per pixel.

struct Colour {
    // R', G' and B' from (Y', Cb, Cr).
    rows: array<vec4<f32>, 3>,
    // Y' scale, Y' offset, 1 for 10-bit samples (two bytes a sample in .r and .g), unused.
    y: vec4<f32>,
    // Cb and Cr scale, offset, unused, unused.
    c: vec4<f32>,
};

@group(0) @binding(0) var<uniform> colour: Colour;
@group(0) @binding(1) var plane_y: texture_2d<f32>;
@group(0) @binding(2) var plane_u: texture_2d<f32>;
@group(0) @binding(3) var plane_v: texture_2d<f32>;
@group(0) @binding(4) var picture_sampler: sampler;

struct Varying {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

// One triangle covering the viewport, which is the letterbox's picture area.
@vertex
fn vertex_main(@builtin(vertex_index) index: u32) -> Varying {
    let uv = vec2<f32>(f32((index << 1u) & 2u), f32(index & 2u));
    var out: Varying;
    out.position = vec4<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, 0.0, 1.0);
    out.uv = uv;
    return out;
}

// A sample's code value over its largest: 8-bit in .r; 10-bit as low byte .r, high byte .g.
// Filtering the two bytes apart and adding them is the same as filtering the value.
fn raw(sample: vec4<f32>) -> f32 {
    let ten = sample.r * 255.0 + sample.g * 255.0 * 256.0;
    return select(sample.r, ten / 1023.0, colour.y.z > 0.5);
}

@fragment
fn fragment_main(in: Varying) -> @location(0) vec4<f32> {
    let y = raw(textureSample(plane_y, picture_sampler, in.uv)) * colour.y.x + colour.y.y;
    let cb = raw(textureSample(plane_u, picture_sampler, in.uv)) * colour.c.x + colour.c.y;
    let cr = raw(textureSample(plane_v, picture_sampler, in.uv)) * colour.c.x + colour.c.y;
    let ycc = vec3<f32>(y, cb, cr);
    let rgb = vec3<f32>(dot(colour.rows[0].xyz, ycc), dot(colour.rows[1].xyz, ycc), dot(colour.rows[2].xyz, ycc));
    return vec4<f32>(clamp(rgb, vec3<f32>(0.0), vec3<f32>(1.0)), 1.0);
}
