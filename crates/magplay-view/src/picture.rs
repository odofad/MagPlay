//! Drawing a decoded frame: its planes as textures, the shader, and the letterbox (coding
//! rulebook §19).
//!
//! Textures are made once per picture size and layout and written over for each frame. The
//! picture keeps its shape at every window size: black bars fill the rest.

use crate::colour::Conversion;
use magplay_core::media::decode::{PixelLayout, VideoFrame};
use magplay_core::media::Colour;
use magplay_core::time::FrameNumber;

/// Where the picture goes in a target: `(x, y, width, height)` in the target's pixels,
/// centred, as large as fits without changing its shape.
#[must_use]
pub fn letterbox(picture: (u32, u32), target: (u32, u32)) -> (f32, f32, f32, f32) {
    let (pw, ph) = (picture.0.max(1) as f32, picture.1.max(1) as f32);
    let (tw, th) = (target.0 as f32, target.1 as f32);
    let scale = (tw / pw).min(th / ph);
    let (w, h) = (pw * scale, ph * scale);
    ((tw - w) / 2.0, (th - h) / 2.0, w, h)
}

/// The textures of one picture size and layout, and their bind group.
struct Planes {
    size: (u32, u32),
    layout: PixelLayout,
    textures: [wgpu::Texture; 3],
    bind_group: wgpu::BindGroup,
}

/// Draws frames into a render pass.
pub struct PictureDrawer {
    pipeline: wgpu::RenderPipeline,
    bind_layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    uniform: wgpu::Buffer,
    planes: Option<Planes>,
    /// The number of the frame in the textures.
    frame: Option<FrameNumber>,
}

impl PictureDrawer {
    /// The shader and its pipeline, for a target of `format`.
    #[must_use]
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let bind_layout = bind_layout(device);
        let pipeline = pipeline(device, &bind_layout, format);
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("picture"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("colour"),
            size: 5 * 16,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Self { pipeline, bind_layout, sampler, uniform, planes: None, frame: None }
    }

    /// Writes `frame` into the textures, making them first if its size or layout is new.
    pub fn upload(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, frame: &VideoFrame, colour: Colour) {
        let size = (frame.width(), frame.height());
        if self.planes.as_ref().is_none_or(|p| p.size != size || p.layout != frame.layout()) {
            self.planes = Some(self.make_planes(device, frame));
        }
        let Some(planes) = &self.planes else { return };
        self.frame = Some(frame.number());
        queue.write_buffer(&self.uniform, 0, &Conversion::of(colour, frame.layout()).bytes());
        let bytes_per_sample = match frame.layout() {
            PixelLayout::Yuv420 => 1,
            PixelLayout::Yuv420Ten => 2,
        };
        for (index, texture) in planes.textures.iter().enumerate() {
            let Some(plane) = frame.plane(index) else { continue };
            let (Ok(stride), Some(used)) =
                (u32::try_from(plane.stride), last_byte(plane.stride, plane.width, plane.height, bytes_per_sample))
            else {
                continue;
            };
            let Some(data) = plane.data.get(..used) else {
                magplay_core::log_warn!("plane {index} of {frame:?} is shorter than its rows; not drawn");
                continue;
            };
            queue.write_texture(
                texture.as_image_copy(),
                data,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(stride),
                    rows_per_image: Some(plane.height),
                },
                wgpu::Extent3d { width: plane.width, height: plane.height, depth_or_array_layers: 1 },
            );
        }
    }

    fn make_planes(&self, device: &wgpu::Device, frame: &VideoFrame) -> Planes {
        let format = match frame.layout() {
            PixelLayout::Yuv420 => wgpu::TextureFormat::R8Unorm,
            PixelLayout::Yuv420Ten => wgpu::TextureFormat::Rg8Unorm,
        };
        let (width, height) = (frame.width(), frame.height());
        let make = |index: usize| {
            let (w, h) = if index == 0 { (width, height) } else { (width.div_ceil(2), height.div_ceil(2)) };
            device.create_texture(&wgpu::TextureDescriptor {
                label: Some("plane"),
                size: wgpu::Extent3d { width: w.max(1), height: h.max(1), depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
                texture_binding_view_dimension: Some(wgpu::TextureViewDimension::D2),
            })
        };
        let textures = [make(0), make(1), make(2)];
        let views = textures.each_ref().map(|t| t.create_view(&wgpu::TextureViewDescriptor::default()));
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("picture"),
            layout: &self.bind_layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: self.uniform.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&views[0]) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(&views[1]) },
                wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(&views[2]) },
                wgpu::BindGroupEntry { binding: 4, resource: wgpu::BindingResource::Sampler(&self.sampler) },
            ],
        });
        magplay_core::log_debug!("textures for {width}x{height} {:?}", frame.layout());
        Planes { size: (width, height), layout: frame.layout(), textures, bind_group }
    }

    /// Forgets the picture: nothing is drawn until the next frame. The textures go too.
    pub fn clear(&mut self) {
        self.planes = None;
        self.frame = None;
    }

    /// The number of the frame in the textures, drawn by the next [`Self::draw`].
    #[must_use]
    pub fn frame(&self) -> Option<FrameNumber> {
        self.frame
    }

    /// Draws the last frame uploaded, letterboxed in a target of `target` pixels. Draws
    /// nothing before the first frame.
    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>, target: (u32, u32)) {
        let Some(planes) = &self.planes else { return };
        let (x, y, w, h) = letterbox(planes.size, target);
        if w < 1.0 || h < 1.0 {
            return;
        }
        pass.set_viewport(x, y, w, h, 0.0, 1.0);
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &planes.bind_group, &[]);
        pass.draw(0..3, 0..1);
    }
}

/// The shader's bindings: the colour uniform, the three planes and the sampler.
fn bind_layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
    let texture = |binding| wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: true },
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        },
        count: None,
    };
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("picture"),
        entries: &[
            wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            },
            texture(1),
            texture(2),
            texture(3),
            wgpu::BindGroupLayoutEntry {
                binding: 4,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                count: None,
            },
        ],
    })
}

/// The shader's pipeline, drawing into `format` with no blending.
fn pipeline(
    device: &wgpu::Device,
    bind_layout: &wgpu::BindGroupLayout,
    format: wgpu::TextureFormat,
) -> wgpu::RenderPipeline {
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("picture"),
        source: wgpu::ShaderSource::Wgsl(include_str!("shaders/picture.wgsl").into()),
    });
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("picture"),
        bind_group_layouts: &[Some(bind_layout)],
        ..Default::default()
    });
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("picture"),
        layout: Some(&layout),
        vertex: wgpu::VertexState {
            module: &module,
            entry_point: Some("vertex_main"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            buffers: &[],
        },
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        fragment: Some(wgpu::FragmentState {
            module: &module,
            entry_point: Some("fragment_main"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            targets: &[Some(wgpu::ColorTargetState { format, blend: None, write_mask: wgpu::ColorWrites::ALL })],
        }),
        multiview_mask: None,
        cache: None,
    })
}

/// The bytes a plane's rows take: every row's stride but the last, which needs only its
/// samples. `None` if it does not fit in memory.
fn last_byte(stride: usize, width: u32, height: u32, bytes_per_sample: usize) -> Option<usize> {
    let rows = usize::try_from(height).ok()?;
    let row = usize::try_from(width).ok()?.checked_mul(bytes_per_sample)?;
    stride.checked_mul(rows.checked_sub(1)?)?.checked_add(row)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn same(got: (f32, f32, f32, f32), want: (f32, f32, f32, f32)) -> bool {
        let (g, w) = ([got.0, got.1, got.2, got.3], [want.0, want.1, want.2, want.3]);
        g.iter().zip(w).all(|(g, w)| (g - w).abs() < 1e-3)
    }

    #[test]
    fn a_wide_picture_in_a_tall_window_gets_bars_above_and_below() {
        assert!(same(letterbox((1920, 1080), (1000, 1000)), (0.0, 218.75, 1000.0, 562.5)));
    }

    #[test]
    fn a_four_three_picture_in_a_wide_window_gets_bars_left_and_right() {
        assert!(same(letterbox((426, 320), (1280, 640)), (214.0, 0.0, 852.0, 640.0)));
    }

    #[test]
    fn a_picture_of_the_same_shape_fills_the_window() {
        assert!(same(letterbox((568, 320), (1136, 640)), (0.0, 0.0, 1136.0, 640.0)));
    }

    #[test]
    fn the_shader_parses_and_validates() {
        use wgpu::naga;
        let module = naga::front::wgsl::parse_str(include_str!("shaders/picture.wgsl")).expect("WGSL");
        naga::valid::Validator::new(naga::valid::ValidationFlags::all(), naga::valid::Capabilities::empty())
            .validate(&module)
            .expect("valid");
    }

    #[test]
    fn a_plane_ends_after_its_last_rows_samples() {
        assert_eq!(last_byte(640, 568, 320, 1), Some(640 * 319 + 568));
        assert_eq!(last_byte(4096, 960, 540, 2), Some(4096 * 539 + 1920));
        assert_eq!(last_byte(640, 568, 0, 1), None);
    }
}
