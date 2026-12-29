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
use crate::state::{self, WindowState};
use crate::unseen::{self, Seen};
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
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};
use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::{ElementState, StartCause, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy};
use winit::keyboard::{Key, ModifiersState};
use winit::platform::wayland::WindowAttributesExtWayland;
use winit::window::{Fullscreen, Window, WindowId};

/// The Wayland app id. A contract: compositor rules match on it (PLAN §11). Set here only.
pub const APP_ID: &str = "magplay";

/// The window's size when it opens for the first time, in logical pixels; after that, the
/// state file's (M4.4).
pub const START_SIZE: LogicalSize<u32> = LogicalSize::new(640, 360);

/// Whose the window's size is (build plan M4.4; PLAN §11: only a size the person chose is
/// remembered, never one a tiling compositor gave). `winit` does
/// not say whether the compositor tiles, so the window's first seconds tell: `winit` first
/// echoes the size asked for, and the window draws at it; a tiling compositor answers at
/// once with its own size (sway: within a frame of the first draw); a floating one lets the
/// window keep the size asked for. After `TILING_TELLS_WITHIN`, every size is the person's
/// or the host's; a size MagPlay asked for by `window` `size` is its own whenever it comes
/// (the compositor echoes it within the first seconds too).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SizeOwner {
    /// Not known until a size other than the one asked for comes, or the first seconds pass.
    Unknown,
    /// The compositor let the window open at the size asked for: later sizes are the
    /// person's (or the host's) and are remembered.
    Ours,
    /// The compositor gave another size as the window opened: it tiles, and its sizes are
    /// not remembered this run.
    Compositors,
}

/// How long after opening a size other than the one asked for means a tiling compositor.
const TILING_TELLS_WITHIN: Duration = Duration::from_secs(2);

/// Whether a frame is the first of a new place in a clip: after `open` or `seek`, or the
/// first of a clip, the `frame N on screen` line is always said, whatever the number.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fresh {
    /// The first frame after an `open` or a `seek`: said whatever its number.
    Yes,
    /// The next frame of play or a step: said when its number changed, at most so often.
    No,
}

/// How often the window is redrawn for the meters' fall alone, when no frame drives it:
/// a bar falls a bar a second, so ten steps a second read as a fall. Redrawing at every
/// vertical blank for it costs ten points of a core.
const METERS_FALL_EVERY: Duration = Duration::from_millis(100);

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
    pub fn show(&self, frame: Arc<VideoFrame>, colour: Colour, fresh: Fresh) {
        if self.proxy.send_event(Request::Show(frame, colour, fresh)).is_err() {
            magplay_core::log_debug!("the window's loop had ended already");
        }
    }
}

/// What other threads ask of the window.
#[derive(Debug)]
enum Request {
    Close,
    Show(Arc<VideoFrame>, Colour, Fresh),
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
type OnUnseen = Box<dyn Fn()>;

/// Opens the window and runs its loop on this thread until [`Handle::close`]. A key pressed
/// in the window goes to `on_key`: MagPlay's own as its command, the rest for the host (the
/// key map, `keys.rs`). `on_unseen` is called when frames shown have waited undrawn so long
/// that nobody can see the window (`unseen.rs`).
///
/// # Errors
///
/// `no_display` when there is no Wayland session; `no_gpu` when no adapter can draw to the
/// window. Both before `on_ready` is called.
pub fn run(
    state_path: Option<PathBuf>,
    on_ready: impl FnOnce(Ready, Handle) + 'static,
    on_key: impl Fn(Pressed) + 'static,
    on_unseen: impl Fn() + 'static,
) -> Result<(), Error> {
    // winit's text names its own source files, which differ by machine: it goes to the debug
    // lines, and the error says what is wrong in MagPlay's words.
    let no_display = |e: &dyn std::fmt::Display| {
        magplay_core::log_debug!("winit: {e}");
        Error::new(ErrorCode::NoDisplay, "no Wayland session to open a window in".to_string())
    };
    let remembered = remembered(state_path.as_deref());
    let asked = remembered
        .size
        .map_or(START_SIZE, |s| LogicalSize::new(s.width.max(MIN_SIZE.width), s.height.max(MIN_SIZE.height)));
    let event_loop = EventLoop::<Request>::with_user_event().build().map_err(|e| no_display(&e))?;
    let proxy = event_loop.create_proxy();
    let mut app = App {
        on_ready: Some(Box::new(on_ready)),
        on_key: Box::new(on_key),
        on_unseen: Box::new(on_unseen),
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
        asked,
        asked_by_host: None,
        opened: Instant::now(),
        size_owner: SizeOwner::Unknown,
        chosen: remembered.size,
    };
    event_loop.run_app(&mut app).map_err(|e| no_display(&e))?;
    if app.chosen != remembered.size {
        remember(state_path.as_deref(), WindowState { size: app.chosen });
    }
    app.failed.map_or(Ok(()), Err)
}

/// What the state file remembers; the defaults, with a warning, when it is broken, and
/// quietly when there is none (rulebook §19).
fn remembered(path: Option<&Path>) -> WindowState {
    let Some(path) = path else {
        magplay_core::log_warn!("no state folder (no XDG_STATE_HOME or HOME): the window's size is not remembered");
        return WindowState::default();
    };
    match state::read(path) {
        Ok(state) => state,
        Err(e) => {
            magplay_core::log_warn!("the state file {} is not used: {e}", path.display());
            WindowState::default()
        }
    }
}

/// Writes the state file, saying so in the log if it cannot.
fn remember(path: Option<&Path>, state: WindowState) {
    let Some(path) = path else { return };
    match state::write(path, state) {
        Ok(()) => magplay_core::log_debug!("state file written: {}", path.display()),
        Err(e) => magplay_core::log_warn!("cannot write the state file {}: {e}", path.display()),
    }
}

struct App {
    on_ready: Option<OnReady>,
    on_key: OnKey,
    on_unseen: OnUnseen,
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
    /// The size asked for when the window opened.
    asked: LogicalSize<u32>,
    /// The size the host last asked for with `window` `size`.
    asked_by_host: Option<LogicalSize<u32>>,
    /// When the window opened: a compositor's own size comes within `TILING_TELLS_WITHIN`.
    opened: Instant,
    size_owner: SizeOwner,
    /// The size to remember: the last one that was ours, not full screen or maximized.
    chosen: Option<WindowSize>,
}

impl App {
    /// The size the host asks for with `window` `size`.
    fn size_asked(&mut self, size: WindowSize) {
        let wanted = LogicalSize::new(size.width.max(MIN_SIZE.width), size.height.max(MIN_SIZE.height));
        magplay_core::log_debug!("window size asked {}x{}", wanted.width, wanted.height);
        self.asked_by_host = Some(wanted);
        // The compositor answers with a resize event, or at once (then there is no
        // event), or keeps its own size.
        let at_once = self.gpu.as_ref().and_then(|gpu| {
            let now = gpu.window.request_inner_size(wanted)?;
            Some((now.to_logical(gpu.window.scale_factor()), gpu.standing()))
        });
        if let Some((logical, (full, maximized))) = at_once {
            magplay_core::log_debug!("window size given at once: {}x{}", logical.width, logical.height);
            self.resized(logical, full, maximized);
        }
    }

    /// A resize from the compositor: before the first draw it says whose the size is; the
    /// host's own size, and later ones when ours, are remembered.
    fn resized(&mut self, logical: LogicalSize<u32>, full: FullScreen, maximized: Maximized) {
        let close = |a: LogicalSize<u32>, b: LogicalSize<u32>| {
            a.width.abs_diff(b.width) <= 1 && a.height.abs_diff(b.height) <= 1
        };
        if self.asked_by_host.is_some_and(|asked| close(logical, asked)) {
            // The size the host asked for, granted: ours, whatever came before.
            self.size_owner = SizeOwner::Ours;
        } else if self.size_owner == SizeOwner::Unknown {
            if close(logical, self.asked) {
                // winit's echo of the size asked for, or a compositor agreeing: not yet told.
                return;
            }
            self.size_owner = if self.opened.elapsed() < TILING_TELLS_WITHIN {
                magplay_core::log_debug!(
                    "the window's size is the compositor's ({}x{} for {}x{} asked): not remembered",
                    logical.width,
                    logical.height,
                    self.asked.width,
                    self.asked.height
                );
                SizeOwner::Compositors
            } else {
                SizeOwner::Ours
            };
        }
        if self.size_owner == SizeOwner::Ours && full == FullScreen::Off && maximized == Maximized::No {
            self.chosen = Some(WindowSize { width: logical.width.max(1), height: logical.height.max(1) });
        }
    }
}

/// Whether the window is maximized.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Maximized {
    /// Filling the work area: the compositor's size.
    Yes,
    /// Its own size.
    No,
}

impl ApplicationHandler<Request> for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        let Some(on_ready) = self.on_ready.take() else { return };
        match Gpu::new(event_loop, self.asked) {
            Ok((gpu, ready)) => {
                magplay_core::log_info!("drawing with {} on {:?}", ready.adapter, ready.backend);
                self.opened = Instant::now();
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
            Request::Show(frame, colour, fresh) => {
                if let Some(gpu) = self.gpu.as_mut() {
                    if gpu.give(frame, colour, fresh) == Seen::No {
                        (self.on_unseen)();
                    }
                }
            }
            Request::Clear => {
                if let Some(gpu) = self.gpu.as_mut() {
                    gpu.waiting = None;
                    gpu.picture.clear();
                    gpu.window.request_redraw();
                }
            }
            Request::Muted(muted) => self.muted = muted,
            Request::OwnKeys(keys) => self.own = keys.into_iter().collect(),
            Request::FramesInASecond(frames) => self.frames_in_a_second = frames,
            Request::Rate(rate) => {
                self.rate = rate;
                if let Some(gpu) = self.gpu.as_mut() {
                    gpu.undrawn.rate_changed();
                }
            }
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
            Request::Size(size) => self.size_asked(size),
        }
    }

    fn new_events(&mut self, event_loop: &ActiveEventLoop, cause: StartCause) {
        // The redraw the meters' fall asked for (`METERS_FALL_EVERY`). The time is used up
        // here and set again by the draw: a hidden window gets no draw until the compositor
        // wants a frame, and a time left in the past would wake the loop without rest.
        if matches!(cause, StartCause::ResumeTimeReached { .. }) {
            event_loop.set_control_flow(ControlFlow::Wait);
            if let Some(gpu) = &self.gpu {
                gpu.window.request_redraw();
            }
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        let Some(gpu) = self.gpu.as_mut() else { return };
        match event {
            WindowEvent::Resized(size) => {
                gpu.resize(size.width, size.height);
                gpu.window.request_redraw();
                let (full, maximized) = gpu.standing();
                let logical: LogicalSize<u32> = size.to_logical(gpu.window.scale_factor());
                self.resized(logical, full, maximized);
            }
            WindowEvent::RedrawRequested => {
                gpu.draw();
                if gpu.meters_falling() {
                    // The bars fall on their own: a redraw by and by, while they do. A frame
                    // shown meanwhile redraws them sooner.
                    event_loop.set_control_flow(ControlFlow::WaitUntil(Instant::now() + METERS_FALL_EVERY));
                } else {
                    event_loop.set_control_flow(ControlFlow::Wait);
                }
            }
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
    /// The newest frame not drawn yet, uploaded by the draw that shows it. Only one is kept:
    /// a hidden window is not drawn, and `wgpu` holds every upload until the next submit.
    waiting: Option<(Arc<VideoFrame>, Colour, Fresh)>,
    /// How long frames have waited, which tells whether the window is seen.
    undrawn: unseen::Waiting,
}

impl Gpu {
    /// Whether the window is full screen, and whether maximized.
    fn standing(&self) -> (FullScreen, Maximized) {
        let full = if self.window.fullscreen().is_some() { FullScreen::On } else { FullScreen::Off };
        let maximized = if self.window.is_maximized() { Maximized::Yes } else { Maximized::No };
        (full, maximized)
    }

    fn new(event_loop: &ActiveEventLoop, size: LogicalSize<u32>) -> Result<(Self, Ready), Error> {
        let attributes = Window::default_attributes()
            .with_title("MagPlay")
            .with_name(APP_ID, "")
            .with_inner_size(size)
            .with_min_inner_size(MIN_SIZE);
        let window = Arc::new(
            event_loop
                .create_window(attributes)
                .map_err(|e| Error::new(ErrorCode::NoDisplay, format!("cannot open a window: {e}")))?,
        );
        let no_gpu = |what: &str, e: &dyn std::fmt::Display| Error::new(ErrorCode::NoGpu, format!("{what}: {e}"));
        let instance = wgpu::Instance::new(adapter::instance_of(Box::new(event_loop.owned_display_handle())));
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
            waiting: None,
            undrawn: unseen::Waiting::default(),
        };
        Ok((gpu, ready))
    }

    /// Takes the frame to draw next, and says whether the window is seen.
    fn give(&mut self, frame: Arc<VideoFrame>, colour: Colour, fresh: Fresh) -> Seen {
        self.waiting = Some((frame, colour, fresh));
        self.window.request_redraw();
        self.undrawn.given(Instant::now())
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
        let unsaid = self.waiting.take().map(|(frame, colour, fresh)| {
            self.picture.upload(&self.device, &self.queue, &frame, colour);
            (frame.number(), fresh)
        });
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
        self.undrawn.drawn();
        self.said_on_screen(unsaid);
    }

    /// Whether the bars are falling and need a redraw of their own by and by.
    fn meters_falling(&self) -> bool {
        self.overlay_shown == Overlay::Shown && self.meters.is_moving()
    }

    /// The debug line `frame N on screen`, the evidence a test waits for: said on the draw
    /// that presents a frame not drawn before (`unsaid`), always for the first frame after an
    /// `open` or a `seek` (whatever its number) and after the picture was cleared, else when
    /// the number changed and at most [`ON_SCREEN_EVERY`] apart. Never for a redraw of the
    /// same picture (a test reading it would count a redraw as a new frame). The line is a contract
    /// (rulebook §9).
    fn said_on_screen(&mut self, unsaid: Option<(FrameNumber, Fresh)>) {
        if self.picture.frame().is_none() {
            self.last_said = None;
            return;
        }
        let Some((frame, fresh)) = unsaid else { return };
        let now = Instant::now();
        let say = match self.last_said {
            None => true,
            Some(_) if fresh == Fresh::Yes => true,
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
