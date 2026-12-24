// The overlay's text: one rectangle in the window's top-left corner, textured with the
// block of text set on the CPU (build plan M3.6). The texture is the text's coverage, one
// byte a pixel; the colour comes out premultiplied here (white text over a ground of
// GROUND alpha, as text.rs says), and the pipeline blends it so.

// The ground's alpha, the same as text.rs's GROUND.
const GROUND: f32 = 0.6;

struct Overlay {
    // The window's size in pixels, then unused.
    size: vec4<f32>,
    // The block's left, top, width and height in window pixels.
    rect: vec4<f32>,
};

@group(0) @binding(0) var<uniform> overlay: Overlay;
@group(0) @binding(1) var block: texture_2d<f32>;
@group(0) @binding(2) var block_sampler: sampler;

struct Varying {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vertex_main(@builtin(vertex_index) vertex: u32) -> Varying {
    // Two triangles: corners 0,1,2 and 2,1,3 of the rectangle.
    let corner = select(select(vertex, 2u, vertex == 3u), select(1u, 3u, vertex == 5u), vertex >= 4u);
    let right = f32(corner & 1u);
    let down = f32(corner >> 1u);
    let x = overlay.rect.x + right * overlay.rect.z;
    let y = overlay.rect.y + down * overlay.rect.w;
    var out: Varying;
    out.position = vec4<f32>(x / overlay.size.x * 2.0 - 1.0, 1.0 - y / overlay.size.y * 2.0, 0.0, 1.0);
    out.uv = vec2<f32>(right, down);
    return out;
}

@fragment
fn fragment_main(in: Varying) -> @location(0) vec4<f32> {
    let coverage = textureSample(block, block_sampler, in.uv).r;
    return vec4<f32>(coverage, coverage, coverage, GROUND + (1.0 - GROUND) * coverage);
}
