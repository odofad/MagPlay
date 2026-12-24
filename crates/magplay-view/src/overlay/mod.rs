//! The overlay (PLAN §2, item 7; build plan M3.6): the readout as text in the top-left
//! corner, drawn over the picture. The channel meters (`meters.rs`) are the rest of it. The
//! text is set as a block of pixels on the CPU (`text.rs`) and drawn as one textured
//! rectangle.

use crate::overlay::text::{lines_of, px_of, Block, Lines, Typesetter, FONT_PATH};
use magplay_core::player::readout::Readout;

pub mod text;

/// The space from the window's corner, in pixels.
const MARGIN: f32 = 8.0;
/// The GPU objects' label, for debugging. §14 allowed: a label, not the protocol word.
const LABEL: &str = "overlay";

/// The uniform the shader reads: the window's size, then the block's rectangle.
#[derive(Debug, Clone, Copy)]
#[repr(C)]
struct Uniform {
    size: [f32; 4],
    rect: [f32; 4],
}

impl Uniform {
    fn bytes(&self) -> Vec<u8> {
        self.size.iter().chain(&self.rect).flat_map(|v| v.to_le_bytes()).collect()
    }
}

/// The block's texture and its bind group, remade when the block's size changes.
struct Texture {
    size: (u32, u32),
    texture: wgpu::Texture,
    bind_group: wgpu::BindGroup,
}

/// Draws the overlay's text.
pub struct OverlayDrawer {
    pipeline: wgpu::RenderPipeline,
    bind_layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    uniform: wgpu::Buffer,
    /// `None` when the font could not be read: the overlay is then the meters alone.
    typesetter: Option<Typesetter>,
    readout: Option<Readout>,
    /// What the block on the GPU was set from: the lines, at a size; `None` until set.
    set_from: Option<(Vec<String>, f32)>,
    texture: Option<Texture>,
}

impl OverlayDrawer {
    /// The shader and its pipeline, for a target of `format`; the font from [`FONT_PATH`],
    /// or a warning in the log and no text.
    #[must_use]
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let bind_layout = bind_layout(device);
        let pipeline = pipeline(device, &bind_layout, format);
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some(LABEL),
            mag_filter: wgpu::FilterMode::Nearest,
            min_filter: wgpu::FilterMode::Nearest,
            ..Default::default()
        });
        let uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some(LABEL),
            size: 8 * 4,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let typesetter = match std::fs::read(FONT_PATH)
            .map_err(|e| e.to_string())
            .and_then(|bytes| Typesetter::new(bytes).map_err(|e| e.to_string()))
        {
            Ok(typesetter) => Some(typesetter),
            Err(why) => {
                magplay_core::log_warn!("the overlay has no text: {FONT_PATH}: {why} (install fonts-dejavu-core)");
                None
            }
        };
        Self { pipeline, bind_layout, sampler, uniform, typesetter, readout: None, set_from: None, texture: None }
    }

    /// The readout to draw; `None` draws nothing. Returns whether it changed.
    pub fn show(&mut self, readout: Option<&Readout>) -> bool {
        if readout == self.readout.as_ref() {
            return false;
        }
        self.readout = readout.cloned();
        true
    }

    /// Draws the text over a target of `target` pixels: every line, or the few of a small
    /// window. Draws nothing with no readout. The block is set again only when its lines or
    /// its size change.
    pub fn draw(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        pass: &mut wgpu::RenderPass<'_>,
        target: (u32, u32),
    ) {
        let px = px_of(target.1);
        let (Some(readout), Some(typesetter)) = (&self.readout, self.typesetter.as_mut()) else { return };
        let lines = lines_of(readout, Lines::for_height(target.1));
        if self.set_from.as_ref() != Some(&(lines.clone(), px)) {
            let block = typesetter.block(px, &lines, target.0);
            self.upload(device, queue, &block);
            self.set_from = Some((lines, px));
        }
        let Some(texture) = &self.texture else { return };
        let (width, height) = (target.0 as f32, target.1 as f32);
        let rect = [MARGIN, MARGIN, texture.size.0 as f32, texture.size.1 as f32];
        queue.write_buffer(&self.uniform, 0, &Uniform { size: [width, height, 0.0, 0.0], rect }.bytes());
        pass.set_viewport(0.0, 0.0, width, height, 0.0, 1.0);
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &texture.bind_group, &[]);
        pass.draw(0..6, 0..1);
    }

    /// Puts the block in the texture, making a new one at a new size.
    fn upload(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, block: &Block) {
        if block.width == 0 || block.height == 0 {
            self.texture = None;
            return;
        }
        if self.texture.as_ref().is_none_or(|t| t.size != (block.width, block.height)) {
            self.texture = Some(self.make_texture(device, (block.width, block.height)));
        }
        let Some(texture) = &self.texture else { return };
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &texture.texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &block.rgba,
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(block.width * 4), rows_per_image: None },
            wgpu::Extent3d { width: block.width, height: block.height, depth_or_array_layers: 1 },
        );
    }

    fn make_texture(&self, device: &wgpu::Device, size: (u32, u32)) -> Texture {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some(LABEL),
            size: wgpu::Extent3d { width: size.0, height: size.1, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some(LABEL),
            layout: &self.bind_layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: self.uniform.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&view) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&self.sampler) },
            ],
        });
        Texture { size, texture, bind_group }
    }
}

/// The shader's bindings: the uniform, the block and the sampler.
fn bind_layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some(LABEL),
        entries: &[
            wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 1,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 2,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                count: None,
            },
        ],
    })
}

/// The shader's pipeline, blending the premultiplied block over the picture.
fn pipeline(
    device: &wgpu::Device,
    bind_layout: &wgpu::BindGroupLayout,
    format: wgpu::TextureFormat,
) -> wgpu::RenderPipeline {
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some(LABEL),
        source: wgpu::ShaderSource::Wgsl(include_str!("../shaders/overlay.wgsl").into()),
    });
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some(LABEL),
        bind_group_layouts: &[Some(bind_layout)],
        ..Default::default()
    });
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(LABEL),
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
            targets: &[Some(wgpu::ColorTargetState {
                format,
                blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        multiview_mask: None,
        cache: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shader_parses_and_validates() {
        use wgpu::naga;
        let module = naga::front::wgsl::parse_str(include_str!("../shaders/overlay.wgsl")).expect("WGSL");
        naga::valid::Validator::new(naga::valid::ValidationFlags::all(), naga::valid::Capabilities::empty())
            .validate(&module)
            .expect("valid");
    }

    #[test]
    fn the_uniform_is_eight_floats() {
        assert_eq!(Uniform { size: [1.0; 4], rect: [2.0; 4] }.bytes().len(), 8 * 4);
    }
}
