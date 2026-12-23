// The channel meters: one bar a channel along the window's right edge, drawn over the
// picture (build plan M2.7). Each instance is one bar; six vertices make its rectangle.

struct Meters {
    // The window's size in pixels, then the number of bars and the bar height in pixels.
    size: vec4<f32>,
    // Each bar's height, 0 to 1 (decibels from -60), four to a row.
    bars: array<vec4<f32>, 4>,
};

@group(0) @binding(0) var<uniform> meters: Meters;

const BAR_WIDTH: f32 = 6.0;
const GAP: f32 = 2.0;
const MARGIN: f32 = 8.0;

struct Varying {
    @builtin(position) position: vec4<f32>,
    // How far up the bar this vertex is, 0 to 1: the colour follows it.
    @location(0) up: f32,
};

@vertex
fn vertex_main(@builtin(vertex_index) vertex: u32, @builtin(instance_index) bar: u32) -> Varying {
    let count = u32(meters.size.z);
    let level = meters.bars[bar / 4u][bar % 4u];
    // Two triangles: corners 0,1,2 and 2,1,3 of the rectangle.
    let corner = select(select(vertex, 2u, vertex == 3u), select(1u, 3u, vertex == 5u), vertex >= 4u);
    let right = f32(corner & 1u);
    let top = f32(corner >> 1u);
    // Bars stand from the bottom, the last channel nearest the right edge.
    let from_right = f32(count - 1u - bar);
    let x0 = meters.size.x - MARGIN - (from_right + 1.0) * (BAR_WIDTH + GAP) + GAP;
    let x = x0 + right * BAR_WIDTH;
    let height = meters.size.w * level;
    let y = meters.size.y - MARGIN - top * height;
    var out: Varying;
    out.position = vec4<f32>(x / meters.size.x * 2.0 - 1.0, 1.0 - y / meters.size.y * 2.0, 0.0, 1.0);
    out.up = top * level;
    return out;
}

@fragment
fn fragment_main(in: Varying) -> @location(0) vec4<f32> {
    // Green to -18 dBFS (0.7 of the bar), amber to -6 (0.9), red above.
    let green = vec3<f32>(0.2, 0.85, 0.3);
    let amber = vec3<f32>(0.95, 0.75, 0.2);
    let red = vec3<f32>(0.95, 0.25, 0.2);
    let colour = select(select(green, amber, in.up > 0.7), red, in.up > 0.9);
    return vec4<f32>(colour, 0.9);
}
