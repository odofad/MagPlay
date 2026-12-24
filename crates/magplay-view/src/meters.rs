//! Drawing the channel meters over the picture (build plan M2.7): one bar a channel along
//! the right edge, in decibels, falling at a steady rate once a peak has passed.

use magplay_core::media::MAX_CHANNELS;
use magplay_core::sound::meters::{bar_of, Meters};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// How far a bar falls each second once its peak has passed: a tenth of the bar a tenth of a
/// second, so a transient is seen and a steady tone holds.
const FALL_PER_SECOND: f32 = 1.0;
/// The bars' height, as a fraction of the window's.
const HEIGHT: f32 = 0.5;

/// The uniform the shader reads: the window's size, the count and the bar height, then
/// sixteen levels.
#[derive(Debug, Clone, Copy)]
#[repr(C)]
struct Uniform {
    size: [f32; 4],
    bars: [f32; MAX_CHANNELS],
}

impl Uniform {
    fn bytes(&self) -> Vec<u8> {
        self.size.iter().chain(&self.bars).flat_map(|v| v.to_le_bytes()).collect()
    }
}

/// Draws the meters.
pub struct MeterDrawer {
    pipeline: wgpu::RenderPipeline,
    bind_group: wgpu::BindGroup,
    uniform: wgpu::Buffer,
    meters: Option<Arc<Meters>>,
    /// What each bar showed last, and when.
    shown: [f32; MAX_CHANNELS],
    last: Instant,
}

impl MeterDrawer {
    /// The shader and its pipeline, for a target of `format`.
    #[must_use]
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("meters"),
            size: ((4 + MAX_CHANNELS) * 4) as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bind_layout = bind_layout(device);
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("meters"),
            layout: &bind_layout,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: uniform.as_entire_binding() }],
        });
        let pipeline = pipeline(device, &bind_layout, format);
        Self { pipeline, bind_group, uniform, meters: None, shown: [0.0; MAX_CHANNELS], last: Instant::now() }
    }

    /// The meters to draw from; `None` draws nothing.
    pub fn follow(&mut self, meters: Option<Arc<Meters>>) {
        self.meters = meters;
        self.shown = [0.0; MAX_CHANNELS];
    }

    /// Takes the peaks and works out each bar's height now: a new peak at once, an old one
    /// falling. Returns how many bars there are.
    fn update(&mut self, now: Instant) -> usize {
        let Some(meters) = &self.meters else { return 0 };
        let count = meters.count();
        let fall = fallen(now.duration_since(self.last));
        self.last = now;
        for (channel, shown) in self.shown.iter_mut().enumerate().take(count) {
            *shown = bar_of(meters.take(channel)).max(*shown - fall);
        }
        count
    }

    /// Whether any bar is still up: the window redraws by and by while bars fall.
    #[must_use]
    pub fn is_moving(&self) -> bool {
        self.shown.iter().any(|&s| s > 0.0)
    }

    /// Draws the bars over a target of `target` pixels. Draws nothing with no meters.
    pub fn draw(&mut self, queue: &wgpu::Queue, pass: &mut wgpu::RenderPass<'_>, target: (u32, u32)) {
        let count = self.update(Instant::now());
        if count == 0 {
            return;
        }
        let (width, height) = (target.0 as f32, target.1 as f32);
        let uniform = Uniform { size: [width, height, count as f32, height * HEIGHT], bars: self.shown };
        queue.write_buffer(&self.uniform, 0, &uniform.bytes());
        pass.set_viewport(0.0, 0.0, width, height, 0.0, 1.0);
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &self.bind_group, &[]);
        pass.draw(0..6, 0..u32::try_from(count).unwrap_or(0));
    }
}

/// The shader's one binding: the uniform.
fn bind_layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("meters"),
        entries: &[wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: wgpu::ShaderStages::VERTEX,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        }],
    })
}

/// The shader's pipeline, blending over the picture.
fn pipeline(
    device: &wgpu::Device,
    bind_layout: &wgpu::BindGroupLayout,
    format: wgpu::TextureFormat,
) -> wgpu::RenderPipeline {
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("meters"),
        source: wgpu::ShaderSource::Wgsl(include_str!("shaders/meters.wgsl").into()),
    });
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("meters"),
        bind_group_layouts: &[Some(bind_layout)],
        ..Default::default()
    });
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("meters"),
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
                blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        multiview_mask: None,
        cache: None,
    })
}

/// How far a bar falls in `elapsed`.
fn fallen(elapsed: Duration) -> f32 {
    elapsed.as_secs_f32() * FALL_PER_SECOND
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shader_parses_and_validates() {
        use wgpu::naga;
        let module = naga::front::wgsl::parse_str(include_str!("shaders/meters.wgsl")).expect("WGSL");
        naga::valid::Validator::new(naga::valid::ValidationFlags::all(), naga::valid::Capabilities::empty())
            .validate(&module)
            .expect("valid");
    }

    #[test]
    fn a_bar_rises_at_once_and_falls_a_bar_a_second() {
        assert!((fallen(Duration::from_millis(100)) - 0.1).abs() < 1e-6);
        let meters = Arc::new(Meters::new());
        meters.reset(2);
        meters.raise(0, 1.0);
        let mut shown = [0.0f32; MAX_CHANNELS];
        let fall = fallen(Duration::from_millis(250));
        for (channel, s) in shown.iter_mut().enumerate().take(2) {
            *s = bar_of(meters.take(channel)).max(*s - fall);
        }
        assert!((shown[0] - 1.0).abs() < 1e-6, "full scale at once");
        for (channel, s) in shown.iter_mut().enumerate().take(2) {
            *s = bar_of(meters.take(channel)).max(*s - fall);
        }
        assert!((shown[0] - 0.75).abs() < 1e-6, "a quarter down after a quarter second of silence");
        assert!(shown[1].abs() < 1e-6);
    }

    #[test]
    fn the_uniform_is_twenty_floats() {
        let uniform = Uniform { size: [1.0, 2.0, 3.0, 4.0], bars: [0.5; MAX_CHANNELS] };
        assert_eq!(uniform.bytes().len(), 20 * 4);
    }
}
