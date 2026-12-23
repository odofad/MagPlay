//! The window: a native Wayland window with the app id `magplay`, and its `wgpu` surface
//! (coding rulebook §19; PLAN §2, item 8).
//!
//! [`run`] takes the thread it is called on for `winit`'s event loop (the main thread). Once
//! the window and the adapter are ready it calls back with what `hello` reports, and a
//! [`Handle`] that ends the loop. No Wayland session is `no_display`; no adapter that can draw
//! to the window is `no_gpu`. MagPlay never asks for a position or to stay on top.

use crate::adapter::{self, block_on};
use crate::keys::{Held, Pressed};
use crate::meters::MeterDrawer;
use crate::overlay::OverlayDrawer;
use crate::picture::PictureDrawer;
use magplay_core::command::event::{Backend, Drawing};
use magplay_core::command::key::Key as KeyName;
use magplay_core::command::{Rate, WindowSize};
use magplay_core::error::{Error, ErrorCode};
use magplay_core::media::decode::VideoFrame;
use magplay_core::media::Colour;
use magplay_core::player::readout::{Overlay, Readout};
use magplay_core::sound::meters::Meters;
use magplay_core::sound::Muted;
use magplay_core::time::FrameNumber;
use std::collections::HashSet;
use std::sync::Arc;
use std::time::{Duration, Instant};
use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::{ElementState, WindowEvent};
use winit::event_loop::{ActiveEventLoop, EventLoop, EventLoopProxy};
use winit::keyboard::{Key, ModifiersState};
use winit::platform::wayland::WindowAttributesExtWayland;
use winit::window::{Fullscreen, Window, WindowId};

/// The Wayland app id. A contract: compositor rules match on it (PLAN §11). Set here only.
pub const APP_ID: &str = "magplay";

/// The window's size when it opens, in logical pixels, until the state file (M4.4) and the
/// smallest size (M1.10) are built.
pub const START_SIZE: LogicalSize<u32> = LogicalSize::new(640, 360);

/// How often at most the `frame N on screen` debug line is written while playing.
const ON_SCREEN_EVERY: Duration = Duration::from_millis(100);

/// The smallest the window can be made, in logical pixels; chosen properly in M1.10.
pub const MIN_SIZE: LogicalSize<u32> = LogicalSize::new(160, 90);

// The window opens no smaller than its smallest size; checked when building.
const _: () = assert!(START_SIZE.width >= MIN_SIZE.width && START_SIZE.height >= MIN_SIZE.height);

/// Whether the window fills the screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FullScreen {
    /// It fills the screen.
    On,
    /// It is a window.
    Off,
}

/// What the window reports once it can draw.
#[derive(Debug, Clone)]
pub struct Ready {
    /// The backend drawing, for `hello`.
    pub backend: Backend,
    /// A GPU or the CPU, for `hello`.
    pub drawing: Drawing,
    /// The adapter's name, for the log.
    pub adapter: String,
}

/// Asks the window's loop to end, from any thread.
#[derive(Debug, Clone)]
pub struct Handle {
    proxy: EventLoopProxy<Request>,
}

impl Handle {
    /// Ends the window's loop; [`run`] then returns. Does nothing if it has ended already.
    pub fn close(&self) {
        if self.proxy.send_event(Request::Close).is_err() {
            magplay_core::log_debug!("the window's loop had ended already");
        }
    }

    /// Shows nothing: the window goes black.
    pub fn clear(&self) {
        self.send(Request::Clear);
    }

    /// The channel meters to draw, or `None` for none.
    pub fn show_meters(&self, meters: Option<Arc<Meters>>) {
        self.send(Request::Meters(meters));
    }

    /// Whether the overlay is drawn, and what it reads; `None` with no clip open. Hidden,
    /// the meters are not drawn either.
    pub fn show_overlay(&self, shown: Overlay, readout: Option<Readout>) {
        self.send(Request::Overlay(shown, readout.map(Box::new)));
    }

    /// Tells the window one second of the open clip's frames, rounded, for `Shift+←` and
    /// `Shift+→`; 0 with no clip.
    pub fn set_frames_in_a_second(&self, frames: u32) {
        self.send(Request::FramesInASecond(frames));
    }

    /// Tells the window the shuttle rate now, for `l`.
    pub fn set_rate(&self, rate: Rate) {
        self.send(Request::Rate(rate));
    }

    /// The keys MagPlay keeps; every other goes to the host (`keys`).
    pub fn set_own_keys(&self, keys: Vec<KeyName>) {
        self.send(Request::OwnKeys(keys));
    }

    /// Tells the window whether sound is muted, for `Shift+M`.
    pub fn set_muted(&self, muted: Muted) {
        self.send(Request::Muted(muted));
    }

    /// Fills the screen with the window, or stops filling it.
    pub fn set_fullscreen(&self, full: FullScreen) {
        self.send(Request::Fullscreen(full));
    }

    /// Asks the compositor for a window of `size` logical pixels (a tiling compositor
    /// keeps its own); no smaller than [`MIN_SIZE`].
    pub fn set_size(&self, size: WindowSize) {
        self.send(Request::Size(size));
    }

    fn send(&self, request: Request) {
        if self.proxy.send_event(request).is_err() {
            magplay_core::log_debug!("the window's loop had ended already");
        }
    }

    /// Shows `frame`, drawn with `colour`, from the next screen refresh on.
    pub fn show(&self, frame: Arc<VideoFrame>, colour: Colour) {
        if self.proxy.send_event(Request::Show(frame, colour)).is_err() {
            magplay_core::log_debug!("the window's loop had ended already");
        }
    }
}

/// What other threads ask of the window.
#[derive(Debug)]
enum Request {
    Close,
    Show(Arc<VideoFrame>, Colour),
    Clear,
    Fullscreen(FullScreen),
    Size(WindowSize),
    Muted(Muted),
    Meters(Option<Arc<Meters>>),
    Overlay(Overlay, Option<Box<Readout>>),
    OwnKeys(Vec<KeyName>),
    FramesInASecond(u32),
    Rate(Rate),
}

type OnReady = Box<dyn FnOnce(Ready, Handle)>;
type OnKey = Box<dyn Fn(Pressed)>;

/// Opens the window and runs its loop on this thread until [`Handle::close`]. A key pressed
/// in the window goes to `on_key`: MagPlay's own as its command, the rest for the host (the
/// key map, `keys.rs`).
///
/// # Errors
///
/// `no_display` when there is no Wayland session; `no_gpu` when no adapter can draw to the
/// window. Both before `on_ready` is called.
pub fn run(on_ready: impl FnOnce(Ready, Handle) + 'static, on_key: impl Fn(Pressed) + 'static) -> Result<(), Error> {
    // winit's text names its own source files, which differ by machine: it goes to the debug
    // lines, and the error says what is wrong in MagPlay's words.
    let no_display = |e: &dyn std::fmt::Display| {
        magplay_core::log_debug!("winit: {e}");
        Error::new(ErrorCode::NoDisplay, "no Wayland session to open a window in".to_string())
    };
    let event_loop = EventLoop::<Request>::with_user_event().build().map_err(|e| no_display(&e))?;
    let proxy = event_loop.create_proxy();
    let mut app = App {
        on_ready: Some(Box::new(on_ready)),
        on_key: Box::new(on_key),
        proxy,
        gpu: None,
        failed: None,
        mods: ModifiersState::empty(),
        muted: Muted::Off,
        k_held: Held::No,
        frames_in_a_second: 0,
        rate: Rate::Pause,
        overlay: Overlay::Shown,
        own: crate::keys::OWN.into_iter().collect(),
    };
    event_loop.run_app(&mut app).map_err(|e| no_display(&e))?;
    app.failed.map_or(Ok(()), Err)
}

struct App {
    on_ready: Option<OnReady>,
    on_key: OnKey,
    proxy: EventLoopProxy<Request>,
    gpu: Option<Gpu>,
    failed: Option<Error>,
    mods: ModifiersState,
    muted: Muted,
    k_held: Held,
    frames_in_a_second: u32,
    rate: Rate,
    overlay: Overlay,
    /// The keys MagPlay keeps (`keys::OWN` unless the host says otherwise).
    own: HashSet<KeyName>,
}

impl ApplicationHandler<Request> for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        let Some(on_ready) = self.on_ready.take() else { return };
        match Gpu::new(event_loop) {
            Ok((gpu, ready)) => {
                magplay_core::log_info!("drawing with {} on {:?}", ready.adapter, ready.backend);
                gpu.window.request_redraw();
                self.gpu = Some(gpu);
                on_ready(ready, Handle { proxy: self.proxy.clone() });
            }
            Err(error) => {
                self.failed = Some(error);
                event_loop.exit();
            }
        }
    }

    fn user_event(&mut self, event_loop: &ActiveEventLoop, request: Request) {
        match request {
            Request::Close => event_loop.exit(),
            Request::Show(frame, colour) => {
                if let Some(gpu) = self.gpu.as_mut() {
                    gpu.picture.upload(&gpu.device, &gpu.queue, &frame, colour);
                    gpu.window.request_redraw();
                }
            }
            Request::Clear => {
                if let Some(gpu) = self.gpu.as_mut() {
                    gpu.picture.clear();
                    gpu.window.request_redraw();
                }
            }
            Request::Muted(muted) => self.muted = muted,
            Request::OwnKeys(keys) => self.own = keys.into_iter().collect(),
            Request::FramesInASecond(frames) => self.frames_in_a_second = frames,
            Request::Rate(rate) => self.rate = rate,
            Request::Meters(meters) => {
                if let Some(gpu) = self.gpu.as_mut() {
                    gpu.meters.follow(meters);
                    gpu.window.request_redraw();
                }
            }
            Request::Overlay(shown, readout) => {
                let was = (self.overlay, self.gpu.as_mut().map(|gpu| gpu.overlay.show(readout.as_deref())));
                self.overlay = shown;
                if let Some(gpu) = self.gpu.as_mut() {
                    gpu.overlay_shown = shown;
                    if was != (shown, Some(false)) {
                        gpu.window.request_redraw();
                    }
                }
            }
            Request::Fullscreen(full) => {
                magplay_core::log_debug!("full screen {full:?}");
                if let Some(gpu) = &self.gpu {
                    gpu.window.set_fullscreen((full == FullScreen::On).then_some(Fullscreen::Borderless(None)));
                }
            }
            Request::Size(size) => {
                let wanted = LogicalSize::new(size.width.max(MIN_SIZE.width), size.height.max(MIN_SIZE.height));
                magplay_core::log_debug!("window size asked {}x{}", wanted.width, wanted.height);
                if let Some(gpu) = &self.gpu {
                    // The compositor answers with a resize event, or keeps its own size.
                    if let Some(now) = gpu.window.request_inner_size(wanted) {
                        magplay_core::log_debug!("window size given at once: {}x{}", now.width, now.height);
                    }
                }
            }
        }
    }

    fn window_event(&mut self, _event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        let Some(gpu) = self.gpu.as_mut() else { return };
        match event {
            WindowEvent::Resized(size) => {
                gpu.resize(size.width, size.height);
                gpu.window.request_redraw();
            }
            WindowEvent::RedrawRequested => gpu.draw(),
            WindowEvent::ModifiersChanged(mods) => self.mods = mods.state(),
            WindowEvent::KeyboardInput { event, .. } => {
                let is_k = matches!(&event.logical_key, Key::Character(c) if c.as_str() == "k");
                if is_k && !event.repeat {
                    self.k_held = if event.state == ElementState::Pressed { Held::Yes } else { Held::No };
                }
                if event.state == ElementState::Pressed && !event.repeat {
                    let fullscreen = if gpu.window.fullscreen().is_some() { FullScreen::On } else { FullScreen::Off };
                    let now = crate::keys::Now {
                        fullscreen,
                        muted: self.muted,
                        k_held: self.k_held,
                        frames_in_a_second: self.frames_in_a_second,
                        rate: self.rate,
                        overlay: self.overlay,
                    };
                    if let Some(pressed) = crate::keys::pressed(&event.logical_key, self.mods, now, &self.own) {
                        magplay_core::log_debug!("key {:?} with {:?}: {pressed:?}", event.logical_key, self.mods);
                        (self.on_key)(pressed);
                    }
                }
            }
            // MagPlay ends only on `quit` or when the host goes (PLAN §3): the host owns it.
            WindowEvent::CloseRequested => magplay_core::log_info!("the window was asked to close; the host decides"),
            _ => {}
        }
    }
}

/// The window, its surface and the device drawing to it.
struct Gpu {
    window: Arc<Window>,
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    picture: PictureDrawer,
    meters: MeterDrawer,
    overlay: OverlayDrawer,
    overlay_shown: Overlay,
    /// The last `frame N on screen` line: its frame and when.
    last_said: Option<(FrameNumber, Instant)>,
}

impl Gpu {
    fn new(event_loop: &ActiveEventLoop) -> Result<(Self, Ready), Error> {
        let attributes = Window::default_attributes()
            .with_title("MagPlay")
            .with_name(APP_ID, "")
            .with_inner_size(START_SIZE)
            .with_min_inner_size(MIN_SIZE);
        let window = Arc::new(
            event_loop
                .create_window(attributes)
                .map_err(|e| Error::new(ErrorCode::NoDisplay, format!("cannot open a window: {e}")))?,
        );
        let no_gpu = |what: &str, e: &dyn std::fmt::Display| Error::new(ErrorCode::NoGpu, format!("{what}: {e}"));
        let mut descriptor =
            wgpu::InstanceDescriptor::new_with_display_handle(Box::new(event_loop.owned_display_handle()));
        descriptor.backends = wgpu::Backends::VULKAN | wgpu::Backends::GL;
        // `WGPU_BACKEND=gl` (or `vulkan`) holds MagPlay to one backend, for tests on the stick.
        let instance = wgpu::Instance::new(descriptor.with_env());
        let surface =
            instance.create_surface(Arc::clone(&window)).map_err(|e| no_gpu("cannot draw to the window", &e))?;
        let chosen = adapter::choose(&instance, &surface)?;
        let (device, queue) = block_on(chosen.adapter.request_device(&wgpu::DeviceDescriptor::default()))
            .map_err(|e| no_gpu("the adapter refused a device", &e))?;
        let size = window.inner_size();
        let mut config = surface
            .get_default_config(&chosen.adapter, size.width.max(1), size.height.max(1))
            .ok_or_else(|| Error::new(ErrorCode::NoGpu, "the adapter cannot draw to the window".to_string()))?;
        config.format =
            crate::adapter::surface_format(&surface.get_capabilities(&chosen.adapter).formats, config.format);
        // Fifo, never wgpu's default (coding rulebook §19).
        config.present_mode = wgpu::PresentMode::Fifo;
        surface.configure(&device, &config);
        magplay_core::log_debug!(
            "surface {:?}, {:?}, {}x{}",
            config.format,
            config.present_mode,
            config.width,
            config.height
        );
        let ready = Ready { backend: chosen.backend, drawing: chosen.drawing, adapter: chosen.name };
        let picture = PictureDrawer::new(&device, config.format);
        let meters = MeterDrawer::new(&device, config.format);
        let overlay = OverlayDrawer::new(&device, config.format);
        let gpu = Self {
            window,
            surface,
            device,
            queue,
            config,
            picture,
            meters,
            overlay,
            overlay_shown: Overlay::Shown,
            last_said: None,
        };
        Ok((gpu, ready))
    }

    fn resize(&mut self, width: u32, height: u32) {
        if width == 0 || height == 0 {
            return;
        }
        self.config.width = width;
        self.config.height = height;
        self.surface.configure(&self.device, &self.config);
    }

    /// Draws the window: the last frame shown, letterboxed on black, and the overlay over it
    /// when shown.
    fn draw(&mut self) {
        let texture = match self.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(t) | wgpu::CurrentSurfaceTexture::Suboptimal(t) => t,
            wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                self.surface.configure(&self.device, &self.config);
                self.window.request_redraw();
                return;
            }
            other => {
                magplay_core::log_debug!("no surface texture this time: {other:?}");
                return;
            }
        };
        let view = texture.texture.create_view(&wgpu::TextureViewDescriptor::default());
        let mut encoder = self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
            })],
            ..Default::default()
        });
        let target = (self.config.width, self.config.height);
        self.picture.draw(&mut pass, target);
        if self.overlay_shown == Overlay::Shown {
            self.meters.draw(&self.queue, &mut pass, target);
            self.overlay.draw(&self.device, &self.queue, &mut pass, target);
        }
        drop(pass);
        self.queue.submit([encoder.finish()]);
        self.window.pre_present_notify();
        self.queue.present(texture);
        self.said_on_screen();
        if self.overlay_shown == Overlay::Shown && self.meters.is_moving() {
            // The bars fall on their own: keep drawing until they have.
            self.window.request_redraw();
        }
    }

    /// The debug line `frame N on screen`, the evidence a test waits for: for every frame
    /// whose number changed, at most [`ON_SCREEN_EVERY`] apart, and always for the first
    /// after the picture was cleared. The line is a contract (rulebook §9).
    fn said_on_screen(&mut self) {
        let Some(frame) = self.picture.frame() else {
            self.last_said = None;
            return;
        };
        let now = Instant::now();
        let say = match self.last_said {
            None => true,
            Some((last, at)) => last != frame && now.duration_since(at) >= ON_SCREEN_EVERY,
        };
        if say {
            magplay_core::log_debug!("frame {} on screen", frame.0);
            self.last_said = Some((frame, now));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_app_id_is_the_one_compositor_rules_match() {
        // A contract (PLAN §11): changing it breaks hosts' `for_window [app_id="magplay"]` rules.
        assert_eq!(APP_ID, "magplay");
    }
}
